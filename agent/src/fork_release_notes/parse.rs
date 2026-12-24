//! Parses the shape `fork/CHANGELOG.md` and `fork/RELEASE_NOTES.ko.md` share: `## X.Y.Z (upstream
//! A.B.C)` headings, each followed by `- ` bullets whose wrapped lines continue them. Anything
//! else (an intro comment before the first heading, a heading without a version, text between
//! bullets) is skipped.

/// One version's notes.
#[derive(Debug, PartialEq, Eq)]
pub struct Section {
    pub version: String,
    /// The upstream version the fork was based on; `None` when the heading has no `(upstream …)`.
    pub upstream: Option<String>,
    /// Each bullet's text on one line, inline backticks removed.
    pub bullets: Vec<String>,
}

/// The sections of `source`, in file order.
pub fn parse(source: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    // Whether the last line was a bullet or its continuation, so the next plain line extends it.
    let mut open = false;
    // Whether the current heading parsed; the bullets of one that did not are dropped.
    let mut live = false;
    for line in source.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            open = false;
            live = false;
            if let Some((version, upstream)) = heading_parts(heading) {
                sections.push(Section {
                    version,
                    upstream,
                    bullets: Vec::new(),
                });
                live = true;
            }
        } else if !live {
        } else if let Some(bullet) = line.strip_prefix("- ") {
            if let Some(section) = sections.last_mut() {
                section.bullets.push(plain(bullet));
                open = true;
            }
        } else if line.trim().is_empty() {
            open = false;
        } else if open && let Some(bullet) = sections.last_mut().and_then(|s| s.bullets.last_mut())
        {
            bullet.push(' ');
            bullet.push_str(&plain(line));
        }
    }
    sections
}

/// `0.12.0 (upstream 0.3.11)` as `("0.12.0", Some("0.3.11"))`; `None` unless it starts with a
/// version number.
fn heading_parts(heading: &str) -> Option<(String, Option<String>)> {
    let heading = heading.trim();
    let (version, rest) = heading.split_once(' ').unwrap_or((heading, ""));
    if !version.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let upstream = rest
        .strip_prefix("(upstream ")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(|upstream| upstream.trim().to_owned());
    Some((version.to_owned(), upstream))
}

/// A line without its inline code marks and surrounding space.
fn plain(line: &str) -> String {
    line.replace('`', "").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuation_lines_join_into_their_bullet() {
        let sections =
            parse("## 1.2.3 (upstream 0.4.5)\n\n- First `code`\n  wraps here.\n- Second.\n");
        assert_eq!(
            sections,
            [Section {
                version: "1.2.3".into(),
                upstream: Some("0.4.5".into()),
                bullets: vec!["First code wraps here.".into(), "Second.".into()],
            }]
        );
    }

    #[test]
    fn a_section_without_bullets_is_kept_empty() {
        let sections = parse("## 2.0.0\n\n## 1.0.0 (upstream 0.1.0)\n- Only.\n");
        assert_eq!(sections.len(), 2);
        assert!(sections[0].bullets.is_empty());
        assert_eq!(sections[0].upstream, None);
        assert_eq!(sections[1].bullets, ["Only."]);
    }

    #[test]
    fn text_before_the_first_heading_and_unparsable_headings_are_skipped() {
        let sections = parse(
            "<!-- intro -->\n- stray\n\n## Unreleased\n- not a version\n\n## 1.0.0\n- Kept.\n\nStray paragraph.\n",
        );
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].bullets, ["Kept."]);
    }
}
