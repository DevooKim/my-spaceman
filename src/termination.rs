use std::{
    cell::{Cell, RefCell},
    sync::mpsc::Sender,
};

use objc2::{
    MainThreadMarker, ffi, msg_send,
    runtime::{AnyClass, AnyObject, Imp, Sel},
    sel,
};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};

use crate::app::Action;

type ShouldTerminateImp = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut NSApplication,
) -> NSApplicationTerminateReply;

enum Gate {
    Idle(Sender<Action>),
    Pending(Sender<Action>),
    /// Termination was allowed or has been answered: every later request terminates now.
    Allowed,
}

thread_local! {
    static GATE: RefCell<Option<Gate>> = const { RefCell::new(None) };
    static HOOKED: Cell<*const AnyClass> = const { Cell::new(std::ptr::null()) };
    /// Previous `applicationShouldTerminate:` implementation (for example, Rune's own
    /// `RuneApplicationDelegate`), chained when the gate returns `TerminateNow` immediately.
    /// On a deferred termination (`TerminateLater` followed by `finish`), `finish` replies
    /// `true` directly to AppKit without invoking `PREVIOUS_IMP` (safe because Spaceman does
    /// not register Rune's `on_quit_request` hook, and calling it before restoration finishes
    /// would mark the host quitting even if the exit is later cancelled).
    static PREVIOUS_IMP: Cell<Option<ShouldTerminateImp>> = const { Cell::new(None) };
}

pub(crate) fn install(actions: Sender<Action>) -> Result<(), String> {
    let marker = MainThreadMarker::new().ok_or("termination gate requires the main thread")?;
    let app = NSApplication::sharedApplication(marker);
    // SAFETY: `delegate` returns AppKit's unretained pointer to the host's installed delegate.
    let delegate: *mut AnyObject = unsafe { msg_send![&app, delegate] };
    // SAFETY: Checked for null; the event loop owns the delegate on the main thread.
    let delegate = unsafe { delegate.as_ref() }.ok_or("application delegate is unavailable")?;
    let class = delegate.class();
    if !HOOKED.with(|slot| std::ptr::eq(slot.get(), class)) {
        let selector = sel!(applicationShouldTerminate:);
        // SAFETY: Objective-C's `IMP` slot uses `unsafe extern "C-unwind" fn()` as an erased
        // function pointer; AppKit dispatches `applicationShouldTerminate:` with
        // `(id, SEL, NSApplication*) -> NSApplicationTerminateReply`.
        let implementation: Imp =
            unsafe { std::mem::transmute::<ShouldTerminateImp, Imp>(application_should_terminate) };
        // SAFETY: `respondsToSelector:` queries the valid Objective-C object without side effects.
        let exists: bool = unsafe { msg_send![delegate, respondsToSelector: selector] };
        let previous = if exists {
            let inherited = class.instance_method(selector).map(|m| m.implementation());
            // SAFETY: `class` is a valid Objective-C class, `selector` is the standard
            // `NSApplicationDelegate` hook, and `"Q@:@"` matches `(NSUInteger)(id, SEL, id)`
            // on 64-bit macOS. Replacing preserves any existing handler (such as Rune's) so we
            // can chain to it once parked windows are restored.
            let replaced = unsafe {
                ffi::class_replaceMethod(
                    class as *const AnyClass as *mut AnyClass,
                    selector,
                    implementation,
                    c"Q@:@".as_ptr(),
                )
            };
            replaced
                .or(inherited)
                .filter(|&imp| imp as usize != implementation as usize)
        } else {
            // SAFETY: `class` is a valid Objective-C class, `selector` is not yet implemented on
            // it, and `"Q@:@"` matches `(NSUInteger)(id, SEL, id)` on 64-bit macOS.
            let added = unsafe {
                ffi::class_addMethod(
                    class as *const AnyClass as *mut AnyClass,
                    selector,
                    implementation,
                    c"Q@:@".as_ptr(),
                )
            };
            if !added.as_bool() {
                return Err("could not install application termination gate".into());
            }
            None
        };
        PREVIOUS_IMP.with(|slot| {
            // SAFETY: `previous` came from the delegate's `applicationShouldTerminate:` slot,
            // which shares `ShouldTerminateImp`'s exact ABI.
            let typed =
                previous.map(|imp| unsafe { std::mem::transmute::<Imp, ShouldTerminateImp>(imp) });
            slot.set(typed);
        });
        HOOKED.with(|slot| slot.set(class));
        // Refresh AppKit's optional-selector cache, retaining the exact host delegate.
        // SAFETY: Re-assigns the currently installed delegate on the main thread.
        unsafe {
            let _: () = msg_send![&app, setDelegate: delegate];
        }
    }
    GATE.with(|gate| *gate.borrow_mut() = Some(Gate::Idle(actions)));
    Ok(())
}

pub(crate) fn allow_next() {
    GATE.with(|gate| {
        *gate.borrow_mut() = Some(Gate::Allowed);
    });
}

/// Answers a pending `applicationShouldTerminate:` with `true`. Teardown may ask again; with
/// termination already granted, that request terminates now instead of waiting for a reply
/// nothing will send.
pub(crate) fn finish() {
    allow_next();
    reply(true);
}

pub(crate) fn reply(should_terminate: bool) {
    let Some(marker) = MainThreadMarker::new() else {
        return;
    };
    NSApplication::sharedApplication(marker).replyToApplicationShouldTerminate(should_terminate);
}

pub(crate) fn cancel_pending() {
    let pending = GATE.with(|gate| {
        let mut gate = gate.borrow_mut();
        if let Some(Gate::Pending(actions)) = &*gate {
            *gate = Some(Gate::Idle(actions.clone()));
            true
        } else {
            false
        }
    });
    if pending {
        reply(false);
    }
}

unsafe extern "C-unwind" fn application_should_terminate(
    delegate: *mut AnyObject,
    selector: Sel,
    application: *mut NSApplication,
) -> NSApplicationTerminateReply {
    let reply = GATE.with(|gate| decide(&mut gate.borrow_mut()));
    if reply == NSApplicationTerminateReply::TerminateNow
        && let Some(previous) = PREVIOUS_IMP.with(Cell::get)
    {
        // SAFETY: `previous` is the host delegate's original `applicationShouldTerminate:`
        // implementation captured in `install`, invoked with AppKit's exact arguments.
        return unsafe { previous(delegate, selector, application) };
    }
    reply
}

/// The reply to one `applicationShouldTerminate:`. Only an idle gate asks the app loop to
/// restore first (`TerminateLater`); once termination is allowed it stays allowed, so a
/// second request during teardown never waits on a reply that was already sent. With no gate
/// at all nothing could ever reply, so termination proceeds.
fn decide(gate: &mut Option<Gate>) -> NSApplicationTerminateReply {
    match &*gate {
        Some(Gate::Allowed) | None => NSApplicationTerminateReply::TerminateNow,
        Some(Gate::Idle(actions)) => {
            let actions = actions.clone();
            if actions.send(Action::Terminate).is_err() {
                *gate = Some(Gate::Allowed);
                return NSApplicationTerminateReply::TerminateNow;
            }
            *gate = Some(Gate::Pending(actions));
            NSApplicationTerminateReply::TerminateLater
        }
        Some(Gate::Pending(_)) => NSApplicationTerminateReply::TerminateLater,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn an_idle_gate_asks_the_app_loop_once_and_waits() {
        let (tx, rx) = mpsc::channel();
        let mut gate = Some(Gate::Idle(tx));
        assert_eq!(
            decide(&mut gate),
            NSApplicationTerminateReply::TerminateLater
        );
        assert_eq!(rx.try_recv(), Ok(Action::Terminate));
        assert!(matches!(gate, Some(Gate::Pending(_))));
        // A repeat while restoring still waits, and asks nothing more.
        assert_eq!(
            decide(&mut gate),
            NSApplicationTerminateReply::TerminateLater
        );
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn once_allowed_every_later_request_terminates_now() {
        let (tx, rx) = mpsc::channel::<Action>();
        let mut gate = Some(Gate::Allowed);
        for _ in 0..3 {
            assert_eq!(decide(&mut gate), NSApplicationTerminateReply::TerminateNow);
            assert!(matches!(gate, Some(Gate::Allowed)));
        }
        // No gate means nothing would ever reply to `TerminateLater`.
        let mut none = None;
        assert_eq!(decide(&mut none), NSApplicationTerminateReply::TerminateNow);
        drop(tx);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_pending_request_that_finished_lets_teardown_terminate_now() {
        let (tx, _rx) = mpsc::channel();
        let mut gate = Some(Gate::Idle(tx));
        assert_eq!(
            decide(&mut gate),
            NSApplicationTerminateReply::TerminateLater
        );
        // What `finish` does before replying `true`.
        gate = Some(Gate::Allowed);
        assert_eq!(decide(&mut gate), NSApplicationTerminateReply::TerminateNow);
    }

    #[test]
    fn a_disconnected_action_channel_terminates_now_instead_of_hanging() {
        let (tx, rx) = mpsc::channel();
        drop(rx);
        let mut gate = Some(Gate::Idle(tx));
        assert_eq!(decide(&mut gate), NSApplicationTerminateReply::TerminateNow);
        assert!(matches!(gate, Some(Gate::Allowed)));
    }
}
