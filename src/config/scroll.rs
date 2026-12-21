//! My Spaceman: `settings.scroll_visible_columns`, how many columns the Scroll layout
//! (`layout = "scroll"`) shows at once.

/// The columns a Scroll workspace shows when `scroll_visible_columns` is unset.
pub const SCROLL_VISIBLE_COLUMNS: u8 = 2;
/// The values `scroll_visible_columns` accepts.
pub const SCROLL_VISIBLE_COLUMNS_RANGE: std::ops::RangeInclusive<i64> = 1..=5;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, LayoutMode};

    #[test]
    fn scroll_layout_and_its_column_count_parse() {
        let config = Config::parse(
            "version = 1\n[settings]\nlayout = \"scroll\"\nscroll_visible_columns = 3",
        )
        .unwrap();
        assert_eq!(config.layout(), LayoutMode::Scroll);
        assert_eq!(config.scroll_visible_columns(), 3);
        assert_eq!(
            Config::parse("version = 1")
                .unwrap()
                .scroll_visible_columns(),
            SCROLL_VISIBLE_COLUMNS
        );
        assert!(Config::parse("version = 1\n[settings]\nscroll_visible_columns = 0").is_err());
        assert!(Config::parse("version = 1\n[settings]\nscroll_visible_columns = 6").is_err());
    }
}
