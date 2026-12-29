use super::*;
use crate::{Rect, column_width::STRIP_UNIT};

const CANVAS: Rect = Rect {
    x: 0,
    y: 0,
    width: 1200,
    height: 800,
};

fn strip(columns: u64) -> LayoutTree {
    LayoutTree::flat(Axis::Horizontal, (1..=columns).map(SlotId))
}

const HALF: u32 = STRIP_UNIT / 2;

/// A view of `widths` scrolled from `offset` to keep `focus` whole in view, at a display whose
/// edges are both free.
fn view(widths: &[u32], offset: u32, focus: Option<usize>) -> Viewport {
    centered(widths, offset, focus, Centering::Least)
}

fn centered(widths: &[u32], offset: u32, focus: Option<usize>, centering: Centering) -> Viewport {
    Viewport::new(
        widths.to_vec(),
        i32::try_from(offset).unwrap(),
        focus,
        centering,
        Partial {
            free_left: true,
            free_right: true,
        },
        None,
    )
}

#[test]
fn the_viewport_scrolls_only_as_far_as_the_focused_column() {
    let halves = [HALF; 5];
    let at = |column: u32, focus| view(&halves, column * HALF, Some(focus)).offset / HALF as i32;
    assert_eq!(at(0, 1), 0);
    assert_eq!(at(0, 2), 1);
    assert_eq!(at(1, 2), 1);
    assert_eq!(at(1, 4), 3);
    assert_eq!(at(3, 0), 0);
    // A closed column cannot leave the display half empty.
    assert_eq!(view(&halves, 9 * HALF, None).offset, 3 * HALF as i32);
    // A strip narrower than the display starts at its left edge.
    assert_eq!(view(&[HALF / 2, HALF / 2], 900, Some(1)).offset, 0);
    // Without a focus, the column at the left edge comes whole into view.
    assert_eq!(view(&halves, 2 * HALF + 100, None).offset, 2 * HALF as i32);
}

#[test]
fn columns_in_view_keep_their_place_and_the_rest_wait_behind_the_focused_tile() {
    let tree = strip(4);
    let focus = Some(SlotId(3));
    let viewport = view(&[HALF; 4], 0, Some(2));
    assert_eq!(viewport.offset, HALF as i32);
    let cells = tree.scrolled_cells(CANVAS, &viewport, focus);
    let left = Rect {
        width: 600,
        ..CANVAS
    };
    let right = Rect { x: 600, ..left };
    assert_eq!(
        cells,
        [
            (SlotId(1), right),
            (SlotId(2), left),
            (SlotId(3), right),
            (SlotId(4), right),
        ]
    );
    assert_eq!(
        tree.slots_in_view(CANVAS, &viewport),
        [SlotId(2), SlotId(3)]
    );
}

#[test]
fn the_strip_itself_runs_past_both_edges_and_its_columns_meet_exactly() {
    let tree = strip(4);
    let xs = |canvas: Rect, widths: &[u32], offset| -> Vec<(i32, i32)> {
        tree.strip_cells(canvas, &view(widths, offset, None))
            .into_iter()
            .map(|(_, cell)| (cell.x, cell.width))
            .collect()
    };
    assert_eq!(
        xs(CANVAS, &[HALF; 4], HALF),
        [(-600, 600), (0, 600), (600, 600), (1200, 600)]
    );
    // Thirds of a width that does not divide by three: no gap, no overlap.
    let odd = Rect {
        width: 1279,
        ..CANVAS
    };
    let cells = xs(odd, &[1200; 4], 1200);
    for pair in cells.windows(2) {
        assert_eq!(pair[0].0 + pair[0].1, pair[1].0, "{cells:?}");
    }
    assert_eq!(cells[1].0, 0);
    assert_eq!(cells[3].0 + cells[3].1, 1279);
}

#[test]
fn a_column_reaching_the_display_shows_past_a_free_edge_however_little_is_in_view() {
    let tree = strip(3);
    let shown = |widths: Vec<u32>, focus, free_left, free_right| {
        let viewport = Viewport::new(
            widths,
            0,
            Some(focus),
            Centering::Least,
            Partial {
                free_left,
                free_right,
            },
            None,
        );
        tree.slots_in_view(CANVAS, &viewport)
    };
    // 2/3, 1/2, 1/2 of 1200 points: the second runs 200 points past the right edge, the
    // third starts past it.
    let mixed = || vec![2400, HALF, HALF];
    assert_eq!(shown(mixed(), 0, true, true), [SlotId(1), SlotId(2)]);
    assert_eq!(shown(mixed(), 0, true, false), [SlotId(1)]);
    // 11/12 then 1/2: the second shows 100 of its 600 points, its center far past the edge.
    let sliver = || vec![3300, HALF, HALF];
    assert_eq!(shown(sliver(), 0, true, true), [SlotId(1), SlotId(2)]);
    assert_eq!(shown(sliver(), 0, true, false), [SlotId(1)]);
    // Scrolled to the second, the first runs past the left edge.
    assert_eq!(shown(mixed(), 1, true, true), [SlotId(1), SlotId(2)]);
    assert_eq!(shown(mixed(), 1, false, true), [SlotId(2)]);
}

#[test]
fn a_stacked_column_scrolls_as_one() {
    let mut tree = strip(3);
    assert!(tree.move_relative(SlotId(3), SlotId(2), crate::Direction::Down));
    tree.insert_column(SlotId(4), Some(SlotId(3)));
    tree.insert_column(SlotId(5), None);
    // Columns: 1, [2 over 3], 4, 5.
    assert_eq!(tree.strip_column_slots().len(), 4);
    let focus = Some(SlotId(3));
    let viewport = view(&[HALF; 4], 2 * HALF, Some(1));
    assert_eq!(viewport.offset, HALF as i32);
    let cells = tree.scrolled_cells(CANVAS, &viewport, focus);
    let lower = Rect {
        y: 400,
        width: 600,
        height: 400,
        ..CANVAS
    };
    assert_eq!(cells[0], (SlotId(1), lower));
    assert_eq!(cells[2], (SlotId(3), lower));
    assert_eq!(cells[4], (SlotId(5), lower));
}

#[test]
fn moving_past_a_column_end_stacks_then_expels() {
    let mut tree = strip(3);
    // 3 is alone: down joins the column to its left, at the bottom.
    assert!(tree.restack(SlotId(3), Direction::Down));
    let cells = tree.placements(CANVAS);
    assert_eq!(cells[1].0, SlotId(2));
    assert_eq!(cells[2].0, SlotId(3));
    assert_eq!(
        cells[2].1,
        Rect {
            x: 600,
            y: 400,
            width: 600,
            height: 400
        }
    );
    // The first column has nothing to its left: up joins the one to its right, on top.
    assert!(tree.restack(SlotId(1), Direction::Up));
    assert_eq!(tree.slots(), [SlotId(1), SlotId(2), SlotId(3)]);
    assert_eq!(tree.placements(CANVAS)[0].1.height, 266);
    // Leaving the stack opens a column to its right.
    assert!(tree.restack(SlotId(2), Direction::Down));
    assert_eq!(tree.slots(), [SlotId(1), SlotId(3), SlotId(2)]);
    assert_eq!(
        tree.placements(CANVAS)[2].1,
        Rect {
            x: 600,
            width: 600,
            ..CANVAS
        }
    );
    // A lone column has nowhere to go.
    let mut lone = strip(1);
    assert!(!lone.restack(SlotId(1), Direction::Down));
    assert!(!tree.restack(SlotId(2), Direction::Left));
}

#[test]
fn a_new_column_opens_beside_the_anchor_whatever_the_root_was() {
    let mut tree = LayoutTree::flat(Axis::Vertical, [SlotId(1), SlotId(2)]);
    tree.insert_column(SlotId(3), Some(SlotId(1)));
    assert_eq!(tree.root_axis(), Axis::Horizontal);
    assert_eq!(tree.slots(), [SlotId(1), SlotId(2), SlotId(3)]);
    tree.insert_column(SlotId(4), Some(SlotId(2)));
    assert_eq!(tree.slots(), [SlotId(1), SlotId(2), SlotId(4), SlotId(3)]);
}

/// Five columns of mixed widths, 1/3, 1/2, 2/3, 1/3 and 1/2 of the display, starting at 0,
/// 1200, 3000, 5400 and 6600 units on a strip 8400 units long.
const MIXED: [u32; 5] = [1200, 1800, 2400, 1200, 1800];

#[test]
fn always_centers_the_focused_column_even_past_the_strip_ends() {
    let offset = |focus| centered(&MIXED, 0, Some(focus), Centering::Always).offset;
    assert_eq!(offset(2), 2400);
    // The first column's middle is left of the display's: empty space shows before it.
    assert_eq!(offset(0), -1200);
    // The last one's is past the strip's last scroll position, 4800.
    assert_eq!(offset(4), 5700);
}

#[test]
fn a_clamped_center_stops_at_the_strip_ends_and_leaves_a_narrow_strip_left_aligned() {
    let offset =
        |widths: &[u32], focus| centered(widths, 0, Some(focus), Centering::Clamped).offset;
    assert_eq!(offset(&MIXED, 2), 2400);
    assert_eq!(offset(&MIXED, 0), 0);
    assert_eq!(offset(&MIXED, 4), 4800);
    assert_eq!(offset(&[HALF / 2, HALF / 2], 1), 0);
}

#[test]
fn on_overflow_centers_only_a_column_that_was_not_whole_in_view() {
    let offset =
        |from: u32, focus| centered(&MIXED, from, Some(focus), Centering::OnOverflow).offset;
    // The second column, 1200..3000, is whole in the view 0..3600: it stays.
    assert_eq!(offset(0, 1), 0);
    // The third, 3000..5400, runs past the right edge: centered.
    assert_eq!(offset(0, 2), 2400);
    // The last is past the view 2400..6000: centered, but only as far as the strip's end.
    assert_eq!(offset(2400, 4), 4800);
    // The third is whole in 2400..6000: it stays.
    assert_eq!(offset(2400, 2), 2400);
}
