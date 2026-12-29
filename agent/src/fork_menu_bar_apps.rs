//! My Spaceman (MY-150): which menu-bar apps Settings offers beside the apps in the Dock. Their
//! windows tile like any other's, so they need rules too.

use std::path::Path;

/// Whether the app at `path` is one the user installed: not part of macOS, a helper inside
/// another app, or an agent kept in a `Library` or hidden folder.
pub fn is_user_app(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "app")
        && path.parent().is_some_and(|folder| {
            folder.components().all(|part| {
                let part = part.as_os_str().to_string_lossy();
                !(part == "System"
                    || part == "Library"
                    || part.starts_with('.')
                    || part.ends_with(".app"))
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_own_menu_bar_apps_are_offered_and_background_agents_are_not() {
        for app in [
            "/Applications/my-capture.app",
            "/Applications/Utilities/Tool.app",
            "/Users/me/Applications/Raycast.app",
            "/Users/me/Dev/my-cal/build/MyCal.app",
        ] {
            assert!(is_user_app(Path::new(app)), "{app}");
        }
        for agent in [
            "/System/Library/CoreServices/Dock.app",
            "/System/Applications/Weather.app/Contents/Library/LoginItems/WeatherMenu.app",
            "/Library/Application Support/Vendor/Updater.app",
            "/Users/me/Library/Application Support/Aside/Aside Daemon.app",
            "/Users/me/.local/share/core/Core.app",
            "/Applications/Chrome.app/Contents/Frameworks/Helpers/Chrome Helper.app",
            "/Applications/Bitwarden.app/Contents/PlugIns/safari.appex",
            "/usr/libexec/agent",
        ] {
            assert!(!is_user_app(Path::new(agent)), "{agent}");
        }
    }
}
