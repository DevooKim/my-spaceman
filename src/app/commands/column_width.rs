//! My Spaceman: keyboard edits of the focused Scroll column's own width (MY-136):
//! `column-width next|prev|full`, and `resize grow|shrink|width` on a column; and of every
//! column's, `balance` (MY-152).

use super::*;
use crate::column_width::{ColumnWidthChange, STRIP_UNIT};

impl<B: WorkspaceBackend> WorkspaceRuntime<B> {
    /// `column-width next|prev|full`.
    pub(in crate::app) fn column_width_focused(
        &mut self,
        change: ColumnWidthChange,
        outputs: macos::DisplayOutputs,
        cancelled: &AtomicBool,
    ) -> Result<CycleStatus, WorkerError> {
        self.edit_columns(
            |engine, window, settings| engine.change_column_width(window, change, settings),
            &outputs,
            cancelled,
        )?
        .ok_or_else(|| {
            "Column widths change only in a Scroll workspace whose columns keep their own \
             widths (scroll_visible_columns unset)"
                .into()
        })
    }

    /// `resize grow|shrink` (`Some(direction)`) or `resize width POINTS` on a Scroll column with
    /// its own width. None when the focused tile has no column width to change, and the resize
    /// goes to its split instead.
    pub(in crate::app) fn resize_column(
        &mut self,
        direction: Option<ResizeDirection>,
        points: i32,
        outputs: &macos::DisplayOutputs,
        cancelled: &AtomicBool,
    ) -> Result<Option<CycleStatus>, WorkerError> {
        if !self.columns_keep_widths() {
            return Ok(None);
        }
        self.edit_columns(
            |engine, window, settings| {
                let change = match direction {
                    Some(direction) => ColumnWidthChange::Step(direction),
                    None => ColumnWidthChange::To(cell_units(settings, points)),
                };
                engine.change_column_width(window, change, settings)
            },
            outputs,
            cancelled,
        )
    }

    /// `balance` on the focused tile's Scroll strip ([`crate::Engine::balance_columns`]). None
    /// when its columns have no widths of their own.
    pub(in crate::app) fn balance_columns(
        &mut self,
        outputs: &macos::DisplayOutputs,
        cancelled: &AtomicBool,
    ) -> Result<Option<CycleStatus>, WorkerError> {
        if !self.columns_keep_widths() {
            return Ok(None);
        }
        let known = self.minimum_sizes.clone();
        let balance = |runtime: &mut Self| {
            runtime.edit_columns(
                |engine, _, settings| engine.balance_columns(settings),
                outputs,
                cancelled,
            )
        };
        let status = balance(self)?;
        // The first write can show that a window needs more: the others share what that leaves.
        if self.minimum_sizes == known || cancelled.load(Ordering::Acquire) {
            Ok(status)
        } else {
            balance(self)
        }
    }

    /// Whether the focused tile is in a Scroll workspace whose columns keep their own widths.
    fn columns_keep_widths(&mut self) -> bool {
        self.config.scroll_visible_columns().is_none()
            && self
                .current_focus()
                .and_then(|window| self.workspaces.workspace_of(&window))
                .is_some_and(|workspace| {
                    self.config.layout_for(workspace) == crate::config::LayoutMode::Scroll
                })
    }

    /// Change column widths with `edit`, given the focused window, and write the workspace at
    /// once. `edit` says whether it changed anything, or None where there is no width to change.
    fn edit_columns(
        &mut self,
        edit: impl FnOnce(&mut crate::Engine, &crate::PhysicalWindowId, &Settings) -> Option<bool>,
        outputs: &macos::DisplayOutputs,
        cancelled: &AtomicBool,
    ) -> Result<Option<CycleStatus>, WorkerError> {
        let (window, workspace) = self.focused_active_workspace(outputs, cancelled, false)?;
        self.workspaces.deck(workspace).require_split("resizing")?;
        let output = output_for(&self.workspaces, workspace, outputs);
        let settings = self.layout_settings(workspace, output);
        // My Spaceman: the strip slides to its new places (MY-139).
        let shot = self.strip_shot(workspace, output);
        let engine = self.workspaces.engine_mut(workspace);
        let Some(changed) = edit(engine, &window, &settings) else {
            return Ok(None);
        };
        if !changed {
            return Ok(Some(self.status(0, outputs)));
        }
        self.slide_strip(shot, cancelled);
        self.relayout_persist(workspace, outputs, cancelled)
            .map(Some)
    }
}

/// The strip units of a cell whose window is `points` wide.
fn cell_units(settings: &Settings, points: i32) -> u32 {
    let cell = settings
        .spacing
        .untile(crate::Rect {
            width: points,
            ..crate::Rect::default()
        })
        .width;
    let canvas = i64::from(settings.canvas().width.max(1));
    let units = (i64::from(cell) * i64::from(STRIP_UNIT) + canvas / 2) / canvas;
    u32::try_from(units.max(0)).unwrap_or(u32::MAX)
}
