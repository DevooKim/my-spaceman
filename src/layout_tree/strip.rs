//! My Spaceman: the Scroll layout (`layout = "scroll"`), a strip of side-by-side columns wider
//! than the display, in the manner of niri.
//!
//! The split tree is unchanged: each child of a horizontal root is one column. While the root has
//! more columns than `scroll_visible_columns`, only that many share the display, each an equal
//! share wide, and the strip scrolls just far enough to keep the focused column in view.
//!
//! Nothing is ever placed off screen: a column scrolled out of view waits behind the focused
//! tile, at that tile's frame. The focused window is frontmost, so it covers them, and every
//! window stays where quit, pause and crash recovery expect it.

use super::{Axis, Child, LayoutTree, Node, average_weight, place};
use crate::{Direction, Rect, SlotId};

/// Which columns of a strip share the display.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Viewport {
    /// The first column in view.
    pub first: usize,
    /// How many columns are in view; always fewer than the strip holds.
    pub visible: usize,
}

impl Viewport {
    /// `first`, moved the least that keeps `focus` in view and the display full.
    #[must_use]
    pub(crate) fn scrolled(
        first: usize,
        focus: Option<usize>,
        columns: usize,
        visible: usize,
    ) -> Self {
        let visible = visible.clamp(1, columns.max(1));
        let mut first = first.min(columns.saturating_sub(visible));
        if let Some(focus) = focus.filter(|&focus| focus < columns) {
            if focus < first {
                first = focus;
            } else if focus >= first + visible {
                first = focus + 1 - visible;
            }
        }
        Self { first, visible }
    }

    const fn shows(self, column: usize) -> bool {
        column >= self.first && column < self.first + self.visible
    }
}

impl LayoutTree {
    fn columns(&self) -> Option<&[Child]> {
        match &self.root {
            Node::Split {
                axis: Axis::Horizontal,
                children,
                ..
            } => Some(children),
            _ => None,
        }
    }

    /// The viewport for a strip showing `visible` columns from `first`, or None while every
    /// column fits and the tree places its tiles as it stands.
    pub(crate) fn viewport(
        &self,
        first: usize,
        focus: Option<SlotId>,
        visible: usize,
    ) -> Option<Viewport> {
        let columns = self.columns()?;
        let visible = visible.max(1);
        if columns.len() <= visible {
            return None;
        }
        let focus = focus.and_then(|slot| columns.iter().position(|c| c.node.contains(slot)));
        Some(Viewport::scrolled(first, focus, columns.len(), visible))
    }

    /// The tiles of the columns in view.
    pub(crate) fn slots_in_view(&self, viewport: Viewport) -> Vec<SlotId> {
        self.strip_columns(Rect::default(), viewport)
            .into_iter()
            .filter(|(shown, _)| *shown)
            .flat_map(|(_, cells)| cells)
            .map(|(slot, _)| slot)
            .collect()
    }

    /// Every tile's cell on the strip itself: columns out of view lie beyond `canvas`'s left and
    /// right edges. Directional focus and moves read this, never a window.
    pub(crate) fn strip_cells(&self, canvas: Rect, viewport: Viewport) -> Vec<(SlotId, Rect)> {
        self.strip_columns(canvas, viewport)
            .into_iter()
            .flat_map(|(_, cells)| cells)
            .collect()
    }

    /// Every tile's cell on the display: columns in view share `canvas`, and the tiles of every
    /// other column take the focused tile's cell, behind it.
    pub(crate) fn scrolled_cells(
        &self,
        canvas: Rect,
        viewport: Viewport,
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

    fn strip_columns(&self, canvas: Rect, viewport: Viewport) -> Vec<(bool, Vec<(SlotId, Rect)>)> {
        let Some(columns) = self.columns() else {
            return Vec::new();
        };
        let visible = i64::try_from(viewport.visible.max(1)).unwrap_or(1);
        let edge = |column: usize| {
            let steps =
                i64::try_from(column).unwrap_or(0) - i64::try_from(viewport.first).unwrap_or(0);
            let offset = i64::from(canvas.width) * steps / visible;
            canvas
                .x
                .saturating_add(i32::try_from(offset).unwrap_or(i32::MAX))
        };
        columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let x = edge(index);
                let frame = Rect {
                    x,
                    width: edge(index + 1) - x,
                    ..canvas
                };
                let mut cells = Vec::new();
                place(&column.node, frame, &mut cells);
                (viewport.shows(index), cells)
            })
            .collect()
    }

    /// Make the root a horizontal split, the strip, keeping what it holds as its first column.
    fn ensure_strip_root(&mut self) {
        match &mut self.root {
            Node::Split {
                axis: Axis::Horizontal,
                ..
            } => {}
            Node::Split {
                axis,
                auto_axis,
                children,
            } if children.len() <= 1 => {
                *axis = Axis::Horizontal;
                *auto_axis = false;
            }
            root => {
                let previous = std::mem::replace(
                    root,
                    Node::Split {
                        axis: Axis::Horizontal,
                        auto_axis: false,
                        children: Vec::new(),
                    },
                );
                if let Node::Split { children, .. } = root {
                    children.push(Child {
                        weight: 1,
                        node: previous,
                    });
                }
            }
        }
    }

    /// Open `slot` as a new column to the right of `anchor`'s column, or at the end of the strip.
    pub(super) fn insert_column(&mut self, slot: SlotId, anchor: Option<SlotId>) {
        self.ensure_strip_root();
        let Node::Split { children, .. } = &mut self.root else {
            return;
        };
        let index = anchor
            .and_then(|anchor| children.iter().position(|c| c.node.contains(anchor)))
            .map_or(children.len(), |index| index + 1);
        let weight = if children.is_empty() {
            1
        } else {
            average_weight(children)
        };
        children.insert(
            index,
            Child {
                weight,
                node: Node::Leaf(slot),
            },
        );
    }

    /// Move `slot` up or down past the end of its column: a tile alone in its column joins the
    /// column to its left (to its right from the first column), on top going up and at the
    /// bottom going down; a tile leaving a stacked column opens its own column to the right.
    pub(crate) fn restack(&mut self, slot: SlotId, direction: Direction) -> bool {
        if !matches!(direction, Direction::Up | Direction::Down) {
            return false;
        }
        let Some(columns) = self.columns() else {
            return false;
        };
        let Some(index) = columns.iter().position(|c| c.node.contains(slot)) else {
            return false;
        };
        let alone = columns[index].node == Node::Leaf(slot);
        let anchor = if alone {
            let neighbor = if index > 0 { index - 1 } else { index + 1 };
            columns
                .get(neighbor)
                .and_then(|c| other_leaf(&c.node, slot))
        } else {
            other_leaf(&columns[index].node, slot)
        };
        let Some(anchor) = anchor else {
            return false;
        };
        let Some((remaining, _)) = self.take_slot(slot) else {
            return false;
        };
        self.root = remaining;
        if !alone {
            self.insert_column(slot, Some(anchor));
            return true;
        }
        self.ensure_strip_root();
        let Node::Split { children, .. } = &mut self.root else {
            return false;
        };
        let Some(column) = children.iter_mut().find(|c| c.node.contains(anchor)) else {
            return false;
        };
        let top = direction == Direction::Up;
        if let Node::Split {
            axis: Axis::Vertical,
            children: stack,
            ..
        } = &mut column.node
        {
            let child = Child {
                weight: average_weight(stack),
                node: Node::Leaf(slot),
            };
            if top {
                stack.insert(0, child);
            } else {
                stack.push(child);
            }
            return true;
        }
        let previous = Child {
            weight: 1,
            node: std::mem::replace(&mut column.node, Node::Leaf(slot)),
        };
        let joined = Child {
            weight: 1,
            node: Node::Leaf(slot),
        };
        column.node = Node::Split {
            axis: Axis::Vertical,
            auto_axis: false,
            children: if top {
                vec![joined, previous]
            } else {
                vec![previous, joined]
            },
        };
        true
    }
}

/// A leaf of `node` other than `slot`.
fn other_leaf(node: &Node, slot: SlotId) -> Option<SlotId> {
    match node {
        Node::Leaf(leaf) => (*leaf != slot).then_some(*leaf),
        Node::Split { children, .. } => children
            .iter()
            .find_map(|child| other_leaf(&child.node, slot)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: Rect = Rect {
        x: 0,
        y: 0,
        width: 1200,
        height: 800,
    };

    fn strip(columns: u64) -> LayoutTree {
        LayoutTree::flat(Axis::Horizontal, (1..=columns).map(SlotId))
    }

    #[test]
    fn a_strip_that_fits_has_no_viewport() {
        assert_eq!(strip(2).viewport(0, Some(SlotId(2)), 2), None);
        assert_eq!(
            LayoutTree::flat(Axis::Vertical, (1..=4).map(SlotId)).viewport(0, None, 2),
            None
        );
    }

    #[test]
    fn the_viewport_scrolls_only_as_far_as_the_focused_column() {
        let tree = strip(5);
        let at = |first, focus: u64| tree.viewport(first, Some(SlotId(focus)), 2).unwrap().first;
        assert_eq!(at(0, 2), 0);
        assert_eq!(at(0, 3), 1);
        assert_eq!(at(1, 3), 1);
        assert_eq!(at(1, 5), 3);
        assert_eq!(at(3, 1), 0);
        // A closed column cannot leave the display half empty.
        assert_eq!(tree.viewport(9, None, 2).unwrap().first, 3);
    }

    #[test]
    fn columns_in_view_share_the_display_and_the_rest_wait_behind_the_focused_tile() {
        let tree = strip(4);
        let focus = Some(SlotId(3));
        let viewport = tree.viewport(0, focus, 2).unwrap();
        assert_eq!(viewport.first, 1);
        let cells = tree.scrolled_cells(CANVAS, viewport, focus);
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
    }

    #[test]
    fn the_strip_itself_runs_past_both_edges() {
        let tree = strip(4);
        let viewport = tree.viewport(1, None, 2).unwrap();
        let xs: Vec<i32> = tree
            .strip_cells(CANVAS, viewport)
            .into_iter()
            .map(|(_, cell)| cell.x)
            .collect();
        assert_eq!(xs, [-600, 0, 600, 1200]);
    }

    #[test]
    fn a_stacked_column_scrolls_as_one() {
        let mut tree = strip(3);
        assert!(tree.move_relative(SlotId(3), SlotId(2), crate::Direction::Down));
        tree.insert_column(SlotId(4), Some(SlotId(3)));
        tree.insert_column(SlotId(5), None);
        // Columns: 1, [2 over 3], 4, 5.
        let focus = Some(SlotId(3));
        let viewport = tree.viewport(2, focus, 2).unwrap();
        assert_eq!(viewport.first, 1);
        let cells = tree.scrolled_cells(CANVAS, viewport, focus);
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
}
