//! The "Filtered" line's commands (ADEV-1706): `filteredLine` answers from what the cache holds on
//! each surface, and `clearFilters` writes what the line said it would, where those filters live.
//! What the line says is `contracts/fixtures/filtered-line.json`'s to pin; this is the wiring.

use super::*;

fn store_list(app: &App, list: serde_json::Value) {
    app.store
        .upsert_list(&serde_json::from_value(list).expect("a list"))
        .expect("stores");
}

fn named(line: &serde_json::Value) -> Vec<&str> {
    line["value"]["filters"]
        .as_array()
        .unwrap_or_else(|| panic!("no line in {line}"))
        .iter()
        .filter_map(|filter| filter["titleKey"].as_str())
        .collect()
}

fn queued(app: &App) -> Vec<serde_json::Value> {
    crate::outbox::journal::all(&app.store)
        .expect("reads")
        .into_iter()
        .map(|entry| entry.payload["body"].clone())
        .collect()
}

/// A sort the person chose stays; the filters go, and the line with them.
#[tokio::test]
async fn adev_1706_clear_on_a_list_keeps_the_sort() {
    let app = app_with(StubTransport::new());
    store_list(
        &app,
        json!({ "id": "l1", "name": "Work", "followsDefaultView": false, "sortBy": "when",
                "filterPriority": "2", "filterAssignee": "current_user" }),
    );

    let line = call(&app, json!({ "kind": "filteredLine", "listId": "l1" })).await;
    assert_eq!(
        named(&line),
        ["filtered.assignee.me", "filtered.priority.high"]
    );

    let cleared = call(&app, json!({ "kind": "clearFilters", "listId": "l1" })).await;
    assert_eq!(
        cleared,
        json!({ "ok": true, "value": null }),
        "no line is left"
    );
    let list = app.store.list("l1").unwrap().unwrap();
    assert_eq!(list.sort_by.as_deref(), Some("when"));
    assert_eq!(
        queued(&app),
        [json!({ "filterAssignee": "all", "filterPriority": "all" })]
    );
}

/// With no sort to lose, the person goes back to following the list's default, and their filters
/// leave the screen before the server answers.
#[tokio::test]
async fn adev_1706_clear_returns_to_the_lists_default_view() {
    let app = app_with(StubTransport::new());
    store_list(
        &app,
        json!({ "id": "l1", "name": "Work", "followsDefaultView": false, "filterPriority": "2",
                "filterHiddenStatuses": "waiting" }),
    );

    let cleared = call(&app, json!({ "kind": "clearFilters", "listId": "l1" })).await;
    assert_eq!(cleared, json!({ "ok": true, "value": null }));
    assert!(app
        .store
        .list("l1")
        .unwrap()
        .unwrap()
        .follows_default_view());
    assert_eq!(queued(&app), [json!({ "resetView": true })]);
}

/// ADEV-1713: a list whose default is known. Clear puts the default's filters back and leaves the
/// sort the person chose; the line that is left names the default and offers no Clear.
#[tokio::test]
async fn adev_1713_clear_restores_the_defaults_filters_and_keeps_the_sort() {
    let app = app_with(StubTransport::new());
    store_list(
        &app,
        json!({ "id": "l1", "name": "Work", "followsDefaultView": false, "sortBy": "when",
                "filterPriority": "2", "filterAssignee": "current_user",
                "listDefaultView": { "sortBy": "priority", "filterPriority": "3" } }),
    );

    let left = call(&app, json!({ "kind": "clearFilters", "listId": "l1" })).await;
    assert_eq!(named(&left), ["filtered.priority.highest"]);
    assert!(left["value"].get("clear").is_none(), "{left}");
    let list = app.store.list("l1").unwrap().unwrap();
    assert_eq!(list.sort_by.as_deref(), Some("when"));
    assert_eq!(
        queued(&app),
        [json!({ "filterAssignee": "all", "filterPriority": "3" })]
    );
}

/// ADEV-1713: with no sort to keep, Clear returns to the default, and the default's own sort and
/// filters are on screen before the server answers.
#[tokio::test]
async fn adev_1713_clear_shows_the_default_at_once() {
    let app = app_with(StubTransport::new());
    store_list(
        &app,
        json!({ "id": "l1", "name": "Work", "followsDefaultView": false,
                "filterDueDate": "today", "filterHiddenStatuses": "waiting",
                "listDefaultView": { "sortBy": "priority", "filterPriority": "3" } }),
    );

    let left = call(&app, json!({ "kind": "clearFilters", "listId": "l1" })).await;
    assert_eq!(named(&left), ["filtered.priority.highest"]);
    assert!(left["value"].get("clear").is_none(), "{left}");
    let list = app.store.list("l1").unwrap().unwrap();
    assert_eq!(list.sort_by.as_deref(), Some("priority"));
    assert_eq!(queued(&app), [json!({ "resetView": true })]);
}

/// Following a default that hides tasks: the line, no Clear, and a `clearFilters` that came anyway
/// writes nothing.
#[tokio::test]
async fn adev_1706_a_default_view_is_named_and_not_cleared() {
    let app = app_with(StubTransport::new());
    store_list(
        &app,
        json!({ "id": "l1", "name": "Work", "followsDefaultView": true, "filterPriority": "2" }),
    );
    let line = call(&app, json!({ "kind": "filteredLine", "listId": "l1" })).await;
    assert_eq!(named(&line), ["filtered.priority.high"]);
    assert!(line["value"].get("clear").is_none(), "{line}");

    let cleared = call(&app, json!({ "kind": "clearFilters", "listId": "l1" })).await;
    assert_eq!(cleared, line);
    assert!(queued(&app).is_empty());
}

/// My Tasks' filters are the account's. It can hold several priorities, each named; on a board its
/// completion filter is neither named nor cleared.
#[tokio::test]
async fn adev_1706_my_tasks_names_every_priority_and_clears_its_preferences() {
    let app = app_with(StubTransport::new());
    // The account is not reachable here; the choice is kept on this machine either way.
    call(
        &app,
        json!({ "kind": "setMyTasksFilters", "filterPriority": [2, 3], "sortBy": "when",
                "filterCompletion": "incomplete", "filterHiddenStatuses": "waiting" }),
    )
    .await;
    let ask = |kind: &str, view: &str| {
        call(
            &app,
            json!({ "kind": kind, "listId": "virtual:my-tasks", "view": view }),
        )
    };

    let board = ask("filteredLine", "board").await;
    assert_eq!(
        named(&board),
        [
            "filtered.priority.highest",
            "filtered.priority.high",
            "filter.states.shown"
        ]
    );

    ask("clearFilters", "board").await;
    assert_eq!(ask("filteredLine", "board").await["value"], json!(null));
    let list = ask("filteredLine", "list").await;
    assert_eq!(named(&list), ["tasks.incomplete"]);

    ask("clearFilters", "list").await;
    assert_eq!(ask("filteredLine", "list").await["value"], json!(null));
    let kept = app.context.account().my_tasks_preferences().expect("reads");
    assert_eq!(kept.sort_by, "when");
}

/// A project's filters are the person's saved view of it, patched with the filters alone.
#[tokio::test]
async fn adev_1706_clear_on_a_project_patches_its_saved_view() {
    let (app, transport) = app_and_transport(StubTransport::new().push_json(
        "/board-rows",
        200,
        json!({ "listIds": null, "view": { "sortBy": "when", "filterPriority": "all" } }),
    ));
    app.store
        .set_metadata(
            "project-board-view.p1",
            &json!({ "sortBy": "when", "filterPriority": "2" }).to_string(),
        )
        .expect("keeps");

    let line = call(&app, json!({ "kind": "filteredLine", "projectId": "p1" })).await;
    assert_eq!(named(&line), ["filtered.priority.high"]);
    assert!(
        transport.requests().is_empty(),
        "the line is read from cache"
    );

    let cleared = call(
        &app,
        json!({ "kind": "clearFilters", "projectId": "p1", "view": "board" }),
    )
    .await;
    assert_eq!(cleared, json!({ "ok": true, "value": null }));
    let sent: Vec<serde_json::Value> = transport
        .requests()
        .iter()
        .map(|request| {
            serde_json::from_slice(request.body.as_deref().expect("a body")).expect("json")
        })
        .collect();
    assert_eq!(sent, [json!({ "filterPriority": "all" })]);
}

/// ADEV-1751: what a shell kept from the line's Hide is asked about where each surface keeps its
/// filters: a list, My Tasks with every priority it holds, and a project.
#[tokio::test]
async fn adev_1751_a_hidden_line_is_asked_about_on_every_surface() {
    let app = app_with(StubTransport::new());
    store_list(
        &app,
        json!({ "id": "l1", "name": "Work", "filterPriority": "2" }),
    );
    call(
        &app,
        json!({ "kind": "setMyTasksFilters", "filterPriority": [2, 3] }),
    )
    .await;
    app.store
        .set_metadata(
            "project-board-view.p1",
            &json!({ "sortBy": "when", "filterDueDate": "today" }).to_string(),
        )
        .expect("keeps");

    for (id, surface) in [
        ("listId", "l1"),
        ("listId", "virtual:my-tasks"),
        ("projectId", "p1"),
    ] {
        let line = call(&app, json!({ "kind": "filteredLine", id: surface })).await;
        let remember = line["value"]["hide"]["remember"].clone();
        let filters = line["value"]["filters"].as_array().expect("filters").len();
        assert_eq!(remember.as_array().expect("a list").len(), filters);

        let ask = |hidden: serde_json::Value| {
            call(
                &app,
                json!({ "kind": "filteredLineHidden", id: surface, "hidden": hidden }),
            )
        };
        assert_eq!(
            ask(remember.clone()).await["value"],
            json!({ "hidden": true, "remember": remember }),
            "{surface}"
        );
        assert_eq!(
            ask(json!(["filterRepeating=daily"])).await["value"],
            json!({ "hidden": false, "remember": [] }),
            "{surface}"
        );
    }
}

/// Both ids, or neither, is a mistake in the shell, and a list that is gone says so.
#[tokio::test]
async fn adev_1706_the_surface_is_one_list_or_one_project() {
    let app = app_with(StubTransport::new());
    for kind in ["filteredLine", "filteredLineHidden", "clearFilters"] {
        for (fields, error) in [
            (json!({}), "badRequest"),
            (json!({ "listId": "l1", "projectId": "p1" }), "badRequest"),
            (json!({ "listId": "gone" }), "notFound"),
        ] {
            let mut request = fields;
            request["kind"] = json!(kind);
            if kind == "filteredLineHidden" {
                request["hidden"] = json!([]);
            }
            let answer = call(&app, request).await;
            assert_eq!(answer["error"]["kind"], error, "{answer}");
        }
    }
}
