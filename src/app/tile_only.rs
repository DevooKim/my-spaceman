//! My Spaceman: `[[workspace_settings]] tile_only`, a workspace where only the listed apps'
//! new windows tile and every other app's open floating, as `settings.float_new_windows` does
//! everywhere.

use super::{WorkspaceBackend, runtime::ResolvedWorkspace, runtime::WorkspaceRuntime};
use crate::WorkspaceId;

impl<B: WorkspaceBackend> WorkspaceRuntime<B> {
    /// Whether a new window with no rule and no remembered placement opens floating:
    /// `settings.float_new_windows`, or a `tile_only` workspace that does not list its app.
    /// The workspace is the one already holding the window as a float, else the one its rule
    /// routes it to (`home`), else the one showing on the display it opened on.
    pub(super) fn floats_new_windows(
        &self,
        bundle_id: &str,
        window: &crate::ObservedWindow,
        home: Option<WorkspaceId>,
        visible: &[ResolvedWorkspace],
    ) -> bool {
        if self.config.float_new_windows() {
            return true;
        }
        let workspace = self
            .workspaces
            .floating_workspace_of(&window.id)
            .or(home)
            .or_else(|| {
                visible
                    .iter()
                    .find(|resolved| resolved.screen.contains_center(window.frame))
                    .map(|resolved| resolved.workspace)
            });
        workspace.is_some_and(|workspace| self.config.floats_unlisted(workspace, bundle_id))
    }
}
