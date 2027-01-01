//! A project's people through the door (ADEV-1579). The rules themselves are held by
//! `contracts/fixtures/project-people.json`; these hold what is sent, cached and joined.

use super::*;

const MEMBERS: &str = "/api/v1/projects/p1/members";

fn person(id: &str) -> serde_json::Value {
    json!({ "id": id, "name": format!("{id} Name"), "email": format!("{id}@example.com") })
}

fn project(my_role: &str) -> serde_json::Value {
    let owner = if my_role == "owner" { "me" } else { "boss" };
    let mut members = vec![json!({ "userId": "pam", "role": "member", "user": person("pam") })];
    if my_role != "owner" {
        members.push(json!({ "userId": "me", "role": my_role, "user": person("me") }));
    }
    json!({ "id": "p1", "name": "Alpha", "ownerId": owner, "owner": person(owner), "members": members })
}

/// `me` in project `p1` as `my_role`, with three lists in it: `web` is Lou's, who gave Pam and
/// Gus seats; `app` is the boss's; `mine` is `me`'s own.
fn app_as(my_role: &str, transport: StubTransport) -> (App, std::sync::Arc<StubTransport>) {
    let (app, transport) = app_and_transport(transport);
    app.store
        .set_metadata("account.current-user", r#"{"id":"me","name":"Jon"}"#)
        .expect("signs in");
    for list in [
        json!({ "id": "web", "name": "Web", "ownerId": "lou", "owner": person("lou"), "projectId": "p1",
                "listMembers": [
                    { "userId": "pam", "role": "admin", "user": person("pam") },
                    { "userId": "gus", "role": "member", "user": person("gus") },
                ] }),
        json!({ "id": "app", "name": "App", "ownerId": "boss", "projectId": "p1" }),
        json!({ "id": "mine", "name": "Mine", "ownerId": "me", "projectId": "p1" }),
        json!({ "id": "col", "name": "Ready", "ownerId": "boss", "projectId": "p1",
                "listType": "status", "statusRole": "ready" }),
    ] {
        app.store
            .upsert_list(&serde_json::from_value(list).expect("a list"))
            .expect("stores");
    }
    if my_role != "none" {
        app.store
            .upsert_projects(&[serde_json::from_value(project(my_role)).expect("a project")])
            .expect("stores");
    }
    (app, transport)
}

fn ids(rows: &serde_json::Value) -> Vec<&str> {
    rows.as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            row["userId"]
                .as_str()
                .or(row["id"].as_str())
                .expect("an id")
        })
        .collect()
}

fn offline() -> Result<crate::api::HttpResponse, crate::api::TransportError> {
    Err(crate::api::TransportError::Unreachable("offline".into()))
}

/// The projects read. Scripted as a fallback, because its path is a prefix of the members' one.
fn projects_answer(projects: serde_json::Value) -> crate::api::HttpResponse {
    crate::api::HttpResponse {
        status: 200,
        headers: vec![("content-type".into(), "application/json".into())],
        body: json!({ "projects": projects }).to_string().into_bytes(),
    }
}

fn sent(transport: &StubTransport, method: &str) -> (String, serde_json::Value) {
    let request = transport
        .requests()
        .into_iter()
        .find(|request| request.method.as_str() == method)
        .unwrap_or_else(|| panic!("no {method} was sent"));
    let body = request
        .body
        .as_deref()
        .and_then(|body| serde_json::from_slice(body).ok())
        .unwrap_or_default();
    (request.url, body)
}

/// Offline, the people the projects read carried are the answer, with what the reader may do.
#[tokio::test]
async fn a_projects_people_draw_from_the_cache_adev_1579() {
    let (app, _) = app_as("admin", StubTransport::new());
    let answer = call(&app, json!({ "kind": "projectMembers", "projectId": "p1" })).await;
    let value = &answer["value"];
    assert_eq!(ids(&value["members"]), ["boss", "me", "pam"], "{answer}");
    assert_eq!(value["role"], "admin");
    assert_eq!(value["canAdd"], true);
    assert_eq!(value["canLeave"], true);
    let pam = &value["members"][2];
    assert_eq!(pam["user"]["email"], "pam@example.com");
    assert_eq!(pam["initials"], "PN");
    assert_eq!(pam["roleChoices"], json!(["member", "admin"]));
    assert_eq!(pam["canRemove"], true);
    assert_eq!(value["members"][0]["canRemove"], false);
}

/// Somebody outside the project is told what they are told of one that does not exist.
#[tokio::test]
async fn a_stranger_and_a_missing_project_answer_alike_adev_1579() {
    let (app, _) = app_as("none", StubTransport::new());
    let missing = call(&app, json!({ "kind": "projectMembers", "projectId": "p1" })).await;
    assert_eq!(missing["error"]["kind"], "notFound", "{missing}");
    app.store
        .upsert_projects(&[serde_json::from_value(
            json!({ "id": "p1", "name": "Alpha", "ownerId": "boss" }),
        )
        .expect("a project")])
        .expect("stores");
    let hidden = call(&app, json!({ "kind": "projectMembers", "projectId": "p1" })).await;
    assert_eq!(hidden["error"], missing["error"]);
}

/// Adding sends one request, then reads the people and the projects back.
#[tokio::test]
async fn inviting_somebody_answers_the_new_people_and_their_invitation_adev_1579() {
    let invitation = json!({ "id": "i1", "email": "new@example.com", "role": "member" });
    let transport = StubTransport::new()
        .push_json(MEMBERS, 201, json!({ "invitation": invitation }))
        .push_json(
            MEMBERS,
            200,
            json!({
                "members": [
                    { "user": person("boss"), "role": "owner" },
                    { "user": person("me"), "role": "admin" },
                ],
                "invitations": [invitation], "canManage": true,
            }),
        )
        .fallback(Ok(projects_answer(json!([project("admin")]))));
    let (app, transport) = app_as("admin", transport);
    let answer = call(
        &app,
        json!({ "kind": "inviteToProject", "projectId": "p1", "email": " new@example.com ", "role": "member" }),
    )
    .await;
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(answer["value"]["invitation"]["id"], "i1");
    assert_eq!(answer["value"]["invitations"], json!([invitation]));
    assert_eq!(ids(&answer["value"]["members"]), ["boss", "me"]);
    let (url, body) = sent(&transport, "POST");
    assert!(url.ends_with(MEMBERS), "{url}");
    assert_eq!(
        body,
        json!({ "email": "new@example.com", "role": "member" })
    );

    let nobody = call(
        &app,
        json!({ "kind": "inviteToProject", "projectId": "p1", "email": " ", "role": "member" }),
    )
    .await;
    assert_eq!(nobody["error"]["kind"], "badRequest", "{nobody}");
}

/// A change to a project's people is never shown before the server agrees, and never queued: a
/// removal that looked done would leave somebody reading every list.
#[tokio::test]
async fn a_change_offline_or_refused_changes_nothing_adev_1579() {
    let transport = StubTransport::new()
        .push(&format!("{MEMBERS}/pam"), offline())
        .push_json(
            &format!("{MEMBERS}/pam"),
            403,
            json!({ "error": "not allowed", "code": "PROJECT_MEMBERS_FORBIDDEN" }),
        );
    let (app, _) = app_as("admin", transport);
    let remove = json!({ "kind": "removeProjectMember", "projectId": "p1", "userId": "pam" });
    let failed = call(&app, remove.clone()).await;
    assert_eq!(failed["error"]["kind"], "offline", "{failed}");
    let refused = call(&app, remove).await;
    assert_eq!(refused["error"]["code"], "PROJECT_MEMBERS_FORBIDDEN");
    assert!(crate::outbox::journal::all(&app.store)
        .expect("reads")
        .is_empty());
    let people = call(&app, json!({ "kind": "projectMembers", "projectId": "p1" })).await;
    assert_eq!(ids(&people["value"]["members"]), ["boss", "me", "pam"]);
}

/// The change happened even when the read after it fails, so it is laid over the cached people.
#[tokio::test]
async fn a_change_shows_when_the_read_after_it_fails_adev_1579() {
    let transport = StubTransport::new()
        .push_json(&format!("{MEMBERS}/pam"), 200, json!({ "ok": true }))
        .push_json(
            &format!("{MEMBERS}/pam"),
            200,
            json!({ "stillOnLists": [{ "id": "web", "name": "Web" }] }),
        )
        .fallback(offline());
    let (app, transport) = app_as("admin", transport);
    let raised = call(
        &app,
        json!({ "kind": "setProjectMemberRole", "projectId": "p1", "userId": "pam", "role": "admin" }),
    )
    .await;
    assert_eq!(raised["value"]["members"][2]["role"], "admin", "{raised}");
    assert_eq!(sent(&transport, "PATCH").1, json!({ "role": "admin" }));

    let removed = call(
        &app,
        json!({ "kind": "removeProjectMember", "projectId": "p1", "userId": "pam", "alsoFromLists": true }),
    )
    .await;
    assert_eq!(ids(&removed["value"]["members"]), ["boss", "me"]);
    assert_eq!(removed["value"]["stillOnLists"][0]["id"], "web");
    assert!(sent(&transport, "DELETE")
        .0
        .ends_with("/members/pam?alsoFromLists=true"));
}

#[tokio::test]
async fn an_invitations_role_changes_and_it_can_be_cancelled_adev_1579() {
    let invitation = |role: &str| json!({ "id": "i1", "email": "new@example.com", "role": role });
    let transport = StubTransport::new()
        .push_json(
            MEMBERS,
            200,
            json!({ "members": [{ "user": person("me"), "role": "owner" }], "invitations": [invitation("member")] }),
        )
        .push_json("/api/v1/projects/p1/invitations/i1", 200, json!({}))
        .push_json("/api/v1/projects/p1/invitations/i1", 200, json!({}))
        .fallback(offline());
    let (app, _) = app_as("owner", transport);
    let read = call(
        &app,
        json!({ "kind": "refreshProjectMembers", "projectId": "p1" }),
    )
    .await;
    assert_eq!(read["value"]["invitations"], json!([invitation("member")]));
    let raised = call(
        &app,
        json!({ "kind": "setProjectInvitationRole", "projectId": "p1", "invitationId": "i1", "role": "admin" }),
    )
    .await;
    assert_eq!(raised["value"]["invitations"], json!([invitation("admin")]));
    let cancelled = call(
        &app,
        json!({ "kind": "cancelProjectInvitation", "projectId": "p1", "invitationId": "i1" }),
    )
    .await;
    assert_eq!(cancelled["value"]["invitations"], json!([]));
}

/// Leaving takes the project and the lists that came only with it; the reader's own list stays.
#[tokio::test]
async fn leaving_a_project_takes_the_lists_that_came_with_it_adev_1579() {
    let left = json!({ "stillOnLists": [{ "id": "mine", "name": "Mine" }] });
    let (app, _) = app_as(
        "member",
        StubTransport::new().push_json("/api/v1/projects/p1/leave", 200, left.clone()),
    );
    let answer = call(&app, json!({ "kind": "leaveProject", "projectId": "p1" })).await;
    assert_eq!(answer["value"], left, "{answer}");
    let has = |id: &str| app.store.list(id).expect("reads").is_some();
    assert!(!has("web") && !has("app"));
    assert!(has("mine"));
    let gone = call(&app, json!({ "kind": "projectMembers", "projectId": "p1" })).await;
    assert_eq!(gone["error"]["kind"], "notFound");
}

/// An answer that does not say which lists stay removes none: the next sync does.
#[tokio::test]
async fn leaving_with_no_word_on_the_lists_drops_none_adev_1579() {
    let (app, _) = app_as(
        "member",
        StubTransport::new().push_json("/api/v1/projects/p1/leave", 200, json!({ "ok": true })),
    );
    call(&app, json!({ "kind": "leaveProject", "projectId": "p1" })).await;
    assert!(app.store.list("web").expect("reads").is_some());
}

/// The Membership tab's two groups, each person once, and a project admin who manages the list
/// with no seat on it.
#[tokio::test]
async fn a_lists_roster_has_the_projects_people_and_its_own_adev_1579() {
    let (app, _) = app_as("admin", StubTransport::new());
    let answer = call(&app, json!({ "kind": "listMembers", "listId": "web" })).await;
    let value = &answer["value"];
    let roster = &value["roster"];
    assert_eq!(roster["projectName"], "Alpha", "{answer}");
    assert_eq!(ids(&roster["fromProject"]), ["boss", "me", "pam"]);
    assert_eq!(ids(&roster["onlyOnList"]), ["lou", "gus"]);
    assert_eq!(roster["fromProject"][2]["adminOnList"], true);
    assert_eq!(roster["onlyOnList"][0]["user"]["name"], "lou Name");
    assert_eq!(roster["leave"], "project");
    assert_eq!(value["canManageMembers"], true);
    // The settings too, as the server's own route answers (row A6, ADEV-1625).
    assert_eq!(value["canManageList"], true);
    assert_eq!(value["canDeleteList"], false);
    assert_eq!(value["canLeave"], false);
    // The list's own seats, as before.
    assert_eq!(ids(&value["members"]), ["pam", "gus"]);
}

/// Row A6 of web's `PROJECT_MEMBERSHIP.md`: a project's owner and admins change the settings of
/// every list in it, with no seat on the list, and its default view is one of those settings.
/// Deleting the list and moving it out of the project stay with the list's own seats (A8, M6).
#[tokio::test]
async fn a_projects_owner_and_admins_change_a_lists_settings_adev_1625() {
    for (my_role, may) in [
        ("owner", true),
        ("admin", true),
        ("member", false),
        ("none", false),
    ] {
        let (app, _) = app_as(my_role, StubTransport::new());
        let answer = call(&app, json!({ "kind": "listMembers", "listId": "web" })).await;
        assert_eq!(answer["value"]["canManageList"], may, "{my_role}: {answer}");
        assert_eq!(answer["value"]["canDeleteList"], false, "{my_role}");

        // Asked before the default view is set, which queues a change to the list.
        let moved = call(
            &app,
            json!({ "kind": "setListProject", "listId": "web", "projectId": null }),
        )
        .await;
        assert_eq!(
            moved["error"]["code"], "LIST_PROJECT_MOVE_FORBIDDEN",
            "{my_role}: {moved}"
        );

        let sheet = call(&app, json!({ "kind": "filterOptions", "listId": "web" })).await;
        assert_eq!(
            sheet["value"]["canSetDefaultView"], may,
            "{my_role}: {sheet}"
        );
        let set = call(
            &app,
            json!({ "kind": "setListDefaultView", "listId": "web" }),
        )
        .await;
        assert_eq!(set["ok"], may, "{my_role}: {set}");
    }
}

/// A guest on one list cannot see the project, so its people come with the list's member read, and
/// without their addresses.
#[tokio::test]
async fn a_guest_sees_the_projects_people_without_their_addresses_adev_1579() {
    let transport = StubTransport::new().push_json(
        "/api/v1/lists/web/members",
        200,
        json!({
            "members": [{ "id": "me", "name": "Jon", "email": "me@example.com", "role": "member" }],
            "projectMembers": [
                { "user": person("boss"), "projectRole": "owner", "role": "admin" },
                { "user": { "id": "nameless", "email": "nameless@example.com" }, "projectRole": "member", "role": "member" },
            ],
            "user_role": "member",
        }),
    );
    let (app, _) = app_as("none", transport);
    let answer = call(
        &app,
        json!({ "kind": "refreshListMembers", "listId": "web" }),
    )
    .await;
    let roster = &answer["value"]["roster"];
    assert_eq!(
        ids(&roster["fromProject"]),
        ["boss", "nameless"],
        "{answer}"
    );
    assert_eq!(ids(&roster["onlyOnList"]), ["lou", "me"]);
    assert_eq!(roster["projectName"], serde_json::Value::Null);
    assert_eq!(roster["leave"], "list");
    assert!(
        !roster["fromProject"].to_string().contains("@example.com"),
        "an address reached a guest: {roster}"
    );
    assert_eq!(roster["onlyOnList"][0]["user"]["email"], "lou@example.com");
    // It is still there with no network, and gone once the list is in another project.
    let cached = call(&app, json!({ "kind": "listMembers", "listId": "web" })).await;
    assert_eq!(&cached["value"]["roster"], roster);
    let mut list = app.store.list("web").expect("reads").expect("cached");
    list.project_id = Some("p2".into());
    app.store.upsert_list(&list).expect("stores");
    let moved = call(&app, json!({ "kind": "listMembers", "listId": "web" })).await;
    assert_eq!(moved["value"]["roster"]["fromProject"], json!([]));
}

/// The list's member read names the project for a guest, who cannot read the project itself, so the
/// group is headed with its name (web ADEV-1582).
#[tokio::test]
async fn a_guests_roster_names_the_project_adev_1637() {
    let transport = StubTransport::new().push_json(
        "/api/v1/lists/web/members",
        200,
        json!({
            "members": [{ "id": "me", "name": "Jon", "role": "member" }],
            "projectMembers": [{ "user": person("boss"), "projectRole": "owner", "role": "admin" }],
            "project": { "id": "p1", "name": "Alpha", "kind": "ordinary" },
        }),
    );
    let (app, _) = app_as("none", transport);
    let fetched = call(
        &app,
        json!({ "kind": "refreshListMembers", "listId": "web" }),
    )
    .await;
    assert_eq!(
        fetched["value"]["roster"]["projectName"], "Alpha",
        "{fetched}"
    );
    let ask = json!({ "kind": "listMembers", "listId": "web" });
    let cached = call(&app, ask.clone()).await;
    assert_eq!(cached["value"]["roster"]["projectName"], "Alpha");
    // Not once the list is in another project.
    let mut list = app.store.list("web").expect("reads").expect("cached");
    list.project_id = Some("p2".into());
    app.store.upsert_list(&list).expect("stores");
    let moved = call(&app, ask).await;
    assert_eq!(
        moved["value"]["roster"]["projectName"],
        serde_json::Value::Null
    );
}

/// One frame of the live stream, taken the way `realtime::stream::run` takes it.
async fn receive(app: &App, kind: &str, data: serde_json::Value) -> Vec<crate::realtime::Change> {
    let frame = format!("data: {}\n\n", json!({ "type": kind, "data": data }));
    let event = crate::realtime::parse::parse(&frame).expect("parses");
    crate::realtime::resolve::resolve(&app.client, event)
        .await
        .iter()
        .filter_map(|event| app.realtime().apply_event(event))
        .collect()
}

fn synced(list_ids: &[&str]) -> Vec<crate::realtime::Change> {
    vec![crate::realtime::Change::Synced {
        task_ids: Vec::new(),
        list_ids: list_ids.iter().map(|id| id.to_string()).collect(),
    }]
}

/// Somebody in the project hears that its people changed: both the project's screen and the roster
/// of every list in it draw the new people from the cache, with no sync pass.
#[tokio::test]
async fn a_live_change_to_a_projects_people_is_shown_at_once_adev_1637() {
    for kind in [
        "project_member_added",
        "project_member_updated",
        "project_member_removed",
    ] {
        let mut now = project("admin");
        now["members"] = json!([
            { "userId": "me", "role": "admin", "user": person("me") },
            { "userId": "zoe", "role": "admin", "user": person("zoe") },
        ]);
        let invitation = json!({ "id": "i1", "email": "new@example.com", "role": "member" });
        let transport = StubTransport::new()
            .push_json(
                MEMBERS,
                200,
                json!({
                    "members": [
                        { "user": person("boss"), "role": "owner" },
                        { "user": person("me"), "role": "admin" },
                        { "user": person("zoe"), "role": "admin" },
                    ],
                    "invitations": [invitation],
                }),
            )
            .fallback(Ok(projects_answer(json!([now]))));
        let (app, _) = app_as("admin", transport);
        let heard = receive(
            &app,
            kind,
            json!({ "projectId": "p1", "listIds": ["web", "app"], "userId": "zoe", "role": "admin" }),
        )
        .await;
        assert_eq!(heard, synced(&["web", "app"]), "{kind}");

        let people = call(&app, json!({ "kind": "projectMembers", "projectId": "p1" })).await;
        assert_eq!(ids(&people["value"]["members"]), ["boss", "me", "zoe"]);
        assert_eq!(people["value"]["invitations"], json!([invitation]));
        let list = call(&app, json!({ "kind": "listMembers", "listId": "app" })).await;
        assert_eq!(
            ids(&list["value"]["roster"]["fromProject"]),
            ["boss", "me", "zoe"]
        );
    }
}

/// The people read can fail after the projects one worked. The projects carry the people too, so an
/// older copy of them is not what the screen goes on showing.
#[tokio::test]
async fn a_live_change_is_shown_when_only_the_projects_read_works_adev_1637() {
    let mut now = project("admin");
    now["members"] = json!([{ "userId": "me", "role": "admin", "user": person("me") }]);
    let before = json!({ "members": [
        { "user": person("boss"), "role": "owner" },
        { "user": person("me"), "role": "admin" },
        { "user": person("pam"), "role": "member" },
    ] });
    let transport = StubTransport::new()
        .push_json(MEMBERS, 200, before)
        .push(MEMBERS, offline())
        .fallback(Ok(projects_answer(json!([now]))));
    let (app, _) = app_as("admin", transport);
    call(
        &app,
        json!({ "kind": "refreshProjectMembers", "projectId": "p1" }),
    )
    .await;
    receive(
        &app,
        "project_member_removed",
        json!({ "projectId": "p1", "listIds": ["web"], "userId": "pam", "role": null }),
    )
    .await;
    let people = call(&app, json!({ "kind": "projectMembers", "projectId": "p1" })).await;
    assert_eq!(ids(&people["value"]["members"]), ["boss", "me"], "{people}");
}

/// Taken out of the project: it goes from this device. The lists go with their own events. Offline,
/// nothing is guessed.
#[tokio::test]
async fn being_taken_out_of_a_project_live_removes_it_adev_1637() {
    let gone = json!({ "projectId": "p1", "listIds": [], "userId": "me", "role": null });
    let (app, transport) = app_as(
        "member",
        StubTransport::new().fallback(Ok(projects_answer(json!([])))),
    );
    let heard = receive(&app, "project_member_removed", gone.clone()).await;
    assert_eq!(heard, synced(&[]));
    assert!(app.store.projects().expect("reads").is_empty());
    assert_eq!(
        transport.requests().len(),
        1,
        "its people are not asked for"
    );

    let (app, _) = app_as("member", StubTransport::new().fallback(offline()));
    assert_eq!(receive(&app, "project_member_removed", gone).await, []);
    assert_eq!(app.store.projects().expect("reads").len(), 1);
}

/// A guest on one list is told about that list alone, and reads its roster again: they cannot read
/// the project.
#[tokio::test]
async fn a_guest_hears_that_a_projects_people_changed_adev_1637() {
    let transport = StubTransport::new().push_json(
        "/api/v1/lists/web/members",
        200,
        json!({
            "members": [{ "id": "me", "name": "Jon", "role": "member" }],
            "projectMembers": [{ "user": person("zoe"), "projectRole": "member", "role": "member" }],
            "project": { "id": "p1", "name": "Alpha", "kind": "ordinary" },
        }),
    );
    let (app, transport) = app_as("none", transport);
    let heard = receive(
        &app,
        "project_member_added",
        json!({ "projectId": "p1", "listId": "web", "userId": "zoe", "role": "member" }),
    )
    .await;
    assert_eq!(heard, [crate::realtime::Change::List("web".into())]);
    assert_eq!(transport.requests().len(), 1);
    let list = call(&app, json!({ "kind": "listMembers", "listId": "web" })).await;
    let roster = &list["value"]["roster"];
    assert_eq!(ids(&roster["fromProject"]), ["zoe"], "{list}");
    assert_eq!(roster["projectName"], "Alpha");
}

/// Moving a list, deleting the project and taking somebody out each say first what they will do.
#[tokio::test]
async fn the_previews_name_who_and_what_is_affected_adev_1579() {
    let (app, _) = app_as("admin", StubTransport::new());
    app.store
        .upsert_list(
            &serde_json::from_value(json!({ "id": "loose", "name": "Loose", "ownerId": "me" }))
                .expect("a list"),
        )
        .expect("stores");

    let joining = call(
        &app,
        json!({ "kind": "previewListMove", "listId": "loose", "projectId": "p1" }),
    )
    .await;
    assert_eq!(
        ids(&joining["value"]["gains"]),
        ["boss", "pam"],
        "{joining}"
    );
    assert_eq!(joining["value"]["gains"][0]["user"]["name"], "boss Name");
    assert_eq!(joining["value"]["loses"], json!([]));
    assert_eq!(joining["value"]["namesShown"], 3);

    let leaving = call(&app, json!({ "kind": "previewListMove", "listId": "web" })).await;
    assert_eq!(ids(&leaving["value"]["loses"]), ["boss", "me"], "{leaving}");

    let deleting = call(
        &app,
        json!({ "kind": "previewProjectDeletion", "projectId": "p1" }),
    )
    .await;
    assert_eq!(ids(&deleting["value"]["loses"]), ["boss", "pam", "me"]);

    let going = call(
        &app,
        json!({ "kind": "previewProjectDeparture", "projectId": "p1", "userId": "pam" }),
    )
    .await;
    assert_eq!(
        going["value"],
        json!({
            "loses": [{ "id": "app", "name": "App" }, { "id": "mine", "name": "Mine" }],
            "stillOnLists": [{ "id": "web", "name": "Web" }],
            "alsoRemovable": [{ "id": "web", "name": "Web" }],
            "notRemovable": [],
            "agents": [],
        })
    );
}

/// Agents in a project draw as agents, say whose they are, are offered on its lists, and are named
/// before their owner goes (ADEV-1682).
#[tokio::test]
async fn a_projects_agents_are_on_its_lists_and_leave_with_their_owner_adev_1682() {
    let (app, _) = app_as("member", StubTransport::new());
    let mut with_agents = project("member");
    with_agents["members"]
        .as_array_mut()
        .expect("members")
        .extend([
            json!({ "userId": "claude", "role": "member",
                    "user": { "id": "claude", "name": "Claude", "isAIAgent": true } }),
            json!({ "userId": "pams", "role": "member",
                    "user": { "id": "pams", "name": "Pam's Claude", "isAIAgent": true,
                              "agent": { "kind": "claude", "owner": person("pam") } } }),
            json!({ "userId": "mine-ai", "role": "member",
                    "user": { "id": "mine-ai", "name": "Jon's Claude", "isAIAgent": true,
                              "agent": { "kind": "claude", "owner": person("me"), "isMine": true } } }),
        ]);
    app.store
        .upsert_projects(&[serde_json::from_value(with_agents).expect("a project")])
        .expect("stores");

    let people = call(&app, json!({ "kind": "projectMembers", "projectId": "p1" })).await;
    let value = &people["value"];
    assert_eq!(value["canAdd"], false, "{people}");
    assert_eq!(value["canAddOwnAgent"], true);
    let row = |id: &str| {
        let rows = value["members"].as_array().expect("members");
        rows.iter().find(|row| row["userId"] == id).expect("a row")
    };
    assert!(row("pam").get("agent").is_none());
    assert_eq!(
        row("claude")["agent"],
        json!({ "ownerId": null, "isMine": false })
    );
    assert_eq!(
        row("pams")["agent"],
        json!({ "ownerId": "pam", "isMine": false })
    );
    assert_eq!(row("pams")["canRemove"], false);
    assert_eq!(
        row("mine-ai")["agent"],
        json!({ "ownerId": "me", "isMine": true })
    );
    assert_eq!(row("mine-ai")["canRemove"], true);

    let options = call(
        &app,
        json!({ "kind": "assigneeOptions", "listIds": ["app"] }),
    )
    .await;
    for agent in ["claude", "pams", "mine-ai"] {
        assert!(
            options["value"]
                .to_string()
                .contains(&format!("\"{agent}\"")),
            "{agent} is not offered: {options}"
        );
    }

    let going = call(
        &app,
        json!({ "kind": "previewProjectDeparture", "projectId": "p1", "userId": "pam" }),
    )
    .await;
    assert_eq!(ids(&going["value"]["agents"]), ["pams"], "{going}");
    assert_eq!(going["value"]["agents"][0]["user"]["name"], "Pam's Claude");
}
