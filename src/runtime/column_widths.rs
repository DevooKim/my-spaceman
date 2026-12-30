//! My Spaceman: each Scroll column's own width (MY-136), and which column is pinned to a side of
//! the display (MY-147). `workspace-state.json` keeps them through a restart, and a remembered
//! tile takes its column's along through its app's relaunch (MY-146).
//!
//! A column is known by its tiles. After the tree changes, each column takes the width of the
//! column it shares the most tiles with (the nearer one on a tie), so a column keeps its width
//! when a tile is stacked into it or expelled from it and when columns are reordered, and a
//! tile expelled into its own column starts at the default width. A pin follows the same way.

use serde::{Deserialize, Serialize};

use crate::{
    SlotId,
    column_command::Side,
    column_width::{MIN_COLUMN_WIDTH, STRIP_UNIT},
    layout_tree::Pin,
    window_memory::RememberedTile,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ColumnWidths {
    columns: Vec<StripColumn>,
}

/// One column and what it keeps, as saved in `workspace-state.json`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct StripColumn {
    slots: Vec<SlotId>,
    /// None while the column has the default width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<u32>,
    /// The width `column-width full` goes back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before_full: Option<u32>,
    /// The side of the display it is pinned to. At most one column is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinned: Option<Side>,
}

/// A width read from a file, within what a column may have.
fn in_range(width: u32) -> u32 {
    width.clamp(MIN_COLUMN_WIDTH, STRIP_UNIT)
}

impl ColumnWidths {
    /// The columns with something to save.
    pub(super) fn saved(&self) -> Vec<StripColumn> {
        self.columns
            .iter()
            .filter(|column| column.width.is_some() || column.pinned.is_some())
            .cloned()
            .collect()
    }

    /// [`Self::saved`] read back.
    pub(super) fn restored(mut columns: Vec<StripColumn>) -> Self {
        for column in &mut columns {
            column.width = column.width.map(in_range);
            column.before_full = column.before_full.map(in_range);
        }
        Self { columns }
    }

    fn holding(&self, slot: SlotId) -> Option<&StripColumn> {
        self.columns
            .iter()
            .find(|column| column.slots.contains(&slot))
    }

    /// Whether `first` and `second` are in one column.
    pub(super) fn together(&self, first: SlotId, second: SlotId) -> bool {
        self.holding(first)
            .is_some_and(|column| column.slots.contains(&second))
    }

    /// Note on `tile`, the remembered place of `slot`, what its column keeps.
    pub(super) fn note_on(&self, slot: SlotId, tile: &mut RememberedTile) {
        if let Some(column) = self.holding(slot) {
            tile.column_width = column.width;
            tile.column_pin = column.pinned;
        }
    }

    /// `slot` came back to the strip at its remembered place `tile`. Its column has the width it
    /// had when `slot` left, unless tiles that stayed in it gave it one, and is pinned as it was,
    /// unless another column is by now.
    pub(super) fn recall(&mut self, slot: SlotId, tile: &RememberedTile) {
        let any_pinned = self.columns.iter().any(|column| column.pinned.is_some());
        let Some(column) = self
            .columns
            .iter_mut()
            .find(|column| column.slots.contains(&slot))
        else {
            return;
        };
        column.width = column.width.or(tile.column_width.map(in_range));
        if !any_pinned {
            column.pinned = tile.column_pin;
        }
    }

    /// The pinned column among `columns` (each a column's tiles).
    pub(super) fn pinned(&self, columns: &[Vec<SlotId>]) -> Option<Pin> {
        self.matched(columns)
            .into_iter()
            .enumerate()
            .find_map(|(column, known)| {
                let side = self.columns[known?].pinned?;
                Some(Pin { column, side })
            })
    }

    /// Whether `slot` is in the pinned column.
    pub(super) fn is_pinned(&self, slot: SlotId) -> bool {
        self.holding(slot)
            .is_some_and(|column| column.pinned.is_some())
    }

    /// Pin the column at `index` of `columns` to `side` in place of any other, or with None
    /// unpin it.
    pub(super) fn pin(&mut self, columns: &[Vec<SlotId>], index: usize, side: Option<Side>) {
        self.remember(columns);
        for column in &mut self.columns {
            column.pinned = None;
        }
        self.columns[index].pinned = side;
    }

    /// For each of `columns` (each a column's tiles), the remembered column it continues.
    fn matched(&self, columns: &[Vec<SlotId>]) -> Vec<Option<usize>> {
        let mut pairs: Vec<(usize, usize, usize)> = Vec::new();
        for (index, column) in columns.iter().enumerate() {
            for (known, remembered) in self.columns.iter().enumerate() {
                let shared = column
                    .iter()
                    .filter(|slot| remembered.slots.contains(slot))
                    .count();
                if shared > 0 {
                    pairs.push((index, known, shared));
                }
            }
        }
        pairs.sort_by_key(|&(index, known, shared)| {
            (std::cmp::Reverse(shared), index.abs_diff(known))
        });
        let mut matched = vec![None; columns.len()];
        let mut taken = vec![false; self.columns.len()];
        for (index, known, _) in pairs {
            if matched[index].is_none() && !taken[known] {
                matched[index] = Some(known);
                taken[known] = true;
            }
        }
        matched
    }

    /// Each of `columns`' width, `default` for a column without its own.
    pub(super) fn widths(&self, columns: &[Vec<SlotId>], default: u32) -> Vec<u32> {
        self.matched(columns)
            .into_iter()
            .map(|known| {
                known
                    .and_then(|known| self.columns[known].width)
                    .unwrap_or(default)
            })
            .collect()
    }

    /// The width of the column at `index` and the width `column-width full` goes back to.
    pub(super) fn get(&self, columns: &[Vec<SlotId>], index: usize) -> (Option<u32>, Option<u32>) {
        self.matched(columns)
            .get(index)
            .copied()
            .flatten()
            .map_or((None, None), |known| {
                let column = &self.columns[known];
                (column.width, column.before_full)
            })
    }

    /// Forget every tile but `tiles`.
    pub(super) fn retain(&mut self, tiles: &[SlotId]) {
        for column in &mut self.columns {
            column.slots.retain(|slot| tiles.contains(slot));
        }
        self.columns.retain(|column| !column.slots.is_empty());
    }

    /// Take `columns` as the strip now stands, each keeping the width of the column it continues.
    pub(super) fn remember(&mut self, columns: &[Vec<SlotId>]) {
        let matched = self.matched(columns);
        self.columns = columns
            .iter()
            .zip(matched)
            .map(|(slots, known)| {
                let (width, before_full, pinned) = known.map_or((None, None, None), |known| {
                    let column = &self.columns[known];
                    (column.width, column.before_full, column.pinned)
                });
                StripColumn {
                    slots: slots.clone(),
                    width,
                    before_full,
                    pinned,
                }
            })
            .collect();
    }

    /// Forget that `slot` was in its column: a tile stacked into another column takes that
    /// column's width, and one expelled into its own starts at the default.
    pub(super) fn forget(&mut self, slot: SlotId) {
        for column in &mut self.columns {
            column.slots.retain(|known| *known != slot);
        }
    }

    /// Give the column at `index` of `columns` its own width.
    pub(super) fn set(
        &mut self,
        columns: &[Vec<SlotId>],
        index: usize,
        width: u32,
        before_full: Option<u32>,
    ) {
        self.remember(columns);
        if let Some(column) = self.columns.get_mut(index) {
            column.width = Some(width);
            column.before_full = before_full;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns(columns: &[&[u64]]) -> Vec<Vec<SlotId>> {
        columns
            .iter()
            .map(|column| column.iter().copied().map(SlotId).collect())
            .collect()
    }

    #[test]
    fn widths_follow_their_columns_through_reorder_stack_and_expel() {
        let mut widths = ColumnWidths::default();
        let start = columns(&[&[1], &[2], &[3]]);
        widths.set(&start, 0, 1200, None);
        widths.set(&start, 2, 2400, None);
        assert_eq!(widths.widths(&start, 1800), [1200, 1800, 2400]);

        // Reordered: each width goes with its tiles.
        let swapped = columns(&[&[3], &[2], &[1]]);
        assert_eq!(widths.widths(&swapped, 1800), [2400, 1800, 1200]);

        // 3 stacked into 2's column: that column keeps 2's width.
        let stacked = columns(&[&[1], &[2, 3]]);
        assert_eq!(widths.widths(&stacked, 1800), [1200, 1800]);
        widths.remember(&stacked);
        // 1 stacked into a column of its own width keeps that column's width too.
        widths.set(&stacked, 1, 3000, None);
        let all = columns(&[&[1, 2, 3]]);
        assert_eq!(widths.widths(&all, 1800), [3000]);
        widths.remember(&all);

        // Expelled again: the column left keeps its width, the expelled tile starts at default.
        let expelled = columns(&[&[1, 2], &[3]]);
        assert_eq!(widths.widths(&expelled, 1800), [3000, 1800]);
        widths.remember(&expelled);
        let alone = columns(&[&[1], &[2], &[3]]);
        assert_eq!(widths.widths(&alone, 1800), [3000, 1800, 1800]);
    }
}
