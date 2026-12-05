//! A project's connectors and its trade-off policy, for list settings (ADEV-590).

use super::*;

fn offline() -> Result<crate::api::HttpResponse, crate::api::TransportError> {
    Err(crate::api::TransportError::Unreachable("offline".into()))
}

fn connector(id: &str) -> serde_json::Value {
    json!({
        "id": id, "projectId": "p1", "kind": "metric", "serviceKey": "custom",
        "name": "Fund", "endpointUrl": "https://x.example", "hasCredential": true,
        "state": "ok", "lastOkAt": null, "lastError": null,
        "createdAt": "2026-12-05T10:00:00.000Z"
    })
}

fn policy_body(project: serde_json::Value) -> serde_json::Value {
    json!({
        "listId": "l1", "projectId": "p1", "list": null, "project": project,
        "effective": {
            "routing": { "assignTo": null, "agents": null },
            "autonomy": {
                "merge": "ask", "deploy": "ask",
                "migrate": { "additive": "ask", "destructive": "never" },
                "release": "never", "spend": "never", "promoteIdea": "never",
                "experimentStart": "never", "experimentStop": "never"
            },
            "escalation": { "to": "listOwner" }
        },
        "engine": "core",
        "canEdit": { "list": true, "project": true },
        "meta": { "apiVersion": "v1" }
    })
}

/// ADEV-590: the list's connectors are read and cached, and with no network the cache answers.
#[tokio::test]
async fn adev_590_connectors_are_read_and_the_cache_answers_offline() {
    let transport = StubTransport::new()
        .push_json(
            "/api/v1/projects/p1/connectors",
            200,
            json!({ "projectId": "p1", "connectors": [connector("c1")], "meta": { "apiVersion": "v1" } }),
        )
        .push("/api/v1/projects/p1/connectors", offline());
    let app = app_with(transport);

    let first = call(
        &app,
        json!({ "kind": "getProjectConnectors", "projectId": "p1" }),
    )
    .await;
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["value"]["connectors"][0]["hasCredential"], true);
    assert!(first["value"]["connectors"][0].get("credential").is_none());

    let cached = call(
        &app,
        json!({ "kind": "getProjectConnectors", "projectId": "p1" }),
    )
    .await;
    assert_eq!(cached["ok"], true, "{cached}");
    assert_eq!(cached["value"], first["value"]);
}

/// ADEV-590: connecting sends the credential once, journals nothing, and answers the new connector
/// without it. `kind` names the command, so the connector's kind travels as `sourceKind`.
#[tokio::test]
async fn adev_590_connect_sends_the_credential_once_and_journals_nothing() {
    let (app, transport) = app_and_transport(StubTransport::new().push_json(
        "/api/v1/projects/p1/connectors",
        201,
        connector("c2"),
    ));

    let made = call(
        &app,
        json!({ "kind": "connectProjectSource", "projectId": "p1", "sourceKind": "metric",
                "serviceKey": "custom", "endpointUrl": " https://x.example ", "credential": "s3cret" }),
    )
    .await;
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(made["value"]["hasCredential"], true);
    assert!(
        !made.to_string().contains("s3cret"),
        "the credential is never answered"
    );

    let sent = transport.requests();
    assert_eq!(sent[0].method.as_str(), "POST");
    let body: serde_json::Value =
        serde_json::from_slice(sent[0].body.as_deref().expect("a body")).expect("json");
    assert_eq!(
        body,
        json!({ "kind": "metric", "serviceKey": "custom",
                "endpointUrl": "https://x.example", "credential": "s3cret" })
    );
    assert!(crate::outbox::journal::all(&app.store)
        .expect("reads")
        .is_empty());
}

/// ADEV-590: removing a connector answers the project's connectors without it.
#[tokio::test]
async fn adev_590_remove_drops_the_connector_from_the_cached_list() {
    let transport = StubTransport::new()
        .push_json(
            "/api/v1/projects/p1/connectors",
            200,
            json!({ "projectId": "p1", "connectors": [connector("c1"), connector("c2")] }),
        )
        .push_json("/connectors/c2", 200, json!({ "deleted": true }));
    let app = app_with(transport);
    call(
        &app,
        json!({ "kind": "getProjectConnectors", "projectId": "p1" }),
    )
    .await;

    let left = call(
        &app,
        json!({ "kind": "removeProjectConnector", "projectId": "p1", "connectorId": "c2" }),
    )
    .await;
    assert_eq!(left["ok"], true, "{left}");
    let ids: Vec<&str> = left["value"]["connectors"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|c| c["id"].as_str())
        .collect();
    assert_eq!(ids, ["c1"]);
}

/// ADEV-590: a connector test that the service failed is an answer (`ok: false`), and a refusal
/// is a failure.
#[tokio::test]
async fn adev_590_a_failed_test_is_an_answer_and_a_refusal_is_a_failure() {
    let transport = StubTransport::new()
        .push_json(
            "/api/v1/projects/p1/connectors/c1/test",
            200,
            json!({ "ok": false, "error": "401 from the service", "reading": null,
                    "connector": connector("c1") }),
        )
        .push_json(
            "/api/v1/projects/p1/connectors/c1/test",
            403,
            json!({ "error": "An agent cannot manage a project's connectors" }),
        );
    let app = app_with(transport);

    let failed = call(
        &app,
        json!({ "kind": "testProjectConnector", "projectId": "p1", "connectorId": "c1" }),
    )
    .await;
    assert_eq!(failed["ok"], true, "{failed}");
    assert_eq!(failed["value"]["ok"], false);
    assert_eq!(failed["value"]["error"], "401 from the service");

    let refused = call(
        &app,
        json!({ "kind": "testProjectConnector", "projectId": "p1", "connectorId": "c1" }),
    )
    .await;
    assert_eq!(refused["ok"], false, "{refused}");
}

/// ADEV-590: offline, a connector write fails, and nothing is queued (a credential is never
/// journalled).
#[tokio::test]
async fn adev_590_an_offline_connector_write_fails_and_is_not_journalled() {
    let transport = StubTransport::new()
        .push("/api/v1/projects/p1/connectors/c1", offline())
        .push("/api/v1/projects/p1/orchestration-policy", offline());
    let app = app_with(transport);

    let removed = call(
        &app,
        json!({ "kind": "removeProjectConnector", "projectId": "p1", "connectorId": "c1" }),
    )
    .await;
    assert_eq!(removed["ok"], false, "{removed}");

    let saved = call(
        &app,
        json!({ "kind": "setProjectTradeoff", "projectId": "p1",
                "tradeoff": { "minConfidenceToAct": "high" } }),
    )
    .await;
    assert_eq!(saved["ok"], false, "{saved}");
    assert!(crate::outbox::journal::all(&app.store)
        .expect("reads")
        .is_empty());
}

/// ADEV-590: a list's policy is read as the server resolved it, and cached for offline.
#[tokio::test]
async fn adev_590_a_lists_policy_is_read_and_cached() {
    let transport = StubTransport::new()
        .push_json(
            "/api/v1/lists/l1/orchestration-policy",
            200,
            policy_body(json!(null)),
        )
        .push("/api/v1/lists/l1/orchestration-policy", offline());
    let app = app_with(transport);

    let first = call(
        &app,
        json!({ "kind": "getListOrchestrationPolicy", "listId": "l1" }),
    )
    .await;
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["value"]["engine"], "core");
    assert_eq!(first["value"]["canEdit"]["project"], true);
    assert!(first["value"]["effective"].get("tradeoff").is_none());

    let cached = call(
        &app,
        json!({ "kind": "getListOrchestrationPolicy", "listId": "l1" }),
    )
    .await;
    assert_eq!(cached["ok"], true, "{cached}");
    assert_eq!(cached["value"], first["value"]);
}

/// ADEV-590: saving the trade-off reads the project's override, changes only `tradeoff`, and PUTs
/// the whole back, so the autonomy settings another section wrote survive.
#[tokio::test]
async fn adev_590_saving_the_tradeoff_keeps_the_projects_other_policy_keys() {
    let stored = json!({ "autonomy": { "merge": "ask" } });
    let echo = json!({
        "projectId": "p1",
        "project": { "autonomy": { "merge": "ask" }, "tradeoff": { "minConfidenceToAct": "high" } },
        "effective": policy_body(json!(null))["effective"].clone(),
        "engine": "core", "canEdit": true
    });
    let transport = StubTransport::new()
        .push_json(
            "/api/v1/projects/p1/orchestration-policy",
            200,
            json!({ "projectId": "p1", "project": stored, "effective": echo["effective"].clone(),
                    "engine": "core", "canEdit": true }),
        )
        .push_json("/api/v1/projects/p1/orchestration-policy", 200, echo);
    let (app, sent) = app_and_transport(transport);

    let saved = call(
        &app,
        json!({ "kind": "setProjectTradeoff", "projectId": "p1",
                "tradeoff": { "minConfidenceToAct": "high" } }),
    )
    .await;
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(
        saved["value"]["project"]["tradeoff"]["minConfidenceToAct"],
        "high"
    );

    let put = sent
        .requests()
        .into_iter()
        .find(|request| request.method.as_str() == "PUT")
        .expect("a PUT was sent");
    let body: serde_json::Value =
        serde_json::from_slice(put.body.as_deref().expect("a body")).expect("json");
    assert_eq!(
        body,
        json!({ "policy": { "autonomy": { "merge": "ask" },
                            "tradeoff": { "minConfidenceToAct": "high" } } })
    );
}

/// ADEV-590: a refused save (an agent, a threshold the rules do not know) is a plain failure.
#[tokio::test]
async fn adev_590_a_refused_tradeoff_save_is_a_plain_failure() {
    let transport = StubTransport::new()
        .push_json(
            "/api/v1/projects/p1/orchestration-policy",
            200,
            json!({ "projectId": "p1", "project": null,
                    "effective": policy_body(json!(null))["effective"].clone(),
                    "engine": "core", "canEdit": true }),
        )
        .push_json(
            "/api/v1/projects/p1/orchestration-policy",
            400,
            json!({ "error": "Invalid orchestration policy" }),
        );
    let app = app_with(transport);
    let answer = call(
        &app,
        json!({ "kind": "setProjectTradeoff", "projectId": "p1", "tradeoff": {} }),
    )
    .await;
    assert_eq!(answer["ok"], false, "{answer}");
}

fn put_body(transport: &StubTransport) -> serde_json::Value {
    let put = transport
        .requests()
        .into_iter()
        .find(|request| request.method.as_str() == "PUT")
        .expect("a PUT was sent");
    serde_json::from_slice(put.body.as_deref().expect("a body")).expect("json")
}

/// ADEV-593: a list's override is written through `PUT /lists/{id}/orchestration-policy`, a preset
/// is written over the nine autonomy values, the answer names the preset the effective values
/// match, and the cache takes the saved view.
#[tokio::test]
async fn adev_593_a_list_override_is_saved_with_a_preset_and_cached() {
    let own = json!({
        "routing": { "assignTo": null, "agents": null },
        "autonomy": {
            "merge": "allowed", "deploy": "allowed",
            "migrate": { "additive": "allowed", "destructive": "never" },
            "release": "allowed", "spend": "never", "promoteIdea": "allowed",
            "experimentStart": "allowed", "experimentStop": "allowed"
        },
        "escalation": { "to": "taskCreator" }
    });
    let mut echo = policy_body(json!(null));
    echo["effective"] = own;
    echo["list"] = json!({ "escalation": { "to": "taskCreator" } });
    let (app, sent) = app_and_transport(StubTransport::new().push_json(
        "/api/v1/lists/l1/orchestration-policy",
        200,
        echo,
    ));

    let saved = call(
        &app,
        json!({ "kind": "setListOrchestrationPolicy", "listId": "l1",
                "policy": { "escalation": { "to": "taskCreator" } }, "preset": "own" }),
    )
    .await;
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(saved["value"]["preset"], "own");

    let body = put_body(&sent);
    assert_eq!(body["policy"]["escalation"], json!({ "to": "taskCreator" }));
    assert_eq!(body["policy"]["autonomy"]["merge"], "allowed");
    assert_eq!(
        body["policy"]["autonomy"]["migrate"],
        json!({ "additive": "allowed", "destructive": "never" })
    );
    assert_eq!(body["policy"]["autonomy"]["spend"], "never");

    assert_eq!(
        app.context
            .orchestration_policy()
            .cached_list("l1")
            .expect("cached")
            .preset,
        astrid_rules::orchestration::AutonomyPresetChoice::Own
    );
}

/// ADEV-593: no policy clears the list's override (`null`), and effective values matching no
/// preset read as `custom`, decided by the core.
#[tokio::test]
async fn adev_593_clearing_a_list_override_sends_null_and_custom_is_derived() {
    let mut echo = policy_body(json!(null));
    echo["effective"]["autonomy"]["merge"] = json!("allowed");
    let (app, sent) = app_and_transport(StubTransport::new().push_json(
        "/api/v1/lists/l1/orchestration-policy",
        200,
        echo,
    ));
    let cleared = call(
        &app,
        json!({ "kind": "setListOrchestrationPolicy", "listId": "l1" }),
    )
    .await;
    assert_eq!(cleared["ok"], true, "{cleared}");
    assert_eq!(cleared["value"]["preset"], "custom");
    assert_eq!(put_body(&sent), json!({ "policy": null }));
}

/// ADEV-593: the project's layer is written whole through the project route; offline it fails and
/// nothing is journalled.
#[tokio::test]
async fn adev_593_a_project_override_is_saved_and_offline_fails_unjournalled() {
    let transport = StubTransport::new()
        .push_json(
            "/api/v1/projects/p1/orchestration-policy",
            200,
            json!({ "projectId": "p1", "project": { "autonomy": { "merge": "ask" } },
                    "effective": policy_body(json!(null))["effective"].clone(),
                    "engine": "core", "canEdit": true }),
        )
        .push("/api/v1/projects/p1/orchestration-policy", offline());
    let (app, sent) = app_and_transport(transport);

    let saved = call(
        &app,
        json!({ "kind": "setProjectOrchestrationPolicy", "projectId": "p1",
                "policy": { "autonomy": { "merge": "ask" } } }),
    )
    .await;
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(saved["value"]["preset"], "custom");
    assert_eq!(
        put_body(&sent),
        json!({ "policy": { "autonomy": { "merge": "ask" } } })
    );

    let failed = call(
        &app,
        json!({ "kind": "setProjectOrchestrationPolicy", "projectId": "p1", "preset": "ask" }),
    )
    .await;
    assert_eq!(failed["ok"], false, "{failed}");
    assert!(crate::outbox::journal::all(&app.store)
        .expect("reads")
        .is_empty());
}
