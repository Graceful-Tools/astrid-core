//! List chat and the conversation with Astrid.

use super::*;

/// A message typed offline is in the transcript at once, marked as still going. The panel is
/// drawn from the cache and catches up afterwards, the same order the task list uses.
#[tokio::test]
async fn a_message_is_in_the_transcript_before_it_is_sent() {
    let app = app_with(StubTransport::new());
    app.store
        .upsert_channels(&[serde_json::from_value(json!({
            "id": "c1", "listId": "l1", "name": "Work"
        }))
        .expect("a channel")])
        .expect("stores");
    app.store
        .set_metadata("account.current-user", r#"{"id":"me","name":"Jon"}"#)
        .expect("stores");

    call(
        &app,
        json!({ "kind": "sendChatMessage", "channelId": "c1", "content": "on my way" }),
    )
    .await;

    let panel = call(&app, json!({ "kind": "chat", "listId": "l1" })).await;
    let messages = panel["value"]["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["content"], "on my way");
    assert_eq!(messages[0]["isMine"], true);
    assert_eq!(messages[0]["isPending"], true);
}

/// AATD-62: My Tasks has a conversation too — iOS's virtual channel, keyed by the reader. Asked for
/// `virtual:my-tasks`, chat finds it and resolveChatChannel answers it.
#[tokio::test]
async fn aatd62_my_tasks_has_its_own_conversation() {
    let app = app_with(StubTransport::new());
    app.store
        .upsert_channels(&[serde_json::from_value(json!({
            "id": "c7", "virtualKey": "virtual-chat:me:my-tasks", "name": "My Tasks"
        }))
        .expect("a channel")])
        .expect("stores");
    app.store
        .set_metadata("account.current-user", r#"{"id":"me","name":"Jon"}"#)
        .expect("stores");
    let resolved = call(
        &app,
        json!({ "kind": "resolveChatChannel", "listId": "virtual:my-tasks" }),
    )
    .await;
    assert_eq!(resolved["value"]["id"], "c7", "{resolved}");
    call(
        &app,
        json!({ "kind": "sendChatMessage", "channelId": "c7", "content": "plan the week" }),
    )
    .await;
    let panel = call(
        &app,
        json!({ "kind": "chat", "listId": "virtual:my-tasks" }),
    )
    .await;
    assert_eq!(panel["value"]["channelId"], "c7", "{panel}");
    assert_eq!(panel["value"]["messages"][0]["content"], "plan the week");
}

/// A picture sent in chat: in the transcript at once under the id its thumbnail was drawn with,
/// the upload queued with the conversation's list, and the message waiting for the upload — the
/// Apple apps' upload-then-send chain, now the core's.
#[tokio::test]
async fn a_picture_sent_in_chat_waits_for_its_upload() {
    let app = app_with(StubTransport::new());
    app.store
        .upsert_channels(&[
            serde_json::from_value(json!({ "id": "c1", "listId": "l1" })).expect("a channel"),
        ])
        .expect("stores");
    let scratch = std::env::temp_dir().join(format!("astrid-{}", crate::outbox::new_temp_id()));
    std::fs::write(&scratch, b"a photo").expect("writes");

    let sent = call(
        &app,
        json!({
            "kind": "sendChatMessage", "channelId": "c1", "content": "",
            "path": scratch.to_string_lossy(), "fileId": "temp_thumb", "name": "photo.jpg",
            "mimeType": "image/jpeg", "clientRequestId": "temp_row"
        }),
    )
    .await;
    std::fs::remove_file(&scratch).expect("removes");

    assert_eq!(sent["ok"], true, "{sent}");
    assert_eq!(sent["value"]["id"], "temp_row");
    assert_eq!(sent["value"]["type"], "ATTACHMENT");
    assert_eq!(sent["value"]["secureFiles"][0]["id"], "temp_thumb");
    let queued = crate::outbox::journal::all(&app.store).expect("reads");
    let upload = queued
        .iter()
        .find(|entry| entry.kind == crate::outbox::kind::UPLOAD_ATTACHMENT)
        .expect("the upload is queued");
    assert_eq!(upload.payload["context"]["listId"], "l1");
    let ready = crate::outbox::scheduler::runnable(&queued, app.clock.now(), &Default::default());
    assert_eq!(
        ready
            .iter()
            .map(|entry| entry.kind.as_str())
            .collect::<Vec<_>>(),
        vec![crate::outbox::kind::UPLOAD_ATTACHMENT],
        "the message goes after the file it carries"
    );
}

/// Opening a conversation for the first time: the channel from the server, then its newest page.
#[tokio::test]
async fn a_conversation_is_resolved_then_paged() {
    let transport = StubTransport::new()
        .push_json(
            "/api/v1/chat/channels",
            200,
            json!({ "channel": { "id": "c1", "listId": "l1" } }),
        )
        .push_json(
            "/messages",
            200,
            json!({ "messages": [
                { "id": "m1", "channelId": "c1", "content": "hi", "createdAt": "2026-09-07T11:00:00Z" }
            ], "hasMore": true }),
        );
    let app = app_with(transport);
    let channel = call(
        &app,
        json!({ "kind": "resolveChatChannel", "listId": "l1" }),
    )
    .await;
    assert_eq!(channel["value"]["id"], "c1", "{channel}");
    let page = call(
        &app,
        json!({ "kind": "loadChatMessages", "channelId": "c1" }),
    )
    .await;
    assert_eq!(page["value"]["hasMore"], true, "{page}");
    assert_eq!(page["value"]["messages"][0]["id"], "m1");
    let cached = call(&app, json!({ "kind": "chatMessages", "channelId": "c1" })).await;
    assert_eq!(cached["value"][0]["content"], "hi");
}

/// Chat is a feature a deployment can be without. A shell that read "no channel" as an error
/// would show a broken panel to everybody on a server that simply does not have it.
#[tokio::test]
async fn a_list_with_no_channel_has_an_empty_chat_rather_than_an_error() {
    let app = app_with(StubTransport::new());
    let panel = call(&app, json!({ "kind": "chat", "listId": "l1" })).await;
    assert_eq!(panel["ok"], true);
    assert!(panel["value"]["channelId"].is_null());
    assert!(panel["value"]["messages"]
        .as_array()
        .expect("messages")
        .is_empty());
}

// ── Astrid's reply is asked for by the delivery (ADEV-1301) ──────────────────────────────────

/// An app over the cache at `path`, as a launch at `now` finds it.
fn launched_at(
    path: &std::path::Path,
    now: &str,
    transport: StubTransport,
) -> (App, std::sync::Arc<StubTransport>) {
    let transport = std::sync::Arc::new(transport);
    let app = App::with_parts(
        &Config {
            cache_path: path.to_string_lossy().into_owned(),
            base_url: "https://astrid.cc".into(),
            platform: Default::default(),
            url_scheme: crate::app::DEFAULT_URL_SCHEME.into(),
            handoff_client_id: None,
            app_version: None,
        },
        std::sync::Arc::new(crate::platform::MemorySecureStore::new()),
        transport.clone(),
        std::sync::Arc::new(crate::platform::FixedClock::parsed(now)),
    )
    .expect("starts");
    (app, transport)
}

/// A list's conversation and My Tasks', known to this device.
fn with_conversations(app: &App) {
    app.store
        .upsert_channels(&[
            serde_json::from_value(json!({ "id": "c1", "listId": "l1" })).expect("a channel"),
            serde_json::from_value(json!({ "id": "c7", "virtualKey": "virtual-chat:me:my-tasks" }))
                .expect("a channel"),
        ])
        .expect("stores");
}

/// The server taking a message and giving it the id `m1`.
fn delivering(channel: &str) -> StubTransport {
    StubTransport::new().push_json(
        &format!("/chat/channels/{channel}/messages"),
        200,
        json!({ "message": { "id": "m1", "channelId": channel, "content": "x" } }),
    )
}

/// The bodies of the requests for Astrid's reply.
fn asked(transport: &StubTransport) -> Vec<serde_json::Value> {
    transport
        .requests()
        .iter()
        .filter(|request| request.url.ends_with("/astrid-response"))
        .map(|request| {
            serde_json::from_slice(request.body.as_deref().unwrap_or_default()).expect("json")
        })
        .collect()
}

fn messages_posted(transport: &StubTransport) -> usize {
    transport
        .requests()
        .iter()
        .filter(|request| request.url.ends_with("/messages"))
        .count()
}

/// Say `content` in `channel`, leaving Astrid's reply to the core.
async fn say(app: &App, channel: &str, content: &str) -> serde_json::Value {
    let sent = call(
        app,
        json!({
            "kind": "sendChatMessage", "channelId": channel, "content": content, "askAstrid": {}
        }),
    )
    .await;
    assert_eq!(sent["ok"], true, "{sent}");
    sent
}

/// The report: written offline, the app closed, delivered at the next start — and nobody asked
/// her. The question is in the journal beside the message, so it survives the restart.
#[tokio::test]
async fn adev_1301_astrid_is_asked_about_a_message_delivered_after_a_restart() {
    let path = std::env::temp_dir().join(format!("astrid-{}.db", crate::outbox::new_temp_id()));
    {
        let offline = crate::api::TransportError::Unreachable("no network".into());
        let (app, transport) = launched_at(
            &path,
            "2026-09-07T12:00:00Z",
            StubTransport::new().fallback(Err(offline)),
        );
        with_conversations(&app);
        say(&app, "c1", "@[Astrid](a1) what is due?").await;
        app.runner.drain().await.expect("drains");
        assert!(asked(&transport).is_empty(), "the message is not there yet");
    }

    let (app, transport) = launched_at(
        &path,
        "2026-09-07T15:00:00Z",
        delivering("c1").push_json("/astrid-response", 202, json!({ "accepted": true })),
    );
    app.runner.drain().await.expect("drains");
    app.runner.drain().await.expect("drains");

    assert_eq!(
        asked(&transport),
        vec![json!({ "message_id": "m1", "content": "what is due?" })],
        "once, with the server's id and the question without its mention"
    );
    assert_eq!(messages_posted(&transport), 1);
    drop(app);
    let _ = std::fs::remove_file(&path);
}

/// Who is asked is `astridReply`'s decision, given where the message was said and what the device
/// can do. A client that says nothing about Astrid still asks for itself, as it did before.
#[tokio::test]
async fn adev_1301_the_server_is_asked_only_when_it_is_the_one_to_answer() {
    let on_device = json!({ "onDeviceChosen": true, "onDeviceAvailable": true });
    let cannot_run = json!({ "onDeviceChosen": true });
    for (channel, content, ask, expected) in [
        ("c7", "plan the week", Some(json!({})), 1),
        ("c1", "morning all", Some(json!({})), 0),
        ("c1", "@[Astrid](a1) hi", Some(json!({})), 1),
        ("c1", "@[Astrid](a1)", Some(json!({})), 0),
        ("c7", "plan the week", Some(on_device), 0),
        ("c7", "plan the week", Some(cannot_run), 1),
        ("c7", "plan the week", None, 0),
        // A conversation this device cannot place is not taken for My Tasks.
        ("c9", "morning all", Some(json!({})), 0),
    ] {
        let (app, transport) =
            app_and_transport(delivering(channel).push_json("/astrid-response", 202, json!({})));
        with_conversations(&app);
        let mut command =
            json!({ "kind": "sendChatMessage", "channelId": channel, "content": content });
        if let Some(ask) = &ask {
            command["askAstrid"] = ask.clone();
        }
        call(&app, command).await;
        app.runner.drain().await.expect("drains");
        assert_eq!(
            asked(&transport).len(),
            expected,
            "{channel} {content:?} {ask:?}"
        );
    }
}

/// The report (ADEV-1557): in a list with nobody else in it, neither the first question nor the
/// "Yes" to what she asked back reached her. The core knows who is in the list and what was said
/// last, so a client that sends `askAstrid` passes nothing new.
#[tokio::test]
async fn adev_1557_she_answers_in_a_list_of_one_and_when_she_asked() {
    let said = |id: &str, author: &str, content: &str, at: &str| {
        json!({ "id": id, "channelId": "c1", "authorId": author, "content": content,
            "createdAt": format!("2026-09-07T{at}:00Z") })
    };
    let lunch = said("b0", "ann", "Lunch?", "10:00");
    let plank = said("a1", "astrid", "Want me to add **Plank**?", "10:30");
    let noon = said("b1", "ann", "Noon?", "11:00");
    let just_me = json!([{ "userId": "claude" }]);
    let with_ann = json!([{ "userId": "claude" }, { "userId": "ann" }]);
    for (name, members, history, reply_to, expected) in [
        ("just me", &just_me, json!([]), None, 1),
        ("two people", &with_ann, json!([]), None, 0),
        ("she asked last", &with_ann, json!([lunch, plank]), None, 1),
        ("Ann spoke since", &with_ann, json!([plank, noon]), None, 0),
        (
            "a reply to her question",
            &with_ann,
            json!([plank, noon]),
            Some("a1"),
            1,
        ),
        (
            "a reply to Ann",
            &with_ann,
            json!([lunch, plank]),
            Some("b0"),
            0,
        ),
    ] {
        let (app, transport) =
            app_and_transport(delivering("c1").push_json("/astrid-response", 202, json!({})));
        with_conversations(&app);
        let agents: Vec<crate::model::User> = serde_json::from_value(json!([
            { "id": "claude", "isAIAgent": true },
            { "id": "astrid", "isAIAgent": true, "aiAgentType": "astrid_agent" },
        ]))
        .expect("agents");
        app.store.upsert_users(&agents).expect("stores");
        let list: crate::model::TaskList = serde_json::from_value(
            json!({ "id": "l1", "name": "Health", "ownerId": "me", "listMembers": members }),
        )
        .expect("a list");
        app.store
            .upsert_lists(std::slice::from_ref(&list))
            .expect("stores");
        let history: Vec<crate::model::ChatMessage> =
            serde_json::from_value(history).expect("messages");
        app.store.upsert_messages(&history).expect("stores");

        let send = |device: serde_json::Value| {
            json!({ "kind": "sendChatMessage", "channelId": "c1", "content": "Yes",
                "replyToId": reply_to, "askAstrid": device })
        };
        let sent = call(&app, send(json!({}))).await;
        app.runner.drain().await.expect("drains");
        assert_eq!(asked(&transport).len(), expected, "{name}");

        // The decision comes back with the message, so the device acts on the same one (ADEV-1562).
        let decided = |responder: &str| match expected {
            1 => json!({ "responder": responder, "prompt": "Yes" }),
            _ => json!({ "responder": "nobody", "prompt": "" }),
        };
        assert_eq!(sent["value"]["astridReply"], decided("server"), "{name}");
        assert_eq!(sent["value"]["content"], "Yes", "still the message");

        let (app, _) = app_and_transport(StubTransport::new());
        with_conversations(&app);
        app.store.upsert_users(&agents).expect("stores");
        app.store.upsert_lists(&[list]).expect("stores");
        app.store.upsert_messages(&history).expect("stores");
        let on_device = json!({ "onDeviceChosen": true, "onDeviceAvailable": true });
        let sent = call(&app, send(on_device)).await;
        assert_eq!(sent["value"]["astridReply"], decided("onDevice"), "{name}");
    }
}

/// Nobody asked, nothing decided: a client that leaves `askAstrid` out gets the plain message.
#[tokio::test]
async fn adev_1562_a_send_that_asks_nobody_carries_no_decision() {
    let (app, _) = app_and_transport(StubTransport::new());
    with_conversations(&app);
    let sent = call(
        &app,
        json!({ "kind": "sendChatMessage", "channelId": "c7", "content": "hi" }),
    )
    .await;
    assert_eq!(sent["ok"], true, "{sent}");
    assert!(sent["value"].get("astridReply").is_none(), "{sent}");
}

/// Her not being reachable is not the message's failure: it stays delivered and is not sent
/// again.
#[tokio::test]
async fn adev_1301_a_failed_question_neither_fails_nor_resends_the_message() {
    for status in [404, 503] {
        let (app, transport) = app_and_transport(delivering("c7").push_json(
            "/astrid-response",
            status,
            json!({ "error": "no" }),
        ));
        with_conversations(&app);
        say(&app, "c7", "hi").await;
        app.runner.drain().await.expect("drains");
        app.runner.drain().await.expect("drains");

        assert_eq!(asked(&transport).len(), 1, "{status}");
        assert_eq!(messages_posted(&transport), 1, "{status}");
        let messages = app.context.chat().messages("c7").expect("reads");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].id, "m1", "delivered, whatever became of her");
    }
}

/// "Try again" a day later: the message's own entry is long pruned, and the question still goes.
#[tokio::test]
async fn adev_1301_a_refused_question_can_be_tried_again_after_the_message_is_pruned() {
    let path = std::env::temp_dir().join(format!("astrid-{}.db", crate::outbox::new_temp_id()));
    {
        let (app, _) = launched_at(
            &path,
            "2026-09-07T12:00:00Z",
            delivering("c7").push_json("/astrid-response", 403, json!({ "error": "no" })),
        );
        with_conversations(&app);
        say(&app, "c7", "hi").await;
        app.runner.drain().await.expect("drains");
    }
    let (app, transport) = launched_at(
        &path,
        "2026-09-08T12:00:00Z",
        StubTransport::new().push_json("/astrid-response", 202, json!({})),
    );
    app.runner.drain().await.expect("drains");
    let retried = call(&app, json!({ "kind": "retryDeadLetters" })).await;
    assert_eq!(retried["value"]["revived"], 1, "{retried}");
    app.runner.drain().await.expect("drains");
    assert_eq!(
        asked(&transport),
        vec![json!({ "message_id": "m1", "content": "hi" })]
    );
    drop(app);
    let _ = std::fs::remove_file(&path);
}

/// A message the server refused has nothing to answer, so she is not asked about it. Tried again
/// and delivered, it does.
#[tokio::test]
async fn adev_1301_a_refused_message_is_asked_about_only_once_it_is_delivered() {
    let refused_then_taken = StubTransport::new()
        .push_json("/messages", 403, json!({ "error": "not yours" }))
        .push_json(
            "/messages",
            200,
            json!({ "message": { "id": "m1", "channelId": "c7", "content": "hi" } }),
        )
        .push_json("/astrid-response", 202, json!({}));
    let (app, transport) = app_and_transport(refused_then_taken);
    with_conversations(&app);
    say(&app, "c7", "hi").await;
    app.runner.drain().await.expect("drains");
    assert!(asked(&transport).is_empty());

    call(&app, json!({ "kind": "retryDeadLetters" })).await;
    app.runner.drain().await.expect("drains");
    assert_eq!(
        asked(&transport),
        vec![json!({ "message_id": "m1", "content": "hi" })]
    );
}

/// The device was to answer and could not, so the shell asks the server after all — naming the
/// message by the only id `sendChatMessage` gave it. That was sent as it was, and the server,
/// which has no such message, answered 404. It waits for the delivery instead, restart or not.
#[tokio::test]
async fn adev_1303_asking_about_an_undelivered_message_waits_for_its_delivery() {
    let path = std::env::temp_dir().join(format!("astrid-{}.db", crate::outbox::new_temp_id()));
    {
        let offline = crate::api::TransportError::Unreachable("no network".into());
        let (app, transport) = launched_at(
            &path,
            "2026-09-07T12:00:00Z",
            StubTransport::new().fallback(Err(offline)),
        );
        with_conversations(&app);
        let sent = call(
            &app,
            json!({
                "kind": "sendChatMessage", "channelId": "c7", "content": "hi",
                "askAstrid": { "onDeviceChosen": true, "onDeviceAvailable": true }
            }),
        )
        .await;
        for _ in 0..2 {
            let ask = call(
                &app,
                json!({
                    "kind": "requestAstridResponse", "channelId": "c7", "content": "hi",
                    "messageId": sent["value"]["id"]
                }),
            )
            .await;
            assert_eq!(ask["ok"], true, "{ask}");
        }
        assert!(asked(&transport).is_empty());
    }
    let (app, transport) = launched_at(
        &path,
        "2026-09-07T15:00:00Z",
        delivering("c7").push_json("/astrid-response", 202, json!({})),
    );
    app.runner.drain().await.expect("drains");
    app.runner.drain().await.expect("drains");
    assert_eq!(
        asked(&transport),
        vec![json!({ "message_id": "m1", "content": "hi" })],
        "once, with the server's id"
    );
    drop(app);
    let _ = std::fs::remove_file(&path);
}

/// The answer on the device can fail after the message has gone: the temporary id the shell still
/// holds is the server's by then.
#[tokio::test]
async fn adev_1303_asking_about_a_message_delivered_meanwhile_uses_the_servers_id() {
    let (app, transport) =
        app_and_transport(delivering("c7").push_json("/astrid-response", 202, json!({})));
    with_conversations(&app);
    let sent = call(
        &app,
        json!({ "kind": "sendChatMessage", "channelId": "c7", "content": "hi" }),
    )
    .await;
    app.runner.drain().await.expect("drains");
    call(
        &app,
        json!({
            "kind": "requestAstridResponse", "channelId": "c7", "content": "hi",
            "messageId": sent["value"]["id"]
        }),
    )
    .await;
    app.runner.drain().await.expect("drains");
    assert_eq!(
        asked(&transport),
        vec![json!({ "message_id": "m1", "content": "hi" })]
    );
}

/// Taking back an unsent message takes back its question.
#[tokio::test]
async fn adev_1301_forgetting_an_unsent_message_withdraws_its_question() {
    let app = app_with(StubTransport::new());
    with_conversations(&app);
    let sent = say(&app, "c7", "oops").await;
    let queued = || {
        crate::outbox::journal::all(&app.store)
            .expect("reads")
            .len()
    };
    assert_eq!(queued(), 2, "the message and its question");
    call(
        &app,
        json!({ "kind": "forgetChatMessage", "messageId": sent["value"]["id"] }),
    )
    .await;
    assert_eq!(queued(), 0);
}

// ── "I run it" for Messages (ADEV-1286) ──────────────────────────────────────────────────────

/// The computer and the one state a conversation shows: working if any message is being worked
/// on, else the oldest open one's, as on web.
#[tokio::test]
async fn adev_1286_the_computers_state_is_one_line_per_conversation() {
    let open = |state: &str, agent: Option<&str>| {
        json!({ "messageId": state, "channelId": "c7", "state": state, "agentName": agent,
                "createdAt": "2026-12-27T00:00:00.000Z" })
    };
    for (requests, status) in [
        (json!([]), json!(null)),
        (
            json!([
                open("waiting", Some("Astrid")),
                open("working", Some("Claude"))
            ]),
            json!({ "state": "working", "agentName": "Claude" }),
        ),
        (
            json!([open("offline", None), open("offline", Some("Claude"))]),
            json!({ "state": "offline", "agentName": null }),
        ),
    ] {
        let computer = json!({ "online": true, "lastSeenAt": "2026-12-27T00:00:00.000Z",
                               "name": "Mac", "harness": "claude" });
        let (app, transport) = app_and_transport(StubTransport::new().push_json(
            "/api/v1/chat/computer",
            200,
            json!({ "enabled": true, "computer": computer, "requests": requests }),
        ));
        let answer = call(&app, json!({ "kind": "chatComputer", "channelId": "c7" })).await;
        assert_eq!(
            answer["value"],
            json!({ "enabled": true, "computer": computer, "status": status })
        );
        assert!(transport.requests()[0]
            .url
            .ends_with("/api/v1/chat/computer?channelId=c7"));
    }
}

/// The organization's service answers for everyone: nobody chose "I run it", and the conversation
/// still has a state to draw (ADEV-1377's `answeredBy`).
#[tokio::test]
async fn adev_1388_the_answer_says_when_the_organizations_service_answers() {
    let app = app_with(StubTransport::new().push_json(
        "/api/v1/chat/computer",
        200,
        json!({
            "enabled": false,
            "answeredBy": "service",
            "computer": { "online": false, "lastSeenAt": null, "name": null },
            "requests": [{ "messageId": "m1", "channelId": "c7", "state": "waiting",
                           "agentName": null, "createdAt": "2026-12-28T00:00:00.000Z" }],
        }),
    ));
    let answer = call(&app, json!({ "kind": "chatComputer", "channelId": "c7" })).await;
    assert_eq!(answer["value"]["answeredBy"], "service", "{answer}");
    assert_eq!(answer["value"]["enabled"], false);
    assert_eq!(answer["value"]["status"]["state"], "waiting");
}

/// The agent the computer answers with reaches the shell, so the "Which agent" picker can start
/// on it. Null until a computer has said one, and on a server from before the field.
#[tokio::test]
async fn adev_1762_the_answer_names_the_agent_the_computer_answers_with() {
    for (computer, harness) in [
        (
            json!({ "online": true, "lastSeenAt": "2027-01-02T00:00:00.000Z", "name": "Mac",
                    "harness": "codex" }),
            json!("codex"),
        ),
        (
            json!({ "online": false, "lastSeenAt": null, "name": null, "harness": null }),
            json!(null),
        ),
        (
            json!({ "online": true, "lastSeenAt": "2027-01-02T00:00:00.000Z", "name": "Mac" }),
            json!(null),
        ),
    ] {
        let app = app_with(StubTransport::new().push_json(
            "/api/v1/chat/computer",
            200,
            json!({ "enabled": true, "computer": computer, "requests": [] }),
        ));
        let answer = call(&app, json!({ "kind": "chatComputer" })).await;
        assert_eq!(answer["ok"], true, "{answer}");
        assert_eq!(
            answer["value"]["computer"].get("harness"),
            Some(&harness),
            "{answer}"
        );
    }
}

/// A server from before the choice has no such route, which is nobody's computer rather than an
/// error on screen.
#[tokio::test]
async fn adev_1286_a_server_without_the_choice_has_no_computer() {
    let app = app_with(StubTransport::new().push_json(
        "/api/v1/chat/computer",
        404,
        json!({ "error": "Not found" }),
    ));
    let answer = call(&app, json!({ "kind": "chatComputer" })).await;
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(answer["value"]["enabled"], false);
    assert_eq!(answer["value"]["status"], json!(null));
}

/// Shells draw "Astrid is working…" when the message is sent. The delivery says when she is not
/// the one answering, so it does not stand there until it times out.
#[tokio::test]
async fn adev_1286_a_delivery_says_when_astrid_is_not_the_one_answering() {
    for (status, answer, expected) in [
        (200, json!({ "dispatched": "astrid" }), 0),
        // A server that does not say who took it.
        (202, json!({ "accepted": true }), 0),
        (
            200,
            json!({ "dispatched": "none", "reason": "no-agent" }),
            1,
        ),
        (200, json!({ "dispatched": "own-computer" }), 1),
        (200, json!({ "dispatched": "external-agent" }), 1),
        (403, json!({ "error": "no" }), 1),
    ] {
        let (app, _) = app_and_transport(delivering("c7").push_json(
            "/astrid-response",
            status,
            answer.clone(),
        ));
        with_conversations(&app);
        let heard = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        {
            let heard = heard.clone();
            app.realtime().on_change(move |change| {
                if matches!(change, crate::realtime::Change::AgentTyping(_)) {
                    heard.lock().expect("lock").push(change.to_json());
                }
            });
        }
        say(&app, "c7", "hi").await;
        let report = app.runner.drain().await.expect("drains");
        crate::app::background::announce_delivery(&app, report.delivered);

        let heard = heard.lock().expect("lock");
        assert_eq!(heard.len(), expected, "{answer}");
        if let Some(change) = heard.first() {
            let change: serde_json::Value = serde_json::from_str(change).expect("json");
            assert_eq!(change["channelId"], "c7");
            assert_eq!(change["active"], false);
        }
    }
}

/// The stored event names the channel to read again.
#[test]
fn adev_1286_the_computers_event_names_its_channel() {
    let event = crate::realtime::parse::parse(
        "data: {\"type\":\"chat_computer_updated\",\"data\":{\"channelId\":\"c7\",\
         \"messageId\":\"m1\",\"state\":\"working\"}}\n\n",
    )
    .expect("parses");
    let store = crate::store::Store::in_memory().expect("opens");
    let change = crate::realtime::apply(&store, &event).expect("a change");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&change.to_json()).expect("json"),
        json!({ "change": "chatComputer", "channelId": "c7" })
    );
}
