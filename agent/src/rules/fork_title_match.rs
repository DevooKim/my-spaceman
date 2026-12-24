//! My Spaceman (MY-141): a rule's title filter is either `title_contains` (a case-insensitive
//! substring) or `title` (the exact title), never both once Settings has saved it.

use super::Rule;

/// Which of the two title keys a filter writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleMatch {
    /// `title_contains`.
    #[default]
    Contains,
    /// `title`.
    Exact,
}

/// A title filter: how it matches, and its text.
pub type TitleFilter<'a> = (TitleMatch, &'a str);

impl TitleMatch {
    /// The choices in the order the sheet shows them.
    pub const ALL: [TitleMatch; 2] = [TitleMatch::Contains, TitleMatch::Exact];

    pub fn label(self) -> &'static str {
        match self {
            TitleMatch::Contains => "Contains",
            TitleMatch::Exact => "Exact",
        }
    }

    /// The config.toml key it writes.
    pub(super) fn key(self) -> &'static str {
        match self {
            TitleMatch::Contains => "title_contains",
            TitleMatch::Exact => "title",
        }
    }

    pub(super) fn other(self) -> TitleMatch {
        match self {
            TitleMatch::Contains => TitleMatch::Exact,
            TitleMatch::Exact => TitleMatch::Contains,
        }
    }
}

impl Rule {
    /// The filter as the sheet shows it. A hand-written rule with both keys shows its exact
    /// title, and saving it drops `title_contains`.
    pub fn title_match(&self) -> Option<TitleFilter<'_>> {
        match (&self.title, &self.title_contains) {
            (Some(title), _) => Some((TitleMatch::Exact, title)),
            (None, Some(part)) => Some((TitleMatch::Contains, part)),
            (None, None) => None,
        }
    }

    /// Whether this rule's filter is `filter` (`None`: every window): the same key with the same
    /// text, and no other title key. With `fold_case`, `title_contains` text compares as it
    /// matches, without regard to case; an exact `title` always matches case and all.
    pub fn has_title_filter(&self, filter: Option<TitleFilter<'_>>, fold_case: bool) -> bool {
        let (title, contains) = match filter {
            None => (None, None),
            Some((TitleMatch::Exact, text)) => (Some(text), None),
            Some((TitleMatch::Contains, text)) => (None, Some(text)),
        };
        self.title.as_deref() == title
            && match (self.title_contains.as_deref(), contains) {
                (Some(left), Some(right)) if fold_case => {
                    left.to_lowercase() == right.to_lowercase()
                }
                (left, right) => left == right,
            }
    }
}
