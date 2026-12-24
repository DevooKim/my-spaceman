//! Which of an app's windows a rule is for: the sheet that sets a rule's `title_contains` (or, My
//! Spaceman, exact `title`) filter, and the Add menu that opens it. An app can have a rule for
//! every window and any number for the windows a filter picks out, so Safari's Work windows open
//! on one workspace and its Claude windows on another.
//!
//! The field starts empty, or with the filter the rule already has in config.toml. My Spaceman:
//! the sheet also offers the app's open windows' titles to pick from (`fork_title_picker`, which
//! holds the privacy rules for them); nothing here reads or stores one.

use rune::{El, TextEdit, Tx};
use rune_kit::TextInput;

use super::fork_title_picker::{self, OpenTitles};
use crate::{
    Sheet, Ui, apps,
    controls::{self, ButtonKind, ModalWidth, Paint},
    rules::{Doc, Place, Rule, TitleFilter, TitleMatch},
};

pub(super) const SAFARI: &str = "com.apple.Safari";
/// The filter field, wide enough for a few words.
const FIELD_W: f32 = 180.0;

/// A rule's title filter while its sheet is open. The text being typed is `Ui::title_filter`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterDraft {
    pub bundle_id: String,
    pub place: Place,
    /// The rule on the map being changed; `None` adds a rule.
    pub editing: Option<Rule>,
    /// My Spaceman: whether the field writes `title_contains` or `title`.
    pub kind: TitleMatch,
    /// My Spaceman: the app's open windows' titles, read as the sheet opened.
    pub titles: OpenTitles,
}

impl FilterDraft {
    /// The rule that already answers for these windows. A second one could never match, so the
    /// sheet won't add it.
    fn taken(&self, doc: &Doc, filter: Option<TitleFilter<'_>>) -> Option<Rule> {
        let except = self.editing.as_ref().map(|rule| rule.index);
        doc.rule_matching(&self.bundle_id, filter, except)
    }
}

/// The bundle IDs with a rule of any kind.
pub(super) fn ruled_apps(doc: &Doc) -> Vec<String> {
    doc.rules()
        .into_iter()
        .filter_map(|rule| rule.bundle_id)
        .collect()
}

/// What the field holds: the filter, or `None` for every window whichever `kind` is chosen.
fn typed(ui: &Ui, kind: TitleMatch) -> Option<TitleFilter<'_>> {
    let filter = ui.title_filter.text.trim();
    (!filter.is_empty()).then_some((kind, filter))
}

impl Ui {
    /// Opens the Add menu of `place` with every running app. None is left out for having a
    /// rule: that hid Safari from every workspace but one.
    pub fn open_add_menu(&mut self, place: Place) {
        self.running = if self.fixture {
            apps::fixture_running()
        } else {
            apps::running()
        };
        for app in &self.running {
            self.apps.get(&app.bundle_id);
        }
        self.menu = Some(crate::Menu::Add(place));
    }

    /// Adds a running app to `place`. An app with no rule gets one for every window at once; an
    /// app that has a rule gets the sheet, to say which windows this one is for.
    pub fn add_app(&mut self, bundle_id: &str, place: Place) {
        self.menu = None;
        if ruled_apps(&self.doc)
            .iter()
            .any(|id| spaceman::config::same_bundle_id(id, bundle_id))
        {
            self.open_filter(bundle_id.to_owned(), place, None);
        } else {
            let bundle_id = bundle_id.to_owned();
            self.edit(move |doc| doc.add_rule(&bundle_id, None, place));
        }
    }

    /// Opens the sheet on a rule from the map, with the filter config.toml has for it.
    pub fn edit_filter(&mut self, rule: &Rule) {
        let Some(bundle_id) = rule.bundle_id.clone() else {
            return;
        };
        self.open_filter(bundle_id, rule.place, Some(rule.clone()));
    }

    /// Opens the sheet with the rule's own filter, and (My Spaceman) starts reading the app's
    /// open windows' titles, each time it opens.
    fn open_filter(&mut self, bundle_id: String, place: Place, editing: Option<Rule>) {
        self.menu = None;
        self.drag = None;
        let (kind, filter) = editing
            .as_ref()
            .and_then(Rule::title_match)
            .unwrap_or((TitleMatch::Contains, ""));
        self.title_filter = TextEdit::new(filter);
        let titles = if self.fixture {
            fork_title_picker::fixture()
        } else {
            fork_title_picker::read(&bundle_id, self.waker.clone())
        };
        self.sheet = Some(Sheet::Filter(FilterDraft {
            bundle_id,
            place,
            editing,
            kind,
            titles,
        }));
    }

    /// Saves the sheet: a new rule, or the edited rule's filter set or cleared. Nothing is
    /// written while another rule already answers for the same windows.
    pub fn commit_filter(&mut self) {
        let Some(Sheet::Filter(draft)) = self.sheet.clone() else {
            return;
        };
        let text = typed(self, draft.kind).map(|(_, text)| text.to_owned());
        let filter = text.as_deref().map(|text| (draft.kind, text));
        if draft.taken(&self.doc, filter).is_some() {
            return;
        }
        self.sheet = None;
        self.title_filter = TextEdit::default();
        match draft.editing {
            Some(rule) => {
                if !rule.has_title_filter(filter, false) {
                    self.try_edit(|doc| doc.set_title_filter_matching(&rule, filter));
                }
            }
            None => self.edit(|doc| doc.add_rule(&draft.bundle_id, filter, draft.place)),
        }
    }
}

/// "Safari on workspace 2", "Stickies pinned".
fn heading(name: &str, place: Place) -> String {
    match place {
        Place::Workspace(workspace) => format!("{name} on workspace {workspace}"),
        Place::Float => format!("{name} floating"),
        Place::Pin => format!("{name} pinned"),
        Place::Tile => format!("{name} tiled"),
        Place::Ignore => format!("{name} ignored"),
    }
}

/// The filter sheet: one row, its field ready to type in. Return saves, Escape cancels.
pub fn sheet(ui: &Ui, draft: &FilterDraft, p: Paint, layer: &mut Vec<El>) {
    let name = ui.apps.cached(&draft.bundle_id).map_or_else(
        || apps::fallback_name(&draft.bundle_id),
        |app| app.name.clone(),
    );
    let filter = typed(ui, draft.kind);
    let taken = draft.taken(&ui.doc, filter).is_some();
    // The row says what the rule covers as it stands.
    let covers = match (taken, filter.is_some()) {
        (true, false) => "Every window already has a rule",
        (true, true) => "These windows already have a rule",
        (false, false) => "Every window",
        (false, true) => "Only matching windows",
    };
    let field = TextInput::new(&ui.title_filter)
        .label("Title")
        .placeholder("Any title")
        .width(Some(FIELD_W))
        .on_edit(|ui: &mut Ui| &mut ui.title_filter)
        .on_submit(|ui: &mut Ui, _: &mut Tx| ui.commit_filter())
        .build(p.k)
        .key("title-filter");
    let row = controls::setting_row(
        p,
        "title-contains",
        "Title",
        Some((covers.to_owned(), p.muted())),
        field,
    );
    let confirm = if draft.editing.is_some() {
        "Save"
    } else {
        "Add"
    };
    let panel = controls::modal_panel(
        p,
        "filter-sheet",
        &heading(&name, draft.place),
        ModalWidth::Narrow,
        // My Spaceman: the contains/exact choice, and the open windows to pick a title from.
        vec![
            controls::card(
                p,
                "card",
                vec![row, fork_title_picker::match_row(p, draft.kind)],
            ),
            fork_title_picker::open_windows(p, &draft.titles),
        ],
        vec![
            controls::button(
                p,
                "cancel",
                "Cancel",
                ButtonKind::Secondary,
                |ui: &mut Ui, _| {
                    ui.close_sheet();
                },
            ),
            controls::button_enabled(
                p,
                "confirm",
                confirm,
                ButtonKind::Primary,
                !taken,
                |ui: &mut Ui, _| ui.commit_filter(),
            ),
        ],
    );
    controls::modal_sheet(p, "filter", panel, Ui::close_sheet, layer);
}

/// My Spaceman: Safari's exact-title float rule, opened from its chip menu, for stills.
pub(super) fn fixture_exact_sheet(ui: &mut Ui) {
    let exact = Some((TitleMatch::Exact, "Claude"));
    ui.apps.get(SAFARI);
    ui.edit(|doc| doc.add_rule(SAFARI, exact, Place::Float));
    if let Some(rule) = ui.doc.rule_matching(SAFARI, exact, None) {
        ui.edit_filter(&rule);
    }
}

/// Safari being added to workspace 3 with `filter` typed, for stills.
pub(super) fn fixture_sheet(ui: &mut Ui, filter: &str) {
    ui.apps.get(SAFARI);
    ui.add_app(SAFARI, Place::Workspace(spaceman::WorkspaceId::THREE));
    ui.title_filter = TextEdit::new(filter);
}
