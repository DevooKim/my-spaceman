//! My Spaceman: Scroll columns of their own widths (MY-136) end to end.

use super::scroll_layout::{observe, observe_on, single_display};
use super::*;
use crate::column_width::ColumnWidthChange;

fn scroll() -> Config {
    Config::parse("version = 1\n[settings]\nlayout = \"scroll\"\n").unwrap()
}

/// The 1280-point main display with another display to its right.
pub(super) fn beside_another() -> macos::DisplayOutputs {
    macos::DisplayOutputs::new(vec![
        macos::DisplayOutput {
            id: "main-id".into(),
            name: "Main".into(),
            frame: rect(0, 0, 1280, 800),
            is_main: true,
        },
        macos::DisplayOutput {
            id: "right-id".into(),
            name: "Right".into(),
            frame: rect(1280, 0, 1280, 800),
            is_main: false,
        },
    ])
    .unwrap()
}

/// A runtime showing `count` windows, each opened as a new column with focus.
pub(super) fn opened(
    config: Config,
    count: u32,
    outputs: &macos::DisplayOutputs,
) -> (WorkspaceRuntime<FakeBackend>, Vec<crate::PhysicalWindowId>) {
    let windows: Vec<_> = (0..count).map(|index| window(10 + index)).collect();
    let mut rt = runtime_with_config(FakeBackend::default(), config);
    for shown in 1..=windows.len() {
        observe_on(
            &mut rt,
            outputs.clone(),
            &windows[shown - 1],
            &windows[..shown],
        );
    }
    (rt, windows)
}

fn width(rt: &mut WorkspaceRuntime<FakeBackend>, change: ColumnWidthChange) -> Result<(), String> {
    rt.column_width_focused(change, single_display(), &AtomicBool::new(false))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn focus(rt: &mut WorkspaceRuntime<FakeBackend>, direction: Direction) -> crate::PhysicalWindowId {
    rt.focus_relative(direction, single_display(), &AtomicBool::new(false))
        .unwrap();
    rt.backend.focused.clone().unwrap()
}

#[test]
fn columns_keep_their_own_widths_and_scroll_the_least_each_way() {
    let (mut rt, windows) = opened(scroll(), 3, &single_display());
    let frames = |rt: &WorkspaceRuntime<FakeBackend>| -> Vec<crate::Rect> {
        windows
            .iter()
            .map(|window| rt.backend.frames[window])
            .collect()
    };
    // New columns are half the display: the third scrolled the first out of view.
    let half = |x| rect(x, 0, 640, 800);
    assert_eq!(frames(&rt), [half(640), half(0), half(640)]);

    // A third of the display for the last column. The strip never shows empty space past its
    // end, so it moves back by the width the column gave up, and the first column comes back
    // into view past the free left edge, its center off the display.
    width(&mut rt, ColumnWidthChange::Prev).unwrap();
    assert_eq!(
        frames(&rt),
        [rect(-426, 0, 639, 800), half(213), rect(853, 0, 427, 800)]
    );

    // Left to the middle column, whole in view: nothing scrolls.
    assert_eq!(focus(&mut rt, Direction::Left), windows[1]);
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(frames(&rt)[1..], [half(213), rect(853, 0, 427, 800)]);

    // Left again: the strip moves back to its start; the last column, wholly past the right
    // edge, waits behind the focused tile.
    assert_eq!(focus(&mut rt, Direction::Left), windows[0]);
    observe(&mut rt, &windows[0], &windows);
    assert_eq!(frames(&rt), [half(0), half(640), half(0)]);

    // Right twice: the strip moves the least that shows the last column whole.
    assert_eq!(focus(&mut rt, Direction::Right), windows[1]);
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(frames(&rt), [half(0), half(640), half(640)]);
    assert_eq!(focus(&mut rt, Direction::Right), windows[2]);
    observe(&mut rt, &windows[2], &windows);
    assert_eq!(
        frames(&rt),
        [rect(-426, 0, 639, 800), half(213), rect(853, 0, 427, 800)]
    );
}

#[test]
fn a_column_partly_in_view_stays_past_a_free_edge_and_waits_at_a_shared_one() {
    for (outputs, shared) in [(single_display(), false), (beside_another(), true)] {
        let (mut rt, windows) = opened(scroll(), 2, &outputs);
        rt.focus_relative(Direction::Left, outputs.clone(), &AtomicBool::new(false))
            .unwrap();
        assert_eq!(rt.backend.focused.as_ref(), Some(&windows[0]));
        observe_on(&mut rt, outputs.clone(), &windows[0], &windows);
        // Two thirds for the first column: the second, half the display, runs 213 points
        // past the right edge with its center still on the display.
        rt.column_width_focused(
            ColumnWidthChange::Next,
            outputs.clone(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(rt.backend.frames[&windows[0]], rect(0, 0, 853, 800));
        let second = if shared {
            rect(0, 0, 853, 800)
        } else {
            rect(853, 0, 640, 800)
        };
        assert_eq!(rt.backend.frames[&windows[1]], second, "shared: {shared}");

        // Seen there again, it stays a healthy tile of its workspace: nothing is written.
        rt.backend.calls.clear();
        observe_on(&mut rt, outputs.clone(), &windows[0], &windows);
        assert_eq!(rt.backend.frames[&windows[1]], second);
        assert!(
            !rt.backend
                .calls
                .iter()
                .any(|call| matches!(call, BackendCall::Apply(..) | BackendCall::SetPosition(..))),
            "{:?}",
            rt.backend.calls
        );
        assert_eq!(
            rt.workspaces.workspace_of(&windows[1]),
            Some(WorkspaceId::ONE)
        );
        assert!(rt.parked.is_empty());
        let tiles = rt.navigation_tiles(&outputs);
        assert!(tiles.iter().any(|tile| tile.frame == second));
    }
}

#[test]
fn width_commands_change_the_focused_column_at_once() {
    let (mut rt, windows) = opened(scroll(), 2, &single_display());
    let cancelled = AtomicBool::new(false);
    // Full width, then back.
    width(&mut rt, ColumnWidthChange::Full).unwrap();
    assert_eq!(rt.backend.frames[&windows[1]], rect(0, 0, 1280, 800));
    width(&mut rt, ColumnWidthChange::Full).unwrap();
    assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 640, 800));

    // `resize grow` on a lone tile: its column five points of percentage wider.
    rt.resize_focused(ResizeDirection::Grow, single_display(), &cancelled)
        .unwrap();
    assert_eq!(rt.backend.frames[&windows[1]], rect(576, 0, 704, 800));
    rt.resize_focused(ResizeDirection::Shrink, single_display(), &cancelled)
        .unwrap();
    assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 640, 800));
    // `resize width` sets it.
    rt.resize_focused_to(crate::Axis::Horizontal, 400, single_display(), &cancelled)
        .unwrap();
    assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 400, 800));

    // Stacked into the first column, `resize grow` changes its height again.
    rt.reorder_focused(Direction::Down, single_display(), &cancelled)
        .unwrap();
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(rt.backend.frames[&windows[1]], rect(0, 400, 1280, 400));
    rt.resize_focused(ResizeDirection::Grow, single_display(), &cancelled)
        .unwrap();
    let grown = rt.backend.frames[&windows[1]];
    assert_eq!(grown.width, 1280);
    assert!(grown.height > 400, "{grown:?}");

    // Equal columns have no widths to change, and say so.
    let equal =
        Config::parse("version = 1\n[settings]\nlayout = \"scroll\"\nscroll_visible_columns = 2\n")
            .unwrap();
    let (mut rt, _) = opened(equal, 2, &single_display());
    let error = width(&mut rt, ColumnWidthChange::Next).unwrap_err();
    assert!(error.contains("scroll_visible_columns"), "{error}");
}

#[test]
fn balance_evens_a_stack_then_the_columns() {
    let (mut rt, windows) = opened(scroll(), 3, &single_display());
    let cancelled = AtomicBool::new(false);
    let balance = |rt: &mut WorkspaceRuntime<FakeBackend>| {
        rt.balance_focused(single_display(), &AtomicBool::new(false))
            .unwrap();
        [0, 1, 2].map(|index: usize| rt.backend.frames[&windows[index]])
    };
    // The third column, alone in it: every column a third of the display, saved.
    rt.backend.workspace_state = None;
    rt.backend.slides.clear();
    let thirds = [
        rect(0, 0, 426, 800),
        rect(426, 0, 427, 800),
        rect(853, 0, 427, 800),
    ];
    assert_eq!(balance(&mut rt), thirds);
    assert!(rt.backend.workspace_state.is_some());
    assert!(!rt.backend.slides.is_empty());

    // Stacked under the second and taller: first their heights, then the two columns.
    rt.reorder_focused(Direction::Down, single_display(), &cancelled)
        .unwrap();
    observe(&mut rt, &windows[2], &windows);
    rt.resize_focused(ResizeDirection::Grow, single_display(), &cancelled)
        .unwrap();
    assert_eq!(
        balance(&mut rt),
        [thirds[0], rect(426, 0, 427, 400), rect(426, 400, 427, 400)]
    );
    let halves = [
        rect(0, 0, 640, 800),
        rect(640, 0, 640, 400),
        rect(640, 400, 640, 400),
    ];
    assert_eq!(balance(&mut rt), halves);
    // Even already: nothing is written.
    rt.backend.calls.clear();
    assert_eq!(balance(&mut rt), halves);
    assert!(rt.backend.calls.is_empty(), "{:?}", rt.backend.calls);
}

#[test]
fn balance_shares_what_a_window_that_refuses_its_width_leaves() {
    let (mut rt, windows) = opened(scroll(), 2, &single_display());
    width(&mut rt, ColumnWidthChange::Prev).unwrap();
    // Only writing the first column at half the display shows what its window needs.
    rt.backend.minimum_widths.insert(windows[0].clone(), 800);
    rt.balance_focused(single_display(), &AtomicBool::new(false))
        .unwrap();
    assert_eq!(rt.backend.frames[&windows[0]], rect(0, 0, 800, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(800, 0, 480, 800));
}

#[test]
fn widths_stay_with_their_columns_through_stack_and_expel() {
    let (mut rt, windows) = opened(scroll(), 3, &single_display());
    let cancelled = AtomicBool::new(false);
    // The middle column a third wide.
    assert_eq!(focus(&mut rt, Direction::Left), windows[1]);
    observe(&mut rt, &windows[1], &windows);
    width(&mut rt, ColumnWidthChange::Prev).unwrap();
    assert_eq!(rt.backend.frames[&windows[1]].width, 427);

    // The last column stacks into it and takes its width.
    assert_eq!(focus(&mut rt, Direction::Right), windows[2]);
    observe(&mut rt, &windows[2], &windows);
    rt.reorder_focused(Direction::Down, single_display(), &cancelled)
        .unwrap();
    observe(&mut rt, &windows[2], &windows);
    assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 426, 400));
    assert_eq!(rt.backend.frames[&windows[2]], rect(640, 400, 426, 400));

    // Expelled, it opens at the default width; the column it left keeps its third.
    rt.reorder_focused(Direction::Down, single_display(), &cancelled)
        .unwrap();
    observe(&mut rt, &windows[2], &windows);
    assert_eq!(rt.backend.frames[&windows[1]], rect(213, 0, 427, 800));
    assert_eq!(rt.backend.frames[&windows[2]], rect(640, 0, 640, 800));
}

#[test]
fn widths_outlive_a_restart_and_older_or_damaged_state_still_loads() {
    let (mut rt, windows) = opened(scroll(), 2, &single_display());
    width(&mut rt, ColumnWidthChange::Prev).unwrap();
    let saved = serde_json::to_value(rt.backend.workspace_state.as_ref().unwrap()).unwrap();
    let restarted = |saved: serde_json::Value| {
        let mut rt = WorkspaceRuntime::with_backend_config_state(
            ManagementScope::Both,
            FakeBackend::default(),
            HashMap::new(),
            scroll(),
            Some(serde_json::from_value(saved).unwrap()),
        );
        observe(&mut rt, &windows[1], &windows);
        rt.backend.frames[&windows[1]]
    };
    assert_eq!(restarted(saved.clone()), rect(640, 0, 426, 800));

    // Written by upstream or an earlier build: every column at the default width.
    let mut older = saved.clone();
    older.as_object_mut().unwrap().remove("scroll_columns");
    assert_eq!(restarted(older), rect(640, 0, 640, 800));

    // A width out of range is brought into it, and an entry for no tile here is ignored.
    let mut damaged = saved;
    damaged["scroll_columns"] =
        serde_json::json!([[{"slots": [77], "width": 1200}, {"slots": [2], "width": 99_999}]]);
    assert_eq!(restarted(damaged), rect(0, 0, 1280, 800));
}

#[test]
fn a_focus_command_slides_a_strip_of_mixed_widths() {
    let (mut rt, windows) = opened(scroll(), 3, &single_display());
    // The first column a third wide, then back to the last.
    assert_eq!(focus(&mut rt, Direction::Left), windows[1]);
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(focus(&mut rt, Direction::Left), windows[0]);
    observe(&mut rt, &windows[0], &windows);
    width(&mut rt, ColumnWidthChange::Prev).unwrap();
    assert_eq!(focus(&mut rt, Direction::Right), windows[1]);
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(focus(&mut rt, Direction::Right), windows[2]);
    observe(&mut rt, &windows[2], &windows);
    assert_eq!(rt.backend.frames[&windows[1]], rect(0, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[2]], rect(640, 0, 640, 800));

    // Left to the middle scrolls nothing; left to the first slides the strip 426 points.
    rt.backend.slides.clear();
    assert_eq!(focus(&mut rt, Direction::Left), windows[1]);
    assert!(rt.backend.slides.is_empty());
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(focus(&mut rt, Direction::Left), windows[0]);
    let last = |window: &crate::PhysicalWindowId| {
        rt.backend
            .slides
            .iter()
            .rev()
            .find(|(slid, _)| slid == window)
            .map(|(_, position)| *position)
    };
    assert_eq!(last(&windows[0]), Some((0, 0)));
    assert_eq!(last(&windows[1]), Some((426, 0)));
    assert_eq!(last(&windows[2]), Some((1066, 0)));
    // The last column, now mostly past the free right edge, stays at its place.
    assert_eq!(rt.backend.frames[&windows[0]], rect(0, 0, 426, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(426, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[2]], rect(1066, 0, 640, 800));
}
