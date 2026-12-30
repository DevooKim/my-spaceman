//! My Spaceman: the part of a strip the display shows. The strip is a row of column widths in
//! [`STRIP_UNIT`]s of the canvas width, and the display a window onto it at `offset` units from
//! its left end. Every edge is computed from the strip's start, so neighboring columns meet
//! exactly. A pinned column is not part of the strip: it takes one side of the display, and the
//! strip shows in the rest.

use super::super::{Axis, LayoutTree, Node, collect_slots, place};
use crate::{Rect, SlotId, column_command::Side, column_width::STRIP_UNIT};

/// What the display shows of a strip.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Viewport {
    /// Each column's width, in [`STRIP_UNIT`]s.
    widths: Vec<u32>,
    /// The strip position at the left edge of the strip's part of the canvas, in
    /// [`STRIP_UNIT`]s.
    pub offset: i32,
    /// The column kept whole in view.
    focus: Option<usize>,
    /// Where a column partly in view may stay there.
    partial: Partial,
    pin: Option<Pin>,
}

/// The column pinned to a side of the display (`column pin`, MY-147).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Pin {
    /// Its place among the tree's columns.
    pub column: usize,
    pub side: Side,
}

/// How far a [`Viewport`] scrolls to the focused column (My Spaceman, MY-137).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Centering {
    /// The least that brings it whole into view.
    #[default]
    Least,
    /// Mid-display, even where that shows empty space past an end of the strip.
    Always,
    /// [`Self::Always`], and beside a pinned column in the middle of what that leaves
    /// (`column center`, MY-151).
    Held,
    /// Mid-display when the column was not whole in view from where the view stood, but never
    /// past an end of a strip wider than the display; else where the view stands.
    OnOverflow,
}

/// Where a column partly in view stays in place, past the display's edge however little of it
/// shows (MY-139): at a free edge, never at one another display shares, where its window would
/// show on the neighbor. Past a shared edge it counts as out of view.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Partial {
    pub free_left: bool,
    pub free_right: bool,
}

impl Viewport {
    /// A view of columns `widths` wide, scrolled from `offset` the least that brings the
    /// `focus` column whole into view, and never past either end of a strip wider than the
    /// display. Without a focus, the column at the left edge comes whole into view. `centering`
    /// (My Spaceman, MY-137) puts the focus column mid-display instead.
    ///
    /// Beside a `pin` a column always meets the pinned one, so no desktop shows between them:
    /// the strip scrolls on to the next column's edge, past its own end if it must, and only
    /// [`Centering::Held`] applies. A focus column wider than what the pin leaves covers part
    /// of the pinned column rather than running off the display.
    #[must_use]
    pub(crate) fn new(
        widths: Vec<u32>,
        offset: i32,
        focus: Option<usize>,
        centering: Centering,
        partial: Partial,
        pin: Option<Pin>,
    ) -> Self {
        let pin = pin.filter(|pin| pin.column < widths.len());
        let side = pin.map(|pin| pin.side);
        let pinned = pin.map_or(0, |pin| i64::from(widths[pin.column]));
        let view = i64::from(STRIP_UNIT) - pinned;
        let mut total = 0_i64;
        // Each column's span on the strip; the pinned one has none.
        let spans: Vec<Option<(i64, i64)>> = widths
            .iter()
            .enumerate()
            .map(|(index, &width)| {
                if pin.is_some_and(|pin| pin.column == index) {
                    return None;
                }
                let start = total;
                total += i64::from(width);
                Some((start, total))
            })
            .collect();
        let last = (total - view).max(0);
        let held = i64::from(offset).clamp(0, last);
        let focus = focus
            .filter(|&focus| spans.get(focus).is_some_and(Option::is_some))
            .or_else(|| {
                spans
                    .iter()
                    .position(|span| span.is_some_and(|(_, end)| end > held))
            });
        let mut offset = held;
        if let Some((start, end)) = focus.and_then(|focus| spans[focus]) {
            let oversized = end - start > view;
            if oversized && side == Some(Side::Left) {
                offset = end - view;
            } else if oversized || start < offset {
                offset = start;
            } else if end > offset + view {
                offset = end - view;
            }
            let middle = (start + end - view) / 2;
            let columns = spans.iter().flatten();
            match (side, centering) {
                (Some(_), _) if oversized => {}
                (_, Centering::Held) | (None, Centering::Always) => offset = middle,
                (Some(Side::Left), _) => {
                    offset = columns
                        .map(|&(start, _)| start)
                        .find(|&start| start >= offset)
                        .unwrap_or(offset);
                }
                (Some(Side::Right), _) if total > view => {
                    offset = columns
                        .map(|&(_, end)| end - view)
                        .take_while(|&end| end <= offset)
                        .last()
                        .unwrap_or(offset);
                }
                (Some(Side::Right), _) | (None, Centering::Least) => {}
                (None, Centering::OnOverflow) if offset != held => {
                    offset = middle.clamp(0, last);
                }
                (None, Centering::OnOverflow) => {}
            }
        }
        Self {
            widths,
            offset: i32::try_from(offset).unwrap_or(0),
            focus,
            partial: Partial {
                free_left: partial.free_left && side != Some(Side::Left),
                free_right: partial.free_right && side != Some(Side::Right),
            },
            pin,
        }
    }

    /// Where the strip's part of the canvas starts and ends, in [`STRIP_UNIT`]s.
    fn strip_part(&self) -> (i64, i64) {
        let unit = i64::from(STRIP_UNIT);
        match self.pin {
            Some(pin) => {
                let pinned = i64::from(self.widths[pin.column]);
                match pin.side {
                    Side::Left => (pinned, unit),
                    Side::Right => (0, unit - pinned),
                }
            }
            None => (0, unit),
        }
    }

    /// Each column's left and right edge on `canvas`, then whether it shows there.
    fn columns(&self, canvas: Rect, count: usize) -> Vec<(Rect, bool)> {
        let px = |units: i64| i64::from(canvas.width) * units / i64::from(STRIP_UNIT);
        let (near, far) = self.strip_part();
        let mut next = near - i64::from(self.offset);
        (0..count)
            .map(|index| {
                // A missing width (a column the caller did not measure) still gets a place.
                let width = i64::from(self.widths.get(index).copied().unwrap_or(STRIP_UNIT / 2));
                let pinned = self.pin.filter(|pin| pin.column == index);
                let start = match pinned.map(|pin| pin.side) {
                    Some(Side::Left) => 0,
                    Some(Side::Right) => far,
                    None => {
                        let start = next;
                        next += width;
                        start
                    }
                };
                let (left, right) = (px(start), px(start + width));
                let x = i64::from(canvas.x) + left;
                let frame = Rect {
                    x: i32::try_from(x).unwrap_or(i32::MAX),
                    width: i32::try_from(right - left).unwrap_or(i32::MAX),
                    ..canvas
                };
                let shown = pinned.is_some()
                    || self.focus == Some(index)
                    || self.shows((left, right), (px(near), px(far)));
                (frame, shown)
            })
            .collect()
    }

    /// Whether a column spanning `column` shows in the strip's part of the display, `part` (both
    /// left and right edges from the canvas's left edge): any of it inside, and none past an
    /// edge shared with another display or the pinned column.
    fn shows(&self, column: (i64, i64), part: (i64, i64)) -> bool {
        if column.1 <= part.0 || column.0 >= part.1 {
            return false;
        }
        (column.0 >= part.0 || self.partial.free_left)
            && (column.1 <= part.1 || self.partial.free_right)
    }

    /// The pinned column and its cell on `canvas`.
    pub(crate) fn pinned_cell(&self, canvas: Rect) -> Option<(Pin, Rect)> {
        let pin = self.pin?;
        Some((pin, self.columns(canvas, pin.column + 1)[pin.column].0))
    }
}

impl LayoutTree {
    /// The tiles of each column of the Scroll layout's strip: each child of a horizontal root,
    /// or the whole tree as one column.
    pub(crate) fn strip_column_slots(&self) -> Vec<Vec<SlotId>> {
        match &self.root {
            Node::Split {
                axis: Axis::Horizontal,
                children,
                ..
            } => children.iter().map(|child| leaves(&child.node)).collect(),
            root => Some(leaves(root))
                .filter(|slots| !slots.is_empty())
                .into_iter()
                .collect(),
        }
    }

    /// [`Self::fitted`] for a strip: every tile gets its window's minimum where its split can
    /// spare it, and no columns are grouped, since a strip may be wider than `output`.
    pub(crate) fn fitted_columns(
        &self,
        output: Rect,
        minimums: &std::collections::HashMap<SlotId, (i32, i32)>,
    ) -> Option<Self> {
        if minimums.is_empty() {
            return None;
        }
        let mut candidate = self.clone();
        candidate.fit_minimums(output, minimums);
        (candidate != *self).then_some(candidate)
    }

    /// The tiles of the columns showing.
    pub(crate) fn slots_in_view(&self, canvas: Rect, viewport: &Viewport) -> Vec<SlotId> {
        self.strip_columns(canvas, viewport)
            .into_iter()
            .filter(|(shown, _)| *shown)
            .flat_map(|(_, cells)| cells)
            .map(|(slot, _)| slot)
            .collect()
    }

    /// Every tile's cell on the strip itself: columns out of view lie beyond `canvas`'s left and
    /// right edges. Directional focus and moves read this, never a window.
    pub(crate) fn strip_cells(&self, canvas: Rect, viewport: &Viewport) -> Vec<(SlotId, Rect)> {
        self.strip_columns(canvas, viewport)
            .into_iter()
            .flat_map(|(_, cells)| cells)
            .collect()
    }

    /// Every tile's cell on the display: columns showing keep their place on the strip, and the
    /// tiles of every other column take the focused tile's cell, behind it.
    pub(crate) fn scrolled_cells(
        &self,
        canvas: Rect,
        viewport: &Viewport,
        focus: Option<SlotId>,
    ) -> Vec<(SlotId, Rect)> {
        let columns = self.strip_columns(canvas, viewport);
        let shown = || {
            columns
                .iter()
                .filter(|(shown, _)| *shown)
                .flat_map(|(_, cells)| cells)
        };
        let cover = shown()
            .find(|(slot, _)| Some(*slot) == focus)
            .or_else(|| shown().next())
            .map(|(_, cell)| *cell);
        columns
            .iter()
            .flat_map(|(shown, cells)| {
                cells.iter().map(move |&(slot, cell)| {
                    let cell = if *shown { cell } else { cover.unwrap_or(cell) };
                    (slot, cell)
                })
            })
            .collect()
    }

    fn strip_columns(&self, canvas: Rect, viewport: &Viewport) -> Vec<(bool, Vec<(SlotId, Rect)>)> {
        let Node::Split {
            axis: Axis::Horizontal,
            children,
            ..
        } = &self.root
        else {
            return Vec::new();
        };
        viewport
            .columns(canvas, children.len())
            .into_iter()
            .zip(children)
            .map(|((frame, shown), column)| {
                let mut cells = Vec::new();
                place(&column.node, frame, &mut cells);
                (shown, cells)
            })
            .collect()
    }
}

fn leaves(node: &Node) -> Vec<SlotId> {
    let mut slots = Vec::new();
    collect_slots(node, &mut slots);
    slots
}
