//! My Spaceman: the Scroll layout's `column` commands and `scroll_center_focused_column`
//! (MY-137) end to end.

use super::scroll_layout::{observe, single_display};
use super::scroll_widths::opened;
use super::*;
use crate::column_command::{ColumnCommand, ColumnEnd, ColumnMove, Side};

fn config(extra: &str) -> Config {
    Config::parse(&format!(
        "version = 1\n[settings]\nlayout = \"scroll\"\n{extra}"
    ))
    .unwrap()
}

type Runtime = WorkspaceRuntime<FakeBackend>;

fn column(rt: &mut Runtime, command: ColumnCommand) -> Result<(), String> {
    rt.column_command(command, single_display(), &AtomicBool::new(false))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn step(side: Side) -> ColumnCommand {
    ColumnCommand::Move(ColumnMove::Side(side))
}

/// `windows` in the order of the strip's tiles, each column's tiles top to bottom.
fn strip(rt: &Runtime) -> Vec<Vec<crate::PhysicalWindowId>> {
    let engine = rt.workspaces.engine(WorkspaceId::ONE);
    let layout = engine.layout();
    layout
        .strip_column_slots()
        .into_iter()
        .map(|column| {
            column
                .into_iter()
                .map(|slot| {
                    engine
                        .model()
                        .slot(slot)
                        .and_then(|slot| slot.bound_window().cloned())
                        .unwrap()
                })
                .collect()
        })
        .collect()
}

fn focus(rt: &mut Runtime, window: &crate::PhysicalWindowId, windows: &[crate::PhysicalWindowId]) {
    observe(rt, window, windows);
}

fn x(rt: &Runtime, window: &crate::PhysicalWindowId) -> i32 {
    rt.backend.frames[window].x
}

#[test]
fn always_centers_each_focus_and_on_overflow_only_a_column_that_was_not_whole() {
    // Three half-width columns on a 1280 display: 640 points each.
    let (mut rt, windows) = opened(
        config("scroll_center_focused_column = \"always\"\n"),
        3,
        &single_display(),
    );
    // The last column was opened with focus and centered: space shows past the strip's end.
    assert_eq!(x(&rt, &windows[2]), 320);
    focus(&mut rt, &windows[0], &windows);
    assert_eq!(x(&rt, &windows[0]), 320);
    focus(&mut rt, &windows[1], &windows);
    assert_eq!(x(&rt, &windows[1]), 320);

    let (mut rt, windows) = opened(
        config("scroll_center_focused_column = \"on_overflow\"\n"),
        3,
        &single_display(),
    );
    // Opening the third scrolled to it: centered at the end of the strip.
    assert_eq!(x(&rt, &windows[2]), 640);
    // The second is whole in view: nothing scrolls.
    focus(&mut rt, &windows[1], &windows);
    assert_eq!(x(&rt, &windows[1]), 0);
    // The first is not: it is centered, as far as the strip's start allows.
    focus(&mut rt, &windows[0], &windows);
    assert_eq!(x(&rt, &windows[0]), 0);
}

#[test]
fn column_center_holds_any_column_in_the_middle_and_lets_go() {
    let (mut rt, windows) = opened(config(""), 2, &single_display());
    // Two halves fill the display. The first, centered, leaves the second partly in view.
    focus(&mut rt, &windows[0], &windows);
    for _ in 0..2 {
        rt.backend.slides.clear();
        column(&mut rt, ColumnCommand::Center).unwrap();
        assert!(!rt.backend.slides.is_empty());
        // It stays through the next cycle.
        focus(&mut rt, &windows[0], &windows);
        assert_eq!((x(&rt, &windows[0]), x(&rt, &windows[1])), (320, 960));
        // The same command puts the strip back.
        column(&mut rt, ColumnCommand::Center).unwrap();
        assert_eq!((x(&rt, &windows[0]), x(&rt, &windows[1])), (0, 640));
    }
    // So does focus on the other column.
    column(&mut rt, ColumnCommand::Center).unwrap();
    rt.focus_relative(Direction::Right, single_display(), &AtomicBool::new(false))
        .unwrap();
    assert_eq!((x(&rt, &windows[0]), x(&rt, &windows[1])), (0, 640));
}

#[test]
fn focus_first_and_last_go_to_the_end_columns() {
    let (mut rt, windows) = opened(config(""), 3, &single_display());
    column(&mut rt, ColumnCommand::Focus(ColumnEnd::First)).unwrap();
    assert_eq!(rt.backend.focused.as_ref(), Some(&windows[0]));
    column(&mut rt, ColumnCommand::Focus(ColumnEnd::Last)).unwrap();
    assert_eq!(rt.backend.focused.as_ref(), Some(&windows[2]));

    // Stacked, the end column's most recently focused tile is the one focused.
    observe(&mut rt, &windows[1], &windows);
    rt.reorder_focused(Direction::Down, single_display(), &AtomicBool::new(false))
        .unwrap();
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(
        strip(&rt),
        [
            vec![windows[0].clone(), windows[1].clone()],
            vec![windows[2].clone()]
        ]
    );
    focus(&mut rt, &windows[0], &windows);
    column(&mut rt, ColumnCommand::Focus(ColumnEnd::Last)).unwrap();
    assert_eq!(rt.backend.focused.as_ref(), Some(&windows[2]));
}

#[test]
fn a_moved_column_keeps_its_tiles_and_width_and_stays_in_view() {
    let (mut rt, windows) = opened(config(""), 3, &single_display());
    // 2 stacked under 1, the column a third wide.
    focus(&mut rt, &windows[1], &windows);
    rt.reorder_focused(Direction::Down, single_display(), &AtomicBool::new(false))
        .unwrap();
    observe(&mut rt, &windows[1], &windows);
    rt.column_width_focused(
        crate::column_width::ColumnWidthChange::Prev,
        single_display(),
        &AtomicBool::new(false),
    )
    .unwrap();
    let (a, b, c) = (windows[0].clone(), windows[1].clone(), windows[2].clone());
    assert_eq!(strip(&rt), [vec![a.clone(), b.clone()], vec![c.clone()]]);
    assert_eq!(rt.backend.frames[&a].width, 426);

    // Right: the stacked column swaps with the last one and its width goes with it.
    column(&mut rt, step(Side::Right)).unwrap();
    assert_eq!(strip(&rt), [vec![c.clone()], vec![a.clone(), b.clone()]]);
    assert_eq!(rt.backend.frames[&a].width, 426);
    assert_eq!(rt.backend.frames[&b].width, 426);
    assert_eq!(rt.backend.frames[&c].width, 640);
    // The focused column is whole in view.
    assert!(x(&rt, &b) >= 0 && x(&rt, &b) + 426 <= 1280);
    // The stack shares its column, written at once.
    assert_eq!(rt.backend.frames[&a].x, rt.backend.frames[&b].x);

    // At the end: nothing, and no error.
    column(&mut rt, step(Side::Right)).unwrap();
    assert_eq!(strip(&rt), [vec![c.clone()], vec![a.clone(), b.clone()]]);

    column(
        &mut rt,
        ColumnCommand::Move(ColumnMove::End(ColumnEnd::First)),
    )
    .unwrap();
    assert_eq!(strip(&rt), [vec![a.clone(), b.clone()], vec![c.clone()]]);
    column(
        &mut rt,
        ColumnCommand::Move(ColumnMove::End(ColumnEnd::Last)),
    )
    .unwrap();
    assert_eq!(strip(&rt), [vec![c.clone()], vec![a.clone(), b.clone()]]);
    column(&mut rt, step(Side::Left)).unwrap();
    assert_eq!(strip(&rt), [vec![a.clone(), b.clone()], vec![c]]);
    assert_eq!(rt.backend.frames[&a].width, 426);
}

#[test]
fn consume_or_expel_goes_sideways_and_does_nothing_at_the_ends() {
    let (mut rt, windows) = opened(config(""), 3, &single_display());
    let [a, b, c] = [windows[0].clone(), windows[1].clone(), windows[2].clone()];
    let consume = |rt: &mut Runtime, side| column(rt, ColumnCommand::ConsumeOrExpel(side));
    // The last column has no neighbor on its right.
    consume(&mut rt, Side::Right).unwrap();
    assert_eq!(
        strip(&rt),
        [vec![a.clone()], vec![b.clone()], vec![c.clone()]]
    );
    // Left: it joins the middle column at the bottom.
    consume(&mut rt, Side::Left).unwrap();
    assert_eq!(strip(&rt), [vec![a.clone()], vec![b.clone(), c.clone()]]);
    // Stacked, it leaves for a column of its own on the right, at the default width.
    consume(&mut rt, Side::Right).unwrap();
    assert_eq!(
        strip(&rt),
        [vec![a.clone()], vec![b.clone()], vec![c.clone()]]
    );
    assert_eq!(rt.backend.frames[&c].width, 640);
    // And on the left when it asks for the left: stacked again, then expelled leftwards.
    consume(&mut rt, Side::Left).unwrap();
    consume(&mut rt, Side::Left).unwrap();
    assert_eq!(
        strip(&rt),
        [vec![a.clone()], vec![c.clone()], vec![b.clone()]]
    );
    // The first column has no neighbor on its left.
    focus(&mut rt, &a, &windows);
    consume(&mut rt, Side::Left).unwrap();
    assert_eq!(strip(&rt), [vec![a], vec![c], vec![b]]);
}

/// Workspace 3 is a Dwindle workspace; the others scroll.
fn scroll_and_dwindle() -> Config {
    Config::parse(
        "version = 1\n[settings]\nlayout = \"scroll\"\n[[workspace_settings]]\nworkspace = 3\nlayout = \"dwindle\"\n",
    )
    .unwrap()
}

/// Windows 0 and 1 stacked in a column a third wide, window 2 in a column of its own, with
/// the stacked column focused.
fn stacked_third() -> (Runtime, Vec<crate::PhysicalWindowId>) {
    let (mut rt, windows) = opened(scroll_and_dwindle(), 3, &single_display());
    focus(&mut rt, &windows[1], &windows);
    rt.reorder_focused(Direction::Down, single_display(), &AtomicBool::new(false))
        .unwrap();
    observe(&mut rt, &windows[1], &windows);
    rt.column_width_focused(
        crate::column_width::ColumnWidthChange::Prev,
        single_display(),
        &AtomicBool::new(false),
    )
    .unwrap();
    (rt, windows)
}

#[test]
fn move_to_a_scroll_workspace_arrives_as_one_stacked_column_of_the_same_width() {
    let (mut rt, windows) = stacked_third();
    let target = WorkspaceId::new(2).unwrap();
    column(&mut rt, ColumnCommand::MoveTo(target)).unwrap();

    for window in &windows[..2] {
        assert_eq!(rt.workspaces.workspace_of(window), Some(target));
        // Parked with its original frame recorded for recovery, as `move` does.
        assert!(rt.parked.contains_key(window));
        assert!(rt.backend.persisted.contains_key(window));
    }
    assert_eq!(
        rt.workspaces.workspace_of(&windows[2]),
        Some(WorkspaceId::ONE)
    );
    let engine = rt.workspaces.engine(target);
    assert_eq!(
        engine.column_windows(&windows[0]),
        [windows[0].clone(), windows[1].clone()]
    );
    let settings = rt.layout_settings(target, single_display().main().frame);
    assert_eq!(
        engine.column_width_units(&windows[0], &settings),
        Some(1200)
    );
    // Focus stays on the source workspace, on the tile that stayed.
    assert_eq!(rt.backend.focused.as_ref(), Some(&windows[2]));
    assert!(
        rt.workspaces
            .engine(WorkspaceId::ONE)
            .column_windows(&windows[2])
            .len()
            == 1
    );
}

#[test]
fn move_to_another_layout_arrives_as_its_ordinary_tiles() {
    let (mut rt, windows) = stacked_third();
    let target = WorkspaceId::new(3).unwrap();
    column(&mut rt, ColumnCommand::MoveTo(target)).unwrap();
    for window in &windows[..2] {
        assert_eq!(rt.workspaces.workspace_of(window), Some(target));
        assert!(rt.parked.contains_key(window));
    }
    assert_eq!(rt.workspaces.engine(target).bound_windows().len(), 2);
    assert_eq!(
        rt.workspaces.workspace_of(&windows[2]),
        Some(WorkspaceId::ONE)
    );
    // Moving to the workspace it is on moves nothing.
    column(&mut rt, ColumnCommand::MoveTo(WorkspaceId::ONE)).unwrap();
    assert_eq!(
        rt.workspaces.workspace_of(&windows[2]),
        Some(WorkspaceId::ONE)
    );
}

#[test]
fn every_column_command_says_so_outside_a_scroll_workspace() {
    let dwindle = Config::parse("version = 1").unwrap();
    let (mut rt, windows) = opened(dwindle, 2, &single_display());
    let before = rt.backend.frames.clone();
    for command in [
        ColumnCommand::Center,
        ColumnCommand::Focus(ColumnEnd::First),
        ColumnCommand::Focus(ColumnEnd::Last),
        step(Side::Left),
        step(Side::Right),
        ColumnCommand::Move(ColumnMove::End(ColumnEnd::First)),
        ColumnCommand::Move(ColumnMove::End(ColumnEnd::Last)),
        ColumnCommand::MoveTo(WorkspaceId::new(2).unwrap()),
        ColumnCommand::ConsumeOrExpel(Side::Left),
        ColumnCommand::ConsumeOrExpel(Side::Right),
    ] {
        let error = column(&mut rt, command.clone()).unwrap_err();
        assert!(error.contains("Scroll workspace"), "{command:?}: {error}");
    }
    assert_eq!(rt.backend.frames, before);
    for window in &windows {
        assert_eq!(rt.workspaces.workspace_of(window), Some(WorkspaceId::ONE));
    }
}
