//! A list's own filter.

use super::*;

/// One filter sheet, whichever of the two it is looking at — so it has to answer for My Tasks
/// as well, which has no list row to read.
#[tokio::test]
async fn the_filter_sheet_answers_for_my_tasks_too() {
    let app = app_with(StubTransport::new());

    let options = call(
        &app,
        json!({ "kind": "filterOptions", "listId": "virtual:my-tasks" }),
    )
    .await;

    assert_eq!(options["ok"], true, "{options}");
    assert_eq!(options["value"]["isFiltered"], false);
    assert!(!options["value"]["groups"]
        .as_array()
        .expect("groups")
        .is_empty());
}

/// The same command on a real list is the ordinary list update it always was.
#[tokio::test]
async fn setting_a_list_filter_writes_it_to_the_list() {
    let app = app_with(StubTransport::new());
    let made = call(&app, json!({ "kind": "createList", "name": "Work" })).await;
    let id = made["value"]["id"].as_str().expect("an id").to_string();

    let set = call(
        &app,
        json!({
            "kind": "setFilter",
            "listId": id,
            "field": "filterCompletion",
            "value": "all",
        }),
    )
    .await;

    assert_eq!(set["ok"], true, "{set}");
    assert_eq!(set["value"]["filterCompletion"], "all");
}

/// ADEV-1556: My Tasks takes every filter a list does but the assignee, names the person's lists
/// and shows every board state again when told to.
#[tokio::test]
async fn adev_1556_my_tasks_takes_a_lists_other_filters() {
    let app = app_with(StubTransport::new());
    let made = call(&app, json!({ "kind": "createList", "name": "Work" })).await;
    let work = made["value"]["id"].as_str().expect("an id").to_string();
    let sheet = || {
        call(
            &app,
            json!({ "kind": "filterOptions", "listId": "virtual:my-tasks" }),
        )
    };
    let fields = |sheet: &serde_json::Value| -> Vec<String> {
        sheet["value"]["groups"]
            .as_array()
            .expect("groups")
            .iter()
            .map(|group| group["field"].as_str().expect("a field").to_string())
            .collect()
    };
    let offered = sheet().await;
    assert_eq!(
        fields(&offered),
        [
            "filterCompletion",
            "filterDueDate",
            "includeAssigned",
            "filterPriority",
            "filterAssignedBy",
            "filterHiddenStatuses",
            "filterRepeating",
            "filterInLists",
            "sortBy"
        ]
    );

    for (field, value, off) in [
        ("filterAssignedBy", json!("current_user"), json!("all")),
        ("filterHiddenStatuses", json!("waiting"), json!(null)),
        ("filterRepeating", json!("daily"), json!("all")),
        (
            "filterInLists",
            json!(format!("list:{work}")),
            json!("dont_filter"),
        ),
    ] {
        for (value, narrowed) in [(value, true), (off, false)] {
            // The account is not reachable here; the choice is kept on this machine either way.
            call(
                &app,
                json!({ "kind": "setFilter", "listId": "virtual:my-tasks",
                        "field": field, "value": value }),
            )
            .await;
            let after = sheet().await;
            assert_eq!(after["value"]["isFiltered"], narrowed, "{field}: {after}");
            let rows = call(
                &app,
                json!({ "kind": "rowsForList", "listId": "virtual:my-tasks", "idsOnly": true }),
            )
            .await;
            assert_eq!(rows["value"]["isFiltered"], narrowed, "{field}: {rows}");
        }
    }
}

/// A group a list has and My Tasks does not — the assignee — has to say so rather than look
/// like a control that quietly does nothing.
#[tokio::test]
async fn a_filter_my_tasks_does_not_have_says_so() {
    let app = app_with(StubTransport::new());

    let set = call(
        &app,
        json!({
            "kind": "setFilter",
            "listId": "virtual:my-tasks",
            "field": "filterAssignee",
            "value": "unassigned",
        }),
    )
    .await;

    assert_eq!(set["error"]["kind"], "notFound", "{set}");
}

/// The sheet offers the values the rules match on, and setting one is an ordinary list edit —
/// which is what makes a filter set here mean the same thing on web.
#[tokio::test]
async fn a_filter_can_be_read_and_then_set() {
    let app = app_with(StubTransport::new());
    let made = call(&app, json!({ "kind": "createList", "name": "Work" })).await;
    let id = made["value"]["id"].as_str().expect("an id").to_string();

    let offered = call(&app, json!({ "kind": "filterOptions", "listId": id })).await;
    assert_eq!(offered["value"]["isFiltered"], false);
    let groups = offered["value"]["groups"].as_array().expect("groups");
    let due = groups
        .iter()
        .find(|group| group["field"] == "filterDueDate")
        .expect("a due-date group");
    assert_eq!(due["picks"][0]["value"], "all");
    assert_eq!(due["picks"][0]["isSelected"], true);

    call(
        &app,
        json!({
            "kind": "updateList",
            "listId": id,
            "changes": { "filterDueDate": "today" },
        }),
    )
    .await;

    let again = call(&app, json!({ "kind": "filterOptions", "listId": id })).await;
    assert_eq!(again["value"]["isFiltered"], true);
    let due = again["value"]["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .find(|group| group["field"] == "filterDueDate")
        .expect("a due-date group")
        .clone();
    let selected: Vec<&str> = due["picks"]
        .as_array()
        .expect("picks")
        .iter()
        .filter(|pick| pick["isSelected"] == true)
        .map(|pick| pick["value"].as_str().expect("a value"))
        .collect();
    assert_eq!(selected, vec!["today"]);
}

/// ADEV-736: `filterOptions` offers "Also in <list>" for the account's other lists, and choosing
/// one (an ordinary `setFilter`) marks it selected.
#[tokio::test]
async fn adev_736_filter_options_offer_also_in_the_other_lists() {
    let app = app_with(StubTransport::new());
    let work = call(&app, json!({ "kind": "createList", "name": "Work" })).await;
    let work = work["value"]["id"].as_str().expect("an id").to_string();
    let home = call(&app, json!({ "kind": "createList", "name": "Home" })).await;
    let home = home["value"]["id"].as_str().expect("an id").to_string();

    let in_lists = |sheet: &serde_json::Value| {
        sheet["value"]["groups"]
            .as_array()
            .expect("groups")
            .iter()
            .find(|group| group["field"] == "filterInLists")
            .expect("an in-lists group")["picks"]
            .as_array()
            .expect("picks")
            .clone()
    };

    let offered = in_lists(&call(&app, json!({ "kind": "filterOptions", "listId": work })).await);
    let also: Vec<_> = offered
        .iter()
        .filter(|pick| pick["titleKey"] == "filter.lists.also_in")
        .collect();
    assert_eq!(also.len(), 1, "only the other list: {offered:?}");
    assert_eq!(also[0]["value"], format!("list:{home}"));
    assert_eq!(also[0]["title"], "Home");

    let set = call(
        &app,
        json!({
            "kind": "setFilter",
            "listId": work,
            "field": "filterInLists",
            "value": format!("list:{home}"),
        }),
    )
    .await;
    assert_eq!(set["ok"], true);

    let again = in_lists(&call(&app, json!({ "kind": "filterOptions", "listId": work })).await);
    let selected: Vec<_> = again
        .iter()
        .filter(|pick| pick["isSelected"] == true)
        .map(|pick| pick["value"].clone())
        .collect();
    assert_eq!(selected, vec![json!(format!("list:{home}"))]);
}

/// ADEV-1448: "Board state" on a list and on its project offers the project's own columns, and a
/// tap's `value` written back with `setFilter`, `null` included, is what the sheet then shows.
#[tokio::test]
async fn adev_1448_board_state_is_offered_on_a_list_and_its_project_and_set_by_a_tap() {
    let app = app_with(StubTransport::new());
    app.store
        .upsert_projects(&[serde_json::from_value(json!({
            "id": "p1", "name": "Work",
            "customStates": [{ "role": "custom-qa", "name": "QA", "order": 0 }],
        }))
        .expect("a project")])
        .expect("stores");
    app.store
        .upsert_list(
            &serde_json::from_value(json!({ "id": "web", "name": "Web", "projectId": "p1" }))
                .expect("a list"),
        )
        .expect("stores");
    let states = |sheet: &serde_json::Value| -> serde_json::Value {
        sheet["value"]["groups"]
            .as_array()
            .expect("groups")
            .iter()
            .find(|group| group["field"] == "filterHiddenStatuses")
            .unwrap_or_else(|| panic!("no board state in {sheet}"))
            .clone()
    };
    let toggle = |group: &serde_json::Value, id: &str| -> serde_json::Value {
        group["multi"]["toggles"]
            .as_array()
            .expect("toggles")
            .iter()
            .find(|toggle| toggle["id"] == id)
            .unwrap_or_else(|| panic!("no {id} in {group}"))
            .clone()
    };

    let list = json!({ "kind": "filterOptions", "listId": "web" });
    let on_list = states(&call(&app, list.clone()).await);
    let on_project = states(
        &call(
            &app,
            json!({ "kind": "projectViewFilterOptions", "projectId": "p1" }),
        )
        .await,
    );
    assert_eq!(on_list, on_project);
    assert_eq!(on_list["kind"], "multi");
    assert_eq!(toggle(&on_list, "custom-qa")["title"], "QA");

    for (shown_after, hidden) in [(false, json!("custom-qa")), (true, json!(null))] {
        let tapped = toggle(&states(&call(&app, list.clone()).await), "custom-qa");
        assert_eq!(tapped["value"], hidden);
        let set = call(
            &app,
            json!({ "kind": "setFilter", "listId": "web",
                    "field": "filterHiddenStatuses", "value": tapped["value"] }),
        )
        .await;
        assert_eq!(set["ok"], true, "{set}");
        let sheet = call(&app, list.clone()).await;
        assert_eq!(
            toggle(&states(&sheet), "custom-qa")["isShown"],
            shown_after,
            "{sheet}"
        );
        assert_eq!(sheet["value"]["isFiltered"], !shown_after, "{sheet}");
    }

    // A forgotten `value` is refused, never read as `null`.
    let forgotten = call(
        &app,
        json!({ "kind": "setFilter", "listId": "web", "field": "filterHiddenStatuses" }),
    )
    .await;
    assert_eq!(forgotten["ok"], false, "{forgotten}");

    // My Tasks has nothing to clear, so it says so.
    let mine = call(
        &app,
        json!({ "kind": "setFilter", "listId": "virtual:my-tasks",
                "field": "filterDueDate", "value": null }),
    )
    .await;
    assert_eq!(mine["ok"], false, "{mine}");
}

/// ADEV-1065: `filterOptions` offers the Policy sort last in `sortBy` when a trade-off policy is
/// stated for the list, and not otherwise.
#[tokio::test]
async fn adev_1065_filter_options_offer_the_policy_sort_when_a_policy_is_stated() {
    let policy = |tradeoff: Option<serde_json::Value>| {
        let mut effective = json!({
            "routing": { "assignTo": null, "agents": null },
            "autonomy": {
                "merge": "ask", "deploy": "ask",
                "migrate": { "additive": "ask", "destructive": "never" },
                "release": "never", "spend": "never", "promoteIdea": "never",
                "experimentStart": "never", "experimentStop": "never"
            },
            "escalation": { "to": "listOwner" }
        });
        if let Some(tradeoff) = tradeoff {
            effective["tradeoff"] = tradeoff;
        }
        json!({
            "listId": "x", "projectId": null, "list": null, "project": null,
            "effective": effective, "engine": "core",
            "canEdit": { "list": true, "project": true },
        })
    };
    let sort_values = |sheet: &serde_json::Value| -> Vec<String> {
        sheet["value"]["groups"]
            .as_array()
            .expect("groups")
            .iter()
            .find(|group| group["field"] == "sortBy")
            .expect("a sort group")["picks"]
            .as_array()
            .expect("picks")
            .iter()
            .map(|pick| pick["value"].as_str().expect("a value").to_string())
            .collect()
    };

    for (stated, tradeoff) in [
        (
            true,
            Some(
                serde_json::to_value(astrid_rules::tradeoff::TradeoffPolicy::default())
                    .expect("a policy"),
            ),
        ),
        (false, None),
    ] {
        let transport =
            StubTransport::new().push_json("/orchestration-policy", 200, policy(tradeoff));
        let app = app_with(transport);
        let made = call(&app, json!({ "kind": "createList", "name": "Work" })).await;
        let id = made["value"]["id"].as_str().expect("an id").to_string();

        let sheet = call(&app, json!({ "kind": "filterOptions", "listId": id })).await;

        assert_eq!(sheet["ok"], true, "{sheet}");
        let values = sort_values(&sheet);
        assert_eq!(values.iter().any(|value| value == "policy"), stated);
        if stated {
            assert_eq!(values.last().map(String::as_str), Some("policy"));
        }
    }
}

/// Task 5f9deee8 (ADEV-738): the list window and the board say whether the view narrows the list,
/// so a shell draws the Filters button as soon as the list opens rather than when the sheet does.
/// Each case is held to `filterOptions`, the answer that said it before.
#[tokio::test]
async fn adev_738_rows_and_board_answer_is_filtered_as_the_filter_sheet_does() {
    let app = app_with(StubTransport::new());
    app.store
        .upsert_projects(&[
            serde_json::from_value(json!({ "id": "p1", "name": "Work" })).expect("a project"),
        ])
        .expect("stores");
    let cases = [
        (json!({ "id": "plain", "name": "Plain" }), false),
        (
            json!({ "id": "sorted", "name": "Sorted", "sortBy": "priority" }),
            false,
        ),
        // A view of their own: a personal preference saved on the list.
        (
            json!({ "id": "mine", "name": "Mine", "filterDueDate": "today",
                    "followsDefaultView": false }),
            true,
        ),
        // The list's default view, which the caller follows.
        (
            json!({ "id": "default", "name": "Default", "filterPriority": "3",
                    "followsDefaultView": true }),
            true,
        ),
    ];
    for (mut list, expected) in cases {
        list["projectId"] = json!("p1");
        let id = list["id"].as_str().expect("an id").to_string();
        app.store
            .upsert_list(&serde_json::from_value(list).expect("a list"))
            .expect("stores");

        let sheet = call(&app, json!({ "kind": "filterOptions", "listId": id })).await;
        let window = call(&app, json!({ "kind": "rowsForList", "listId": id })).await;
        let ids = call(
            &app,
            json!({ "kind": "rowsForList", "listId": id, "idsOnly": true }),
        )
        .await;
        let board = call(&app, json!({ "kind": "board", "listId": id })).await;
        let board_ids = call(
            &app,
            json!({ "kind": "board", "listId": id, "idsOnly": true }),
        )
        .await;

        assert_eq!(sheet["value"]["isFiltered"], expected, "{id}: {sheet}");
        for answer in [&window, &ids, &board, &board_ids] {
            assert_eq!(answer["value"]["isFiltered"], expected, "{id}: {answer}");
        }
    }

    let missing = call(&app, json!({ "kind": "rowsForList", "listId": "nope" })).await;
    assert_eq!(missing["ok"], false, "{missing}");

    // My Tasks, whose filters are the account's. It can hold several priorities, and any of them
    // narrows it, which the rows did not say (ADEV-1523).
    for (preferences, expected) in [
        (json!({}), false),
        (json!({ "sortBy": "priority" }), false),
        (json!({ "filterDueDate": "today" }), true),
        (json!({ "filterPriority": [3] }), true),
        (json!({ "filterPriority": [0] }), true),
        (json!({ "filterPriority": [2, 3] }), true),
    ] {
        // The account is not reachable here; the choice is kept on this machine either way.
        let mut set = preferences.clone();
        set["kind"] = json!("setMyTasksFilters");
        call(&app, set).await;

        let sheet = call(
            &app,
            json!({ "kind": "filterOptions", "listId": "virtual:my-tasks" }),
        )
        .await;
        assert_eq!(
            sheet["value"]["isFiltered"], expected,
            "{preferences}: {sheet}"
        );
        for ids_only in [false, true] {
            let rows = call(
                &app,
                json!({ "kind": "rowsForList", "listId": "virtual:my-tasks", "idsOnly": ids_only }),
            )
            .await;
            assert_eq!(
                rows["value"]["isFiltered"], expected,
                "{preferences}: {rows}"
            );
        }
    }
}
