//! My Spaceman: the Scroll layout (`layout = "scroll"`), a strip of side-by-side columns wider
//! than the display, in the manner of niri.
//!
//! The split tree is unchanged: each child of a horizontal root is one column. Each column has
//! its own width (MY-136), or with `scroll_visible_columns` set, that many columns share the
//! display equally while the strip holds more. The display is a window onto the strip
//! ([`Viewport`]) that scrolls just far enough to keep the focused column whole in view.
//!
//! Nothing is ever parked off screen: a column wholly out of view waits behind the focused tile,
//! at that tile's frame. The focused window is frontmost, so it covers them. A column with any
//! part on the display stays at its place on the strip, past a free display edge however little
//! shows (MY-139); `crate::app` treats such a window as a tile of its workspace though its center
//! is off the display. A pinned column ([`Pin`], MY-147) stays at one side of the display and the
//! others scroll in what it leaves.

mod columns;
mod view;

pub(crate) use view::{Centering, Partial, Pin, Viewport};

use super::{Axis, Child, LayoutTree, Node, average_weight};
use crate::{Direction, SlotId};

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
        self.join_column(slot, anchor, direction == Direction::Up)
    }

    /// Stack `slot`, already out of the tree, into `anchor`'s column: on top, or at the bottom.
    pub(super) fn join_column(&mut self, slot: SlotId, anchor: SlotId, top: bool) -> bool {
        self.ensure_strip_root();
        let Node::Split { children, .. } = &mut self.root else {
            return false;
        };
        let Some(column) = children.iter_mut().find(|c| c.node.contains(anchor)) else {
            return false;
        };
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
mod tests;
