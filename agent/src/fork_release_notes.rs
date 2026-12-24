//! My Spaceman (MY-142): the release notes sheet, opened from the sidebar's foot. The notes are
//! embedded at build time: `fork/RELEASE_NOTES.ko.md` for Korean Settings (written from 0.12.0
//! on, never backfilled) and `fork/CHANGELOG.md` otherwise. Nothing is read or fetched at run
//! time.
//!
//! The notes text is shown as written: its elements carry a [`verbatim`] key, which
//! `fork_i18n::translate_el` skips, so the English-to-Korean table can never rewrite a stray
//! match inside a bullet.

mod parse;

use std::sync::OnceLock;

use parse::{Section, parse as parse_notes};
use rune::{El, ScrollSpec, col, row, text};

use crate::{
    Sheet, Ui,
    controls::{self, ButtonKind, METRICS, ModalWidth, Paint},
    fork_i18n::{ActiveLanguage, active_language},
    playground::{Scene, reset_fixture},
};

const KOREAN: &str = include_str!("../../fork/RELEASE_NOTES.ko.md");
const ENGLISH: &str = include_str!("../../fork/CHANGELOG.md");

/// Keys with this prefix mark text that is not UI chrome and must not be translated.
const VERBATIM: &str = "raw-";
/// The notes' height inside the sheet: with its title and footer the sheet stays inside the
/// smallest Settings window (580 high, less the panel inset and the sheet's clearance).
const NOTES_H: f32 = 320.0;

/// Whether `el` holds release notes text, which Korean Settings leaves as written.
pub fn verbatim(el: &El) -> bool {
    el.key_ref().is_some_and(|key| key.starts_with(VERBATIM))
}

/// The sections of the notes for the language Settings shows.
fn sections(ui: &Ui) -> &'static [Section] {
    static KO: OnceLock<Vec<Section>> = OnceLock::new();
    static EN: OnceLock<Vec<Section>> = OnceLock::new();
    match active_language(ui.doc.language()) {
        ActiveLanguage::Ko => KO.get_or_init(|| parse_notes(KOREAN)),
        ActiveLanguage::En => EN.get_or_init(|| parse_notes(ENGLISH)),
    }
}

/// The sidebar foot's `Release notes` link.
pub fn link(p: Paint) -> El {
    let c = &p.k.c;
    row()
        .key("release-notes")
        .role("button")
        .label("Release notes")
        .h(20.0)
        .px(8.0)
        .center_y()
        .radius(p.k.radius.sm)
        .hover(c.hover)
        .press(c.pressed)
        .focusable(true)
        .focus_ring(2.0, -2.0, c.border_focus)
        .on_press(|ui: &mut Ui| ui.sheet = Some(Sheet::ReleaseNotes))
        .child(
            text("Release notes")
                .key("label")
                .font(p.meta())
                .color(c.text_muted)
                .truncate(),
        )
}

fn section_view(p: Paint, index: usize, section: &Section) -> El {
    let mut heading = row().key("heading").gap(8.0).center_y().child(
        text(section.version.clone())
            .key(format!("{VERBATIM}version"))
            .role("heading")
            .level(3)
            .font(p.tabular(p.label()))
            .color(p.text()),
    );
    if section.version == spaceman::fork::VERSION {
        heading = heading.child(
            text("Installed")
                .key("installed")
                .font(p.tag())
                .color(p.faint()),
        );
    }
    let bullets = section.bullets.iter().enumerate().map(|(n, bullet)| {
        row()
            .key(format!("bullet-{n}"))
            .gap(8.0)
            .child(text("•").key("dot").font(p.description()).color(p.faint()))
            .child(
                text(bullet.clone())
                    .key(format!("{VERBATIM}bullet"))
                    .font(p.description())
                    .color(p.text())
                    .wrap()
                    .grow(1.0)
                    .shrink(),
            )
    });
    col()
        .key(format!("version-{index}"))
        .gap(8.0)
        .child(heading)
        .children(bullets)
}

/// The release notes sheet: versions newest first, scrolling. Escape or Done closes it.
pub fn sheet(ui: &Ui, p: Paint, layer: &mut Vec<El>) {
    let notes = sections(ui)
        .iter()
        .filter(|section| !section.bullets.is_empty())
        .enumerate()
        .map(|(index, section)| section_view(p, index, section));
    let body = col()
        .key("notes")
        .mx(METRICS.row_px)
        .gap(16.0)
        .max_h(NOTES_H)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .children(notes);
    let panel = controls::modal_panel(
        p,
        "release-notes-sheet",
        "Release notes",
        ModalWidth::Medium,
        vec![body],
        vec![controls::button(
            p,
            "done",
            "Done",
            ButtonKind::Primary,
            |ui: &mut Ui, _| ui.close_sheet(),
        )],
    );
    controls::modal_sheet(p, "release-notes", panel, Ui::close_sheet, layer);
}

pub(crate) const SCENES: &[Scene] = &[("release-notes", |ui| {
    reset_fixture(ui, crate::Pane::General);
    ui.sheet = Some(Sheet::ReleaseNotes);
})];

#[cfg(test)]
mod tests {
    use super::*;

    fn check(source: &str) {
        let headings = source.lines().filter(|l| l.starts_with("## ")).count();
        let sections = parse_notes(source);
        assert!(headings > 0);
        assert_eq!(sections.len(), headings, "a `## ` heading did not parse");
        for section in &sections {
            assert!(
                !section.bullets.is_empty(),
                "{} has no bullets",
                section.version
            );
        }
    }

    #[test]
    fn both_real_files_parse_into_sections_with_bullets() {
        check(KOREAN);
        check(ENGLISH);
    }

    #[test]
    fn the_newest_version_is_the_running_one() {
        for source in [KOREAN, ENGLISH] {
            assert_eq!(parse_notes(source)[0].version, spaceman::fork::VERSION);
        }
    }
}
