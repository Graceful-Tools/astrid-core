//! `rowsForList`, `listCounts` and the search splice answer as iOS's list drew (AITD-460).
//!
//! The Swift filters, sort and splice the Apple apps carried were run against this crate before
//! they were deleted; these are the places it answered differently, each now iOS's answer
//! (Jon, 2026-10-03: on disagreement follow iOS — `docs/CONTRACTS.md` D41–D42; D40 has since gone
//! to web, AITD-495), and the inputs a
//! shell holds ahead of the cache.

use super::super::tests::app_with;
use crate::api::StubTransport;
use serde_json::{json, Value};

async fn call(app: &super::App, command: Value) -> Value {
    serde_json::from_str(&app.run_json(&command.to_string()).await).expect("valid JSON")
}

/// An app whose cache holds exactly `tasks`, with "me" signed in.
async fn seeded(tasks: Value) -> super::App {
    let app = app_with(StubTransport::new());
    app.store
        .set_metadata("account.current-user", r#"{"id":"me","name":"Jon"}"#)
        .expect("stores");
    let seeded = call(&app, json!({ "kind": "seedCache", "tasks": tasks })).await;
    assert_eq!(seeded["value"]["seeded"], true, "{seeded}");
    app
}

fn task(id: &str, extra: Value) -> Value {
    let mut task = json!({ "id": id, "title": id, "listIds": ["l1"] });
    for (key, value) in extra.as_object().expect("an object") {
        task[key] = value.clone();
    }
    task
}

async fn ids(app: &super::App, mut command: Value) -> Vec<String> {
    command["kind"] = json!("rowsForList");
    command["idsOnly"] = json!(true);
    let answer = call(app, command).await;
    assert_eq!(answer["ok"], true, "{answer}");
    answer["value"]["ids"]
        .as_array()
        .expect("ids")
        .iter()
        .map(|id| id.as_str().expect("an id").to_string())
        .collect()
}

fn list(extra: Value) -> Value {
    let mut list = json!({ "id": "l1", "name": "Work" });
    for (key, value) in extra.as_object().expect("an object") {
        list[key] = value.clone();
    }
    list
}

/// D40: a list that has never been given a sort is drawn as web draws it — auto: open before
/// completed, then priority. It was read as `manual` (newest first) from AITD-460 until Jon chose
/// the web pattern (AITD-495), so a completed task sat wherever its creation date put it.
#[tokio::test]
async fn aitd495_a_list_with_no_sort_is_auto_completed_last_as_on_web() {
    let app = seeded(json!([
        task(
            "old",
            json!({ "priority": 3, "createdAt": "2026-09-01T00:00:00Z" })
        ),
        task(
            "new",
            json!({ "priority": 0, "createdAt": "2026-09-02T00:00:00Z" })
        ),
        task(
            "done",
            json!({ "priority": 3, "createdAt": "2026-09-03T00:00:00Z", "completed": true,
                    "completedAt": "2026-09-04T00:00:00Z" })
        ),
    ]))
    .await;
    let unset = json!({ "filterCompletion": "all" });
    let command = json!({ "listId": "l1", "list": list(unset) });
    let answer = call(&app, with_kind(command.clone())).await;
    assert_eq!(answer["value"]["sortBy"], "auto", "{answer}");
    assert_eq!(ids(&app, command).await, ["old", "new", "done"]);
    let manual = ids(
        &app,
        json!({ "listId": "l1",
                "list": list(json!({ "sortBy": "manual", "filterCompletion": "all" })) }),
    )
    .await;
    assert_eq!(manual, ["done", "new", "old"], "manual is still manual");
}

fn with_kind(mut command: Value) -> Value {
    command["kind"] = json!("rowsForList");
    command
}

/// D41: a spliced subtask obeys the view's completion filter alone — the list's other filters
/// chose its parent, not its parts.
#[tokio::test]
async fn aitd460_a_subtask_shows_by_the_completion_filter_alone() {
    let app = seeded(json!([
        task("p", json!({ "priority": 3 })),
        task("c", json!({ "priority": 0, "parentTaskId": "p" })),
        task(
            "done",
            json!({ "priority": 3, "parentTaskId": "p", "completed": true,
                             "completedAt": "2026-08-01T00:00:00Z" })
        ),
    ]))
    .await;
    let command = json!({
        "listId": "l1",
        "list": list(json!({ "sortBy": "auto", "filterPriority": "3" })),
        "subtaskDisplay": "indented",
    });
    assert_eq!(ids(&app, command).await, ["p", "c"]);
}

/// D41: iOS splices from every task it holds, so a subtask never filed in its parent's list
/// still shows under it.
#[tokio::test]
async fn aitd460_a_subtask_outside_the_list_is_spliced_under_its_parent() {
    let app = seeded(json!([
        task("p", json!({})),
        task("c", json!({ "parentTaskId": "p", "listIds": [] })),
    ]))
    .await;
    let rows = ids(
        &app,
        json!({ "listId": "l1", "list": list(json!({ "sortBy": "auto" })), "subtaskDisplay": "indented" }),
    )
    .await;
    assert_eq!(rows, ["p", "c"]);
}

/// D42: ties fall in iOS's store order — due date, then newest created, then id — not storage order.
#[tokio::test]
async fn aitd460_ties_fall_in_ios_store_order() {
    let app = seeded(json!([
        task("a-older", json!({ "createdAt": "2026-09-01T00:00:00Z" })),
        task("z-newer", json!({ "createdAt": "2026-09-03T00:00:00Z" })),
        task("m-middle", json!({ "createdAt": "2026-09-02T00:00:00Z" })),
    ]))
    .await;
    let rows = ids(
        &app,
        json!({ "listId": "l1", "list": list(json!({ "sortBy": "priority" })) }),
    )
    .await;
    assert_eq!(rows, ["z-newer", "m-middle", "a-older"]);
}

/// ADEV-1742: "Assigned by" reads who gave the task. That is not one of the cache's columns, so
/// this fails if the answer comes from them. Giving the task to somebody else counts at once,
/// before the server has named the new giver.
#[tokio::test]
async fn adev_1742_assigned_by_reads_the_giver_from_the_cache() {
    let app = seeded(json!([
        task("own", json!({ "assigneeId": "me", "creatorId": "me" })),
        task(
            "handed-back",
            json!({ "assigneeId": "me", "creatorId": "me",
                    "assignedBy": { "id": "ai-agent-claude", "isAIAgent": true },
                    "assignedAt": "2026-08-01T00:00:00Z" })
        ),
    ]))
    .await;
    let by =
        |who: &str| json!({ "listId": "l1", "list": list(json!({ "filterAssignedBy": who })) });
    assert_eq!(
        ids(&app, by("not_current_user")).await,
        ["handed-back"],
        "an agent gave it"
    );
    assert_eq!(ids(&app, by("current_user")).await, ["own"]);

    let mut held = app
        .store
        .task("handed-back")
        .expect("reads")
        .expect("is held");
    let given_to = |who: &str| crate::services::task::TaskChanges {
        assignee_id: Some(Some(who.into())),
        ..Default::default()
    };
    given_to("me").apply(&mut held);
    assert!(held.assigned_by.is_some(), "nobody new, so the same giver");
    given_to("ann").apply(&mut held);
    app.store.upsert_task(&held).expect("stores");
    assert_eq!(
        ids(&app, by("not_current_user")).await,
        Vec::<String>::new()
    );
}

/// ADEV-1731: "Assigned to me by others" chosen on the sheet adds back, from the cache, what an
/// agent handed over and the date filter hides. Who assigned a task is not one of the cache's
/// columns, so this fails if the answer comes from them.
#[tokio::test]
async fn adev_1731_my_tasks_shows_what_an_agent_handed_back_past_the_date_filter() {
    let app = seeded(json!([
        task("own", json!({ "assigneeId": "me", "creatorId": "me" })),
        task(
            "handed-back",
            json!({ "assigneeId": "me", "creatorId": "me",
                    "assignedBy": { "id": "ai-agent-claude", "isAIAgent": true },
                    "assignedAt": "2026-08-01T00:00:00Z" })
        ),
    ]))
    .await;
    let set = |field: &'static str, value: &'static str| json!({ "kind": "setFilter", "listId": "virtual:my-tasks", "field": field, "value": value });
    let mine = json!({ "listId": "virtual:my-tasks" });

    call(&app, set("filterDueDate", "today")).await;
    assert_eq!(ids(&app, mine.clone()).await, Vec::<String>::new());
    call(&app, set("includeAssigned", "all")).await;
    assert_eq!(ids(&app, mine.clone()).await, ["handed-back"]);
    call(&app, set("includeAssigned", "none")).await;
    assert_eq!(ids(&app, mine).await, Vec::<String>::new());
}

/// What the shell holds wins over the cache: who is signed in, My Tasks' filters, a device sort.
#[tokio::test]
async fn aitd460_the_shells_inputs_win_over_the_cache() {
    let app = seeded(json!([
        task(
            "mine",
            json!({ "assigneeId": "me", "priority": 1, "listIds": [] })
        ),
        task(
            "yours",
            json!({ "assigneeId": "you", "priority": 3, "listIds": [] })
        ),
    ]))
    .await;
    let my_tasks = json!({ "listId": "virtual:my-tasks" });
    assert_eq!(ids(&app, my_tasks.clone()).await, ["mine"]);

    let as_you = json!({ "listId": "virtual:my-tasks", "currentUserId": "you" });
    assert_eq!(ids(&app, as_you).await, ["yours"]);

    let held = json!({ "listId": "virtual:my-tasks", "myTasks": { "filterPriority": [3] } });
    assert_eq!(ids(&app, held).await, Vec::<String>::new());

    let everything = json!({
        "listId": "virtual:all",
        "list": { "id": "virtual:all", "name": "", "isVirtual": true, "sortBy": "priority" },
    });
    assert_eq!(ids(&app, everything.clone()).await, ["yours", "mine"]);
    let mut by_hand = everything;
    by_hand["sortBy"] = json!("createdAt");
    by_hand["list"]["filterPriority"] = json!("1");
    assert_eq!(ids(&app, by_hand).await, ["mine"]);
}

/// A public list the reader is not in: neither it nor its tasks are cached, so both travel.
#[tokio::test]
async fn aitd460_a_list_and_tasks_the_cache_does_not_hold() {
    let app = seeded(json!([])).await;
    let rows = ids(
        &app,
        json!({
            "listId": "pub",
            "list": { "id": "pub", "name": "Public", "sortBy": "priority" },
            "tasks": [task("t1", json!({ "listIds": ["pub"] })),
                      task("t2", json!({ "listIds": ["pub"], "priority": 2 }))],
        }),
    )
    .await;
    assert_eq!(rows, ["t2", "t1"]);
}

/// `matched` counts what the filters kept, subtasks included — a sidebar badge — and an
/// ids-only answer projects nothing.
#[tokio::test]
async fn aitd460_matched_counts_what_the_filters_kept() {
    let app = seeded(json!([
        task("p", json!({})),
        task("c", json!({ "parentTaskId": "p" })),
        task(
            "done",
            json!({ "completed": true, "completedAt": "2026-08-01T00:00:00Z" })
        ),
    ]))
    .await;
    let answer = call(
        &app,
        json!({ "kind": "rowsForList", "listId": "l1", "list": list(json!({})), "idsOnly": true,
                "limit": 0 }),
    )
    .await;
    assert_eq!(answer["value"]["matched"], 2, "{answer}");
    assert_eq!(answer["value"]["ids"], json!([]));
    assert!(answer["value"]["rows"].is_null());
}

/// `listCounts`: what each list's saved filters keep, in one call.
#[tokio::test]
async fn aitd460_list_counts_answer_for_every_list_at_once() {
    let app = seeded(json!([
        task("a", json!({ "repeating": "daily", "listIds": [] })),
        task("b", json!({})),
        task(
            "c",
            json!({ "completed": true, "completedAt": "2026-08-01T00:00:00Z" })
        ),
    ]))
    .await;
    let counts = call(
        &app,
        json!({
            "kind": "listCounts",
            "lists": [
                { "id": "daily", "name": "", "isVirtual": true, "filterRepeating": "daily" },
                { "id": "l1", "name": "Work", "filterCompletion": "all" },
            ],
        }),
    )
    .await;
    assert_eq!(counts["value"], json!({ "daily": 1, "l1": 2 }), "{counts}");
}

/// AATD-39: the sidebar's numbers, as iOS's ListTaskCount draws them — a list's OPEN tasks, a saved
/// filter what its filters keep, a public list the server's count, and My Tasks the open tasks
/// assigned to the reader.
#[tokio::test]
async fn aatd39_list_badges_count_as_ios_sidebar_does() {
    let app = seeded(json!([
        task("open mine", json!({ "assigneeId": "me" })),
        task("open theirs", json!({ "assigneeId": "them" })),
        task(
            "done mine",
            json!({ "assigneeId": "me", "completed": true, "completedAt": "2026-08-01T00:00:00Z" })
        ),
        task(
            "elsewhere",
            json!({ "assigneeId": "me", "listIds": ["l2"], "repeating": "daily" })
        ),
    ]))
    .await;
    let badges = call(
        &app,
        json!({
            "kind": "listBadges",
            "lists": [
                { "id": "l1", "name": "Work", "filterCompletion": "all" },
                { "id": "l2", "name": "Home" },
                { "id": "pub", "name": "Ideas", "privacy": "PUBLIC", "taskCount": 7 },
                { "id": "daily", "name": "", "isVirtual": true, "filterRepeating": "daily" },
            ],
            "myTasksId": "my-tasks",
        }),
    )
    .await;
    assert_eq!(
        badges["value"],
        json!({ "l1": 2, "l2": 1, "pub": 7, "daily": 1, "my-tasks": 2 }),
        "{badges}"
    );
}

/// Task e22621e2: the whole sidebar in one call — the places only, in order, each with the badge
/// `listBadges` gives it. Android (`SidebarViewModel.kt`) hid board columns and labels but offered
/// GitHub milestones and iterations as lists, which is the divergence this command ends.
#[tokio::test]
async fn e22621e2_the_sidebar_answers_with_the_places_in_order_and_their_badges() {
    let app = app_with(StubTransport::new());
    app.store
        .set_metadata("account.current-user", r#"{"id":"me","name":"Jon"}"#)
        .expect("stores");
    let seeded = call(
        &app,
        json!({
            "kind": "seedCache",
            "lists": [
                { "id": "l1", "name": "Work" },
                { "id": "l2", "name": "home" },
                { "id": "fav", "name": "Shopping", "isFavorite": true, "favoriteOrder": 0 },
                { "id": "col", "name": "Doing", "listType": "status" },
                { "id": "lab", "name": "Bugs", "listType": "label" },
                { "id": "mile", "name": "v2.1", "listType": "milestone" },
                { "id": "iter", "name": "Sprint 4", "listType": "iteration" },
            ],
            "tasks": [
                task("mine", json!({ "assigneeId": "me" })),
                task("theirs", json!({ "assigneeId": "them" })),
                task("shopping", json!({ "assigneeId": "me", "listIds": ["fav"] })),
            ],
        }),
    )
    .await;
    assert_eq!(seeded["value"]["seeded"], true, "{seeded}");

    let sidebar = call(&app, json!({ "kind": "sidebar" })).await;

    let section = |name: &str| -> Vec<(String, Value)> {
        sidebar["value"][name]
            .as_array()
            .unwrap_or_else(|| panic!("{name}: {sidebar}"))
            .iter()
            .map(|list| {
                (
                    list["name"].as_str().expect("a name").to_string(),
                    list["taskCount"].clone(),
                )
            })
            .collect()
    };
    assert_eq!(
        section("favorites"),
        [("Shopping".to_string(), json!(1))],
        "{sidebar}"
    );
    assert_eq!(
        section("lists"),
        [
            ("home".to_string(), json!(0)),
            ("Work".to_string(), json!(2)),
        ],
        "a column, a label, a milestone and an iteration are not places: {sidebar}"
    );
    assert_eq!(
        sidebar["value"]["myTasks"]["id"],
        json!(crate::filters::my_tasks::VIRTUAL_ID),
        "{sidebar}"
    );
    assert_eq!(
        sidebar["value"]["myTasks"]["taskCount"],
        json!(2),
        "My Tasks counts the reader's open tasks: {sidebar}"
    );
}

/// iOS draws a search result's subtasks under it; asked to, the search splices them in by the
/// default completion window. Unasked, results stay flat (the Mac, web).
#[tokio::test]
async fn aitd460_search_splices_subtasks_when_asked() {
    let app = seeded(json!([
        task("milk run", json!({})),
        task("bread", json!({ "parentTaskId": "milk run" })),
        task(
            "old",
            json!({ "parentTaskId": "milk run", "completed": true,
                            "completedAt": "2026-08-01T00:00:00Z" })
        ),
    ]))
    .await;
    let row_ids = |answer: &Value| -> Vec<String> {
        answer["value"]["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| row["id"].as_str().expect("an id").to_string())
            .collect()
    };
    let flat = call(&app, json!({ "kind": "searchTasks", "query": "milk" })).await;
    assert_eq!(row_ids(&flat), ["milk run"]);
    let spliced = call(
        &app,
        json!({ "kind": "searchTasks", "query": "milk", "subtaskDisplay": "indented" }),
    )
    .await;
    assert_eq!(row_ids(&spliced), ["milk run", "bread"]);
    let off = call(
        &app,
        json!({ "kind": "searchTasks", "query": "milk", "subtaskDisplay": "indented",
                "showSubtasks": false }),
    )
    .await;
    assert_eq!(row_ids(&off), ["milk run"]);
}
