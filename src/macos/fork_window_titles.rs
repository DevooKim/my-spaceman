//! My Spaceman (MY-141): the titles of one app's open windows, for Settings › Rules' title filter
//! sheet to offer. Read only when that sheet opens, on the caller's helper thread, through
//! Accessibility (`AXWindows`, `AXTitle`) with the crate's messaging timeout. The app handles are
//! opened and dropped here; only plain strings leave. Titles are never logged or stored here.

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSRunningApplication;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFString};
use objc2_foundation::NSString;

use super::{
    accessibility_trusted,
    ax::{application_element, attribute, cf_array_items, set_ax_timeout},
};

/// The titles of every window of every running process with `bundle_id`, in Accessibility
/// order, unfiltered. `None` when Accessibility isn't granted or no process answered.
/// Blocks for up to the messaging timeout per unanswering element: never call it on the main
/// thread.
#[must_use]
pub fn window_titles(bundle_id: &str) -> Option<Vec<String>> {
    if !accessibility_trusted() {
        return None;
    }
    autoreleasepool(|_| {
        let pids: Vec<i32> = NSRunningApplication::runningApplicationsWithBundleIdentifier(
            &NSString::from_str(bundle_id),
        )
        .iter()
        .map(|application| application.processIdentifier())
        .collect();
        let mut answered = false;
        let mut titles = Vec::new();
        for pid in pids {
            let app = application_element(pid);
            let Ok(windows) = attribute::<CFArray>(&app, "AXWindows") else {
                continue;
            };
            answered = true;
            for window in cf_array_items::<AXUIElement>(&windows) {
                set_ax_timeout(window);
                if let Ok(title) = attribute::<CFString>(window, "AXTitle") {
                    titles.push(title.to_string());
                }
            }
        }
        answered.then_some(titles)
    })
}
