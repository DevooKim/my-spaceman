//! My Spaceman (MY-141): the title filter sheet's contains/exact choice, and the titles of the
//! app's open windows it offers to pick from.
//!
//! This is the one place Settings reads a live window title, the narrow exception to AGENTS.md's
//! title rule:
//! - read once each time the sheet opens, for the sheet's one app, on a short-lived helper
//!   thread (`spaceman::macos::fork_window_titles`) that opens and drops its own app handles;
//!   never polled, never retried;
//! - held only in the open sheet's `FilterDraft` and dropped with it;
//! - never logged (`OpenTitles`' `Debug` prints a count), sent over `control.sock`, or written
//!   anywhere. Only the text left in the field is saved, as the rule in config.toml.
//!
//! Fixtures and scenes use the invented titles in [`fixture`], never live ones.

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use rune::{El, ScrollSpec, TextEdit, Tx, col, text};
use rune_kit::SegmentedControl;

use crate::{
    Sheet, Ui,
    controls::{self, METRICS, Paint},
    rules::TitleMatch,
};

/// The most titles the sheet offers.
pub const CAP: usize = 12;
/// The list shows four and a half rows and scrolls the rest, so the sheet fits the smallest
/// window and the half row says there is more.
const LIST_H: f32 = 4.5 * METRICS.row_h;

/// The helper thread's answer: the tidied titles, or `None` when they couldn't be read.
type Answer = Option<Vec<String>>;

/// Where the helper thread leaves its answer for `poll`.
#[derive(Clone, Default)]
pub struct Slot(Arc<Mutex<Option<Answer>>>);

impl Slot {
    fn put(&self, answer: Answer) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
    }

    fn take(&self) -> Option<Answer> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl PartialEq for Slot {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Slot {}

/// What the sheet knows of the app's open windows.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum OpenTitles {
    /// Being read.
    Loading(Slot),
    /// At least one title, tidied (see [`tidy`]).
    Titles(Vec<String>),
    /// None open, Accessibility not granted, or the app didn't answer.
    #[default]
    None,
}

/// Redacted: a title must never reach a log through `{:?}` of a sheet.
impl fmt::Debug for OpenTitles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenTitles::Loading(_) => f.write_str("Loading"),
            OpenTitles::Titles(titles) => write!(f, "Titles(<{} redacted>)", titles.len()),
            OpenTitles::None => f.write_str("None"),
        }
    }
}

impl From<Answer> for OpenTitles {
    fn from(answer: Answer) -> Self {
        match answer {
            Some(titles) if !titles.is_empty() => OpenTitles::Titles(titles),
            _ => OpenTitles::None,
        }
    }
}

/// The titles worth offering: no blank ones, each once, in the app's order, at most [`CAP`].
pub fn tidy(titles: Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for title in titles {
        if kept.len() == CAP {
            break;
        }
        if !title.trim().is_empty() && !kept.contains(&title) {
            kept.push(title);
        }
    }
    kept
}

/// Starts reading `bundle_id`'s window titles off the main thread; the waker runs `poll` when
/// they land. Without a waker (tests, a window not yet set up) nothing is read.
pub fn read(bundle_id: &str, waker: Option<rune::Waker>) -> OpenTitles {
    let Some(waker) = waker else {
        return OpenTitles::None;
    };
    let slot = Slot::default();
    let landing = slot.clone();
    let bundle_id = bundle_id.to_owned();
    let spawned = std::thread::Builder::new()
        .name("title-picker".into())
        .spawn(move || {
            landing.put(live_titles(&bundle_id).map(tidy));
            waker();
        });
    match spawned {
        Ok(_) => OpenTitles::Loading(slot),
        Err(_) => OpenTitles::None,
    }
}

#[cfg(target_os = "macos")]
fn live_titles(bundle_id: &str) -> Option<Vec<String>> {
    spaceman::macos::fork_window_titles::window_titles(bundle_id)
}

#[cfg(not(target_os = "macos"))]
fn live_titles(_bundle_id: &str) -> Option<Vec<String>> {
    None
}

/// Invented titles for scenes and tests.
pub fn fixture() -> OpenTitles {
    OpenTitles::Titles(
        [
            "Docs — Quarterly plan",
            "Work — Project board",
            "Claude",
            "A long article title that runs well past the width of this sheet and keeps on going",
            "Reading list",
            "Start Page",
        ]
        .map(str::to_owned)
        .to_vec(),
    )
}

/// The open sheet showing `titles`, for stills.
pub(super) fn fixture_state(ui: &mut Ui, titles: OpenTitles) {
    if let Some(Sheet::Filter(draft)) = &mut ui.sheet {
        draft.titles = titles;
    }
}

/// Hands landed titles to the open sheet.
pub fn poll(ui: &mut Ui) -> bool {
    let Some(Sheet::Filter(draft)) = &mut ui.sheet else {
        return false;
    };
    let OpenTitles::Loading(slot) = &draft.titles else {
        return false;
    };
    let Some(answer) = slot.take() else {
        return false;
    };
    draft.titles = answer.into();
    true
}

impl Ui {
    /// Sets the open sheet's contains/exact choice.
    pub fn set_title_match(&mut self, kind: TitleMatch) {
        if let Some(Sheet::Filter(draft)) = &mut self.sheet {
            draft.kind = kind;
        }
    }
}

/// The contains/exact choice, as a row under the field.
pub(super) fn match_row(p: Paint, kind: TitleMatch) -> El {
    let selected = TitleMatch::ALL.iter().position(|each| *each == kind);
    let picker = SegmentedControl::new(&TitleMatch::ALL.map(TitleMatch::label), selected)
        .label("Match")
        .fit()
        .on_pick(|ui: &mut Ui, index, _: &mut Tx| {
            if let Some(kind) = TitleMatch::ALL.get(index) {
                ui.set_title_match(*kind);
            }
        })
        .build(p.k)
        .key("title-match-picker");
    controls::setting_row(p, "title-match", "Match", None, picker)
}

/// The open windows' titles under their label, each putting itself in the field; or one quiet
/// caption while they are read or when there are none.
pub(super) fn open_windows(p: Paint, titles: &OpenTitles) -> El {
    let titles = match titles {
        OpenTitles::Titles(titles) => titles,
        OpenTitles::Loading(_) => {
            let note = controls::caption(p, "Reading…");
            return controls::section_header(p, "Open windows", Some(note)).key("open-windows");
        }
        OpenTitles::None => {
            let note = controls::caption(p, "None to show");
            return controls::section_header(p, "Open windows", Some(note)).key("open-windows");
        }
    };
    let rows = titles
        .iter()
        .enumerate()
        .map(|(index, title)| {
            let pick = title.clone();
            controls::row_frame(&format!("open-window-{index}"), false)
                .role("button")
                .label(title.clone())
                .press(p.k.c.pressed)
                .focusable(true)
                .focus_ring(2.0, -2.0, p.k.c.border_focus)
                .on_press(move |ui: &mut Ui| ui.title_filter = TextEdit::new(&pick))
                .child(
                    text(title.clone())
                        .key("title")
                        .font(p.row_title())
                        .color(p.text())
                        .truncate()
                        .shrink(),
                )
        })
        .collect();
    col()
        .key("open-windows")
        .gap(METRICS.label_gap)
        .child(controls::section_header(p, "Open windows", None))
        .child(
            controls::card(p, "card", rows)
                .max_h(LIST_H)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_drops_blanks_and_repeats_and_caps_in_order() {
        let mut titles = vec![
            String::new(),
            "Inbox".to_owned(),
            "  ".to_owned(),
            "Inbox".to_owned(),
            "inbox".to_owned(),
        ];
        titles.extend((0..20).map(|n| format!("Tab {n}")));
        let kept = tidy(titles);
        assert_eq!(kept.len(), CAP);
        assert_eq!(&kept[..3], ["Inbox", "inbox", "Tab 0"]);
        assert_eq!(kept.last().map(String::as_str), Some("Tab 9"));
    }

    #[test]
    fn an_empty_or_unreadable_answer_is_none() {
        assert_eq!(OpenTitles::from(None), OpenTitles::None);
        assert_eq!(OpenTitles::from(Some(Vec::new())), OpenTitles::None);
        assert_eq!(
            OpenTitles::from(Some(vec!["Inbox".to_owned()])),
            OpenTitles::Titles(vec!["Inbox".to_owned()])
        );
    }

    #[test]
    fn debug_never_prints_a_title() {
        let titles = OpenTitles::Titles(vec!["Secret plan".to_owned(), "Bank".to_owned()]);
        let printed = format!("{titles:?} {titles:#?}");
        assert!(
            !printed.contains("Secret") && !printed.contains("Bank"),
            "{printed}"
        );
        assert!(printed.contains("2 redacted"), "{printed}");
    }

    #[test]
    fn landed_titles_reach_only_the_open_sheet() {
        let mut ui = Ui::new(crate::rules::Doc::parse("version = 1\n"), None);
        let slot = Slot::default();
        ui.sheet = Some(Sheet::Filter(super::super::FilterDraft {
            bundle_id: super::super::filter::SAFARI.to_owned(),
            place: crate::rules::Place::Float,
            editing: None,
            kind: TitleMatch::Contains,
            titles: OpenTitles::Loading(slot.clone()),
        }));
        assert!(!poll(&mut ui), "nothing landed yet");
        slot.put(Some(vec!["Inbox".to_owned()]));
        assert!(poll(&mut ui));
        let Some(Sheet::Filter(draft)) = &ui.sheet else {
            panic!("the sheet stays open");
        };
        assert_eq!(draft.titles, OpenTitles::Titles(vec!["Inbox".to_owned()]));
        // Closing the sheet drops them.
        ui.close_sheet();
        assert!(ui.sheet.is_none());
    }
}
