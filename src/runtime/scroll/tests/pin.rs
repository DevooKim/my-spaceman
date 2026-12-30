//! My Spaceman: a column pinned to a side of the display (MY-147). Columns are 600 points, half
//! the display, unless a test changes them.

use super::*;
use crate::column_command::{ColumnEnd, ColumnMove, Side};

/// [`engine`] scrolled to tile `id`, on `side` of the display: reached from the strip's end, a
/// column is on the left, and from its start on the right.
fn at(tiles: u64, id: u64, side: Side, settings: &Settings) -> Engine {
    let mut engine = engine(tiles, settings);
    if side == Side::Left {
        engine.scroll_to(&window(tiles), settings);
    }
    engine.scroll_to(&window(id), settings);
    engine
}

/// [`at`], its column pinned there.
fn pinned(tiles: u64, id: u64, side: Side, settings: &Settings) -> Engine {
    let mut engine = at(tiles, id, side, settings);
    assert_eq!(
        engine.toggle_column_pin(&window(id), settings),
        Some(Some(side))
    );
    engine
}

#[test]
fn a_column_is_pinned_to_the_side_it_is_on() {
    // The last three of five columns, a third of the display each. The middle one, and one that
    // fills the display, are on neither side and go to the left, however odd gaps round.
    let mut thirds = equal(3);
    thirds.spacing.inner = 5;
    for (id, side) in [(3, Side::Left), (4, Side::Left), (5, Side::Right)] {
        let mut engine = at(5, id, Side::Left, &thirds);
        let mut toggle = || engine.toggle_column_pin(&window(id), &thirds);
        assert_eq!(toggle(), Some(Some(side)), "{id}");
        assert_eq!(toggle(), Some(None), "{id}");
    }
    let mut full = settings();
    full.spacing.inner = 5;
    let mut engine = engine(2, &full);
    change(&mut engine, 2, ColumnWidthChange::Full, &full);
    assert_eq!(
        engine.toggle_column_pin(&window(2), &full),
        Some(Some(Side::Left))
    );
}

#[test]
fn a_pinned_column_stays_while_the_others_scroll_beside_it() {
    let settings = settings();
    let mut engine = pinned(4, 1, Side::Left, &settings);
    // The strip shows its column focused last; the others wait behind the focused, pinned tile.
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 600), (2, 0, 600), (3, 0, 600), (4, 600, 600)]
    );
    engine.scroll_to(&window(2), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 600), (2, 600, 600), (3, 600, 600), (4, 600, 600)]
    );
    // Focus back on the pinned column leaves the strip as it was.
    engine.scroll_to(&window(1), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 600), (2, 600, 600), (3, 0, 600), (4, 0, 600)]
    );
    // Unpinned it is the strip's first column, and scrolls away like any other.
    assert_eq!(engine.toggle_column_pin(&window(1), &settings), Some(None));
    engine.scroll_to(&window(3), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 600, 600), (2, 0, 600), (3, 600, 600), (4, 600, 600)]
    );
}

#[test]
fn a_column_always_meets_the_pinned_one() {
    let settings = settings();
    // A third pinned on the left leaves 800 points for columns of 600.
    let mut engine = pinned(4, 1, Side::Left, &settings);
    change(&mut engine, 1, ColumnWidthChange::Prev, &settings);
    for _ in 0..2 {
        engine.scroll_to(&window(3), &settings);
        assert_eq!(
            xs(&engine, &settings),
            [(1, 0, 400), (2, 400, 600), (3, 400, 600), (4, 1000, 600)]
        );
    }
    for _ in 0..2 {
        engine.scroll_to(&window(4), &settings);
        assert_eq!(
            xs(&engine, &settings),
            [(1, 0, 400), (2, 400, 600), (3, 400, 600), (4, 400, 600)]
        );
    }

    // Pinned on the right, the strip's columns run out on the left.
    let mut engine = pinned(3, 3, Side::Right, &settings);
    change(&mut engine, 3, ColumnWidthChange::Prev, &settings);
    for _ in 0..2 {
        engine.scroll_to(&window(2), &settings);
        assert_eq!(
            xs(&engine, &settings),
            [(1, -400, 600), (2, 200, 600), (3, 800, 400)]
        );
    }
    for _ in 0..2 {
        engine.scroll_to(&window(1), &settings);
        assert_eq!(
            xs(&engine, &settings),
            [(1, 200, 600), (2, 200, 600), (3, 800, 400)]
        );
    }
}

#[test]
fn a_pinned_column_leaves_the_strip_a_third_and_a_full_one_fills_what_is_left() {
    let settings = settings();
    let mut engine = pinned(3, 1, Side::Left, &settings);
    change(&mut engine, 1, ColumnWidthChange::To(STRIP_UNIT), &settings);
    engine.scroll_to(&window(2), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 800), (2, 800, 400), (3, 800, 400)]
    );
    assert_eq!(
        engine.change_column_width(&window(1), ColumnWidthChange::Full, &settings),
        Some(false)
    );
    // Past the widest preset comes the narrowest.
    change(&mut engine, 1, ColumnWidthChange::Next, &settings);
    change(&mut engine, 2, ColumnWidthChange::Full, &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(1, 0, 400), (2, 400, 800), (3, 400, 800)]
    );
}

#[test]
fn a_wide_window_narrows_the_pinned_column_and_covers_it_only_when_it_must() {
    let settings = settings();
    let learn = |engine: &mut Engine, widths: &[(u64, i32)]| {
        let minimums = widths
            .iter()
            .map(|&(id, width)| (window(id), (width, 300)))
            .collect();
        engine.fit_minimums(&settings, &minimums);
        engine.scroll_to(&window(2), &settings);
        engine.scroll_to(&window(2), &settings);
        xs(engine, &settings)[..2].to_vec()
    };
    let mut engine = pinned(3, 1, Side::Left, &settings);
    assert_eq!(
        learn(&mut engine, &[(2, 700)]),
        [(1, 0, 500), (2, 500, 700)]
    );
    // Neither can give way: the focused window is whole on the display, over the pinned one.
    assert_eq!(
        learn(&mut engine, &[(1, 600), (2, 900)]),
        [(1, 0, 600), (2, 300, 900)]
    );
    // A pinned window that needs the whole display leaves no strip: it scrolls like the others.
    assert_eq!(
        learn(&mut engine, &[(1, 1200)]),
        [(1, -600, 1200), (2, 600, 600)]
    );
}

#[test]
fn a_column_is_centered_in_what_the_pinned_one_leaves() {
    let settings = settings();
    // Thirds beside a pinned third: 200 points on either side of the centered one.
    for (side, pinned_id, x) in [(Side::Left, 1, 600), (Side::Right, 3, 200)] {
        let mut engine = pinned(3, pinned_id, side, &settings);
        assert_eq!(engine.balance_columns(&settings), Some(true));
        let even = xs(&engine, &settings);
        assert_eq!(even, [(1, 0, 400), (2, 400, 400), (3, 800, 400)]);
        // The pinned one stays at its side.
        assert!(!engine.center_column(&window(pinned_id), &settings));
        assert_eq!(xs(&engine, &settings), even);
        engine.scroll_to(&window(2), &settings);
        assert!(engine.center_column(&window(2), &settings));
        let at = |engine: &Engine, id: u64| xs(engine, &settings)[id as usize - 1].1;
        assert_eq!(at(&engine, 2), x);
        // Focus on the pinned column leaves it there; pinned itself, it is let go.
        engine.scroll_to(&window(pinned_id), &settings);
        assert_eq!(at(&engine, 2), x);
        engine.scroll_to(&window(2), &settings);
        engine.toggle_column_pin(&window(2), &settings);
        engine.toggle_column_pin(&window(2), &settings);
        assert!([0, 400, 800].contains(&at(&engine, 2)));
    }
}

#[test]
fn equal_columns_share_the_display_with_the_pinned_one() {
    let settings = equal(3);
    let mut engine = pinned(5, 1, Side::Left, &settings);
    engine.scroll_to(&window(3), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [
            (1, 0, 400),
            (2, 400, 400),
            (3, 400, 400),
            (4, 800, 400),
            (5, 400, 400)
        ]
    );
}

#[test]
fn a_strip_flipped_to_rows_and_back_keeps_its_pin_and_widths() {
    let settings = settings();
    let mut engine = pinned(3, 3, Side::Right, &settings);
    change(&mut engine, 1, ColumnWidthChange::Prev, &settings);
    engine.scroll_to(&window(1), &settings);
    let strip = xs(&engine, &settings);
    engine.toggle_axis();
    engine.scroll_to(&window(1), &settings);
    assert_eq!(engine.pinned_column(&settings), None);
    assert_eq!(engine.toggle_column_pin(&window(1), &settings), None);
    engine.toggle_axis();
    engine.scroll_to(&window(1), &settings);
    assert_eq!(xs(&engine, &settings), strip);
}

#[test]
fn no_column_moves_past_the_pinned_one() {
    let settings = settings();
    let mut engine = pinned(3, 2, Side::Left, &settings);
    assert_eq!(slots(&engine), [2, 1, 3]);
    let first = ColumnMove::End(ColumnEnd::First);
    assert!(engine.move_column(&window(3), first, &settings));
    assert_eq!(slots(&engine), [2, 3, 1]);
    for to in [ColumnMove::Side(Side::Left), first] {
        engine.move_column(&window(3), to, &settings);
        assert_eq!(slots(&engine), [2, 3, 1]);
    }
    engine.move_column(&window(2), ColumnMove::End(ColumnEnd::Last), &settings);
    assert_eq!(slots(&engine), [2, 3, 1]);
    // `column focus first` goes to the strip's first column.
    assert_eq!(engine.column_edge_window(ColumnEnd::First), Some(window(3)));

    // A tile that joins its column is pinned with it, and the column stays pinned as it leaves.
    assert!(engine.consume_or_expel(&window(3), Side::Left, &settings));
    engine.scroll_to(&window(1), &settings);
    assert_eq!(
        xs(&engine, &settings),
        [(2, 0, 600), (3, 0, 600), (1, 600, 600)]
    );
    assert!(engine.consume_or_expel(&window(3), Side::Left, &settings));
    assert_eq!(slots(&engine), [2, 3, 1]);
    assert_eq!(engine.column_windows(&window(2)), [window(2)]);
    // Taken into another column, it is pinned no more.
    assert!(engine.consume_or_expel(&window(2), Side::Right, &settings));
    assert_eq!(engine.pinned_column(&settings), None);
}
