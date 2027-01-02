//! "Assigned to me by others": what My Tasks shows whatever its date filter says (ADEV-1731).
//!
//! Somebody whose My Tasks is set to Today does not see the undated task an agent just handed them.
//! This setting adds those back. It gets past the **date filter only**: completion, priority and the
//! rest still decide, and My Tasks is still only what is assigned to the reader (D25).
//!
//! - `recent`: given to the reader inside the recently-completed window, so the two "recently"s are
//!   one length. My Tasks has no window of its own, which is 24 hours.
//! - `all`: the same with no time limit.
//! - unset, `none`, or a value from a newer build: adds nothing.
//!
//! **Who gave it** is [`Task::giver_id`], as the "Assigned by" filter reads it: who last assigned it
//! (`assignedBy`), so a task the reader made and an agent handed back counts. The server names no assigner for a task born assigned; its creator gave that
//! one, when it was created.

use jiff::tz::Offset;
use jiff::Timestamp;

use super::recently_completed;
use crate::model::{Task, TaskList};

/// The setting's name, in the preferences and on the sheet.
pub const FIELD: &str = "includeAssigned";
/// What an unset one means, and what turning it off writes.
pub const NONE: &str = "none";
pub const RECENT: &str = "recent";
pub const ALL: &str = "all";

/// Whether `list`'s setting can add anything.
pub fn is_on(list: &TaskList) -> bool {
    matches!(list.include_assigned.as_deref(), Some(RECENT | ALL))
}

/// Whether the setting keeps `task` when the date filter would not.
pub(super) fn keeps(
    task: &Task,
    list: &TaskList,
    current_user_id: Option<&str>,
    now: Timestamp,
    offset: Offset,
) -> bool {
    if !is_on(list) {
        return false;
    }
    let (Some(reader), Some(giver)) = (current_user_id, task.giver_id()) else {
        return false;
    };
    // The reader gave it, or took it: nobody put a task the reader took in front of them, whoever
    // made it.
    let assigner = task.assigned_by.as_ref().map(|user| user.id.as_str());
    if giver == reader || assigner == Some(reader) {
        return false;
    }
    let given_at = match assigner {
        Some(_) => task.assigned_at,
        None => task.created_at,
    };
    list.include_assigned.as_deref() == Some(ALL)
        || given_at.is_some_and(|at| {
            at >= recently_completed::cutoff(list.recently_completed_window.as_ref(), now, offset)
        })
}
