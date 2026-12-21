//! My Spaceman: moving whole columns of the Scroll strip, and a tile into or out of a column
//! sideways (MY-137).

use super::{LayoutTree, Node, other_leaf};
use crate::{
    SlotId,
    column_command::{ColumnEnd, ColumnMove, Side},
};

impl LayoutTree {
    /// Move the column holding `slot`, with every tile stacked in it. False when it is already
    /// where the move would take it.
    pub(crate) fn move_column(&mut self, slot: SlotId, to: ColumnMove) -> bool {
        let Node::Split { children, .. } = &mut self.root else {
            return false;
        };
        let Some(index) = children.iter().position(|c| c.node.contains(slot)) else {
            return false;
        };
        let last = children.len() - 1;
        let target = match to {
            ColumnMove::Side(Side::Left) => index.checked_sub(1),
            ColumnMove::Side(Side::Right) => (index < last).then_some(index + 1),
            ColumnMove::End(ColumnEnd::First) => Some(0),
            ColumnMove::End(ColumnEnd::Last) => Some(last),
        };
        let Some(target) = target.filter(|&target| target != index) else {
            return false;
        };
        let column = children.remove(index);
        children.insert(target, column);
        true
    }

    /// A tile alone in its column joins the neighboring column on `side`, at the bottom of its
    /// stack; a tile in a stacked column leaves it and opens its own column on `side`. False
    /// for a lone tile at the strip's end on that side.
    pub(crate) fn consume_or_expel(&mut self, slot: SlotId, side: Side) -> bool {
        let Some(columns) = self.columns() else {
            return false;
        };
        let Some(index) = columns.iter().position(|c| c.node.contains(slot)) else {
            return false;
        };
        let alone = columns[index].node == Node::Leaf(slot);
        let anchor = if alone {
            let neighbor = match side {
                Side::Left => index.checked_sub(1),
                Side::Right => Some(index + 1),
            };
            neighbor
                .and_then(|neighbor| columns.get(neighbor))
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
        if alone {
            return self.join_column(slot, anchor, false);
        }
        self.insert_column(slot, Some(anchor));
        side == Side::Right || self.move_column(slot, ColumnMove::Side(Side::Left))
    }

    /// Stack each of `slots` (tiles of this tree) at the bottom of the first one's column.
    pub(crate) fn stack_slots(&mut self, slots: &[SlotId]) -> bool {
        let Some((&anchor, rest)) = slots.split_first() else {
            return false;
        };
        for &slot in rest {
            let Some((remaining, _)) = self.take_slot(slot) else {
                return false;
            };
            self.root = remaining;
            if !self.join_column(slot, anchor, false) {
                return false;
            }
        }
        true
    }
}
