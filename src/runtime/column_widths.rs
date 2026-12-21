//! My Spaceman: each Scroll column's own width (MY-136), kept only in memory: after a restart
//! every column is back at `scroll_column_width`.
//!
//! A column is known by its tiles. After the tree changes, each column takes the width of the
//! column it shares the most tiles with (the nearer one on a tie), so a column keeps its width
//! when a tile is stacked into it or expelled from it and when columns are reordered, and a
//! tile expelled into its own column starts at the default width.

use crate::SlotId;

#[derive(Clone, Debug, Default)]
pub(super) struct ColumnWidths {
    columns: Vec<Column>,
}

#[derive(Clone, Debug)]
struct Column {
    slots: Vec<SlotId>,
    /// None while the column has the default width.
    width: Option<u32>,
    /// The width `column-width full` goes back to.
    before_full: Option<u32>,
}

impl ColumnWidths {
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

    /// Take `columns` as the strip now stands, each keeping the width of the column it continues.
    pub(super) fn remember(&mut self, columns: &[Vec<SlotId>]) {
        let matched = self.matched(columns);
        self.columns = columns
            .iter()
            .zip(matched)
            .map(|(slots, known)| {
                let (width, before_full) = known.map_or((None, None), |known| {
                    (self.columns[known].width, self.columns[known].before_full)
                });
                Column {
                    slots: slots.clone(),
                    width,
                    before_full,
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
