//! The project view as app commands over the store (ADEV-782): `projectView`,
//! `projectViewNewTaskList` and `moveProjectViewCard`, driven against the cases of
//! `contracts/fixtures/project-view.json` that the rules door replays (ADEV-709).

use super::*;

const FIXTURE: &str = include_str!("../../../../../../contracts/fixtures/project-view.json");

fn fixture_cases() -> Vec<serde_json::Value> {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    fixture["cases"].as_array().expect("cases").clone()
}

fn named<'a>(cases: &'a [serde_json::Value], needle: &str) -> &'a serde_json::Value {
    cases
        .iter()
        .find(|case| {
            case["name"]
                .as_str()
                .is_some_and(|name| name.contains(needle))
        })
        .unwrap_or_else(|| panic!("no fixture case named {needle}"))
}

/// What the rules door is handed as `lists` and `tasks`, in the store, and the person's saved view
/// for `p1` kept the way the board-rows read keeps it.
fn seed(
    app: &App,
    lists: &serde_json::Value,
    tasks: &serde_json::Value,
    view: Option<&serde_json::Value>,
) {
    app.store
        .upsert_projects(&[
            serde_json::from_value(json!({ "id": "p1", "name": "Ship it" })).expect("a project"),
        ])
        .expect("stores");
    for list in lists.as_array().expect("lists") {
        app.store
            .upsert_list(&serde_json::from_value(list.clone()).expect("a list"))
            .expect("stores");
    }
    for task in tasks.as_array().expect("tasks") {
        app.store
            .upsert_task(&serde_json::from_value(task.clone()).expect("a task"))
            .expect("stores");
    }
    if let Some(view) = view {
        app.store
            .set_metadata("project-board-view.p1", &view.to_string())
            .expect("keeps");
    }
}

/// The fixture's `view` list as the saved project view: its sort and filters, under a list's names.
fn saved_view(view: &serde_json::Value) -> serde_json::Value {
    let mut saved = view.as_object().cloned().unwrap_or_default();
    saved.remove("id");
    saved.remove("name");
    serde_json::Value::Object(saved)
}

/// ADEV-782: `projectView` answers, from the store, what the rule answers from the arguments the
/// fixture hands it — every `projectView` case, wide and phone.
#[tokio::test]
async fn project_view_answers_every_fixture_case_from_the_store_adev_782() {
    let cases = fixture_cases();
    let mut replayed = 0;
    for case in cases
        .iter()
        .filter(|case| case["request"]["kind"] == "projectView")
    {
        let request = &case["request"];
        let (app, _) = app_and_transport(StubTransport::new());
        seed(
            &app,
            &request["lists"],
            &request["tasks"],
            Some(&saved_view(&request["view"])),
        );

        let answer = call(
            &app,
            json!({ "kind": "projectView", "projectId": "p1", "wide": request["wide"] }),
        )
        .await;
        assert_eq!(answer["ok"], true, "{}: {answer}", case["name"]);
        let wanted = &case["answer"]["value"];
        for key in ["viewMode", "sortBy", "grouped", "groups", "defaultListId"] {
            assert_eq!(answer["value"][key], wanted[key], "{} {key}", case["name"]);
        }
        replayed += 1;
    }
    assert!(replayed >= 5, "the fixture lost its projectView cases");
}

/// ADEV-782: the answer carries every drawn task's row, in `rowsForList`'s shape, once, so the
/// shell draws without a second call; `isFiltered` says whether the saved filters narrow it.
#[tokio::test]
async fn project_view_carries_each_tasks_row_and_whether_it_is_filtered_adev_782() {
    let cases = fixture_cases();
    let request = &named(&cases, "sorted-by-list")["request"];
    let (app, _) = app_and_transport(StubTransport::new());
    seed(&app, &request["lists"], &request["tasks"], None);

    let plain = call(
        &app,
        json!({ "kind": "projectView", "projectId": "p1", "wide": true }),
    )
    .await;
    let rows = plain["value"]["rows"].as_array().expect("rows");
    let ids: Vec<&str> = rows.iter().filter_map(|row| row["id"].as_str()).collect();
    // `b` is in two groups and is one row.
    assert_eq!(ids, ["a", "b", "c"], "{plain}");
    assert_eq!(rows[0]["statusRole"], serde_json::Value::Null);
    assert_eq!(plain["value"]["isFiltered"], false);

    app.store
        .set_metadata(
            "project-board-view.p1",
            &json!({ "sortBy": "list", "filterInLists": "list:ios" }).to_string(),
        )
        .expect("keeps");
    let filtered = call(
        &app,
        json!({ "kind": "projectView", "projectId": "p1", "wide": true }),
    )
    .await;
    assert_eq!(filtered["value"]["isFiltered"], true, "{filtered}");
}

fn sheet_group<'a>(answer: &'a serde_json::Value, field: &str) -> &'a serde_json::Value {
    answer["value"]["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .find(|group| group["field"] == field)
        .unwrap_or_else(|| panic!("no {field} group in {answer}"))
}

fn picked(group: &serde_json::Value) -> Vec<&str> {
    group["picks"]
        .as_array()
        .expect("picks")
        .iter()
        .filter(|pick| pick["isSelected"] == true)
        .filter_map(|pick| pick["value"].as_str())
        .collect()
}

/// ADEV-786: the project view's Sort & Filters offers List (selected by default on a wide screen
/// only), "Also in" is the project's resolved lists, and the saved view marks the choices.
#[tokio::test]
async fn project_view_filter_options_offer_list_and_the_projects_lists_adev_786() {
    let cases = fixture_cases();
    let request = &named(&cases, "sorted-by-list")["request"];
    let (app, _) = app_and_transport(StubTransport::new());
    seed(&app, &request["lists"], &request["tasks"], None);

    let wide = call(
        &app,
        json!({ "kind": "projectViewFilterOptions", "projectId": "p1", "wide": true }),
    )
    .await;
    assert_eq!(wide["ok"], true, "{wide}");
    assert_eq!(wide["value"]["isFiltered"], false);
    let sort = sheet_group(&wide, "sortBy");
    assert_eq!(picked(sort), ["list"]);
    assert!(sort["picks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|pick| pick["value"] == "list" && pick["titleKey"] == "sort.list"));
    let also_in: Vec<&str> = sheet_group(&wide, "filterInLists")["picks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|pick| pick["value"].as_str())
        .filter(|value| value.starts_with("list:"))
        .collect();
    // The project's lists only: the fixture's `home` is not in `p1`.
    assert_eq!(also_in, ["list:ios", "list:web"], "{wide}");

    let phone = call(
        &app,
        json!({ "kind": "projectViewFilterOptions", "projectId": "p1" }),
    )
    .await;
    assert_eq!(picked(sheet_group(&phone, "sortBy")), ["auto"]);

    app.store
        .set_metadata(
            "project-board-view.p1",
            &json!({ "sortBy": "priority", "filterInLists": "list:ios" }).to_string(),
        )
        .expect("keeps");
    let saved = call(
        &app,
        json!({ "kind": "projectViewFilterOptions", "projectId": "p1", "wide": true }),
    )
    .await;
    assert_eq!(saved["value"]["isFiltered"], true);
    assert_eq!(picked(sheet_group(&saved, "sortBy")), ["priority"]);
    assert_eq!(picked(sheet_group(&saved, "filterInLists")), ["list:ios"]);
}

/// ADEV-782: the argument's mode wins over the saved one, so the switch can flip before the save
/// returns; without it the saved mode, then the screen's default, applies.
#[tokio::test]
async fn project_view_mode_argument_wins_over_the_saved_one_adev_782() {
    let cases = fixture_cases();
    let request = &named(&cases, "sorted-by-list")["request"];
    let (app, _) = app_and_transport(StubTransport::new());
    seed(
        &app,
        &request["lists"],
        &request["tasks"],
        Some(&json!({ "viewMode": "list" })),
    );

    let saved = call(
        &app,
        json!({ "kind": "projectView", "projectId": "p1", "wide": true }),
    )
    .await;
    assert_eq!(saved["value"]["viewMode"], "list", "{saved}");
    let flipped = call(
        &app,
        json!({ "kind": "projectView", "projectId": "p1", "wide": true, "viewMode": "board" }),
    )
    .await;
    assert_eq!(flipped["value"]["viewMode"], "board", "{flipped}");
}

/// ADEV-782: `limit` windows the rows, never the ids: every group still names every task.
#[tokio::test]
async fn project_view_limit_windows_the_rows_not_the_ids_adev_782() {
    let cases = fixture_cases();
    let request = &named(&cases, "sorted-by-list")["request"];
    let (app, _) = app_and_transport(StubTransport::new());
    seed(&app, &request["lists"], &request["tasks"], None);
    let answer = call(
        &app,
        json!({ "kind": "projectView", "projectId": "p1", "wide": true, "limit": 1 }),
    )
    .await;
    assert_eq!(
        answer["value"]["rows"].as_array().expect("rows").len(),
        1,
        "{answer}"
    );
    assert_eq!(answer["value"]["groups"][0]["taskIds"], json!(["a", "b"]));
}

/// ADEV-782: `projectViewNewTaskList` answers each `projectViewNewTask` fixture case from the
/// saved filter and default list.
#[tokio::test]
async fn project_view_new_task_list_answers_every_fixture_case_adev_782() {
    let cases = fixture_cases();
    let mut replayed = 0;
    for case in cases
        .iter()
        .filter(|case| case["request"]["kind"] == "projectViewNewTask")
    {
        let request = &case["request"];
        let (app, _) = app_and_transport(StubTransport::new());
        let mut saved = serde_json::Map::new();
        for (from, to) in [
            ("filterInLists", "filterInLists"),
            ("defaultListId", "defaultListId"),
        ] {
            saved.insert(to.into(), request[from].clone());
        }
        seed(
            &app,
            &request["lists"],
            &json!([]),
            Some(&serde_json::Value::Object(saved)),
        );
        let answer = call(
            &app,
            json!({ "kind": "projectViewNewTaskList", "projectId": "p1",
                    "groupListId": request["groupListId"],
                    "pickedListId": request["pickedListId"] }),
        )
        .await;
        assert_eq!(answer["ok"], true, "{}: {answer}", case["name"]);
        assert_eq!(answer["value"], case["answer"]["value"], "{}", case["name"]);
        replayed += 1;
    }
    assert_eq!(replayed, 7, "the fixture lost its new-task cases");
}

fn drop_fixture(app: &App) -> serde_json::Value {
    let cases = fixture_cases();
    let request = &named(&cases, "drop/in-a-group")["request"];
    seed(app, &request["lists"], &request["tasks"], None);
    request.clone()
}

/// ADEV-782: a drop inside a group writes the task's status and that list's manual order, as the
/// `projectViewDrop` fixture case records, through the services.
#[tokio::test]
async fn moving_a_card_in_a_group_writes_status_and_the_groups_manual_order_adev_782() {
    let (app, _) = app_and_transport(StubTransport::new());
    drop_fixture(&app);
    let moved = call(
        &app,
        json!({ "kind": "moveProjectViewCard", "projectId": "p1", "taskId": "a",
                "column": "ready", "index": 0, "groupListId": "web" }),
    )
    .await;
    assert_eq!(moved["ok"], true, "{moved}");
    assert_eq!(moved["value"]["task"]["statusRole"], "ready", "{moved}");
    assert_eq!(
        moved["value"]["list"]["manualSortOrder"],
        json!(["a", "x"]),
        "{moved}"
    );
    assert_eq!(
        app.store.task("a").unwrap().unwrap().status_role.as_deref(),
        Some("ready")
    );
    assert_eq!(
        app.store.list("web").unwrap().unwrap().manual_sort_order,
        Some(vec!["a".to_string(), "x".to_string()])
    );
    // Through the Outbox: both writes are journalled.
    assert!(!crate::outbox::journal::all(&app.store)
        .expect("reads")
        .is_empty());
}

/// ADEV-782: the flat board changes status on another column and writes no order; within a column
/// it writes nothing at all.
#[tokio::test]
async fn moving_a_card_on_the_flat_board_changes_status_only_adev_782() {
    let (app, _) = app_and_transport(StubTransport::new());
    drop_fixture(&app);
    let same = call(
        &app,
        json!({ "kind": "moveProjectViewCard", "projectId": "p1", "taskId": "a", "column": "doing", "index": 0 }),
    )
    .await;
    assert_eq!(same["ok"], true, "{same}");
    assert_eq!(same["value"]["task"]["statusRole"], "doing", "{same}");
    assert!(crate::outbox::journal::all(&app.store)
        .expect("reads")
        .is_empty());

    let other = call(
        &app,
        json!({ "kind": "moveProjectViewCard", "projectId": "p1", "taskId": "a", "column": "ready", "index": 0 }),
    )
    .await;
    assert_eq!(other["ok"], true, "{other}");
    assert_eq!(other["value"]["task"]["statusRole"], "ready", "{other}");
    assert_eq!(
        app.store.list("web").unwrap().unwrap().manual_sort_order,
        Some(vec!["x".to_string()]),
        "the flat board stores no order"
    );
}

/// ADEV-782: a drop on Done completes through the completion service, and a bad column, task or
/// group is refused before anything is written.
#[tokio::test]
async fn moving_a_card_to_done_completes_and_refusals_write_nothing_adev_782() {
    let (app, _) = app_and_transport(StubTransport::new());
    drop_fixture(&app);
    let done = call(
        &app,
        json!({ "kind": "moveProjectViewCard", "projectId": "p1", "taskId": "a",
                "column": "__virtual_done__", "index": 0 }),
    )
    .await;
    assert_eq!(done["ok"], true, "{done}");
    assert!(app.store.task("a").unwrap().unwrap().completed);

    let (app, _) = app_and_transport(StubTransport::new());
    drop_fixture(&app);
    for command in [
        json!({ "kind": "moveProjectViewCard", "projectId": "p1", "taskId": "a", "column": "nope", "index": 0 }),
        json!({ "kind": "moveProjectViewCard", "projectId": "p1", "taskId": "gone", "column": "ready", "index": 0 }),
        json!({ "kind": "moveProjectViewCard", "projectId": "p1", "taskId": "a", "column": "ready", "index": 0, "groupListId": "gone" }),
    ] {
        let refused = call(&app, command).await;
        assert_eq!(refused["ok"], false, "{refused}");
    }
    assert!(crate::outbox::journal::all(&app.store)
        .expect("reads")
        .is_empty());
}

/// ADEV-782: the project view is answered from the cached rows and view, with no network — offline
/// is the ordinary case, so no request is ever sent.
#[tokio::test]
async fn project_view_is_answered_offline_from_cached_rows_adev_782() {
    let (app, transport) = app_and_transport(StubTransport::new());
    seed(
        &app,
        &json!([
            { "id": "web", "name": "Web", "projectId": "p1", "createdAt": "2026-01-01T00:00:00.000Z" },
            { "id": "ios", "name": "iOS", "projectId": "p1", "createdAt": "2026-02-01T00:00:00.000Z" },
            { "id": "home", "name": "Home" },
        ]),
        &json!([
            { "id": "a", "listIds": ["web"] },
            { "id": "h", "listIds": ["home"] },
        ]),
        Some(&json!({ "sortBy": "list" })),
    );
    // The person's saved rows are home and web, in that order.
    app.store
        .set_metadata("project-board-rows.p1", &json!(["home", "web"]).to_string())
        .expect("keeps");
    let answer = call(
        &app,
        json!({ "kind": "projectView", "projectId": "p1", "wide": true }),
    )
    .await;
    assert_eq!(answer["ok"], true, "{answer}");
    let order: Vec<&str> = answer["value"]["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .filter_map(|group| group["listId"].as_str())
        .collect();
    assert_eq!(order, ["home", "web"], "{answer}");
    assert_eq!(answer["value"]["groups"][0]["taskIds"], json!(["h"]));
    assert!(transport.requests().is_empty());
}
