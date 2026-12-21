//! My Spaceman: the Scroll layout's settings (`layout = "scroll"`): `scroll_visible_columns`, how
//! many equal columns share the display, unset for columns of their own widths; and
//! `scroll_column_width`, a new column's width then.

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

/// How a Scroll workspace lays out its strip on one display.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ScrollSettings {
    /// `scroll_visible_columns`: this many equal columns share the display, or None for
    /// columns of their own widths.
    pub columns: Option<u8>,
    /// `scroll_column_width`: a new column's width, in [`STRIP_UNIT`]s.
    pub column_width: u32,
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
