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
//! **Who gave it** is who last assigned it (`assignedBy`), so a task the reader made and an agent
//! handed back counts. The server names no assigner for a task born assigned; its creator gave that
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
    let (giver, given_at) = match &task.assigned_by {
        Some(user) => (Some(user.id.as_str()), task.assigned_at),
        None => (task.effective_creator_id(), task.created_at),
    };
    let (Some(reader), Some(giver)) = (current_user_id, giver) else {
        return false;
    };
    if giver == reader {
        return false;
    }
    list.include_assigned.as_deref() == Some(ALL)
        || given_at.is_some_and(|at| {
            at >= recently_completed::cutoff(list.recently_completed_window.as_ref(), now, offset)
        })
}
