//! My Spaceman: Layout's Floating windows section. The card a window lifts into the first time
//! it floats, its cap, whether it stays within its tile, and apps' own sizes.

use rune::{El, Tx, row, text};
use rune_kit::{Menu as KitMenu, MenuItem, Placement, SegmentedControl};

use crate::{
    Menu, Ui, apps,
    controls::{self, METRICS, Paint},
    rules::{Doc, FloatSide, FloatSize, FloatSizeEntry, size_label},
};

/// First-float shares of the work area offered; the middle one is the default.
const SHARES: [(&str, (i64, i64)); 3] = [
    ("Small", (60, 65)),
    ("Medium", (72, 78)),
    ("Large", (85, 90)),
];
/// First-float caps offered; the middle one is the default.
const CAPS: [(i64, i64); 3] = [(1280, 800), (1600, 1000), (1920, 1200)];
/// Sizes an app can be given.
const APP_SIZES: [FloatSize; 5] = [
    [FloatSide::Percent(50), FloatSide::Percent(60)],
    [FloatSide::Percent(70), FloatSide::Percent(80)],
    [FloatSide::Points(1200), FloatSide::Points(800)],
    [FloatSide::Points(1400), FloatSide::Points(900)],
    [FloatSide::Points(1600), FloatSide::Points(1000)],
];
/// The size a newly added app starts with.
const NEW_APP_SIZE: FloatSize = APP_SIZES[3];
const MENU_W: f32 = 200.0;

/// Labeled width and height pairs a picker offers.
type PairOptions = Vec<(String, (i64, i64))>;

pub(super) fn section(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    let doc = &ui.doc;
    let share = doc.float_size_percent();
    let cap = doc.float_max_size();
    let shares: PairOptions = SHARES
        .iter()
        .map(|(label, pair)| ((*label).to_owned(), *pair))
        .collect();
    let caps: PairOptions = CAPS.iter().map(|pair| (points(*pair), *pair)).collect();
    let mut rows = vec![
        controls::setting_row(
            p,
            "float-share",
            "First float size",
            Some((
                format!("{} × {}% of the screen", share.0, share.1),
                p.muted(),
            )),
            pair_picker(
                p,
                "float-share-picker",
                shares,
                share,
                percent,
                Doc::set_float_size_percent,
            ),
        ),
        controls::setting_row(
            p,
            "float-cap",
            "Largest first float",
            None,
            pair_picker(
                p,
                "float-cap-picker",
                caps,
                cap,
                points,
                Doc::set_float_max_size,
            ),
        ),
        controls::toggle_row(
            p,
            "float-clamp",
            "Stay within the tile",
            Some(("No larger than the tile it leaves".to_owned(), p.muted())),
            doc.float_clamp_to_tile(),
            |ui: &mut Ui| {
                let on = !ui.doc.float_clamp_to_tile();
                ui.edit(|doc| doc.set_float_clamp_to_tile(on));
            },
        ),
    ];
    rows.extend(
        doc.float_sizes()
            .iter()
            .map(|entry| app_row(ui, p, entry, layer)),
    );
    rows.push(add_row(ui, p, layer));
    controls::section_with(
        p,
        "floating",
        "Floating windows",
        controls::caption(p, "Option-Shift-Space and new floats"),
        rows,
    )
}

fn percent(pair: (i64, i64)) -> String {
    format!("{} × {}%", pair.0, pair.1)
}

fn points(pair: (i64, i64)) -> String {
    format!("{} × {}", pair.0, pair.1)
}

/// The presets, plus the file's own pair when it holds another.
fn pair_options(
    mut options: PairOptions,
    current: (i64, i64),
    label: fn((i64, i64)) -> String,
) -> (PairOptions, usize) {
    if !options.iter().any(|(_, pair)| *pair == current) {
        options.push((label(current), current));
    }
    let selected = options
        .iter()
        .position(|(_, pair)| *pair == current)
        .unwrap_or(0);
    (options, selected)
}

fn pair_picker(
    p: Paint,
    key: &str,
    presets: PairOptions,
    current: (i64, i64),
    label: fn((i64, i64)) -> String,
    apply: fn(&mut Doc, (i64, i64)),
) -> El {
    let (options, selected) = pair_options(presets, current, label);
    let labels: Vec<String> = options.iter().map(|(label, _)| label.clone()).collect();
    let pairs: Vec<(i64, i64)> = options.iter().map(|(_, pair)| *pair).collect();
    SegmentedControl::new(&labels, Some(selected))
        .fit()
        .on_pick(move |ui: &mut Ui, index, _: &mut Tx| {
            if let Some(pair) = pairs.get(index).copied() {
                ui.edit(|doc| apply(doc, pair));
            }
        })
        .build(p.k)
        .key(key)
}

pub(super) fn app_name(ui: &Ui, bundle_id: &str) -> String {
    ui.apps
        .cached(bundle_id)
        .map_or_else(|| apps::fallback_name(bundle_id), |app| app.name.clone())
}

impl Ui {
    /// Opens or closes one of the Floating windows menus, refreshing running apps for Add.
    fn toggle_float_menu(&mut self, menu: Menu) {
        if self.menu == Some(menu) {
            self.menu = None;
            return;
        }
        if matches!(menu, Menu::AddFloatSize | Menu::AddTileApp(_)) {
            self.running = if self.fixture {
                apps::fixture_running()
            } else {
                apps::running()
            };
            for app in &self.running {
                self.apps.get(&app.bundle_id);
            }
        }
        self.menu = Some(menu);
    }
}

/// A menu trigger showing the current value, styled like Workspaces' launch chip.
pub(super) fn chip(p: Paint, key: &str, label: &str, open: bool, menu: Menu) -> El {
    let c = &p.k.c;
    row()
        .key(key)
        .role("button")
        .label(label.to_owned())
        .h(METRICS.row_h_compact)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(p.k.radius.md)
        .fill(if open { c.hover } else { c.layer_02 })
        .hover(c.hover)
        .press(c.pressed)
        .focusable(true)
        .focus_ring(2.0, -2.0, c.border_focus)
        .on_press(move |ui: &mut Ui| ui.toggle_float_menu(menu))
        .child(
            text(label.to_owned())
                .key("value")
                .font(p.row_title())
                .color(p.text()),
        )
        .child(rune::icon(p.k.glyph.chevron_down, 12.0).color(c.icon_muted))
}

pub(super) fn kit_menu(key: String, trigger: El, open: bool) -> KitMenu {
    KitMenu::new(key)
        .trigger(trigger)
        .placement(Placement::BottomEnd)
        .gutter(4.0)
        .min_width(MENU_W)
        .open(open)
        .on_close(|ui: &mut Ui| ui.menu = None)
}

fn app_row(ui: &Ui, p: Paint, entry: &FloatSizeEntry, layer: &mut Vec<El>) -> El {
    let index = entry.index;
    let current = entry.size;
    let menu_id = Menu::FloatSize(index);
    let open = ui.menu == Some(menu_id);
    let label = current.map_or_else(|| "Custom".to_owned(), size_label);
    let mut menu = kit_menu(
        format!("float-size-{index}-menu"),
        chip(p, "size", &label, open, menu_id),
        open,
    );
    if open {
        for size in APP_SIZES {
            menu = menu.item(
                MenuItem::new(size_label(size))
                    .checked(current == Some(size))
                    .on_select(move |ui: &mut Ui| {
                        ui.menu = None;
                        ui.edit(|doc| doc.set_float_size(index, size));
                    }),
            );
        }
        menu = menu
            .separator()
            .item(MenuItem::new("Remove").on_select(move |ui: &mut Ui| {
                ui.menu = None;
                ui.edit(|doc| doc.remove_float_size(index));
            }));
    }
    let description = entry
        .title_filter
        .as_ref()
        .map(|filter| (format!("Windows titled “{filter}”"), p.muted()));
    controls::setting_row(
        p,
        &format!("float-app-{index}"),
        &app_name(ui, &entry.bundle_id),
        description,
        menu.build(p.k, layer),
    )
}

/// Running apps without an app-wide size yet.
fn add_candidates(ui: &Ui) -> Vec<(String, String)> {
    let sized = ui.doc.float_sizes();
    ui.running
        .iter()
        .filter(|app| {
            !sized.iter().any(|entry| {
                entry.title_filter.is_none()
                    && spaceman::config::same_bundle_id(&entry.bundle_id, &app.bundle_id)
            })
        })
        .map(|app| (app.bundle_id.clone(), app.name.clone()))
        .collect()
}

fn add_row(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    let open = ui.menu == Some(Menu::AddFloatSize);
    let mut menu = kit_menu(
        "float-add-menu".to_owned(),
        chip(p, "add", "Add app", open, Menu::AddFloatSize),
        open,
    );
    if open {
        let candidates = add_candidates(ui);
        if candidates.is_empty() {
            menu = menu.item(MenuItem::new("No other apps are running").disabled(true));
        }
        for (bundle_id, name) in candidates {
            let lead =
                controls::icon_or_initial(p, ui.apps.cached(&bundle_id), &name, METRICS.icon);
            menu = menu.item(
                MenuItem::new(name)
                    .lead(lead)
                    .on_select(move |ui: &mut Ui| {
                        ui.menu = None;
                        ui.edit(|doc| doc.add_float_size(&bundle_id, NEW_APP_SIZE));
                    }),
            );
        }
    }
    controls::setting_row(
        p,
        "float-add",
        "App sizes",
        Some(("An app's own first-float size".to_owned(), p.muted())),
        menu.build(p.k, layer),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_options_add_the_files_own_pair() {
        let presets: Vec<_> = CAPS.iter().map(|pair| (points(*pair), *pair)).collect();
        let (options, selected) = pair_options(presets.clone(), (1600, 1000), points);
        assert_eq!((options.len(), selected), (3, 1));
        let (options, selected) = pair_options(presets, (1500, 900), points);
        assert_eq!(options.len(), 4);
        assert_eq!(options[selected], ("1500 × 900".to_owned(), (1500, 900)));
    }

    #[test]
    fn settings_edit_the_float_keys_and_app_sizes() {
        let mut doc = Doc::parse("# Keep me.\nversion = 1\n");
        assert_eq!(doc.float_size_percent(), (72, 78));
        doc.set_float_size_percent((85, 90));
        doc.set_float_max_size((1920, 1200));
        doc.set_float_clamp_to_tile(true);
        doc.add_float_size("com.mitchellh.ghostty", NEW_APP_SIZE);
        doc.add_float_size("com.apple.finder", APP_SIZES[0]);
        doc.set_float_size(0, APP_SIZES[4]);
        let source = doc.source();
        assert!(source.contains("# Keep me."), "{source}");
        let config = spaceman::config::Config::parse(&source).unwrap();
        assert!(config.float_sizing().default_lift().clamp_to_tile);
        assert_eq!(doc.float_size_percent(), (85, 90));
        assert_eq!(doc.float_max_size(), (1920, 1200));
        let entries = doc.float_sizes();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].size, Some(APP_SIZES[4]));
        assert_eq!(entries[1].size, Some(APP_SIZES[0]));
        assert!(source.contains("size = [\"50%\", \"60%\"]"), "{source}");

        doc.remove_float_size(0);
        doc.remove_float_size(0);
        doc.set_float_size_percent((72, 78));
        doc.set_float_max_size((1600, 1000));
        doc.set_float_clamp_to_tile(false);
        let source = doc.source();
        assert!(!source.contains("float"), "{source}");
        assert!(!source.contains("[settings]"), "{source}");
    }

    #[test]
    fn floating_section_renders_with_menus_open() {
        let p = Paint::new(true, 2.0);
        let mut ui = crate::playground::blank_fixture();
        ui.doc.add_float_size("com.mitchellh.ghostty", NEW_APP_SIZE);
        let _ = section(&ui, p, &mut Vec::new());
        ui.toggle_float_menu(Menu::AddFloatSize);
        let _ = section(&ui, p, &mut Vec::new());
        ui.toggle_float_menu(Menu::FloatSize(0));
        assert_eq!(ui.menu, Some(Menu::FloatSize(0)));
        let _ = section(&ui, p, &mut Vec::new());
    }
}
