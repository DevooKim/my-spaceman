//! My Spaceman: the `column` commands of a Scroll workspace (MY-137): centering the focused
//! column, focusing and moving columns, taking a tile into or out of a column sideways, and
//! pinning a column to a side of the display (MY-147).

use serde::{Deserialize, Serialize};

use crate::WorkspaceId;

/// A side of the strip.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
}

/// An end of the strip.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColumnEnd {
    First,
    Last,
}

/// Where `column move` takes the focused column.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColumnMove {
    /// Swap with the neighbor on this side.
    Side(Side),
    /// To the start or end of the strip.
    End(ColumnEnd),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ColumnCommand {
    /// `column center`.
    Center,
    /// `column focus first|last`.
    Focus(ColumnEnd),
    /// `column move left|right|first|last`.
    Move(ColumnMove),
    /// `column move-to WORKSPACE`: the whole column, to another workspace.
    MoveTo(WorkspaceId),
    /// `column consume-or-expel left|right`.
    ConsumeOrExpel(Side),
    /// `column pin left|right`: hold the column at that side of the display while the others
    /// scroll beside it, or let go of it when it is held there already.
    Pin(Side),
}

/// The `column` commands in `spaceman ctl` syntax, for usage text.
pub const COLUMN_USAGE: &str = "column center|column focus first|last|column move left|right|first|last|column move-to WORKSPACE|column consume-or-expel left|right|column pin left|right";

impl ColumnCommand {
    /// Parses what follows `column`.
    pub fn parse(arguments: &[&str]) -> Result<Self, String> {
        let side = |name: &str| match name {
            "left" => Ok(Side::Left),
            "right" => Ok(Side::Right),
            other => Err(format!("expected left or right, got {other:?}")),
        };
        let end = |name: &str| match name {
            "first" => Ok(ColumnEnd::First),
            "last" => Ok(ColumnEnd::Last),
            other => Err(format!("expected first or last, got {other:?}")),
        };
        match arguments {
            ["center"] => Ok(Self::Center),
            ["focus", name] => end(name).map(Self::Focus),
            ["move", name @ ("left" | "right")] => {
                side(name).map(|side| Self::Move(ColumnMove::Side(side)))
            }
            ["move", name] => end(name).map(|end| Self::Move(ColumnMove::End(end))),
            ["move-to", workspace] => WorkspaceId::parse(workspace).map(Self::MoveTo),
            ["consume-or-expel", name] => side(name).map(Self::ConsumeOrExpel),
            ["pin", name] => side(name).map(Self::Pin),
            _ => Err(format!("expected {COLUMN_USAGE}")),
        }
    }

    /// The command in `spaceman ctl` syntax, which [`Self::parse`] reads back.
    #[must_use]
    pub fn source(&self) -> String {
        let side = |side| if side == Side::Left { "left" } else { "right" };
        let end = |end| {
            if end == ColumnEnd::First {
                "first"
            } else {
                "last"
            }
        };
        match self {
            Self::Center => "column center".into(),
            Self::Focus(at) => format!("column focus {}", end(*at)),
            Self::Move(ColumnMove::Side(at)) => format!("column move {}", side(*at)),
            Self::Move(ColumnMove::End(at)) => format!("column move {}", end(*at)),
            Self::MoveTo(workspace) => format!("column move-to {workspace}"),
            Self::ConsumeOrExpel(at) => format!("column consume-or-expel {}", side(*at)),
            Self::Pin(at) => format!("column pin {}", side(*at)),
        }
    }

    /// The workspace this command needs enabled, if any.
    #[must_use]
    pub const fn workspace(&self) -> Option<WorkspaceId> {
        match self {
            Self::MoveTo(workspace) => Some(*workspace),
            _ => None,
        }
    }

    /// A short description for logs and the status line.
    #[must_use]
    pub fn description(&self) -> String {
        match self {
            Self::Center => "center column".into(),
            Self::Focus(ColumnEnd::First) => "focus first column".into(),
            Self::Focus(ColumnEnd::Last) => "focus last column".into(),
            Self::Move(ColumnMove::Side(Side::Left)) => "move column left".into(),
            Self::Move(ColumnMove::Side(Side::Right)) => "move column right".into(),
            Self::Move(ColumnMove::End(ColumnEnd::First)) => "move column to the start".into(),
            Self::Move(ColumnMove::End(ColumnEnd::Last)) => "move column to the end".into(),
            Self::MoveTo(workspace) => format!("move column to workspace {workspace}"),
            Self::ConsumeOrExpel(Side::Left) => "consume or expel left".into(),
            Self::ConsumeOrExpel(Side::Right) => "consume or expel right".into(),
            Self::Pin(Side::Left) => "pin column left".into(),
            Self::Pin(Side::Right) => "pin column right".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_reads_back_from_its_source() {
        let workspace = WorkspaceId::parse("3").unwrap();
        for command in [
            ColumnCommand::Center,
            ColumnCommand::Focus(ColumnEnd::First),
            ColumnCommand::Focus(ColumnEnd::Last),
            ColumnCommand::Move(ColumnMove::Side(Side::Left)),
            ColumnCommand::Move(ColumnMove::Side(Side::Right)),
            ColumnCommand::Move(ColumnMove::End(ColumnEnd::First)),
            ColumnCommand::Move(ColumnMove::End(ColumnEnd::Last)),
            ColumnCommand::MoveTo(workspace),
            ColumnCommand::ConsumeOrExpel(Side::Left),
            ColumnCommand::ConsumeOrExpel(Side::Right),
            ColumnCommand::Pin(Side::Left),
            ColumnCommand::Pin(Side::Right),
        ] {
            let source = command.source();
            let words = source.split_whitespace().skip(1).collect::<Vec<_>>();
            assert_eq!(ColumnCommand::parse(&words), Ok(command), "{source}");
        }
        for bad in [
            &["focus", "left"][..],
            &["move", "up"],
            &["consume-or-expel", "first"],
            &["pin", "first"],
            &["pin"],
            &["move-to"],
            &[],
        ] {
            assert!(ColumnCommand::parse(bad).is_err(), "{bad:?}");
        }
    }
}
