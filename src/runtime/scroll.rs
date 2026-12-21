//! My Spaceman: where a Scroll workspace's strip is scrolled to
//! ([`crate::layout_tree::Viewport`]) and its columns' widths ([`ColumnWidths`]). Kept only in
//! memory: a restart shows the strip from the focused column again, every column at the
//! default width.

use super::{Engine, Placement, column_widths::ColumnWidths, placed};
use crate::{
    PhysicalWindowId, Rect, Settings, SlotId,
    column_width::{ColumnWidthChange, STRIP_UNIT},
    config::LayoutMode,
    layout_tree::{LayoutTree, Partial, Viewport},
};

#[derive(Clone, Debug, Default)]
pub(super) struct Scroll {
    /// The strip position at the display's left edge, in [`STRIP_UNIT`]s, before the strip it
    /// measures is checked again.
    offset: u32,
    /// The tile whose column stays in view and that covers the columns out of view.
    focus: Option<SlotId>,
    pub(super) widths: ColumnWidths,
}

/// Each column's width while `settings` lay out a strip of `columns`, or None while the tree
/// places its tiles as it stands: equal shares while more columns than
/// `scroll_visible_columns` wait, else each column's own from two columns on.
fn strip_widths(
    settings: &Settings,
    columns: &[Vec<SlotId>],
    widths: &ColumnWidths,
) -> Option<Vec<u32>> {
    if settings.layout != LayoutMode::Scroll {
        return None;
    }
    match settings.scroll.columns {
        Some(visible) => {
            let visible = usize::from(visible.max(1));
            (columns.len() > visible)
                .then(|| vec![STRIP_UNIT / u32::try_from(visible).unwrap_or(1); columns.len()])
        }
        None => (columns.len() >= 2).then(|| widths.widths(columns, settings.scroll.column_width)),
    }
}

/// `layout` fitted to its windows' known minimum sizes. A strip is wider than the display by
/// design, so its columns are never grouped into a stack to make them fit side by side.
pub(super) fn fitted(
    layout: &LayoutTree,
    settings: &Settings,
    widths: &ColumnWidths,
    minimums: &std::collections::HashMap<SlotId, (i32, i32)>,
) -> Option<LayoutTree> {
    let columns = layout.strip_column_slots();
    if strip_widths(settings, &columns, widths).is_some() {
        layout.fitted_columns(settings.canvas(), minimums)
    } else {
        layout.fitted(settings.canvas(), minimums)
    }
}

impl Engine {
    fn viewport(&self, layout: &LayoutTree, settings: &Settings) -> Option<Viewport> {
        let columns = layout.strip_column_slots();
        let widths = strip_widths(settings, &columns, &self.scroll.widths)?;
        let focus = self
            .scroll
            .focus
            .and_then(|slot| columns.iter().position(|column| column.contains(&slot)));
        let partial = Partial {
            free_left: !settings.scroll.shared_left,
            free_right: !settings.scroll.shared_right,
            inside: settings.usable(),
        };
        let minimums = self.fit.as_ref().map(|fit| &fit.minimums);
        let min_widths = minimums
            .filter(|minimums| !minimums.is_empty())
            .map(|minimums| {
                columns
                    .iter()
                    .map(|column| {
                        column
                            .iter()
                            .filter_map(|slot| minimums.get(slot).map(|&(width, _)| width))
                            .max()
                            .unwrap_or(0)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Viewport::new(
            widths,
            self.scroll.offset,
            focus,
            partial,
            min_widths,
        ))
    }

    /// Each tile's cell in `settings.canvas()`: the tree's own, or the Scroll layout's strip.
    pub(super) fn cells(&self, layout: &LayoutTree, settings: &Settings) -> Vec<(SlotId, Rect)> {
        let canvas = settings.canvas();
        match self.viewport(layout, settings) {
            Some(viewport) => layout.scrolled_cells(canvas, &viewport, self.scroll.focus),
            None => layout.placements(canvas),
        }
    }

    /// The tiles showing on the display, or None while the tree places its tiles as it stands.
    pub(crate) fn tiles_in_view(
        &self,
        settings: &Settings,
    ) -> Option<std::collections::HashSet<SlotId>> {
        let layout = self.display_layout();
        let viewport = self.viewport(layout, settings)?;
        Some(
            layout
                .slots_in_view(settings.canvas(), &viewport)
                .into_iter()
                .collect(),
        )
    }

    /// Where each tile sits on the strip, columns out of view lying past the display's edges,
    /// for directional focus and moves. Never a frame to give a window. None while the tree
    /// places its tiles as it stands.
    pub(crate) fn strip_placements(&self, settings: &Settings) -> Option<Vec<Placement>> {
        let layout = self.display_layout();
        let viewport = self.viewport(layout, settings)?;
        Some(placed(
            layout.strip_cells(settings.canvas(), &viewport),
            &self.model,
            settings,
        ))
    }

    /// Take the strip's columns as they now stand, each keeping its width
    /// ([`ColumnWidths::remember`]).
    pub(super) fn remember_columns(&mut self) {
        let columns = self.display_layout().strip_column_slots();
        self.scroll.widths.remember(&columns);
    }

    /// Move `window` up or down past the end of its column
    /// ([`LayoutTree::restack`]): into the neighboring column, or out of a stack into its own.
    pub(crate) fn restack(
        &mut self,
        window: &PhysicalWindowId,
        direction: crate::Direction,
    ) -> bool {
        let Some(slot) = self.slot_for_window(window) else {
            return false;
        };
        let staged = self.ghost_stage.is_some();
        let mut layout = self
            .ghost_stage
            .as_ref()
            .map_or_else(|| self.layout.clone(), |stage| stage.layout.clone());
        if !layout.restack(slot, direction) {
            return false;
        }
        self.remember_columns();
        self.scroll.widths.forget(slot);
        if staged {
            self.commit_ghost_stage_layout(layout);
        } else {
            self.layout = layout;
            self.commit_layout();
        }
        true
    }

    /// Scroll just far enough that `window`'s column is whole in view. A window that is not a
    /// tile here leaves the strip where it is.
    pub(crate) fn scroll_to(&mut self, window: &PhysicalWindowId, settings: &Settings) {
        let Some(slot) = self.slot_for_window(window) else {
            return;
        };
        self.remember_columns();
        self.scroll.focus = Some(slot);
        if let Some(viewport) = self.viewport(self.display_layout(), settings) {
            self.scroll.offset = viewport.offset;
        }
    }

    /// Change the width of `window`'s column. None when the column has no width of its own to
    /// change: outside a Scroll workspace whose columns keep their own widths, and for `resize
    /// grow|shrink` on a stacked tile, which resizes it within its column instead.
    pub(crate) fn change_column_width(
        &mut self,
        window: &PhysicalWindowId,
        change: ColumnWidthChange,
        settings: &Settings,
    ) -> Option<bool> {
        if settings.layout != LayoutMode::Scroll || settings.scroll.columns.is_some() {
            return None;
        }
        let slot = self.slot_for_window(window)?;
        let columns = self.display_layout().strip_column_slots();
        let index = columns.iter().position(|column| column.contains(&slot))?;
        if matches!(change, ColumnWidthChange::Step(_)) && columns[index].len() > 1 {
            return None;
        }
        let default = settings.scroll.column_width;
        let (width, before_full) = self.scroll.widths.get(&columns, index);
        let width = width.unwrap_or(default);
        let (changed, before_full) = change.apply(width, before_full, default);
        self.scroll
            .widths
            .set(&columns, index, changed, before_full);
        self.scroll.focus = Some(slot);
        if changed == width {
            return Some(false);
        }
        self.invalidate();
        Some(true)
    }
}

#[cfg(test)]
mod tests;
