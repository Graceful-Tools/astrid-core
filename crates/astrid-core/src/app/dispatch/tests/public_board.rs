//! A list's board for somebody outside its project (ADEV-1335; private lists, ADEV-1630): the
//! server sends projects only to their members, so the columns come from the `boardStates` the
//! list brings.

use std::sync::{Arc, Mutex};

use super::*;
use crate::app::background::LoopSet;
use crate::app::opened_lists::OPENED_LIST_FRESH;

/// A public list on a board nobody here is in the project of. `extra` lands over it.
fn outsiders_list(extra: serde_json::Value) -> crate::model::TaskList {
    let mut list = json!({
        "id": "l1", "name": "Feedback", "privacy": "PUBLIC", "ownerId": "them", "projectId": "p1"
    });
    for (key, value) in extra.as_object().expect("an object") {
        list[key] = value.clone();
    }
    serde_json::from_value(list).expect("a list")
}

fn review_state() -> serde_json::Value {
    json!([
        { "role": "ready", "name": "Up next", "order": 0 },
        { "role": "custom-review", "name": "Review", "order": 1 },
    ])
}

/// An app whose cache holds the list with its own columns, and no project.
fn app_with_review() -> App {
    let (app, _) = app_and_transport(StubTransport::new());
    app.store
        .upsert_list(&outsiders_list(json!({ "boardStates": review_state() })))
        .expect("stores");
    app
}

fn store_task(app: &App, task: serde_json::Value) {
    app.store
        .upsert_task(&serde_json::from_value(task).expect("a task"))
        .expect("stores");
}

async fn column_names(app: &App) -> Vec<String> {
    let board = call(app, json!({ "kind": "board", "listId": "l1" })).await;
    board["value"]["columns"]
        .as_array()
        .expect("columns")
        .iter()
        .map(|column| column["name"].as_str().unwrap_or_default().to_string())
        .collect()
}

const WITH_REVIEW: [&str; 6] = [
    "Waiting",
    "Ideas/Inbox",
    "Up next",
    "Doing",
    "Review",
    "Done",
];
const BUILT_IN: [&str; 5] = ["Waiting", "Ideas/Inbox", "Ready", "Doing", "Done"];

/// The columns, the card in one, the status menu, the Statuses section and a move.
#[tokio::test]
async fn adev_1335_an_outsider_sees_a_public_boards_own_columns() {
    let app = app_with_review();
    store_task(
        &app,
        json!({
            "id": "t1", "title": "Look at this", "listIds": ["l1"], "statusRole": "custom-review"
        }),
    );

    assert_eq!(column_names(&app).await, WITH_REVIEW);
    let board = call(
        &app,
        json!({ "kind": "board", "listId": "l1", "idsOnly": true }),
    )
    .await;
    assert_eq!(board["value"]["columns"][4]["ids"], json!(["t1"]));

    let menu = call(&app, json!({ "kind": "taskStatusOptions", "taskId": "t1" })).await;
    assert_eq!(menu["value"]["current"], "custom-review", "{menu}");

    let members = call(&app, json!({ "kind": "listMembers", "listId": "l1" })).await;
    let statuses: Vec<&str> = members["value"]["statuses"]
        .as_array()
        .expect("statuses")
        .iter()
        .filter_map(|status| status["name"].as_str())
        .collect();
    assert_eq!(statuses, ["Waiting", "Up next", "Doing", "Review"]);

    store_task(
        &app,
        json!({ "id": "t2", "title": "New", "listIds": ["l1"] }),
    );
    let moved = call(
        &app,
        json!({
            "kind": "moveTaskToColumn", "taskId": "t2", "columnId": "custom-review", "listId": "l1"
        }),
    )
    .await;
    assert_eq!(moved["value"]["statusRole"], "custom-review", "{moved}");
}

/// A project this account holds is the fuller answer, and wins — even one with no columns of its
/// own.
#[tokio::test]
async fn adev_1335_a_held_project_wins_over_the_lists_board_states() {
    let app = app_with_review();
    app.store
        .upsert_projects(&[
            serde_json::from_value(json!({ "id": "p1", "name": "Work" })).expect("a project"),
        ])
        .expect("stores");
    assert_eq!(column_names(&app).await, BUILT_IN);
}

/// `GET /api/v1/lists` never sends `boardStates`, so its absence says nothing and the cached value
/// stays. `[]` is an answer: the board has no columns of its own now.
#[tokio::test]
async fn adev_1335_a_list_without_board_states_keeps_the_cached_ones() {
    let app = app_with_review();
    app.store
        .upsert_lists(&[outsiders_list(json!({ "name": "Renamed" }))])
        .expect("stores");
    assert_eq!(column_names(&app).await, WITH_REVIEW);

    app.store
        .upsert_list(&outsiders_list(json!({ "boardStates": [] })))
        .expect("stores");
    assert_eq!(column_names(&app).await, BUILT_IN);
}

/// The states are one project's, so a move to another board drops them. Who may see the list has
/// nothing to do with it (ADEV-1630).
#[tokio::test]
async fn adev_1335_board_states_do_not_outlive_their_board() {
    for (change, columns) in [
        (json!({ "projectId": "p2" }), BUILT_IN.as_slice()),
        (json!({ "privacy": "PRIVATE" }), WITH_REVIEW.as_slice()),
        (json!({ "privacy": "SHARED" }), WITH_REVIEW.as_slice()),
    ] {
        let app = app_with_review();
        app.store
            .upsert_list(&outsiders_list(change.clone()))
            .expect("stores");
        assert_eq!(column_names(&app).await, columns, "{change}");
    }

    // Moved from this device, before the server has answered.
    let app = app_with_review();
    app.context
        .lists()
        .set_project("l1", Some("p2".into()))
        .expect("moves");
    assert_eq!(column_names(&app).await, BUILT_IN);
}

/// Opening a public list reads it whole. A list already in the cache takes the columns from that
/// read; one that is not stays out of the cache (task c5f7d870).
#[tokio::test]
async fn adev_1335_opening_a_public_list_refreshes_a_cached_ones_columns() {
    let answer = json!({ "list": {
        "id": "l1", "name": "Feedback", "privacy": "PUBLIC", "ownerId": "them",
        "projectId": "p1", "boardStates": review_state()
    } });
    let transport = StubTransport::new()
        .push_json("/api/v1/lists/l1", 200, answer.clone())
        .push_json("/api/v1/lists/l1", 200, answer);
    let (app, _) = app_and_transport(transport);
    let open = json!({ "kind": "publicList", "listId": "l1" });

    let opened = call(&app, open.clone()).await;
    assert_eq!(opened["value"]["list"]["boardStates"], review_state());
    assert!(app.store.list("l1").expect("reads").is_none());

    app.store
        .upsert_list(&outsiders_list(json!({ "name": "Mine" })))
        .expect("stores");
    assert_eq!(column_names(&app).await, BUILT_IN);
    call(&app, open).await;
    assert_eq!(column_names(&app).await, WITH_REVIEW);
    let cached = app.store.list("l1").expect("reads").expect("cached");
    assert_eq!(cached.name, "Mine", "only the columns are taken");
}

// ─── Opening a list this account is on, without being in its project (ADEV-1630) ──────────────

/// A signed-in app holding a private list on a board whose project it was never sent, with the
/// loop that reads opened lists running.
fn app_on_one_private_list(
    transport: StubTransport,
) -> (Arc<App>, crate::app::background::BackgroundLoops) {
    let app = App::with_parts(
        &Config {
            cache_path: ":memory:".into(),
            base_url: "https://astrid.cc".into(),
            platform: Default::default(),
            url_scheme: crate::app::DEFAULT_URL_SCHEME.into(),
            handoff_client_id: None,
            app_version: None,
        },
        Arc::new(crate::platform::MemorySecureStore::with(
            crate::platform::SESSION_COOKIE_KEY,
            "next-auth.session-token=abc",
        )),
        Arc::new(transport),
        Arc::new(crate::platform::FixedClock::parsed("2026-09-07T12:00:00Z")),
    )
    .expect("starts");
    app.store
        .upsert_list(&outsiders_list(
            json!({ "name": "Mine", "privacy": "PRIVATE" }),
        ))
        .expect("stores");
    let app = Arc::new(app);
    let loops = app.start_background(
        &tokio::runtime::Handle::current(),
        LoopSet {
            opened_lists: true,
            ..LoopSet::NONE
        },
    );
    (app, loops)
}

fn private_answer(states: serde_json::Value) -> serde_json::Value {
    json!({ "list": {
        "id": "l1", "name": "From the server", "privacy": "PRIVATE", "ownerId": "them",
        "projectId": "p1", "boardStates": states
    } })
}

fn list_reads(recorded: &Mutex<Vec<crate::api::HttpRequest>>) -> usize {
    let requests = recorded.lock().expect("lock");
    requests
        .iter()
        .filter(|request| request.url.ends_with("/api/v1/lists/l1"))
        .count()
}

/// Let the loop take its turns. No time passes.
async fn settle() {
    for _ in 0..32 {
        tokio::task::yield_now().await;
    }
}

/// Whichever read a shell draws the list with, the columns arrive behind it: the drawing waits for
/// nothing, the shell hears which list moved, and drawing it again asks nobody.
#[tokio::test(start_paused = true)]
async fn adev_1630_opening_a_private_list_fetches_its_boards_columns() {
    for open in ["board", "rowsForList", "listMembers"] {
        let transport = StubTransport::new()
            .push_json("/api/v1/lists/l1", 200, private_answer(review_state()))
            .push_json("/api/v1/lists/l1", 200, private_answer(json!([])));
        let recorded = transport.recorded.clone();
        let (app, _loops) = app_on_one_private_list(transport);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let listener = heard.clone();
        app.realtime()
            .on_change(move |change| listener.lock().expect("lock").push(change.clone()));

        call(&app, json!({ "kind": open, "listId": "l1" })).await;
        assert_eq!(list_reads(&recorded), 0, "{open}: drawing did not wait");
        settle().await;
        assert_eq!(list_reads(&recorded), 1, "{open}");
        assert_eq!(
            heard.lock().expect("lock").as_slice(),
            &[crate::realtime::Change::Synced {
                task_ids: Vec::new(),
                list_ids: vec!["l1".into()],
            }],
            "{open}"
        );
        assert_eq!(column_names(&app).await, WITH_REVIEW, "{open}");
        let cached = app.store.list("l1").expect("reads").expect("cached");
        assert_eq!(cached.name, "Mine", "{open}: only the columns are taken");
        settle().await;
        assert_eq!(list_reads(&recorded), 1, "{open}: a redraw asks nobody");

        // Opened again a while later, by when the columns may have changed.
        tokio::time::sleep(OPENED_LIST_FRESH).await;
        call(&app, json!({ "kind": open, "listId": "l1" })).await;
        settle().await;
        assert_eq!(list_reads(&recorded), 2, "{open}: asked again");
        assert_eq!(column_names(&app).await, BUILT_IN, "{open}");
    }
}

/// Somebody in the project holds the fuller answer, and a list on no board has no columns to ask
/// for.
#[tokio::test(start_paused = true)]
async fn adev_1630_a_list_whose_columns_are_known_is_not_read() {
    let transport = StubTransport::new();
    let recorded = transport.recorded.clone();
    let (app, _loops) = app_on_one_private_list(transport);
    app.store
        .upsert_projects(&[
            serde_json::from_value(json!({ "id": "p1", "name": "Work" })).expect("a project"),
        ])
        .expect("stores");
    app.store
        .upsert_list(&crate::model::TaskList::new("plain", "No board"))
        .expect("stores");
    for list in ["l1", "plain", "not-here"] {
        call(&app, json!({ "kind": "rowsForList", "listId": list })).await;
    }
    settle().await;
    assert!(recorded.lock().expect("lock").is_empty());
}

/// A read that failed is not an answer: the columns stay as they were and the next drawing asks
/// again.
#[tokio::test(start_paused = true)]
async fn adev_1630_a_failed_read_is_asked_again_by_the_next_drawing() {
    let transport = StubTransport::new()
        .push_json("/api/v1/lists/l1", 500, json!({ "error": "no" }))
        .push_json("/api/v1/lists/l1", 200, private_answer(review_state()));
    let recorded = transport.recorded.clone();
    let (app, _loops) = app_on_one_private_list(transport);
    assert_eq!(column_names(&app).await, BUILT_IN);
    settle().await;
    assert_eq!(list_reads(&recorded), 1);
    assert_eq!(column_names(&app).await, BUILT_IN);
    settle().await;
    assert_eq!(list_reads(&recorded), 2);
    assert_eq!(column_names(&app).await, WITH_REVIEW);
}
