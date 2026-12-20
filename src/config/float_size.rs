//! My Spaceman: how big a first float lifts. `[settings]` sets the default
//! (`float_size_percent`, `float_max_size`, `float_clamp_to_tile`) and
//! `[[float_sizes]]` sets an app's own size. Entries only size a float: whether a
//! window floats stays with `[[rules]]`, Toggle Float and `float_new_windows`.

use serde::Deserialize;

use super::{WindowMatcher, same_bundle_id, validate_bundle_id};
use crate::geometry::{FLOAT_LIFT_MAX, FLOAT_LIFT_PERCENT, FloatLength, FloatLift};

/// Smallest and largest size in points a float size may ask for.
pub const FLOAT_POINTS_RANGE: (i64, i64) = (120, 16384);
/// Smallest and largest percentage of the display a float size may ask for.
pub const FLOAT_PERCENT_RANGE: (i64, i64) = (10, 100);

/// The float sizes `config.toml` asks for.
#[derive(Clone, Debug, Default)]
pub struct FloatSizing {
    default: FloatLift,
    entries: Vec<FloatSizeEntry>,
}

#[derive(Clone, Debug)]
struct FloatSizeEntry {
    matcher: WindowMatcher,
    width: FloatLength,
    height: FloatLength,
}

/// One axis of `[[float_sizes]]`' `size`: points, or a `"N%"` string.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, serde::Serialize)]
#[serde(untagged)]
pub enum RawFloatLength {
    Points(i64),
    Text(String),
}

/// A `[[float_sizes]]` entry as written.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct RawFloatSize {
    pub bundle_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_contains: Option<String>,
    pub size: [RawFloatLength; 2],
}

impl FloatSizing {
    /// Reads the `[settings]` keys and `[[float_sizes]]` entries.
    pub(super) fn parse(
        percent: Option<[i64; 2]>,
        max: Option<[i64; 2]>,
        clamp_to_tile: bool,
        entries: Vec<RawFloatSize>,
    ) -> Result<Self, String> {
        let [width, height] = match percent {
            Some(values) => values.map(|value| check_percent("settings.float_size_percent", value)),
            None => [Ok(FLOAT_LIFT_PERCENT.0), Ok(FLOAT_LIFT_PERCENT.1)],
        };
        let max = match max {
            Some(values) => {
                let [w, h] = values.map(|value| check_points("settings.float_max_size", value));
                (w?, h?)
            }
            None => FLOAT_LIFT_MAX,
        };
        let default = FloatLift {
            width: FloatLength::Percent(width?),
            height: FloatLength::Percent(height?),
            max: Some(max),
            clamp_to_tile,
        };
        let mut parsed: Vec<FloatSizeEntry> = Vec::with_capacity(entries.len());
        for entry in entries {
            validate_bundle_id(&entry.bundle_id)
                .map_err(|reason| format!("float_sizes bundle_id {reason}"))?;
            if entry.title.as_deref().is_some_and(str::is_empty) {
                return Err("float_sizes title cannot be empty".into());
            }
            if entry.title_contains.as_deref().is_some_and(str::is_empty) {
                return Err("float_sizes title_contains cannot be empty".into());
            }
            let [width, height] = entry.size.map(|length| parse_length(&length));
            let matcher = WindowMatcher {
                bundle_id: Some(entry.bundle_id),
                title: entry.title,
                title_contains: entry.title_contains.map(|value| value.to_lowercase()),
            };
            if parsed
                .iter()
                .any(|existing| same_matcher(&existing.matcher, &matcher))
            {
                return Err(format!(
                    "float_sizes has more than one entry for {}",
                    describe(&matcher)
                ));
            }
            parsed.push(FloatSizeEntry {
                matcher,
                width: width?,
                height: height?,
            });
        }
        Ok(Self {
            default,
            entries: parsed,
        })
    }

    /// The default lift (`[settings]`).
    #[must_use]
    pub const fn default_lift(&self) -> FloatLift {
        self.default
    }

    /// Whether an entry for `bundle_id` looks at window titles, so matching needs the title.
    #[must_use]
    pub fn needs_title(&self, bundle_id: &str) -> bool {
        self.entries.iter().any(|entry| {
            entry.matcher.matches_titles()
                && entry
                    .matcher
                    .bundle_id
                    .as_deref()
                    .is_some_and(|value| same_bundle_id(value, bundle_id))
        })
    }

    /// How a first float of `bundle_id`'s window titled `title` lifts: the first matching
    /// `[[float_sizes]]` entry's size, bounded only by the display, else the default.
    #[must_use]
    pub fn lift_for(&self, bundle_id: &str, title: Option<&str>) -> FloatLift {
        self.entry_lift(bundle_id, title).unwrap_or(self.default)
    }

    /// The first matching `[[float_sizes]]` entry's size for `bundle_id`'s window titled
    /// `title`, if any: rule-floated and `float_new_windows` windows take only these.
    #[must_use]
    pub fn entry_lift(&self, bundle_id: &str, title: Option<&str>) -> Option<FloatLift> {
        let lower_title = title.map(str::to_lowercase);
        self.entries
            .iter()
            .find(|entry| {
                let matcher = &entry.matcher;
                matcher
                    .bundle_id
                    .as_deref()
                    .is_some_and(|value| same_bundle_id(value, bundle_id))
                    && matcher
                        .title
                        .as_deref()
                        .is_none_or(|value| title == Some(value))
                    && matcher.title_contains.as_deref().is_none_or(|needle| {
                        lower_title
                            .as_deref()
                            .is_some_and(|lowered| lowered.contains(needle))
                    })
            })
            .map(|entry| FloatLift {
                width: entry.width,
                height: entry.height,
                max: None,
                clamp_to_tile: false,
            })
    }
}

fn check_percent(key: &str, value: i64) -> Result<i64, String> {
    let (low, high) = FLOAT_PERCENT_RANGE;
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{key} must be between {low} and {high} percent, got {value}"
        ))
    }
}

fn check_points(key: &str, value: i64) -> Result<i32, String> {
    let (low, high) = FLOAT_POINTS_RANGE;
    if (low..=high).contains(&value) {
        i32::try_from(value).map_err(|_| format!("{key} is out of range"))
    } else {
        Err(format!(
            "{key} must be between {low} and {high} points, got {value}"
        ))
    }
}

fn parse_length(length: &RawFloatLength) -> Result<FloatLength, String> {
    const KEY: &str = "float_sizes size";
    match length {
        RawFloatLength::Points(points) => check_points(KEY, *points).map(FloatLength::Points),
        RawFloatLength::Text(text) => {
            let value = text
                .trim()
                .strip_suffix('%')
                .and_then(|number| number.trim().parse::<i64>().ok())
                .ok_or_else(|| {
                    format!("{KEY} must be points (1400) or a percentage (\"60%\"), got {text:?}")
                })?;
            check_percent(KEY, value).map(FloatLength::Percent)
        }
    }
}

fn same_matcher(left: &WindowMatcher, right: &WindowMatcher) -> bool {
    left.bundle_id
        .as_deref()
        .zip(right.bundle_id.as_deref())
        .is_some_and(|(a, b)| same_bundle_id(a, b))
        && left.title == right.title
        && left.title_contains == right.title_contains
}

/// Names an entry by its bundle ID and whether it matches titles, never the title itself:
/// config errors can reach logs.
fn describe(matcher: &WindowMatcher) -> String {
    let bundle = matcher.bundle_id.as_deref().unwrap_or_default();
    if matcher.matches_titles() {
        format!("{bundle} with the same title matcher")
    } else {
        bundle.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(value: i64) -> RawFloatLength {
        RawFloatLength::Points(value)
    }

    fn text(value: &str) -> RawFloatLength {
        RawFloatLength::Text(value.into())
    }

    fn entry(bundle_id: &str, size: [RawFloatLength; 2]) -> RawFloatSize {
        RawFloatSize {
            bundle_id: bundle_id.into(),
            title: None,
            title_contains: None,
            size,
        }
    }

    #[test]
    fn defaults_match_the_built_in_lift() {
        let sizing = FloatSizing::parse(None, None, false, Vec::new()).unwrap();
        assert_eq!(sizing.default_lift(), FloatLift::default());
        assert_eq!(
            sizing.lift_for("com.example.App", None),
            FloatLift::default()
        );
    }

    #[test]
    fn settings_set_the_default_lift() {
        let sizing =
            FloatSizing::parse(Some([80, 85]), Some([2000, 1200]), true, Vec::new()).unwrap();
        assert_eq!(
            sizing.default_lift(),
            FloatLift {
                width: FloatLength::Percent(80),
                height: FloatLength::Percent(85),
                max: Some((2000, 1200)),
                clamp_to_tile: true,
            }
        );
    }

    #[test]
    fn out_of_range_settings_are_rejected() {
        assert!(FloatSizing::parse(Some([5, 50]), None, false, Vec::new()).is_err());
        assert!(FloatSizing::parse(None, Some([100, 900]), false, Vec::new()).is_err());
        assert!(FloatSizing::parse(None, Some([900, 20000]), false, Vec::new()).is_err());
    }

    #[test]
    fn entries_size_their_app_by_points_or_percent_first_match_wins() {
        let downloads = RawFloatSize {
            title_contains: Some("Downloads".into()),
            ..entry("com.apple.finder", [text("60%"), text(" 70 %")])
        };
        let sizing = FloatSizing::parse(
            None,
            None,
            true,
            vec![
                entry("com.mitchellh.ghostty", [points(1400), points(900)]),
                downloads,
                entry("com.apple.finder", [points(900), points(600)]),
            ],
        )
        .unwrap();
        assert_eq!(
            sizing.lift_for("COM.mitchellh.Ghostty", None),
            FloatLift {
                width: FloatLength::Points(1400),
                height: FloatLength::Points(900),
                max: None,
                clamp_to_tile: false,
            }
        );
        let finder = sizing.lift_for("com.apple.finder", Some("My downloads"));
        assert_eq!(finder.width, FloatLength::Percent(60));
        assert_eq!(finder.height, FloatLength::Percent(70));
        let other = sizing.lift_for("com.apple.finder", Some("Desktop"));
        assert_eq!(other.width, FloatLength::Points(900));
        assert!(sizing.needs_title("com.apple.finder"));
        assert!(!sizing.needs_title("com.mitchellh.ghostty"));
        assert_eq!(
            sizing.lift_for("com.example.Other", None),
            sizing.default_lift()
        );
    }

    #[test]
    fn invalid_entries_are_rejected() {
        for size in [
            [points(50), points(900)],
            [points(900), points(20000)],
            [text("5%"), text("50%")],
            [text("60"), text("50%")],
            [text("wide"), text("50%")],
        ] {
            assert!(
                FloatSizing::parse(None, None, false, vec![entry("com.example.App", size)])
                    .is_err()
            );
        }
        assert!(
            FloatSizing::parse(
                None,
                None,
                false,
                vec![entry("not a bundle", [points(900), points(600)])]
            )
            .is_err()
        );
    }

    #[test]
    fn duplicate_entries_are_rejected() {
        let error = FloatSizing::parse(
            None,
            None,
            false,
            vec![
                entry("com.example.App", [points(900), points(600)]),
                entry("COM.example.app", [points(1000), points(700)]),
            ],
        )
        .unwrap_err();
        assert!(error.contains("more than one entry"), "{error}");
        let titled = RawFloatSize {
            title: Some("Inbox".into()),
            ..entry("com.example.App", [points(900), points(600)])
        };
        assert!(
            FloatSizing::parse(
                None,
                None,
                false,
                vec![entry("com.example.App", [points(900), points(600)]), titled],
            )
            .is_ok(),
            "a title matcher makes a different entry"
        );
    }
}
