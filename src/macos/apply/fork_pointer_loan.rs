//! My Spaceman (MY-144): lends the pointer to Gemini when Spaceman focuses it.
//!
//! Each time Gemini becomes active it centers its window on the display the pointer is on. Focused
//! by keyboard with the pointer on another display, the window flew there and its tile took it
//! back 0.3 s later. So the pointer waits on the window's own display while Gemini activates, then
//! goes back to where the user left it.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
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
    move_pointer,
};

const GEMINI: &str = "com.google.GeminiMacOS";

/// How long Gemini keeps the pointer once it is focused. It looks where the pointer is more than
/// once: given back 80 ms after Gemini came to the front, the window still flew; after 100 ms or
/// more it stayed in 58 of 58 tries, on a busy Mac too.
const LOAN: Duration = Duration::from_millis(200);

static LENT: PointerLoan = PointerLoan(Mutex::new(None));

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

/// Where the user left the pointer: `read` says where it is, which differs while it is lent.
/// Focus follows mouse would take the trip for the user's own movement, and the focus with it.
pub(in crate::macos) fn pointer_as_left(
    read: impl FnOnce() -> Option<(i32, i32)>,
) -> Option<(i32, i32)> {
    LENT.as_left(read)
}

/// The pointer is about to be moved for good, so it no longer goes back.
pub(super) fn keep_pointer() {
    LENT.state().take();
}

/// Runs `focus`, which activates the app of `id`, lending it the pointer if it is Gemini.
pub(super) fn with_pointer_lent(id: &PhysicalWindowId, focus: impl FnOnce() -> bool) -> bool {
    let lent = loan(id).is_some_and(|loan| LENT.lend(loan, move_pointer));
    let focused = focus();
    if lent {
        let take_back = || LENT.take_back(pointer_position, move_pointer);
        let later = thread::Builder::new()
            .name("pointer-loan".into())
            .spawn(move || {
                thread::sleep(LOAN);
                take_back();
            });
        if later.is_err() {
            take_back();
        }
    }
    focused
}

/// The loan that keeps Gemini from moving the window `id` as it becomes active.
fn loan(id: &PhysicalWindowId) -> Option<Loan> {
    let gemini = autoreleasepool(|_| {
        running_application(&id.app)
            .is_some_and(|application| application_bundle_id(&application) == GEMINI)
    });
    if !gemini || frontmost_application().is_some_and(|app| app.pid == id.app.pid) {
        return None;
    }
    let window = window_server_frame(id)?;
    let display = display_at((window.x + window.width / 2, window.y + window.height / 2))?;
    let from = pointer_position()?;
    // At the display's right edge all but a sliver of the arrow is out of sight, and halfway down
    // it is clear of the hot corners.
    let to = (
        display.x + display.width - 1,
        display.y + display.height / 2,
    );
    (!display.contains(from.0, from.1)).then_some(Loan { from, to })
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

/// The user left the pointer at `from`, and it waits at `to`.
#[derive(Clone, Copy)]
struct Loan {
    from: (i32, i32),
    to: (i32, i32),
}

/// The loan running now. Its lock is held while the pointer moves, so nobody sees it on its way.
struct PointerLoan(Mutex<Option<Loan>>);

impl PointerLoan {
    fn state(&self) -> MutexGuard<'_, Option<Loan>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn as_left(&self, read: impl FnOnce() -> Option<(i32, i32)>) -> Option<(i32, i32)> {
        let state = self.state();
        state.map(|loan| loan.from).or_else(read)
    }

    /// Whether the pointer now waits at `loan.to`; a held mouse button keeps it where it is.
    fn lend(&self, loan: Loan, move_to: impl FnOnce((i32, i32)) -> bool) -> bool {
        let mut state = self.state();
        let lent = move_to(loan.to);
        *state = lent.then_some(loan);
        lent
    }

    /// Puts the pointer back, moved as far as the mouse moved it meanwhile.
    fn take_back(
        &self,
        read: impl FnOnce() -> Option<(i32, i32)>,
        move_to: impl FnOnce((i32, i32)) -> bool,
    ) {
        let mut state = self.state();
        if let Some(Loan { from, to }) = state.take() {
            let (x, y) = read().unwrap_or(to);
            let _: bool = move_to((from.0 + x - to.0, from.1 + y - to.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const LEFT: (i32, i32) = (960, 540);
    const EDGE: (i32, i32) = (1489, 1530);

    /// A pointer that was at `LEFT` when it was lent.
    fn lent() -> (PointerLoan, Cell<(i32, i32)>) {
        let (loan, pointer) = (PointerLoan(Mutex::new(None)), Cell::new(LEFT));
        let (from, to) = (LEFT, EDGE);
        assert!(loan.lend(Loan { from, to }, |point| {
            pointer.set(point);
            true
        }));
        assert_eq!(pointer.get(), EDGE);
        (loan, pointer)
    }

    fn take_back(loan: &PointerLoan, pointer: &Cell<(i32, i32)>) {
        loan.take_back(
            || Some(pointer.get()),
            |point| {
                pointer.set(point);
                true
            },
        );
    }

    #[test]
    fn a_lent_pointer_goes_back_with_the_movement_made_meanwhile() {
        let (loan, pointer) = lent();
        // Focus follows mouse must not see the pointer travel.
        assert_eq!(loan.as_left(|| Some(pointer.get())), Some(LEFT));

        pointer.set((EDGE.0 - 30, EDGE.1 + 4));
        take_back(&loan, &pointer);
        let back = (LEFT.0 - 30, LEFT.1 + 4);
        assert_eq!(pointer.get(), back);
        assert_eq!(loan.as_left(|| Some(pointer.get())), Some(back));
    }

    #[test]
    fn a_pointer_moved_for_good_meanwhile_does_not_go_back() {
        let (loan, pointer) = lent();
        // Mouse follows focus moves it onto the window.
        let window = (1129, 1545);
        loan.state().take();
        pointer.set(window);
        take_back(&loan, &pointer);
        assert_eq!(pointer.get(), window);
    }

    #[test]
    fn a_held_mouse_button_keeps_the_pointer_where_it_is() {
        let loan = PointerLoan(Mutex::new(None));
        let (from, to) = (LEFT, EDGE);
        assert!(!loan.lend(Loan { from, to }, |_| false));
        loan.take_back(|| Some(LEFT), |_| panic!("nothing was lent"));
    }
}
