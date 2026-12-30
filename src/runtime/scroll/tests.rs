use super::*;
use crate::{
    AppInstanceId, BindingState, Direction, ResizeDirection, Slot, config::ScrollSettings,
};

mod pin;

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
    // Back left to the first: the strip moves back 400 points. The last column shows its
    // first 200 points past the free right edge.
    engine.scroll_to(&window(1), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 400), (2, 400, 600), (3, 1000, 600)]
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
fn a_column_reaching_the_display_stays_on_the_strip_however_little_shows() {
    let settings = settings();
    let mut engine = engine(3, &settings);
    // 2/3, 2/3, 1/2: the second shows 400 of its 800 points, its center on the edge; the third
    // starts past the edge and waits behind the focused tile.
    change(&mut engine, 1, ColumnWidthChange::Next, &settings);
    change(&mut engine, 2, ColumnWidthChange::Next, &settings);
    engine.scroll_to(&window(1), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 800), (2, 800, 800), (3, 0, 800)]
    );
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
fn widths_come_back_with_a_returning_macos_space() {
    let settings = settings();
    let mut engine = engine(2, &settings);
    change(&mut engine, 2, ColumnWidthChange::Prev, &settings);
    let snapshot = engine.space_snapshot().unwrap();
    // The Space leaves the screen: its tiles are released, then adopted again on return.
    engine.take_all_slots(settings.layout, settings.canvas());
    let ticket = engine.begin_cycle();
    let observation = crate::NativeObservation {
        cycle: ticket.cycle,
        mouse_down: false,
        applications: Vec::new(),
    };
    engine
        .accept_space_restore(ticket, &observation, &settings, snapshot)
        .unwrap();
    assert_eq!(widths(&engine, &settings), [600, 400]);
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

// My Spaceman: `scroll_center_focused_column` and the `column` commands (MY-137).

fn centering(center: CenterFocusedColumn) -> Settings {
    settings().with_scroll(ScrollSettings {
        center,
        ..ScrollSettings::DEFAULT
    })
}

/// Four columns 400, 600, 800 and 600 points wide, starting at 0, 400, 1000 and 1800 on a
/// strip 2400 points long, for a 1200-point display.
fn mixed(settings: &Settings) -> Engine {
    let mut engine = engine(4, settings);
    change(&mut engine, 1, ColumnWidthChange::Prev, settings);
    change(&mut engine, 3, ColumnWidthChange::Next, settings);
    engine
}

/// Where the column holding tile `id` sits on the strip: its left edge and width.
fn on_strip(engine: &Engine, settings: &Settings, id: u64) -> (i32, i32) {
    let placement = engine
        .strip_placements(settings)
        .unwrap()
        .into_iter()
        .find(|placement| placement.slot == SlotId(id))
        .unwrap();
    (placement.frame.x, placement.frame.width)
}

#[test]
fn never_scrolls_the_least_that_shows_the_focused_column_whole() {
    let settings = centering(CenterFocusedColumn::Never);
    let mut engine = mixed(&settings);
    engine.scroll_to(&window(1), &settings);
    assert_eq!(on_strip(&engine, &settings, 1), (0, 400));
    engine.scroll_to(&window(3), &settings);
    assert_eq!(on_strip(&engine, &settings, 3), (400, 800));
    engine.scroll_to(&window(4), &settings);
    assert_eq!(on_strip(&engine, &settings, 4), (600, 600));
}

#[test]
fn always_centers_every_focus_including_the_strip_ends() {
    let settings = centering(CenterFocusedColumn::Always);
    let mut engine = mixed(&settings);
    // Each column's middle on the display's, 600: empty space shows past either end.
    for (id, (x, width)) in [
        (1, (400, 400)),
        (2, (300, 600)),
        (3, (200, 800)),
        (4, (300, 600)),
    ] {
        engine.scroll_to(&window(id), &settings);
        assert_eq!(on_strip(&engine, &settings, id), (x, width), "column {id}");
        assert_eq!(x + width / 2, 600);
    }
    // What the display shows follows, not only what a focus left behind: the focused column
    // is on screen at its centered place.
    engine.scroll_to(&window(1), &settings);
    assert_eq!(xs(&engine, &settings)[0], (1, 400, 400));
}

#[test]
fn on_overflow_centers_a_column_that_was_not_whole_in_view_and_stops_at_the_ends() {
    let settings = centering(CenterFocusedColumn::OnOverflow);
    let mut engine = mixed(&settings);
    // The first two are whole in view from the start: nothing scrolls.
    engine.scroll_to(&window(1), &settings);
    engine.scroll_to(&window(2), &settings);
    assert_eq!(on_strip(&engine, &settings, 2), (400, 600));
    // The third runs past the right edge: centered.
    engine.scroll_to(&window(3), &settings);
    assert_eq!(on_strip(&engine, &settings, 3), (200, 800));
    // The second now starts left of the display: centered, short of the strip's start.
    engine.scroll_to(&window(2), &settings);
    assert_eq!(on_strip(&engine, &settings, 2), (300, 600));
    // The last is far past the right edge: centered as far as the strip's end allows.
    engine.scroll_to(&window(4), &settings);
    assert_eq!(on_strip(&engine, &settings, 4), (600, 600));
    // Focus did not move: a cycle's scroll_to leaves the strip alone.
    engine.scroll_to(&window(4), &settings);
    assert_eq!(on_strip(&engine, &settings, 4), (600, 600));
}

#[test]
fn center_command_centers_any_column_and_puts_the_strip_back() {
    for center in [CenterFocusedColumn::Never, CenterFocusedColumn::OnOverflow] {
        let settings = centering(center);
        // The first, one between and the last column, each from where a view of it stands.
        for (id, stood, middle) in [
            (1, (0, 400), (400, 400)),
            (2, (0, 600), (300, 600)),
            (4, (600, 600), (300, 600)),
        ] {
            let mut engine = mixed(&centering(CenterFocusedColumn::Never));
            engine.scroll_to(&window(4), &settings);
            engine.scroll_to(&window(id), &centering(CenterFocusedColumn::Never));
            assert_eq!(on_strip(&engine, &settings, id), stood);
            assert!(engine.center_column(&window(id), &settings));
            assert_eq!(on_strip(&engine, &settings, id), middle);
            // Held there while the column has focus, as it widens too.
            engine.scroll_to(&window(id), &settings);
            assert_eq!(on_strip(&engine, &settings, id), middle);
            change(&mut engine, id, ColumnWidthChange::Full, &settings);
            assert_eq!(on_strip(&engine, &settings, id), (0, 1200));
            change(&mut engine, id, ColumnWidthChange::Full, &settings);
            assert!(engine.center_column(&window(id), &settings));
            assert_eq!(on_strip(&engine, &settings, id), stood);
        }
    }
}

#[test]
fn a_centered_column_lets_go_when_another_comes_into_view() {
    let settings = settings();
    // Two halves, whole on the display: the first centered leaves the second half in view.
    let mut engine = engine(2, &settings);
    engine.scroll_to(&window(1), &settings);
    assert!(engine.center_column(&window(1), &settings));
    assert_eq!(xs(&engine, &settings), [(1, 300, 600), (2, 900, 600)]);
    engine.scroll_to(&window(2), &settings);
    assert_eq!(xs(&engine, &settings), [(1, 0, 600), (2, 600, 600)]);
    engine.scroll_to(&window(1), &settings);
    assert_eq!(xs(&engine, &settings), [(1, 0, 600), (2, 600, 600)]);

    // Its window closed, the column taking its place is not centered.
    let mut engine = self::engine(3, &settings);
    assert!(engine.center_column(&window(3), &settings));
    engine.scroll.in_view = Some(SlotId(9));
    assert_eq!(on_strip(&engine, &settings, 2).0, 0);
}

#[test]
fn balance_shares_the_display_and_keeps_a_third_for_each_of_many_columns() {
    let settings = settings();
    let balance = |engine: &mut Engine| engine.balance_columns(&settings);
    // Two thirds, a half and a half: a third each, all on the display from its left edge.
    let mut three = engine(3, &settings);
    change(&mut three, 1, ColumnWidthChange::Next, &settings);
    three.scroll_to(&window(3), &settings);
    assert_eq!(balance(&mut three), Some(true));
    let thirds = [(1, 0, 400), (2, 400, 400), (3, 800, 400)];
    assert_eq!(xs(&three, &settings), thirds);
    assert_eq!(balance(&mut three), Some(false));
    // A centered one goes back to its place with them.
    assert!(three.center_column(&window(3), &settings));
    assert_eq!(balance(&mut three), Some(true));
    assert_eq!(xs(&three, &settings), thirds);

    let mut two = engine(2, &settings);
    change(&mut two, 2, ColumnWidthChange::Prev, &settings);
    assert_eq!(balance(&mut two), Some(true));
    assert_eq!(widths(&two, &settings), [600, 600]);

    // Five keep a third each, whole columns in view with the focused one among them.
    let mut five = engine(5, &settings);
    five.scroll_to(&window(4), &settings);
    assert_eq!(balance(&mut five), Some(true));
    assert_eq!(widths(&five, &settings), [400; 5]);
    assert_eq!(on_strip(&five, &settings, 2), (0, 400));

    // Alone, or equal by `scroll_visible_columns`, there is nothing to balance.
    assert_eq!(balance(&mut engine(1, &settings)), None);
    assert_eq!(engine(3, &equal(2)).balance_columns(&equal(2)), None);
}

#[test]
fn balance_gives_a_wide_window_what_it_needs_and_the_others_the_rest() {
    let settings = settings();
    let balanced = |minimums: &[(u64, i32)]| {
        let mut engine = engine(2, &settings);
        let minimums = minimums
            .iter()
            .map(|&(id, width)| (window(id), (width, 300)))
            .collect();
        engine.fit_minimums(&settings, &minimums);
        engine.balance_columns(&settings);
        widths(&engine, &settings)
    };
    assert_eq!(balanced(&[(1, 500)]), [600, 600]);
    assert_eq!(balanced(&[(1, 780)]), [780, 420]);
    // No room for a third beside it: the strip scrolls.
    assert_eq!(balanced(&[(1, 900)]), [900, 400]);
    assert_eq!(balanced(&[(1, 1500)]), [1500, 400]);
}

#[test]
fn a_partly_visible_column_follows_the_free_edge_rule_when_centered() {
    // Centering the first of two columns leaves the second, wide enough to run past the right
    // edge, to follow the rule for a column partly in view.
    let settings = centering(CenterFocusedColumn::Always);
    let mut engine = engine(2, &settings);
    change(&mut engine, 1, ColumnWidthChange::Prev, &settings);
    change(&mut engine, 2, ColumnWidthChange::Next, &settings);
    engine.scroll_to(&window(1), &settings);
    // Column 1 (400) centered at 400..800; column 2 (800) runs from 800 to 1600, half of it
    // in view, and stays there past the free edge.
    assert_eq!(xs(&engine, &settings), [(1, 400, 400), (2, 800, 800)]);
    // Past a shared edge it waits behind the focused tile.
    let shared = settings.with_scroll(ScrollSettings {
        shared_right: true,
        center: CenterFocusedColumn::Always,
        ..ScrollSettings::DEFAULT
    });
    assert_eq!(xs(&engine, &shared), [(1, 400, 400), (2, 400, 400)]);
}

/// Each column's width, in points.
fn column_widths(engine: &Engine, settings: &Settings) -> Vec<i32> {
    engine
        .layout()
        .strip_column_slots()
        .iter()
        .map(|column| on_strip(engine, settings, column[0].0).1)
        .collect()
}

fn slots(engine: &Engine) -> Vec<u64> {
    engine
        .layout()
        .slots()
        .into_iter()
        .map(|slot| slot.0)
        .collect()
}

#[test]
fn column_moves_take_the_stack_and_its_width_along() {
    let settings = settings();
    let mut engine = engine(4, &settings);
    change(&mut engine, 2, ColumnWidthChange::Prev, &settings);
    // 4 stacked into 3's column, so 3 and 4 are one column; 2 is a third wide.
    assert!(engine.restack(&window(4), Direction::Down));
    assert_eq!(slots(&engine), [1, 2, 3, 4]);
    assert_eq!(column_widths(&engine, &settings), [600, 400, 600]);

    use crate::column_command::{ColumnEnd, ColumnMove, Side};
    // The stacked column left one place, to the second place.
    assert!(engine.move_column(&window(4), ColumnMove::Side(Side::Left), &settings));
    assert_eq!(slots(&engine), [1, 3, 4, 2]);
    assert_eq!(column_widths(&engine, &settings), [600, 600, 400]);
    // Right, back.
    assert!(engine.move_column(&window(3), ColumnMove::Side(Side::Right), &settings));
    assert_eq!(slots(&engine), [1, 2, 3, 4]);
    assert_eq!(column_widths(&engine, &settings), [600, 400, 600]);
    // First and last.
    assert!(engine.move_column(&window(3), ColumnMove::End(ColumnEnd::First), &settings));
    assert_eq!(slots(&engine), [3, 4, 1, 2]);
    assert_eq!(column_widths(&engine, &settings), [600, 600, 400]);
    assert!(engine.move_column(&window(3), ColumnMove::End(ColumnEnd::Last), &settings));
    assert_eq!(slots(&engine), [1, 2, 3, 4]);
    // Already at an end: nothing moves.
    assert!(!engine.move_column(&window(1), ColumnMove::Side(Side::Left), &settings));
    assert!(!engine.move_column(&window(1), ColumnMove::End(ColumnEnd::First), &settings));
    assert!(!engine.move_column(&window(4), ColumnMove::Side(Side::Right), &settings));
    assert!(!engine.move_column(&window(4), ColumnMove::End(ColumnEnd::Last), &settings));
    assert_eq!(slots(&engine), [1, 2, 3, 4]);
}

#[test]
fn a_moved_column_is_scrolled_into_view() {
    let settings = settings();
    let mut engine = engine(3, &settings);
    engine.scroll_to(&window(3), &settings);
    use crate::column_command::{ColumnEnd, ColumnMove};
    // The last column moved to the start: the strip scrolls back to it.
    assert!(engine.move_column(&window(3), ColumnMove::End(ColumnEnd::First), &settings));
    assert_eq!(on_strip(&engine, &settings, 3), (0, 600));
}

#[test]
fn consume_or_expel_joins_the_neighbor_or_opens_a_column_with_the_default_width() {
    use crate::column_command::Side;
    let settings = settings();
    let mut engine = engine(3, &settings);
    change(&mut engine, 2, ColumnWidthChange::Prev, &settings);
    // At the strip's ends a lone tile has no neighbor on that side.
    assert!(!engine.consume_or_expel(&window(1), Side::Left, &settings));
    assert!(!engine.consume_or_expel(&window(3), Side::Right, &settings));
    // 1 joins 2's column on its right, at the bottom, and the column keeps 2's width.
    assert!(engine.consume_or_expel(&window(1), Side::Right, &settings));
    assert_eq!(engine.column_windows(&window(1)), [window(2), window(1)]);
    assert_eq!(column_widths(&engine, &settings), [400, 600]);
    // 3 joins the stack from the other side, at the bottom as well.
    assert!(engine.consume_or_expel(&window(3), Side::Left, &settings));
    assert_eq!(
        engine.column_windows(&window(1)),
        [window(2), window(1), window(3)]
    );
    // A tile of a stack leaves it for its own column, to the left or the right.
    assert!(engine.consume_or_expel(&window(1), Side::Left, &settings));
    assert_eq!(slots(&engine), [1, 2, 3]);
    assert_eq!(engine.column_windows(&window(2)), [window(2), window(3)]);
    assert_eq!(column_widths(&engine, &settings), [600, 400]);
    assert!(engine.consume_or_expel(&window(3), Side::Right, &settings));
    assert_eq!(slots(&engine), [1, 2, 3]);
    assert_eq!(column_widths(&engine, &settings), [600, 400, 600]);
}

#[test]
fn the_end_columns_are_found_by_recent_focus_then_topmost_tile() {
    use crate::column_command::ColumnEnd;
    let settings = settings();
    let mut engine = engine(3, &settings);
    assert!(engine.restack(&window(3), Direction::Down));
    // Columns [1], [2, 3]: 3 was focused last, then 2, then 1.
    assert_eq!(engine.column_edge_window(ColumnEnd::First), Some(window(1)));
    assert_eq!(engine.column_edge_window(ColumnEnd::Last), Some(window(3)));
    engine.remember_insertion_focus(&window(2));
    assert_eq!(engine.column_edge_window(ColumnEnd::Last), Some(window(2)));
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
