//! My Spaceman: `[[workspace_settings]]` entries on `Doc`, one workspace's own layout and
//! lone-window size.

use spaceman::{WorkspaceId, config::LayoutMode};
use toml_edit::{Array, Item, Value};

use super::{
    Doc,
    float_sizes::{entries, entry_mut, push_entry},
    set_table_item, table_workspace, workspace_value,
};

const SECTION: &str = "workspace_settings";

/// A lone-window cap a workspace can set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cap {
    Width,
    Height,
}

impl Cap {
    const fn key(self) -> &'static str {
        match self {
            Cap::Width => "single_window_max_width",
            Cap::Height => "single_window_max_height",
        }
    }
}

/// A `[[workspace_settings]]` entry as Settings lists it; `None` keys follow `[settings]`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceOverride {
    pub workspace: WorkspaceId,
    pub layout: Option<LayoutMode>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// `tile_only`: the only apps whose new windows tile here, by bundle ID. `None` tiles
    /// every app.
    pub tile_only: Option<Vec<String>>,
}

impl WorkspaceOverride {
    pub const fn cap(&self, cap: Cap) -> Option<i32> {
        match cap {
            Cap::Width => self.width,
            Cap::Height => self.height,
        }
    }
}

impl Doc {
    /// Every `[[workspace_settings]]` entry, in file order.
    pub fn workspace_overrides(&self) -> Vec<WorkspaceOverride> {
        entries(&self.doc, SECTION)
            .into_iter()
            .filter_map(|table| {
                let cap = |cap: Cap| {
                    table
                        .get(cap.key())
                        .and_then(Item::as_integer)
                        .and_then(|value| i32::try_from(value).ok())
                };
                Some(WorkspaceOverride {
                    workspace: table_workspace(table)?,
                    layout: table
                        .get("layout")
                        .and_then(Item::as_str)
                        .and_then(LayoutMode::parse),
                    width: cap(Cap::Width),
                    height: cap(Cap::Height),
                    tile_only: table.get("tile_only").and_then(Item::as_array).map(|apps| {
                        apps.iter()
                            .filter_map(|app| app.as_str().map(str::to_owned))
                            .collect()
                    }),
                })
            })
            .collect()
    }

    /// Starts `workspace`'s entry with `layout`, the one key an entry needs.
    pub fn add_workspace_override(&mut self, workspace: WorkspaceId, layout: LayoutMode) {
        self.set_workspace_key(workspace, "layout", Some(Value::from(layout.as_str())));
    }

    /// Sets `workspace`'s own layout, or `None` to follow `settings.layout`.
    pub fn set_workspace_layout(&mut self, workspace: WorkspaceId, layout: Option<LayoutMode>) {
        self.set_workspace_key(
            workspace,
            "layout",
            layout.map(|mode| Value::from(mode.as_str())),
        );
    }

    /// Sets `workspace`'s own cap (`0` turns it off there), or `None` to follow `[settings]`.
    pub fn set_workspace_cap(&mut self, workspace: WorkspaceId, cap: Cap, size: Option<i32>) {
        self.set_workspace_key(
            workspace,
            cap.key(),
            size.map(|size| Value::from(i64::from(size))),
        );
    }

    /// Sets the only apps whose new windows tile on `workspace` (an empty list floats every
    /// app's), or `None` to tile every app there again.
    pub fn set_workspace_tile_only(&mut self, workspace: WorkspaceId, apps: Option<Vec<String>>) {
        self.set_workspace_key(
            workspace,
            "tile_only",
            apps.map(|apps| Value::Array(apps.into_iter().collect::<Array>())),
        );
    }

    fn workspace_tile_only(&self, workspace: WorkspaceId) -> Vec<String> {
        self.workspace_overrides()
            .into_iter()
            .find(|entry| entry.workspace == workspace)
            .and_then(|entry| entry.tile_only)
            .unwrap_or_default()
    }

    /// Adds `bundle_id` to `workspace`'s tiled apps, starting the list when it has none.
    pub fn add_workspace_tile_app(&mut self, workspace: WorkspaceId, bundle_id: &str) {
        let mut apps = self.workspace_tile_only(workspace);
        if !apps
            .iter()
            .any(|app| spaceman::config::same_bundle_id(app, bundle_id))
        {
            apps.push(bundle_id.to_owned());
        }
        self.set_workspace_tile_only(workspace, Some(apps));
    }

    /// Takes `bundle_id` off `workspace`'s tiled apps; the list stays, even empty.
    pub fn remove_workspace_tile_app(&mut self, workspace: WorkspaceId, bundle_id: &str) {
        let mut apps = self.workspace_tile_only(workspace);
        apps.retain(|app| !spaceman::config::same_bundle_id(app, bundle_id));
        self.set_workspace_tile_only(workspace, Some(apps));
    }

    pub fn remove_workspace_override(&mut self, workspace: WorkspaceId) {
        if let Some(index) = self.workspace_override_index(workspace) {
            self.remove_entry(SECTION, index);
        }
    }

    fn workspace_override_index(&self, workspace: WorkspaceId) -> Option<usize> {
        entries(&self.doc, SECTION)
            .into_iter()
            .position(|table| table_workspace(table) == Some(workspace))
    }

    /// Writes one key of `workspace`'s entry, creating the entry for a value and removing it
    /// once only `workspace` would be left, since an entry must set something.
    fn set_workspace_key(&mut self, workspace: WorkspaceId, key: &str, next: Option<Value>) {
        let found = self.workspace_override_index(workspace);
        match (found, next) {
            (Some(index), Some(next)) => {
                if let Some(table) = entry_mut(&mut self.doc, SECTION, index) {
                    set_table_item(table, key, Item::Value(next));
                }
            }
            (Some(index), None) => {
                let emptied = entry_mut(&mut self.doc, SECTION, index).is_some_and(|table| {
                    table.remove(key);
                    table.iter().all(|(name, _)| name == "workspace")
                });
                if emptied {
                    self.remove_entry(SECTION, index);
                }
            }
            (None, Some(next)) => {
                let Ok(id) = workspace_value(workspace).into_value() else {
                    return;
                };
                push_entry(&mut self.doc, SECTION, vec![("workspace", id), (key, next)]);
            }
            (None, None) => {}
        }
    }
}
