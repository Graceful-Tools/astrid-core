//! One task: its detail, its pickers, its timer, its lists and its assignee.
//!
//! Split out of one dispatch file by domain; the arms in `super::run` call these.

use super::*;

/// Every command about a task, handed here whole by [`super::run`]
/// (task 8a91c5b0).
///
/// Every arm is short on purpose: it names a service call, and the service decides. An arm that
/// grew a rule would be a rule the shell's vocabulary had quietly acquired, in a file nobody
/// would look in for it.
pub(super) async fn run(app: &App, command: Command) -> Response {
    match command {
        Command::ToggleAssignee { task_id, user_id } => {
            toggle_assignee(app, &task_id, user_id.as_deref())
        }
        Command::NestTask {
            task_id,
            zone,
            target_id,
            row_ids,
        } => nest_task(app, &task_id, &zone, target_id, row_ids),
        Command::Tasks { ids } => {
            let store = &app.store;
            let found = match ids {
                None => store.tasks(),
                Some(ids) => ids
                    .iter()
                    .map(|id| store.resolve_id(id).and_then(|id| store.task(&id)))
                    .collect::<Result<Vec<_>, _>>()
                    .map(|tasks| tasks.into_iter().flatten().collect()),
            };
            match found {
                Ok(tasks) => Response::ok(tasks),
                Err(error) => Response::failed(Failure::from(error)),
            }
        }
        Command::ResolveIds { ids } => {
            let mut moved = serde_json::Map::new();
            for id in ids {
                match app.store.resolve_id(&id) {
                    Ok(real) if real != id => {
                        moved.insert(id, serde_json::Value::String(real));
                    }
                    Ok(_) => {}
                    Err(error) => return Response::failed(Failure::from(error)),
                }
            }
            Response::ok(serde_json::Value::Object(moved))
        }
        Command::Task { task_id } => match app.context.tasks().task(&task_id) {
            Ok(Some(task)) => Response::ok(task),
            Ok(None) => Response::failed(Failure::not_found("task", task_id)),
            Err(error) => Response::failed(error.into()),
        },
        Command::TaskDetail { task_id } => task_detail(app, &task_id),
        Command::DueDateOptions { task_id, draft } => {
            due_date_options(app, task_id.as_deref(), draft)
        }
        Command::DueDateOnDay { task_id, day } => due_date_on_day(app, &task_id, &day),
        Command::DueDateAtTime {
            task_id,
            hour,
            minute,
        } => due_date_at_time(app, &task_id, hour, minute),
        Command::DueDateAllDay { task_id } => due_date_all_day(app, &task_id),
        Command::GetProjectGoals { project_id } => {
            let answer = app.context.goals().refresh_project(&project_id).await;
            goals_answer(app, &project_id, answer)
        }
        Command::GetListGoals { list_id } => {
            let answer = app.context.goals().refresh_list(&list_id).await;
            let project_id = answer
                .as_ref()
                .ok()
                .and_then(|answer| answer.goals.project_id.clone())
                .unwrap_or_default();
            goals_answer(app, &project_id, answer)
        }
        Command::SetProjectGoals {
            project_id,
            goals,
            guardrails,
        } => {
            let answer = app
                .context
                .goals()
                .set_now(&project_id, goals, guardrails)
                .await;
            goals_answer(app, &project_id, answer)
        }
        Command::SetListGoals {
            list_id,
            goals,
            guardrails,
        } => {
            let answer = app
                .context
                .goals()
                .set_list_now(&list_id, goals, guardrails)
                .await;
            let project_id = answer
                .as_ref()
                .ok()
                .and_then(|answer| answer.goals.project_id.clone())
                .unwrap_or_default();
            goals_answer(app, &project_id, answer)
        }
        Command::GetTaskGoalLinks { task_id } => {
            let answer = app.context.goal_signals().refresh_links(&task_id).await;
            signals_answer(app, &task_id, answer)
        }
        Command::SetTaskGoalLinks {
            task_id,
            goal_ids,
            project_id,
        } => {
            let answer = app
                .context
                .goal_signals()
                .set_task_links(&task_id, goal_ids, project_id)
                .await;
            signals_answer(app, &task_id, answer)
        }
        Command::UnlinkTaskGoal {
            task_id,
            goal_id,
            project_id,
        } => {
            let answer = app
                .context
                .goal_signals()
                .unlink_task_goal(&task_id, &goal_id, project_id)
                .await;
            signals_answer(app, &task_id, answer)
        }
        Command::GetListGoalLinks { list_id } => {
            let answer = app
                .context
                .goal_signals()
                .refresh_list_links(&list_id)
                .await;
            answer_value(answer)
        }
        Command::SetListGoalLinks { list_id, goal_ids } => {
            let answer = app
                .context
                .goal_signals()
                .set_list_links(&list_id, goal_ids)
                .await;
            answer_value(answer)
        }
        Command::UnlinkListGoal { list_id, goal_id } => {
            let answer = app
                .context
                .goal_signals()
                .unlink_list_goal(&list_id, &goal_id)
                .await;
            answer_value(answer)
        }
        Command::GetTaskEstimate { task_id } => {
            let answer = app.context.goal_signals().refresh_estimates(&task_id).await;
            signals_answer(app, &task_id, answer)
        }
        Command::GetTaskExperiment { task_id } => {
            let answer = app
                .context
                .goal_signals()
                .refresh_experiments(&task_id)
                .await;
            signals_answer(app, &task_id, answer)
        }
        Command::TaskBlockers { task_id } => task_blockers(app, &task_id).await,
        #[cfg(feature = "github-project-fields")]
        Command::TaskProjectFields { task_id } => {
            let fields = app.context.project_fields();
            match fields.refresh(&task_id).await {
                Ok(rows) => Response::ok(rows),
                Err(error) => Response::failed(error.into()),
            }
        }
        #[cfg(not(feature = "github-project-fields"))]
        Command::TaskProjectFields { .. } => project_fields_unavailable(),
        #[cfg(feature = "github-project-fields")]
        Command::SetTaskProjectField {
            task_id,
            field_id,
            value,
        } => answer(
            app.context
                .project_fields()
                .set_now(&task_id, &field_id, value)
                .await,
        ),
        #[cfg(not(feature = "github-project-fields"))]
        Command::SetTaskProjectField { .. } => project_fields_unavailable(),
        Command::AddTaskBlocker {
            task_id,
            blocking_task_id,
        } => add_task_blocker(app, &task_id, &blocking_task_id).await,
        Command::RemoveTaskBlocker {
            task_id,
            blocking_task_id,
        } => remove_task_blocker(app, &task_id, &blocking_task_id).await,
        Command::TaskBlockerCandidates {
            task_id,
            query,
            limit,
        } => task_blocker_candidates(app, &task_id, &query, limit).await,
        Command::SearchTasks {
            query,
            list_id,
            include_completed,
            limit,
            subtask_display,
            show_subtasks,
        } => search_tasks(
            app,
            &query,
            crate::services::search::SearchScope {
                list_id,
                include_completed,
            },
            limit,
            subtask_display.map(|display| (display, show_subtasks)),
        ),
        Command::RepeatOptions { task_id } => repeat_options(app, &task_id),
        Command::AssigneeOptions {
            task_id,
            list_ids,
            discovered,
            agents,
            current_user,
        } => assignee_options(
            app,
            AssigneeInputs {
                task_id: task_id.as_deref(),
                list_ids,
                discovered: &discovered,
                agents,
                current_user,
            },
        ),
        Command::QuickAddDefaults {
            list_id,
            assignee_id,
            priority,
        } => quick_add_defaults(app, list_id.as_deref(), assignee_id.as_deref(), priority),
        Command::CreateTask {
            title,
            description,
            list_ids,
            priority,
            due_date_time,
            is_all_day,
            assignee_id,
            parent_task_id,
            status_role,
            quick_add,
            locale,
            repeating,
            repeating_data,
            repeat_from,
            is_private,
            apply_list_defaults,
            wait_on_task_id,
            keep_assignee,
        } if status_role.as_deref() == Some(crate::board::WAITING_STATUS_ROLE) => {
            create_waiting_task(
                app,
                NewTask {
                    title,
                    description,
                    list_ids,
                    priority,
                    due_date_time,
                    is_all_day,
                    assignee_id,
                    parent_task_id,
                    status_role,
                    quick_add,
                    locale,
                    repeating,
                    repeating_data,
                    repeat_from,
                    is_private,
                    apply_list_defaults,
                },
                WaitOptions {
                    due_date_time: None,
                    is_all_day: None,
                    wait_on_task_id,
                    keep_assignee,
                },
            )
            .await
        }
        Command::CreateTask {
            title,
            description,
            list_ids,
            priority,
            due_date_time,
            is_all_day,
            assignee_id,
            parent_task_id,
            status_role,
            quick_add,
            locale,
            repeating,
            repeating_data,
            repeat_from,
            is_private,
            apply_list_defaults,
            ..
        } => answer(create_task(
            app,
            NewTask {
                title,
                description,
                list_ids,
                priority,
                due_date_time,
                is_all_day,
                assignee_id,
                parent_task_id,
                status_role,
                quick_add,
                locale,
                repeating,
                repeating_data,
                repeat_from,
                is_private,
                apply_list_defaults,
            },
        )),
        Command::UpdateTask { task_id, changes } => {
            // Not a task field: the mover's choice when the edit puts the task in Waiting.
            let keep_assignee = changes
                .get("keepAssignee")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            match changes_from_json(&changes)
                .and_then(|parsed| waiting_update(app, &task_id, parsed, keep_assignee))
            {
                Ok(changes) => answer(app.context.tasks().update(&task_id, &changes)),
                Err(failure) => Response::failed(failure),
            }
        }
        // The only path to a completion, and the reason `TaskChanges::completed` is never set by
        // the shell: see `crate::services::task`.
        Command::CompleteTask {
            task_id,
            completed,
            task,
            timer_duration,
            last_timer_value,
            completed_at,
            source,
        } => {
            let timer = (timer_duration.is_some() || last_timer_value.is_some()).then_some(
                crate::services::TimerResult {
                    duration_seconds: timer_duration,
                    last_value: last_timer_value,
                },
            );
            let origin = crate::services::Origin {
                at: completed_at.as_deref().and_then(date::parse),
                source,
            };
            answer(app.context.tasks().complete_as(
                &task_id,
                completed,
                task.as_deref(),
                timer,
                &origin,
            ))
        }
        Command::DeleteTask { task_id } => match app.context.tasks().delete(&task_id) {
            Ok(()) => Response::done(),
            Err(error) => Response::failed(error.into()),
        },
        Command::SetClosedReason {
            task_id,
            closed_reason,
        } => {
            if let Some(reason) = closed_reason.as_deref() {
                if !crate::model::task::is_closed_reason(reason) {
                    return Response::failed(Failure::bad_request(format!(
                        "closedReason must be one of: {}",
                        crate::model::task::CLOSED_REASONS.join(", ")
                    )));
                }
            }
            answer(
                app.context
                    .tasks()
                    .close(&task_id, closed_reason.as_deref()),
            )
        }
        Command::ShareTask { task_id } => share_task(app, &task_id).await,
        Command::CopyTask {
            task_id,
            target_list_id,
            include_comments,
        } => answer(
            app.context
                .tasks()
                .copy(&task_id, target_list_id.as_deref(), include_comments)
                .await,
        ),
        Command::SetTaskLists { task_id, list_ids } => {
            answer(app.context.tasks().set_lists(&task_id, list_ids))
        }
        Command::ListPicks {
            task_id,
            query,
            list_ids,
            as_toggles,
        } => list_picks(app, task_id.as_deref(), list_ids, &query, as_toggles),
        Command::AddTaskToList { task_id, list_id } => change_task_lists(app, &task_id, |ids| {
            if !ids.contains(&list_id) {
                ids.push(list_id.clone());
            }
        }),
        Command::RemoveTaskFromList { task_id, list_id } => {
            change_task_lists(app, &task_id, |ids| ids.retain(|id| id != &list_id))
        }
        Command::CreateListForTask { task_id, name } => create_list_for_task(app, &task_id, &name),
        Command::SetTaskStatusRole {
            task_id,
            status_role,
            wait,
        } => match app.context.tasks().task(&task_id) {
            Ok(Some(task)) => write_status(app, &task, status_role, &wait).await,
            Ok(None) => Response::failed(Failure::not_found("task", &task_id)),
            Err(error) => Response::failed(error.into()),
        },
        Command::ApplySelection { task_ids, action } => {
            super::selection::apply(app, task_ids, action).await
        }
        Command::StartTimer { task_id } => start_timer(app, &task_id),
        Command::StopTimer { task_id } => stop_timer(app, &task_id),
        // `super::run` is one exhaustive match over every variant and the groups it routes are
        // disjoint, so the compiler has already proved nothing else reaches this arm.
        _ => misrouted("tasks"),
    }
}

/// A goal-signals answer, announcing `taskGoalSignals` when it moved the cached value (ADEV-285).
fn signals_answer<T: serde::Serialize>(
    app: &App,
    task_id: &str,
    answer: crate::services::Result<crate::services::goal_signals::Answer<T>>,
) -> Response {
    match answer {
        Ok(answer) => {
            if answer.changed {
                app.realtime()
                    .publish(crate::realtime::Change::TaskGoalSignals(
                        task_id.to_string(),
                    ));
            }
            Response::ok(answer.value)
        }
        Err(error) => Response::failed(error.into()),
    }
}

/// A list's goal links. Nothing is announced: a task's inherited links are re-read when its
/// detail opens, and the list editor draws the answer it was given (ADEV-328).
fn answer_value<T: serde::Serialize>(
    answer: crate::services::Result<crate::services::goal_signals::Answer<T>>,
) -> Response {
    match answer {
        Ok(answer) => Response::ok(answer.value),
        Err(error) => Response::failed(error.into()),
    }
}

/// A goals answer, announcing `projectGoals` when it moved the cached value (ADEV-187).
fn goals_answer(
    app: &App,
    project_id: &str,
    answer: crate::services::Result<crate::services::goals::Answer>,
) -> Response {
    match answer {
        Ok(answer) => {
            if answer.changed && !project_id.is_empty() {
                app.realtime()
                    .publish(crate::realtime::Change::ProjectGoals(
                        project_id.to_string(),
                    ));
            }
            Response::ok(answer.goals)
        }
        Err(error) => Response::failed(error.into()),
    }
}

/// The refusal a project-field command gets in a build without `github-project-fields` — task
/// `86a95710`.
///
/// The twin of `account::sync_google_unavailable`. The command is in the vocabulary, so it has to
/// answer; a shell reads
/// [`GITHUB_PROJECT_FIELDS_UNAVAILABLE`](crate::app::GITHUB_PROJECT_FIELDS_UNAVAILABLE) to tell
/// this from the server refusing, and draws no field section rather than an empty one.
#[cfg(not(feature = "github-project-fields"))]
fn project_fields_unavailable() -> Response {
    Response::failed(crate::app::Failure::unavailable_in_this_build(
        crate::app::GITHUB_PROJECT_FIELDS_UNAVAILABLE,
        "this build does not show GitHub project fields; it was compiled without \
         `github-project-fields`",
    ))
}

/// An edit through the Waiting rules (`astrid_rules::waiting`, R1–R3): into Waiting it needs a
/// condition and clears the assignee (unless kept, or the edit sets one itself); an edit that takes
/// a Waiting task's last condition away moves it to Ready (or, with none ever, to the Inbox). An
/// edit that touches neither the role nor the date is not the rules' business.
fn waiting_update(
    app: &App,
    task_id: &str,
    mut changes: TaskChanges,
    keep_assignee: bool,
) -> Result<TaskChanges, Failure> {
    if changes.status_role.is_none() && changes.due_date_time.is_none() {
        return Ok(changes);
    }
    // A task this cache does not hold is the update's to report.
    let Some(task) = app.context.tasks().task(task_id).map_err(Failure::from)? else {
        return Ok(changes);
    };
    let wait = WaitOptions {
        keep_assignee,
        ..Default::default()
    };
    let resolved = resolve_waiting(
        app,
        &task,
        changes.status_role.clone(),
        changes.due_date_time,
        &wait,
    )?;
    use astrid_rules::waiting::{AssigneeWrite, Transition};
    match resolved.transition {
        Transition::None | Transition::Stay => {}
        Transition::Enter => {
            if resolved.assignee == AssigneeWrite::Clear && changes.assignee_id.is_none() {
                changes.assignee_id = Some(None);
            }
        }
        Transition::Wake | Transition::Inbox => changes.status_role = Some(resolved.status_role),
    }
    Ok(changes)
}

/// A task born in Waiting (`astrid_rules::waiting`, R2): checked before anything is written.
///
/// A new task has no blockers, so its condition is the `dueDateTime` it is created with or the
/// `waitOnTaskId` it will be given. Unless the creator keeps it, it is born unassigned — the
/// `assigneeId` it was given and any list default alike (`"unassigned"` is the create's own
/// spelling of a deliberate nobody, which a list default does not overrule). With a date it is
/// born in Waiting in one write; waiting on a task, it is born in the Inbox, given its blocker,
/// and then moved, so it is never in Waiting with nothing to wait on.
async fn create_waiting_task(app: &App, mut new: NewTask, wait: WaitOptions) -> Response {
    let due = match new.due_date_time.as_deref() {
        None | Some("") => None,
        Some(text) => match date::parse(text) {
            Some(due) => Some(due),
            None => return Response::failed(Failure::bad_request(format!("{text} is not a date"))),
        },
    };
    let unborn = crate::model::Task {
        due_date_time: due,
        assignee_id: new.assignee_id.clone(),
        ..crate::model::Task::new("", new.title.trim())
    };
    if let Err(failure) = resolve_waiting(app, &unborn, Some(new.status_role.clone()), None, &wait)
    {
        return Response::failed(failure);
    }
    if !wait.keep_assignee {
        new.assignee_id = Some("unassigned".to_string());
    }
    let Some(_) = wait.wait_on_task_id else {
        return answer(create_task(app, new));
    };
    let role = new.status_role.take();
    let created = match create_task(app, new) {
        Ok(task) => task,
        Err(error) => return Response::failed(error.into()),
    };
    // The assignee was settled at birth; what is left is the blocker and the role.
    let rest = WaitOptions {
        keep_assignee: true,
        ..wait
    };
    write_status(app, &created, role, &rest).await
}

/// Everything a new task can be told, as `createTask` says it.
///
/// A struct rather than eleven parameters because there are two callers now: the `createTask` arm
/// and the board's own add-a-card (task 95c7a68f), which has to pick up a list's defaults and the
/// rest of [`create_task`]'s work rather than reach for `TaskService::create` on its own.
pub(super) struct NewTask {
    pub title: String,
    pub description: Option<String>,
    pub list_ids: Vec<String>,
    pub priority: Option<i64>,
    pub due_date_time: Option<String>,
    pub is_all_day: Option<bool>,
    pub assignee_id: Option<String>,
    pub parent_task_id: Option<String>,
    pub status_role: Option<String>,
    pub quick_add: bool,
    pub locale: Option<String>,
    pub repeating: Option<String>,
    pub repeating_data: Option<Box<crate::model::CustomRepeatingPattern>>,
    pub repeat_from: Option<String>,
    pub is_private: Option<bool>,
    pub apply_list_defaults: bool,
}

/// Make a task: what the caller said, plus what its list says a new task looks like.
pub(super) fn create_task(app: &App, new: NewTask) -> crate::services::Result<crate::model::Task> {
    let NewTask {
        title,
        description,
        list_ids,
        priority,
        due_date_time,
        is_all_day,
        assignee_id,
        parent_task_id,
        status_role,
        quick_add,
        locale,
        repeating,
        repeating_data,
        repeat_from,
        is_private,
        apply_list_defaults,
    } = new;

    // What the caller said, before the fields move into the draft: a list's defaults
    // fill in only what was left unsaid (task c4102c67).
    let given = crate::services::list_defaults::Given {
        priority: priority.is_some(),
        due: due_date_time.is_some(),
        assignee: assignee_id.is_some(),
        repeating: repeating.is_some(),
        is_private: is_private.is_some(),
    };
    let mut draft = TaskDraft::new(title);
    draft.description = description.unwrap_or_default();
    draft.list_ids = list_ids;
    if let Some(priority) = priority {
        draft.priority = crate::model::Priority::from_i64(priority);
    }
    draft.due_date_time = due_date_time.as_deref().and_then(date::parse);
    if let Some(all_day) = is_all_day {
        draft.is_all_day = all_day;
    }
    // `"unassigned"` is a choice, not a user id — the same spelling `quickAddDefaults` reads and
    // that a list's own default uses. It still counts as GIVEN above, so the list's default does
    // not overrule a deliberate choice of nobody; only the id itself goes. Without this the two
    // doors disagreed: quick-add previewed the unassigned mark and then created a task assigned to
    // a person called `unassigned`, which is the one thing the preview exists to prevent
    // (task 8aa5732c).
    draft.assignee_id = match assignee_id.as_deref() {
        Some("unassigned") | Some("") => None,
        _ => assignee_id,
    };
    draft.parent_task_id = parent_task_id;
    draft.repeating =
        repeating.and_then(|value| serde_json::from_value(serde_json::json!(value)).ok());
    draft.repeating_data = repeating_data.map(|pattern| *pattern);
    draft.repeat_from =
        repeat_from.and_then(|value| serde_json::from_value(serde_json::json!(value)).ok());
    if let Some(is_private) = is_private {
        draft.is_private = is_private;
    }
    // A role, never a list id: one bad id rejects the whole write, and the board resolves a card's
    // column from the role first (task 95c7a68f).
    draft.status_role = status_role;

    let lists = app.store.lists().unwrap_or_default();
    let mut given = given;
    // What the quick-add box reads out of a sentence when the account has smart parsing
    // on — `#list` tags, "tomorrow", "weekly mon and wed", "urgent" — by the web's rule,
    // in the reader's language, in the core (tasks 6ac2639a and CONTRACTS.md D11). A
    // person who turned it off on the web gets the same plain title here. The tagged
    // lists come first and the open list after, as the web orders them. A title that was
    // nothing but keywords keeps its words: a task named after its filing beats an
    // untitled one.
    if quick_add
        && app
            .context
            .account()
            .smart_tasks()
            .smart_task_creation_enabled
    {
        let keywords = crate::parse::smart::Keywords::for_locale(locale.as_deref().unwrap_or("en"));
        let today = crate::filters::local_day(app.clock.now(), app.clock.utc_offset());
        let read = crate::parse::smart::parse(&draft.title, &lists, keywords, today);
        draft.title = read.title;
        if !read.list_ids.is_empty() {
            let mut filed = read.list_ids;
            for id in draft.list_ids.drain(..) {
                if !filed.contains(&id) {
                    filed.push(id);
                }
            }
            draft.list_ids = filed;
        }
        // A date word is a calendar day here, stored the way every all-day date is
        // (CONTRACTS.md D12). It counts as given, so a list's own default does not
        // overrule what the person typed.
        if let Some(day) = read.due_day {
            if draft.due_date_time.is_none() {
                draft.due_date_time = Some(date::all_day_instant(day));
                draft.is_all_day = true;
            }
            given.due = true;
        }
        if let Some(priority) = read.priority {
            draft.priority = crate::model::Priority::from_i64(priority);
            given.priority = true;
        }
        if let Some(repeating) = read.repeating.as_deref() {
            draft.repeating = Some(match repeating {
                "daily" => crate::model::Repeating::Daily,
                "weekly" => crate::model::Repeating::Weekly,
                "monthly" => crate::model::Repeating::Monthly,
                "yearly" => crate::model::Repeating::Yearly,
                _ => crate::model::Repeating::Custom,
            });
            if repeating == "custom" {
                draft.repeating_data = Some(crate::model::CustomRepeatingPattern {
                    r#type: Some("custom".into()),
                    unit: Some("weeks".into()),
                    interval: Some(1),
                    end_condition: Some("never".into()),
                    weekdays: Some(read.weekdays),
                    ..Default::default()
                });
            }
            given.repeating = true;
        }
    }

    // The first of the task's lists the cache knows decides the defaults — a task filed
    // in two lists takes the first one's, as the web takes its target list's. Skipped when the
    // shell has applied them itself or is importing a task that must arrive as it was.
    let known_list = apply_list_defaults.then_some(()).and(
        draft
            .list_ids
            .iter()
            .find_map(|id| lists.iter().find(|list| &list.id == id)),
    );
    if let Some(list) = known_list {
        // Who "me" is, for a list that names no default assignee: resolved here rather than left
        // to the server, so the row drawn straight after the tap already says it is mine and it
        // still holds with no network (task e2505d10).
        let me = app.context.account().current_user_id().ok().flatten();
        crate::services::list_defaults::apply(
            &mut draft,
            given,
            list,
            me.as_deref(),
            app.clock.now(),
            &app.clock.time_zone(),
        );
    } else if apply_list_defaults && !given.assignee {
        // Added from a VIEW rather than a list, which on every client is where the app opens: My
        // Tasks is synthesised by `ListService::my_tasks` and deliberately never cached, so there is
        // no row here to read defaults from and the arm above cannot run at all.
        //
        // The creator still has to be resolved, or the row drawn the instant somebody hits + carries
        // the unassigned mark instead of a checkbox until a sync answers — task e2505d10's bug,
        // reported again from My Tasks as task a2320078. `quick_add_defaults` already has this exact
        // arm, so without it the control PREVIEWED a checkbox and then made an unassigned task,
        // which is the disagreement the shared draft exists to prevent.
        //
        // This also catches a real list this device has not synced yet, as `TaskService::filed_in`
        // keeps one: the server's `resolveAssignee` is still authoritative and corrects it on sync if
        // that list names someone else, and until then "mine" is a better guess than "nobody's" —
        // it is what the same unsynced list's quick-add control is showing.
        draft.assignee_id = app.context.account().current_user_id().ok().flatten();
    }
    app.context.tasks().create(&draft)
}

/// The stable name the shell dispatches on.
///
/// Spelled out rather than derived from the enum's `Debug`, because these strings cross the
/// boundary and a rename made for Rust reasons would silently stop a keystroke doing anything.
/// Everything one task's detail screen needs, in one answer.
///
/// The field ORDER comes with it. That is not decoration: the same four rows are shown on web, on
/// both Apple clients and here, and the order they appear in is a product decision written down
/// once — see `crate::rows::detail`. A shell that laid them out itself would be the fifth place
/// to get it wrong.
pub(super) fn task_detail(app: &App, task_id: &str) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };

    let now = app.clock.now();
    let offset = app.clock.utc_offset();

    let lists = app.store.lists().unwrap_or_default();
    let chips: Vec<serde_json::Value> = task
        .effective_list_ids()
        .iter()
        .filter_map(|id| lists.iter().find(|list| &list.id == id))
        .filter(|list| list.is_domain_list())
        .map(|list| {
            serde_json::json!({
                "id": list.id, "name": list.name, "color": list.display_color()
            })
        })
        .collect();

    let assignee = task.assignee.clone().or_else(|| {
        task.assignee_id
            .as_deref()
            .and_then(|id| app.store.user(id).ok().flatten())
    });

    // Projected rather than sent raw: a comment's own files are what a screen has to draw, and
    // whether there is a bubble at all is a rule — see `rows::comment`.
    let mut comments = rows::comment::rows(
        &app.context.comments().for_task(task_id).unwrap_or_default(),
        app.context
            .account()
            .current_user_id()
            .ok()
            .flatten()
            .as_deref(),
        &identifier_context(app, &task, &lists),
    );
    fill_local_paths(app, task_id, &mut comments);
    fill_access(app, &task, &lists, &mut comments);

    // Subtasks are the children of this task, in the order they were added — the order somebody
    // breaking a task down expects to read them back in.
    let mut subtasks: Vec<crate::model::Task> = app
        .store
        .tasks()
        .unwrap_or_default()
        .into_iter()
        .filter(|candidate| candidate.parent_task_id.as_deref() == Some(task_id))
        .collect();
    subtasks.sort_by_key(|subtask| (subtask.created_at, subtask.id.clone()));

    let me = app.context.account().current_user_id().ok().flatten();
    let projects = app.store.projects().unwrap_or_default();
    let is_copy_only = rows::copy_only(&task, &lists, &projects, me.as_deref());

    // The leading control and what a tap on it does, from the functions a row uses (ADEV-263), so
    // a shell never works out whose task this is. Additive: absent means an older core.
    let leading = if is_copy_only {
        rows::LeadingControl::Copy
    } else {
        rows::LeadingControl::for_task(task.assignee_id.as_deref(), me.as_deref())
    };
    let leading_action = match leading.action(rows::Surface::Detail, me.as_deref()) {
        rows::LeadingAction::Complete => "complete",
        rows::LeadingAction::OpenPicker => "openPicker",
        rows::LeadingAction::Copy => "copy",
    };

    // The BOARD STATE row (task 5221e43f): the task's board's columns as chips, Done left out,
    // only for a board task and never for a read-only viewer. The rule is shared
    // with the web and both Apple clients and asked here, not restated. `null` means no row.
    let board_state = rows::detail::shows_board_state(
        rows::detail::is_task_in_project(&task, &lists),
        is_copy_only,
    )
    .then(|| {
        let columns = super::board::task_columns(app, &task);
        let current = crate::board::column_for(&task, &columns);
        serde_json::json!({
            "current": current,
            "chips": rows::detail::board_state_chips(&columns).iter().map(|column| serde_json::json!({
                "id": column.id,
                "name": column.name,
                "kind": column.kind,
                "isCurrent": column.id == current,
            })).collect::<Vec<_>>(),
        })
    });

    // The WAITING ON row (task 69a840a4). Drawn from whatever is cached, so it appears with the
    // rest of the screen and with no network at all; `TaskBlockers` is the round trip that
    // corrects it. `null` means no row, exactly as `boardState` does — the shell holds no
    // predicate of its own. Unlike the state row this one survives a read-only viewer: chips are
    // information, and knowing a task is held is worth having even when you cannot lift the block.
    let dependencies = app.context.dependencies().cached(task_id);
    let blockers = rows::detail::shows_task_blockers(
        rows::detail::is_task_in_project(&task, &lists),
        is_copy_only,
        dependencies
            .as_ref()
            .is_some_and(|it| !it.blocked_by.is_empty()),
    )
    .then(|| {
        let dependencies = dependencies.unwrap_or_default();
        serde_json::json!({
            // Every chip, in the server's order, with no cap and no "+n more": a blocker the
            // reader cannot see is counted and drawn, because it still blocks.
            "chips": dependencies.blocked_by,
            "canEdit": !is_copy_only,
        })
    });

    // The task this one is a subtask of, for iOS's "Parent task:" link (AATD-52).
    let parent = task
        .parent_task_id
        .as_deref()
        .and_then(|id| app.context.tasks().task(id).ok().flatten())
        .map(|parent| serde_json::json!({ "id": parent.id, "title": parent.title }));

    // Repeated completions, folded as iOS folds them (AATD-53).
    let streaks = rows::comment::streaks(&comments, offset);

    Response::ok(serde_json::json!({
        "streaks": streaks,
        "parent": parent,
        "blockers": blockers,
        // What this task's list permits, so the screen offers a control only where it would work
        // (task 897e25c5, spec §11.2). Decided here and not in a view: a GitHub board with no
        // Priority field mapped answers `priority: false`, and a shell that worked that out from
        // `backend` would be the fourth implementation of the rule — the one that offers a picker
        // whose write 403s. Which list decides is the task's OWN first domain membership, the same
        // walk the board-state row takes.
        "supports": super::supports_json(rows::detail::deciding_list_for_task(&task, &lists)),
        // The description as blocks to draw, beside the text to edit: the web renders one and
        // edits the other, and a shell handed only the text drew `**bold**` with its asterisks
        // (task 11cfaf6d). Which markdown means what is `crate::markdown`, mirrored from web.
        // A relative link opens on this App's own server (`Config.base_url`, AWTD-1630).
        "descriptionBlocks": crate::markdown::render(
            task.description_text(),
            app.context.client.base_url(),
        ),
        "task": task,
        "fieldOrder": rows::detail::field_order()
            .iter()
            .map(|field| field.name())
            .collect::<Vec<_>>(),
        "priorityGlyph": rows::detail::priority_glyph(task.priority),
        "due": due_json(&rows::DueLabel::for_due(
            task.due_date_time,
            task.is_all_day,
            now,
            offset,
        )),
        "isOverdue": filters::is_overdue(&task, now, offset),
        // The timer, running or not: the section is shown while one runs, and a task with recorded
        // time keeps its caption, so hiding the section never hides the data.
        "timer": timer_state(app, &task),
        // A custom repeat cannot describe itself in a chip: "Custom" says nothing, and the pattern
        // does not fit beside a date and a time. The detail gives it its own row, worded exactly
        // as the picker words it, or the same repeat reads two ways on one screen.
        "repeatSummary": rows::repeat::summary(
            task.repeating,
            task.repeating_data.as_ref(),
            task.repeat_from,
        ),
        "listChips": chips,
        "assignee": assignee,
        // Closed as anything but done, and the address the menu's "Copy link" copies — the same
        // one the web's own task links carry, built here so one place knows its shape. A task
        // that has not reached the server yet has no address (task 016ce981).
        "isCanceled": task.is_canceled(),
        // A task in a public list the reader cannot edit (task f6bc59e8): the header offers a
        // copy where the checkbox would be, and the text is not for editing.
        "isCopyOnly": is_copy_only,
        // The assignee's initials, for the mark drawn while their photo is missing (DS38, task
        // `5375ed43`). Null with nobody assigned; an id we hold no record for still answers the
        // neutral fallback, so a shell never words its own.
        "assigneeInitials": task
            .assignee_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .map(|id| rows::json::initials_for(id, assignee.as_ref())),
        "leading": super::row_json::leading_json(&leading, assignee.as_ref()),
        "action": leading_action,
        "boardState": board_state,
        // Whether to DRAW the identifier here, and whether to offer "Copy task id" — the shared
        // show-rule (`rows::identifier`, fixture `task-identifiers.json`), asked once so the shell
        // holds no predicate. The two disagree on purpose for a task that has left every board: it
        // stops showing its key and goes on being copyable, because the key still resolves.
        "showsIdentifier": rows::identifier::shows_identifier(
            rows::Surface::Detail,
            task.identifier.as_deref().is_some_and(|id| !id.is_empty()),
            rows::detail::is_task_in_project(&task, &lists),
        ),
        "offersCopyIdentifier": rows::identifier::offers_copy_identifier(
            task.identifier.as_deref().is_some_and(|id| !id.is_empty()),
        ),
        "link": (!crate::model::is_temp_id(&task.id))
            .then(|| format!("{}/tasks/{}", app.context.client.base_url(), task.id)),
        "comments": comments,
        "subtasks": subtasks.iter().map(|subtask| serde_json::json!({
            "id": subtask.id,
            "title": subtask.title,
            "completed": subtask.completed,
            "isPending": crate::model::is_temp_id(&subtask.id),
        })).collect::<Vec<_>>(),
    }))
}

/// Refresh one task's dependencies from the server, and answer with them (task 69a840a4).
pub(super) async fn task_blockers(app: &App, task_id: &str) -> Response {
    match app.context.dependencies().refresh(task_id).await {
        Ok(dependencies) => Response::ok(dependencies),
        // Offline is not a failure for a row that already has something to draw: the cache is the
        // answer, and the refresh is the correction. Only a task with nothing cached reports the
        // error, because then there is genuinely nothing to show.
        Err(error) => match app.context.dependencies().cached(task_id) {
            Some(cached) => Response::ok(cached),
            None => Response::failed(error.into()),
        },
    }
}

pub(super) async fn add_task_blocker(app: &App, task_id: &str, blocking_task_id: &str) -> Response {
    match app
        .context
        .dependencies()
        .add_now(task_id, blocking_task_id)
        .await
    {
        Ok(dependencies) => Response::ok(dependencies),
        Err(error) => Response::failed(error.into()),
    }
}

pub(super) async fn remove_task_blocker(
    app: &App,
    task_id: &str,
    blocking_task_id: &str,
) -> Response {
    match app
        .context
        .dependencies()
        .remove_now(task_id, blocking_task_id)
        .await
    {
        Ok(dependencies) => Response::ok(dependencies),
        Err(error) => Response::failed(error.into()),
    }
}

/// The candidates the "Wait on a task…" picker may offer.
///
/// Two characters is the threshold — `services::search::MINIMUM_QUERY_LENGTH`, not a number
/// written again here — and below it the answer is an empty list rather than every task in the
/// account. The three exclusions and the same-board ranking are
/// `services::dependency::pickable`, stated there so the shell chooses nothing.
///
/// **The server's `GET /api/v1/search` first**, as the spec asks: its permission filter is in the
/// query, so a task synced before a share was revoked is not offered (CONTRACTS D32). Offline, or
/// when the search fails, this machine's cache with the shared grammar — a picker that works on a
/// plane beats one that says nothing.
pub(super) async fn task_blocker_candidates(
    app: &App,
    task_id: &str,
    query: &str,
    limit: Option<usize>,
) -> Response {
    let trimmed = query.trim();
    let lists = app.store.lists().unwrap_or_default();
    let results = match server_search(app, trimmed).await {
        Some(found) => found,
        None => match cache_search(app, trimmed, &lists) {
            Ok(found) => found,
            Err(response) => return response,
        },
    };

    let dependencies = app
        .context
        .dependencies()
        .cached(task_id)
        .unwrap_or_default();

    // The task's own lists, so its neighbours rank first — web's `rankBlockerCandidates` passes
    // `task.lists`, not every list on the board. A task on no list ranks everything equally,
    // which is the honest answer rather than an arbitrary one.
    let board_list_ids: Vec<String> = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task.effective_list_ids(),
        _ => Vec::new(),
    };

    let offerable =
        crate::services::dependency::pickable(&results, task_id, &dependencies, &board_list_ids);
    let total = offerable.len();
    let candidates: Vec<serde_json::Value> = offerable[..limit.unwrap_or(total).min(total)]
        .iter()
        .map(|task| {
            serde_json::json!({
                "id": task.id,
                "title": task.title,
                "identifier": task.identifier,
                "completed": task.completed,
            })
        })
        .collect();

    Response::ok(serde_json::json!({ "candidates": candidates }))
}

/// The quick date and time choices for one task.
///
/// Each carries the instant it means, so the shell shows a label and sends back a value it did not
/// have to compute. `isSelected` uses the same day arithmetic the row labels use, which is why
/// `rows::day_offset` is public: a quick-pick row deciding for itself is how the tick lands on the
/// wrong row for anybody west of UTC.
/// What a calendar day means for one task.
///
/// Answers in the same shape a quick pick does, so the shell takes it down the path it already
/// has rather than growing a second one.
pub(super) fn due_date_on_day(app: &App, task_id: &str, day: &str) -> Response {
    let Ok(day) = day.parse::<jiff::civil::Date>() else {
        // 400: the caller sent something this command cannot mean, which is not a failure of the
        // account, the network or the cache.
        return Response::failed(Failure::refused(400, "day must be YYYY-MM-DD"));
    };
    let task = match app.store.task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => {
            return Response::failed(
                crate::services::ServiceError::NotFound {
                    kind: "task",
                    id: task_id.to_string(),
                }
                .into(),
            )
        }
        Err(error) => return Response::failed(error.into()),
    };

    let picked = rows::due_picks::on_day(
        day,
        task.due_date_time,
        task.is_all_day,
        &app.clock.time_zone(),
    );
    Response::ok(serde_json::json!({
        "dueDateTime": date::format(picked),
        "isAllDay": task.is_all_day,
    }))
}

/// A time of day from a picker, on the task's own day, as a timed due date (AATD-25). The same
/// day the quick time picks use, so "14:30" and "Afternoon" land on the same date.
pub(super) fn due_date_at_time(app: &App, task_id: &str, hour: u32, minute: u32) -> Response {
    let task = match app.store.task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    // The zone, not today's offset: a time on a day across a daylight-saving change takes that
    // day's offset (AITD-561).
    let zone = app.clock.time_zone();
    let anchor =
        rows::due_picks::time_anchor(task.due_date_time, task.is_all_day, app.clock.now(), &zone);
    Response::ok(serde_json::json!({
        "dueDateTime": date::format(rows::due_picks::with_time(hour, minute, anchor, &zone)),
        "isAllDay": false,
    }))
}

/// Taking the time off a task: all-day, on the day it was already showing (task 0616f2d1).
///
/// The inverse of [`due_date_at_time`], and the reason it is a command at all is that the obvious
/// shell-side write — the instant it had, with `isAllDay: true` — moves the date. See
/// `rows::due_picks::to_all_day`.
pub(super) fn due_date_all_day(app: &App, task_id: &str) -> Response {
    let task = match app.store.task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    // An all-day task is already its own day at UTC midnight and must not be recomputed: west of
    // UTC that midnight reads as the previous afternoon, so it would walk backwards a day a tap.
    // A task with no date has no day to keep.
    let kept = match task.due_date_time {
        Some(due) if !task.is_all_day => {
            Some(rows::due_picks::to_all_day(due, &app.clock.time_zone()))
        }
        other => other,
    };
    Response::ok(serde_json::json!({
        "dueDateTime": kept.map(date::format),
        "isAllDay": true,
    }))
}

/// The quick date and time picks for a task, or for the date an editor holds (`draft`).
///
/// A date pick is iOS's (D48): the reader's calendar day, `n` days on, as an all-day date at UTC
/// midnight — a timed task picked onto "Tomorrow" becomes all-day tomorrow, as iOS's date picker
/// writes it. A time pick is that hour on the task's own day: an all-day task's calendar date
/// (never the local reading of its UTC midnight, which is the day before west of UTC), a timed
/// task's local day, or today when there is no date.
pub(super) fn due_date_options(
    app: &App,
    task_id: Option<&str>,
    draft: Option<crate::app::command::DueDraft>,
) -> Response {
    let (due, is_all_day) = match (draft, task_id) {
        (Some(draft), _) => (draft.due_date_time, draft.is_all_day),
        (None, Some(task_id)) => match app.context.tasks().task(task_id) {
            Ok(Some(task)) => (task.due_date_time, task.is_all_day),
            Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
            Err(error) => return Response::failed(error.into()),
        },
        (None, None) => (None, false),
    };

    let now = app.clock.now();
    let offset = app.clock.utc_offset();
    // Each pick resolves its local time with its own day's offset (AITD-561); `offset` is only
    // for `day_offset`, which shares its reading with the rows.
    let zone = app.clock.time_zone();

    let dates: Vec<serde_json::Value> = rows::due_picks::DATE_OPTIONS
        .iter()
        .map(|option| {
            let days = option.days_from_today;
            serde_json::json!({
                "titleKey": option.title_key,
                "daysFromToday": days,
                "dueDateTime": date::format(rows::due_picks::all_day_pick(days, now, &zone)),
                "isAllDay": true,
                "isSelected": due.is_some_and(|due| {
                    rows::day_offset(due, is_all_day, now, offset) == days
                }),
            })
        })
        .collect();

    // The hour goes on the task's own day.
    let day_anchor = rows::due_picks::time_anchor(due, is_all_day, now, &zone);
    let times: Vec<serde_json::Value> = rows::due_picks::TIME_OPTIONS
        .iter()
        .map(|option| {
            let picked = rows::due_picks::with_hour(option.hour, day_anchor, &zone);
            serde_json::json!({
                "titleKey": option.title_key,
                "hour": option.hour,
                "dueDateTime": date::format(picked),
                // An all-day task has no time, so nothing is selected until one is chosen.
                "isSelected": !is_all_day
                    && due.is_some_and(|due| {
                        i64::from(zone.to_datetime(due).hour()) == i64::from(option.hour)
                    }),
            })
        })
        .collect();

    Response::ok(serde_json::json!({
        "isAllDay": is_all_day,
        "dueDateTime": due.map(date::format),
        "dates": dates,
        "times": times,
    }))
}

/// Search the cache, and answer with rows rather than tasks.
///
/// Rows, because a result list is a list: it draws the same way, needs the same due labels and the
/// same leading control, and returning raw tasks would leave the shell to project them — which is
/// the one thing it is not allowed to do.
/// `splice`: the account's subtask display and the open list's subtask setting, when the shell
/// draws subtasks under its results (iOS, AITD-460).
pub(super) fn search_tasks(
    app: &App,
    query: &str,
    scope: crate::services::search::SearchScope,
    limit: Option<usize>,
    splice: Option<(String, Option<bool>)>,
) -> Response {
    let mut tasks = match app.store.tasks() {
        Ok(tasks) => tasks,
        Err(error) => return Response::failed(error.into()),
    };
    // iOS's store order, so results the sort cannot tell apart fall as they do on iOS (AITD-460).
    tasks.sort_by(filters::display_order);
    let lists = app.store.lists().unwrap_or_default();
    // Everyone the query might name by handle, and everyone the rows might draw.
    let users = app.store.users().unwrap_or_default();
    let current_user_id = app.context.account().current_user_id().ok().flatten();
    let now = app.clock.now();
    let offset = app.clock.utc_offset();
    let found = crate::services::search::search_tasks(
        &tasks,
        query,
        &scope,
        &crate::services::search::SearchContext {
            lists: &lists,
            users: &users,
            current_user_id: current_user_id.as_deref(),
            now,
            offset,
        },
    );

    // iOS draws a result's subtasks under it, by the completion filter a list shows by default
    // (`TaskListView.computeFilteredTasks`): the search chose the parents, not their parts.
    let indented = splice.as_ref().is_some_and(|(display, show_subtasks)| {
        filters::subtasks::should_splice(*show_subtasks, Some(display))
    });
    let default_view = crate::model::TaskList::new("", "");
    let subtasks: Vec<crate::model::Task> = tasks
        .iter()
        .filter(|task| indented && task.parent_task_id.is_some())
        .cloned()
        .collect();
    let found: Vec<&crate::model::Task> = filters::subtasks::splice_refs(
        &found.iter().collect::<Vec<_>>(),
        &subtasks.iter().collect::<Vec<_>>(),
        indented,
        |task| filters::shown_by_completion(task, &default_view, now, offset),
    );

    let total = found.len();
    let window = &found[..limit.unwrap_or(total).min(total)];

    let depths = std::collections::HashMap::new();
    let counts = rows::subtask_counts(&tasks);
    let projects = app.store.projects().unwrap_or_default();

    let context = RowContext {
        current_user_id: current_user_id.as_deref(),
        surface: rows::Surface::ListRow,
        now,
        offset,
        lists: &lists,
        projects: &projects,
        hidden_list_ids: &[],
        users: &users,
        // Results are flat. A search result indented under a parent that did not match reads as a
        // hierarchy that is not there.
        depths: &depths,
        subtask_counts: &counts,
    };

    Response::ok(serde_json::json!({
        "total": total,
        "offset": 0,
        "rows": serialize_rows(&TaskRow::build_all(window, &context)),
    }))
}

/// What a task's timer is doing, running or not.
pub(super) fn timer_state(
    app: &App,
    task: &crate::model::Task,
) -> crate::services::timer::TimerState {
    let started = app
        .store
        .metadata(&crate::services::timer::started_key(&task.id))
        .ok()
        .flatten()
        .and_then(|stamp| crate::model::date::parse(&stamp));
    crate::services::timer::TimerState {
        is_running: started.is_some(),
        started_at: started,
        logged_minutes: task.timer_duration.unwrap_or(0),
        last_value: task.last_timer_value.clone(),
    }
}

/// Start timing a task.
///
/// Starting one that is already running keeps the original start rather than resetting it: two
/// clicks on a button should not quietly discard the first ten minutes.
pub(super) fn start_timer(app: &App, task_id: &str) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let key = crate::services::timer::started_key(task_id);
    if app.store.metadata(&key).ok().flatten().is_none() {
        let now = crate::model::date::format(app.clock.now());
        if let Err(error) = app.store.set_metadata(&key, &now) {
            return Response::failed(error.into());
        }
    }
    Response::ok(timer_state(app, &task))
}

/// Stop timing, and add what the session was worth to the task.
pub(super) fn stop_timer(app: &App, task_id: &str) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let key = crate::services::timer::started_key(task_id);
    let started = app
        .store
        .metadata(&key)
        .ok()
        .flatten()
        .and_then(|stamp| crate::model::date::parse(&stamp));
    let Some(started) = started else {
        // Nothing was running. Not an error: two clicks on Stop is an ordinary thing to do.
        return Response::ok(timer_state(app, &task));
    };

    let minutes = crate::services::timer::minutes_between(started, app.clock.now());
    // Empty rather than deleted: the store keeps metadata by key, and an empty value reads as "not
    // running" everywhere it is looked at — `date::parse` answers None for it.
    if let Err(error) = app.store.set_metadata(&key, "") {
        return Response::failed(error.into());
    }

    if minutes == 0 {
        return Response::ok(timer_state(app, &task));
    }
    let changes = crate::services::TaskChanges {
        timer_duration: Some(Some(task.timer_duration.unwrap_or(0) + minutes)),
        last_timer_value: Some(Some(crate::services::timer::last_value(minutes))),
        ..Default::default()
    };
    match app.context.tasks().update(task_id, &changes) {
        Ok(task) => Response::ok(timer_state(app, &task)),
        Err(error) => Response::failed(error.into()),
    }
}

/// A link other people can open, minted on the server like the web's (task 016ce981). A task that
/// has not reached the server yet has no id the server knows, so there is nothing to mint.
pub(super) async fn share_task(app: &App, task_id: &str) -> Response {
    if crate::model::is_temp_id(task_id) {
        return Response::failed(Failure::bad_request(
            "this task has not reached the server yet, so it cannot be shared",
        ));
    }
    match app.context.share().link_for_task(task_id).await {
        Ok(url) => Response::ok(serde_json::json!({ "url": url })),
        Err(error) => Response::failed(error.into()),
    }
}

/// The repeat presets and this task's own repeat, described.
///
/// Setting one is an ordinary `updateTask` carrying `repeating`, `repeatFrom` and
/// `repeatingData` — the same three fields the API takes — so there is no separate write.
pub(super) fn repeat_options(app: &App, task_id: &str) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };

    Response::ok(serde_json::json!({
        "repeating": task.repeating,
        "repeatFrom": task.repeat_from,
        "pattern": task.repeating_data,
        "presets": rows::repeat::presets(task.repeating),
        "summary": rows::repeat::summary(
            task.repeating,
            task.repeating_data.as_ref(),
            task.repeat_from,
        ),
    }))
}

/// What the detail's list editor shows for a task (task d3f3b111). The rules are
/// `rows::list_picks`; this only finds the task and hands over every list.
pub(super) fn list_picks(
    app: &App,
    task_id: Option<&str>,
    list_ids: Option<Vec<String>>,
    query: &str,
    as_toggles: bool,
) -> Response {
    let selected = match (list_ids, task_id) {
        (Some(ids), _) => ids,
        (None, Some(task_id)) => match app.context.tasks().task(task_id) {
            Ok(Some(task)) => task.effective_list_ids(),
            Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
            Err(error) => return Response::failed(error.into()),
        },
        (None, None) => Vec::new(),
    };
    let lists = app.store.lists().unwrap_or_default();
    if as_toggles {
        return Response::ok(rows::list_picks::toggles(&selected, &lists, query));
    }
    Response::ok(rows::list_picks::picks(&selected, &lists, query))
}

/// Change which lists a task is in, by editing the set it has. One write through the task
/// service, which journals it for the Outbox like any other edit.
pub(super) fn change_task_lists(
    app: &App,
    task_id: &str,
    edit: impl FnOnce(&mut Vec<String>),
) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let mut list_ids = task.effective_list_ids();
    edit(&mut list_ids);
    answer(app.context.tasks().set_lists(task_id, list_ids))
}

/// The editor's **Create "…"**: a list in one of the web's colours, with the privacy the task's
/// other lists have, and the task filed in it — two Outbox entries, the second depending on the
/// first's id.
pub(super) fn create_list_for_task(app: &App, task_id: &str, name: &str) -> Response {
    let name = name.trim();
    if name.is_empty() {
        return Response::failed(Failure::bad_request("a list needs a name"));
    }
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let lists = app.store.lists().unwrap_or_default();
    let mut list_ids = task.effective_list_ids();
    let siblings = list_ids
        .iter()
        .filter_map(|id| lists.iter().find(|list| &list.id == id));
    let privacy = rows::list_picks::privacy_for_new_list(siblings);

    let list = match app.context.lists().create_with(
        name,
        Some(rows::list_picks::random_list_color().to_string()),
        Some(privacy),
    ) {
        Ok(list) => list,
        Err(error) => return Response::failed(error.into()),
    };
    list_ids.push(list.id.clone());
    match app.context.tasks().set_lists(task_id, list_ids) {
        Ok(task) => Response::ok(serde_json::json!({ "list": list, "task": task })),
        Err(error) => Response::failed(error.into()),
    }
}

/// What a shell may hold ahead of the cache when it asks who a task can be assigned to.
pub(super) struct AssigneeInputs<'a> {
    pub task_id: Option<&'a str>,
    pub list_ids: Option<Vec<String>>,
    pub discovered: &'a [crate::model::User],
    pub agents: Option<Vec<crate::model::User>>,
    pub current_user: Option<crate::model::User>,
}

/// Who a task can be assigned to, in the order the picker shows them — iOS's rule (D47). The
/// shell's own inputs win over the cache's; see [`Command::AssigneeOptions`].
pub(super) fn assignee_options(app: &App, inputs: AssigneeInputs<'_>) -> Response {
    let task = match inputs.task_id {
        Some(task_id) => match app.context.tasks().task(task_id) {
            Ok(Some(task)) => Some(task),
            Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
            Err(error) => return Response::failed(error.into()),
        },
        None => None,
    };

    let lists = app.store.lists().unwrap_or_default();
    let agents: Vec<crate::model::User> = inputs.agents.unwrap_or_else(|| {
        app.store
            .users()
            .unwrap_or_default()
            .into_iter()
            .filter(|user| user.is_agent())
            .collect()
    });
    let current_user = inputs
        .current_user
        .or_else(|| app.context.account().current_user().ok().flatten());
    let list_ids = inputs.list_ids.unwrap_or_else(|| {
        task.as_ref()
            .map(|task| task.effective_list_ids())
            .unwrap_or_default()
    });
    let project_agents = project_agents(app, &lists, &list_ids);
    let options = crate::rows::assignee::options(&crate::rows::assignee::AssigneeSources {
        lists: &lists,
        task_list_ids: &list_ids,
        discovered: inputs.discovered,
        agents: &agents,
        project_agents: &project_agents,
        current_user: current_user.as_ref(),
        ..Default::default()
    });

    // Several people at once where a list in play allows it (a GitHub board), iOS's
    // AssigneeSelection.allowsMultiple; the chosen ones, primary first (AATD-51).
    let allows_multiple = lists
        .iter()
        .any(|list| list_ids.contains(&list.id) && list.supports_multiple_assignees());
    Response::ok(serde_json::json!({
        "assigneeId": task.as_ref().and_then(|task| task.assignee_id.clone()),
        "assigneeIds": task.as_ref().map(|task| task.all_assignee_ids()).unwrap_or_default(),
        "allowsMultiple": allows_multiple,
        "maximum": crate::rows::assignee::MAXIMUM_ASSIGNEES,
        "options": options,
    }))
}

/// The agents in the projects these lists are in (ADEV-1682), as far as this device knows them.
fn project_agents(
    app: &App,
    lists: &[crate::model::TaskList],
    list_ids: &[String],
) -> Vec<crate::model::User> {
    let projects = app.store.projects().unwrap_or_default();
    lists
        .iter()
        .filter(|list| list_ids.contains(&list.id))
        .filter_map(|list| {
            crate::services::project_members::people_behind(&app.store, list, &projects)
        })
        .flat_map(|people| people.agents().cloned().collect::<Vec<_>>())
        .collect()
}

/// Tap one person in a multi-assignee picker (AATD-51): iOS's toggle rule, written as the task's
/// assignees, primary first.
pub(super) fn toggle_assignee(app: &App, task_id: &str, user_id: Option<&str>) -> Response {
    let task = match app.context.tasks().task(task_id) {
        Ok(Some(task)) => task,
        Ok(None) => return Response::failed(Failure::not_found("task", task_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let current: Vec<String> = task
        .all_assignee_ids()
        .into_iter()
        .map(str::to_string)
        .collect();
    let agents: Vec<String> = app
        .store
        .users()
        .unwrap_or_default()
        .into_iter()
        .filter(|user| user.is_agent())
        .map(|user| user.id)
        .collect();
    let next = crate::rows::assignee::toggling(user_id, &current, &agents);
    match changes_from_json(&serde_json::json!({
        "assigneeIds": next,
        "assigneeId": next.first(),
    })) {
        Ok(changes) => answer(app.context.tasks().update(task_id, &changes)),
        Err(failure) => Response::failed(failure),
    }
}

/// What quick-add's leading control shows before anything is typed, and who it may offer
/// (task 8aa5732c).
///
/// The answer is produced by making the draft that [`create_task`] would make and reading it back,
/// rather than by a second copy of the same rules. The control is a PREVIEW of the task about to
/// exist: if it said "unassigned" and the created task came out assigned — which is exactly what
/// `list_defaults` does for a list with no default (task e2505d10) — the picker would be lying about
/// its own effect. One code path, so it cannot drift.
///
/// Whose face goes on the control is [`crate::rows::LeadingControl::for_task`], the same rule the
/// rows use, in list mode, because this sits above a list.
pub(super) fn quick_add_defaults(
    app: &App,
    list_id: Option<&str>,
    chosen_assignee: Option<&str>,
    chosen_priority: Option<i64>,
) -> Response {
    let lists = app.store.lists().unwrap_or_default();
    let list = list_id.and_then(|id| lists.iter().find(|list| list.id == id));
    let me = app.context.account().current_user_id().ok().flatten();

    // An empty title: nothing has been typed yet, and no field of the draft this reads depends on
    // one. Smart parsing is deliberately NOT run — it reads priority out of a sentence, and a
    // control that changed as somebody typed "urgent" would fight the choice they made in it.
    let mut draft = TaskDraft::new("");
    // What the person has picked so far counts as said at the door, exactly as it will when
    // `createTask` runs: the list's default fills in only what is still unsaid.
    let given = crate::services::list_defaults::Given {
        assignee: chosen_assignee.is_some(),
        priority: chosen_priority.is_some(),
        ..Default::default()
    };
    // `"unassigned"` is a choice, not a user id — the same spelling a list's own default uses.
    if let Some(assignee) = chosen_assignee {
        draft.assignee_id = match assignee {
            "unassigned" | "" => None,
            id => Some(id.to_string()),
        };
    }
    if let Some(priority) = chosen_priority {
        draft.priority = crate::model::Priority::from_i64(priority);
    }
    if let Some(list) = list {
        draft.list_ids = vec![list.id.clone()];
        crate::services::list_defaults::apply(
            &mut draft,
            given,
            list,
            me.as_deref(),
            app.clock.now(),
            &app.clock.time_zone(),
        );
    } else if !given.assignee {
        // A pseudo-list — My Tasks — has no defaults to apply, and the web falls back to the
        // current user there rather than to nobody (`components/quick-add.tsx`).
        draft.assignee_id = me.clone();
    }

    let known = app.store.users().unwrap_or_default();
    let agents: Vec<crate::model::User> = known
        .iter()
        .filter(|user| user.is_agent())
        .cloned()
        .collect();
    let current_user = app.context.account().current_user().ok().flatten();
    // Whoever the defaults just chose has to be representable, or the picker cannot show its own
    // starting value for a list whose default assignee is not one of its loaded members.
    let chosen =
        crate::rows::assignee::resolve(draft.assignee_id.as_deref(), &[known.as_slice()], None);
    let list_ids: Vec<String> = draft.list_ids.clone();
    let project_agents = project_agents(app, &lists, &list_ids);
    let options = crate::rows::assignee::options(&crate::rows::assignee::AssigneeSources {
        lists: &lists,
        task_list_ids: &list_ids,
        agents: &agents,
        project_agents: &project_agents,
        current_assignee: chosen.as_ref(),
        current_user: current_user.as_ref(),
        ..Default::default()
    });

    let leading =
        crate::rows::LeadingControl::for_task(draft.assignee_id.as_deref(), me.as_deref());

    Response::ok(serde_json::json!({
        "priority": draft.priority.as_i64(),
        "assigneeId": draft.assignee_id,
        "leading": super::row_json::leading_json(&leading, chosen.as_ref()),
        "options": options,
    }))
}

/// Read an edit from the shape the shell sends.
///
/// A field that is **present and null** clears; a field that is **absent** is left alone. That is
/// the distinction [`TaskChanges`] exists for, and reading it from JSON is the only place it can be
/// lost — `Option<Option<T>>` through serde needs the double wrap spelled out, which is why this is
/// hand-written rather than derived.
pub(super) fn changes_from_json(value: &serde_json::Value) -> Result<TaskChanges, Failure> {
    let object = value
        .as_object()
        .ok_or_else(|| Failure::bad_request("changes must be an object"))?;
    let mut changes = TaskChanges::default();

    for (key, value) in object {
        let clearable_date = |value: &serde_json::Value| -> Option<Option<_>> {
            match value {
                serde_json::Value::Null => Some(None),
                serde_json::Value::String(text) => Some(date::parse(text)),
                _ => None,
            }
        };
        match key.as_str() {
            "title" => changes.title = value.as_str().map(str::to_string),
            "description" => changes.description = value.as_str().map(str::to_string),
            "priority" => changes.priority = value.as_i64().map(crate::model::Priority::from_i64),
            "dueDateTime" => changes.due_date_time = clearable_date(value),
            "reminderTime" => changes.reminder_time = clearable_date(value),
            "isAllDay" => changes.is_all_day = value.as_bool(),
            "assigneeId" => {
                changes.assignee_id = Some(value.as_str().map(str::to_string));
            }
            "assigneeIds" => {
                changes.assignee_ids = serde_json::from_value(value.clone()).ok();
            }
            "repeating" => {
                changes.repeating = Some(serde_json::from_value(value.clone()).unwrap_or(None));
            }
            "repeatingData" => {
                changes.repeating_data =
                    Some(serde_json::from_value(value.clone()).unwrap_or(None));
            }
            "repeatFrom" => {
                changes.repeat_from = serde_json::from_value(value.clone()).ok();
            }
            "listIds" => {
                changes.list_ids = serde_json::from_value(value.clone()).ok();
            }
            "parentTaskId" => changes.parent_task_id = Some(value.as_str().map(str::to_string)),
            "statusRole" => changes.status_role = Some(value.as_str().map(str::to_string)),
            "isPrivate" => changes.is_private = value.as_bool(),
            "timerDuration" => changes.timer_duration = Some(value.as_i64()),
            "lastTimerValue" => changes.last_timer_value = Some(value.as_str().map(str::to_string)),
            // `completed` is deliberately absent. Completing a task through an update skips the
            // repeat rollover, which is rule 2 of README.md — so the shell cannot ask
            // for it here even by accident.
            "completed" | "completedAt" => {
                return Err(Failure::bad_request(
                    "complete a task with completeTask, which rolls repeating tasks over",
                ))
            }
            _ => {}
        }
    }
    Ok(changes)
}

/// `GET /api/v1/search`, read as tasks: `{ tasks: [{ id, title, completed, lists: [{ id }] }] }`.
/// Nothing when the query is under the threshold or the search could not be asked.
async fn server_search(app: &App, query: &str) -> Option<Vec<crate::model::Task>> {
    if query.chars().count() < crate::services::search::MINIMUM_QUERY_LENGTH {
        return Some(Vec::new());
    }
    let client = &app.context.client;
    let answer = client
        .send(
            client
                .get(crate::api::endpoints::SEARCH)
                .query("q", Some(query.to_string())),
        )
        .await
        .ok()?;
    let hits = answer.get("tasks")?.as_array()?;
    Some(
        hits.iter()
            .filter_map(|hit| {
                let id = hit.get("id")?.as_str()?;
                let mut task = crate::model::Task::new(id, hit.get("title")?.as_str()?);
                task.identifier = hit
                    .get("identifier")
                    .and_then(|identifier| identifier.as_str())
                    .map(str::to_string);
                task.completed = hit
                    .get("completed")
                    .and_then(|done| done.as_bool())
                    .unwrap_or(false);
                task.list_ids = hit
                    .get("lists")
                    .and_then(|lists| lists.as_array())
                    .map(|lists| {
                        lists
                            .iter()
                            .filter_map(|list| list.get("id")?.as_str().map(str::to_string))
                            .collect()
                    });
                Some(task)
            })
            .collect(),
    )
}

/// This machine's cache, with the shared search grammar — the offline answer.
fn cache_search(
    app: &App,
    trimmed: &str,
    lists: &[crate::model::TaskList],
) -> Result<Vec<crate::model::Task>, Response> {
    let tasks = app
        .store
        .tasks()
        .map_err(|error| Response::failed(error.into()))?;
    let users = app.store.users().unwrap_or_default();
    let current_user_id = app.context.account().current_user_id().ok().flatten();
    Ok(crate::services::search::search(
        &tasks,
        trimmed,
        &crate::services::search::SearchScope {
            list_id: None,
            // A completed task can still be a blocker — a chip draws one struck through — so the
            // picker offers them. Excluding them would make "why can I not find it" the first
            // thing anybody asks.
            include_completed: Some(true),
        },
        &crate::services::search::SearchContext {
            lists,
            users: &users,
            current_user_id: current_user_id.as_deref(),
            now: app.clock.now(),
            offset: app.clock.utc_offset(),
        },
    ))
}

/// Apply a drag in the subtask tree, by iOS's rules (AATD-42).
pub(super) fn nest_task(
    app: &App,
    task_id: &str,
    zone: &str,
    target_id: Option<String>,
    row_ids: Vec<String>,
) -> Response {
    use crate::rows::nesting::{self, Outcome, Zone};
    let zone = match (zone, target_id) {
        ("row", Some(target)) => Zone::OnRow(target),
        ("line", _) => Zone::Line,
        ("outdent", _) => Zone::Outdent,
        ("indent", _) => Zone::Indent(row_ids),
        (other, _) => {
            return Response::failed(Failure::bad_request(format!("unknown zone {other}")))
        }
    };
    let tasks = match app.store.tasks() {
        Ok(tasks) => tasks,
        Err(error) => return Response::failed(error.into()),
    };
    let by_id: std::collections::HashMap<String, &crate::model::Task> =
        tasks.iter().map(|task| (task.id.clone(), task)).collect();
    let Some(dragged) = by_id.get(task_id).copied() else {
        return Response::failed(Failure::not_found("task", task_id));
    };
    let outcome = nesting::outcome(&zone, dragged, &by_id);
    let parent = match &outcome {
        Outcome::MakeSubtask { parent_id } => Some(Some(parent_id.clone())),
        Outcome::MoveToTopLevel => Some(None),
        Outcome::ReorderOnly | Outcome::None => None,
    };
    if let Some(parent) = parent.clone() {
        let changes = TaskChanges {
            parent_task_id: Some(parent),
            ..Default::default()
        };
        if let Err(error) = app.context.tasks().update(task_id, &changes) {
            return Response::failed(error.into());
        }
    }
    Response::ok(serde_json::json!({
        "outcome": outcome.name(),
        "parentId": parent.flatten(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shell's multi-select assignee picker sends the whole list as `assigneeIds`. It was an
    /// unnamed key here, so it was dropped before the cache or the server heard of it (AITD-491).
    #[test]
    fn aitd_491_an_assignee_ids_edit_reaches_the_cache_and_the_wire() {
        let changes =
            changes_from_json(&serde_json::json!({ "assigneeIds": ["u2", "u1"] })).expect("reads");
        assert_eq!(
            changes.to_body()["assigneeIds"],
            serde_json::json!(["u2", "u1"])
        );

        let mut task = crate::model::Task::new("t1", "x");
        task.assignee_id = Some("u1".into());
        changes.apply(&mut task);
        assert_eq!(task.all_assignee_ids(), ["u2", "u1"], "first is primary");

        // Nobody: the primary goes with the list, or `all_assignee_ids` would still be empty for
        // the wrong reason and the row would keep the old face.
        let cleared = changes_from_json(&serde_json::json!({ "assigneeIds": [] })).expect("reads");
        cleared.apply(&mut task);
        assert_eq!(task.assignee_id, None);
        assert!(task.assignee.is_none());
        assert_eq!(cleared.to_body()["assigneeIds"], serde_json::json!([]));
    }
}
