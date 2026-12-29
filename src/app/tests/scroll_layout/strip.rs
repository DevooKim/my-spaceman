//! My Spaceman: a Scroll strip keeps every column that reaches the display at its place, a
//! column is as wide as its window's minimum, and every change of the strip slides (MY-139).

use super::super::scroll_widths::{beside_another, opened};
use super::super::*;
use super::{observe, observe_on, single_display};
use crate::column_command::{ColumnCommand, ColumnMove, Side};
use crate::column_width::ColumnWidthChange;

fn scroll(extra: &str) -> Config {
    Config::parse(&format!(
        "version = 1\n[settings]\nlayout = \"scroll\"\n{extra}"
    ))
    .unwrap()
}

type Runtime = WorkspaceRuntime<FakeBackend>;

/// The last column as [`overhanging`] leaves it: 214 of its 640 points in view, its window's
/// center past the display's right edge.
const PAST_THE_EDGE: crate::Rect = rect(1066, 0, 640, 800);

fn focus(rt: &mut Runtime, direction: Direction) {
    rt.focus_relative(direction, single_display(), &AtomicBool::new(false))
        .unwrap();
}

fn width(rt: &mut Runtime, change: ColumnWidthChange) {
    rt.column_width_focused(change, single_display(), &AtomicBool::new(false))
        .unwrap();
}

/// Three half-display columns, the middle one a third wide, the first one focused.
fn overhanging(config: Config) -> (Runtime, Vec<crate::PhysicalWindowId>) {
    let (mut rt, windows) = opened(config, 3, &single_display());
    focus(&mut rt, Direction::Left);
    observe(&mut rt, &windows[1], &windows);
    width(&mut rt, ColumnWidthChange::Prev);
    focus(&mut rt, Direction::Left);
    observe(&mut rt, &windows[0], &windows);
    assert_eq!(rt.backend.frames[&windows[0]], rect(0, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 426, 800));
    assert_eq!(rt.backend.frames[&windows[2]], PAST_THE_EDGE);
    assert!(!single_display().main().frame.contains_center(PAST_THE_EDGE));
    (rt, windows)
}

fn writes(rt: &Runtime) -> Vec<&BackendCall> {
    rt.backend
        .calls
        .iter()
        .filter(|call| matches!(call, BackendCall::Apply(..) | BackendCall::SetPosition(..)))
        .collect()
}

fn slid(rt: &Runtime, window: &crate::PhysicalWindowId) -> Vec<(i32, i32)> {
    rt.backend
        .slides
        .iter()
        .filter(|(slid, _)| slid == window)
        .map(|(_, position)| *position)
        .collect()
}

#[test]
fn a_tile_past_a_free_edge_stays_a_tile_of_its_workspace_cycle_after_cycle() {
    let (mut rt, windows) = overhanging(scroll(""));
    rt.backend.calls.clear();
    for _ in 0..3 {
        observe(&mut rt, &windows[0], &windows);
    }
    // Observed, bound, never parked, never written again, never recovered as stranded.
    assert_eq!(rt.backend.frames[&windows[2]], PAST_THE_EDGE);
    assert!(writes(&rt).is_empty(), "{:?}", rt.backend.calls);
    assert_eq!(
        rt.workspaces.workspace_of(&windows[2]),
        Some(WorkspaceId::ONE)
    );
    assert!(
        rt.workspaces
            .engine(WorkspaceId::ONE)
            .bound_windows()
            .contains(&windows[2])
    );
    assert!(rt.parked.is_empty());
    // Only the strip's own frame counts: the window anywhere else off screen does not.
    assert!(rt.strip_overhang.accepts(&windows[2], PAST_THE_EDGE));
    assert!(
        !rt.strip_overhang
            .accepts(&windows[2], rect(1180, 0, 640, 800))
    );
    assert!(!rt.strip_overhang.accepts(&windows[1], PAST_THE_EDGE));
}

#[test]
fn a_tile_past_a_free_edge_parks_whole_on_its_display_and_comes_back_to_its_place() {
    let (mut rt, windows) = overhanging(scroll(""));
    let cancelled = AtomicBool::new(false);
    rt.switch(ws(2), single_display(), &cancelled).unwrap();
    // Its recovery frame is wholly on the display, so a pause or a crash recovery brings it
    // back in view.
    assert_eq!(rt.parked.get(&windows[2]), Some(&rect(640, 0, 640, 800)));
    assert_eq!(rt.parked.get(&windows[0]), Some(&rect(0, 0, 640, 800)));

    rt.switch(WorkspaceId::ONE, single_display(), &cancelled)
        .unwrap();
    observe(&mut rt, &windows[0], &windows);
    assert!(rt.parked.is_empty());
    assert_eq!(rt.backend.frames[&windows[2]], PAST_THE_EDGE);
    assert_eq!(
        rt.workspaces.workspace_of(&windows[2]),
        Some(WorkspaceId::ONE)
    );
}

#[test]
fn pause_and_quit_bring_a_tile_past_a_free_edge_wholly_on_screen() {
    let (mut rt, windows) = overhanging(scroll(""));
    let Some(WorkerResult::Restored { failed }) = rt.execute(
        WorkerCommand::RestoreAll(Some(single_display())),
        &AtomicBool::new(false),
    ) else {
        panic!("missing restoration result");
    };
    assert_eq!(failed, 0);
    // Moved by position only, its size kept; the tiles in view stay where they are.
    assert_eq!(rt.backend.frames[&windows[2]], rect(640, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[0]], rect(0, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 426, 800));
    assert!(rt.backend.persisted.is_empty());
}

#[test]
fn a_display_beside_the_free_edge_sends_the_tile_behind_the_focused_one() {
    let (mut rt, windows) = overhanging(scroll(""));
    observe_on(&mut rt, beside_another(), &windows[0], &windows);
    // The edge is shared now: the window would show on the neighbor, so it waits behind the
    // focused tile instead, and stays a tile of its workspace.
    assert_eq!(rt.backend.frames[&windows[2]], rect(0, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 426, 800));
    assert_eq!(
        rt.workspaces.workspace_of(&windows[2]),
        Some(WorkspaceId::ONE)
    );
    assert!(!rt.strip_overhang.accepts(&windows[2], PAST_THE_EDGE));
}

#[test]
fn a_window_wider_than_its_column_widens_the_column_as_soon_as_it_refuses() {
    let (mut rt, windows) = overhanging(scroll(""));
    rt.backend.minimum_widths.insert(windows[2].clone(), 800);
    // Focused for the first time, it refuses its 640 points: the same command learns its
    // minimum and lays the strip out again, the whole window in view and the column before it
    // ending where it starts.
    focus(&mut rt, Direction::Right);
    observe(&mut rt, &windows[1], &windows);
    focus(&mut rt, Direction::Right);
    assert_eq!(rt.backend.frames[&windows[2]], rect(480, 0, 800, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(53, 0, 427, 800));
    observe(&mut rt, &windows[2], &windows);
    assert_eq!(rt.backend.frames[&windows[2]], rect(480, 0, 800, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(53, 0, 427, 800));

    // Its column keeps its own width, which it returns to once the window accepts it.
    let output = single_display().main().frame;
    let settings = rt.layout_settings(WorkspaceId::ONE, output);
    assert_eq!(
        rt.workspaces
            .engine(WorkspaceId::ONE)
            .column_width_units(&windows[2], &settings),
        Some(1800)
    );

    // Back on the first column it reaches further past the edge, still at its place.
    focus(&mut rt, Direction::Left);
    observe(&mut rt, &windows[1], &windows);
    focus(&mut rt, Direction::Left);
    observe(&mut rt, &windows[0], &windows);
    observe(&mut rt, &windows[0], &windows);
    assert_eq!(rt.backend.frames[&windows[2]], rect(1066, 0, 800, 800));
    assert_eq!(
        rt.workspaces.workspace_of(&windows[2]),
        Some(WorkspaceId::ONE)
    );
}

#[test]
fn a_known_minimum_width_does_not_scroll_a_column_already_in_view() {
    let (mut rt, windows) = overhanging(scroll(""));
    rt.backend.minimum_widths.insert(windows[0].clone(), 700);
    width(&mut rt, ColumnWidthChange::Prev);
    let places = [rect(0, 0, 700, 800), rect(700, 0, 426, 800)];
    assert_eq!(rt.backend.frames[&windows[0]], places[0]);
    assert_eq!(rt.backend.frames[&windows[1]], places[1]);
    focus(&mut rt, Direction::Right);
    assert_eq!(rt.backend.focused.as_ref(), Some(&windows[1]));
    assert_eq!(rt.backend.frames[&windows[0]], places[0]);
    assert_eq!(rt.backend.frames[&windows[1]], places[1]);
}

#[test]
fn a_full_width_column_waits_behind_the_next_one_as_soon_as_focus_leaves_it() {
    let (mut rt, windows) = opened(scroll(""), 2, &single_display());
    width(&mut rt, ColumnWidthChange::Full);
    focus(&mut rt, Direction::Left);
    width(&mut rt, ColumnWidthChange::Full);
    for direction in [Direction::Right, Direction::Left] {
        rt.backend.slides.clear();
        focus(&mut rt, direction);
        assert!(!rt.backend.slides.is_empty());
        for window in &windows {
            assert_eq!(rt.backend.frames[window], rect(0, 0, 1280, 800));
        }
    }
}

#[test]
fn a_click_on_a_column_partly_in_view_slides_it_whole_into_view() {
    let (mut rt, windows) = overhanging(scroll(""));
    rt.backend.slides.clear();
    // macOS reports the click's focus change; the cycle scrolls and slides.
    observe(&mut rt, &windows[2], &windows);
    let path = slid(&rt, &windows[2]);
    assert!(path.len() > 2, "{path:?}");
    assert!(
        path.iter().all(|&(x, _)| (640..1066).contains(&x)),
        "{path:?}"
    );
    assert_eq!(path.last(), Some(&(640, 0)));
    assert_eq!(rt.backend.frames[&windows[2]], rect(640, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(213, 0, 427, 800));
}

#[test]
fn every_change_of_the_strip_slides_and_scroll_animation_off_writes_it_at_once() {
    for animate in [true, false] {
        let config = scroll(if animate {
            ""
        } else {
            "scroll_animation = false"
        });
        let (mut rt, windows) = opened(config, 3, &single_display());
        let cancelled = AtomicBool::new(false);
        let mut changes = Vec::new();
        let mut record = |rt: &mut Runtime, change: &str| {
            changes.push((change.to_owned(), !rt.backend.slides.is_empty()));
            rt.backend.slides.clear();
        };
        rt.backend.slides.clear();

        // A column growing to the full display takes its size before it slides.
        rt.backend.calls.clear();
        width(&mut rt, ColumnWidthChange::Full);
        assert_eq!(rt.backend.frames[&windows[2]], rect(0, 0, 1280, 800));
        let grown = rt.backend.calls.iter().position(|call| {
            *call == BackendCall::Apply(windows[2].clone(), rect(640, 0, 1280, 800))
        });
        assert_eq!(grown.is_some(), animate, "{:?}", rt.backend.calls);
        record(&mut rt, "width");
        width(&mut rt, ColumnWidthChange::Full);
        record(&mut rt, "width back");

        rt.column_command(
            ColumnCommand::Move(ColumnMove::Side(Side::Left)),
            single_display(),
            &cancelled,
        )
        .unwrap();
        assert_eq!(rt.backend.frames[&windows[2]], rect(0, 0, 640, 800));
        assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 640, 800));
        record(&mut rt, "column move");
        observe(&mut rt, &windows[2], &windows);

        rt.reorder_focused(Direction::Down, single_display(), &cancelled)
            .unwrap();
        assert_eq!(rt.backend.frames[&windows[2]], rect(0, 400, 640, 400));
        record(&mut rt, "restack");
        observe(&mut rt, &windows[2], &windows);
        rt.reorder_focused(Direction::Down, single_display(), &cancelled)
            .unwrap();
        record(&mut rt, "expel");
        observe(&mut rt, &windows[2], &windows);

        // The first column closing: from a cycle, the focused column slides to the start and
        // the last one comes into view.
        assert_eq!(rt.backend.frames[&windows[0]], rect(0, 0, 640, 800));
        assert_eq!(rt.backend.frames[&windows[2]], rect(640, 0, 640, 800));
        rt.backend.frames.remove(&windows[0]);
        let remaining = [windows[2].clone(), windows[1].clone()];
        observe(&mut rt, &windows[2], &remaining);
        assert_eq!(rt.backend.frames[&windows[2]], rect(0, 0, 640, 800));
        assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 640, 800));
        record(&mut rt, "close");

        assert!(
            changes.iter().all(|(_, slid)| *slid == animate),
            "animate {animate}: {changes:?}"
        );
    }
}
