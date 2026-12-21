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
    Viewport::new(
        widths.to_vec(),
        offset,
        focus,
        Partial {
            free_left: true,
            free_right: true,
            inside: CANVAS,
        },
        Vec::new(),
    )
}

#[test]
fn the_viewport_scrolls_only_as_far_as_the_focused_column() {
    let halves = [HALF; 5];
    let at = |column: u32, focus| view(&halves, column * HALF, Some(focus)).offset / HALF;
    assert_eq!(at(0, 1), 0);
    assert_eq!(at(0, 2), 1);
    assert_eq!(at(1, 2), 1);
    assert_eq!(at(1, 4), 3);
    assert_eq!(at(3, 0), 0);
    // A closed column cannot leave the display half empty.
    assert_eq!(view(&halves, 9 * HALF, None).offset, 3 * HALF);
    // A strip narrower than the display starts at its left edge.
    assert_eq!(view(&[HALF / 2, HALF / 2], 900, Some(1)).offset, 0);
    // Without a focus, the column at the left edge comes whole into view.
    assert_eq!(view(&halves, 2 * HALF + 100, None).offset, 2 * HALF);
}

#[test]
fn columns_in_view_keep_their_place_and_the_rest_wait_behind_the_focused_tile() {
    let tree = strip(4);
    let focus = Some(SlotId(3));
    let viewport = view(&[HALF; 4], 0, Some(2));
    assert_eq!(viewport.offset, HALF);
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
fn a_column_partly_in_view_shows_only_past_a_free_edge_with_its_center_inside() {
    let tree = strip(2);
    // 2/3 and 1/2 of 1200 points: 800 and 600.
    let shown = |focus, free_left, free_right, min_widths: Vec<i32>| {
        let viewport = Viewport::new(
            vec![2400, HALF],
            0,
            Some(focus),
            Partial {
                free_left,
                free_right,
                inside: CANVAS,
            },
            min_widths,
        );
        tree.slots_in_view(CANVAS, &viewport)
    };
    // The second column runs 200 points past the right edge, its center at 1100.
    assert_eq!(shown(0, true, true, Vec::new()), [SlotId(1), SlotId(2)]);
    assert_eq!(shown(0, true, false, Vec::new()), [SlotId(1)]);
    // A window that refuses to shrink below 800 points would take its center to the edge.
    assert_eq!(shown(0, true, true, vec![0, 800]), [SlotId(1)]);
    // Scrolled to the second, the first runs 200 points past the left edge.
    assert_eq!(shown(1, true, true, Vec::new()), [SlotId(1), SlotId(2)]);
    assert_eq!(shown(1, false, true, Vec::new()), [SlotId(2)]);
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
    assert_eq!(viewport.offset, HALF);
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
