//! My Spaceman: a column pinned to a side of the display (`column pin`, MY-147) end to end.

use super::scroll_layout::{observe, single_display};
use super::scroll_widths::opened;
use super::*;
use crate::column_command::ColumnCommand;

type Runtime = WorkspaceRuntime<FakeBackend>;

// Halves of the display, 4 points around and between them.
const LEFT: crate::Rect = rect(4, 4, 634, 792);
const RIGHT: crate::Rect = rect(642, 4, 634, 792);

fn config() -> Config {
    Config::parse(
        "version = 1\n[settings]\nlayout = \"scroll\"\n\
         [settings.gaps]\ninner = 4\ntop = 4\nbottom = 4\nleft = 4\nright = 4",
    )
    .unwrap()
}

fn pin(rt: &mut Runtime) {
    rt.column_command(
        ColumnCommand::Pin,
        single_display(),
        &AtomicBool::new(false),
    )
    .unwrap();
}

/// Four half-display columns, the first focused and pinned to the left. The last one, focused
/// before it, shows beside it.
fn first_pinned() -> (Runtime, Vec<crate::PhysicalWindowId>) {
    let (mut rt, windows) = opened(config(), 4, &single_display());
    observe(&mut rt, &windows[0], &windows);
    pin(&mut rt);
    (rt, windows)
}

/// Moves focus with a directional key, a cycle seeing it, and returns the window focused. The
/// key leaves every window where it belongs, nothing for the cycle to put right.
fn step(
    rt: &mut Runtime,
    direction: Direction,
    windows: &[crate::PhysicalWindowId],
) -> crate::PhysicalWindowId {
    rt.focus_relative(direction, single_display(), &AtomicBool::new(false))
        .unwrap();
    let focused = rt.backend.focused.clone().unwrap();
    let placed = frames(rt, windows);
    observe(rt, &focused, windows);
    assert_eq!(placed, frames(rt, windows), "focus {direction:?}");
    focused
}

fn frames(rt: &Runtime, windows: &[crate::PhysicalWindowId]) -> Vec<crate::Rect> {
    windows
        .iter()
        .map(|window| rt.backend.frames[window])
        .collect()
}

#[test]
fn keys_walk_the_strip_beside_the_pinned_column_and_reach_it_past_the_end() {
    let (mut rt, windows) = first_pinned();
    assert_eq!(rt.pin_notice, Some("Column pinned to the left"));
    // The columns out of view wait behind the focused window, here the pinned one.
    assert_eq!(frames(&rt, &windows), [LEFT, LEFT, LEFT, RIGHT]);

    // From the pinned column to the one in view beside it, then back through the strip.
    rt.backend.slides.clear();
    assert_eq!(step(&mut rt, Direction::Right, &windows), windows[3]);
    assert_eq!(step(&mut rt, Direction::Left, &windows), windows[2]);
    assert_eq!(frames(&rt, &windows), [LEFT, RIGHT, RIGHT, RIGHT]);
    assert_eq!(step(&mut rt, Direction::Left, &windows), windows[1]);
    assert!(!rt.backend.slides.is_empty());
    for (window, (x, _)) in &rt.backend.slides {
        let place = if *window == windows[0] {
            4..=4
        } else {
            642..=1279
        };
        assert!(place.contains(x), "{window:?} slid to {x}");
    }
    assert_eq!(step(&mut rt, Direction::Left, &windows), windows[0]);
    assert_eq!(frames(&rt, &windows), [LEFT, RIGHT, LEFT, LEFT]);
}

#[test]
fn a_strip_beside_a_right_pin_slides_up_to_it_both_ways() {
    let (mut rt, windows) = opened(config(), 4, &single_display());
    pin(&mut rt);
    assert_eq!(rt.pin_notice, Some("Column pinned to the right"));
    rt.backend.slides.clear();
    rt.backend.slide_tops.clear();
    assert_eq!(step(&mut rt, Direction::Left, &windows), windows[2]);
    assert_eq!(step(&mut rt, Direction::Left, &windows), windows[1]);
    assert_eq!(step(&mut rt, Direction::Right, &windows), windows[2]);
    assert_eq!(frames(&rt, &windows), [LEFT, LEFT, LEFT, RIGHT]);
    // The column from the free edge slides in over the one before it. The one from the pinned
    // side is in its place already, so the one before it slides off it, still on top.
    let top = Some(windows[1].clone());
    assert_eq!(rt.backend.slide_tops, [top.clone(), top]);
    for (window, (x, _)) in &rt.backend.slides {
        let place = if *window == windows[3] {
            642..=642
        } else {
            -633..=4
        };
        assert!(place.contains(x), "{window:?} slid to {x}");
    }
}

#[test]
fn no_window_trades_places_with_the_pinned_one() {
    let (mut rt, windows) = first_pinned();
    let cancelled = AtomicBool::new(false);
    let order = |rt: &Runtime| rt.workspaces.engine(WorkspaceId::ONE).bound_windows();
    rt.reorder_focused(Direction::Right, single_display(), &cancelled)
        .unwrap();
    assert_eq!(order(&rt), windows);

    // Nor does one stacked in the column beside it.
    observe(&mut rt, &windows[2], &windows);
    rt.reorder_focused(Direction::Down, single_display(), &cancelled)
        .unwrap();
    let engine = rt.workspaces.engine(WorkspaceId::ONE);
    assert_eq!(engine.column_windows(&windows[2]), windows[1..3]);
    rt.reorder_focused(Direction::Left, single_display(), &cancelled)
        .unwrap();
    assert_eq!(order(&rt), windows);
    assert_eq!(rt.backend.frames[&windows[0]], LEFT);
    let half = |y| rect(642, y, 634, 394);
    assert_eq!(rt.backend.frames[&windows[1]], half(4));
    assert_eq!(rt.backend.frames[&windows[2]], half(402));
}

#[test]
fn a_pin_lets_go_and_gives_way_to_another() {
    let (mut rt, windows) = first_pinned();
    pin(&mut rt);
    assert_eq!(rt.pin_notice, Some("Column unpinned"));
    // It scrolls out of view like any other.
    observe(&mut rt, &windows[2], &windows);
    assert_eq!(frames(&rt, &windows), [RIGHT, LEFT, RIGHT, RIGHT]);

    let (mut rt, windows) = first_pinned();
    assert_eq!(step(&mut rt, Direction::Right, &windows), windows[3]);
    pin(&mut rt);
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(frames(&rt, &windows), [LEFT, LEFT, LEFT, RIGHT]);
}

#[test]
fn a_window_opened_from_the_pinned_column_lands_beside_the_column_in_view() {
    let (mut rt, mut windows) = first_pinned();
    observe(&mut rt, &windows[2], &windows);
    observe(&mut rt, &windows[0], &windows);
    let new = window(20);
    windows.push(new.clone());
    observe(&mut rt, &new, &windows);
    assert_eq!(
        rt.workspaces.engine(WorkspaceId::ONE).bound_windows(),
        [0, 1, 2, 4, 3].map(|index: usize| windows[index].clone())
    );
    assert_eq!(rt.backend.frames[&windows[0]], LEFT);
    assert_eq!(rt.backend.frames[&new], RIGHT);
}

#[test]
fn a_pin_outlives_a_restart() {
    let (rt, windows) = first_pinned();
    let saved = serde_json::to_string(rt.backend.workspace_state.as_ref().unwrap()).unwrap();
    let mut rt = WorkspaceRuntime::with_backend_config_state(
        ManagementScope::Both,
        FakeBackend::default(),
        HashMap::new(),
        config(),
        Some(serde_json::from_str(&saved).unwrap()),
    );
    // As after a click or `Command+Tab`, which only a cycle sees.
    for index in [2, 1, 3] {
        observe(&mut rt, &windows[index], &windows);
        assert_eq!(frames(&rt, &windows), [LEFT, RIGHT, RIGHT, RIGHT]);
    }
}
