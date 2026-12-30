//! Bulk edit by extending the selection (ADEV-696): one action, every selected task.
//!
//! There is no batch write. [`apply`] plans with the pure rule (`astrid_rules::selection`), then
//! runs the same single-task command each task would have run alone, so each is one journal entry
//! and offline, sync and conflict handling are the ones a single edit already has.

use super::*;
use crate::app::command::SelectionAction;

/// What one selected task needs to be planned: whether it is here, whether the person may edit
/// it, and whether it already holds a Waiting condition.
///
/// `projects` are the cached ones: a project's people edit its lists' tasks with no seat of their
/// own on the list (ADEV-1507).
fn target(
    app: &App,
    me: Option<&str>,
    projects: &[crate::model::Project],
    id: &str,
) -> astrid_rules::selection::Target {
    let task = app
        .store
        .resolve_id(id)
        .and_then(|id| app.store.task(&id))
        .ok()
        .flatten();
    let Some(task) = task else {
        return astrid_rules::selection::Target {
            id: id.to_string(),
            can_edit: true,
            found: false,
            has_wait_condition: false,
        };
    };
    // A list the cache does not hold reads as editable: the server refuses what it must, and a
    // person is never refused here on the strength of something this cache cannot see.
    let list_ids = task.list_ids.clone().unwrap_or_default();
    let can_edit = me.is_none_or(|me| {
        list_ids.is_empty()
            || list_ids
                .iter()
                .any(|list_id| match app.store.list(list_id).ok().flatten() {
                    Some(list) => app.context.lists().can_edit_task(
                        me,
                        task.effective_creator_id(),
                        &list,
                        projects,
                    ),
                    None => true,
                })
    });
    let has_wait_condition = astrid_rules::waiting::has_wait_condition(
        task.due_date_time,
        &board::cached_blockers(app, &task),
        app.clock.now(),
    );
    astrid_rules::selection::Target {
        id: id.to_string(),
        can_edit,
        found: true,
        has_wait_condition,
    }
}

/// The pure rule's name for an action.
fn rule_action(action: &SelectionAction) -> astrid_rules::selection::Action {
    use astrid_rules::selection::Action;
    match action {
        SelectionAction::Complete => Action::Complete,
        SelectionAction::Reopen => Action::Reopen,
        SelectionAction::SetPriority { .. } => Action::SetPriority,
        SelectionAction::SetDueDate { .. } => Action::SetDueDate,
        SelectionAction::SetAssignee { .. } => Action::SetAssignee,
        SelectionAction::AddToList { .. } => Action::AddToList,
        SelectionAction::RemoveFromList { .. } => Action::RemoveFromList,
        SelectionAction::MoveToColumn { wait, waiting, .. } => Action::MoveToColumn {
            waiting: *waiting,
            names_condition: wait.names_a_condition(),
        },
        SelectionAction::Close { .. } => Action::Close,
        SelectionAction::Delete => Action::Delete,
    }
}

/// The single-task command `action` is, for one task.
fn single(task_id: &str, action: &SelectionAction) -> Command {
    let task_id = task_id.to_string();
    match action {
        SelectionAction::Complete | SelectionAction::Reopen => Command::CompleteTask {
            task_id,
            completed: matches!(action, SelectionAction::Complete),
            task: None,
            timer_duration: None,
            last_timer_value: None,
            completed_at: None,
            source: None,
        },
        SelectionAction::SetPriority { priority } => Command::UpdateTask {
            task_id,
            changes: serde_json::json!({ "priority": priority }),
        },
        SelectionAction::SetDueDate {
            due_date_time,
            is_all_day,
        } => {
            let mut changes = serde_json::json!({ "dueDateTime": due_date_time });
            if let Some(all_day) = is_all_day {
                changes["isAllDay"] = serde_json::json!(all_day);
            }
            Command::UpdateTask { task_id, changes }
        }
        SelectionAction::SetAssignee { assignee_id } => Command::UpdateTask {
            task_id,
            changes: serde_json::json!({ "assigneeId": assignee_id }),
        },
        SelectionAction::AddToList { list_id } => Command::AddTaskToList {
            task_id,
            list_id: list_id.clone(),
        },
        SelectionAction::RemoveFromList { list_id } => Command::RemoveTaskFromList {
            task_id,
            list_id: list_id.clone(),
        },
        SelectionAction::MoveToColumn {
            column_id, wait, ..
        } => Command::SetTaskStatus {
            task_id,
            column_id: column_id.clone(),
            wait: wait.clone(),
        },
        SelectionAction::Close { closed_reason } => Command::SetClosedReason {
            task_id,
            closed_reason: closed_reason.clone(),
        },
        SelectionAction::Delete => Command::DeleteTask { task_id },
    }
}

/// [`Command::ApplySelection`]. A write that fails — a refusal the cache could not foresee — is
/// reported against its task and never stops the others.
pub(super) async fn apply(app: &App, task_ids: Vec<String>, action: SelectionAction) -> Response {
    let me = app.context.account().current_user_id().ok().flatten();
    let projects = app.store.projects().unwrap_or_default();
    let targets: Vec<_> = task_ids
        .iter()
        .map(|id| target(app, me.as_deref(), &projects, id))
        .collect();
    let plan = astrid_rules::selection::plan(&rule_action(&action), &targets);
    let mut applied = Vec::new();
    let mut failed = Vec::new();
    for id in &plan.applied {
        let response = Box::pin(super::run(app, single(id, &action))).await;
        match response.error {
            None => applied.push(id.clone()),
            Some(error) => failed.push(serde_json::json!({ "id": id, "error": error })),
        }
    }
    Response::ok(serde_json::json!({
        "applied": applied,
        "skipped": plan.skipped,
        "failed": failed,
        "notice": plan.notice,
    }))
}
