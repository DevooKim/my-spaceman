//! My Spaceman: the `column` commands of a Scroll workspace (MY-137): centering, focusing and
//! moving columns, sending one to another workspace, consuming or expelling a tile sideways, and
//! pinning a column to a side of the display (MY-147).

use super::*;
use crate::column_command::{ColumnCommand, Side};

impl<B: WorkspaceBackend> WorkspaceRuntime<B> {
    pub(in crate::app) fn column_command(
        &mut self,
        command: ColumnCommand,
        outputs: macos::DisplayOutputs,
        cancelled: &AtomicBool,
    ) -> Result<CycleStatus, WorkerError> {
        let (window, workspace) = self.focused_active_workspace(&outputs, cancelled, false)?;
        if self.config.layout_for(workspace) != crate::config::LayoutMode::Scroll {
            return Err("Column commands work only in a Scroll workspace".into());
        }
        self.workspaces
            .deck(workspace)
            .require_split("moving columns")?;
        let output = output_for(&self.workspaces, workspace, &outputs);
        let settings = self.layout_settings(workspace, output);
        // MY-139: the strip slides to its new places.
        let shot = self.strip_shot(workspace, output);
        let engine = self.workspaces.engine_mut(workspace);
        let changed = match command {
            ColumnCommand::Center => engine.center_column(&window, &settings),
            ColumnCommand::Move(to) => engine.move_column(&window, to, &settings),
            ColumnCommand::ConsumeOrExpel(side) => {
                engine.consume_or_expel(&window, side, &settings)
            }
            ColumnCommand::Pin(side) => {
                let pinned = engine.toggle_column_pin(&window, side, &settings);
                self.pin_notice = pinned.map(|pinned| match side {
                    _ if !pinned => "Column unpinned",
                    Side::Left => "Column pinned to the left",
                    Side::Right => "Column pinned to the right",
                });
                pinned.is_some()
            }
            ColumnCommand::Focus(end) => {
                let Some(target) = engine.column_edge_window(end).filter(|t| *t != window) else {
                    return Ok(self.status(0, &outputs));
                };
                self.focus_tile(Some(window), &target, &outputs, CommandOrigin::Explicit)?;
                return Ok(self.status(0, &outputs));
            }
            ColumnCommand::MoveTo(target) => {
                return self.move_column_to(window, workspace, target, outputs, cancelled);
            }
        };
        if changed {
            self.slide_strip(shot, cancelled);
            self.relayout_persist(workspace, &outputs, cancelled)
        } else {
            Ok(self.status(0, &outputs))
        }
    }

    /// `column move-to`: every tile of `window`'s column goes to `target` through the same path
    /// as `move`, the focused one last so focus is handed to a tile that stays. Into a Scroll
    /// workspace they are stacked again in one column as wide as this one.
    fn move_column_to(
        &mut self,
        window: crate::PhysicalWindowId,
        workspace: WorkspaceId,
        target: WorkspaceId,
        outputs: macos::DisplayOutputs,
        cancelled: &AtomicBool,
    ) -> Result<CycleStatus, WorkerError> {
        let source_settings =
            self.layout_settings(workspace, output_for(&self.workspaces, workspace, &outputs));
        let engine = self.workspaces.engine(workspace);
        let windows = engine.column_windows(&window);
        let width = engine.column_width_units(&window, &source_settings);
        for tile in windows.iter().filter(|tile| **tile != window) {
            self.move_window(tile.clone(), target, outputs.clone(), cancelled)?;
        }
        let status = self.move_window_explicit(window, target, outputs.clone(), cancelled)?;
        if self.config.layout_for(target) != crate::config::LayoutMode::Scroll {
            return Ok(status);
        }
        let settings = self.layout_settings(target, output_for(&self.workspaces, target, &outputs));
        if !self
            .workspaces
            .engine_mut(target)
            .stack_column(&windows, width, &settings)
        {
            return Ok(status);
        }
        if self.is_visible(target, &outputs) {
            return self.relayout_persist(target, &outputs, cancelled);
        }
        self.persist_workspace_state_if_changed()?;
        Ok(status)
    }
}
