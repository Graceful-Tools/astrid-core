//! The board: columns, cards and moving between them.
//!
//! Split out of one dispatch file by domain; the arms in `super::run` call these.

use super::*;

/// Every command about a board, its statuses or its projects, handed here whole by [`super::run`]
/// (task 8a91c5b0).
///
/// Every arm is short on purpose: it names a service call, and the service decides. An arm that
/// grew a rule would be a rule the shell's vocabulary had quietly acquired, in a file nobody
/// would look in for it.
pub(super) async fn run(app: &App, command: Command) -> Response {
    match command {
        Command::Board {
            list_id,
            project_id,
            limit,
            ids_only,
            done_since,
        } => match parse_done_since(done_since.as_deref()) {
            Ok(done_since) => board(
                app,
                list_id.as_deref(),
                project_id.as_deref(),
                limit,
                ids_only,
                done_since,
            ),
            Err(failure) => Response::failed(failure),
        },
        Command::DropBoardCard {
            task_id,
            column_id,
            list_id,
            index,
            wait,
        } => drop_board_card(app, &task_id, &column_id, &list_id, index, &wait).await,
        Command::MoveTaskToColumn {
            task_id,
            column_id,
            list_id,
            wait,
        } => move_task_to_column(app, &task_id, &column_id, &list_id, &wait).await,
        Command::AddBoardCard {
            list_id,
            column_id,
            title,
            priority,
            assignee_id,
            wait,
        } => {
            add_board_card(
                app,
                &list_id,
                &column_id,
                title,
                priority,
                assignee_id,
                &wait,
            )
            .await
        }
        Command::TaskStatusOptions { task_id } => task_status_options(app, &task_id),
        Command::SetTaskStatus {
            task_id,
            column_id,
            wait,
        } => set_task_status(app, &task_id, &column_id, &wait).await,
        Command::AddBoardStatus { list_id, name } => {
            status_outcome(app.context.boards().add_status(&list_id, &name).await)
        }
        Command::RenameBoardStatus {
            list_id,
            role,
            name,
        } => status_outcome(
            app.context
                .boards()
                .rename_status(&list_id, &role, &name)
                .await,
        ),
        Command::ReorderBoardStatus {
            list_id,
            role,
            direction,
        } => {
            let direction = match direction.as_str() {
                "up" => crate::board::ReorderDirection::Up,
                "down" => crate::board::ReorderDirection::Down,
                other => {
                    return Response::failed(Failure::bad_request(format!(
                        "direction must be 'up' or 'down', not '{other}'"
                    )))
                }
            };
            status_outcome(
                app.context
                    .boards()
                    .reorder_status(&list_id, &role, direction)
                    .await,
            )
        }
        Command::RemoveBoardStatus { list_id, role } => {
            status_outcome(app.context.boards().remove_status(&list_id, &role).await)
        }
        Command::Projects => answer(app.store.projects().map_err(Into::into)),
        Command::CreateProject {
            name,
            description,
            color,
            image_url,
        } => answer(
            app.context
                .boards()
                .create_project(
                    &name,
                    description.as_deref(),
                    color.as_deref(),
                    image_url.as_deref(),
                )
                .await,
        ),
        Command::UpdateProject {
            project_id,
            name,
            description,
            color,
            key,
        } => answer(
            app.context
                .boards()
                .update_project(
                    &project_id,
                    name.as_deref(),
                    description.as_deref(),
                    color.as_deref(),
                    key.as_deref(),
                )
                .await,
        ),
        Command::CreateBoardForList { list_id } => {
            answer(app.context.boards().create_board_for_list(&list_id).await)
        }
        Command::DeleteProject { project_id } => {
            answer(app.context.boards().delete_project(&project_id).await)
        }
        Command::ProjectBoardRows { project_id } => {
            match app.context.boards().board_rows(&project_id).await {
                Ok(saved) => board_rows(app, &project_id, &saved),
                Err(error) => Response::failed(error.into()),
            }
        }
        Command::SaveProjectBoardRows {
            project_id,
            list_ids,
            add_list_id,
            remove_list_id,
            view,
        } => {
            save_board_rows(
                app,
                &project_id,
                list_ids,
                add_list_id,
                remove_list_id,
                view,
            )
            .await
        }
        Command::ProjectBoardRow {
            project_id,
            list_id,
            limit,
            ids_only,
            done_since,
        } => match parse_done_since(done_since.as_deref()) {
            Ok(done_since) => board_row(app, &project_id, &list_id, limit, ids_only, done_since),
            Err(failure) => Response::failed(failure),
        },
        Command::ProjectView {
            project_id,
            wide,
            view_mode,
            limit,
            done_since,
        } => match parse_done_since(done_since.as_deref()) {
            Ok(done_since) => project_view(
                app,
                &project_id,
                wide,
                view_mode.as_deref(),
                limit,
                done_since,
            ),
            Err(failure) => Response::failed(failure),
        },
        Command::ProjectViewFilterOptions { project_id, wide } => {
            project_view_filter_options(app, &project_id, wide)
        }
        Command::ProjectViewNewTaskList {
            project_id,
            group_list_id,
            picked_list_id,
        } => project_view_new_task_list(
            app,
            &project_id,
            group_list_id.as_deref(),
            picked_list_id.as_deref(),
        ),
        Command::MoveProjectViewCard {
            project_id,
            task_id,
            column,
            index,
            group_list_id,
            wait,
        } => {
            move_project_view_card(
                app,
                &project_id,
                &task_id,
                &column,
                index,
                group_list_id.as_deref(),
                &wait,
            )
            .await
        }
        // `super::run` is one exhaustive match over every variant and the groups it routes are
        // disjoint, so the compiler has already proved nothing else reaches this arm.
        _ => misrouted("board"),
    }
}

/// How many cards a column carries as rows unless the shell asks for more. The count comes back
/// whole, and an `idsOnly` answer carries every id: a window is a transport choice for a shell
/// that draws the core's rows (Windows), never a limit on what the board holds (D43).
/// A board command's `doneSince`: absent is the list's own window, `"all"` or an RFC 3339 instant
/// a period (ADEV-140), anything else refused rather than guessed at.
fn parse_done_since(value: Option<&str>) -> Result<Option<crate::board_cards::DoneSince>, Failure> {
    match value {
        None => Ok(None),
        Some(value) => crate::board_cards::DoneSince::parse(value)
            .map(Some)
            .ok_or_else(|| {
                Failure::bad_request(format!(
                    "doneSince must be \"all\" or an RFC 3339 instant, not {value:?}"
                ))
            }),
    }
}

pub(super) const BOARD_COLUMN_LIMIT: usize = 50;

/// The tasks a board can draw: the ones in the project's own lists, and no others.
///
/// Read by membership rather than read whole and filtered. `board_cards::cards` keeps exactly the
/// tasks in `board::domain_list_ids`, so this narrows the *fetch* to what the rule was going to
/// keep anyway and changes no answer — but a board in one project no longer costs every task in
/// the account, which it did on every open and on every card moved (task `71ddacb8`).
fn domain_tasks(
    app: &App,
    lists: &[crate::model::TaskList],
    project_id: &str,
) -> Vec<crate::model::Task> {
    let domain: Vec<String> = crate::board::domain_list_ids(lists, project_id)
        .into_iter()
        .map(str::to_string)
        .collect();
    app.store.tasks_in_lists(&domain).unwrap_or_default()
}

/// A board-status write's answer: the state that changed, or the web's own refusal as a bad
/// request (task e5214fba).
///
/// It sat in `lists.rs` until task 8a91c5b0 moved the arms out of the router, which is when it
/// became visible that the only callers are the four board-status arms.
fn status_outcome(outcome: crate::services::Result<crate::services::StatusOutcome>) -> Response {
    match outcome {
        Ok(crate::services::StatusOutcome::Written(state)) => {
            Response::ok(serde_json::json!({ "state": state }))
        }
        Ok(crate::services::StatusOutcome::Refused(refused)) => {
            Response::failed(Failure::bad_request(&refused.message))
        }
        Err(error) => Response::failed(error.into()),
    }
}

/// The board a list belongs to.
///
/// Answers with rows so a card draws like a row: the same due labels, the same leading control,
/// the same converters in the shell. The surface is `BoardCard`, which is what makes the leading
/// control open the assignee picker rather than complete the task — tapping a face on a card is
/// how you reassign it, and completing from a board is the Done column.
///
/// The cards are the ones iOS draws (AITD-461, D43): top-level tasks only, in the order the
/// opened list's view draws them (D76), and Done holding what that list's completion filter and window
/// let through. `ids_only` answers each column's ids instead of rows — every one of them unless
/// `limit` asks for a window, as iOS draws every card; rows come [`BOARD_COLUMN_LIMIT`] at a time.
pub(super) fn board(
    app: &App,
    list_id: Option<&str>,
    project_id: Option<&str>,
    limit: Option<usize>,
    ids_only: bool,
    done_since: Option<crate::board_cards::DoneSince>,
) -> Response {
    let lists = app.store.lists().unwrap_or_default();
    let opened = match list_id {
        Some(id) => match lists.iter().find(|list| list.id == id) {
            Some(list) => Some(list),
            None => return Response::failed(Failure::not_found("list", id)),
        },
        None => None,
    };
    // A list with no project has no board. Not an error — the shell asks before it knows.
    let Some(project_id) = opened
        .and_then(|list| list.project_id.clone())
        .or_else(|| project_id.map(str::to_string))
    else {
        return Response::ok(serde_json::json!({
            "projectId": serde_json::Value::Null,
            "columns": [],
            "isFiltered": false,
        }));
    };

    let columns = board_columns_with_rows(app, Some(&project_id), &lists);
    // An opened list's board is that list's cards under the project's columns, never every list's
    // in the project (ADEV-3, CONTRACTS D69): the list is what is being managed, as
    // web's board has always had it. Asked with the project alone, or opened from a status list,
    // the board is the whole project's.
    let tasks = match opened {
        Some(list)
            if list.project_id.as_deref() == Some(project_id.as_str())
                && list.list_type.as_deref() != Some("status") =>
        {
            app.store
                .tasks_in_lists(std::slice::from_ref(&list.id))
                .unwrap_or_default()
        }
        _ => domain_tasks(app, &lists, &project_id),
    };
    // Borrowed, like the row pipeline: a board of ten thousand cards has no use for a second copy
    // of itself every time somebody moves one.
    let cards = crate::board_cards::cards(&tasks, &lists, &project_id);
    let me = app.context.account().current_user_id().ok().flatten();
    let arrangement = crate::board_cards::BoardList::of(opened)
        .with_view(opened, me.as_deref())
        .with_done_since(done_since);
    let now = app.clock.now();
    let offset = app.clock.utc_offset();
    let held: Vec<Vec<&crate::model::Task>> = columns
        .iter()
        .map(|column| {
            crate::board_cards::column_cards(&cards, column, &columns, arrangement, now, offset)
        })
        .collect();
    draw_board(
        app,
        &project_id,
        opened.map(|list| list.id.as_str()),
        Drawn {
            lists: &lists,
            columns: &columns,
            held: &held,
            tasks: &tasks,
            now,
            offset,
            // The view the cards were just chosen by (ADEV-738), asked the way `filterOptions`
            // asks it.
            is_filtered: opened.is_some_and(rows::filter_picks::is_filtered),
        },
        limit,
        ids_only,
    )
}

/// What [`draw_board`] draws: the columns, each one's cards in order, and what the cards are drawn
/// against.
struct Drawn<'a> {
    lists: &'a [crate::model::TaskList],
    columns: &'a [crate::board::BoardColumn],
    held: &'a [Vec<&'a crate::model::Task>],
    /// Every task the cards came from, for the subtask counts a card shows.
    tasks: &'a [crate::model::Task],
    /// The instant and offset the cards were chosen at, so a card's due label reads the same.
    now: jiff::Timestamp,
    offset: jiff::tz::Offset,
    /// Whether the view the cards follow narrows the list (ADEV-738).
    is_filtered: bool,
}

/// A board's answer, from its columns and their cards: each column's ids when `ids_only`, rows
/// otherwise, [`BOARD_COLUMN_LIMIT`] at a time unless `limit` says. One drawing for the board and
/// for one row of the multi-list board (AWTD-1676), so a card cannot draw differently in the two.
fn draw_board(
    app: &App,
    project_id: &str,
    list_id: Option<&str>,
    drawn: Drawn<'_>,
    limit: Option<usize>,
    ids_only: bool,
) -> Response {
    let Drawn {
        lists,
        columns,
        held,
        tasks,
        now,
        offset,
        is_filtered,
    } = drawn;
    if ids_only {
        let drawn: Vec<serde_json::Value> = columns
            .iter()
            .zip(held)
            .map(|(column, held)| {
                let window = &held[..limit.unwrap_or(usize::MAX).min(held.len())];
                serde_json::json!({
                    "id": column.id,
                    "name": column.name,
                    "description": column.description,
                    "kind": column.kind,
                    "emptyMessageKey": column.empty_message_key,
                    "emptyFramePath": empty_frame_path(app, list_id, column, held.len()),
                    "total": held.len(),
                    "ids": window.iter().map(|task| task.id.as_str()).collect::<Vec<_>>(),
                })
            })
            .collect();
        return Response::ok(serde_json::json!({
            "projectId": project_id,
            "listId": list_id,
            "columns": drawn,
            "isFiltered": is_filtered,
        }));
    }

    let users: Vec<crate::model::User> = held
        .iter()
        .flatten()
        .filter_map(|task| task.assignee_id.as_deref())
        .filter_map(|id| app.store.user(id).ok().flatten())
        .collect();
    let depths = std::collections::HashMap::new();
    let counts = rows::subtask_counts(tasks);
    let projects = app.store.projects().unwrap_or_default();
    let current_user_id = app.context.account().current_user_id().ok().flatten();
    let drawn: Vec<serde_json::Value> = columns
        .iter()
        .zip(held)
        .map(|(column, held)| {
            let window = &held[..limit.unwrap_or(BOARD_COLUMN_LIMIT).min(held.len())];
            // The board's domain list and this column are already on screen, so a card does not
            // repeat them as chips (ADEV-621).
            let hidden_list_ids: Vec<String> = list_id
                .map(str::to_string)
                .into_iter()
                .chain(std::iter::once(column.id.clone()))
                .collect();
            let context = RowContext {
                current_user_id: current_user_id.as_deref(),
                surface: rows::Surface::BoardCard,
                now,
                offset,
                lists,
                projects: &projects,
                hidden_list_ids: &hidden_list_ids,
                users: &users,
                // Cards are flat. A card indented under a parent in another column would be
                // indented against nothing.
                depths: &depths,
                subtask_counts: &counts,
            };
            serde_json::json!({
                "id": column.id,
                "name": column.name,
                "description": column.description,
                "kind": column.kind,
                "emptyMessageKey": column.empty_message_key,
                "emptyFramePath": empty_frame_path(app, list_id, column, held.len()),
                "total": held.len(),
                "cards": serialize_rows(&TaskRow::build_all(window, &context)),
            })
        })
        .collect();

    Response::ok(serde_json::json!({
        "projectId": project_id,
        "listId": list_id,
        "columns": drawn,
        "isFiltered": is_filtered,
    }))
}

/// The local frame an empty column shows, or null (ADEV-347, ADEV-221).
///
/// Only a column holding no cards has one, and only once the art has been synced to this
/// installation's cache: `EmpathyArtService::frame_path` never touches the network. A board with
/// no opened list has no list to pick the day's metaphor by, so it answers null too. The brand
/// gate is the cache itself: a build that is not presenting Astrid's mascot never syncs the art,
/// so there is nothing here for it to answer.
fn empty_frame_path(
    app: &App,
    list_id: Option<&str>,
    column: &crate::board::BoardColumn,
    total: usize,
) -> Option<String> {
    if total != 0 {
        return None;
    }
    app.context
        .empathy_art(app.attachment_cache())
        .frame_path(
            true,
            list_id?,
            &column.id,
            column.kind,
            Some(&column.name),
            app.clock.now().as_millisecond(),
        )
        .map(|path| path.to_string_lossy().into_owned())
}

/// One row of a project's multi-list board: `list_id`'s cards under the project's columns
/// (AWTD-1676, D67). Not the row list's own board mapped across — a list from another project,
/// or from none, is drawn under THIS project's columns, a role it has no column for in the Inbox.
fn board_row(
    app: &App,
    project_id: &str,
    list_id: &str,
    limit: Option<usize>,
    ids_only: bool,
    done_since: Option<crate::board_cards::DoneSince>,
) -> Response {
    let lists = app.store.lists().unwrap_or_default();
    let Some(row) = lists.iter().find(|list| list.id == list_id) else {
        return Response::failed(Failure::not_found("list", list_id));
    };
    let columns = board_columns_with_rows(app, Some(project_id), &lists);
    let tasks = app
        .store
        .tasks_in_lists(&[list_id.to_string()])
        .unwrap_or_default();
    let now = app.clock.now();
    let offset = app.clock.utc_offset();
    let held = crate::board_rows::row_columns_since(
        Some(row),
        list_id,
        &tasks,
        &columns,
        done_since,
        now,
        offset,
    );
    draw_board(
        app,
        project_id,
        Some(list_id),
        Drawn {
            lists: &lists,
            columns: &columns,
            held: &held,
            tasks: &tasks,
            now,
            offset,
            // A row of the multi-list board is the list's cards by status alone, not its view.
            is_filtered: false,
        },
        limit,
        ids_only,
    )
}

/// The answer to [`Command::ProjectBoardRows`] and [`Command::SaveProjectBoardRows`]: what the
/// server holds, the rows that draws, what *Add list* offers, and the saved project view.
fn board_rows(app: &App, project_id: &str, held: &crate::services::SavedBoardRows) -> Response {
    let saved = held.list_ids.as_deref();
    let lists = app.store.lists().unwrap_or_default();
    let rows: Vec<String> = crate::board_rows::resolve(saved, project_id, &lists)
        .into_iter()
        .map(|list| list.id.clone())
        .collect();
    let candidates: Vec<&str> = crate::board_rows::candidates(&lists, &rows)
        .into_iter()
        .map(|list| list.id.as_str())
        .collect();
    Response::ok(serde_json::json!({
        "projectId": project_id,
        "savedListIds": saved,
        "canAddRow": rows.len() < crate::board_rows::MAX_ROWS,
        "rowListIds": rows,
        "candidateListIds": candidates,
        "view": held.view,
        "fromCache": held.from_cache,
    }))
}

/// Save a board's rows: the whole list, or one added or removed against the rows last drawn.
async fn save_board_rows(
    app: &App,
    project_id: &str,
    list_ids: Option<Vec<String>>,
    add_list_id: Option<String>,
    remove_list_id: Option<String>,
    view: Option<serde_json::Map<String, serde_json::Value>>,
) -> Response {
    let boards = app.context.boards();
    let current = || -> Vec<String> {
        let saved = boards.cached_board_rows(project_id).unwrap_or_default();
        let lists = app.store.lists().unwrap_or_default();
        crate::board_rows::resolve(saved.as_deref(), project_id, &lists)
            .into_iter()
            .map(|list| list.id.clone())
            .collect()
    };
    let wanted = match (list_ids, add_list_id, remove_list_id, view.is_some()) {
        (Some(list_ids), None, None, _) => Some(list_ids),
        (None, Some(add), None, _) => Some(crate::board_rows::add(&current(), &add)),
        (None, None, Some(remove), _) => Some(crate::board_rows::remove(&current(), &remove)),
        (None, None, None, true) => None,
        _ => {
            return Response::failed(Failure::bad_request(
                "send at most one of listIds, addListId and removeListId, and at least one of them or view",
            ))
        }
    };
    let wanted = match wanted
        .map(|wanted| crate::board_rows::normalize(&wanted))
        .transpose()
    {
        Ok(wanted) => wanted,
        Err(refusal) => return Response::failed(Failure::bad_request(refusal.message())),
    };
    match boards
        .save_board_rows(project_id, wanted.as_deref(), view.as_ref())
        .await
    {
        Ok(saved) => board_rows(app, project_id, &saved),
        Err(error) => Response::failed(error.into()),
    }
}

/// Move a card to a column.
///
/// Done goes through the completion service rather than writing the flag, because a repeating card
/// dragged to Done must roll forward to its next occurrence like every other completion — rule 2 of
/// README.md does not stop applying because the gesture is a drag. Coming back out of
/// Done un-completes through the same service, for the same reason.
pub(super) async fn move_task_to_column(
    app: &App,
    task_id: &str,
    column_id: &str,
    list_id: &str,
    wait: &WaitOptions,
) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let lists = app.store.lists().unwrap_or_default();
    let project_id = lists
        .iter()
        .find(|list| list.id == list_id)
        .and_then(|list| list.project_id.clone());
    let columns = board_columns(app, project_id.as_deref(), &lists);
    move_to_column(app, &task, &lists, &columns, column_id, wait).await
}

/// Add a card at the bottom of a column (task 95c7a68f).
///
/// The card is BORN in the column — its lists, its role and, in Done, its completion all decided
/// here before anything is written. Not created bare and then moved: that is the Mac's AITD-328,
/// where the role was dropped in between and every card typed into a column appeared in the Inbox.
///
/// Done completes through the completion service for the same reason a card dragged there does
/// (see [`move_task_to_column`]): `update(completed: true)` skips the repeat rollover, and a
/// repeating card is repeating whichever gesture finished it — rule 2 of README.md.
///
/// A card typed into Waiting needs its condition like any move there (`WaitOptions`): checked
/// before anything is created, so a refusal leaves no card behind. A date is the card's due date
/// from birth; a task to wait on can only be attached once the card exists, so such a card is born
/// in the Inbox, given its blocker, and then moved — never left in Waiting with nothing to wait on.
pub(super) async fn add_board_card(
    app: &App,
    list_id: &str,
    column_id: &str,
    title: String,
    priority: Option<i64>,
    assignee_id: Option<String>,
    wait: &WaitOptions,
) -> Response {
    let lists = app.store.lists().unwrap_or_default();
    let Some(opened) = lists.iter().find(|list| list.id == list_id) else {
        return Response::failed(Failure::not_found("list", list_id));
    };
    let columns = board_columns(app, opened.project_id.as_deref(), &lists);
    let Some(target) = columns.iter().find(|column| column.id == column_id) else {
        return Response::failed(Failure::bad_request("that column is not on this board"));
    };

    // The board's own list is the card's domain list: the column is a state, not somewhere a task
    // can be filed, and `resolve_create` is what keeps a role out of `listIds`.
    let born = crate::board::resolve_create(target, Some(list_id));
    let into_waiting = born.status_role.as_deref() == Some(crate::board::WAITING_STATUS_ROLE);
    let wait_due = match parse_wait_due(wait) {
        Ok(due) => due,
        Err(failure) => return Response::failed(failure),
    };
    if into_waiting {
        let unborn = crate::model::Task {
            due_date_time: wait_due,
            ..crate::model::Task::new("", title.trim())
        };
        if let Err(failure) =
            resolve_waiting(app, &unborn, Some(born.status_role.clone()), None, wait)
        {
            return Response::failed(failure);
        }
    }
    let created = match create_task(
        app,
        NewTask {
            title: title.trim().to_string(),
            description: None,
            list_ids: born.list_ids.unwrap_or_default(),
            // What the column field's pickers chose. `None` leaves `applyListDefaults` below to
            // fill them, which is what this command did before it had pickers (task `71ad20a0`).
            priority,
            due_date_time: wait_due.map(date::format),
            is_all_day: wait.is_all_day,
            assignee_id,
            parent_task_id: None,
            // Into Waiting, the role is written by the move below, once the condition is on it.
            status_role: if into_waiting {
                None
            } else {
                born.status_role.clone()
            },
            // Not the quick-add box: a card typed into a column is a title, and the web's board
            // form does not read `#list` tags out of one either.
            quick_add: false,
            locale: None,
            repeating: None,
            repeating_data: None,
            repeat_from: None,
            is_private: None,
            apply_list_defaults: true,
        },
    ) {
        Ok(task) => task,
        Err(error) => return Response::failed(error.into()),
    };

    if target.kind == crate::board::ColumnKind::Done {
        return answer(app.context.tasks().complete(&created.id, true, None, None));
    }
    if into_waiting {
        // The date is on the card already; what is left is the blocker, the role and the
        // assignee — the same tail every move into Waiting takes.
        let rest = WaitOptions {
            due_date_time: None,
            is_all_day: None,
            ..wait.clone()
        };
        return write_status(app, &created, born.status_role, &rest).await;
    }
    Response::ok(created)
}

/// A board's own states: the held project's, or else what a public list on it brought
/// (ADEV-1335). The one place this layer reads them, so no surface forgets the outsider.
fn custom_states(
    app: &App,
    project_id: Option<&str>,
    lists: &[crate::model::TaskList],
) -> Option<serde_json::Value> {
    let projects = app.store.projects().unwrap_or_default();
    crate::board::custom_states_of(project_id?, &projects, lists).cloned()
}

/// A project's columns, or the ones every board shares when there is no project.
pub(super) fn board_columns(
    app: &App,
    project_id: Option<&str>,
    lists: &[crate::model::TaskList],
) -> Vec<crate::board::BoardColumn> {
    crate::board::columns(custom_states(app, project_id, lists).as_ref())
}

/// A project's columns as iOS names them — a cached status row may name a default (AITD-461,
/// D44). What the board and the status menu show; a move only needs the ids, which are the same.
pub(super) fn board_columns_with_rows(
    app: &App,
    project_id: Option<&str>,
    lists: &[crate::model::TaskList],
) -> Vec<crate::board::BoardColumn> {
    crate::board_cards::columns_with_rows(custom_states(app, project_id, lists).as_ref(), lists)
}

/// The columns a task's own menu can put it in (task 016ce981).
///
/// The detail has no board open, so the project comes from the task's own lists; a task in no
/// project gets the columns every board shares, which is what web's `boardColumnsFor(null)` gives
/// its menu. Resolved here rather than in the shell so the menu and the board read one list.
pub(super) fn task_columns(app: &App, task: &crate::model::Task) -> Vec<crate::board::BoardColumn> {
    let lists = app.store.lists().unwrap_or_default();
    // The task's own board, never the selected list's — see `rows::detail::project_id_for_task`.
    let project_id = rows::detail::project_id_for_task(task, &lists);
    board_columns_with_rows(app, project_id.as_deref(), &lists)
}

/// Which columns the menu offers, and which one is lit. `board::column_for` decides the latter, so
/// the lit row and the card's column on the board are one answer (task 016ce981).
///
/// Never Done (AITD-461, D46, iOS task 7574067b): the menu sits beside an explicit Complete, and
/// offering Done as a state too gave the same action twice — the chip the one that never said it
/// would finish the task. A finished task lights nothing; `current` still says Done.
pub(super) fn task_status_options(app: &App, task_id: &str) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let columns = task_columns(app, &task);
    let current = crate::board::column_for(&task, &columns);
    Response::ok(serde_json::json!({
        "current": current,
        "columns": columns.iter().filter(|column| column.kind != crate::board::ColumnKind::Done).map(|column| serde_json::json!({
            "id": column.id,
            "name": column.name,
            "kind": column.kind,
            "isCurrent": column.id == current,
        })).collect::<Vec<_>>(),
    }))
}

/// The menu's "Set status": the very move a dragged card makes, against the same columns the menu
/// was shown (task 016ce981).
pub(super) async fn set_task_status(
    app: &App,
    task_id: &str,
    column_id: &str,
    wait: &WaitOptions,
) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let lists = app.store.lists().unwrap_or_default();
    let columns = task_columns(app, &task);
    move_to_column(app, &task, &lists, &columns, column_id, wait).await
}

/// Put `task` in the column called `column_id`, out of `columns`. The shared tail of a drag and a
/// menu choice; see [`move_task_to_column`] for why Done goes through the completion service.
pub(super) async fn move_to_column(
    app: &App,
    task: &crate::model::Task,
    lists: &[crate::model::TaskList],
    columns: &[crate::board::BoardColumn],
    column_id: &str,
    wait: &WaitOptions,
) -> Response {
    let task_id = &task.id;
    let Some(target) = columns.iter().find(|column| column.id == column_id) else {
        return Response::failed(Failure::bad_request("that column is not on this board"));
    };

    // Already there: nothing to write (AITD-461, D45). A card nudged and released inside its own
    // column, or the lit chip tapped again, used to send an edit of nothing. A move that names a
    // wait condition is not nothing: it is how a Waiting card is given a new date or blocker.
    if crate::board::column_for(task, columns) == target.id && !wait.names_a_condition() {
        return Response::ok(task.clone());
    }

    let moved = crate::board::resolve_move(task, target, lists);

    // The Waiting rules decide before anything is written, so a refusal leaves the task as it was
    // — including in Done, which a move out of would otherwise have un-completed first.
    let wait_due = match parse_wait_due(wait) {
        Ok(due) => due,
        Err(failure) => return Response::failed(failure),
    };
    let resolved = match resolve_waiting(
        app,
        task,
        Some(moved.status_role.clone()),
        wait_due.map(Some),
        wait,
    ) {
        Ok(resolved) => resolved,
        Err(failure) => return Response::failed(failure),
    };

    // Leaving Done un-completes FIRST, then moves (AITD-461, D45) — iOS's order: the task is open
    // before it is given its new column, so nothing reads a finished task in a status column.
    if task.completed && !moved.completed {
        if let Err(error) = app.context.tasks().complete(task_id, false, None, None) {
            return Response::failed(error.into());
        }
    }

    // The memberships first: a completion that also has to shed a stale status membership should
    // shed it whichever way the write is ordered, and doing it here keeps one path for it.
    if moved.list_ids != task.effective_list_ids() {
        if let Err(error) = app
            .context
            .tasks()
            .set_lists(task_id, moved.list_ids.clone())
        {
            return Response::failed(error.into());
        }
    }

    if let Err(failure) = attach_wait_blocker(app, task_id, wait).await {
        return Response::failed(failure);
    }
    let changes = waiting_changes(&resolved, wait_due, wait);
    if let Err(error) = app.context.tasks().update(task_id, &changes) {
        return Response::failed(error.into());
    }

    if moved.completed && !task.completed {
        return answer(app.context.tasks().complete(task_id, true, None, None));
    }
    match app.context.tasks().task(task_id) {
        Ok(Some(task)) => Response::ok(task),
        Ok(None) => Response::failed(Failure::not_found("task", task_id)),
        Err(error) => Response::failed(error.into()),
    }
}

/// Drop a card at a slot in a column (AITD-461): what iOS's board writes on a drop.
///
/// A completion change first, through the completion service (a repeating card dropped on Done
/// rolls forward); then the card's lists and role; then the opened list's manual order with the
/// card at the slot it was dropped on, and the list's sort set to manual so the order shows.
/// A drop onto the card's own column still rearranges it — that is what a drop there is for.
pub(super) async fn drop_board_card(
    app: &App,
    task_id: &str,
    column_id: &str,
    list_id: &str,
    index: usize,
    wait: &WaitOptions,
) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let lists = app.store.lists().unwrap_or_default();
    let Some(opened) = lists.iter().find(|list| list.id == list_id) else {
        return Response::failed(Failure::not_found("list", list_id));
    };
    let Some(project_id) = opened.project_id.clone() else {
        return Response::failed(Failure::bad_request("that list has no board"));
    };
    let columns = board_columns(app, Some(&project_id), &lists);
    let Some(target) = columns.iter().find(|column| column.id == column_id) else {
        return Response::failed(Failure::bad_request("that column is not on this board"));
    };

    let tasks = domain_tasks(app, &lists, &project_id);
    let cards = crate::board_cards::cards(&tasks, &lists, &project_id);
    let me = app.context.account().current_user_id().ok().flatten();
    let placed = crate::board_cards::reorder(
        &task,
        target,
        index,
        &columns,
        &cards,
        &lists,
        crate::board_cards::BoardList::of(Some(opened)).with_view(Some(opened), me.as_deref()),
        app.clock.now(),
        app.clock.utc_offset(),
    );
    let moved = &placed.column_move;

    let task = match write_column_move(app, &task, moved, wait).await {
        Ok(task) => task,
        Err(failure) => return Response::failed(failure),
    };
    let list = match write_manual_order(app, opened, &placed.manual_order) {
        Ok(list) => list,
        Err(failure) => return Response::failed(failure),
    };
    Response::ok(serde_json::json!({ "task": task, "list": list }))
}

/// What a card's drop writes to the card: the Waiting rules first, before anything is written (see
/// [`move_to_column`]); then the completion change through the completion service, the lists and
/// the role. The tail a board drop and a project-view drop share.
async fn write_column_move(
    app: &App,
    task: &crate::model::Task,
    moved: &crate::board::ColumnMove,
    wait: &WaitOptions,
) -> Result<crate::model::Task, Failure> {
    let task_id = &task.id;
    let wait_due = parse_wait_due(wait)?;
    let resolved = resolve_waiting(
        app,
        task,
        Some(moved.status_role.clone()),
        wait_due.map(Some),
        wait,
    )?;

    if moved.completed != task.completed {
        app.context
            .tasks()
            .complete(task_id, moved.completed, None, None)
            .map_err(Failure::from)?;
    }
    if moved.list_ids != task.effective_list_ids() {
        app.context
            .tasks()
            .set_lists(task_id, moved.list_ids.clone())
            .map_err(Failure::from)?;
    }
    attach_wait_blocker(app, task_id, wait).await?;
    let changes = waiting_changes(&resolved, wait_due, wait);
    app.context
        .tasks()
        .update(task_id, &changes)
        .map_err(Failure::from)
}

/// A list's manual order after a drop, with its sort set to manual so the order shows.
fn write_manual_order(
    app: &App,
    list: &crate::model::TaskList,
    order: &[String],
) -> Result<crate::model::TaskList, Failure> {
    let changes = crate::services::ListChanges {
        manual_sort_order: Some(order.to_vec()),
        sort_by: (list.sort_by.as_deref() != Some("manual")).then(|| Some("manual".to_string())),
        ..Default::default()
    };
    app.context
        .lists()
        .update(&list.id, &changes)
        .map_err(Failure::from)
}

// ─── The project view (ADEV-782; astrid_rules::project_view, ADEV-709) ───────────────────────
//
// The rules take every list and task as arguments, which suits a shell that holds them. A shell
// that asks the core (Windows, Android) names the project and gets the view built from the store:
// the data assembly is here, the arrangement is the rule's.

/// The project's lists that draw as rows, and the person's saved project view, as cached.
pub(super) struct SavedProjectView {
    pub(super) saved_list_ids: Option<Vec<String>>,
    view: Option<serde_json::Map<String, serde_json::Value>>,
}

pub(super) fn saved_project_view(app: &App, project_id: &str) -> Result<SavedProjectView, Failure> {
    let boards = app.context.boards();
    Ok(SavedProjectView {
        saved_list_ids: boards
            .cached_board_rows(project_id)
            .map_err(Failure::from)?,
        view: boards
            .cached_project_view(project_id)
            .map_err(Failure::from)?,
    })
}

impl SavedProjectView {
    fn text(&self, key: &str) -> Option<&str> {
        self.view.as_ref()?.get(key)?.as_str()
    }

    /// The saved sort and filters as the list the rules read them from. `viewMode` and
    /// `defaultListId` are the view's own, not a list's.
    pub(super) fn as_list(&self) -> crate::model::TaskList {
        let mut list = serde_json::Map::new();
        list.insert("id".into(), "project-view".into());
        list.insert("name".into(), "".into());
        for (key, value) in self.view.iter().flatten() {
            if !value.is_null() && !matches!(key.as_str(), "viewMode" | "defaultListId") {
                list.insert(key.clone(), value.clone());
            }
        }
        serde_json::from_value(serde_json::Value::Object(list))
            .unwrap_or_else(|_| crate::model::TaskList::new("project-view", ""))
    }
}

fn project_view(
    app: &App,
    project_id: &str,
    wide: bool,
    view_mode: Option<&str>,
    limit: Option<usize>,
    done_since: Option<crate::board_cards::DoneSince>,
) -> Response {
    let saved = match saved_project_view(app, project_id) {
        Ok(saved) => saved,
        Err(failure) => return Response::failed(failure),
    };
    let lists = app.store.lists().unwrap_or_default();
    let row_ids: Vec<String> =
        crate::board_rows::resolve(saved.saved_list_ids.as_deref(), project_id, &lists)
            .into_iter()
            .map(|list| list.id.clone())
            .collect();
    let tasks = app.store.tasks_in_lists(&row_ids).unwrap_or_default();
    let columns = board_columns_with_rows(app, Some(project_id), &lists);
    let me = app.context.account().current_user_id().ok().flatten();
    let (now, offset) = (app.clock.now(), app.clock.utc_offset());
    let view = saved.as_list();
    let view_mode = view_mode.or_else(|| saved.text("viewMode"));
    let built = astrid_rules::project_view::build(&astrid_rules::project_view::Request {
        project_id,
        saved_list_ids: saved.saved_list_ids.as_deref(),
        lists: &lists,
        tasks: &tasks,
        view: &view,
        view_mode,
        default_list_id: saved.text("defaultListId"),
        columns: &columns,
        current_user_id: me.as_deref(),
        wide,
        done_since,
        now,
        offset,
    });

    // Each drawn task's row once, however many groups and columns name it: the ids in the order
    // first drawn.
    let mut drawn: Vec<&str> = Vec::new();
    for group in &built.groups {
        let named = group.task_ids.iter().chain(
            group
                .columns
                .iter()
                .flat_map(|column| column.task_ids.iter()),
        );
        for id in named {
            if !drawn.contains(&id.as_str()) {
                drawn.push(id);
            }
        }
    }
    let shown: Vec<&crate::model::Task> = drawn
        .iter()
        .take(limit.unwrap_or(usize::MAX))
        .filter_map(|id| tasks.iter().find(|task| task.id == *id))
        .collect();
    let users: Vec<crate::model::User> = shown
        .iter()
        .filter_map(|task| task.assignee_id.as_deref())
        .filter_map(|id| app.store.user(id).ok().flatten())
        .collect();
    let depths = std::collections::HashMap::new();
    let counts = rows::subtask_counts(&app.store.subtasks().unwrap_or_default());
    let projects = app.store.projects().unwrap_or_default();
    let context = RowContext {
        current_user_id: me.as_deref(),
        surface: if built.view_mode == "board" {
            rows::Surface::BoardCard
        } else {
            rows::Surface::ListRow
        },
        now,
        offset,
        lists: &lists,
        projects: &projects,
        // Which lists to draw as chips is the group's, in `chips`; a task in two groups is one row.
        hidden_list_ids: &[],
        users: &users,
        depths: &depths,
        subtask_counts: &counts,
    };
    let mut answer = serde_json::to_value(&built).unwrap_or_default();
    answer["rows"] = serde_json::json!(serialize_rows(&TaskRow::build_all(&shown, &context)));
    answer["isFiltered"] = serde_json::json!(rows::filter_picks::is_filtered(&view));
    Response::ok(answer)
}

/// The project view's Sort & Filters sheet (ADEV-786), from the saved view as `projectView` reads it.
fn project_view_filter_options(app: &App, project_id: &str, wide: bool) -> Response {
    let saved = match saved_project_view(app, project_id) {
        Ok(saved) => saved,
        Err(failure) => return Response::failed(failure),
    };
    let lists = app.store.lists().unwrap_or_default();
    let rows: Vec<crate::model::TaskList> =
        crate::board_rows::resolve(saved.saved_list_ids.as_deref(), project_id, &lists)
            .into_iter()
            .cloned()
            .collect();
    let columns = board_columns_with_rows(app, Some(project_id), &lists);
    let sheet = rows::filter_picks::project_view_options(&saved.as_list(), &rows, &columns, wide);
    Response::ok(serde_json::json!({
        "projectId": project_id,
        "isFiltered": sheet.is_filtered,
        "groups": sheet.groups,
    }))
}

fn project_view_new_task_list(
    app: &App,
    project_id: &str,
    group_list_id: Option<&str>,
    picked_list_id: Option<&str>,
) -> Response {
    let saved = match saved_project_view(app, project_id) {
        Ok(saved) => saved,
        Err(failure) => return Response::failed(failure),
    };
    let lists = app.store.lists().unwrap_or_default();
    let rows = crate::board_rows::resolve(saved.saved_list_ids.as_deref(), project_id, &lists);
    Response::ok(astrid_rules::project_view::new_task(
        group_list_id,
        picked_list_id,
        saved.text("filterInLists"),
        &rows,
        saved.text("defaultListId"),
    ))
}

async fn move_project_view_card(
    app: &App,
    project_id: &str,
    task_id: &str,
    column_id: &str,
    index: usize,
    group_list_id: Option<&str>,
    wait: &WaitOptions,
) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let lists = app.store.lists().unwrap_or_default();
    let columns = board_columns_with_rows(app, Some(project_id), &lists);
    let Some(target) = columns.iter().find(|column| column.id == column_id) else {
        return Response::failed(Failure::bad_request("that column is not on this board"));
    };
    let group = match group_list_id {
        Some(id) => match lists.iter().find(|list| list.id == id) {
            Some(group) => Some(group),
            None => return Response::failed(Failure::not_found("list", id)),
        },
        None => None,
    };
    let dropped = match group {
        Some(group) => {
            let tasks = app
                .store
                .tasks_in_lists(std::slice::from_ref(&group.id))
                .unwrap_or_default();
            astrid_rules::project_view::reorder(
                &task,
                target,
                index,
                &columns,
                group,
                &tasks,
                &lists,
                app.clock.now(),
                app.clock.utc_offset(),
            )
        }
        None => astrid_rules::project_view::drop_on_column(&task, target, &columns, &lists),
    };
    let task = match &dropped.column_move {
        Some(moved) => match write_column_move(app, &task, moved, wait).await {
            Ok(task) => task,
            Err(failure) => return Response::failed(failure),
        },
        None => task,
    };
    let list = match (group, &dropped.manual_order) {
        (Some(group), Some(order)) => match write_manual_order(app, group, order) {
            Ok(list) => Some(list),
            Err(failure) => return Response::failed(failure),
        },
        _ => None,
    };
    Response::ok(serde_json::json!({ "task": task, "list": list }))
}

// ─── The Waiting lane (astrid_rules::waiting, Jon 2026-11-12) ─────────────────────────────────
//
// Every command that can put a task in Waiting asks `resolve_status_write` first, with the task's
// blockers as this machine knows them, and writes what it answers: the role, the condition the
// command carried, and — entering — an empty assignee unless the mover kept it. A refusal is
// `WAITING_NEEDS_CONDITION`, before any write, which the shell turns into the picker.

/// One blocker as this cache knows it. A blocker the cache does not hold counts as **incomplete**:
/// the server named it, and the server answers the same refusal if it is wrong, where refusing a
/// move the server would take leaves the person no way to make it.
fn cached_blocker(app: &App, id: &str) -> astrid_rules::waiting::Blocker {
    let completed = matches!(app.store.task(id), Ok(Some(task)) if task.completed);
    astrid_rules::waiting::Blocker::new(id, completed)
}

/// The blockers `task` has now, with their completion, from the cache.
pub(super) fn cached_blockers(
    app: &App,
    task: &crate::model::Task,
) -> Vec<astrid_rules::waiting::Blocker> {
    task.blocked_by
        .iter()
        .flatten()
        .map(|id| cached_blocker(app, id))
        .collect()
}

/// The date a command's [`WaitOptions`] carry, or a bad request for one that is not a date.
pub(super) fn parse_wait_due(wait: &WaitOptions) -> Result<Option<jiff::Timestamp>, Failure> {
    match wait.due_date_time.as_deref() {
        None | Some("") => Ok(None),
        Some(text) => date::parse(text)
            .map(Some)
            .ok_or_else(|| Failure::bad_request(format!("{text} is not a date"))),
    }
}

/// Ask the Waiting rules about a write of `status_role` (absent: unchanged) and `due` (absent:
/// unchanged; `Some(None)`: cleared) to `task`, with the blocker `wait` names as attached.
pub(super) fn resolve_waiting(
    app: &App,
    task: &crate::model::Task,
    status_role: Option<Option<String>>,
    due: Option<Option<jiff::Timestamp>>,
    wait: &WaitOptions,
) -> Result<astrid_rules::waiting::ResolvedStatus, Failure> {
    let change = astrid_rules::waiting::StatusChange {
        status_role,
        due_date_time: due,
        add_blockers: wait
            .wait_on_task_id
            .iter()
            .map(|id| cached_blocker(app, id))
            .collect(),
        remove_blocker_ids: Vec::new(),
        keep_assignee: wait.keep_assignee,
        // R10 is the server's to apply; a native client sees its answer as a task update.
        on_board: false,
    };
    astrid_rules::waiting::resolve_status_write(
        task,
        &cached_blockers(app, task),
        &change,
        app.clock.now(),
    )
    .map_err(|_| Failure::waiting_needs_condition())
}

/// Attach the blocker a command's [`WaitOptions`] name, at once — the same call `addTaskBlocker`
/// makes, so a cycle the server refuses fails the move rather than becoming a dead letter.
pub(super) async fn attach_wait_blocker(
    app: &App,
    task_id: &str,
    wait: &WaitOptions,
) -> Result<(), Failure> {
    let Some(blocking) = wait.wait_on_task_id.as_deref() else {
        return Ok(());
    };
    let already = app
        .store
        .task(task_id)
        .ok()
        .flatten()
        .and_then(|task| task.blocked_by)
        .is_some_and(|ids| ids.iter().any(|id| id == blocking));
    if already {
        return Ok(());
    }
    app.context
        .dependencies()
        .add_now(task_id, blocking)
        .await
        .map(|_| ())
        .map_err(Into::into)
}

/// The task write a resolved status asks for: the role, the date the command carried, and the
/// assignee cleared when entering Waiting cleared it.
pub(super) fn waiting_changes(
    resolved: &astrid_rules::waiting::ResolvedStatus,
    due: Option<jiff::Timestamp>,
    wait: &WaitOptions,
) -> crate::services::TaskChanges {
    crate::services::TaskChanges {
        status_role: Some(resolved.status_role.clone()),
        due_date_time: due.map(Some),
        is_all_day: due.and(wait.is_all_day),
        assignee_id: (resolved.assignee == astrid_rules::waiting::AssigneeWrite::Clear)
            .then_some(None),
        ..Default::default()
    }
}

/// Set `task`'s role to `status_role` through the Waiting rules — `setTaskStatusRole`, and the
/// tail of a card typed into Waiting.
pub(super) async fn write_status(
    app: &App,
    task: &crate::model::Task,
    status_role: Option<String>,
    wait: &WaitOptions,
) -> Response {
    let wait_due = match parse_wait_due(wait) {
        Ok(due) => due,
        Err(failure) => return Response::failed(failure),
    };
    let resolved = match resolve_waiting(app, task, Some(status_role), wait_due.map(Some), wait) {
        Ok(resolved) => resolved,
        Err(failure) => return Response::failed(failure),
    };
    if let Err(failure) = attach_wait_blocker(app, &task.id, wait).await {
        return Response::failed(failure);
    }
    answer(
        app.context
            .tasks()
            .update(&task.id, &waiting_changes(&resolved, wait_due, wait)),
    )
}
