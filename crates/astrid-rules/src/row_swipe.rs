//! A task row's swipe actions (ADEV-1100, docs/CONTRACTS.md D80).
//!
//! iOS gives a list row **one** swipe: trailing **Delete**, in the system's destructive red, which a
//! full swipe performs, with no confirmation and no undo (`TaskListView.swift`, `.onDelete`). There
//! is no leading action, because a rightward swipe on a list belongs to the drawer. A board card has
//! no swipe at all: the board's carousel owns horizontal pans.
//!
//! A row's swipe is a selection of one, so the Delete is offered only where
//! [`plan`](crate::selection::plan)`(Delete, [row])` applies it: not to a row the person may not
//! edit, and not to a row that has left the cache. A completed row still offers it, as on iOS.
//!
//! The distances (`gesture.swipe-min-distance`, `gesture.swipe-commit-distance`,
//! `gesture.swipe-commit-predicted`) are design tokens, not part of this answer. An empty list
//! means nothing is offered: the row does not move.

use serde::{Deserialize, Serialize};

use crate::selection::{plan, Action, Target};

/// The catalog key of the Delete action's label.
const DELETE_LABEL: &str = "actions.delete";

/// Every catalog key this rule answers (`copy::keys`).
pub fn keys() -> Vec<&'static str> {
    vec![DELETE_LABEL]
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

/// The swipe actions of `row` on `surface`.
pub fn actions(row: &Target, surface: Surface) -> RowSwipe {
    let deletes = surface == Surface::List
        && !plan(&Action::Delete, std::slice::from_ref(row))
            .applied
            .is_empty();
    RowSwipe {
        leading: Vec::new(),
        trailing: deletes
            .then_some(Swipe {
                action: SwipeAction::Delete,
                tone: Tone::Destructive,
                full_swipe_performs: true,
                label_key: DELETE_LABEL,
            })
            .into_iter()
            .collect(),
    }
}
