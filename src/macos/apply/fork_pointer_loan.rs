//! My Spaceman (MY-144): lends the pointer to Gemini while Spaceman focuses it.
//!
//! Each time Gemini becomes active it centers its window on the display the pointer is on. Focused
//! by keyboard with the pointer on another display, the window flew there 35 to 70 ms later, and
//! its tile took it back 290 ms after that. So the pointer waits on the window's own display while
//! Gemini activates, then goes back to where it was.

use std::{
    sync::{Mutex, PoisonError},
    thread,
    time::Duration,
};

use objc2::rc::autoreleasepool;
use objc2_core_foundation::{CGPoint, CGRect};

use crate::{PhysicalWindowId, Rect};

use super::{
    super::{
        application_bundle_id, frontmost_application, pointer_position, running_application,
        window_server_frame,
    },
    warp_pointer,
};

const GEMINI: &str = "com.google.GeminiMacOS";

/// How long the pointer stays once Gemini is in front.
const LOAN: Duration = Duration::from_millis(150);

/// Where the user left the pointer, while it is lent.
type LentFrom = Mutex<Option<(i32, i32)>>;

static LENT_FROM: LentFrom = Mutex::new(None);

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGGetDisplaysWithPoint(
        point: CGPoint,
        max_displays: u32,
        displays: *mut u32,
        matching_displays: *mut u32,
    ) -> i32;
    fn CGDisplayBounds(display: u32) -> CGRect;
}

/// Where the user left the pointer, while it is lent. Everything else in Spaceman sees it there:
/// Focus follows mouse would take the way back for the user's own movement, and the focus with it.
pub(in crate::macos) fn lent_from() -> Option<(i32, i32)> {
    *LENT_FROM.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `focus`, which activates the app of `id`, lending it the pointer if it is Gemini.
pub(super) fn with_pointer_lent(id: &PhysicalWindowId, focus: impl FnOnce() -> bool) -> bool {
    match loan(id) {
        Some((from, to)) => lend(
            &LENT_FROM,
            from,
            to,
            focus,
            warp_pointer,
            || thread::sleep(LOAN),
            pointer_position,
        ),
        None => focus(),
    }
}

/// Where the pointer is and where it waits, if activating Gemini would move the window `id`.
fn loan(id: &PhysicalWindowId) -> Option<((i32, i32), (i32, i32))> {
    let gemini = autoreleasepool(|_| {
        running_application(&id.app)
            .is_some_and(|application| application_bundle_id(&application) == GEMINI)
    });
    if !gemini || frontmost_application().is_some_and(|app| app.pid == id.app.pid) {
        return None;
    }
    let window = window_server_frame(id)?;
    let display = display_at((window.x + window.width / 2, window.y + window.height / 2))?;
    let (x, y) = pointer_position()?;
    // At the display's right edge all but a sliver of the arrow is out of sight, and halfway down
    // it is clear of the hot corners.
    (!display.contains(x, y)).then_some((
        (x, y),
        (
            display.x + display.width - 1,
            display.y + display.height / 2,
        ),
    ))
}

fn lend(
    lent_from: &LentFrom,
    from: (i32, i32),
    to: (i32, i32),
    focus: impl FnOnce() -> bool,
    mut warp: impl FnMut((i32, i32)) -> bool,
    wait: impl FnOnce(),
    pointer: impl FnOnce() -> Option<(i32, i32)>,
) -> bool {
    let set = |point| *lent_from.lock().unwrap_or_else(PoisonError::into_inner) = point;
    set(Some(from));
    let lent = warp(to);
    let focused = focus();
    if lent {
        if focused {
            wait();
        }
        // The mouse may have moved it meanwhile.
        let (x, y) = pointer().unwrap_or(to);
        let _: bool = warp((from.0 + x - to.0, from.1 + y - to.1));
    }
    set(None);
    focused
}

/// The bounds of the display `point` is on, on any thread (`NSScreen` is for the main one only).
fn display_at((x, y): (i32, i32)) -> Option<Rect> {
    let point = CGPoint::new(f64::from(x), f64::from(y));
    let (mut display, mut found) = (0, 0);
    // SAFETY: `display` has room for the one display asked for, and `found` for their number.
    let status = unsafe { CGGetDisplaysWithPoint(point, 1, &raw mut display, &raw mut found) };
    if status != 0 || found == 0 {
        return None;
    }
    // SAFETY: Takes a display ID and returns its bounds by value.
    let bounds = unsafe { CGDisplayBounds(display) };
    Some(Rect {
        x: bounds.origin.x.round() as i32,
        y: bounds.origin.y.round() as i32,
        width: bounds.size.width.round() as i32,
        height: bounds.size.height.round() as i32,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const FROM: (i32, i32) = (960, 540);
    const TO: (i32, i32) = (1489, 1530);

    #[test]
    fn a_lent_pointer_goes_back_with_the_movement_made_meanwhile() {
        let (lent_from, calls) = (LentFrom::default(), RefCell::new(Vec::new()));
        let call = |name: &str, point| calls.borrow_mut().push((name.to_owned(), point));
        let seen = || *lent_from.lock().unwrap();
        let focused = lend(
            &lent_from,
            FROM,
            TO,
            || {
                call("focus", seen());
                true
            },
            |point| {
                call("warp", Some(point));
                true
            },
            || call("wait", seen()),
            || Some((TO.0 - 30, TO.1 + 4)),
        );
        assert!(focused);
        assert_eq!(
            *calls.borrow(),
            [
                ("warp".into(), Some(TO)),
                ("focus".into(), Some(FROM)),
                ("wait".into(), Some(FROM)),
                ("warp".into(), Some((FROM.0 - 30, FROM.1 + 4))),
            ]
        );
        assert_eq!(seen(), None);
    }

    #[test]
    fn a_pointer_that_could_not_be_lent_is_left_alone() {
        let (lent_from, warps) = (LentFrom::default(), RefCell::new(Vec::new()));
        // A held mouse button refuses the warp.
        let refuse = |point| {
            warps.borrow_mut().push(point);
            false
        };
        assert!(lend(
            &lent_from,
            FROM,
            TO,
            || true,
            refuse,
            || panic!("waited"),
            || panic!("moved it back"),
        ));
        assert_eq!(*warps.borrow(), [TO]);
        assert_eq!(*lent_from.lock().unwrap(), None);
    }
}
