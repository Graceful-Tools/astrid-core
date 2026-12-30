//! Every path this client knows, built in one place.
//!
//! Ported from `astrid-ios/Astrid App/Core/Networking/APIEndpoint.swift`.
//!
//! Ids go through [`super::path::escaped_path_component`] here rather than at the call sites,
//! which is the difference between one guard and forty. The Apple enum interpolated ids raw and
//! relied on the client's backstop; that backstop exists here too, but a path that is correct
//! before it reaches the backstop is one the backstop never has to refuse.
//!
//! ## The response envelopes
//!
//! v1 wraps: `{ "task": … }`, `{ "tasks": […], "meta": { "total": n } }`, `{ "lists": […] }`. The
//! key each route uses is named beside the path, so a caller does not have to remember which of
//! them is bare.

use super::path::escaped_path_component;

pub const TASKS: &str = "/api/v1/tasks";
pub const LISTS: &str = "/api/v1/lists";
pub const PROJECTS: &str = "/api/v1/projects";
/// Turn a list into a board in one transaction: the project is created and the list attached, so a
/// failure half way cannot leave an empty, same-named project behind (Apple, 2026-05-12).
pub const PROJECTS_FROM_LIST: &str = "/api/v1/projects/from-list";
/// A board's columns: add (POST), rename (PATCH), reorder (PUT), remove (DELETE).
///
/// **The server does not have this route yet.** The web manages statuses at `/api/statuses`,
/// which is not under `/api/v1` and which this client refuses to speak (README.md rule 4,
/// enforced by the request guard). The versioned route — this path, the same four verbs, the
/// same bodies minus the project id that is now in the path — is filed on the web board as task
/// 58994c6c, and the Windows task that needs it (e5214fba) waits on it. Nothing here changes
/// when it lands.
pub fn project_statuses(project_id: &str) -> String {
    format!("{}/statuses", project(project_id))
}
pub const CHAT_CHANNELS: &str = "/api/v1/chat/channels";
/// "I run it" for Messages: whether the person's own computer is on, and where their open messages
/// are (`GET`, with an optional `channelId`; web ADEV-1284).
pub const CHAT_COMPUTER: &str = "/api/v1/chat/computer";
pub const CAPABILITIES: &str = "/api/v1/capabilities";
/// This USER's feature flags — `project_mode`, `google_tasks`, `task_cost` — beside
/// `CAPABILITIES`, which is what the DEPLOYMENT ships. A client needs both (web task AWTD-566).
pub const FEATURES: &str = "/api/v1/features";
/// Where a new file is uploaded. Multipart: the bytes, and a JSON context saying which list it
/// belongs to, which is how the server decides who may read it afterwards.
pub const REQUEST_UPLOAD: &str = "/api/v1/secure-upload/request-upload";

// ─── External sync ────────────────────────────────────────────────────────────────────────────
//
// The server holds the tokens for both providers and proxies their APIs, so a client never sees a
// Google or GitHub credential. What differs is who drives the mirroring: a cron does it for
// GitHub, and the client does it for Google.

pub const INTEGRATIONS: &str = "/api/v1/integrations";

/// My Tasks' filters and sort, which belong to the account rather than to a list.
pub const MY_TASKS_PREFERENCES: &str = "/api/v1/users/me/my-tasks-preferences";

// ─── The agents ───────────────────────────────────────────────────────────────────────────────

pub const AGENT_MODES: &str = "/api/v1/users/me/agent-modes";
/// The agents this account can put on a list — built-ins the account may run, and its own
/// (task f44b4a0c). Answers `{ "agents": [{ "id", "name", … }] }`.
pub const AVAILABLE_AGENTS: &str = "/api/v1/users/me/available-agents";
/// Which services have a key. The server answers with that, never with the key.
pub const AI_CREDENTIALS: &str = "/api/v1/users/me/ai-credentials";
pub const AI_CREDENTIALS_TEST: &str = "/api/v1/users/me/ai-credentials/test";
/// Which service and which agent the account prefers — the agent is the one that powers
/// `@astrid` for My Tasks and private lists (task 810e1876). `PATCH` with `defaultAgentId`.
pub const AI_PREFERENCES: &str = "/api/v1/users/me/ai-preferences";
/// Where an account's own agent is told about work, and the secret that signs it.
pub const WEBHOOK_SETTINGS: &str = "/api/v1/users/me/webhook-settings";
/// The agents an account has registered of its own.
pub const CUSTOM_AGENTS: &str = "/api/v1/custom-agents/agents";
pub const CUSTOM_AGENT_REGISTER: &str = "/api/v1/custom-agents/register";

/// One registered agent.
pub fn custom_agent(id: &str) -> String {
    format!("{CUSTOM_AGENTS}/{id}")
}

// ─── API access ───────────────────────────────────────────────────────────────────────────────

/// Everything that can act as the account — OAuth clients, approved apps, Custom Agents, access
/// tokens, the webhook server — in one list (astrid-web #285). The mobile MCP token this client
/// once minted at `/api/v1/auth/mobile-mcp-token` is gone from the server; the tokens it made are
/// listed here as access tokens and revoked here, one at a time.
pub const CONNECTIONS: &str = "/api/v1/users/me/connections";

/// Mint a user-level access token (AWTD-1312). The replacement for the
/// `/api/v1/auth/mobile-mcp-token` route named above: what it makes is listed and revoked through
/// `CONNECTIONS` as an access token. Session-only, like OAuth client registration and revoke — an
/// OAuth access token is answered 403, which is the server's decision and not ours to route around.
pub const ACCESS_TOKENS: &str = "/api/v1/users/me/access-tokens";

/// Revoke one connection: the kind and the id together, since ids repeat across kinds.
pub fn connection(kind: &str, id: &str) -> String {
    format!(
        "{CONNECTIONS}/{}/{}",
        escaped_path_component(kind),
        escaped_path_component(id)
    )
}

/// Client-credentials pairs, for a machine that is not this one.
pub const OAUTH_CLIENTS: &str = "/api/v1/oauth/clients";

/// One registered pair, addressed by its public half.
pub fn oauth_client(client_id: &str) -> String {
    format!("{OAUTH_CLIENTS}/{}", escaped_path_component(client_id))
}

pub const COPILOT_STATUS: &str = "/api/v1/integrations/copilot/status";
pub const COPILOT_AUTHORIZE: &str = "/api/v1/integrations/copilot/authorize";
pub const GOOGLE_TASKLISTS: &str = "/api/v1/sync/google/tasklists";
pub const GOOGLE_TASKS: &str = "/api/v1/sync/google/tasks";
pub const GOOGLE_TASK_LINKS: &str = "/api/v1/sync/google/task-links";
pub const GITHUB_REPOSITORIES: &str = "/api/v1/github/repositories";
/// Every GitHub App installation the account can act on, suspended ones included —
/// `{ "installations": [{ "id", "accountLogin", "accountType", "repositorySelection",
/// "repoCount", "suspended" }] }`. Whether the App is installed at all is the length of that
/// list; there is no separate "connected" field, and the web card computes it the same way.
pub const GITHUB_INSTALLATIONS: &str = "/api/v1/github/installations";
/// The repositories a list can be mirrored to for Issues sync — `{ repos: [{ id: "owner/repo" }] }`.
/// Not [`GITHUB_REPOSITORIES`], which is the GitHub App's and answers numeric ids.
pub const GITHUB_SYNC_REPOS: &str = "/api/v1/sync/github/repos";

/// Where a provider's browser hand-off starts.
pub fn integration_authorize(provider: &str) -> String {
    format!(
        "/api/v1/integrations/{}/authorize",
        escaped_path_component(provider)
    )
}

/// One provider's list ↔ container links.
pub fn sync_links(provider: &str) -> String {
    format!("/api/v1/sync/{}/links", escaped_path_component(provider))
}
pub const ME: &str = "/api/v1/users/me";
pub const USER_SETTINGS: &str = "/api/v1/users/me/settings";
/// Task defaults and the task-detail layout (task c0f3db19): `GET`, and `PATCH` with the fields
/// that changed.
pub const SMART_TASKS: &str = "/api/v1/users/me/smart-tasks";
pub const USER_SEARCH: &str = "/api/v1/users/search";
/// The server's task search — permission-filtered in the query, which is what a blocker picker
/// needs (CONTRACTS D32).
pub const SEARCH: &str = "/api/v1/search";
/// The people this account has imported to suggest as collaborators (task 438494c7): `GET` lists
/// them, `DELETE` clears them all. Windows has no address book to `POST` from.
pub const CONTACTS: &str = "/api/v1/contacts";
/// Autocomplete over the imported contacts, for the add-member field (AWTD-1610): `GET` with
/// `q` (two characters at least, or the route answers 400), `limit` and `excludeListId`.
pub const CONTACTS_SEARCH: &str = "/api/v1/contacts/search";
/// The Astrid users in this account's imported contacts, mutual ones first (AWTD-1610).
pub const CONTACTS_RECOMMENDED: &str = "/api/v1/contacts/recommended";
/// The Android installs this account gets push on (web ADEV-1509): `POST {token, packageName?}`
/// registers one, `DELETE ?token=` stops it.
pub const FCM_TOKENS: &str = "/api/v1/users/me/fcm-tokens";
/// The account's passkeys (task 19fd9289, web c4ad9e68): `GET` lists them; one is renamed with
/// `PATCH` and revoked with `DELETE` at [`passkey`]. Registering one is
/// [`WEBAUTHN_REGISTER_OPTIONS`].
pub const PASSKEYS: &str = "/api/v1/users/me/passkeys";

pub fn passkey(id: &str) -> String {
    format!("{PASSKEYS}/{}", escaped_path_component(id))
}

/// Ask for a WebAuthn registration challenge (task 4c285039). With a session this adds a passkey
/// to the signed-in account; the answer is `{ options, sessionId }` and the options go straight to
/// the platform authenticator — Credential Manager on Android, Windows Hello here.
///
/// Outside `/api/v1/` because the whole WebAuthn flow is, and there is no v1 equivalent: the
/// read-only [`PASSKEYS`] route cannot issue a challenge. Both paths are in the client's
/// `LEGACY_PATH_ALLOWLIST` on purpose.
pub const WEBAUTHN_REGISTER_OPTIONS: &str = "/api/auth/webauthn/register/options";
/// Hand the signed challenge back (task 4c285039): `{ sessionId, response, name? }`. The server
/// matches `sessionId` against the session that asked, so these two calls are one ceremony.
pub const WEBAUTHN_REGISTER_VERIFY: &str = "/api/auth/webauthn/register/verify";
/// Everything this account has, as one file. `?format=json` or `?format=csv`.
pub const EXPORT: &str = "/api/v1/users/me/export";
/// Close the account for good (task 19fd9289). The body carries the typed confirmation.
pub const DELETE_ACCOUNT: &str = "/api/v1/users/me/delete";
/// Send, resend or cancel an email verification. The v1 route reads the action from the query.
pub const VERIFY_EMAIL: &str = "/api/v1/users/me/verify-email";
/// One small file, uploaded directly — a profile photo. Answers with the file's address.
pub const UPLOAD: &str = "/api/v1/upload";

/// Somebody's profile: who they are, and the three numbers under it.
pub fn user_profile(user_id: &str) -> String {
    format!("/api/v1/users/{}/profile", escaped_path_component(user_id))
}
pub const PUBLIC_LISTS: &str = "/api/v1/public/lists";

/// The envelope key each collection route answers under.
pub mod envelope {
    /// Pull the object or array out of an envelope (`{ "task": … }`), or take the body as-is when
    /// the route answered bare.
    ///
    /// Both shapes exist across v1, and have been seen on the SAME route across deployments — so
    /// asking for a key that is absent falls back to the whole body rather than reporting nothing.
    ///
    /// One function for every caller. Until 2026-11-02 there were three: `sync`, `outbox::handlers`
    /// and an inline copy in `ApiClient::send_collection`, all with this behaviour and none of them
    /// able to carry a fix for the other two.
    /// Taken by move rather than cloned (task ec54c0a5): `body` is owned already, so cloning the
    /// inner value duplicated every row of every listing — a hundred tasks, deep-copied, on each
    /// page of each sync pass. `Value::take` leaves `Null` behind in a body that is dropped on the
    /// next line.
    pub fn unwrap(mut body: serde_json::Value, key: &str) -> serde_json::Value {
        match body.get_mut(key) {
            Some(inner) => inner.take(),
            None => body,
        }
    }

    pub const TASK: &str = "task";
    pub const TASKS: &str = "tasks";
    pub const LIST: &str = "list";
    pub const LISTS: &str = "lists";
    pub const PROJECT: &str = "project";
    pub const PROJECTS: &str = "projects";
    pub const COMMENT: &str = "comment";
    pub const COMMENTS: &str = "comments";
    pub const MESSAGE: &str = "message";
    pub const MESSAGES: &str = "messages";
    pub const CHANNELS: &str = "channels";
    pub const MEMBERS: &str = "members";
    pub const USERS: &str = "users";
    /// The counts and flags beside the rows, rather than the rows themselves.
    pub const META: &str = "meta";
    /// Inside `meta`: the fields the server left out of every row on this page (`?omit=`). Absent
    /// — not empty — on a full response, and on a server that predates it. An omitted field is
    /// missing from the object rather than null, so this echo is the only thing that tells "not
    /// sent" from "has none" (AITD-499).
    pub const OMITTED: &str = "omitted";
    /// Beside `tasks` on a delta fetch (`updatedSince`): the ids the server has deleted since,
    /// which no row can carry because the row is gone. Absent on a full fetch.
    pub const DELETED_TASKS: &str = "deletedIds";
    /// The same beside `lists`. A different name, because the lists route grew it separately.
    pub const DELETED_LISTS: &str = "deletedListIds";
    /// Top level on `/api/v1/tasks` and `/api/v1/lists`: the server's clock, read BEFORE the
    /// query ran, so a write that lands while it runs is newer than this (AWTD-1470). A delta
    /// pass sends it back as `updatedSince` instead of trusting this machine's clock. Absent on a
    /// deployment that predates it.
    pub const SERVER_TIME: &str = "serverTime";
    /// Top level on a `?cursor=` page of `/api/v1/tasks` that has more rows after it; absent on
    /// the last page, and on an `offset` page. Opaque: pass it back, never parse it.
    pub const NEXT_CURSOR: &str = "nextCursor";
}

pub fn task(id: &str) -> String {
    format!("{TASKS}/{}", escaped_path_component(id))
}

pub fn task_comments(task_id: &str) -> String {
    format!("{}/comments", task(task_id))
}

/// Both directions of one task's dependencies: `GET` reads, `POST` adds one.
///
/// See `astrid-web/docs/specs/TASK_BLOCKING_DEPENDENCIES.md`. Project mode gates all of these
/// server-side, so a deployment with the feature off answers the same way for every account
/// rather than leaving the write reachable while the row is hidden.
pub fn task_blockers(task_id: &str) -> String {
    format!("{}/blockers", task(task_id))
}

/// One dependency edge, for `DELETE`.
pub fn task_blocker(task_id: &str, blocking_task_id: &str) -> String {
    format!(
        "{}/{}",
        task_blockers(task_id),
        escaped_path_component(blocking_task_id)
    )
}

/// One GitHub project field on one task, for `PUT { value }` — `null` clears (web AWTD-1209).
pub fn task_field(task_id: &str, field_id: &str) -> String {
    format!(
        "{}/fields/{}",
        task(task_id),
        escaped_path_component(field_id)
    )
}

pub fn comment(id: &str) -> String {
    format!("/api/v1/comments/{}", escaped_path_component(id))
}

pub fn list(id: &str) -> String {
    format!("{LISTS}/{}", escaped_path_component(id))
}

/// One file's bytes. The same path with `?info=true` answers with its metadata instead.
pub fn secure_file(file_id: &str) -> String {
    format!("/api/v1/secure-files/{}", escaped_path_component(file_id))
}

pub fn list_members(list_id: &str) -> String {
    format!("{}/members", list(list_id))
}

pub fn list_member(list_id: &str, user_id: &str) -> String {
    format!(
        "{}/members/{}",
        list(list_id),
        escaped_path_component(user_id)
    )
}

pub fn list_invitations(list_id: &str) -> String {
    format!("{}/invitations", list(list_id))
}

pub fn leave_list(list_id: &str) -> String {
    format!("{}/leave", list(list_id))
}

/// Who a list may be handed to (GET), and the handover itself (POST). Added to `/api/v1` by the
/// web on 2026-09-13 (tasks f4b40af3, 359ca48f); until then this client could only explain that
/// an owner cannot leave.
pub fn transfer_ownership(list_id: &str) -> String {
    format!("{}/transfer-ownership", list(list_id))
}

pub fn copy_list(list_id: &str) -> String {
    format!("{}/copy", list(list_id))
}

/// Where a hand-arranged order is saved (task 7883f710). `POST { order: [taskId] }`; the answer
/// carries the list and, beside it, the `order` the server kept — which is not necessarily the
/// one sent, and is the one to store.
pub fn manual_order(list_id: &str) -> String {
    format!("{}/manual-order", list(list_id))
}

/// What a list has been doing lately (web AWTD-1329): new and completed per day, the median time
/// to complete, the median stay in each board lane, and who did the work. Takes `days` (7, 30 or
/// 90) and `tz` (an IANA zone); computed on the server, because the history it reads lives only
/// there.
pub fn list_insights(list_id: &str) -> String {
    format!("{}/insights", list(list_id))
}

pub fn project(id: &str) -> String {
    format!("{PROJECTS}/{}", escaped_path_component(id))
}

/// The people in a project (web ADEV-1580): `GET` answers `{ members: [{ user, role }],
/// invitations, canManage }`, `POST { userId | email, role }` adds an account or invites an address.
pub fn project_members(project_id: &str) -> String {
    format!("{}/members", project(project_id))
}

/// One person in a project: `PATCH { role }`, and `DELETE`, which takes `?alsoFromLists=true` and
/// answers `stillOnLists`.
pub fn project_member(project_id: &str, user_id: &str) -> String {
    format!(
        "{}/{}",
        project_members(project_id),
        escaped_path_component(user_id)
    )
}

pub fn leave_project(project_id: &str) -> String {
    format!("{}/leave", project(project_id))
}

/// One invitation to a project, not yet accepted: `PATCH { role }`, or `DELETE` to cancel it.
pub fn project_invitation(project_id: &str, invitation_id: &str) -> String {
    format!(
        "{}/invitations/{}",
        project(project_id),
        escaped_path_component(invitation_id)
    )
}

/// Which lists this person's multi-list board for a project shows as rows: `GET` answers
/// `{ listIds: string[] | null }` (null = nothing saved), `PUT { listIds }` saves them (web
/// AWTD-1660, AWTD-1676).
pub fn project_board_rows(project_id: &str) -> String {
    format!("{}/board-rows", project(project_id))
}

/// A GitHub project's field schema, once per project (web AWTD-1208). `404` on a deployment
/// without the `githubProjects` capability, and for a board the caller cannot see.
pub fn project_fields(project_id: &str) -> String {
    format!("{}/fields", project(project_id))
}

/// A project's goals and guardrails: `GET`, and `PUT { goals, guardrails }` for an owner or admin
/// (web ADEV-179).
pub fn project_goals(project_id: &str) -> String {
    format!("{}/goals", project(project_id))
}

/// A project's connectors to outside services: `GET`, and `POST { kind, serviceKey, … }` for an
/// owner or admin, never an agent (web ADEV-277; ADEV-590).
pub fn project_connectors(project_id: &str) -> String {
    format!("{}/connectors", project(project_id))
}

/// One connector: `DELETE` removes it (ADEV-590).
pub fn project_connector(project_id: &str, connector_id: &str) -> String {
    format!(
        "{}/{}",
        project_connectors(project_id),
        escaped_path_component(connector_id)
    )
}

/// `POST { metricKey? }`: call the connector's service once and record how it went (ADEV-590).
pub fn project_connector_test(project_id: &str, connector_id: &str) -> String {
    format!("{}/test", project_connector(project_id, connector_id))
}

/// A project's orchestration policy: `GET`, and `PUT { policy }` for an owner or admin, never an
/// agent (web AWTD-1693; ADEV-590).
pub fn project_orchestration_policy(project_id: &str) -> String {
    format!("{}/orchestration-policy", project(project_id))
}

/// A list's effective orchestration policy and the layers under it (read; web AWTD-1693).
pub fn list_orchestration_policy(list_id: &str) -> String {
    format!("{}/orchestration-policy", list(list_id))
}

/// The goals of the project a list is in (read-only; web ADEV-179).
pub fn list_goals(list_id: &str) -> String {
    format!("{}/goals", list(list_id))
}

/// A list's own goal links: `GET`, and `PUT { goalIds }` / `DELETE { goalId }` for a list admin
/// (web ADEV-271; ADEV-328).
pub fn list_goal_links(list_id: &str) -> String {
    format!("{}/goal-links", list(list_id))
}

/// A task's goal links, its own and its lists' (`GET`), and `PUT { goalIds, projectId? }` /
/// `DELETE { goalId, projectId? }` for its own (web ADEV-271; ADEV-328).
pub fn task_goals(task_id: &str) -> String {
    format!("{}/goals", task(task_id))
}

/// A task's estimates, latest and history (`GET`; web ADEV-278).
pub fn task_estimates(task_id: &str) -> String {
    format!("{}/estimates", task(task_id))
}

/// A task's experiment links and verification windows (`GET`; web ADEV-279).
pub fn task_experiment(task_id: &str) -> String {
    format!("{}/experiment", task(task_id))
}

pub fn channel_messages(channel_id: &str) -> String {
    format!(
        "{CHAT_CHANNELS}/{}/messages",
        escaped_path_component(channel_id)
    )
}

pub fn channel(channel_id: &str) -> String {
    format!("{CHAT_CHANNELS}/{}", escaped_path_component(channel_id))
}

/// Where an answer this device already produced — the on-device model's — is posted as the agent.
pub fn channel_agent_response(channel_id: &str) -> String {
    format!("{}/agent-response", channel(channel_id))
}

/// Where the server is asked to answer as Astrid when this device cannot (task 9dce4c73).
pub fn channel_astrid_response(channel_id: &str) -> String {
    format!("{}/astrid-response", channel(channel_id))
}

/// Where a share link is minted (task 016ce981).
pub const SHORTCODES: &str = "/api/v1/shortcodes";

/// Copy a task, on the server: `POST`, with `targetListId`, `includeComments`, `preserveDueDate`
/// and `preserveAssignee` in the body. Answers `{ "task": … }`.
pub fn copy_task(task_id: &str) -> String {
    format!("{}/copy", task(task_id))
}

/// The caller's inbox: `GET` for the rows and the unread count, `PUT` with `{ ids }` or
/// `{ all: true }` to mark them read (web task ab0572cb).
pub const NOTIFICATIONS: &str = "/api/v1/notifications";

pub fn shortcode(code: &str) -> String {
    format!("/api/v1/shortcodes/{}", escaped_path_component(code))
}

#[cfg(test)]
mod tests {
    use super::super::path::is_safe_request_path;
    use super::*;

    #[test]
    fn paths_are_built_under_the_versioned_prefix() {
        assert_eq!(task("t1"), "/api/v1/tasks/t1");
        assert_eq!(task_comments("t1"), "/api/v1/tasks/t1/comments");
        assert_eq!(list_member("l1", "u1"), "/api/v1/lists/l1/members/u1");
        assert_eq!(channel_messages("c1"), "/api/v1/chat/channels/c1/messages");
        assert_eq!(
            channel_astrid_response("c1"),
            "/api/v1/chat/channels/c1/astrid-response"
        );
    }

    /// The point of building paths here: an id that arrived from a deep link cannot add a segment,
    /// whichever call site handed it over.
    #[test]
    fn an_id_can_never_add_a_path_segment() {
        assert_eq!(task("../admin"), "/api/v1/tasks/..%2Fadmin");
        assert!(!is_safe_request_path(&task("../admin")));
        assert!(!is_safe_request_path(&list_member("l1", "../admin")));
    }

    /// An id that arrives already percent-encoded is encoded again — `%` is not unreserved — so
    /// what the server decodes once is a literal segment named `..%2F..`, not a traversal. The
    /// backstop lets it through for that reason, and it is right to.
    #[test]
    fn an_already_encoded_traversal_is_neutralised_rather_than_passed_on() {
        let path = task("..%2F..%2Fadmin");
        assert_eq!(path, "/api/v1/tasks/..%252F..%252Fadmin");
        assert!(is_safe_request_path(&path));
    }

    #[test]
    fn an_ordinary_id_is_left_readable() {
        assert!(is_safe_request_path(&task("cm3x8k2p40001")));
        assert!(is_safe_request_path(&comment("cm3x8k2p40002")));
    }
}
