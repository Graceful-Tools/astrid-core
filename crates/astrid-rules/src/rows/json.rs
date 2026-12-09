//! A row on the wire.
//!
//! Hand-written rather than derived so the field names are chosen for the shell that reads them
//! and cannot drift when a Rust field is renamed for Rust reasons.
//!
//! This lived in `astrid-core/src/app/dispatch/row_json.rs` until task `c2109ff8`. The shape of a
//! row is a cross-client contract — astrid-windows, astrid-ios and the VS Code extension all
//! decode these keys — and it was in the one crate that cannot be built to wasm, so the stateless
//! door could not have answered with a row even once the pipeline reached it. Both doors now
//! serialise through here, which is also what makes "`rowsForList`'s output is unchanged" a
//! property of the code rather than of a careful copy.

use super::{assemble::Assembled, DueLabel, LeadingAction, LeadingControl, TaskRow};
use crate::model::User;

/// The whole answer a list asks for: the window, the counts, and what the shell may do with them.
///
/// `idsOnly` answers the first four keys and no rows — the caller already holds the tasks, so
/// ids are enough to order them.
pub fn answer(assembled: &Assembled, ids_only: bool) -> serde_json::Value {
    if ids_only {
        return serde_json::json!({
            "total": assembled.total,
            "offset": assembled.offset,
            "matched": assembled.matched,
            "ids": assembled.ids,
            "sortBy": assembled.sort_by,
            "isFiltered": assembled.is_filtered,
        });
    }
    serde_json::json!({
        // The total is what a virtualised list needs to size its scrollbar, and it is the count
        // AFTER filtering — the number of rows there are to scroll through, not the number of
        // tasks in the account.
        "total": assembled.total,
        "offset": assembled.offset,
        // How many tasks the filters kept, subtasks included — the sidebar's number.
        "matched": assembled.matched,
        "rows": rows(&assembled.rows),
        // How the rows were sorted, so the shell knows whether a drag may rearrange them
        // (task 7883f710): only an order made by hand survives a refresh.
        "sortBy": assembled.sort_by,
        // Whether the view narrows the list, as `filterOptions` says (ADEV-738).
        "isFiltered": assembled.is_filtered,
        // Whether the quick-add bar is offered here (iOS ListPermissions.canAddTasks, AATD-37).
        "canAddTasks": assembled.can_add_tasks,
    })
}

/// Rows on the wire.
pub fn rows(rows: &[TaskRow]) -> Vec<serde_json::Value> {
    rows.iter()
        .map(|row| {
            serde_json::json!({
                "id": row.id,
                "title": row.title,
                "identifier": row.identifier,
                "showsIdentifier": row.shows_identifier,
                "offersCopyIdentifier": row.offers_copy_identifier,
                "completed": row.completed,
                // `2026-11-19`, the day a finished task was finished; null while open.
                "completedOn": row.completed_on.map(crate::model::date::format_day),
                "priority": row.priority.as_i64(),
                "due": due(&row.due),
                "dueAt": row.due_at.map(|at| serde_json::json!({
                    "date": crate::model::date::format_day(at.date()),
                    "time": clock_time(at.time()),
                })),
                "isOverdue": row.is_overdue,
                "leading": leading_for(&row.leading, row.assignee.as_ref()),
                "action": match row.action {
                    LeadingAction::Complete => "complete",
                    LeadingAction::OpenPicker => "openPicker",
                    LeadingAction::Copy => "copy",
                },
                // What that picker has in it, when `action` is `openPicker` (task 3c0dfb73).
                "pickerShowsProjectState": row.picker_shows_project_state,
                "completionNeedsConfirmation": row.completion_needs_confirmation,
                "depth": row.depth,
                "isPending": row.is_pending,
                "isPrivate": row.is_private,
                "isRepeating": row.is_repeating,
                "hasDescription": row.has_description,
                "commentCount": row.comment_count,
                "attachmentCount": row.attachment_count,
                "subtaskCount": row.subtask_count,
                "listChips": chips(&row.list_chips),
                "assignee": row.assignee,
                "statusRole": row.status_role,
                "isCanceled": row.is_canceled,
                "syncMark": row.sync_mark,
                "remote": row.remote_chip.as_ref().map(|(label, url)| serde_json::json!({ "label": label, "url": url })),
                // Always present; null when there is nothing to draw (ADEV-513). The client owns
                // the words; the age is the core's (`ageLabel`, ADEV-675), null with no time.
                "attention": row.attention.as_ref().map(|attention| serde_json::json!({
                    "reason": attention.reason,
                    "at": attention.at.map(crate::model::date::format),
                    "ageLabel": row.attention_age,
                })),
                // Always present; null unless the task is Doing with an agent on it (ADEV-677).
                // The client owns the words; the age is the core's, null with no time.
                "working": row.working.as_ref().map(|working| serde_json::json!({
                    "agentName": working.agent_name,
                    "device": working.device,
                    "session": working.session,
                    "sessionUrl": working.session_url,
                    "ageLabel": working.age,
                    "live": working.live,
                    "commentId": working.comment_id,
                })),
            })
        })
        .collect()
}

/// List chips on the wire.
pub fn chips(chips: &[super::ListChip]) -> Vec<serde_json::Value> {
    chips
        .iter()
        .map(|chip| {
            serde_json::json!({
                "id": chip.id, "name": chip.name, "color": chip.color, "isLabel": chip.is_label,
                "glyph": chip.glyph.as_str()
            })
        })
        .collect()
}

/// A due label as a key plus its parts. The shell owns the words; see [`super`].
pub fn due(due: &DueLabel) -> serde_json::Value {
    match due {
        DueLabel::None => serde_json::json!({ "key": "none" }),
        DueLabel::Yesterday => serde_json::json!({ "key": "yesterday" }),
        DueLabel::Today => serde_json::json!({ "key": "today" }),
        DueLabel::Tomorrow => serde_json::json!({ "key": "tomorrow" }),
        DueLabel::On { day, time } => serde_json::json!({
            "key": "on",
            "date": crate::model::date::format_day(*day),
            "time": time.map(clock_time),
        }),
    }
}

/// `09:05`: a time of day to the minute, the way a due label carries it.
fn clock_time(time: jiff::civil::Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

pub fn leading(leading: &LeadingControl) -> serde_json::Value {
    leading_for(leading, None)
}

/// The leading control, with the initials an avatar draws while its photo is missing (design
/// register DS38; Windows task `5375ed43`).
///
/// `assignee` is whoever the caller already resolved for the task; when it is somebody else, or
/// nobody, the avatar still carries [`User::initials`]' fallback for an id we hold nothing for,
/// so no shell has to invent its own rule for the letters.
pub fn leading_for(leading: &LeadingControl, assignee: Option<&User>) -> serde_json::Value {
    match leading {
        LeadingControl::Checkbox => serde_json::json!({ "kind": "checkbox" }),
        LeadingControl::Unassigned => serde_json::json!({ "kind": "unassigned" }),
        LeadingControl::Copy => serde_json::json!({ "kind": "copy" }),
        LeadingControl::Avatar(id) => {
            serde_json::json!({ "kind": "avatar", "userId": id, "initials": initials_for(id, assignee) })
        }
    }
}

/// A person's initials (DS38): from the record we hold for `id`, or the neutral fallback when the
/// record we were handed is somebody else's or missing.
pub fn initials_for(id: &str, known: Option<&User>) -> String {
    match known.filter(|user| user.id == id) {
        Some(user) => user.initials(),
        None => User::new(id).initials(),
    }
}
