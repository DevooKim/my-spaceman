//! My Spaceman: where a Scroll workspace's strip is scrolled to
//! ([`crate::layout_tree::Viewport`]). Kept only in memory: a restart shows the strip from the
//! focused column again.

use super::{Engine, Placement, placed};
use crate::{
    PhysicalWindowId, Rect, Settings, SlotId,
    config::LayoutMode,
    layout_tree::{LayoutTree, Viewport},
};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Scroll {
    /// The first column in view, before the tree it indexes is checked again.
    first: usize,
    /// The tile whose column stays in view and that covers the columns out of view.
    focus: Option<SlotId>,
}

impl Engine {
    fn viewport(&self, layout: &LayoutTree, settings: &Settings) -> Option<Viewport> {
        if settings.layout != LayoutMode::Scroll {
            return None;
        }
        layout.viewport(
            self.scroll.first,
            self.scroll.focus,
            usize::from(settings.scroll_columns),
        )
    }

    /// Each tile's cell in `settings.canvas()`: the tree's own, or the Scroll layout's while the
    /// strip is wider than the display.
    pub(super) fn cells(&self, layout: &LayoutTree, settings: &Settings) -> Vec<(SlotId, Rect)> {
        let canvas = settings.canvas();
        match self.viewport(layout, settings) {
            Some(viewport) => layout.scrolled_cells(canvas, viewport, self.scroll.focus),
            None => layout.placements(canvas),
        }
    }

    /// The tiles sharing the display, or None while the tree places its tiles as it stands.
    pub(crate) fn tiles_in_view(
        &self,
        settings: &Settings,
    ) -> Option<std::collections::HashSet<SlotId>> {
        let layout = self.display_layout();
        let viewport = self.viewport(layout, settings)?;
        Some(layout.slots_in_view(viewport).into_iter().collect())
    }

    /// Where each tile sits on the strip, columns out of view lying past the display's edges,
    /// for directional focus and moves. Never a frame to give a window. None while the tree
    /// places its tiles as it stands.
    pub(crate) fn strip_placements(&self, settings: &Settings) -> Option<Vec<Placement>> {
        let layout = self.display_layout();
        let viewport = self.viewport(layout, settings)?;
        Some(placed(
            layout.strip_cells(settings.canvas(), viewport),
            &self.model,
            settings,
        ))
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
        if let Some(mut layout) = self.ghost_stage.as_ref().map(|stage| stage.layout.clone()) {
            if !layout.restack(slot, direction) {
                return false;
            }
            self.commit_ghost_stage_layout(layout);
            return true;
        }
        if !self.layout.restack(slot, direction) {
            return false;
        }
        self.commit_layout();
        true
    }

    /// Scroll just far enough that `window`'s column is one of the `visible` in view. A window
    /// that is not a tile here leaves the strip where it is.
    pub(crate) fn scroll_to(&mut self, window: &PhysicalWindowId, visible: u8) {
        let Some(slot) = self.slot_for_window(window) else {
            return;
        };
        self.scroll.focus = Some(slot);
        if let Some(viewport) =
            self.display_layout()
                .viewport(self.scroll.first, Some(slot), usize::from(visible))
        {
            self.scroll.first = viewport.first;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppInstanceId, BindingState, Slot};

    fn window(id: u64) -> PhysicalWindowId {
        PhysicalWindowId {
            app: AppInstanceId {
                pid: 1,
                launched_at: 1,
            },
            window_id: id as u32,
        }
    }

    fn engine(tiles: u64, settings: &Settings) -> Engine {
        let mut engine = Engine::default();
        for id in 1..=tiles {
            engine.insert_slot_with(
                Slot {
                    id: SlotId(id),
                    binding: BindingState::Bound(window(id)),
                },
                settings.layout,
                settings.canvas(),
                engine.insertion_focus(),
            );
            engine.remember_insertion_focus(&window(id));
        }
        engine
    }

    fn settings() -> Settings {
        Settings::for_output(Rect {
            x: 0,
            y: 0,
            width: 1200,
            height: 800,
        })
        .with_layout(LayoutMode::Scroll)
    }

    fn xs(engine: &Engine, settings: &Settings) -> Vec<(u64, i32, i32)> {
        engine
            .placements(settings)
            .into_iter()
            .map(|placement| (placement.slot.0, placement.frame.x, placement.frame.width))
            .collect()
    }

    #[test]
    fn two_columns_fill_the_display_like_any_split() {
        let settings = settings();
        let engine = engine(2, &settings);
        assert_eq!(xs(&engine, &settings), [(1, 0, 600), (2, 600, 600)]);
        assert!(engine.strip_placements(&settings).is_none());
    }

    #[test]
    fn the_strip_follows_focus_and_hides_the_rest_behind_the_focused_tile() {
        let settings = settings();
        let mut engine = engine(4, &settings);
        engine.scroll_to(&window(4), settings.scroll_columns);
        assert_eq!(
            xs(&engine, &settings),
            [(1, 600, 600), (2, 600, 600), (3, 0, 600), (4, 600, 600)]
        );
        // The column beside it is already in view: nothing scrolls.
        engine.scroll_to(&window(3), settings.scroll_columns);
        assert_eq!(
            xs(&engine, &settings),
            [(1, 0, 600), (2, 0, 600), (3, 0, 600), (4, 600, 600)]
        );
        engine.scroll_to(&window(2), settings.scroll_columns);
        assert_eq!(
            xs(&engine, &settings),
            [(1, 0, 600), (2, 0, 600), (3, 600, 600), (4, 0, 600)]
        );
        let strip: Vec<i32> = engine
            .strip_placements(&settings)
            .unwrap()
            .into_iter()
            .map(|placement| placement.frame.x)
            .collect();
        assert_eq!(strip, [-600, 0, 600, 1200]);
    }

    #[test]
    fn other_layouts_never_scroll() {
        let scroll = settings();
        let mut engine = engine(4, &scroll);
        engine.scroll_to(&window(4), 2);
        let columns = scroll.with_layout(LayoutMode::Columns);
        assert_eq!(
            xs(&engine, &columns),
            [(1, 0, 300), (2, 300, 300), (3, 600, 300), (4, 900, 300)]
        );
    }
}
