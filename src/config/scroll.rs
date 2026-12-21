//! My Spaceman: the Scroll layout's settings (`layout = "scroll"`): `scroll_visible_columns`, how
//! many equal columns share the display, unset for columns of their own widths; and
//! `scroll_column_width`, a new column's width then; `scroll_center_focused_column` (MY-137);
//! `scroll_animation`, whether the strip slides (MY-139).

use serde::{Deserialize, Serialize};

use crate::column_width::{STRIP_UNIT, units_of_fraction};

/// The values `scroll_visible_columns` accepts.
pub const SCROLL_VISIBLE_COLUMNS_RANGE: std::ops::RangeInclusive<i64> = 1..=5;
/// A new column's width when `scroll_column_width` is unset, as a fraction of the display.
pub const SCROLL_COLUMN_WIDTH: f64 = 0.5;
/// The values `scroll_column_width` accepts.
pub const SCROLL_COLUMN_WIDTH_RANGE: std::ops::RangeInclusive<f64> = 0.05..=1.0;

/// Checks a raw `settings.scroll_visible_columns`.
pub fn check_scroll_visible_columns(value: i64) -> Result<u8, String> {
    u8::try_from(value)
        .ok()
        .filter(|_| SCROLL_VISIBLE_COLUMNS_RANGE.contains(&value))
        .ok_or_else(|| {
            format!(
                "settings.scroll_visible_columns must be {} through {}, got {value}",
                SCROLL_VISIBLE_COLUMNS_RANGE.start(),
                SCROLL_VISIBLE_COLUMNS_RANGE.end()
            )
        })
}

/// Checks a raw `settings.scroll_column_width`, returning it in
/// [`crate::column_width::STRIP_UNIT`]s.
pub fn check_scroll_column_width(value: f64) -> Result<u32, String> {
    if SCROLL_COLUMN_WIDTH_RANGE.contains(&value) {
        Ok(units_of_fraction(value))
    } else {
        Err(format!(
            "settings.scroll_column_width must be {} through {}, got {value}",
            SCROLL_COLUMN_WIDTH_RANGE.start(),
            SCROLL_COLUMN_WIDTH_RANGE.end()
        ))
    }
}

/// `scroll_center_focused_column` (My Spaceman, MY-137): when the Scroll layout centers the
/// focused column on the display.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CenterFocusedColumn {
    /// Scroll the least that brings the focused column whole into view.
    #[default]
    Never,
    /// Center the focused column whenever focus moves, even past either end of the strip.
    Always,
    /// Center a newly focused column that was not whole in view; otherwise leave the strip.
    OnOverflow,
}

impl CenterFocusedColumn {
    /// The `config.toml` spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Always => "always",
            Self::OnOverflow => "on_overflow",
        }
    }

    /// Parses the `config.toml` spelling.
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "never" => Ok(Self::Never),
            "always" => Ok(Self::Always),
            "on_overflow" => Ok(Self::OnOverflow),
            other => Err(format!(
                "settings.scroll_center_focused_column must be \"never\", \"always\" or \"on_overflow\", got {other:?}"
            )),
        }
    }
}

/// How a Scroll workspace lays out its strip on one display.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ScrollSettings {
    /// `scroll_visible_columns`: this many equal columns share the display, or None for
    /// columns of their own widths.
    pub columns: Option<u8>,
    /// `scroll_column_width`: a new column's width, in [`STRIP_UNIT`]s.
    pub column_width: u32,
    /// `scroll_center_focused_column`.
    pub center: CenterFocusedColumn,
    /// `scroll_animation` (MY-139): whether the strip slides to its new places.
    pub animate: bool,
    /// Whether another display shares the display's left edge, where a column partly in view
    /// would show on it.
    pub shared_left: bool,
    /// Whether another display shares the display's right edge.
    pub shared_right: bool,
}

impl Default for ScrollSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl ScrollSettings {
    /// Columns of their own widths, a new one half the display, no display beside it.
    pub const DEFAULT: Self = Self {
        columns: None,
        column_width: STRIP_UNIT / 2,
        center: CenterFocusedColumn::Never,
        animate: true,
        shared_left: false,
        shared_right: false,
    };
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, LayoutMode};

    #[test]
    fn scroll_layout_and_its_columns_parse() {
        let config = Config::parse(
            "version = 1\n[settings]\nlayout = \"scroll\"\nscroll_visible_columns = 3",
        )
        .unwrap();
        assert_eq!(config.layout(), LayoutMode::Scroll);
        assert_eq!(config.scroll_visible_columns(), Some(3));
        let unset = Config::parse("version = 1").unwrap();
        assert_eq!(unset.scroll_visible_columns(), None);
        assert_eq!(unset.scroll_column_width(), STRIP_UNIT / 2);
        assert!(Config::parse("version = 1\n[settings]\nscroll_visible_columns = 0").is_err());
        assert!(Config::parse("version = 1\n[settings]\nscroll_visible_columns = 6").is_err());
    }

    #[test]
    fn scroll_center_focused_column_parses_its_three_values() {
        let center = |value: &str| {
            Config::parse(&format!(
                "version = 1\n[settings]\nscroll_center_focused_column = \"{value}\""
            ))
            .map(|config| config.scroll_center_focused_column())
        };
        assert_eq!(center("never"), Ok(CenterFocusedColumn::Never));
        assert_eq!(center("always"), Ok(CenterFocusedColumn::Always));
        assert_eq!(center("on_overflow"), Ok(CenterFocusedColumn::OnOverflow));
        assert!(center("sometimes").is_err());
        let unset = Config::parse("version = 1").unwrap();
        assert_eq!(
            unset.scroll_center_focused_column(),
            CenterFocusedColumn::Never
        );
        assert_eq!(unset.scroll_settings().center, CenterFocusedColumn::Never);
    }

    #[test]
    fn scroll_animation_defaults_on() {
        let unset = Config::parse("version = 1").unwrap();
        assert!(unset.scroll_animation() && unset.scroll_settings().animate);
        let off = Config::parse("version = 1\n[settings]\nscroll_animation = false").unwrap();
        assert!(!off.scroll_animation() && !off.scroll_settings().animate);
    }

    #[test]
    fn scroll_column_width_parses_fractions_and_whole_ones() {
        let width = |value: &str| {
            Config::parse(&format!(
                "version = 1\n[settings]\nscroll_column_width = {value}"
            ))
            .map(|config| config.scroll_column_width())
        };
        assert_eq!(width("0.25"), Ok(900));
        assert_eq!(width("0.05"), Ok(180));
        assert_eq!(width("1"), Ok(STRIP_UNIT));
        assert!(width("0.04").is_err());
        assert!(width("1.5").is_err());
    }
}
