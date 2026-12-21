//! My Spaceman: `settings.language` (`"system"` | `"ko"` | `"en"`), choosing the Settings
//! window's language.

use serde::{Deserialize, Serialize};

/// My Spaceman: language for the Settings window (`settings.language`).
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingsLanguage {
    /// Follow macOS's first preferred language (Korean when Korean, else English).
    #[default]
    System,
    /// Korean.
    Ko,
    /// English.
    En,
}

impl SettingsLanguage {
    pub const ALL: [Self; 3] = [Self::System, Self::Ko, Self::En];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Ko => "ko",
            Self::En => "en",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "ko" => Some(Self::Ko),
            "en" => Some(Self::En),
            _ => None,
        }
    }
}

/// My Spaceman: optional `SPACEMAN_SETTINGS_LANGUAGE` (`"ko"` or `"en"`) environment override
/// for headless scene rendering and testing.
#[expect(
    clippy::disallowed_methods,
    reason = "environment overrides are read in config"
)]
#[must_use]
pub fn settings_language_env() -> Option<SettingsLanguage> {
    let raw = std::env::var("SPACEMAN_SETTINGS_LANGUAGE").ok()?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "ko" => Some(SettingsLanguage::Ko),
        "en" => Some(SettingsLanguage::En),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn settings_language_parses_with_system_default() {
        assert_eq!(Config::default().language(), SettingsLanguage::System);
        assert_eq!(
            Config::parse("version = 1").unwrap().language(),
            SettingsLanguage::System
        );
        for lang in SettingsLanguage::ALL {
            let source = format!("version = 1\n[settings]\nlanguage = {:?}\n", lang.as_str());
            assert_eq!(Config::parse(&source).unwrap().language(), lang);
        }
        assert!(Config::parse("version = 1\n[settings]\nlanguage = \"ja\"\n").is_err());
    }
}
