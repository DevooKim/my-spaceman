//! My Spaceman: `settings.scroll_visible_columns`, `settings.scroll_column_width`,
//! `settings.scroll_center_focused_column` and `settings.scroll_animation`, edited by
//! Settings › Layout.

use spaceman::column_width::{fraction_of_units, units_of_fraction};
use spaceman::config::{
    CenterFocusedColumn, SCROLL_COLUMN_WIDTH, SCROLL_VISIBLE_COLUMNS_RANGE,
    check_scroll_column_width,
};
use toml_edit::Item;

use super::Doc;

impl Doc {
    fn scroll_setting(&self, key: &str) -> Option<&Item> {
        self.doc
            .get("settings")
            .and_then(Item::as_table_like)
            .and_then(|table| table.get(key))
    }

    /// How many columns the Scroll layout shows at once; `None` (unset, or a value `config.toml`
    /// would refuse) is Off, columns keep their own widths.
    pub fn scroll_visible_columns(&self) -> Option<u8> {
        self.scroll_setting("scroll_visible_columns")
            .and_then(Item::as_integer)
            .filter(|value| SCROLL_VISIBLE_COLUMNS_RANGE.contains(value))
            .and_then(|value| u8::try_from(value).ok())
    }

    pub fn set_scroll_visible_columns(&mut self, columns: Option<u8>) {
        self.set_setting(
            "scroll_visible_columns",
            columns.map(|columns| toml_edit::value(i64::from(columns))),
        );
    }

    /// A new Scroll column's width in strip units; unset or invalid reads as the default.
    pub fn scroll_column_width(&self) -> u32 {
        self.scroll_setting("scroll_column_width")
            .and_then(Item::as_float)
            .and_then(|value| check_scroll_column_width(value).ok())
            .unwrap_or_else(|| units_of_fraction(SCROLL_COLUMN_WIDTH))
    }

    /// When the Scroll layout centers the focused column; unset or invalid reads as Never.
    pub fn scroll_center_focused_column(&self) -> CenterFocusedColumn {
        self.scroll_setting("scroll_center_focused_column")
            .and_then(Item::as_str)
            .and_then(|value| CenterFocusedColumn::parse(value).ok())
            .unwrap_or_default()
    }

    pub fn set_scroll_center_focused_column(&mut self, center: CenterFocusedColumn) {
        self.set_setting(
            "scroll_center_focused_column",
            (center != CenterFocusedColumn::Never).then(|| toml_edit::value(center.as_str())),
        );
    }

    /// Whether the Scroll strip slides to its new places; unset or invalid reads as on.
    pub fn scroll_animation(&self) -> bool {
        self.scroll_setting("scroll_animation")
            .and_then(Item::as_bool)
            .unwrap_or(true)
    }

    pub fn set_scroll_animation(&mut self, on: bool) {
        self.set_setting("scroll_animation", (!on).then(|| toml_edit::value(false)));
    }

    pub fn set_scroll_column_width(&mut self, units: u32) {
        let fraction = fraction_of_units(units);
        self.set_setting(
            "scroll_column_width",
            (fraction != SCROLL_COLUMN_WIDTH).then(|| toml_edit::value(fraction)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_columns_round_trip_and_off_removes_the_key() {
        let mut doc = Doc::parse("# Keep me.\nversion = 1\n");
        assert_eq!(doc.scroll_visible_columns(), None);
        doc.set_scroll_visible_columns(Some(3));
        let source = doc.source();
        assert!(source.contains("scroll_visible_columns = 3"), "{source}");
        assert_eq!(
            spaceman::config::Config::parse(&source)
                .unwrap()
                .scroll_visible_columns(),
            Some(3)
        );
        doc.set_scroll_visible_columns(None);
        assert!(!doc.source().contains("scroll_visible_columns"));
        assert!(doc.source().contains("# Keep me."));
    }

    #[test]
    fn scroll_column_width_round_trips_and_leaves_the_default_unwritten() {
        let mut doc = Doc::parse("version = 1\n");
        assert_eq!(doc.scroll_column_width(), 1800);
        doc.set_scroll_column_width(1200);
        let source = doc.source();
        assert!(source.contains("scroll_column_width = 0.3333"), "{source}");
        assert_eq!(doc.scroll_column_width(), 1200);
        assert_eq!(
            spaceman::config::Config::parse(&source)
                .unwrap()
                .scroll_column_width(),
            1200
        );
        doc.set_scroll_column_width(1800);
        assert!(!doc.source().contains("scroll_column_width"));
    }

    #[test]
    fn scroll_center_focused_column_round_trips_and_leaves_never_unwritten() {
        let mut doc = Doc::parse("version = 1\n");
        assert_eq!(
            doc.scroll_center_focused_column(),
            CenterFocusedColumn::Never
        );
        doc.set_scroll_center_focused_column(CenterFocusedColumn::OnOverflow);
        let source = doc.source();
        assert!(
            source.contains("scroll_center_focused_column = \"on_overflow\""),
            "{source}"
        );
        assert_eq!(
            Doc::parse(&source).scroll_center_focused_column(),
            CenterFocusedColumn::OnOverflow
        );
        doc.set_scroll_center_focused_column(CenterFocusedColumn::Never);
        assert!(!doc.source().contains("scroll_center_focused_column"));
    }

    #[test]
    fn scroll_animation_round_trips_and_on_removes_the_key() {
        let mut doc = Doc::parse("version = 1\n");
        assert!(doc.scroll_animation());
        doc.set_scroll_animation(false);
        let source = doc.source();
        assert!(source.contains("scroll_animation = false"), "{source}");
        assert!(!Doc::parse(&source).scroll_animation());
        doc.set_scroll_animation(true);
        assert!(!doc.source().contains("scroll_animation"));
    }
}
