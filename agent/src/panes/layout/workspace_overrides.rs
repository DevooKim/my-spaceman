//! My Spaceman: Layout's per-workspace sections. A workspace's own new-window layout and
//! lone-window size, each falling back to the values above.

use rune::{El, Tx};
use rune_kit::{Menu as KitMenu, MenuItem, Placement, SegmentedControl};
use spaceman::{WorkspaceId, config::LayoutMode};

use super::{
    HEIGHTS, LAYOUT_MODES, WIDTHS,
    floating::{app_name, chip, kit_menu},
};
use crate::{
    Menu, Ui,
    controls::{self, Paint},
    rules::{Cap, WorkspaceOverride},
};

const MENU_W: f32 = 180.0;

fn mode_label(mode: LayoutMode) -> &'static str {
    LAYOUT_MODES
        .iter()
        .find(|(_, candidate, _)| *candidate == mode)
        .map_or("Dwindle", |(label, _, _)| label)
}

fn cap_label(size: i32) -> String {
    if size == 0 {
        "Off".to_owned()
    } else {
        size.to_string()
    }
}

/// The Per workspace section, then one section for each workspace with its own settings.
pub(super) fn sections(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> Vec<El> {
    let overrides = ui.doc.workspace_overrides();
    let mut out = vec![controls::section_with(
        p,
        "per-workspace",
        "Per workspace",
        controls::caption(p, "Overrides the settings above"),
        vec![add_row(ui, p, &overrides, layer)],
    )];
    let global_layout = ui.doc.layout();
    let global = ui.doc.spacing();
    for entry in overrides {
        let workspace = entry.workspace;
        let remove = controls::quiet_button(p, "remove", "Remove", move |ui: &mut Ui, _| {
            ui.edit(|doc| doc.remove_workspace_override(workspace));
        });
        let mut rows = vec![
            layout_row(p, &entry, global_layout),
            cap_row(p, &entry, Cap::Width, global.single_window_max_width),
            cap_row(p, &entry, Cap::Height, global.single_window_max_height),
        ];
        rows.extend(tile_only_rows(ui, p, &entry, layer));
        out.push(controls::section_with(
            p,
            &format!("workspace-override-{workspace}"),
            &format!("Workspace {workspace}"),
            remove,
            rows,
        ));
    }
    out
}

fn layout_row(p: Paint, entry: &WorkspaceOverride, global: LayoutMode) -> El {
    let workspace = entry.workspace;
    let choices: Vec<Option<LayoutMode>> = std::iter::once(None)
        .chain(LAYOUT_MODES.iter().map(|(_, mode, _)| Some(*mode)))
        .collect();
    let labels: Vec<String> = choices
        .iter()
        .map(|choice| choice.map_or("Default", mode_label).to_owned())
        .collect();
    let selected = choices.iter().position(|choice| *choice == entry.layout);
    let description = entry.layout.is_none().then(|| {
        (
            format!("Follows New windows ({})", mode_label(global)),
            p.muted(),
        )
    });
    controls::setting_row(
        p,
        "layout",
        "New windows",
        description,
        SegmentedControl::new(&labels, selected)
            .fit()
            .on_pick(move |ui: &mut Ui, index, _: &mut Tx| {
                if let Some(choice) = choices.get(index).copied() {
                    ui.edit(|doc| doc.set_workspace_layout(workspace, choice));
                }
            })
            .build(p.k)
            .key("layout-picker"),
    )
}

/// Default, Off, the presets, and the file's own size when it holds another.
fn cap_choices(presets: &[i32], current: Option<i32>) -> Vec<Option<i32>> {
    let mut choices = vec![None, Some(0)];
    choices.extend(presets.iter().map(|size| Some(*size)));
    if !choices.contains(&current) {
        choices.push(current);
    }
    choices
}

fn cap_row(p: Paint, entry: &WorkspaceOverride, cap: Cap, global: i32) -> El {
    let workspace = entry.workspace;
    let (key, title, presets): (&str, &str, &[i32]) = match cap {
        Cap::Width => ("width", "Single-window width", &WIDTHS),
        Cap::Height => ("height", "Single-window height", &HEIGHTS),
    };
    let current = entry.cap(cap);
    let choices = cap_choices(presets, current);
    let labels: Vec<String> = choices
        .iter()
        .map(|choice| choice.map_or_else(|| "Default".to_owned(), cap_label))
        .collect();
    let selected = choices.iter().position(|choice| *choice == current);
    let description = current.is_none().then(|| {
        (
            format!("Follows Wide displays ({})", cap_label(global)),
            p.muted(),
        )
    });
    controls::setting_row(
        p,
        key,
        title,
        description,
        SegmentedControl::new(&labels, selected)
            .fit()
            .on_pick(move |ui: &mut Ui, index, _: &mut Tx| {
                if let Some(choice) = choices.get(index).copied() {
                    ui.edit(|doc| doc.set_workspace_cap(workspace, cap, choice));
                }
            })
            .build(p.k)
            .key(format!("{key}-picker")),
    )
}

/// `tile_only`: the switch, then the apps that tile and the menu that adds a running one.
fn tile_only_rows(ui: &Ui, p: Paint, entry: &WorkspaceOverride, layer: &mut Vec<El>) -> Vec<El> {
    let workspace = entry.workspace;
    let on = entry.tile_only.is_some();
    let mut rows = vec![controls::toggle_row(
        p,
        "tile-only",
        "Tile only chosen apps",
        Some((
            "Every other app's new windows open floating here".to_owned(),
            p.muted(),
        )),
        on,
        move |ui: &mut Ui| {
            ui.edit(|doc| doc.set_workspace_tile_only(workspace, (!on).then(Vec::new)));
        },
    )];
    let Some(apps) = &entry.tile_only else {
        return rows;
    };
    for (index, bundle_id) in apps.iter().enumerate() {
        let app = bundle_id.clone();
        rows.push(controls::setting_row(
            p,
            &format!("tile-app-{index}"),
            &app_name(ui, bundle_id),
            None,
            controls::quiet_button(p, "remove", "Remove", move |ui: &mut Ui, _| {
                ui.edit(|doc| doc.remove_workspace_tile_app(workspace, &app));
            }),
        ));
    }
    let menu_id = Menu::AddTileApp(workspace);
    let open = ui.menu == Some(menu_id);
    let mut menu = kit_menu(
        format!("tile-app-{workspace}-menu"),
        chip(p, "add", "Add app", open, menu_id),
        open,
    );
    if open {
        let candidates: Vec<_> = ui
            .running
            .iter()
            .filter(|running| {
                !apps
                    .iter()
                    .any(|app| spaceman::config::same_bundle_id(app, &running.bundle_id))
            })
            .map(|running| (running.bundle_id.clone(), running.name.clone()))
            .collect();
        if candidates.is_empty() {
            menu = menu.item(MenuItem::new("No other apps are running").disabled(true));
        }
        for (bundle_id, name) in candidates {
            let lead = controls::icon_or_initial(
                p,
                ui.apps.cached(&bundle_id),
                &name,
                controls::METRICS.icon,
            );
            menu = menu.item(
                MenuItem::new(name)
                    .lead(lead)
                    .on_select(move |ui: &mut Ui| {
                        ui.menu = None;
                        ui.edit(|doc| doc.add_workspace_tile_app(workspace, &bundle_id));
                    }),
            );
        }
    }
    rows.push(controls::setting_row(
        p,
        "tile-app-add",
        "Tiled apps",
        apps.is_empty()
            .then(|| ("No app tiles here yet".to_owned(), p.muted())),
        menu.build(p.k, layer),
    ));
    rows
}

/// Workspaces without their own settings yet: 1-10, then the named ones the file uses.
fn add_candidates(ui: &Ui, overrides: &[WorkspaceOverride]) -> Vec<WorkspaceId> {
    WorkspaceId::numbered()
        .chain(ui.doc.named_workspaces())
        .filter(|workspace| !overrides.iter().any(|entry| entry.workspace == *workspace))
        .collect()
}

fn add_row(ui: &Ui, p: Paint, overrides: &[WorkspaceOverride], layer: &mut Vec<El>) -> El {
    let open = ui.menu == Some(Menu::AddWorkspaceOverride);
    let trigger = controls::quiet_button(p, "add", "Add workspace", |ui: &mut Ui, _| {
        ui.menu = if ui.menu == Some(Menu::AddWorkspaceOverride) {
            None
        } else {
            Some(Menu::AddWorkspaceOverride)
        };
    });
    let mut menu = KitMenu::new("workspace-add-menu")
        .trigger(trigger)
        .placement(Placement::BottomEnd)
        .gutter(4.0)
        .min_width(MENU_W)
        .open(open)
        .on_close(|ui: &mut Ui| ui.menu = None);
    if open {
        let layout = ui.doc.layout();
        for workspace in add_candidates(ui, overrides) {
            menu = menu.item(MenuItem::new(format!("Workspace {workspace}")).on_select(
                move |ui: &mut Ui| {
                    ui.menu = None;
                    ui.edit(|doc| doc.add_workspace_override(workspace, layout));
                },
            ));
        }
    }
    controls::setting_row(
        p,
        "add-workspace",
        "Workspace settings",
        Some((
            "A workspace's own layout and lone-window size".to_owned(),
            p.muted(),
        )),
        menu.build(p.k, layer),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Doc;

    #[test]
    fn workspace_overrides_round_trip_and_drop_empty_entries() {
        let three = WorkspaceId::new(3).unwrap();
        let mut doc = Doc::parse("# Keep me.\nversion = 1\n");
        doc.add_workspace_override(three, LayoutMode::Dwindle);
        doc.set_workspace_layout(three, Some(LayoutMode::Columns));
        doc.set_workspace_cap(three, Cap::Width, Some(1680));
        doc.set_workspace_cap(three, Cap::Height, Some(0));
        let source = doc.source();
        let config = spaceman::config::Config::parse(&source).unwrap();
        assert_eq!(config.layout_for(three), LayoutMode::Columns);
        assert_eq!(config.spacing_for(three).single_window_max_width, 1680);
        assert_eq!(
            doc.workspace_overrides(),
            vec![WorkspaceOverride {
                workspace: three,
                layout: Some(LayoutMode::Columns),
                width: Some(1680),
                height: Some(0),
                tile_only: None,
            }]
        );

        doc.set_workspace_layout(three, None);
        doc.set_workspace_cap(three, Cap::Width, None);
        assert_eq!(doc.workspace_overrides().len(), 1);
        doc.set_workspace_cap(three, Cap::Height, None);
        assert!(doc.workspace_overrides().is_empty());
        let source = doc.source();
        assert!(!source.contains("workspace_settings"), "{source}");
        assert!(source.contains("# Keep me."), "{source}");

        doc.add_workspace_override(three, LayoutMode::Columns);
        doc.remove_workspace_override(three);
        assert!(doc.workspace_overrides().is_empty());
    }

    #[test]
    fn cap_choices_keep_a_custom_size() {
        assert_eq!(cap_choices(&WIDTHS, None).len(), 5);
        let choices = cap_choices(&WIDTHS, Some(1600));
        assert_eq!(choices.last(), Some(&Some(1600)));
    }

    #[test]
    fn per_workspace_sections_render() {
        let p = Paint::new(true, 2.0);
        let mut ui = crate::playground::blank_fixture();
        ui.menu = Some(Menu::AddWorkspaceOverride);
        assert_eq!(sections(&ui, p, &mut Vec::new()).len(), 1);
        ui.doc
            .add_workspace_override(WorkspaceId::new(2).unwrap(), LayoutMode::Columns);
        assert_eq!(sections(&ui, p, &mut Vec::new()).len(), 2);
    }

    #[test]
    fn tile_only_round_trips_and_keeps_an_emptied_list() {
        let three = WorkspaceId::new(3).unwrap();
        let mut doc = Doc::parse("# Keep me.\nversion = 1\n");
        doc.set_workspace_tile_only(three, Some(Vec::new()));
        doc.add_workspace_tile_app(three, "com.mitchellh.ghostty");
        doc.add_workspace_tile_app(three, "com.mitchellh.Ghostty");
        doc.add_workspace_tile_app(three, "dev.zed.Zed");
        let source = doc.source();
        assert!(source.contains("# Keep me."), "{source}");
        let config = spaceman::config::Config::parse(&source).unwrap();
        assert!(!config.floats_unlisted(three, "dev.zed.Zed"));
        assert!(config.floats_unlisted(three, "com.apple.Safari"));
        assert_eq!(
            doc.workspace_overrides()[0].tile_only,
            Some(vec![
                "com.mitchellh.ghostty".to_owned(),
                "dev.zed.Zed".to_owned()
            ])
        );

        // Removing the last app still floats everything; only the switch tiles every app again.
        doc.remove_workspace_tile_app(three, "com.mitchellh.ghostty");
        doc.remove_workspace_tile_app(three, "dev.zed.Zed");
        assert_eq!(doc.workspace_overrides()[0].tile_only, Some(Vec::new()));
        doc.set_workspace_tile_only(three, None);
        assert!(doc.workspace_overrides().is_empty());
        assert!(!doc.source().contains("workspace_settings"));
    }
}
