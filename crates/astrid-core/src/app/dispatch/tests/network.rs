//! Sync, the outbox, the journal and the cache.

use super::*;

/// Offline is not an error the user needs to see: the write is journalled and will go.
#[tokio::test]
async fn a_write_made_offline_still_succeeds() {
    let app = app_with(StubTransport::new().fallback(Err(
        crate::api::TransportError::Unreachable("no network".into()),
    )));
    let created = call(&app, json!({ "kind": "createTask", "title": "Buy milk" })).await;
    assert_eq!(created["ok"], true);

    let stats = call(&app, json!({ "kind": "outboxStats" })).await;
    assert_eq!(stats["value"]["hasUnsentWork"], true);
}

#[tokio::test]
async fn a_sync_that_cannot_reach_the_server_reports_rather_than_fails() {
    let app = app_with(StubTransport::new().fallback(Err(
        crate::api::TransportError::Unreachable("no network".into()),
    )));
    let report = call(&app, json!({ "kind": "sync" })).await;
    assert_eq!(report["ok"], true);
    assert_eq!(report["value"]["fetched"], false);
}

/// ADEV-1329. A rejected session and a dead network both answered `fetched: false` and nothing
/// else, so a shell could not tell "try later" from "sign in again" and did neither.
#[tokio::test]
async fn adev_1329_a_sync_that_fetched_nothing_says_why() {
    let answering = |status: u16, body: serde_json::Value| {
        app_with(
            StubTransport::new().fallback(Ok(crate::api::HttpResponse {
                status,
                headers: vec![("content-type".into(), "application/json".into())],
                body: body.to_string().into_bytes(),
            })),
        )
    };

    let rejected = answering(401, json!({ "error": "Unauthorized" }));
    let answer = call(&rejected, json!({ "kind": "sync" })).await;
    assert_eq!(answer["ok"], true, "still an answer, not an error");
    assert_eq!(answer["value"]["fetched"], false);
    assert_eq!(answer["value"]["failure"]["kind"], "unauthorized");

    let offline = app_with(StubTransport::new().fallback(Err(
        crate::api::TransportError::Unreachable("no network".into()),
    )));
    let answer = call(&offline, json!({ "kind": "sync" })).await;
    assert_eq!(answer["value"]["failure"]["kind"], "offline");

    let broken = answering(500, json!({ "error": "boom" }));
    let answer = call(&broken, json!({ "kind": "sync" })).await;
    assert_eq!(answer["value"]["failure"]["status"], 500);

    let fine = answering(200, json!({ "lists": [], "tasks": [] }));
    let answer = call(&fine, json!({ "kind": "sync" })).await;
    assert_eq!(answer["value"]["fetched"], true);
    assert!(answer["value"]["failure"].is_null(), "nothing went wrong");
}

/// A callback that arrives after signing out must not sign the user back in.
/// A refused write says why, where its count is shown — the Apple settings screen's readout.
#[tokio::test]
async fn the_outbox_stats_say_why_a_write_was_refused() {
    let app = app_with(StubTransport::new());
    let entry = crate::outbox::build(
        crate::outbox::kind::CREATE_TASK,
        json!({ "body": { "title": "x" } }),
        "temp_1",
        app.clock.now(),
    );
    crate::outbox::journal::enqueue(&app.store, &entry).expect("enqueues");
    crate::outbox::journal::mark_dead(&app.store, &entry.id, "403 not yours", app.clock.now())
        .expect("records");
    let stats = call(&app, json!({ "kind": "outboxStats" })).await;
    assert_eq!(stats["value"]["failed"], 1);
    assert_eq!(stats["value"]["deadLetters"][0]["kind"], "createTask");
    assert_eq!(stats["value"]["deadLetters"][0]["error"], "403 not yours");
}

/// `retryable` is the count a shell can put a "Try again" beside: how many of the refused writes
/// `retryDeadLetters` would actually give another go. A refused *delete* is never replayed, so
/// drawing `failed` there offered a button that answered "nothing to retry" and a row that never
/// cleared (task 22e9bc7b).
#[tokio::test]
async fn the_outbox_stats_separate_refused_writes_from_retryable_ones_task_22e9bc7b() {
    let app = app_with(StubTransport::new());
    for kind in [
        crate::outbox::kind::CREATE_TASK,
        crate::outbox::kind::DELETE_TASK,
    ] {
        let entry =
            crate::outbox::build(kind, json!({ "taskId": "t1" }), "temp_1", app.clock.now());
        crate::outbox::journal::enqueue(&app.store, &entry).expect("enqueues");
        crate::outbox::journal::mark_dead(&app.store, &entry.id, "403 not yours", app.clock.now())
            .expect("records");
    }

    let stats = call(&app, json!({ "kind": "outboxStats" })).await;
    assert_eq!(stats["value"]["failed"], 2, "both were refused");
    assert_eq!(stats["value"]["retryable"], 1, "the delete is not replayed");

    // And a retry revives exactly that many, leaving the row honest about what is left.
    let retried = call(&app, json!({ "kind": "retryDeadLetters" })).await;
    assert_eq!(retried["value"]["revived"], 1);
    let after = call(&app, json!({ "kind": "outboxStats" })).await;
    assert_eq!(
        after["value"]["retryable"], 0,
        "nothing left to offer a retry for"
    );
}

/// Clearing the cache forgets rows but keeps what has not been sent.
#[tokio::test]
async fn clearing_the_cache_keeps_the_journal() {
    let app = app_with(StubTransport::new());
    call(&app, json!({ "kind": "createTask", "title": "Unsent" })).await;
    call(&app, json!({ "kind": "clearCache" })).await;
    assert!(app.store.tasks().expect("reads").is_empty());
    assert_eq!(
        crate::outbox::journal::all(&app.store)
            .expect("reads")
            .len(),
        1
    );
}

/// An upgrade that runs again after a partial failure imports each write once.
#[tokio::test]
async fn a_write_is_imported_once() {
    let app = app_with(StubTransport::new());
    let import = json!({
        "kind": "importJournalEntry", "entryKind": "removeMember",
        "payload": { "listId": "l1", "userId": "u2" }, "clientRequestId": "cdmember-u2-delete"
    });
    call(&app, import.clone()).await;
    call(&app, import).await;
    assert_eq!(
        crate::outbox::journal::all(&app.store)
            .expect("reads")
            .len(),
        1
    );
}

/// The Apple apps' first launch after the move: their own cache goes in once, so an offline start
/// still shows everything — and never over a cache this crate already filled.
#[tokio::test]
async fn a_seed_fills_an_empty_cache_once() {
    let app = app_with(StubTransport::new());
    let seeded = call(
        &app,
        json!({ "kind": "seedCache",
                "lists": [{ "id": "l1", "name": "Home", "ownerId": "me", "privacy": "PRIVATE" }],
                "tasks": [{ "id": "t1", "title": "From Core Data", "listIds": ["l1"] }],
                "projects": [{ "id": "p1", "name": "Board" }],
                "channels": [{ "id": "c1", "listId": "l1" }],
                "messages": [{ "id": "m1", "channelId": "c1", "content": "offline history" }] }),
    )
    .await;
    assert_eq!(seeded["value"]["seeded"], true, "{seeded}");
    assert_eq!(
        call(&app, json!({ "kind": "projects" })).await["value"][0]["id"],
        "p1"
    );
    let chat = call(&app, json!({ "kind": "chatMessages", "channelId": "c1" })).await;
    assert_eq!(chat["value"][0]["content"], "offline history");
    let tasks = call(&app, json!({ "kind": "tasks" })).await;
    assert_eq!(tasks["value"][0]["title"], "From Core Data");
    let journal = call(&app, json!({ "kind": "outboxStats" })).await;
    assert_eq!(
        journal["value"]["hasUnsentWork"], false,
        "a seed journals nothing"
    );

    let again = call(
        &app,
        json!({ "kind": "seedCache", "tasks": [{ "id": "t2", "title": "Stale" }] }),
    )
    .await;
    assert_eq!(again["value"]["seeded"], false);
    let tasks = call(&app, json!({ "kind": "tasks" })).await;
    assert_eq!(tasks["value"].as_array().map(Vec::len), Some(1));
}

/// ADEV-881: the Apple apps say who the no-account user is with a seed that names only
/// `currentUser`, on entering and on restoring that mode. A restored cache already holds tasks,
/// so the seed used to stop before recording anyone, and lists made then had no owner. The user
/// is recorded either way; a filled cache still keeps its lists and tasks.
#[tokio::test]
async fn adev_881_a_seed_over_a_filled_cache_still_records_who_is_here() {
    let app = app_with(StubTransport::new());
    call(
        &app,
        json!({ "kind": "seedCache", "tasks": [{ "id": "t1", "title": "Kept" }] }),
    )
    .await;

    let again = call(
        &app,
        json!({ "kind": "seedCache",
                "currentUser": { "id": "local_me", "name": "Me" },
                "tasks": [{ "id": "t2", "title": "Stale" }] }),
    )
    .await;

    assert_eq!(again["value"]["seeded"], false, "{again}");
    assert_eq!(
        call(&app, json!({ "kind": "currentUser" })).await["value"]["id"],
        "local_me"
    );
    let tasks = call(&app, json!({ "kind": "tasks" })).await;
    assert_eq!(tasks["value"].as_array().map(Vec::len), Some(1), "{tasks}");
    let created = call(&app, json!({ "kind": "createList", "name": "Home" })).await;
    assert_eq!(created["value"]["ownerId"], "local_me", "{created}");
}

/// ADEV-903: a list made with no account before the core stamped its maker sits in the cache
/// ownerless under its `temp_` id. Restoring no-account mode names the person, and that makes it
/// theirs, so the Apple apps no longer have to fill the owner in themselves.
#[tokio::test]
async fn adev_903_naming_who_is_here_adopts_their_ownerless_unsent_lists() {
    let app = app_with(StubTransport::new());
    call(
        &app,
        json!({ "kind": "seedCache",
                "tasks": [{ "id": "t1", "title": "Kept" }],
                "lists": [{ "id": "temp_old", "name": "Groceries" },
                          { "id": "l-real", "name": "Synced" }] }),
    )
    .await;

    call(
        &app,
        json!({ "kind": "seedCache", "currentUser": { "id": "local_me", "name": "Me" } }),
    )
    .await;

    let lists = call(&app, json!({ "kind": "lists" })).await;
    let owner = |id: &str| {
        lists["value"]
            .as_array()
            .and_then(|all| all.iter().find(|list| list["id"] == id))
            .map(|list| list["ownerId"].clone())
    };
    assert_eq!(owner("temp_old"), Some(json!("local_me")), "{lists}");
    assert_ne!(owner("l-real"), Some(json!("local_me")), "{lists}");
}

/// AATD-18. A UI-test build seeds who is signed in, exactly as sign-in records it, so My Tasks —
/// which is only what is assigned to the reader (D25) — has someone to be about.
#[tokio::test]
async fn aatd_18_a_seed_can_say_who_is_signed_in() {
    let app = app_with(StubTransport::new());
    call(
        &app,
        json!({ "kind": "seedCache",
                "currentUser": { "id": "u-me", "name": "Ada", "email": "ada@example.com" },
                "tasks": [{ "id": "t1", "title": "Mine", "assigneeId": "u-me", "creatorId": "u-me" },
                          { "id": "t2", "title": "Theirs", "assigneeId": "u-them", "creatorId": "u-them" }] }),
    )
    .await;
    assert_eq!(
        call(&app, json!({ "kind": "currentUser" })).await["value"]["id"],
        "u-me"
    );
    let mine = call(&app, json!({ "kind": "myTasksList" })).await;
    let rows = call(
        &app,
        json!({ "kind": "rowsForList", "listId": mine["value"]["id"] }),
    )
    .await;
    let titles: Vec<_> = rows["value"]["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["title"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(titles, ["Mine"], "{rows}");
}

/// A write another client's journal queued offline goes out from this one, as it was, under its
/// original idempotency key.
#[tokio::test]
async fn an_imported_write_is_journaled_verbatim_under_its_own_key() {
    let app = app_with(StubTransport::new());
    let answer = call(
        &app,
        json!({ "kind": "importJournalEntry", "entryKind": "updateTask",
                "payload": { "taskId": "temp_x", "body": { "completed": true } },
                "clientRequestId": "crid-1", "tempId": "temp_x" }),
    )
    .await;
    assert_eq!(answer["ok"], true, "{answer}");
    let journal = crate::outbox::journal::all(&app.store).expect("reads");
    let entry = journal.last().expect("journaled");
    assert_eq!(entry.kind, "updateTask");
    assert_eq!(entry.client_request_id, "crid-1");
    assert_eq!(entry.temp_id.as_deref(), Some("temp_x"));
    assert_eq!(entry.payload["body"]["completed"], true);

    let refused = call(
        &app,
        json!({ "kind": "importJournalEntry", "entryKind": "somethingElse",
                "payload": {}, "clientRequestId": "crid-2" }),
    )
    .await;
    assert_eq!(refused["ok"], false);
}

/// AATD-55: Settings' "Last Sync" — outboxStats says when the last pass was, or null before one.
#[tokio::test]
async fn aatd55_outbox_stats_say_when_the_last_sync_was() {
    let app = app_with(StubTransport::new());
    let before = call(&app, json!({ "kind": "outboxStats" })).await;
    assert!(before["value"]["lastSync"].is_null(), "{before}");
    app.store
        .set_metadata(crate::sync::LAST_SYNC_KEY, "2026-10-19T21:00:00Z")
        .expect("stores");
    let after = call(&app, json!({ "kind": "outboxStats" })).await;
    assert_eq!(
        after["value"]["lastSync"], "2026-10-19T21:00:00Z",
        "{after}"
    );
}
