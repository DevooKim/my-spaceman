use std::collections::{BTreeMap, BTreeSet, HashSet};

use rune::El;
use spaceman::config::SettingsLanguage;

use super::*;
use crate::{
    controls::Paint,
    panes,
    playground::{blank_fixture, scenes},
};

#[test]
fn table_has_no_empty_entries_or_duplicate_english_keys() {
    let mut seen = HashSet::new();
    for &(en, ko) in ko::TABLE {
        assert!(!en.trim().is_empty(), "empty English key in TABLE");
        assert!(
            !ko.trim().is_empty(),
            "empty Korean translation for key {en:?}"
        );
        assert!(seen.insert(en), "duplicate English key in TABLE: {en:?}");
    }
}

#[test]
fn language_resolution_follows_setting_and_system_locale() {
    assert_eq!(
        resolve_with(SettingsLanguage::Ko, false),
        ActiveLanguage::Ko
    );
    assert_eq!(resolve_with(SettingsLanguage::Ko, true), ActiveLanguage::Ko);
    assert_eq!(
        resolve_with(SettingsLanguage::En, false),
        ActiveLanguage::En
    );
    assert_eq!(resolve_with(SettingsLanguage::En, true), ActiveLanguage::En);
    assert_eq!(
        resolve_with(SettingsLanguage::System, true),
        ActiveLanguage::Ko
    );
    assert_eq!(
        resolve_with(SettingsLanguage::System, false),
        ActiveLanguage::En
    );

    assert!(is_korean_locale_tag("ko"));
    assert!(is_korean_locale_tag("ko-KR"));
    assert!(is_korean_locale_tag("ko-Kore-KR"));
    assert!(is_korean_locale_tag("ko_KR.UTF-8"));
    assert!(!is_korean_locale_tag("en-US"));
    assert!(!is_korean_locale_tag("en-KR"));
    assert!(!is_korean_locale_tag("ja-JP"));
}

#[test]
fn dynamic_patterns_translate_all_formatted_strings() {
    let cases = [
        ("Version 0.8.2 (0.3.11)", "버전 0.8.2 (0.3.11)"),
        ("Spaceman 0.3.3 is ready", "Spaceman 0.3.3 설치 준비됨"),
        ("Spaceman 0.3.3 is on Dev", "Spaceman 0.3.3 (개발 채널)"),
        ("Switch to Dev", "개발 채널로 전환"),
        (
            "Requires Accessibility permission",
            "손쉬운 사용 권한이 필요합니다",
        ),
        ("72 × 78% of the screen", "화면의 72 × 78%"),
        ("Windows titled “Downloads”", "제목이 “Downloads”인 창"),
        ("Follows New windows (Scroll)", "새 창 설정 따름 (스크롤)"),
        (
            "Follows Wide displays (Off)",
            "와이드 디스플레이 설정 따름 (끔)",
        ),
        ("Workspace 3", "워크스페이스 3"),
        ("Workspace 10 (⌃⌥0)", "워크스페이스 10 (⌃⌥0)"),
        ("Display 3", "디스플레이 3"),
        (
            "Studio Display · Default for 6–10",
            "Studio Display · 6–10 기본",
        ),
        ("Default: Secondary", "기본값: 보조 디스플레이"),
        (
            "Launches Brave · Default: Main",
            "Brave 실행 · 기본값: 주 디스플레이",
        ),
        ("Switch to workspace 1–10", "워크스페이스 1–10 전환"),
        ("Move window to workspace 1–10", "워크스페이스 1–10 창 이동"),
        ("Used by Next window", "다음 창에서 사용 중"),
        (
            "Paused by 1Password (Secure Input)",
            "1Password 때문에 일시 중지됨 (보안 입력)",
        ),
        ("15% of trackpad width", "트랙패드 너비의 15%"),
        (
            "Custom: 4% of trackpad width (config.toml)",
            "사용자 지정: 트랙패드 너비의 4% (config.toml)",
        ),
        (
            "Hold ⌥⇧ over a window to move, float, pin, or swap it",
            "창 위에서 ⌥⇧를 누른 채 이동, 플로팅, 고정 또는 교환합니다",
        ),
        ("Safari on workspace 3", "워크스페이스 3의 Safari"),
        ("Calculator · tiled", "Calculator · 타일"),
        ("Agent started (v0.3.11)", "에이전트 시작됨 (v0.3.11)"),
        ("Restored 3 parked windows", "보관된 창 3개 복원됨"),
        ("4 events", "이벤트 4건"),
        ("7m ago", "7분 전"),
    ];
    for (en, expected) in cases {
        assert_eq!(
            ko::translate(en).as_deref(),
            Some(expected),
            "unexpected translation for {en:?}"
        );
    }
}

/// Collects every visible text, tooltip, and placeholder in `el` before translation, and
/// returns the ones that `ko::translate` did not translate (fell back to English).
fn collect_untranslated(el: &El, out: &mut BTreeSet<String>) {
    if crate::fork_release_notes::verbatim(el) {
        return;
    }
    if let Some(spec) = &el.text
        && !spec.content.is_empty()
        && ko::translate(&spec.content).is_none()
    {
        out.insert(spec.content.to_string());
    }
    if let Some(cold) = el.cold.get() {
        if let Some(help) = &cold.help
            && !help.is_empty()
            && ko::translate(help).is_none()
        {
            out.insert(help.to_string());
        }
        if let Some(input) = &cold.input
            && !input.placeholder.is_empty()
            && ko::translate(&input.placeholder).is_none()
        {
            out.insert(input.placeholder.clone());
        }
    }
    for child in &el.children {
        collect_untranslated(child, out);
    }
}

/// Renders every Settings scene (excluding non-Settings overlays) in Korean and reports every
/// visible string that fell back to English. Fails if any unexpected English prose leaks.
#[test]
fn settings_scenes_korean_coverage_and_fallback_audit() {
    let p = Paint::new(true, 2.0);
    let mut fallbacks_by_scene: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
    let mut all_fallbacks: BTreeSet<String> = BTreeSet::new();

    for &(name, apply_scene) in scenes() {
        if name.contains('/') {
            continue;
        }
        let mut ui = blank_fixture();
        apply_scene(&mut ui);
        // Only audit Settings scenes (not standalone onboarding/HUD/overlay/switcher/ghost).
        if ui.tour.is_some()
            || ui.hud_preview.is_some()
            || ui.overlay_preview.is_some()
            || ui.switcher_preview.is_some()
            || ui.ghost_preview.is_some()
        {
            continue;
        }
        ui.doc.set_language(SettingsLanguage::Ko);
        let mut layer = Vec::new();
        let body = ui.pane.render(&ui, p, &mut layer);
        panes::sheet(&ui, p, false, &mut layer);

        let mut missing = BTreeSet::new();
        collect_untranslated(&body, &mut missing);
        for overlay in &layer {
            collect_untranslated(overlay, &mut missing);
        }
        // Also check sidebar & pane header via a simulated translate pass.
        if ko::translate(ui.pane.title()).is_none() {
            missing.insert(ui.pane.title().to_owned());
        }
        all_fallbacks.extend(missing.iter().cloned());
        fallbacks_by_scene.insert(name, missing);
    }

    assert!(
        !fallbacks_by_scene.is_empty(),
        "expected Settings scenes to be audited"
    );

    // Every fallback string must be an intentionally untranslated token:
    // numbers/sizes/ratios, keycaps/modifier presets, file paths, config filenames, app names,
    // display hardware names, update failure raw error messages, or user filter text.
    let expected_untranslated = |s: &str| -> bool {
        // Pure digits, ratios, px/MB/fds/dimensions, single workspace letters/numbers
        if s.chars().all(|c| {
            c.is_ascii_digit() || matches!(c, ' ' | '/' | '×' | '·' | '+' | '-' | '.' | '%')
        }) {
            return true;
        }
        if s.ends_with(" px") || s.ends_with(" fds") {
            return true;
        }
        // File paths & config filenames
        if s.starts_with("~/") || s.starts_with('/') || s == "config.toml" || s == "journal.jsonl" {
            return true;
        }
        // Keycaps, modifier chords, ellipsis, single letters
        if s.chars().count() == 1
            || matches!(s, "esc" | "Space" | "Tab" | "…" | "1…9, 0" | "A…Z")
            || s.starts_with('⌥')
            || s.starts_with('⌃')
            || s.starts_with('⌘')
            || s.starts_with('⇧')
        {
            return true;
        }
        // Native language names in Language picker
        if matches!(s, "한국어" | "English") {
            return true;
        }
        // Fixture app names, hardware display names, title filters, raw error strings
        if matches!(
            s,
            "Safari"
                | "Safari…"
                | "Safari “Work”"
                | "Safari “Claude”"
                | "Ghostty"
                | "Ghostty…"
                | "Brave"
                | "Brave…"
                | "Slack"
                | "Slack…"
                | "Cursor"
                | "Cursor…"
                | "Messages"
                | "Messages…"
                | "Finder"
                | "Finder…"
                | "Mail"
                | "Mail…"
                | "Notes"
                | "Notes…"
                | "Music"
                | "Music…"
                | "Stickies"
                | "Calculator"
                | "1Password"
                | "1password"
                | "Beta"
                | "Browser"
                | "Calendar"
                | "Claude"
                | "Desktop"
                | "Helium"
                | "Hex"
                | "Preview"
                | "System Settings"
                | "Spotify"
                | "Spotify…"
                | "Xcode"
                | "Xcode…"
                | "Terminal"
                | "Terminal…"
                | "Built-in Retina Display"
                | "Studio Display"
                | "Studio Display 1"
                | "Studio Display 2"
                | "LG UltraFine 5K"
                | "Docs"
                // My Spaceman (MY-141): the title filter sheet's invented open-window titles.
                | "Docs — Quarterly plan"
                | "Work — Project board"
                | "A long article title that runs well past the width of this sheet and keeps on going"
                | "Reading list"
                | "Start Page"
                | "Update failed: could not replace the app bundle"
        ) {
            return true;
        }
        false
    };

    let unexpected: Vec<&String> = all_fallbacks
        .iter()
        .filter(|s| !expected_untranslated(s))
        .collect();
    assert!(
        unexpected.is_empty(),
        "Unexpected English fallback strings in Settings scenes:\n{unexpected:#?}"
    );
}
