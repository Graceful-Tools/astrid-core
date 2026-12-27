//! The board status pill on a list row: which board column a task sits in, and the board's own
//! name for it when it renamed the column (AITD-613, ADEV-720, ADEV-765; ADEV-955 moved it here).
//!
//! iOS and the Mac each held this rule in Swift (`TaskBoardStatus`), reading the role and the
//! cached lists and projects. It lives here now, so the two apps ask it rather than copy it. Where
//! this differs from [`crate::board::column_for`], it keeps iOS's behaviour (CLAUDE.md rule 7): a
//! role the task's boards do not name draws no pill, where the board itself would file the card in
//! the Inbox.
//!
//! The answer is `{ kind, name? }`. `kind` is `inbox`, `ready`, `doing`, `waiting`, `done` or
//! `custom`; `name` is present only when a board the task is on renamed that column or the column
//! is one of the board's own. A client says a built-in column in its own words
//! (`board.status.<kind>`); a raw `custom-…` role is never shown.
//!
//! **Where a row draws it** (`view`):
//! - `listIds`: a list or a board view showing those lists. Only when one of them is on a board the
//!   task is also on; My Tasks, search, shared and favourites pass none and draw nothing (ADEV-720).
//! - `projectId`: a project's view. Only when the task is on one of that project's lists (ADEV-765).
//! - neither: the task's status wherever it is, for a surface that always shows it.

use serde::{Deserialize, Serialize};

use crate::board::{custom_states_of, parse_custom_states};
use crate::model::{Project, Task, TaskList};

/// Where the row is drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// The real lists the row is shown in.
    #[serde(default)]
    pub list_ids: Option<Vec<String>>,
    /// The project whose view the row is in.
    #[serde(default)]
    pub project_id: Option<String>,
}

/// What the rule reads.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub task: Box<Task>,
    /// The lists the client holds; a list's `projectId` puts it on a board.
    #[serde(default)]
    pub lists: Vec<TaskList>,
    /// The projects the client holds, for their `customStates`.
    #[serde(default)]
    pub projects: Vec<Project>,
    #[serde(default)]
    pub view: Option<View>,
}

/// Which column the pill names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Inbox,
    Ready,
    Doing,
    Waiting,
    Done,
    Custom,
}

/// The pill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub kind: Kind,
    /// The board's own name for the column; absent for a built-in column it did not rename.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// The task's lists: `lists` then `listIds`, both read, first seen first.
fn membership(task: &Task) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let from_lists = task.lists.iter().flatten().map(|list| list.id.clone());
    let from_ids = task.list_ids.iter().flatten().cloned();
    for id in from_lists.chain(from_ids) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// The boards (project ids) of the lists named by `ids`.
fn boards_of<'a>(ids: &'a [String], lists: &'a [TaskList]) -> Vec<&'a str> {
    lists
        .iter()
        .filter(|list| ids.contains(&list.id))
        .filter_map(|list| list.project_id.as_deref())
        .collect()
}

/// The pill for `task` wherever it is, or `None` when it is on no board or sits in a column no
/// board of its names.
pub fn of(task: &Task, lists: &[TaskList], projects: &[Project]) -> Option<Status> {
    let member = membership(task);
    let boards = boards_of(&member, lists);
    let role = task.status_role.as_deref().unwrap_or_default();
    // A role puts a task on a board even when the client holds none of its lists.
    if role.is_empty() && boards.is_empty() {
        return None;
    }

    let kind = if task.completed {
        Kind::Done
    } else {
        match role {
            "" => Kind::Inbox,
            "ready" => Kind::Ready,
            "doing" => Kind::Doing,
            "waiting" => Kind::Waiting,
            _ => Kind::Custom,
        }
    };
    let lookup = match kind {
        Kind::Custom => Some(role),
        Kind::Ready => Some("ready"),
        Kind::Doing => Some("doing"),
        Kind::Waiting => Some("waiting"),
        Kind::Inbox | Kind::Done => None,
    };
    // The held projects first, in their own order, then the boards known only by a public list
    // (ADEV-1335).
    let held = projects.iter().map(|project| project.id.as_str());
    let unheld = boards
        .iter()
        .copied()
        .filter(|board| !projects.iter().any(|project| project.id == *board));
    let name = lookup.and_then(|lookup| {
        held.filter(|project| boards.contains(project))
            .chain(unheld)
            .find_map(|board| {
                parse_custom_states(custom_states_of(board, projects, lists))
                    .into_iter()
                    .find(|state| state.role == lookup)
                    .map(|state| state.name)
            })
    });
    if kind == Kind::Custom && name.is_none() {
        return None;
    }
    Some(Status { kind, name })
}

/// The pill a row draws in `view` — see the module note.
pub fn in_view(input: &Input) -> Option<Status> {
    let task = input.task.as_ref();
    let view = input.view.clone().unwrap_or_default();
    if let Some(project_id) = view.project_id.as_deref() {
        let member = membership(task);
        if !boards_of(&member, &input.lists).contains(&project_id) {
            return None;
        }
    } else if let Some(viewing) = view.list_ids.as_deref() {
        let viewed = boards_of(viewing, &input.lists);
        let member = membership(task);
        let on = boards_of(&member, &input.lists);
        if !viewed.iter().any(|board| on.contains(board)) {
            return None;
        }
    }
    of(task, &input.lists, &input.projects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn input(value: Value) -> Input {
        let mut base = json!({
            "lists": [
                { "id": "ios", "name": "iOS", "projectId": "p1" },
                { "id": "web", "name": "Web", "projectId": "p2" },
                { "id": "home", "name": "Home" }
            ],
            "projects": [
                { "id": "p1", "name": "Dev", "customStates": [
                    { "role": "ready", "name": "Up next" },
                    { "role": "custom-testing", "name": "Testing" }
                ] },
                { "id": "p2", "name": "Web" }
            ]
        });
        for (key, field) in value.as_object().expect("an object") {
            base[key] = field.clone();
        }
        serde_json::from_value(base).expect("an input")
    }

    fn task(fields: Value) -> Value {
        let mut base = json!({ "id": "t", "title": "t" });
        for (key, field) in fields.as_object().expect("an object") {
            base[key] = field.clone();
        }
        base
    }

    fn status(kind: Kind, name: Option<&str>) -> Option<Status> {
        Some(Status {
            kind,
            name: name.map(str::to_string),
        })
    }

    #[test]
    fn adev955_a_board_task_says_its_column_and_a_plain_one_says_nothing() {
        let on = |fields: Value| in_view(&input(json!({ "task": task(fields) })));
        assert_eq!(on(json!({ "listIds": ["web"] })), status(Kind::Inbox, None));
        assert_eq!(
            on(json!({ "listIds": ["web"], "statusRole": "doing" })),
            status(Kind::Doing, None)
        );
        assert_eq!(
            on(json!({ "listIds": ["web"], "statusRole": "doing", "completed": true })),
            status(Kind::Done, None)
        );
        assert_eq!(on(json!({ "listIds": ["home"] })), None);
        // A role alone puts it on a board, as iOS read it.
        assert_eq!(
            on(json!({ "statusRole": "waiting" })),
            status(Kind::Waiting, None)
        );
    }

    #[test]
    fn adev955_a_renamed_or_custom_column_takes_the_boards_name() {
        let on = |fields: Value| in_view(&input(json!({ "task": task(fields) })));
        assert_eq!(
            on(json!({ "lists": [{ "id": "ios", "name": "iOS" }], "statusRole": "ready" })),
            status(Kind::Ready, Some("Up next"))
        );
        assert_eq!(
            on(json!({ "listIds": ["ios"], "statusRole": "custom-testing" })),
            status(Kind::Custom, Some("Testing"))
        );
        // iOS wins: a role no board of the task names draws nothing, never a raw role.
        assert_eq!(
            on(json!({ "listIds": ["web"], "statusRole": "custom-testing" })),
            None
        );
    }

    #[test]
    fn adev955_a_row_draws_it_only_in_a_view_of_the_tasks_board() {
        let on = |fields: Value, view: Value| {
            in_view(&input(json!({ "task": task(fields), "view": view })))
        };
        let doing = json!({ "listIds": ["ios"], "statusRole": "doing" });
        assert_eq!(
            on(doing.clone(), json!({ "listIds": ["ios"] })),
            status(Kind::Doing, None)
        );
        assert_eq!(on(doing.clone(), json!({ "listIds": ["web"] })), None);
        assert_eq!(on(doing.clone(), json!({ "listIds": ["home"] })), None);
        assert_eq!(on(doing.clone(), json!({ "listIds": [] })), None);
        assert_eq!(
            on(doing.clone(), json!({ "projectId": "p1" })),
            status(Kind::Doing, None)
        );
        assert_eq!(on(doing, json!({ "projectId": "p2" })), None);
    }

    /// ADEV-1335: someone outside the project holds only the public list, which names its columns.
    #[test]
    fn adev1335_a_public_lists_board_states_name_the_pill_without_the_project() {
        let on = |projects: Value| {
            in_view(&input(json!({
                "task": task(json!({ "listIds": ["pub"], "statusRole": "custom-review" })),
                "lists": [{ "id": "pub", "name": "Feedback", "projectId": "p9", "boardStates": [
                    { "role": "custom-review", "name": "Review", "order": 0 }
                ] }],
                "projects": projects
            })))
        };
        assert_eq!(on(json!([])), status(Kind::Custom, Some("Review")));
        // A held project wins, and this one has no such column.
        assert_eq!(on(json!([{ "id": "p9", "name": "Dev" }])), None);
    }
}
