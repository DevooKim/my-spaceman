//! My Spaceman: the part of a strip the display shows. The strip is a row of column widths in
//! [`STRIP_UNIT`]s of the canvas width, and the display a window onto it at `offset` units from
//! its left end. Every edge is computed from the strip's start, so neighboring columns meet
//! exactly.

use super::super::{Axis, LayoutTree, Node, collect_slots, place};
use crate::{Rect, SlotId, column_width::STRIP_UNIT};

/// What the display shows of a strip.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Viewport {
    /// Each column's width, in [`STRIP_UNIT`]s.
    widths: Vec<u32>,
    /// The strip position at the canvas's left edge, in [`STRIP_UNIT`]s.
    pub offset: i32,
    /// Where a column partly in view may stay there.
    partial: Partial,
}

/// How far a [`Viewport`] scrolls to the focused column (My Spaceman, MY-137).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Centering {
    /// The least that brings it whole into view.
    #[default]
    Least,
    /// Mid-display, even where that shows empty space past an end of the strip.
    Always,
    /// Mid-display, but never past an end of a strip wider than the display.
    Clamped,
    /// Mid-display when the column was not whole in view from where the view stood, as
    /// [`Self::Clamped`]; else where the view stands.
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
    #[must_use]
    pub(crate) fn new(
        widths: Vec<u32>,
        offset: i32,
        focus: Option<usize>,
        centering: Centering,
        partial: Partial,
    ) -> Self {
        let unit = i64::from(STRIP_UNIT);
        let total: i64 = widths.iter().map(|&width| i64::from(width)).sum();
        let last = (total - unit).max(0);
        let held = i64::from(offset).clamp(0, last);
        let mut start = 0_i64;
        let spans: Vec<(i64, i64)> = widths
            .iter()
            .map(|&width| {
                let span = (start, start + i64::from(width));
                start += i64::from(width);
                span
            })
            .collect();
        let focus = focus
            .filter(|&focus| focus < spans.len())
            .or_else(|| spans.iter().position(|&(_, end)| end > held));
        let mut offset = held;
        if let Some(&(start, end)) = focus.and_then(|focus| spans.get(focus)) {
            if start < offset {
                offset = start;
            } else if end > offset + unit {
                offset = end - unit;
            }
            let middle = (start + end - unit) / 2;
            match centering {
                Centering::Least => {}
                Centering::Always => offset = middle,
                Centering::Clamped => offset = middle.clamp(0, last),
                Centering::OnOverflow if offset != held => offset = middle.clamp(0, last),
                Centering::OnOverflow => {}
            }
        }
        Self {
            widths,
            offset: i32::try_from(offset).unwrap_or(0),
            partial,
        }
    }

    /// Each column's left and right edge on `canvas`, then whether it shows there.
    fn columns(&self, canvas: Rect, count: usize) -> Vec<(Rect, bool)> {
        let px = |units: i64| i64::from(canvas.width) * units / i64::from(STRIP_UNIT);
        let offset = i64::from(self.offset);
        let mut start = 0_i64;
        (0..count)
            .map(|index| {
                // A missing width (a column the caller did not measure) still gets a place.
                let width = i64::from(self.widths.get(index).copied().unwrap_or(STRIP_UNIT / 2));
                let (left, right) = (px(start - offset), px(start + width - offset));
                start += width;
                let x = i64::from(canvas.x) + left;
                let frame = Rect {
                    x: i32::try_from(x).unwrap_or(i32::MAX),
                    width: i32::try_from(right - left).unwrap_or(i32::MAX),
                    ..canvas
                };
                (frame, self.shows(left, right, canvas))
            })
            .collect()
    }

    /// Whether the column from `left` to `right` (from the canvas's left edge) shows on the
    /// display: any part of it inside, and no part past a shared edge.
    fn shows(&self, left: i64, right: i64, canvas: Rect) -> bool {
        let edge = i64::from(canvas.width);
        if right <= 0 || left >= edge {
            return false;
        }
        (left >= 0 || self.partial.free_left) && (right <= edge || self.partial.free_right)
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
