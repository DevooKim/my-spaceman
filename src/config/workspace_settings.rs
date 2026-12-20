//! My Spaceman: per-workspace layout and lone-window size, `[[workspace_settings]]`.
//! A separate table rather than keys on `[[workspaces]]`, whose entries Settings and
//! `spaceman workspaces` rewrite and remove as monitors and launches change.

use serde::{Deserialize, Serialize};

use super::LayoutMode;
use crate::WorkspaceId;
use crate::spacing::{Spacing, SpacingKey};

/// A `[[workspace_settings]]` entry as written.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RawWorkspaceSettings {
    pub workspace: WorkspaceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub single_window_max_width: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub single_window_max_height: Option<i64>,
}

/// What one workspace sets over `[settings]`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Overrides {
    layout: Option<LayoutMode>,
    single_window_max_width: Option<i32>,
    single_window_max_height: Option<i32>,
}

/// Every workspace's overrides, at most one entry each.
#[derive(Clone, Debug, Default)]
pub struct WorkspaceSettings {
    entries: Vec<(WorkspaceId, Overrides)>,
}

impl WorkspaceSettings {
    pub(super) fn parse(raw: Vec<RawWorkspaceSettings>) -> Result<Self, String> {
        let mut entries: Vec<(WorkspaceId, Overrides)> = Vec::with_capacity(raw.len());
        for entry in raw {
            let workspace = entry.workspace;
            if entries.iter().any(|(existing, _)| *existing == workspace) {
                return Err(format!(
                    "workspace_settings has more than one entry for workspace {workspace}"
                ));
            }
            if entry.layout.is_none()
                && entry.single_window_max_width.is_none()
                && entry.single_window_max_height.is_none()
            {
                return Err(format!(
                    "workspace_settings for workspace {workspace} must set layout, \
                     single_window_max_width, or single_window_max_height"
                ));
            }
            let check = |key: SpacingKey, value: Option<i64>| {
                value
                    .map(|value| {
                        key.check(value).map_err(|_| {
                            format!(
                                "workspace_settings {} for workspace {workspace} must be 0 (off) \
                                 or between 320 and 16384, got {value}",
                                key.path()
                            )
                        })
                    })
                    .transpose()
            };
            entries.push((
                workspace,
                Overrides {
                    layout: entry.layout,
                    single_window_max_width: check(
                        SpacingKey::SingleWindowMaxWidth,
                        entry.single_window_max_width,
                    )?,
                    single_window_max_height: check(
                        SpacingKey::SingleWindowMaxHeight,
                        entry.single_window_max_height,
                    )?,
                },
            ));
        }
        Ok(Self { entries })
    }

    fn overrides(&self, workspace: WorkspaceId) -> Overrides {
        self.entries
            .iter()
            .find(|(existing, _)| *existing == workspace)
            .map(|(_, overrides)| *overrides)
            .unwrap_or_default()
    }

    /// `workspace`'s layout, else `global`.
    #[must_use]
    pub fn layout(&self, workspace: WorkspaceId, global: LayoutMode) -> LayoutMode {
        self.overrides(workspace).layout.unwrap_or(global)
    }

    /// `global` spacing with `workspace`'s lone-window size, where it sets one.
    #[must_use]
    pub fn spacing(&self, workspace: WorkspaceId, global: Spacing) -> Spacing {
        let overrides = self.overrides(workspace);
        Spacing {
            single_window_max_width: overrides
                .single_window_max_width
                .unwrap_or(global.single_window_max_width),
            single_window_max_height: overrides
                .single_window_max_height
                .unwrap_or(global.single_window_max_height),
            ..global
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(workspace: WorkspaceId) -> RawWorkspaceSettings {
        RawWorkspaceSettings {
            workspace,
            layout: None,
            single_window_max_width: None,
            single_window_max_height: None,
        }
    }

    #[test]
    fn a_workspace_overrides_only_what_it_sets() {
        let settings = WorkspaceSettings::parse(vec![
            RawWorkspaceSettings {
                layout: Some(LayoutMode::Columns),
                ..raw(WorkspaceId::THREE)
            },
            RawWorkspaceSettings {
                single_window_max_width: Some(1600),
                single_window_max_height: Some(0),
                ..raw(WorkspaceId::TWO)
            },
        ])
        .unwrap();
        let global = Spacing {
            inner: 8,
            single_window_max_width: 1200,
            single_window_max_height: 900,
            ..Spacing::default()
        };
        assert_eq!(
            settings.layout(WorkspaceId::THREE, LayoutMode::Dwindle),
            LayoutMode::Columns
        );
        assert_eq!(
            settings.layout(WorkspaceId::TWO, LayoutMode::Dwindle),
            LayoutMode::Dwindle
        );
        let two = settings.spacing(WorkspaceId::TWO, global);
        assert_eq!(
            (
                two.inner,
                two.single_window_max_width,
                two.single_window_max_height
            ),
            (8, 1600, 0)
        );
        assert_eq!(settings.spacing(WorkspaceId::THREE, global), global);
        assert_eq!(settings.spacing(WorkspaceId::ONE, global), global);
    }

    #[test]
    fn invalid_entries_are_rejected() {
        assert!(WorkspaceSettings::parse(vec![raw(WorkspaceId::ONE)]).is_err());
        assert!(
            WorkspaceSettings::parse(vec![RawWorkspaceSettings {
                single_window_max_width: Some(100),
                ..raw(WorkspaceId::ONE)
            }])
            .is_err()
        );
        let columns = RawWorkspaceSettings {
            layout: Some(LayoutMode::Columns),
            ..raw(WorkspaceId::ONE)
        };
        let error = WorkspaceSettings::parse(vec![columns.clone(), columns]).unwrap_err();
        assert!(error.contains("more than one entry"), "{error}");
    }
}
