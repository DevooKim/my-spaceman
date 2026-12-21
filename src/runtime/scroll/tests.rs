use super::*;
use crate::{
    AppInstanceId, BindingState, Direction, ResizeDirection, Slot, config::ScrollSettings,
};

fn window(id: u64) -> PhysicalWindowId {
    PhysicalWindowId {
        app: AppInstanceId {
            pid: 1,
            launched_at: 1,
        },
        window_id: id as u32,
    }
}

fn engine(tiles: u64, settings: &Settings) -> Engine {
    let mut engine = Engine::default();
    for id in 1..=tiles {
        engine.insert_slot_with(
            Slot {
                id: SlotId(id),
                binding: BindingState::Bound(window(id)),
            },
            settings.layout,
            settings.canvas(),
            engine.insertion_focus(),
        );
        engine.remember_insertion_focus(&window(id));
    }
    engine
}

/// Columns of their own widths, a new one half the display.
fn settings() -> Settings {
    Settings::for_output(Rect {
        x: 0,
        y: 0,
        width: 1200,
        height: 800,
    })
    .with_layout(LayoutMode::Scroll)
}

/// `scroll_visible_columns = 2`.
fn equal(visible: u8) -> Settings {
    settings().with_scroll(ScrollSettings {
        columns: Some(visible),
        ..ScrollSettings::DEFAULT
    })
}

fn xs(engine: &Engine, settings: &Settings) -> Vec<(u64, i32, i32)> {
    engine
        .placements(settings)
        .into_iter()
        .map(|placement| (placement.slot.0, placement.frame.x, placement.frame.width))
        .collect()
}

fn widths(engine: &Engine, settings: &Settings) -> Vec<i32> {
    engine
        .strip_placements(settings)
        .unwrap()
        .into_iter()
        .map(|placement| placement.frame.width)
        .collect()
}

fn change(engine: &mut Engine, id: u64, change: ColumnWidthChange, settings: &Settings) {
    assert_eq!(
        engine.change_column_width(&window(id), change, settings),
        Some(true)
    );
}

#[test]
fn equal_columns_two_fill_the_display_like_any_split() {
    let settings = equal(2);
    let engine = engine(2, &settings);
    assert_eq!(xs(&engine, &settings), [(1, 0, 600), (2, 600, 600)]);
    assert!(engine.strip_placements(&settings).is_none());
}

#[test]
fn equal_columns_follow_focus_and_hide_the_rest_behind_the_focused_tile() {
    let settings = equal(2);
    let mut engine = engine(4, &settings);
    engine.scroll_to(&window(4), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 600, 600), (2, 600, 600), (3, 0, 600), (4, 600, 600)]
    );
    // The column beside it is already in view: nothing scrolls.
    engine.scroll_to(&window(3), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 600), (2, 0, 600), (3, 0, 600), (4, 600, 600)]
    );
    engine.scroll_to(&window(2), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 600), (2, 0, 600), (3, 600, 600), (4, 0, 600)]
    );
    let strip: Vec<i32> = engine
        .strip_placements(&settings)
        .unwrap()
        .into_iter()
        .map(|placement| placement.frame.x)
        .collect();
    assert_eq!(strip, [-600, 0, 600, 1200]);
    // Width commands belong to columns of their own widths.
    assert_eq!(
        engine.change_column_width(&window(2), ColumnWidthChange::Next, &settings),
        None
    );
}

#[test]
fn other_layouts_never_scroll() {
    let scroll = equal(2);
    let mut engine = engine(4, &scroll);
    engine.scroll_to(&window(4), &scroll);
    let columns = scroll.with_layout(LayoutMode::Columns);
    assert_eq!(
        xs(&engine, &columns),
        [(1, 0, 300), (2, 300, 300), (3, 600, 300), (4, 900, 300)]
    );
    assert_eq!(
        engine.change_column_width(&window(2), ColumnWidthChange::Next, &columns),
        None
    );
}

#[test]
fn a_lone_column_fills_the_display_and_two_halves_share_it() {
    let settings = settings();
    let engine_one = engine(1, &settings);
    assert_eq!(xs(&engine_one, &settings), [(1, 0, 1200)]);
    assert!(engine_one.strip_placements(&settings).is_none());
    let engine = engine(2, &settings);
    assert_eq!(xs(&engine, &settings), [(1, 0, 600), (2, 600, 600)]);
}

#[test]
fn a_strip_narrower_than_the_display_stays_left_aligned() {
    let settings = settings();
    let mut engine = engine(2, &settings);
    change(&mut engine, 1, ColumnWidthChange::Prev, &settings);
    change(&mut engine, 2, ColumnWidthChange::Prev, &settings);
    engine.scroll_to(&window(2), &settings);
    assert_eq!(xs(&engine, &settings), [(1, 0, 400), (2, 400, 400)]);
}

#[test]
fn mixed_widths_scroll_the_least_that_shows_the_focused_column_whole() {
    let settings = settings();
    let mut engine = engine(3, &settings);
    // Columns 1/3, 1/2, 1/2 of a 1200-point display: 400, 600, 600.
    change(&mut engine, 1, ColumnWidthChange::Prev, &settings);
    assert_eq!(widths(&engine, &settings), [400, 600, 600]);

    // Right to the last: the strip moves 400 points, the first column leaves view.
    engine.scroll_to(&window(3), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 600, 600), (2, 0, 600), (3, 600, 600)]
    );
    // The middle one is whole in view: nothing scrolls.
    engine.scroll_to(&window(2), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 600), (2, 0, 600), (3, 600, 600)]
    );
    // Back left to the first: the strip moves back 400 points. The last column would show
    // more than half past the right edge, so it waits behind the focused tile.
    engine.scroll_to(&window(1), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 400), (2, 400, 600), (3, 0, 400)]
    );
    let strip: Vec<i32> = engine
        .strip_placements(&settings)
        .unwrap()
        .into_iter()
        .map(|placement| placement.frame.x)
        .collect();
    assert_eq!(strip, [0, 400, 1000]);
}

#[test]
fn a_column_partly_in_view_stays_past_a_free_edge_but_not_a_shared_one() {
    let settings = settings();
    let mut engine = engine(2, &settings);
    // 2/3 and 1/2: 800 and 600 points on a 1200-point display.
    change(&mut engine, 1, ColumnWidthChange::Next, &settings);
    engine.scroll_to(&window(1), &settings);
    assert_eq!(xs(&engine, &settings), [(1, 0, 800), (2, 800, 600)]);
    assert_eq!(
        engine.tiles_in_view(&settings).unwrap().len(),
        2,
        "a column partly in view is in view"
    );
    engine.scroll_to(&window(2), &settings);
    assert_eq!(xs(&engine, &settings), [(1, -200, 800), (2, 600, 600)]);

    // Another display beside each edge: the column partly past it waits behind the focused
    // tile instead, never on the neighbor.
    let shared = |left, right| {
        settings.clone().with_scroll(ScrollSettings {
            shared_left: left,
            shared_right: right,
            ..ScrollSettings::DEFAULT
        })
    };
    assert_eq!(
        xs(&engine, &shared(true, false)),
        [(1, 600, 600), (2, 600, 600)]
    );
    assert_eq!(engine.tiles_in_view(&shared(true, false)).unwrap().len(), 1);
    engine.scroll_to(&window(1), &settings);
    assert_eq!(
        xs(&engine, &shared(false, true)),
        [(1, 0, 800), (2, 0, 800)]
    );
    assert_eq!(
        xs(&engine, &shared(true, false)),
        [(1, 0, 800), (2, 800, 600)]
    );
}

#[test]
fn a_column_partly_in_view_keeps_its_window_center_on_the_display() {
    let settings = settings();
    let mut engine = engine(2, &settings);
    // 2/3 and 2/3: the second would show 400 of its 800 points, its center on the edge.
    change(&mut engine, 1, ColumnWidthChange::Next, &settings);
    change(&mut engine, 2, ColumnWidthChange::Next, &settings);
    engine.scroll_to(&window(1), &settings);
    assert_eq!(xs(&engine, &settings), [(1, 0, 800), (2, 0, 800)]);
}

#[test]
fn width_commands_cycle_toggle_full_and_step() {
    let settings = settings();
    let mut engine = engine(3, &settings);
    let width = |engine: &Engine| widths(engine, &settings)[1];
    change(&mut engine, 2, ColumnWidthChange::Next, &settings);
    assert_eq!(width(&engine), 800);
    change(&mut engine, 2, ColumnWidthChange::Next, &settings);
    assert_eq!(width(&engine), 400);
    change(&mut engine, 2, ColumnWidthChange::Prev, &settings);
    assert_eq!(width(&engine), 800);
    change(&mut engine, 2, ColumnWidthChange::Full, &settings);
    assert_eq!(width(&engine), 1200);
    // Full width scrolls the strip so the whole column shows, alone.
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 1200), (2, 0, 1200), (3, 0, 1200)]
    );
    change(&mut engine, 2, ColumnWidthChange::Full, &settings);
    assert_eq!(width(&engine), 800);
    let grow = ColumnWidthChange::Step(ResizeDirection::Grow);
    let shrink = ColumnWidthChange::Step(ResizeDirection::Shrink);
    change(&mut engine, 2, grow, &settings);
    assert_eq!(width(&engine), 860);
    change(&mut engine, 2, shrink, &settings);
    change(&mut engine, 2, shrink, &settings);
    assert_eq!(width(&engine), 740);
    change(&mut engine, 2, ColumnWidthChange::To(1800), &settings);
    assert_eq!(width(&engine), 600);
    change(&mut engine, 2, ColumnWidthChange::Full, &settings);
    assert_eq!(
        engine.change_column_width(&window(2), grow, &settings),
        Some(false),
        "a full column grows no further"
    );
}

#[test]
fn widths_follow_columns_through_reorder_stack_and_expel() {
    let settings = settings();
    let mut engine = engine(3, &settings);
    change(&mut engine, 1, ColumnWidthChange::Prev, &settings);
    change(&mut engine, 3, ColumnWidthChange::Next, &settings);
    assert_eq!(widths(&engine, &settings), [400, 600, 800]);

    // Reordered: each column keeps its width.
    assert!(engine.swap_windows(&window(1), &window(2)));
    assert_eq!(widths(&engine, &settings), [600, 400, 800]);

    // The 2/3 column stacked into the 1/3 one: that column keeps 1/3.
    assert!(engine.restack(&window(3), Direction::Down));
    assert_eq!(widths(&engine, &settings), [600, 400, 400]);

    // A stacked tile changes its height on grow, not its column's width.
    assert_eq!(
        engine.change_column_width(
            &window(3),
            ColumnWidthChange::Step(ResizeDirection::Grow),
            &settings
        ),
        None
    );

    // Expelled again: the column left keeps 1/3, the expelled tile starts at the default.
    assert!(engine.restack(&window(3), Direction::Down));
    assert_eq!(engine.layout().slots(), [SlotId(2), SlotId(1), SlotId(3)]);
    let strip = engine.strip_placements(&settings).unwrap();
    let width_of = |id| {
        strip
            .iter()
            .find(|placement| placement.slot == SlotId(id))
            .unwrap()
            .frame
            .width
    };
    assert_eq!((width_of(2), width_of(1), width_of(3)), (600, 400, 600));

    // The first column stacked into its neighbor: the neighbor's width stays.
    assert!(engine.restack(&window(2), Direction::Up));
    assert_eq!(widths(&engine, &settings)[..1], [400]);
}

#[test]
fn the_offset_survives_a_change_of_display_size() {
    let settings = settings();
    let mut engine = engine(3, &settings);
    engine.scroll_to(&window(3), &settings);
    assert_eq!(xs(&engine, &settings)[1..], [(2, 0, 600), (3, 600, 600)]);
    let wide = Settings::for_output(Rect {
        x: 0,
        y: 0,
        width: 2400,
        height: 800,
    })
    .with_layout(LayoutMode::Scroll);
    assert_eq!(xs(&engine, &wide)[1..], [(2, 0, 1200), (3, 1200, 1200)]);
}

#[test]
fn a_strip_never_stacks_columns_to_fit_their_minimum_widths() {
    let minimums: std::collections::HashMap<_, _> =
        (1..=3).map(|id| (window(id), (500, 300))).collect();
    let columns = |settings: &Settings| {
        let mut engine = engine(3, settings);
        engine.fit_minimums(settings, &minimums);
        engine.display_layout().strip_column_slots().len()
    };
    // Three windows 500 wide cannot share 1200: a split groups two of them into a stack.
    let split = Settings::for_output(settings().canvas()).with_layout(LayoutMode::Columns);
    assert_eq!(columns(&split), 2);
    // A strip scrolls instead, with own widths and with equal shares.
    assert_eq!(columns(&settings()), 3);
    assert_eq!(columns(&equal(2)), 3);
    // Equal shares with room for every column lay out as a split does.
    assert_eq!(columns(&equal(3)), 2);
}
