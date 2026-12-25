//! Which view a list opens in when a person chooses it (ADEV-1240).
//!
//! On a phone or tablet a list with a board opens **on its board**, every time it is chosen and
//! whichever way the device is held (iOS `TaskListView.swift`, `.onChange(of: selectedListId)`,
//! which asks neither the size class nor the orientation). On a desktop the view last used stays
//! (the Mac app's `contentMode`). What tells the two apart is the finger, not the width: a tablet
//! on its side is as wide as a desktop window. Within the list the person switches freely; this
//! answers only the moment of choosing.

use serde::{Deserialize, Serialize};

/// What the shell knows when a list is chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// The list is in a project, so it has a board.
    pub has_board: bool,
    /// The window is in the wide size class (`layout.size-class`).
    #[serde(default)]
    pub wide: bool,
    /// The primary pointer is a finger.
    #[serde(default)]
    pub touch: bool,
    /// The choice came from a link that names a task: its details open, not the board.
    #[serde(default)]
    pub names_task: bool,
}

/// The view to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum View {
    Board,
    List,
    /// Leave the view as it is.
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Opening {
    pub view: View,
}

/// The view a chosen list opens in.
pub fn opening(choice: Choice) -> Opening {
    let view = if !choice.has_board {
        View::List
    } else if choice.names_task || (choice.wide && !choice.touch) {
        View::Keep
    } else {
        View::Board
    };
    Opening { view }
}
