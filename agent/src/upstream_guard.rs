//! My Spaceman refuses to start while upstream Spaceman is running: both would
//! manage the same windows and share one Application Support directory.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSApplication, NSApplicationActivationPolicy, NSWorkspace};
use objc2_foundation::NSString;

/// Whether upstream Spaceman (`anomaly.spaceman`) is running.
pub fn upstream_running() -> bool {
    NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .any(|app| {
            app.bundleIdentifier()
                .is_some_and(|id| id.to_string() == spaceman::fork::UPSTREAM_BUNDLE_ID)
        })
}

/// Tells the user why My Spaceman is quitting.
pub fn alert_upstream_running() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    #[expect(
        deprecated,
        reason = "activate() needs macOS 14 APIs the agent does not bind"
    )]
    app.activateIgnoringOtherApps(true);
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str("Spaceman is already running"));
    alert.setInformativeText(&NSString::from_str(&format!(
        "Quit Spaceman, then open {} again. Both would manage the same windows.",
        spaceman::fork::NAME
    )));
    alert.runModal();
}
