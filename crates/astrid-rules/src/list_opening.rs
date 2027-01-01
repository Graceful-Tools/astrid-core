//! Which view a list or a project opens in when a person chooses it (ADEV-1240, ADEV-1690).
//!
//! On a phone or tablet a list with a board opens **on its board**, every time it is chosen and
//! whichever way the device is held (iOS `TaskListView.swift`, `.onChange(of: selectedListId)`,
//! which asks neither the size class nor the orientation). On a desktop the view last used stays
//! (the Mac app's `contentMode`). What tells the two apart is the finger, not the width: a tablet
//! on its side is as wide as a desktop window. Within the list the person switches freely; this
//! answers only the moment of choosing.
//!
//! A **project** is asked about with `openingFor: "project"`. It opens in the view the person saved
//! for it, else a board on a wide screen and a list on a phone (D78, decided 2026-12-08). That is
//! [`crate::project_view::view_mode`], the same answer the `projectView` rule draws. It differs
//! from a list because the view is saved per project, where a list has only the view last used.

use serde::{Deserialize, Serialize};

/// What was chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum OpeningFor {
    #[default]
    List,
    Project,
}

/// A view a person can save for a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum SavedView {
    Board,
    List,
}

/// What the shell knows when a list or a project is chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// A list, when left out.
    #[serde(default)]
    pub opening_for: OpeningFor,
    /// The list is in a project, so it has a board. Ignored for a project, which always has one.
    #[serde(default)]
    pub has_board: bool,
    /// The window is in the wide size class (`layout.size-class`).
    #[serde(default)]
    pub wide: bool,
    /// The primary pointer is a finger. Ignored for a project.
    #[serde(default)]
    pub touch: bool,
    /// The choice came from a link that names a task: its details open, not the board.
    #[serde(default)]
    pub names_task: bool,
    /// The view this person saved for the project. Ignored for a list.
    #[serde(default)]
    pub saved_view: Option<SavedView>,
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

/// The view a chosen list or project opens in.
pub fn opening(choice: Choice) -> Opening {
    let view = match choice.opening_for {
        OpeningFor::List => list_view(choice),
        OpeningFor::Project => project_view(choice),
    };
    Opening { view }
}

fn list_view(choice: Choice) -> View {
    if !choice.has_board {
        View::List
    } else if choice.names_task || (choice.wide && !choice.touch) {
        View::Keep
    } else {
        View::Board
    }
}

fn project_view(choice: Choice) -> View {
    if choice.names_task {
        return View::Keep;
    }
    let saved = choice.saved_view.map(|view| match view {
        SavedView::Board => "board",
        SavedView::List => "list",
    });
    match crate::project_view::view_mode(saved, choice.wide) {
        "board" => View::Board,
        _ => View::List,
    }
}
