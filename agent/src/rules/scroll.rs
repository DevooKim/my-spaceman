//! My Spaceman: `settings.scroll_visible_columns`, edited by Settings › Layout.

use spaceman::config::{SCROLL_VISIBLE_COLUMNS, SCROLL_VISIBLE_COLUMNS_RANGE};
use toml_edit::Item;

use super::Doc;

impl Doc {
    /// How many columns the Scroll layout shows at once; a value `config.toml` would refuse
    /// reads as the default.
    pub fn scroll_visible_columns(&self) -> u8 {
        self.doc
            .get("settings")
            .and_then(Item::as_table_like)
            .and_then(|table| table.get("scroll_visible_columns"))
            .and_then(Item::as_integer)
            .filter(|value| SCROLL_VISIBLE_COLUMNS_RANGE.contains(value))
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(SCROLL_VISIBLE_COLUMNS)
    }

    pub fn set_scroll_visible_columns(&mut self, columns: u8) {
        self.set_setting(
            "scroll_visible_columns",
            (columns != SCROLL_VISIBLE_COLUMNS).then(|| toml_edit::value(i64::from(columns))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_columns_round_trip_and_leave_the_default_unwritten() {
        let mut doc = Doc::parse("# Keep me.\nversion = 1\n");
        assert_eq!(doc.scroll_visible_columns(), 2);
        doc.set_scroll_visible_columns(3);
        let source = doc.source();
        assert!(source.contains("scroll_visible_columns = 3"), "{source}");
        assert_eq!(
            spaceman::config::Config::parse(&source)
                .unwrap()
                .scroll_visible_columns(),
            3
        );
        doc.set_scroll_visible_columns(2);
        assert!(!doc.source().contains("scroll_visible_columns"));
        assert!(doc.source().contains("# Keep me."));
    }
}
