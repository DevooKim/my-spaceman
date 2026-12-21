//! My Spaceman: the `[settings]` first-float keys and `[[float_sizes]]` entries on `Doc`.

use spaceman::geometry::{FLOAT_LIFT_MAX, FLOAT_LIFT_PERCENT};
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use super::{Doc, push_inline_table, set_table_item, string};

/// One side of a `[[float_sizes]]` size: points, or a percentage of the work area.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloatSide {
    Points(i64),
    Percent(i64),
}

/// A `[[float_sizes]]` size, width then height.
pub type FloatSize = [FloatSide; 2];

impl FloatSide {
    fn value(self) -> Value {
        match self {
            FloatSide::Points(points) => Value::from(points),
            FloatSide::Percent(percent) => Value::from(format!("{percent}%")),
        }
    }

    fn read(value: &Value) -> Option<FloatSide> {
        match value {
            Value::Integer(points) => Some(FloatSide::Points(*points.value())),
            Value::String(text) => text
                .value()
                .trim()
                .strip_suffix('%')?
                .trim()
                .parse()
                .ok()
                .map(FloatSide::Percent),
            _ => None,
        }
    }
}

/// A size as Settings shows it: `1400 × 900`, `60 × 70%`, or mixed sides each with their unit.
pub fn size_label(size: FloatSize) -> String {
    match size {
        [FloatSide::Points(width), FloatSide::Points(height)] => format!("{width} × {height}"),
        [FloatSide::Percent(width), FloatSide::Percent(height)] => {
            format!("{width} × {height}%")
        }
        [width, height] => format!("{} × {}", side_label(width), side_label(height)),
    }
}

fn side_label(side: FloatSide) -> String {
    match side {
        FloatSide::Points(points) => points.to_string(),
        FloatSide::Percent(percent) => format!("{percent}%"),
    }
}

/// A `[[float_sizes]]` entry as Settings lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FloatSizeEntry {
    /// Its position among the file's `[[float_sizes]]`.
    pub index: usize,
    pub bundle_id: String,
    /// The `title` or `title_contains` filter, as written.
    pub title_filter: Option<String>,
    /// `None` when the file holds a size Settings can't read.
    pub size: Option<FloatSize>,
}

const DEFAULT_MAX: (i64, i64) = (FLOAT_LIFT_MAX.0 as i64, FLOAT_LIFT_MAX.1 as i64);

impl Doc {
    /// `settings.float_size_percent`, the first float's share of the work area.
    pub fn float_size_percent(&self) -> (i64, i64) {
        self.setting_pair("float_size_percent")
            .unwrap_or(FLOAT_LIFT_PERCENT)
    }

    pub fn set_float_size_percent(&mut self, pair: (i64, i64)) {
        self.set_setting(
            "float_size_percent",
            (pair != FLOAT_LIFT_PERCENT).then(|| pair_item(pair)),
        );
    }

    /// `settings.float_max_size`, the first float's cap in points.
    pub fn float_max_size(&self) -> (i64, i64) {
        self.setting_pair("float_max_size").unwrap_or(DEFAULT_MAX)
    }

    pub fn set_float_max_size(&mut self, pair: (i64, i64)) {
        self.set_setting(
            "float_max_size",
            (pair != DEFAULT_MAX).then(|| pair_item(pair)),
        );
    }

    /// `settings.float_clamp_to_tile`, whether the first float stays within its tile.
    pub fn float_clamp_to_tile(&self) -> bool {
        self.doc
            .get("settings")
            .and_then(Item::as_table_like)
            .and_then(|table| table.get("float_clamp_to_tile"))
            .and_then(Item::as_bool)
            .unwrap_or(false)
    }

    pub fn set_float_clamp_to_tile(&mut self, on: bool) {
        self.set_setting("float_clamp_to_tile", on.then(|| toml_edit::value(true)));
    }

    fn setting_pair(&self, key: &str) -> Option<(i64, i64)> {
        let array = self
            .doc
            .get("settings")?
            .as_table_like()?
            .get(key)?
            .as_array()?;
        Some((array.get(0)?.as_integer()?, array.get(1)?.as_integer()?))
    }

    /// Every `[[float_sizes]]` entry, in file order.
    pub fn float_sizes(&self) -> Vec<FloatSizeEntry> {
        entries(&self.doc, "float_sizes")
            .into_iter()
            .enumerate()
            .filter_map(|(index, table)| {
                Some(FloatSizeEntry {
                    index,
                    bundle_id: string(table, "bundle_id")?,
                    title_filter: string(table, "title")
                        .or_else(|| string(table, "title_contains")),
                    size: read_size(table),
                })
            })
            .collect()
    }

    /// Appends an app-wide entry for `bundle_id`.
    pub fn add_float_size(&mut self, bundle_id: &str, size: FloatSize) {
        push_entry(
            &mut self.doc,
            "float_sizes",
            vec![
                ("bundle_id", Value::from(bundle_id)),
                ("size", Value::Array(size_array(size))),
            ],
        );
    }

    /// Rewrites entry `index`'s size, keeping its matchers and comments.
    pub fn set_float_size(&mut self, index: usize, size: FloatSize) {
        if let Some(table) = entry_mut(&mut self.doc, "float_sizes", index) {
            set_table_item(table, "size", Item::Value(Value::Array(size_array(size))));
        }
    }

    pub fn remove_float_size(&mut self, index: usize) {
        self.remove_entry("float_sizes", index);
    }
}

fn pair_item(pair: (i64, i64)) -> Item {
    let mut array = Array::new();
    array.push(pair.0);
    array.push(pair.1);
    Item::Value(Value::Array(array))
}

fn size_array(size: FloatSize) -> Array {
    let mut array = Array::new();
    for side in size {
        array.push(side.value());
    }
    array
}

fn read_size(table: &dyn TableLike) -> Option<FloatSize> {
    let array = table.get("size")?.as_array()?;
    Some([
        FloatSide::read(array.get(0)?)?,
        FloatSide::read(array.get(1)?)?,
    ])
}

/// The tables of an array-of-tables section, written either as `[[key]]` or an inline array.
pub(super) fn entries<'a>(doc: &'a DocumentMut, key: &str) -> Vec<&'a dyn TableLike> {
    match doc.get(key) {
        Some(Item::ArrayOfTables(tables)) => {
            tables.iter().map(|table| table as &dyn TableLike).collect()
        }
        Some(Item::Value(Value::Array(array))) => array
            .iter()
            .filter_map(|value| value.as_inline_table().map(|table| table as &dyn TableLike))
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn entry_mut<'a>(
    doc: &'a mut DocumentMut,
    key: &str,
    index: usize,
) -> Option<&'a mut dyn TableLike> {
    match doc.get_mut(key)? {
        Item::ArrayOfTables(tables) => tables
            .get_mut(index)
            .map(|table| table as &mut dyn TableLike),
        Item::Value(Value::Array(array)) => array
            .get_mut(index)?
            .as_inline_table_mut()
            .map(|table| table as &mut dyn TableLike),
        _ => None,
    }
}

/// Appends an entry in the section's own style, starting a `[[key]]` list when there is none.
pub(super) fn push_entry(doc: &mut DocumentMut, key: &str, fields: Vec<(&str, Value)>) {
    if let Some(Item::Value(Value::Array(array))) = doc.get_mut(key) {
        let mut table = InlineTable::new();
        for (name, value) in fields {
            table.insert(name, value);
        }
        push_inline_table(array, table);
        return;
    }
    if !doc.get(key).is_some_and(Item::is_array_of_tables) {
        doc.remove(key);
        doc.insert(key, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    if let Some(Item::ArrayOfTables(tables)) = doc.get_mut(key) {
        let mut table = Table::new();
        for (name, value) in fields {
            table.insert(name, Item::Value(value));
        }
        tables.push(table);
    }
}
