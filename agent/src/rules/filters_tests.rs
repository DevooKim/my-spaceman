use spaceman::{
    AppInstanceId, ObservedWindow, PhysicalWindowId, Rect, WorkspaceId,
    config::{Config, DispositionPatch, WindowDisposition},
};

use super::super::{Doc, Place, TitleFilter, TitleMatch};

const SAFARI: &str = "com.apple.Safari";

fn contains(text: &str) -> Option<TitleFilter<'_>> {
    Some((TitleMatch::Contains, text))
}

fn exact(text: &str) -> Option<TitleFilter<'_>> {
    Some((TitleMatch::Exact, text))
}

fn ws(number: u8) -> WorkspaceId {
    WorkspaceId::new(number).unwrap()
}

fn window(title: &str) -> ObservedWindow {
    ObservedWindow {
        id: PhysicalWindowId {
            app: AppInstanceId {
                pid: 1,
                launched_at: 1,
            },
            window_id: 1,
        },
        frame: Rect {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        },
        resizable: true,
        title: Some(title.into()),
        document: None,
    }
}

fn patch(doc: &Doc, title: &str) -> DispositionPatch {
    Config::parse(&doc.source())
        .unwrap()
        .patch(SAFARI, &window(title))
}

#[test]
fn a_title_contains_rule_writes_valid_toml_ahead_of_the_every_window_rule() {
    let mut doc = Doc::parse("version = 1\n");
    doc.add_rule(SAFARI, None, Place::Workspace(ws(3)));
    doc.add_rule(SAFARI, contains("Work"), Place::Workspace(ws(1)));
    doc.add_rule(SAFARI, contains("Claude"), Place::Workspace(ws(2)));

    let source = doc.source();
    assert_eq!(
        source,
        concat!(
            "version = 1\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "title_contains = \"Work\"\n",
            "action = \"route\"\n",
            "workspace = 1\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "title_contains = \"Claude\"\n",
            "action = \"route\"\n",
            "workspace = 2\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "action = \"route\"\n",
            "workspace = 3\n",
        )
    );
    // The same order survives a save and a reload.
    assert_eq!(Doc::parse(&source).source(), source);
    // Matching is in memory, on a part of the title, whatever its case.
    assert_eq!(
        patch(&doc, "Work — Pull request 42"),
        DispositionPatch::from(WindowDisposition::Route(ws(1)))
    );
    assert_eq!(
        patch(&doc, "Fix layout - claude"),
        DispositionPatch::from(WindowDisposition::Route(ws(2)))
    );
    assert_eq!(
        patch(&doc, "Start Page"),
        DispositionPatch::from(WindowDisposition::Route(ws(3)))
    );
}

#[test]
fn the_same_app_and_filter_moves_its_rule_instead_of_doubling_it() {
    let mut doc = Doc::parse("version = 1\n");
    doc.add_rule(SAFARI, contains("Work"), Place::Workspace(ws(1)));
    doc.add_rule(SAFARI, contains("work"), Place::Workspace(ws(4)));
    doc.add_rule(SAFARI, None, Place::Float);
    doc.add_rule(SAFARI, None, Place::Pin);

    let rules = doc.rules();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].title_contains.as_deref(), Some("Work"));
    assert_eq!(rules[0].place, Place::Workspace(ws(4)));
    assert_eq!(rules[1].place, Place::Pin);
    assert!(doc.rule_matching(SAFARI, contains("WORK"), None).is_some());
    assert!(
        doc.rule_matching(SAFARI, contains("WORK"), Some(0))
            .is_none()
    );
    assert!(doc.rule_matching(SAFARI, contains("Wor"), None).is_none());
    Config::parse(&doc.source()).unwrap();
}

#[test]
fn moving_the_every_window_rule_keeps_comments_and_other_tables() {
    let mut doc = Doc::parse(concat!(
        "version = 1\n\n",
        "[settings]\n",
        "hud = false\n\n",
        "[[rules]]\n",
        "bundle_id = \"com.tinyspeck.slackmacgap\"\n",
        "action = \"route\"\n",
        "workspace = 2\n\n",
        "# Safari lives on 1.\n",
        "[[rules]]\n",
        "bundle_id = \"com.apple.Safari\"\n",
        "action = \"route\"\n",
        "workspace = 1 # home\n\n",
        "[[rules]]\n",
        "bundle_id = \"com.apple.mail\"\n",
        "action = \"float\"\n\n",
        "[[workspaces]]\n",
        "workspace = 9\n",
        "monitor = \"main\"\n",
    ));
    doc.add_rule(SAFARI, contains("Claude"), Place::Workspace(ws(2)));

    assert_eq!(
        doc.source(),
        concat!(
            "version = 1\n\n",
            "[settings]\n",
            "hud = false\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.tinyspeck.slackmacgap\"\n",
            "action = \"route\"\n",
            "workspace = 2\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.mail\"\n",
            "action = \"float\"\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "title_contains = \"Claude\"\n",
            "action = \"route\"\n",
            "workspace = 2\n\n",
            "# Safari lives on 1.\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "action = \"route\"\n",
            "workspace = 1 # home\n\n",
            "[[workspaces]]\n",
            "workspace = 9\n",
            "monitor = \"main\"\n",
        )
    );
    assert_eq!(
        patch(&doc, "Claude"),
        DispositionPatch::from(WindowDisposition::Route(ws(2)))
    );
    assert_eq!(
        patch(&doc, "News"),
        DispositionPatch::from(WindowDisposition::Route(ws(1)))
    );
    assert!(!Config::parse(&doc.source()).unwrap().hud());
}

#[test]
fn setting_and_clearing_a_filter_edits_the_rule_in_place() {
    let mut doc = Doc::parse(concat!(
        "version = 1\n\n",
        "[[rules]]\n",
        "bundle_id = \"com.apple.Safari\"\n",
        "action = \"route\"\n",
        "workspace = 1\n\n",
        "[[rules]]\n",
        "bundle_id = \"com.apple.Safari\"\n",
        "action = \"float\"\n",
    ));
    // The second rule could never match: give it a filter and it goes ahead of the first.
    let second = doc.rules()[1].clone();
    doc.set_title_filter_matching(&second, contains("Picture in Picture"))
        .unwrap();
    assert_eq!(
        doc.source(),
        concat!(
            "version = 1\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "title_contains = \"Picture in Picture\"\n",
            "action = \"float\"\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "action = \"route\"\n",
            "workspace = 1\n",
        )
    );
    assert_eq!(
        patch(&doc, "Picture in Picture"),
        DispositionPatch::from(WindowDisposition::Floating)
    );

    // A rule the file no longer has is a conflict, not a guess.
    assert!(doc.set_title_filter_matching(&second, None).is_err());

    let filtered = doc.rules()[0].clone();
    doc.set_title_filter_matching(&filtered, None).unwrap();
    assert!(doc.rules().iter().all(|rule| rule.app_wide()));
    assert!(!doc.source().contains("title_contains"));
    Config::parse(&doc.source()).unwrap();
}

#[test]
fn inline_rules_take_filters_and_keep_their_order_rule() {
    let mut doc = Doc::parse(concat!(
        "version = 1\n",
        "rules = [\n",
        "  { bundle_id = \"com.apple.Safari\", action = \"route\", workspace = 1 },\n",
        "  { bundle_id = \"com.apple.mail\", action = \"float\" },\n",
        "]\n",
    ));
    doc.add_rule(SAFARI, contains("Work"), Place::Workspace(ws(2)));

    let rules = doc.rules();
    assert_eq!(rules.len(), 3);
    assert_eq!(rules[0].bundle_id.as_deref(), Some("com.apple.mail"));
    assert_eq!(rules[1].title_contains.as_deref(), Some("Work"));
    assert!(rules[2].app_wide());
    let source = doc.source();
    assert!(source.starts_with("version = 1\nrules = [\n"), "{source}");
    assert_eq!(
        patch(&doc, "Work — inbox"),
        DispositionPatch::from(WindowDisposition::Route(ws(2)))
    );
    assert_eq!(
        patch(&doc, "News"),
        DispositionPatch::from(WindowDisposition::Route(ws(1)))
    );

    let filtered = rules[1].clone();
    doc.set_title_filter_matching(&filtered, contains("Docs"))
        .unwrap();
    assert_eq!(doc.rules()[1].title_contains.as_deref(), Some("Docs"));
    Config::parse(&doc.source()).unwrap();
}

#[test]
fn a_filter_with_quotes_and_unicode_round_trips() {
    let mut doc = Doc::parse("version = 1\n");
    let filter = "Work — \"Q4\" \\ plan";
    doc.add_rule(SAFARI, contains(filter), Place::Workspace(ws(1)));
    let reloaded = Doc::parse(&doc.source());
    assert!(reloaded.error.is_none(), "{:?}", reloaded.error);
    assert_eq!(reloaded.rules()[0].title_contains.as_deref(), Some(filter));
}

#[test]
fn windows_key_stays_while_a_rule_routes_and_goes_when_it_stops() {
    let mut doc = Doc::parse(
        "version = 1\n[[rules]]\nbundle_id = \"com.google.Chrome\"\naction = \"route\"\nworkspace = 4\nwindows = \"all\"\n",
    );
    doc.place(0, Place::Workspace(ws(2)));
    let source = doc.source();
    assert!(source.contains("windows = \"all\""), "{source}");
    assert!(Config::parse(&source).is_ok());
    doc.place(0, Place::Float);
    let source = doc.source();
    assert!(!source.contains("windows"), "{source}");
    assert!(Config::parse(&source).is_ok(), "{source}");
}

#[test]
fn mixed_case_bundle_id_reuses_orders_and_edits_rules_in_place() {
    let mut doc = Doc::parse(
        "version = 1\n[[rules]]\nbundle_id = \"com.apple.Safari\"\naction = \"route\"\nworkspace = 3\n",
    );
    assert_eq!(
        doc.app_place("com.apple.safari"),
        Some(Place::Workspace(ws(3)))
    );
    assert!(doc.rule_matching("COM.APPLE.SAFARI", None, None).is_some());

    // Adding a filtered rule with different casing settles ahead of the existing app-wide rule.
    doc.add_rule(
        "com.apple.safari",
        contains("Work"),
        Place::Workspace(ws(1)),
    );
    let rules = doc.rules();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].title_contains.as_deref(), Some("Work"));
    assert!(rules[1].app_wide());

    // Re-adding or updating with different casing updates in place rather than duplicating.
    doc.add_rule(
        "COM.APPLE.SAFARI",
        contains("work"),
        Place::Workspace(ws(2)),
    );
    assert_eq!(doc.rules().len(), 2);
    assert_eq!(doc.rules()[0].place, Place::Workspace(ws(2)));

    doc.set_app_place("COM.APPLE.SAFARI", Some(Place::Float));
    assert_eq!(doc.rules().len(), 2);
    assert_eq!(doc.app_place("com.apple.Safari"), Some(Place::Float));

    doc.set_app_place("com.apple.safari", None);
    assert_eq!(doc.rules().len(), 1);
    assert_eq!(doc.rules()[0].title_contains.as_deref(), Some("Work"));
}

// My Spaceman (MY-141): exact `title` filters beside `title_contains`.

#[test]
fn an_exact_rule_writes_title_and_settles_ahead_of_the_every_window_rule() {
    let mut doc = Doc::parse("version = 1\n");
    doc.add_rule(SAFARI, None, Place::Workspace(ws(3)));
    doc.add_rule(SAFARI, exact("Claude"), Place::Workspace(ws(2)));

    let source = doc.source();
    assert_eq!(
        source,
        concat!(
            "version = 1\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "title = \"Claude\"\n",
            "action = \"route\"\n",
            "workspace = 2\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "action = \"route\"\n",
            "workspace = 3\n",
        )
    );
    assert_eq!(Doc::parse(&source).source(), source);
    assert_eq!(doc.rules()[0].title_match(), exact("Claude"));
    assert_eq!(
        patch(&doc, "Claude"),
        DispositionPatch::from(WindowDisposition::Route(ws(2)))
    );
    // Exact: a longer title falls through to the every-window rule.
    assert_eq!(
        patch(&doc, "Claude — chat"),
        DispositionPatch::from(WindowDisposition::Route(ws(3)))
    );
}

#[test]
fn the_same_text_under_the_other_kind_is_a_different_rule() {
    let mut doc = Doc::parse("version = 1\n");
    doc.add_rule(SAFARI, contains("Claude"), Place::Workspace(ws(1)));
    doc.add_rule(SAFARI, exact("Claude"), Place::Workspace(ws(2)));
    doc.add_rule(SAFARI, exact("Claude"), Place::Float);

    let rules = doc.rules();
    assert_eq!(rules.len(), 2, "{}", doc.source());
    assert_eq!(rules[0].title_match(), contains("Claude"));
    assert_eq!(rules[1].title_match(), exact("Claude"));
    assert_eq!(
        rules[1].place,
        Place::Float,
        "re-adding moves, never doubles"
    );
    assert_eq!(
        doc.rule_matching(SAFARI, contains("claude"), None)
            .unwrap()
            .index,
        0
    );
    assert_eq!(
        doc.rule_matching(SAFARI, exact("Claude"), None)
            .unwrap()
            .index,
        1
    );
    // An exact title matches case and all, as config.toml does.
    assert!(doc.rule_matching(SAFARI, exact("claude"), None).is_none());
    assert!(doc.rule_matching(SAFARI, None, None).is_none());
    Config::parse(&doc.source()).unwrap();
}

#[test]
fn switching_the_kind_swaps_the_key_and_clearing_removes_both() {
    for source in [
        concat!(
            "version = 1\n\n",
            "[[rules]]\n",
            "bundle_id = \"com.apple.Safari\"\n",
            "title_contains = \"Work\"\n",
            "action = \"float\"\n",
        ),
        concat!(
            "version = 1\n",
            "rules = [\n",
            "  { bundle_id = \"com.apple.Safari\", title_contains = \"Work\", action = \"float\" },\n",
            "]\n",
        ),
    ] {
        let mut doc = Doc::parse(source);
        let rule = doc.rules()[0].clone();
        doc.set_title_filter_matching(&rule, exact("Work — inbox"))
            .unwrap();
        let rule = doc.rules()[0].clone();
        assert_eq!(rule.title_match(), exact("Work — inbox"));
        assert_eq!(rule.title_contains, None, "{}", doc.source());
        assert!(
            doc.source().contains("title = \"Work — inbox\""),
            "{}",
            doc.source()
        );
        Config::parse(&doc.source()).unwrap();

        doc.set_title_filter_matching(&rule, contains("Work"))
            .unwrap();
        let rule = doc.rules()[0].clone();
        assert_eq!(rule.title_match(), contains("Work"));
        assert_eq!(rule.title, None, "{}", doc.source());

        doc.set_title_filter_matching(&rule, None).unwrap();
        assert!(doc.rules()[0].app_wide(), "{}", doc.source());
        Config::parse(&doc.source()).unwrap();
    }
}

#[test]
fn a_rule_with_both_keys_shows_exact_and_saving_drops_title_contains() {
    let mut doc = Doc::parse(concat!(
        "version = 1\n\n",
        "[[rules]]\n",
        "bundle_id = \"com.apple.Safari\"\n",
        "title = \"Claude\"\n",
        "title_contains = \"Cl\"\n",
        "action = \"float\"\n",
    ));
    let rule = doc.rules()[0].clone();
    assert_eq!(rule.title_match(), exact("Claude"));
    // Not the sheet's exact rule yet: it still has a second key to drop.
    assert!(!rule.has_title_filter(exact("Claude"), false));
    doc.set_title_filter_matching(&rule, exact("Claude"))
        .unwrap();
    let rule = doc.rules()[0].clone();
    assert!(rule.has_title_filter(exact("Claude"), false));
    assert!(!doc.source().contains("title_contains"), "{}", doc.source());
}
