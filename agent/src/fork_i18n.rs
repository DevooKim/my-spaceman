//! My Spaceman: Korean translation layer for the Settings window.
//!
//! Upstream English string literals stay untouched across every pane; `apply` walks the
//! Settings window's `rune::El` tree (and its anchored menus and modal sheets, before any
//! non-Settings overlay such as the Setup Tour, HUD, switcher, or window overlay is mounted)
//! and replaces text, tooltips, placeholders, and accessibility labels when Korean is active.

mod ko;

use rune::El;
use spaceman::config::{SettingsLanguage, settings_language_env};

use crate::Ui;

/// Resolved display language for the Settings window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActiveLanguage {
    En,
    Ko,
}

/// Resolves `settings.language` to the active Settings window language.
pub fn active_language(setting: SettingsLanguage) -> ActiveLanguage {
    match settings_language_env() {
        Some(SettingsLanguage::Ko) => return ActiveLanguage::Ko,
        Some(SettingsLanguage::En) => return ActiveLanguage::En,
        Some(SettingsLanguage::System) | None => {}
    }
    resolve_with(setting, system_prefers_korean())
}

fn resolve_with(setting: SettingsLanguage, system_is_korean: bool) -> ActiveLanguage {
    match setting {
        SettingsLanguage::Ko => ActiveLanguage::Ko,
        SettingsLanguage::En => ActiveLanguage::En,
        SettingsLanguage::System => {
            if system_is_korean {
                ActiveLanguage::Ko
            } else {
                ActiveLanguage::En
            }
        }
    }
}

/// Whether `tag` (a BCP-47 or POSIX locale tag such as `"ko-KR"`, `"ko"`, `"ko_KR.UTF-8"`)
/// names Korean.
fn is_korean_locale_tag(tag: &str) -> bool {
    let lower = tag.trim().to_ascii_lowercase();
    lower == "ko" || lower.starts_with("ko-") || lower.starts_with("ko_")
}

#[cfg(target_os = "macos")]
fn system_prefers_korean() -> bool {
    use objc2_foundation::{NSUserDefaults, ns_string};

    let defaults = NSUserDefaults::standardUserDefaults();
    let Some(languages) = defaults.stringArrayForKey(ns_string!("AppleLanguages")) else {
        return false;
    };
    languages
        .firstObject()
        .is_some_and(|first| is_korean_locale_tag(&first.to_string()))
}

#[cfg(not(target_os = "macos"))]
fn system_prefers_korean() -> bool {
    false
}

/// Translates the Settings window (`window`) and its own menus/sheets (`layer`) when Korean is
/// active. Call before mounting non-Settings overlays (Setup Tour, HUD, switcher, window
/// overlay, ghost slots) so only the Settings window is translated.
pub fn apply(ui: &Ui, mut window: El, layer: &mut [El]) -> El {
    if active_language(ui.doc.language()) != ActiveLanguage::Ko {
        return window;
    }
    translate_el(&mut window);
    window = window.lang("ko");
    for el in layer {
        translate_el(el);
        el.cold.get_mut().lang = window.cold.get().and_then(|cold| cold.lang);
    }
    window
}

/// Walks `el` and translates visible text, tooltips (`help`), accessibility labels (`label`),
/// and text-input placeholders into Korean. Strings without a translation remain in English.
pub(crate) fn translate_el(el: &mut El) {
    // Release notes are not UI chrome: the table must never rewrite a stray match in them.
    if crate::fork_release_notes::verbatim(el) {
        return;
    }
    if let Some(spec) = &mut el.text
        && spec.spans.is_empty()
        && let Some(translated) = ko::translate(&spec.content)
    {
        spec.content = translated.into();
        spec.shape_key = 0;
    }
    let (new_label, new_help, new_placeholder) = if let Some(cold) = el.cold.get() {
        let label = cold.label.as_deref().and_then(ko::translate);
        let help = cold.help.as_deref().and_then(ko::translate);
        let placeholder = cold
            .input
            .as_deref()
            .and_then(|input| ko::translate(&input.placeholder));
        (label, help, placeholder)
    } else {
        (None, None, None)
    };
    if new_label.is_some() || new_help.is_some() || new_placeholder.is_some() {
        let cold = el.cold.get_mut();
        if let Some(label) = new_label {
            cold.label = Some(label);
        }
        if let Some(help) = new_help {
            cold.help = Some(help.into_owned().into_boxed_str());
        }
        if let Some(placeholder) = new_placeholder
            && let Some(input) = &mut cold.input
        {
            input.placeholder = placeholder.into_owned();
        }
    }
    for child in &mut el.children {
        translate_el(child);
    }
}

#[cfg(test)]
mod tests;
