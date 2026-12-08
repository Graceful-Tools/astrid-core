//! Bulk edit by extending the selection (ADEV-696).
//!
//! Bulk edit is not a mode and has no toolbar: the selection grows from one task to several, and
//! every action that works on one task works on all of them through the surfaces that already
//! exist. This module is the whole of the new rule, in two halves.
//!
//! * **The selection** ([`Selection`], [`step`]): an ordered set of task ids with an *anchor* (where a
//!   range started) and a *focus* (the task last selected, which the detail pane shows). A
//!   [`Gesture`] — click, shift-click or shift+arrow, cmd/ctrl-click, escape — turns one selection
//!   into the next, over the tasks as displayed. Everything is by task id, so a re-sort changes
//!   nothing and a task that leaves the view is dropped by [`Gesture::Refresh`].
//! * **The skip rule** ([`plan`]): which of the selected tasks an action applies to, and which are
//!   skipped and why. A task the person may not edit is skipped, a move to Waiting still needs a
//!   date or a blocker for each task, and nothing is half-applied to a task.
//!
//! No clock, disk or network: the shell hands over what is displayed and what it knows about each
//! task, and gets the next state back.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The selected tasks, and the two ends that matter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    /// The selected task ids, in the order the selection holds them: a range in displayed order,
    /// a toggled task after the ones already there.
    #[serde(default)]
    pub ids: Vec<String>,
    /// Where the current range started. Shift-click and shift+arrow measure from here.
    #[serde(default)]
    pub anchor: Option<String>,
    /// The task last selected: the one the detail pane keeps showing, and the end shift+arrow moves.
    #[serde(default)]
    pub focus: Option<String>,
}

impl Selection {
    /// How many tasks are selected. The command context reports this, not only "any".
    pub fn count(&self) -> usize {
        self.ids.len()
    }

    fn only(id: &str) -> Selection {
        Selection {
            ids: vec![id.to_string()],
            anchor: Some(id.to_string()),
            focus: Some(id.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Up,
    Down,
}

/// One input that changes the selection.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Gesture {
    /// A plain click: back to one task.
    Click { id: String },
    /// Shift+click: the range from the anchor to `id`, over the displayed sequence.
    Extend { id: String },
    /// Shift+arrow: [`Gesture::Extend`] to the neighbour of the focus.
    Step { direction: Direction },
    /// Cmd/Ctrl+click: add `id`, or take it out.
    Toggle { id: String },
    /// Escape: back to the focused task alone.
    Clear,
    /// The view changed (a re-sort, a filter, a task moved away): drop what is no longer shown.
    Refresh,
}

fn position(sequence: &[String], id: &str) -> Option<usize> {
    sequence.iter().position(|candidate| candidate == id)
}

/// The range between `from` and `to` inclusive, in displayed order. Both must be in `sequence`.
fn range(sequence: &[String], from: &str, to: &str) -> Option<Vec<String>> {
    let (a, b) = (position(sequence, from)?, position(sequence, to)?);
    Some(sequence[a.min(b)..=a.max(b)].to_vec())
}

/// The selection after `gesture`.
///
/// `displayed` is the one sequence the gesture happens in (a list, or one board column): a range
/// never leaves it. `visible` is everything on screen — it defaults to `displayed` — and is what
/// "is this task still here" and Cmd/Ctrl+click on a card in another column are checked against.
pub fn step(
    selection: &Selection,
    gesture: &Gesture,
    displayed: &[String],
    visible: Option<&[String]>,
) -> Selection {
    let visible = visible.unwrap_or(displayed);
    let shown = |id: &str| position(visible, id).is_some();
    match gesture {
        Gesture::Click { id } => {
            if shown(id) {
                Selection::only(id)
            } else {
                selection.clone()
            }
        }
        Gesture::Extend { id } => extend(selection, id, displayed, visible),
        Gesture::Step { direction } => {
            let Some(focus) = selection
                .focus
                .as_deref()
                .filter(|focus| position(displayed, focus).is_some())
            else {
                // Nothing to extend from: the key selects the first (or last) task.
                let edge = match direction {
                    Direction::Down => displayed.first(),
                    Direction::Up => displayed.last(),
                };
                return edge.map_or_else(|| selection.clone(), |id| Selection::only(id));
            };
            let at = position(displayed, focus).expect("filtered above");
            let next = match direction {
                Direction::Down => (at + 1).min(displayed.len() - 1),
                Direction::Up => at.saturating_sub(1),
            };
            extend(selection, &displayed[next], displayed, visible)
        }
        Gesture::Toggle { id } => {
            if !shown(id) {
                return selection.clone();
            }
            let mut ids = selection.ids.clone();
            if let Some(at) = ids.iter().position(|held| held == id) {
                ids.remove(at);
                let focus = ids.last().cloned();
                Selection {
                    ids,
                    anchor: Some(id.clone()),
                    focus,
                }
            } else {
                ids.push(id.clone());
                Selection {
                    ids,
                    anchor: Some(id.clone()),
                    focus: Some(id.clone()),
                }
            }
        }
        Gesture::Clear => match selection.focus.as_ref().or(selection.ids.last()) {
            Some(id) => Selection::only(id),
            None => Selection::default(),
        },
        Gesture::Refresh => {
            let ids: Vec<String> = selection
                .ids
                .iter()
                .filter(|id| shown(id))
                .cloned()
                .collect();
            let keep = |end: &Option<String>| end.clone().filter(|id| ids.contains(id));
            Selection {
                anchor: keep(&selection.anchor).or_else(|| ids.first().cloned()),
                focus: keep(&selection.focus).or_else(|| ids.last().cloned()),
                ids,
            }
        }
    }
}

fn extend(selection: &Selection, id: &str, displayed: &[String], visible: &[String]) -> Selection {
    let anchored = selection
        .anchor
        .as_deref()
        .and_then(|anchor| range(displayed, anchor, id).map(|ids| (anchor, ids)));
    match anchored {
        Some((anchor, ids)) => Selection {
            ids,
            anchor: Some(anchor.to_string()),
            focus: Some(id.to_string()),
        },
        // No anchor in this sequence: the first press of a range is a click.
        None if position(visible, id).is_some() => Selection::only(id),
        None => selection.clone(),
    }
}

// ── Acting on the selection ──────────────────────────────────────────────────────────────────

/// The actions that work on a whole selection. All of them already exist for one task.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    Complete,
    Reopen,
    SetPriority,
    SetDueDate,
    SetAssignee,
    AddToList,
    RemoveFromList,
    /// Drop on a board column, or pick one from the menu. `waiting` is whether that column is
    /// Waiting; `names_condition` is whether the move itself carries a date or a blocker.
    MoveToColumn {
        #[serde(default)]
        waiting: bool,
        #[serde(default)]
        names_condition: bool,
    },
    Close,
    Delete,
}

/// What the shell knows about one selected task.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub id: String,
    /// Whether the person may edit it ([`crate::permissions::can_edit_task`]). Absent is yes.
    #[serde(default = "yes")]
    pub can_edit: bool,
    /// Whether the task is in the cache at all. Absent is yes.
    #[serde(default = "yes")]
    pub found: bool,
    /// Whether it already has a date in the future or an open blocker (`waiting::has_wait_condition`).
    #[serde(default)]
    pub has_wait_condition: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    /// The person may not edit this task.
    CannotEdit,
    /// Moving to Waiting needs a date or a blocker, and this task has neither.
    NeedsWaitCondition,
    /// The task is not in the cache any more.
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub id: String,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReasonCount {
    pub reason: SkipReason,
    pub count: usize,
}

/// The one line that says what was skipped, as data: the shell words it, in the notice surface it
/// already has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub skipped: usize,
    pub reasons: Vec<ReasonCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// The tasks the action goes to, in the order they were selected.
    pub applied: Vec<String>,
    pub skipped: Vec<Skipped>,
    /// Absent when nothing was skipped.
    pub notice: Option<Notice>,
}

/// Which of `targets` `action` applies to. Each task answers for itself; a skip never changes
/// what happens to the others.
pub fn plan(action: &Action, targets: &[Target]) -> Plan {
    let mut applied = Vec::new();
    let mut skipped = Vec::new();
    for target in targets {
        let reason = if !target.found {
            Some(SkipReason::NotFound)
        } else if !target.can_edit {
            Some(SkipReason::CannotEdit)
        } else if matches!(
            action,
            Action::MoveToColumn {
                waiting: true,
                names_condition: false
            }
        ) && !target.has_wait_condition
        {
            Some(SkipReason::NeedsWaitCondition)
        } else {
            None
        };
        match reason {
            Some(reason) => skipped.push(Skipped {
                id: target.id.clone(),
                reason,
            }),
            None => applied.push(target.id.clone()),
        }
    }
    let notice = (!skipped.is_empty()).then(|| {
        let mut counts: BTreeMap<SkipReason, usize> = BTreeMap::new();
        for skip in &skipped {
            *counts.entry(skip.reason).or_default() += 1;
        }
        Notice {
            skipped: skipped.len(),
            reasons: counts
                .into_iter()
                .map(|(reason, count)| ReasonCount { reason, count })
                .collect(),
        }
    });
    Plan {
        applied,
        skipped,
        notice,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn a_range_never_leaves_its_sequence() {
        let shown = ids(&["a", "b", "c"]);
        let all = ids(&["a", "b", "c", "x", "y"]);
        let start = Selection::only("x");
        let next = step(
            &start,
            &Gesture::Extend { id: "c".into() },
            &shown,
            Some(&all),
        );
        assert_eq!(next, Selection::only("c"));
    }

    #[test]
    fn counting_reports_how_many_not_just_whether() {
        let selection = Selection {
            ids: ids(&["a", "b", "c"]),
            anchor: None,
            focus: None,
        };
        assert_eq!(selection.count(), 3);
    }
}
