//! A task row's swipe actions (ADEV-1100, docs/CONTRACTS.md D80).
//!
//! **A task row has no swipe actions, on any platform** (Jon, 2026-12-25, ADEV-1262). A list row used
//! to offer a trailing Delete that a full swipe performed, with no confirmation and no undo. It was
//! confused with the horizontal swipe that opens the sidebar, and tasks were deleted by accident.
//! Delete a task from its details, or from a selection, which asks first.
//!
//! An empty list means nothing is offered: the row does not move. The answer keeps its shape, so a
//! client that draws what it is told stops offering the swipe when it takes this revision.

use serde::{Deserialize, Serialize};

use crate::selection::Target;

/// The label clients pinned before ADEV-1262 still draw, kept in the catalog (`copy::keys`).
pub fn keys() -> Vec<&'static str> {
    vec!["actions.delete"]
}

/// Where the row is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// A list's rows (a list, a project list, a saved view, My Tasks).
    #[default]
    List,
    /// A board's cards.
    Board,
}

/// What a swipe action does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum SwipeAction {
    Delete,
}

/// How the action is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    /// The system's destructive red.
    Destructive,
}

/// One action revealed by a swipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Swipe {
    pub action: SwipeAction,
    pub tone: Tone,
    /// Whether a swipe past the commit distance performs it without a tap.
    pub full_swipe_performs: bool,
    /// The catalog key for its label.
    pub label_key: &'static str,
}

/// The actions on each edge, nearest the edge first. Empty means nothing is offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct RowSwipe {
    pub leading: Vec<Swipe>,
    pub trailing: Vec<Swipe>,
}

/// The swipe actions of `row` on `surface`: none, for every row on every surface (ADEV-1262).
pub fn actions(_row: &Target, _surface: Surface) -> RowSwipe {
    RowSwipe {
        leading: Vec::new(),
        trailing: Vec::new(),
    }
}
