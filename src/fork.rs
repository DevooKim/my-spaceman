//! My Spaceman: a personal fork of Spaceman. The fork keeps upstream's version
//! (Cargo's package version, `app/Info.plist`) untouched so upstream can be
//! merged in, and versions itself separately in `fork/VERSION`.
//! `scripts/build-app.sh` stamps the bundle with the same identity.

/// The fork's bundle identifier (`scripts/build-app.sh` signs and stamps it).
pub const BUNDLE_ID: &str = "io.devookim.MySpaceman";
/// Upstream Spaceman's bundle identifier.
pub const UPSTREAM_BUNDLE_ID: &str = "anomaly.spaceman";
/// The fork's display name.
pub const NAME: &str = "My Spaceman";
/// The fork's own version, from `fork/VERSION` (`build.rs`).
pub const VERSION: &str = env!("MY_SPACEMAN_VERSION");
/// The upstream Spaceman version this fork is based on.
pub const UPSTREAM_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Both versions, for `--version` and Settings: `0.1.0 (spaceman 0.3.11)`.
#[must_use]
pub fn display_version() -> String {
    format!("{VERSION} (spaceman {UPSTREAM_VERSION})")
}

/// Whether a bundle identifier is this app or upstream Spaceman, whose windows
/// are never managed.
#[must_use]
pub fn is_own_bundle_id(bundle_id: &str) -> bool {
    bundle_id == BUNDLE_ID || bundle_id == UPSTREAM_BUNDLE_ID
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_version_names_both_versions() {
        assert_eq!(
            display_version(),
            format!("{VERSION} (spaceman {UPSTREAM_VERSION})")
        );
        assert!(
            VERSION.split('.').count() == 3
                && VERSION.split('.').all(|part| part.parse::<u32>().is_ok())
        );
    }

    #[test]
    fn own_bundle_ids_cover_the_fork_and_upstream() {
        assert!(is_own_bundle_id(BUNDLE_ID));
        assert!(is_own_bundle_id(UPSTREAM_BUNDLE_ID));
        assert!(!is_own_bundle_id("com.apple.finder"));
    }
}
