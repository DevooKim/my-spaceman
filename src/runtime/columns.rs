//! My Spaceman: what the `column` commands do to one Scroll workspace's strip (MY-137).

use super::Engine;
use crate::{
    Axis, PhysicalWindowId, Settings, SlotId,
    column_command::{ColumnEnd, ColumnMove, Side},
    config::LayoutMode,
};

impl Engine {
    /// The windows stacked in `window`'s column, top to bottom.
    pub(crate) fn column_windows(&self, window: &PhysicalWindowId) -> Vec<PhysicalWindowId> {
        let Some(slot) = self.slot_for_window(window) else {
            return Vec::new();
        };
        self.display_layout()
            .strip_column_slots()
            .into_iter()
            .find(|column| column.contains(&slot))
            .map(|column| self.windows_of(&column))
            .unwrap_or_default()
    }

    fn windows_of(&self, slots: &[SlotId]) -> Vec<PhysicalWindowId> {
        slots
            .iter()
            .filter_map(|&id| self.model.slot(id)?.bound_window().cloned())
            .collect()
    }

    /// The window `column focus first|last` focuses: the tile of that end column focused most
    /// recently, else its topmost one. A pinned column is not part of the strip.
    pub(crate) fn column_edge_window(&self, end: ColumnEnd) -> Option<PhysicalWindowId> {
        let mut columns = self.display_layout().strip_column_slots();
        if let Some(pin) = self.scroll.widths.pinned(&columns) {
            columns.remove(pin.column);
        }
        let column = match end {
            ColumnEnd::First => columns.first(),
            ColumnEnd::Last => columns.last(),
        }?;
        let recent = self
            .focus_order
            .iter()
            .find(|slot| column.contains(slot))
            .and_then(|&slot| self.model.slot(slot)?.bound_window().cloned());
        recent.or_else(|| self.windows_of(column).into_iter().next())
    }

    /// Move `window`'s column, and scroll to keep it in view. False when it stays where it is.
    pub(crate) fn move_column(
        &mut self,
        window: &PhysicalWindowId,
        to: ColumnMove,
        settings: &Settings,
    ) -> bool {
        let Some(slot) = self.slot_for_window(window) else {
            return false;
        };
        if !self.edit_strip(None, |layout| layout.move_column(slot, to)) {
            return false;
        }
        self.scroll_to(window, settings);
        true
    }

    /// `column consume-or-expel`, scrolled to keep `window` in view.
    pub(crate) fn consume_or_expel(
        &mut self,
        window: &PhysicalWindowId,
        side: Side,
        settings: &Settings,
    ) -> bool {
        let Some(slot) = self.slot_for_window(window) else {
            return false;
        };
        if !self.edit_strip(Some(slot), |layout| layout.consume_or_expel(slot, side)) {
            return false;
        }
        self.scroll_to(window, settings);
        true
    }

    /// `column pin`: unpin `window`'s column, or pin it to the side of the display it is on, the
    /// left one from the middle, in place of any other. Returns the side it is pinned to now, or
    /// None where rows, not columns, share the display.
    pub(crate) fn toggle_column_pin(
        &mut self,
        window: &PhysicalWindowId,
        settings: &Settings,
    ) -> Option<Option<Side>> {
        let slot = self.slot_for_window(window)?;
        if self.root_axis() == Axis::Vertical {
            return None;
        }
        let columns = self.display_layout().strip_column_slots();
        let index = columns.iter().position(|column| column.contains(&slot))?;
        let side = if self.scroll.widths.is_pinned(slot) {
            None
        } else {
            let placements = self.placements(settings);
            let frame = placements.iter().find(|tile| tile.slot == slot)?.frame;
            let display = settings.usable();
            // Twice each center, as whole points.
            let right = 2 * frame.x + frame.width > 2 * display.x + display.width;
            Some(if right { Side::Right } else { Side::Left })
        };
        self.scroll.widths.pin(&columns, index, side);
        if side.is_some() {
            // The strip goes on from its tile focused last.
            self.scroll.in_view = self
                .focus_order
                .iter()
                .copied()
                .find(|slot| !columns[index].contains(slot));
            self.scroll.centered = None;
        }
        self.invalidate();
        self.scroll_to(window, settings);
        Some(side)
    }

    /// `column center`: put `window`'s column in the middle of the display, or of what a pinned
    /// column leaves, until another comes into view; or when it is held there already, the strip
    /// back where it stood. False when nothing moves: a pinned column stays at its side, and a
    /// column alone, or sharing the display equally with the others, is on no strip.
    pub(crate) fn center_column(&mut self, window: &PhysicalWindowId, settings: &Settings) -> bool {
        let Some(slot) = self.slot_for_window(window) else {
            return false;
        };
        self.remember_columns();
        if self.scroll.widths.is_pinned(slot) {
            return false;
        }
        self.note_focus(slot);
        let offset =
            |engine: &Self| Some(engine.viewport(engine.display_layout(), settings)?.offset);
        let Some(stood) = offset(self) else {
            return false;
        };
        if let Some(before) = self.scroll.centered.take() {
            self.scroll.offset = before;
        } else {
            self.scroll.centered = Some(stood);
        }
        self.scroll.offset = offset(self).unwrap_or(stood);
        if self.scroll.offset == stood {
            return false;
        }
        self.invalidate();
        true
    }

    /// `window`'s column's own width in strip units; None outside a Scroll workspace whose
    /// columns keep their own widths.
    pub(crate) fn column_width_units(
        &self,
        window: &PhysicalWindowId,
        settings: &Settings,
    ) -> Option<u32> {
        if settings.layout != LayoutMode::Scroll || settings.scroll.columns.is_some() {
            return None;
        }
        let slot = self.slot_for_window(window)?;
        let columns = self.display_layout().strip_column_slots();
        let index = columns.iter().position(|column| column.contains(&slot))?;
        Some(
            self.scroll
                .widths
                .get(&columns, index)
                .0
                .unwrap_or(settings.scroll.column_width),
        )
    }

    /// Stack `windows` (in order) into one column of this strip, `width` wide when given, and
    /// scroll to the first.
    pub(crate) fn stack_column(
        &mut self,
        windows: &[PhysicalWindowId],
        width: Option<u32>,
        settings: &Settings,
    ) -> bool {
        let slots: Vec<SlotId> = windows
            .iter()
            .filter_map(|window| self.slot_for_window(window))
            .collect();
        let Some(&first) = slots.first() else {
            return false;
        };
        if !self.edit_strip(None, |layout| layout.stack_slots(&slots)) {
            return false;
        }
        if let Some(width) = width {
            let columns = self.display_layout().strip_column_slots();
            if let Some(index) = columns.iter().position(|column| column.contains(&first)) {
                self.scroll.widths.set(&columns, index, width, None);
            }
        }
        self.invalidate();
        self.scroll_to(&windows[0], settings);
        true
    }
}
