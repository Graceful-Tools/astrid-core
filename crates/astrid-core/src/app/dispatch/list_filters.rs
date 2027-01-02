//! A list's filters and sort, and My Tasks' account-wide ones.
//!
//! Split out of one dispatch file by domain; the arms in `super::run` call these.

use super::*;

/// Every command about a list's filters, handed here whole by [`super::run`]
/// (task 8a91c5b0).
///
/// Every arm is short on purpose: it names a service call, and the service decides. An arm that
/// grew a rule would be a rule the shell's vocabulary had quietly acquired, in a file nobody
/// would look in for it.
pub(super) async fn run(app: &App, command: Command) -> Response {
    match command {
        Command::FilterOptions { list_id } => filter_options(app, &list_id).await,
        Command::SetFilter {
            list_id,
            field,
            value,
        } => set_filter(app, &list_id, &field, value.as_deref()).await,
        Command::FilteredLine {
            list_id,
            project_id,
            view,
        } => match Surface::of(list_id, project_id) {
            Ok(surface) => filtered_line(app, &surface, view)
                .map(Response::ok)
                .unwrap_or_else(Response::failed),
            Err(failure) => Response::failed(failure),
        },
        Command::FilteredLineHidden {
            list_id,
            project_id,
            hidden,
        } => match Surface::of(list_id, project_id).and_then(|surface| saved_view(app, &surface)) {
            Ok(view) => Response::ok(rows::filtered_line::hidden(&view, None, &hidden)),
            Err(failure) => Response::failed(failure),
        },
        Command::ClearFilters {
            list_id,
            project_id,
            view,
        } => match Surface::of(list_id, project_id) {
            Ok(surface) => clear_filters(app, &surface, view)
                .await
                .map(Response::ok)
                .unwrap_or_else(Response::failed),
            Err(failure) => Response::failed(failure),
        },
        // `super::run` is one exhaustive match over every variant and the groups it routes are
        // disjoint, so the compiler has already proved nothing else reaches this arm.
        _ => misrouted("list_filters"),
    }
}

/// What a list is filtered and sorted by, and what else it could be.
///
/// The rules are `crate::filters`; this is the sheet. Every value here is one those rules match on
/// — they are saved on the list and read by every client, so a value spelled differently would be
/// a filter the others keep and this one silently ignores.
pub(super) async fn filter_options(app: &App, list_id: &str) -> Response {
    let list = match held_list(app, list_id) {
        Ok(list) => list,
        Err(failure) => return Response::failed(failure),
    };
    // The list's default view (ADEV-694): the one control the sheet gains, "make this the default
    // for everyone", is drawn from `canSetDefaultView`, and `followsDefaultView` tells the sheet
    // whether the person is looking at the list's default or at a view of their own. My Tasks has
    // no list row, so neither is ever true there.
    let is_list = !crate::model::TaskList::is_synthesised_id(list_id);
    let can_set_default_view = is_list
        && app
            .context
            .account()
            .current_user_id()
            .ok()
            .flatten()
            .is_some_and(|me| {
                let projects = app.store.projects().unwrap_or_default();
                app.context
                    .lists()
                    .can_set_default_view(&me, &list, &projects)
            });
    // "Also in <list>" (ADEV-736): the other lists the viewer can see.
    let others = match app.context.lists().all() {
        Ok(lists) => lists,
        Err(error) => return Response::failed(error.into()),
    };
    // The Policy sort (ADEV-1065): offered when a trade-off policy applies to the list, the same
    // `effective.tradeoff` the policy sort reads (ADEV-273/321). My Tasks has no list policy.
    let policy_stated = is_list && policy_stated(app, list_id).await;
    // "Board state" (ADEV-1448) offers the columns of the board the list is on; My Tasks, which is
    // on none, offers the ones every board has.
    let columns = super::board::board_columns_with_rows(app, list.project_id.as_deref(), &others);
    let sheet = rows::filter_picks::options(&list, &others, &columns, policy_stated);
    Response::ok(serde_json::json!({
        "listId": list_id,
        "isFiltered": sheet.is_filtered,
        "groups": sheet.groups,
        "canSetDefaultView": can_set_default_view,
        "followsDefaultView": is_list && list.follows_default_view(),
    }))
}

/// The list whose filters a command is about. My Tasks is the account's preferences in a list's
/// shape, so one sheet and one line read either.
fn held_list(app: &App, list_id: &str) -> Result<crate::model::TaskList, Failure> {
    if list_id == crate::filters::my_tasks::VIRTUAL_ID {
        let preferences = app.context.account().my_tasks_preferences()?;
        return Ok(my_tasks_shape(&preferences));
    }
    app.context
        .lists()
        .list(list_id)?
        .ok_or_else(|| Failure::not_found("list", list_id))
}

/// What a header's "Filtered" line is over (ADEV-1706): a list, My Tasks among them, or a project.
enum Surface {
    List(String),
    Project(String),
}

impl Surface {
    fn of(list_id: Option<String>, project_id: Option<String>) -> Result<Self, Failure> {
        match (list_id, project_id) {
            (Some(id), None) => Ok(Surface::List(id)),
            (None, Some(id)) => Ok(Surface::Project(id)),
            _ => Err(Failure::bad_request("send one of listId and projectId")),
        }
    }
}

/// The view `surface` is saved with, in a list's shape, as the "Filtered" line reads it.
fn saved_view(app: &App, surface: &Surface) -> Result<crate::model::TaskList, Failure> {
    let id = match surface {
        Surface::List(id) => id,
        Surface::Project(id) => return Ok(super::board::saved_project_view(app, id)?.as_list()),
    };
    let mut list = held_list(app, id)?;
    if id == crate::filters::my_tasks::VIRTUAL_ID {
        // The sheet can show one priority; the line names every one that is on.
        let chosen = app
            .context
            .account()
            .my_tasks_preferences()?
            .filter_priority;
        if !chosen.is_empty() {
            let chosen: Vec<String> = chosen.iter().map(i64::to_string).collect();
            list.filter_priority = Some(chosen.join(","));
        }
    }
    Ok(list)
}

/// The "Filtered" line over `surface`, from what the cache holds. The rule is
/// [`rows::filtered_line`]; only where each surface keeps its filters is known here.
fn filtered_line(
    app: &App,
    surface: &Surface,
    view: astrid_rules::surface_header::View,
) -> Result<Option<rows::filtered_line::FilteredLine>, Failure> {
    let all = app.context.lists().all()?;
    // A project's "Also in" names its own lists; a list's, every list.
    let list = saved_view(app, surface)?;
    let (project_lists, project_id) = match surface {
        Surface::List(_) => (None, list.project_id.clone()),
        Surface::Project(id) => {
            let saved = super::board::saved_project_view(app, id)?;
            let rows: Vec<crate::model::TaskList> =
                crate::board_rows::resolve(saved.saved_list_ids.as_deref(), id, &all)
                    .into_iter()
                    .cloned()
                    .collect();
            (Some(rows), Some(id.clone()))
        }
    };
    let columns = super::board::board_columns_with_rows(app, project_id.as_deref(), &all);
    Ok(rows::filtered_line::line(&rows::filtered_line::Input {
        list: &list,
        live: None,
        view,
        lists: project_lists.as_deref().unwrap_or(&all),
        columns: &columns,
    }))
}

/// Do what the line's Clear says, and answer the line that is left.
async fn clear_filters(
    app: &App,
    surface: &Surface,
    view: astrid_rules::surface_header::View,
) -> Result<Option<rows::filtered_line::FilteredLine>, Failure> {
    use rows::filtered_line::ClearAction;
    let line = filtered_line(app, surface, view)?;
    let Some(clear) = line.as_ref().and_then(|line| line.clear.as_ref()) else {
        return Ok(line);
    };
    match (surface, &clear.action) {
        (Surface::List(id), ClearAction::Changes { changes })
            if id == crate::filters::my_tasks::VIRTUAL_ID =>
        {
            let account = app.context.account();
            let mut preferences = account.my_tasks_preferences()?;
            for (field, value) in changes {
                set_my_tasks_filter(&mut preferences, field, value.as_deref())?;
            }
            account.set_my_tasks_preferences(&preferences).await?;
        }
        (Surface::List(id), ClearAction::Changes { changes }) => {
            let changes = list_changes_from_json(&serde_json::json!(changes))?;
            app.context.lists().update(id, &changes)?;
        }
        (Surface::List(id), ClearAction::ReturnToDefaultView) => {
            app.context.lists().clear_to_default_view(id)?;
        }
        (Surface::Project(id), ClearAction::Changes { changes }) => {
            let patch = changes
                .iter()
                .map(|(field, value)| ((*field).to_string(), serde_json::json!(value)))
                .collect();
            app.context
                .boards()
                .save_board_rows(id, None, Some(&patch))
                .await?;
        }
        // A project has no default view, so the rule never says to return to one.
        (Surface::Project(_), ClearAction::ReturnToDefaultView) => {}
    }
    filtered_line(app, surface, view)
}

/// Whether a trade-off policy is stated for the list: the cached policy answers, and with nothing
/// cached it is read once. A list whose policy cannot be read offers no Policy sort (unless it is
/// already the saved sort) rather than failing the sheet.
async fn policy_stated(app: &App, list_id: &str) -> bool {
    let service = app.context.orchestration_policy();
    let policy = match service.cached_list(list_id) {
        Some(policy) => Some(policy),
        None => service
            .refresh_list(list_id)
            .await
            .ok()
            .map(|answer| answer.policy),
    };
    policy.is_some_and(|policy| policy.effective.tradeoff.is_some())
}

/// My Tasks' preferences in the shape a list's filters have.
///
/// The sheet, the "is anything narrowing this" test and the sort all read a `TaskList`, and having
/// two of each — one for lists, one for My Tasks — is two places for them to disagree about what
/// "this week" means. The priority *set* collapses to the one the sheet can show: the sheet offers
/// one at a time, and a set chosen elsewhere is left alone unless somebody changes it here.
pub(super) fn my_tasks_shape(
    preferences: &crate::filters::my_tasks::Preferences,
) -> crate::model::TaskList {
    let mut shape = crate::filters::my_tasks::shape(preferences);
    shape.name = "My Tasks".into();
    shape.filter_priority = Some(
        preferences
            .filter_priority
            .first()
            .map(i64::to_string)
            .unwrap_or_else(|| "all".into()),
    );
    shape
}

/// Set one filter, wherever that filter lives. `None` clears it, which is how "Board state" shows
/// everything again (ADEV-1448).
pub(super) async fn set_filter(
    app: &App,
    list_id: &str,
    field: &str,
    value: Option<&str>,
) -> Response {
    if list_id != crate::filters::my_tasks::VIRTUAL_ID {
        // A list's filters are fields on the list, so this is an ordinary update — through the
        // same decoder the `updateList` command uses, so one field cannot mean two things.
        return match list_changes_from_json(&serde_json::json!({ field: value })) {
            Ok(changes) => answer(app.context.lists().update(list_id, &changes)),
            Err(failure) => Response::failed(failure),
        };
    }

    let account = app.context.account();
    let mut preferences = match account.my_tasks_preferences() {
        Ok(preferences) => preferences,
        Err(error) => return Response::failed(error.into()),
    };
    if let Err(failure) = set_my_tasks_filter(&mut preferences, field, value) {
        return Response::failed(failure);
    }
    match account.set_my_tasks_preferences(&preferences).await {
        Ok(saved) => Response::ok(saved),
        Err(error) => Response::failed(error.into()),
    }
}

/// Put one filter's value into My Tasks' preferences.
fn set_my_tasks_filter(
    preferences: &mut crate::filters::my_tasks::Preferences,
    field: &str,
    value: Option<&str>,
) -> Result<(), Failure> {
    // Every My Tasks filter has a value for its default, so there is nothing to clear, but for
    // "Board state": it is saved as hiding nothing, since leaving it out would keep what was hidden.
    let value = match (field, value) {
        ("filterHiddenStatuses", None) => "",
        (_, Some(value)) => value,
        (_, None) => return Err(Failure::bad_request(format!("{field} needs a value"))),
    };
    match field {
        "filterCompletion" => preferences.filter_completion = value.to_string(),
        "filterDueDate" => preferences.filter_due_date = value.to_string(),
        // Back into the set the account stores. "all" is no priority chosen, which is what an
        // empty set means — see `astrid_core::filters::my_tasks`.
        "filterPriority" => {
            preferences.filter_priority = value
                .parse::<i64>()
                .map(|one| vec![one])
                .unwrap_or_default()
        }
        "sortBy" => preferences.sort_by = value.to_string(),
        "filterAssignedBy" => preferences.filter_assigned_by = Some(value.to_string()),
        "filterHiddenStatuses" => preferences.filter_hidden_statuses = Some(value.to_string()),
        "filterRepeating" => preferences.filter_repeating = Some(value.to_string()),
        "filterInLists" => preferences.filter_in_lists = Some(value.to_string()),
        crate::filters::include_assigned::FIELD => {
            preferences.include_assigned = Some(value.to_string())
        }
        // The assignee is a list's own: My Tasks is one person's already. Quietly ignoring it
        // would look like a control that does nothing.
        other => return Err(Failure::not_found("myTasksFilter", other)),
    }
    Ok(())
}
