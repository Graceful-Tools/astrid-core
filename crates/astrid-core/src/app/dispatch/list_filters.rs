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
    let list = if list_id == crate::filters::my_tasks::VIRTUAL_ID {
        // The same groups, filled in from the account's preferences: one filter sheet, whichever
        // of the two it is looking at.
        match app.context.account().my_tasks_preferences() {
            Ok(preferences) => my_tasks_shape(&preferences),
            Err(error) => return Response::failed(error.into()),
        }
    } else {
        match app.context.lists().list(list_id) {
            Ok(Some(list)) => list,
            Ok(None) => return Response::failed(Failure::not_found("list", list_id)),
            Err(error) => return Response::failed(error.into()),
        }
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

    // Every My Tasks filter has a value for its default, so there is nothing to clear, but for
    // "Board state": it is saved as hiding nothing, since leaving it out would keep what was hidden.
    let value = match (field, value) {
        ("filterHiddenStatuses", None) => "",
        (_, Some(value)) => value,
        (_, None) => {
            return Response::failed(Failure::bad_request(format!("{field} needs a value")))
        }
    };
    let account = app.context.account();
    let mut preferences = match account.my_tasks_preferences() {
        Ok(preferences) => preferences,
        Err(error) => return Response::failed(error.into()),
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
        // The assignee is a list's own: My Tasks is one person's already. Quietly ignoring it
        // would look like a control that does nothing.
        other => {
            return Response::failed(Failure::not_found("myTasksFilter", other));
        }
    }
    match account.set_my_tasks_preferences(&preferences).await {
        Ok(saved) => Response::ok(saved),
        Err(error) => Response::failed(error.into()),
    }
}
