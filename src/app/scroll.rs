//! My Spaceman: writing a Scroll workspace's frames so a scroll reads as one step
//! ([`crate::layout_tree::Viewport`]).
//!
//! A scroll moves a column into view while another leaves for behind the focused tile. Written
//! in one batch, the column leaving can go first and bare the desktop until its replacement
//! arrives; and written only by the next cycle, the display holds a half-scrolled strip until
//! Accessibility reports the focus change.

use std::sync::atomic::AtomicBool;

use super::{WorkspaceBackend, runtime::WorkspaceRuntime};
use crate::{PhysicalWindowId, Placement, Settings, WorkspaceId, macos};

impl<B: WorkspaceBackend> WorkspaceRuntime<B> {
    /// Write `placements` with the tiles in view first, so each column out of view leaves only
    /// once its place is covered. Any other workspace's are written in one batch, as `apply`
    /// would alone.
    pub(super) fn apply_in_view_first(
        &mut self,
        workspace: WorkspaceId,
        placements: &[Placement],
        settings: &Settings,
        mut apply: impl FnMut(&mut B, &[Placement]) -> Vec<macos::ApplyResult>,
    ) -> Vec<macos::ApplyResult> {
        self.note_strip_overhang(workspace, settings);
        let in_view = self.workspaces.engine(workspace).tiles_in_view(settings);
        let (shown, hidden): (Vec<Placement>, Vec<Placement>) = match in_view {
            Some(in_view) => placements
                .iter()
                .cloned()
                .partition(|placement| in_view.contains(&placement.slot)),
            None => (Vec::new(), Vec::new()),
        };
        if shown.is_empty() || hidden.is_empty() {
            return apply(&mut self.backend, placements);
        }
        let mut results = apply(&mut self.backend, &shown);
        results.extend(apply(&mut self.backend, &hidden));
        results
    }

    /// Where `workspace`'s tiles go on the display showing it, when it is a Scroll workspace
    /// on screen.
    pub(super) fn scroll_frames(
        &self,
        workspace: WorkspaceId,
        outputs: &macos::DisplayOutputs,
    ) -> Option<(crate::Rect, Vec<Placement>)> {
        if self.config.layout_for(workspace) != crate::config::LayoutMode::Scroll
            || self.workspaces.deck(workspace).is_monocle()
        {
            return None;
        }
        let output = self
            .visible_workspaces(outputs)
            .into_iter()
            .find(|resolved| resolved.workspace == workspace)?
            .output;
        let settings = self.layout_settings(workspace, output);
        Some((
            output,
            self.workspaces.engine(workspace).placements(&settings),
        ))
    }

    /// After a command focused `target`: scroll its strip now, without waiting for the cycle
    /// that Accessibility's focus report starts. `before` is [`Self::scroll_frames`] from before
    /// the focus request; nothing is written while the frames stand.
    pub(super) fn scroll_after_focus(
        &mut self,
        target: &PhysicalWindowId,
        before: Option<Vec<Placement>>,
        outputs: &macos::DisplayOutputs,
    ) {
        let Some(workspace) = self.workspaces.workspace_of(target) else {
            return;
        };
        let Some((output, after)) = self.scroll_frames(workspace, outputs) else {
            return;
        };
        if before.as_ref() == Some(&after) {
            return;
        }
        // A window refusing its width is fitted in the same pass (MY-139).
        let status = self.layout_workspace(workspace, output, &AtomicBool::new(false));
        if status.failed > 0 {
            log_event!(
                "scroll: {} frame(s) of workspace {workspace} wait for the next cycle",
                status.failed
            );
        }
    }
}
