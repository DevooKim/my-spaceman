//! My Spaceman: where a Scroll workspace's strip is scrolled to
//! ([`crate::layout_tree::Viewport`]), its columns' widths and its pinned column
//! ([`ColumnWidths`]). Widths and pin are saved (MY-146); the position is not: a restart shows
//! the strip from the focused column again.

use super::{
    Engine, Placement,
    column_widths::{ColumnWidths, StripColumn},
    placed,
};
use crate::{
    Axis, PhysicalWindowId, Rect, Settings, SlotId,
    column_command::{ColumnEnd, ColumnMove, Side},
    column_width::{COLUMN_WIDTH_PRESETS, ColumnWidthChange, MIN_COLUMN_WIDTH, STRIP_UNIT},
    config::CenterFocusedColumn,
    config::LayoutMode,
    layout_tree::{Centering, LayoutTree, Partial, Viewport},
};

/// The least of the display a pinned column leaves the strip beside it (MY-147).
const MIN_STRIP_WIDTH: u32 = STRIP_UNIT / 3;

#[derive(Clone, Debug, Default)]
pub(super) struct Scroll {
    /// The strip position at the display's left edge, in [`STRIP_UNIT`]s, before the strip it
    /// measures is checked again. Negative while `column center` or
    /// `scroll_center_focused_column = "always"` centers a first column.
    pub(super) offset: i32,
    /// Where the strip stood when `column center` put the column in view in the middle, which
    /// holds it there until another comes into view (MY-151).
    pub(super) centered: Option<i32>,
    /// The focused tile, which covers the columns out of view.
    pub(super) focus: Option<SlotId>,
    /// The tile whose column stays in view: the focused one, or while that is pinned, the
    /// strip's tile focused last (MY-147).
    pub(super) in_view: Option<SlotId>,
    pub(super) widths: ColumnWidths,
}

/// The pinned column beside a strip (MY-147).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PinnedColumn {
    pub(crate) side: Side,
    pub(crate) tiles: Vec<SlotId>,
    /// Where the windows of the strip beside it start, or end when it is pinned to the right.
    pub(crate) edge: i32,
}

/// Narrow the column at `pinned` until the strip beside it has [`MIN_STRIP_WIDTH`], or what its
/// widest window needs at least, and the strip's columns to what that leaves. False, changing
/// nothing, when the pinned column's own window leaves the strip no room.
fn fit_pinned(widths: &mut [u32], minimums: &[u32], pinned: usize) -> bool {
    let beside = minimums
        .iter()
        .enumerate()
        .filter(|&(index, _)| index != pinned)
        .map(|(_, &minimum)| minimum)
        .fold(MIN_STRIP_WIDTH, u32::max);
    let width = widths[pinned]
        .min(STRIP_UNIT.saturating_sub(beside))
        .max(minimums[pinned])
        .max(MIN_COLUMN_WIDTH);
    if width > STRIP_UNIT - MIN_COLUMN_WIDTH {
        return false;
    }
    for other in widths.iter_mut() {
        *other = (*other).min(STRIP_UNIT - width);
    }
    widths[pinned] = width;
    true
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
    /// The view the display has of the strip, scrolled from where it stands the least that
    /// brings the focused column whole into view (centered under `always` and `column center`).
    pub(super) fn viewport(&self, layout: &LayoutTree, settings: &Settings) -> Option<Viewport> {
        self.viewport_after(layout, settings, false)
    }

    /// [`Self::viewport`], once focus has `moved` to the column in view from another.
    fn viewport_after(
        &self,
        layout: &LayoutTree,
        settings: &Settings,
        moved: bool,
    ) -> Option<Viewport> {
        let columns = layout.strip_column_slots();
        let mut widths = strip_widths(settings, &columns, &self.scroll.widths)?;
        let focus = self
            .scroll
            .in_view
            .and_then(|slot| columns.iter().position(|column| column.contains(&slot)));
        // My Spaceman: `column center`, then `scroll_center_focused_column`.
        let centering = match settings.scroll.center {
            _ if self.scroll.centered.is_some() && focus.is_some() => Centering::Held,
            CenterFocusedColumn::Always => Centering::Always,
            CenterFocusedColumn::OnOverflow if moved => Centering::OnOverflow,
            _ => Centering::Least,
        };
        let partial = Partial {
            free_left: !settings.scroll.shared_left,
            free_right: !settings.scroll.shared_right,
        };
        let minimums = self.column_minimums(&columns, settings);
        let pin = self
            .scroll
            .widths
            .pinned(&columns)
            .filter(|pin| fit_pinned(&mut widths, &minimums, pin.column));
        // MY-139: a column is as wide as its widest window's known minimum, so the next column
        // starts where that window really ends. Its own width stays as it was.
        for (width, &minimum) in widths.iter_mut().zip(&minimums) {
            *width = (*width).max(minimum);
        }
        Some(Viewport::new(
            widths,
            self.scroll.offset,
            focus,
            centering,
            partial,
            pin,
        ))
    }

    /// For each of `columns`, the widest known minimum of its windows, in strip units.
    fn column_minimums(&self, columns: &[Vec<SlotId>], settings: &Settings) -> Vec<u32> {
        let minimums = self.fit.as_ref().map(|fit| &fit.minimums);
        let canvas = i64::from(settings.canvas().width.max(1));
        columns
            .iter()
            .map(|column| {
                let cell = column
                    .iter()
                    .filter_map(|slot| minimums?.get(slot).map(|&(width, _)| i64::from(width)))
                    .max()
                    .unwrap_or(0);
                let units = (cell * i64::from(STRIP_UNIT) + canvas - 1) / canvas;
                u32::try_from(units).unwrap_or(u32::MAX)
            })
            .collect()
    }

    /// Whether `minimums` (each tile's cell minimum) widen or narrow a column of this strip
    /// from what it is laid out with now (MY-139): the strip then moves though its tree stays.
    pub(super) fn strip_minimums_change(
        &self,
        settings: &Settings,
        minimums: &std::collections::HashMap<SlotId, (i32, i32)>,
    ) -> bool {
        let known = self.fit.as_ref().map(|fit| &fit.minimums);
        known != Some(minimums) && self.viewport(self.display_layout(), settings).is_some()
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

    /// [`Self::strip_placements`] as a directional key pressed at `from` walks them. From a
    /// strip's tile, the pinned column lies past the strip's end on its side, so the keys walk
    /// the whole strip before they reach it. From the pinned column or another workspace it lies
    /// where it is, beside the columns in view.
    pub(crate) fn direction_placements(
        &self,
        settings: &Settings,
        from: &PhysicalWindowId,
    ) -> Option<Vec<Placement>> {
        let mut placements = self.strip_placements(settings)?;
        if let Some(pinned) = self.pinned_column(settings)
            && self
                .slot_for_window(from)
                .is_some_and(|slot| !pinned.tiles.contains(&slot))
        {
            let strip = placements
                .iter()
                .filter(|placement| !pinned.tiles.contains(&placement.slot))
                .map(|placement| placement.frame);
            let end = match pinned.side {
                Side::Left => strip.map(|frame| frame.x).min(),
                Side::Right => strip.map(|frame| frame.x + frame.width).max(),
            }?;
            for placement in &mut placements {
                if pinned.tiles.contains(&placement.slot) {
                    placement.frame.x = match pinned.side {
                        Side::Left => end - placement.frame.width,
                        Side::Right => end,
                    };
                }
            }
        }
        Some(placements)
    }

    /// The pinned column where `settings` lay it out, or None without one beside a strip.
    pub(crate) fn pinned_column(&self, settings: &Settings) -> Option<PinnedColumn> {
        let layout = self.display_layout();
        let (pin, cell) = self
            .viewport(layout, settings)?
            .pinned_cell(settings.canvas())?;
        let frame = settings.spacing.tile(cell);
        Some(PinnedColumn {
            side: pin.side,
            tiles: layout.strip_column_slots().swap_remove(pin.column),
            edge: match pin.side {
                Side::Left => frame.x + frame.width + settings.spacing.inner,
                Side::Right => frame.x - settings.spacing.inner,
            },
        })
    }

    /// Whether the pinned column is between `window` and `target`, holding one of them: it keeps
    /// its place and its windows, so the two never trade places.
    pub(crate) fn pin_parts(
        &self,
        window: &PhysicalWindowId,
        target: &PhysicalWindowId,
        settings: &Settings,
    ) -> bool {
        self.pinned_column(settings).is_some_and(|pinned| {
            let holds = |window| {
                self.slot_for_window(window)
                    .is_some_and(|slot| pinned.tiles.contains(&slot))
            };
            holds(window) != holds(target)
        })
    }

    /// The tile a new column opens beside when the tile focused last is `focused`: that one, or
    /// while its column is pinned, the strip's tile in view.
    pub(crate) fn column_anchor(&self, focused: SlotId) -> SlotId {
        if self.scroll.widths.is_pinned(focused) {
            self.scroll.in_view.unwrap_or(focused)
        } else {
            focused
        }
    }

    /// Put the pinned column back at its end of the strip after a tile was moved, dropped or
    /// opened past it.
    fn settle_pin(&mut self) {
        let columns = self.display_layout().strip_column_slots();
        let Some(pin) = self.scroll.widths.pinned(&columns) else {
            return;
        };
        let (end, place) = match pin.side {
            Side::Left => (ColumnEnd::First, 0),
            Side::Right => (ColumnEnd::Last, columns.len() - 1),
        };
        if pin.column == place {
            return;
        }
        let slot = columns[pin.column][0];
        let stage = self.ghost_stage.as_mut();
        let (staged, staged_fit) = stage.map_or((None, None), |stage| {
            (Some(&mut stage.layout), stage.fit.as_mut())
        });
        let fitted = [self.fit.as_mut(), staged_fit]
            .into_iter()
            .flatten()
            .filter_map(|fit| fit.tree.as_mut());
        for tree in fitted.chain(staged).chain([&mut self.layout]) {
            tree.move_column(slot, ColumnMove::End(end));
        }
        self.remember_columns();
    }

    /// `slot` has focus: it covers the columns out of view, and its column stays in view. While
    /// it is pinned the strip stays as it is instead.
    pub(super) fn note_focus(&mut self, slot: SlotId) {
        self.scroll.focus = Some(slot);
        if self.scroll.widths.is_pinned(slot) {
            return;
        }
        let shown = self.scroll.in_view.replace(slot);
        if !shown.is_some_and(|shown| self.scroll.widths.together(shown, slot)) {
            self.scroll.centered = None;
        }
    }

    /// The strip's columns that keep a width or a pin, for `workspace-state.json` (MY-146).
    pub(crate) fn saved_columns(&self) -> Vec<StripColumn> {
        self.scroll.widths.saved()
    }

    /// Give the restored strip's columns what they kept. A column whose tiles are not here
    /// anymore is dropped.
    pub(crate) fn restore_columns(&mut self, columns: Vec<StripColumn>) {
        self.scroll.widths = ColumnWidths::restored(columns);
        self.remember_columns();
    }

    /// `slot`'s place in the layout ([`LayoutTree::remember_tile`]), with what its column keeps.
    pub(crate) fn remember_tile(
        &self,
        slot: SlotId,
        slot_bundles: &std::collections::HashMap<SlotId, &str>,
    ) -> Option<crate::window_memory::RememberedTile> {
        let mut tile = self.layout.remember_tile(slot, slot_bundles)?;
        self.scroll.widths.note_on(slot, &mut tile);
        Some(tile)
    }

    /// Take the strip's columns as they now stand, each keeping its width
    /// ([`ColumnWidths::remember`]). Flipped to rows (`layout`) the tree is no strip: what its
    /// columns kept waits for it to flip back.
    pub(super) fn remember_columns(&mut self) {
        let layout = self.display_layout();
        if layout.root_axis() == Axis::Vertical {
            let tiles = layout.slots();
            self.scroll.widths.retain(&tiles);
        } else {
            let columns = layout.strip_column_slots();
            self.scroll.widths.remember(&columns);
        }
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
        self.edit_strip(Some(slot), |layout| layout.restack(slot, direction))
    }

    /// Edit the strip's tree with `edit` (which says whether it changed anything), each column
    /// keeping its width, and the tile `forget` (leaving its column) starting at the default one.
    pub(super) fn edit_strip(
        &mut self,
        forget: Option<SlotId>,
        edit: impl FnOnce(&mut LayoutTree) -> bool,
    ) -> bool {
        let staged = self.ghost_stage.is_some();
        let mut layout = self
            .ghost_stage
            .as_ref()
            .map_or_else(|| self.layout.clone(), |stage| stage.layout.clone());
        if !edit(&mut layout) {
            return false;
        }
        self.remember_columns();
        if let Some(slot) = forget {
            self.scroll.widths.forget(slot);
        }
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
        let moved = self.scroll.focus != Some(slot);
        self.remember_columns();
        if settings.layout == LayoutMode::Scroll {
            self.settle_pin();
        }
        self.note_focus(slot);
        if let Some(viewport) = self.viewport_after(self.display_layout(), settings, moved) {
            self.scroll.offset = viewport.offset;
        }
    }

    /// `balance` on a strip (MY-152): give its columns one width, the widest with which all of
    /// them fit on the display beside those whose windows need more, and no less than the
    /// narrowest preset. Returns whether the strip changed, or None without one whose columns
    /// keep their own widths.
    pub(crate) fn balance_columns(&mut self, settings: &Settings) -> Option<bool> {
        if settings.scroll.columns.is_some() {
            return None;
        }
        let before = self.viewport(self.display_layout(), settings)?;
        let columns = self.display_layout().strip_column_slots();
        let minimums = self.column_minimums(&columns, settings);
        let fit = |width: &u32| {
            let needed = minimums.iter().map(|minimum| minimum.max(width));
            needed.copied().map(u64::from).sum::<u64>() <= u64::from(STRIP_UNIT)
        };
        let narrowest = COLUMN_WIDTH_PRESETS[0];
        let share = STRIP_UNIT / u32::try_from(columns.len()).unwrap_or(u32::MAX);
        let width = (narrowest..=share).rev().find(fit).unwrap_or(narrowest);
        for (index, &minimum) in minimums.iter().enumerate() {
            let width = minimum.clamp(width, STRIP_UNIT);
            self.scroll.widths.set(&columns, index, width, None);
        }
        // From the strip's start, so that columns and not parts of them meet the display's edges.
        self.scroll.offset = 0;
        self.scroll.centered = None;
        let after = self.viewport(self.display_layout(), settings)?;
        self.scroll.offset = after.offset;
        let changed = after != before;
        if changed {
            self.invalidate();
        }
        Some(changed)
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
        // A pinned column leaves the strip room, so it never takes the whole display (MY-147).
        let pinned = self
            .scroll
            .widths
            .pinned(&columns)
            .is_some_and(|pin| pin.column == index);
        if pinned && change == ColumnWidthChange::Full {
            return Some(false);
        }
        let widest = if pinned {
            STRIP_UNIT - MIN_STRIP_WIDTH
        } else {
            STRIP_UNIT
        };
        let default = settings.scroll.column_width;
        let (width, before_full) = self.scroll.widths.get(&columns, index);
        let width = width.unwrap_or(default).min(widest);
        let (changed, before_full) = change.apply(width, before_full, default);
        let changed = changed.min(widest);
        self.scroll
            .widths
            .set(&columns, index, changed, before_full);
        self.note_focus(slot);
        if changed == width {
            return Some(false);
        }
        self.invalidate();
        Some(true)
    }
}

#[cfg(test)]
mod tests;
