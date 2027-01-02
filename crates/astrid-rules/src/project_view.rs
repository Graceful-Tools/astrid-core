//! The project view (ADEV-709, spec `astrid-web docs/specs/PROJECT_VIEW.md`): a project opens like
//! a list whose tasks are the tasks of its lists.
//!
//! Two controls every list has — list or board, and the sort — give three arrangements; a new
//! `list` sort adds the grouped one (lanes on a wide board, sections elsewhere):
//!
//! * list view: one long list;
//! * board view: one board for the project, on the project's columns;
//! * either, sorted by **List**: one group per list, in the order [`board_rows::resolve`] gives.
//!
//! Nothing is stored as a list, and no order is stored on the project: a group's manual order is
//! its list's ([`reorder`]), and the flat board only changes status ([`drop_on_column`]).
//!
//! **Which lists** is `board_rows::resolve` (the person's saved lists, else the project's own).
//! **Which list a task is "in"** for a chip is every list it is in that the viewer can see — `lists`
//! is what they can see, so a list outside it is never named — the project's lists first, in the
//! project's order, then the others in the task's order.
//! **A project with one list** yields no groups and no chip for that list.

use jiff::tz::Offset;
use jiff::Timestamp;
use serde::Serialize;

use crate::board::{self, BoardColumn};
use crate::board_cards::{self, BoardList};
use crate::board_rows;
use crate::model::{Task, TaskList};

/// The sort that groups by list.
pub const LIST_SORT: &str = "list";

/// What the shell asks for. `view` carries the person's saved sort and filters for the project,
/// under the names a list has them (`sortBy`, `filterPriority`, …).
pub struct Request<'a> {
    pub project_id: &'a str,
    pub saved_list_ids: Option<&'a [String]>,
    pub lists: &'a [TaskList],
    pub tasks: &'a [Task],
    pub view: &'a TaskList,
    /// The saved mode: `"list"` or `"board"`; `None` for nothing saved.
    pub view_mode: Option<&'a str>,
    pub default_list_id: Option<&'a str>,
    pub columns: &'a [BoardColumn],
    pub current_user_id: Option<&'a str>,
    /// A wide screen (web, Mac) or a phone: the defaults differ.
    pub wide: bool,
    /// The period the board's Done header names (ADEV-1097); it decides Done in place of the
    /// window. `None` leaves each list's own window.
    pub done_since: Option<board_cards::DoneSince>,
    pub now: Timestamp,
    pub offset: Offset,
}

/// One column of one group, in [`board::BoardColumn`]'s shape plus its cards.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnCards {
    #[serde(flatten)]
    pub column: BoardColumn,
    pub task_ids: Vec<String>,
}

/// A lane or section: a list's tasks. `list_id` is `None` for the one group of a flat view.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub list_id: Option<String>,
    /// The group's tasks in list view order.
    pub task_ids: Vec<String>,
    /// The group's cards on the project's columns, in board order.
    pub columns: Vec<ColumnCards>,
    /// For each task, the list ids to draw as chips. A group drops its own list's chip.
    pub chips: std::collections::BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    /// `"list"` or `"board"`: what is saved, else the screen's default.
    pub view_mode: String,
    /// The sort in force: what is saved, else `list` on a wide screen and `null` (automatic) on a
    /// phone.
    pub sort_by: Option<String>,
    /// Whether the groups are lists. False for a flat view, which has one group with no list.
    pub grouped: bool,
    pub groups: Vec<Group>,
    /// The list a task added with no group and no single-list filter goes to.
    pub default_list_id: Option<String>,
}

/// The mode to open in when none is saved: board on a wide screen, as web and Mac look now, list
/// on a phone.
pub fn default_view_mode(wide: bool) -> &'static str {
    if wide {
        "board"
    } else {
        "list"
    }
}

/// The mode a project opens in: the saved one, else the screen's default. A saved mode this build
/// does not know is no saved mode. [`crate::list_opening`] asks it too, so the view a project is
/// said to open in is the one drawn.
pub fn view_mode(saved: Option<&str>, wide: bool) -> &'static str {
    match saved {
        Some("list") => "list",
        Some("board") => "board",
        _ => default_view_mode(wide),
    }
}

/// The sort to open with when none is saved.
pub fn default_sort(wide: bool) -> Option<&'static str> {
    wide.then_some(LIST_SORT)
}

/// The person's default list for the project: the one they chose while it is still among `rows`,
/// else the first (spec rule 7).
pub fn default_list_id<'a>(chosen: Option<&str>, rows: &'a [&TaskList]) -> Option<&'a str> {
    chosen
        .and_then(|id| rows.iter().find(|list| list.id == id))
        .or_else(|| rows.first())
        .map(|list| list.id.as_str())
}

/// The list a new task goes to: the group it was added in; else the one list the view is filtered
/// to (`list:<id>`), if it is exactly one of the project's; else the default list.
pub fn new_task_list_id<'a>(
    group_list_id: Option<&'a str>,
    filter_in_lists: Option<&'a str>,
    rows: &'a [&TaskList],
    chosen_default: Option<&str>,
) -> Option<&'a str> {
    if let Some(id) = group_list_id {
        return Some(id);
    }
    if let Some(id) = filter_in_lists
        .and_then(|filter| filter.strip_prefix("list:"))
        .filter(|id| rows.iter().any(|list| list.id == *id))
    {
        return Some(id);
    }
    default_list_id(chosen_default, rows)
}

/// The project's quick add (ADEV-927 on iOS, ADEV-930 in core): where a new task goes, and the List
/// row the composer's List / Who / Priority sheet offers. Every client's composer — the list view's
/// and each flat-board column's — draws the same row from this answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTask {
    /// The list the new task joins.
    pub list_id: Option<String>,
    /// The lists the List row offers: the project's rows, in their order, that hold tasks.
    pub choices: Vec<String>,
    /// Whether the List row is drawn: not in a group (the group is the list) and not for one list,
    /// which is no choice.
    pub offers_picker: bool,
}

/// [`new_task_list_id`], with the person's pick from the quick-add List row (`picked_list_id`): it
/// wins over the filter and the default while it is still one of the choices, never over a group.
pub fn new_task(
    group_list_id: Option<&str>,
    picked_list_id: Option<&str>,
    filter_in_lists: Option<&str>,
    rows: &[&TaskList],
    chosen_default: Option<&str>,
) -> NewTask {
    let choices: Vec<String> = rows
        .iter()
        .filter(|list| list.is_domain_list())
        .map(|list| list.id.clone())
        .collect();
    let picked = picked_list_id
        .filter(|id| group_list_id.is_none() && choices.iter().any(|choice| choice == id));
    let list_id = picked
        .or_else(|| new_task_list_id(group_list_id, filter_in_lists, rows, chosen_default))
        .map(str::to_owned);
    NewTask {
        offers_picker: group_list_id.is_none() && choices.len() > 1,
        list_id,
        choices,
    }
}

/// Every list `task` is in that the viewer can see (`lists`), the project's rows first in their
/// order, then the rest in the task's own order; `hide` is a group's own list.
pub fn chips(
    task: &Task,
    rows: &[&TaskList],
    lists: &[TaskList],
    hide: Option<&str>,
) -> Vec<String> {
    let in_task = task.effective_list_ids();
    let visible = |id: &str| {
        lists
            .iter()
            .any(|list| list.id == id && list.is_domain_list())
    };
    let mut ordered: Vec<String> = rows
        .iter()
        .filter(|row| in_task.contains(&row.id))
        .map(|row| row.id.clone())
        .collect();
    for id in &in_task {
        if visible(id) && !ordered.contains(id) {
            ordered.push(id.clone());
        }
    }
    ordered.retain(|id| Some(id.as_str()) != hide);
    ordered
}

/// The top-level tasks of `rows`, each once, in store order.
fn contents<'a>(tasks: &'a [Task], rows: &[&TaskList]) -> Vec<&'a Task> {
    let mut held: Vec<&Task> = tasks
        .iter()
        .filter(|task| task.parent_task_id.is_none())
        .filter(|task| {
            let ids = task.effective_list_ids();
            rows.iter().any(|row| ids.contains(&row.id))
        })
        .collect();
    held.sort_by(|a, b| crate::filters::display_order(a, b));
    held
}

fn columns_of(
    cards: &[&Task],
    columns: &[BoardColumn],
    arrangement: BoardList<'_>,
    now: Timestamp,
    offset: Offset,
) -> Vec<ColumnCards> {
    columns
        .iter()
        .map(|column| ColumnCards {
            task_ids: board_cards::column_cards(cards, column, columns, arrangement, now, offset)
                .into_iter()
                .map(|task| task.id.clone())
                .collect(),
            column: column.clone(),
        })
        .collect()
}

/// A list's tasks in list view: the view's filters keep them, its manual order arranges them.
fn section_ids(cards: &[&Task], row: &TaskList, request: &Request<'_>) -> Vec<String> {
    let mut kept: Vec<&Task> = cards
        .iter()
        .copied()
        .filter(|task| task.effective_list_ids().contains(&row.id))
        .filter(|task| {
            crate::filters::keeps(
                task,
                request.view,
                request.current_user_id,
                request.now,
                request.offset,
            )
        })
        .collect();
    if let Some(order) = row.manual_sort_order.as_deref().filter(|o| !o.is_empty()) {
        crate::filters::sort_by_setting(&mut kept, Some("manual"), Some(order));
    }
    kept.into_iter().map(|task| task.id.clone()).collect()
}

/// The project view, whole.
pub fn build(request: &Request<'_>) -> ProjectView {
    let rows = board_rows::resolve(request.saved_list_ids, request.project_id, request.lists);
    let cards = contents(request.tasks, &rows);
    let view_mode = view_mode(request.view_mode, request.wide).to_string();
    let sort_by = match request.view.sort_by.as_deref() {
        Some(sort) => Some(sort.to_string()),
        None => default_sort(request.wide).map(str::to_string),
    };
    let grouped = sort_by.as_deref() == Some(LIST_SORT) && rows.len() > 1;
    let sole = (rows.len() == 1).then(|| rows[0].id.as_str());
    // The view the boards follow, its sort the one in force: a wide screen with none saved is
    // grouped by list. Ungrouped, `list` has no order to give, so the board falls back to automatic
    // as the flat list below does (ADEV-1810).
    let board_view = TaskList {
        sort_by: sort_by
            .clone()
            .filter(|sort| grouped || sort.as_str() != LIST_SORT),
        ..request.view.clone()
    };

    let groups = if grouped {
        rows.iter()
            .map(|row| {
                let own: Vec<&Task> = cards
                    .iter()
                    .copied()
                    .filter(|task| task.effective_list_ids().contains(&row.id))
                    .collect();
                // The row list's manual order arranges its cards, as the lane board does today.
                let arrangement = BoardList::of(Some(row))
                    .with_view(Some(&board_view), request.current_user_id)
                    .with_done_since(request.done_since);
                let task_ids = section_ids(&cards, row, request);
                Group {
                    list_id: Some(row.id.clone()),
                    columns: columns_of(
                        &own,
                        request.columns,
                        arrangement,
                        request.now,
                        request.offset,
                    ),
                    chips: own
                        .iter()
                        .filter(|task| task_ids.contains(&task.id))
                        .map(|task| {
                            (
                                task.id.clone(),
                                chips(task, &rows, request.lists, Some(&row.id)),
                            )
                        })
                        .collect(),
                    task_ids,
                }
            })
            .collect()
    } else {
        let arrangement = BoardList::of(None)
            .with_view(Some(&board_view), request.current_user_id)
            .with_done_since(request.done_since);
        let mut kept: Vec<&Task> = cards
            .iter()
            .copied()
            .filter(|task| {
                crate::filters::keeps(
                    task,
                    request.view,
                    request.current_user_id,
                    request.now,
                    request.offset,
                )
            })
            .collect();
        // `list` has no order of its own to give a flat list: it falls back to automatic.
        crate::filters::sort_by_setting(&mut kept, sort_by.as_deref(), None);
        vec![Group {
            list_id: None,
            columns: columns_of(
                &cards,
                request.columns,
                arrangement,
                request.now,
                request.offset,
            ),
            chips: kept
                .iter()
                .map(|task| (task.id.clone(), chips(task, &rows, request.lists, sole)))
                .collect(),
            task_ids: kept.iter().map(|task| task.id.clone()).collect(),
        }]
    };
    ProjectView {
        view_mode,
        sort_by,
        grouped,
        groups,
        default_list_id: default_list_id(request.default_list_id, &rows).map(str::to_string),
    }
}

/// What a drop writes (spec rule 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drop {
    pub column_move: Option<board::ColumnMove>,
    /// The group list's new manual order; absent in the flat board, which stores none.
    pub manual_order: Option<Vec<String>>,
}

/// Reorder inside a group: the move and the group list's new manual order.
#[allow(clippy::too_many_arguments)]
pub fn reorder(
    task: &Task,
    target: &BoardColumn,
    index: usize,
    columns: &[BoardColumn],
    group: &TaskList,
    tasks: &[Task],
    lists: &[TaskList],
    now: Timestamp,
    offset: Offset,
) -> Drop {
    let cards = board_rows::row_cards(tasks, &group.id);
    let done = board_cards::reorder(
        task,
        target,
        index,
        columns,
        &cards,
        lists,
        BoardList::of(Some(group)),
        now,
        offset,
    );
    Drop {
        column_move: Some(done.column_move),
        manual_order: Some(done.manual_order),
    }
}

/// A drop in the flat board: another column changes status, the same column writes nothing.
pub fn drop_on_column(
    task: &Task,
    target: &BoardColumn,
    columns: &[BoardColumn],
    lists: &[TaskList],
) -> Drop {
    if board::column_for(task, columns) == target.id {
        return Drop {
            column_move: None,
            manual_order: None,
        };
    }
    Drop {
        column_move: Some(board::resolve_move(task, target, lists)),
        manual_order: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(value: serde_json::Value) -> TaskList {
        serde_json::from_value(value).expect("a list")
    }

    fn task(value: serde_json::Value) -> Task {
        serde_json::from_value(value).expect("a task")
    }

    fn lists() -> Vec<TaskList> {
        vec![
            list(
                json!({ "id": "web", "name": "Web", "projectId": "p1", "createdAt": "2026-01-01T00:00:00.000Z" }),
            ),
            list(
                json!({ "id": "ios", "name": "iOS", "projectId": "p1", "createdAt": "2026-02-01T00:00:00.000Z" }),
            ),
            list(json!({ "id": "home", "name": "Home" })),
        ]
    }

    fn tasks() -> Vec<Task> {
        vec![
            task(json!({ "id": "a", "listIds": ["web"] })),
            task(json!({ "id": "b", "listIds": ["ios", "web", "home", "secret"] })),
            task(json!({ "id": "c", "listIds": ["ios"] })),
            task(json!({ "id": "elsewhere", "listIds": ["home"] })),
        ]
    }

    fn request<'a>(
        lists: &'a [TaskList],
        tasks: &'a [Task],
        view: &'a TaskList,
        columns: &'a [BoardColumn],
        wide: bool,
    ) -> Request<'a> {
        Request {
            project_id: "p1",
            saved_list_ids: None,
            lists,
            tasks,
            view,
            view_mode: None,
            default_list_id: None,
            columns,
            current_user_id: None,
            wide,
            done_since: None,
            now: "2026-12-09T12:00:00Z".parse().unwrap(),
            offset: Offset::UTC,
        }
    }

    /// ADEV-709: sorted by List, the project's board is the lane board `board_rows` draws.
    #[test]
    fn sorted_by_list_the_board_equals_the_lane_board_adev_709() {
        let (lists, tasks) = (lists(), tasks());
        let columns = board::columns(None);
        let view = list(json!({ "id": "view", "name": "view" }));
        let answer = build(&request(&lists, &tasks, &view, &columns, true));
        assert!(answer.grouped);
        for group in &answer.groups {
            let id = group.list_id.as_deref().unwrap();
            let row = lists.iter().find(|list| list.id == id);
            let lane = board_rows::row_columns(
                row,
                id,
                &tasks,
                &columns,
                request(&lists, &tasks, &view, &columns, true).now,
                Offset::UTC,
            );
            let lane: Vec<Vec<&str>> = lane
                .iter()
                .map(|held| held.iter().map(|task| task.id.as_str()).collect())
                .collect();
            let drawn: Vec<Vec<&str>> = group
                .columns
                .iter()
                .map(|column| column.task_ids.iter().map(String::as_str).collect())
                .collect();
            assert_eq!(drawn, lane, "{id}");
        }
    }

    /// ADEV-709: a task in a list the viewer cannot see shows no chip for it; the project's lists
    /// come first.
    #[test]
    fn an_unseen_list_is_never_a_chip_adev_709() {
        let (lists, tasks) = (lists(), tasks());
        let rows = board_rows::resolve(None, "p1", &lists);
        assert_eq!(
            chips(&tasks[1], &rows, &lists, None),
            ["web", "ios", "home"]
        );
        assert_eq!(
            chips(&tasks[1], &rows, &lists, Some("web")),
            ["ios", "home"]
        );
    }

    /// ADEV-709: a task in two lists is one task in the flat view and in both groups.
    #[test]
    fn a_task_in_two_lists_is_once_flat_and_in_both_groups_adev_709() {
        let (lists, tasks) = (lists(), tasks());
        let columns = board::columns(None);
        let view = list(json!({ "id": "view", "name": "view" }));
        let grouped = build(&request(&lists, &tasks, &view, &columns, true));
        let ids: Vec<Vec<&str>> = grouped
            .groups
            .iter()
            .map(|g| g.task_ids.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(ids, [vec!["a", "b"], vec!["b", "c"]]);
        let flat = build(&request(&lists, &tasks, &view, &columns, false));
        assert!(!flat.grouped);
        assert_eq!(flat.groups.len(), 1);
        assert_eq!(
            flat.groups[0]
                .task_ids
                .iter()
                .filter(|id| *id == "b")
                .count(),
            1
        );
        assert_eq!((flat.view_mode.as_str(), flat.sort_by), ("list", None));
    }

    /// ADEV-709: a project with one list yields no groups and no chip for that list.
    #[test]
    fn a_one_list_project_is_that_list_adev_709() {
        let lists = vec![list(
            json!({ "id": "web", "name": "Web", "projectId": "p1" }),
        )];
        let tasks = vec![task(json!({ "id": "a", "listIds": ["web"] }))];
        let columns = board::columns(None);
        let view = list(json!({ "id": "view", "name": "view" }));
        let answer = build(&request(&lists, &tasks, &view, &columns, true));
        assert!(!answer.grouped);
        assert_eq!(answer.groups[0].list_id, None);
        assert!(answer.groups[0].chips["a"].is_empty());
    }

    /// ADEV-709: where a new task goes, in order of rule 7.
    #[test]
    fn a_new_task_goes_to_group_then_filter_then_default_adev_709() {
        let lists = lists();
        let rows = board_rows::resolve(None, "p1", &lists);
        assert_eq!(
            new_task_list_id(Some("ios"), None, &rows, None),
            Some("ios")
        );
        assert_eq!(
            new_task_list_id(None, Some("list:ios"), &rows, None),
            Some("ios")
        );
        assert_eq!(
            new_task_list_id(None, Some("list:home"), &rows, None),
            Some("web")
        );
        assert_eq!(
            new_task_list_id(None, None, &rows, Some("ios")),
            Some("ios")
        );
        // A chosen default no longer among the lists falls back to the first.
        assert_eq!(
            new_task_list_id(None, None, &rows, Some("gone")),
            Some("web")
        );
    }

    /// ADEV-930: the quick-add List row offers the project's lists; a pick wins over the filter
    /// and the default, never over a group, and a pick no longer among them falls back.
    #[test]
    fn the_quick_add_list_row_offers_the_rows_and_a_pick_wins_adev_930() {
        let lists = lists();
        let rows = board_rows::resolve(None, "p1", &lists);
        let picked = new_task(None, Some("ios"), Some("list:web"), &rows, Some("web"));
        assert_eq!(picked.list_id.as_deref(), Some("ios"));
        assert_eq!(picked.choices, vec!["web".to_string(), "ios".to_string()]);
        assert!(picked.offers_picker);
        let in_group = new_task(Some("web"), Some("ios"), None, &rows, None);
        assert_eq!(in_group.list_id.as_deref(), Some("web"));
        assert!(!in_group.offers_picker);
        let gone = new_task(None, Some("home"), None, &rows, Some("ios"));
        assert_eq!(gone.list_id.as_deref(), Some("ios"));
        let one = [rows[0]];
        assert!(!new_task(None, None, None, &one, None).offers_picker);
    }

    /// ADEV-709: a drop in the flat board changes status; within a column it writes nothing.
    #[test]
    fn the_flat_board_has_no_order_to_write_adev_709() {
        let lists = lists();
        let columns = board::columns(None);
        let t = task(json!({ "id": "a", "listIds": ["web"], "statusRole": "doing" }));
        let doing = columns.iter().find(|c| c.id == "doing").unwrap();
        let ready = columns.iter().find(|c| c.id == "ready").unwrap();
        assert_eq!(
            drop_on_column(&t, doing, &columns, &lists).column_move,
            None
        );
        let moved = drop_on_column(&t, ready, &columns, &lists);
        assert_eq!(
            moved.column_move.unwrap().status_role.as_deref(),
            Some("ready")
        );
        assert_eq!(moved.manual_order, None);
    }

    /// ADEV-1810: the flat board's column and the flat list are in one order, with no sort saved
    /// too. Sorted by List, saved or by default, a lane still follows its list's manual order.
    #[test]
    fn a_projects_board_and_list_are_in_one_order_adev_1810() {
        let mut lists = lists();
        lists[0].manual_sort_order = Some(vec!["low".into()]);
        let tasks = vec![
            task(json!({ "id": "low", "priority": 1, "listIds": ["web"],
                          "createdAt": "2026-12-01T00:00:00Z" })),
            task(json!({ "id": "due", "priority": 1, "listIds": ["web"],
                         "createdAt": "2026-12-02T00:00:00Z",
                         "dueDateTime": "2026-12-20T00:00:00Z" })),
            task(json!({ "id": "high", "priority": 3, "listIds": ["web"],
                          "createdAt": "2026-12-03T00:00:00Z" })),
        ];
        let columns = board::columns(None);
        let inbox = |group: &Group| {
            group
                .columns
                .iter()
                .find(|held| held.column.id == board::VIRTUAL_INBOX_COLUMN_ID)
                .expect("an inbox")
                .task_ids
                .clone()
        };
        let unset = list(json!({ "id": "view", "name": "view" }));
        let by_list = list(json!({ "id": "view", "name": "view", "sortBy": "list" }));

        let phone = build(&request(&lists, &tasks, &unset, &columns, false));
        assert_eq!(phone.groups[0].task_ids, ["high", "due", "low"]);
        assert_eq!(inbox(&phone.groups[0]), phone.groups[0].task_ids);

        for view in [&unset, &by_list] {
            let wide = build(&request(&lists, &tasks, view, &columns, true));
            assert!(wide.grouped);
            assert_eq!(wide.groups[0].task_ids, ["low", "high", "due"]);
            assert_eq!(inbox(&wide.groups[0]), wide.groups[0].task_ids);
        }

        // One list is never grouped: the List sort falls back to automatic in both.
        let sole = build(&request(&lists[..1], &tasks, &by_list, &columns, true));
        assert!(!sole.grouped);
        assert_eq!(sole.groups[0].task_ids, ["high", "due", "low"]);
        assert_eq!(inbox(&sole.groups[0]), sole.groups[0].task_ids);
    }
}
