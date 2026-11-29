//! Agents & Connections: the rules every app shares (ADEV-441, astrid-web
//! `docs/specs/AGENTS_AND_CONNECTIONS.md`).
//!
//! Web's Agents & Connections page decided these in TypeScript, so each native app would have had to
//! decide them again. They live here, as data and pure functions, and the clients only draw:
//!
//! 1. [`section`]: which section a connection belongs to. Every connection lands in exactly one
//!    place: on an agent's row, under "Can access Astrid", or under "Astrid can access".
//! 2. [`connected`], [`row_status`] and [`not_connected`]: whether an agent is connected. One rule
//!    for the settings row, the pickers and the assign check (ADEV-437): an agent the user runs is
//!    connected when a live connection is filed on it, or a connection of theirs has worked as it
//!    in the last 14 days.
//! 3. [`rows`] and [`identity`]: the agent rows, which mailboxes each can author as (the Codex row
//!    has two: `openai` when Astrid runs it, `codex` when the user does), and which mode picks which
//!    identity.
//! 4. [`catalog`]: the connection catalog as data. Steps and snippets are data; rendering stays per
//!    platform. Brand words arrive as arguments (`app`, `agent_domain`).
//!
//! Nothing here reads a clock: "now" is an argument. The brand's agent domain is one too.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::date;

/// The row that holds Custom Agents: each one is its own identity.
pub const CUSTOM_AGENTS_ROW_KEY: &str = "custom-agents";

/// How recent work must be to count as a live connection: 14 days.
pub const WORKED_WINDOW_SECONDS: i64 = 14 * 24 * 60 * 60;

/// Who runs an agent, as the user chose it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Astrid runs it, on a provider key it holds.
    Api,
    /// The user's own harness reads the queue.
    Polling,
    /// The user's own server is pushed the work.
    Webhook,
    /// Not in use.
    Off,
}

// ---------------------------------------------------------------------------------------------
// 3. The agent rows and their identities

/// One agent row on the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRow {
    pub key: &'static str,
    pub label: &'static str,
    /// The mailbox whose stored mode this row controls (the Codex row controls `openai`).
    pub mode_mailbox: &'static str,
    /// The provider whose credential backs "Astrid runs it".
    pub service: &'static str,
    /// The identity the polling queue answers to.
    pub poll_mailbox: &'static str,
    /// The identity shown when the agent is not polling.
    pub other_mailbox: &'static str,
    /// Every mailbox the row can author as, across all its modes.
    pub mailboxes: Vec<&'static str>,
    /// Copilot signs in with GitHub rather than a pasted key.
    pub oauth: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_placeholder: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_docs_url: Option<&'static str>,
}

struct RowSpec {
    key: &'static str,
    label: &'static str,
    mode_mailbox: &'static str,
    service: &'static str,
    poll_mailbox: &'static str,
    other_mailbox: &'static str,
    oauth: bool,
    key_placeholder: Option<&'static str>,
    key_docs_url: Option<&'static str>,
}

const ROWS: &[RowSpec] = &[
    RowSpec {
        key: "claude",
        label: "Claude",
        mode_mailbox: "claude",
        service: "claude",
        poll_mailbox: "claude",
        other_mailbox: "claude",
        oauth: false,
        key_placeholder: Some("sk-ant-..."),
        key_docs_url: Some("https://docs.anthropic.com/claude/reference/getting-started"),
    },
    // Two identities: openai@ has the server executor, codex@ has the queue. The mode picks one.
    RowSpec {
        key: "codex",
        label: "Codex",
        mode_mailbox: "openai",
        service: "openai",
        poll_mailbox: "codex",
        other_mailbox: "openai",
        oauth: false,
        key_placeholder: Some("sk-..."),
        key_docs_url: Some("https://platform.openai.com/docs/api-reference"),
    },
    // Like Claude: the Muse Code CLI polls muse@, or Astrid runs it on a Meta Model API key.
    RowSpec {
        key: "muse",
        label: "Muse",
        mode_mailbox: "muse",
        service: "muse",
        poll_mailbox: "muse",
        other_mailbox: "muse",
        oauth: false,
        key_placeholder: None,
        key_docs_url: Some("https://developer.meta.com/ai/"),
    },
    RowSpec {
        key: "copilot",
        label: "GitHub Copilot",
        mode_mailbox: "copilot",
        service: "copilot",
        poll_mailbox: "copilot",
        other_mailbox: "copilot",
        oauth: true,
        key_placeholder: None,
        key_docs_url: None,
    },
    RowSpec {
        key: "gemini",
        label: "Gemini",
        mode_mailbox: "gemini",
        service: "gemini",
        poll_mailbox: "gemini",
        other_mailbox: "gemini",
        oauth: false,
        key_placeholder: Some("AIza..."),
        key_docs_url: Some("https://aistudio.google.com/apikey"),
    },
];

fn identity_of(spec: &RowSpec, mode: Mode) -> &'static str {
    if mode == Mode::Polling {
        spec.poll_mailbox
    } else {
        spec.other_mailbox
    }
}

/// The agent rows, in the order the page shows them.
pub fn rows() -> Vec<AgentRow> {
    ROWS.iter()
        .map(|spec| {
            let mut mailboxes: Vec<&'static str> = Vec::new();
            for mailbox in [
                spec.mode_mailbox,
                spec.poll_mailbox,
                identity_of(spec, Mode::Api),
                identity_of(spec, Mode::Polling),
                identity_of(spec, Mode::Webhook),
                identity_of(spec, Mode::Off),
            ] {
                if !mailboxes.contains(&mailbox) {
                    mailboxes.push(mailbox);
                }
            }
            AgentRow {
                key: spec.key,
                label: spec.label,
                mode_mailbox: spec.mode_mailbox,
                service: spec.service,
                poll_mailbox: spec.poll_mailbox,
                other_mailbox: spec.other_mailbox,
                mailboxes,
                oauth: spec.oauth,
                key_placeholder: spec.key_placeholder,
                key_docs_url: spec.key_docs_url,
            }
        })
        .collect()
}

/// The mailbox the row shows and the agent answers as in this mode, or `None` for an unknown row.
pub fn identity(row_key: &str, mode: Mode) -> Option<&'static str> {
    ROWS.iter()
        .find(|spec| spec.key == row_key)
        .map(|spec| identity_of(spec, mode))
}

// ---------------------------------------------------------------------------------------------
// 1. Which section a connection belongs to

/// Where a connection is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "section",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Section {
    /// On this agent row.
    Agent { row_key: String },
    /// "Can access Astrid": a tool that works as the user.
    AccessAstrid,
    /// "Astrid can access": a server Astrid calls out to.
    AstridAccesses,
}

/// The local part of an agent address on the brand's agent domain, else `None`.
fn mailbox_of(acts_as: Option<&str>, agent_domain: &str) -> Option<String> {
    let acts_as = acts_as?;
    let at = acts_as.rfind('@').filter(|at| *at > 0)?;
    if !acts_as[at + 1..].eq_ignore_ascii_case(agent_domain) {
        return None;
    }
    Some(acts_as[..at].to_lowercase())
}

/// The section for a connection of `kind` (`webhook`, `customAgent`, `accessToken`, ...) that works
/// as `acts_as`. Every connection lands in exactly one place.
pub fn section(kind: &str, acts_as: Option<&str>, agent_domain: &str) -> Section {
    match kind {
        "webhook" => Section::AstridAccesses,
        "customAgent" => Section::Agent {
            row_key: CUSTOM_AGENTS_ROW_KEY.to_string(),
        },
        _ => {
            let row = mailbox_of(acts_as, agent_domain).and_then(|mailbox| {
                rows()
                    .into_iter()
                    .find(|row| row.mailboxes.contains(&mailbox.as_str()))
            });
            match row {
                Some(row) => Section::Agent {
                    row_key: row.key.to_string(),
                },
                None => Section::AccessAstrid,
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// 2. Whether an agent is connected

fn worked_recently(last_worked_at: Option<&str>, now: Timestamp) -> bool {
    let Some(at) = last_worked_at.and_then(date::parse) else {
        return false;
    };
    now.as_second() - at.as_second() <= WORKED_WINDOW_SECONDS
}

/// Whether an agent is connected: the one rule (ADEV-437).
///
/// - Off: not connected, whatever credentials are stored.
/// - Astrid runs it: connected when the provider key (or Copilot sign-in) is in place.
/// - Webhook: connected when the webhook server connection is active.
/// - I run it: connected when a live connection is filed on it, or one of the user's connections has
///   worked as this agent within the last 14 days.
pub fn connected(
    mode: Mode,
    credential_configured: bool,
    has_active_connection: bool,
    webhook_active: bool,
    last_worked_at: Option<&str>,
    now: Timestamp,
) -> bool {
    match mode {
        Mode::Off => false,
        Mode::Api => credential_configured,
        Mode::Webhook => webhook_active,
        Mode::Polling => has_active_connection || worked_recently(last_worked_at, now),
    }
}

/// A connection filed on an agent row, as the status reads it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Attached {
    /// `active`, or something else (revoked, expired).
    pub status: String,
    /// ISO instant of its latest use.
    #[serde(default)]
    pub last_used_at: Option<String>,
}

/// Everything [`row_status`] reads.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct StatusInput {
    pub mode: Mode,
    /// Whether Astrid's own credential for this agent is in place (api mode).
    #[serde(default)]
    pub credential_configured: bool,
    /// Connections filed on this row.
    #[serde(default)]
    pub attached: Vec<Attached>,
    /// Whether the webhook server connection is active (webhook mode).
    #[serde(default)]
    pub webhook_active: bool,
    /// Last time a connection of the user worked as this agent, ISO (ADEV-437).
    #[serde(default)]
    pub last_worked_at: Option<String>,
    #[cfg_attr(feature = "schema", schemars(with = "date::Timestamp"))]
    #[serde(with = "date::required")]
    pub now: Timestamp,
}

/// Connected or not for one agent row, and when it was last seen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowStatus {
    pub connected: bool,
    /// The catalog key for the word on the row: "Connected" or "Not connected" (spec §5, which
    /// retired "Needs setup"). The client says it in the person's language.
    pub status_key: &'static str,
    /// The latest use among the row's connections and its work evidence; `null` when never.
    pub last_seen: Option<String>,
}

/// The words for [`RowStatus::status_key`], for the string catalog (`copy::keys()`).
pub const STATUS_KEYS: [&str; 2] = ["agents.status.connected", "agents.status.not_connected"];

pub fn row_status(input: &StatusInput) -> RowStatus {
    let last_seen = input
        .attached
        .iter()
        .filter_map(|connection| connection.last_used_at.as_deref())
        .filter(|at| !at.is_empty())
        .fold(
            input.last_worked_at.clone().filter(|at| !at.is_empty()),
            |latest, at| match latest {
                Some(latest) if latest.as_str() >= at => Some(latest),
                _ => Some(at.to_string()),
            },
        );
    let is_connected = connected(
        input.mode,
        input.credential_configured,
        input.attached.iter().any(|c| c.status == "active"),
        input.webhook_active,
        input.last_worked_at.as_deref(),
        input.now,
    );
    RowStatus {
        connected: is_connected,
        status_key: STATUS_KEYS[usize::from(!is_connected)],
        last_seen,
    }
}

/// Everything [`not_connected`] reads. Mailboxes are local parts on the brand's agent domain.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct NotConnectedInput {
    /// The user's resolved mode per mailbox.
    pub modes: BTreeMap<String, Mode>,
    /// Mailboxes the user holds a valid provider key for.
    #[serde(default)]
    pub keyed: Vec<String>,
    /// Polling-only local harness mailboxes: always on offer, with no key to hold.
    #[serde(default)]
    pub harness: Vec<String>,
    /// Mailboxes some active connection of the user works as.
    #[serde(default)]
    pub active_acts_as: Vec<String>,
    /// Last time a connection of the user worked as each mailbox, ISO.
    #[serde(default)]
    pub last_worked_at: BTreeMap<String, String>,
    #[cfg_attr(feature = "schema", schemars(with = "date::Timestamp"))]
    #[serde(with = "date::required")]
    pub now: Timestamp,
}

/// The agents this user has that cannot work: no connection (ADEV-414, ADEV-437). Pickers show
/// them as "Connect to use" and the assign check refuses them.
///
/// The identity of the Codex/OpenAI pair that the chosen mode does not use is not an option at
/// all, so it is left out rather than called not connected. Sorted, so the answer is stable.
pub fn not_connected(input: &NotConnectedInput) -> Vec<String> {
    let mode_of = |mailbox: &str| input.modes.get(mailbox).copied();

    // What can work: keyed agents, every local harness, and every agent the user runs themselves.
    let mut offered: BTreeSet<&str> = input
        .keyed
        .iter()
        .chain(&input.harness)
        .map(String::as_str)
        .collect();
    for (mailbox, mode) in &input.modes {
        if matches!(mode, Mode::Polling | Mode::Webhook) {
            offered.insert(mailbox);
        }
    }
    // "Don't use" means exactly that, even when a key for its provider is still saved.
    for (mailbox, mode) in &input.modes {
        if *mode == Mode::Off {
            offered.remove(mailbox.as_str());
        }
    }
    // Codex and OpenAI are one option with two identities; the chosen mode picks which is real.
    match mode_of("openai") {
        Some(Mode::Off) => {
            offered.remove("openai");
            offered.remove("codex");
        }
        Some(Mode::Polling) => {
            offered.remove("openai");
        }
        _ => {
            offered.remove("codex");
        }
    }
    let unused_codex_identity = match mode_of("openai") {
        Some(Mode::Polling) => Some("openai"),
        Some(Mode::Off) => None,
        _ => Some("codex"),
    };

    let mut out: BTreeSet<String> = input
        .modes
        .keys()
        .filter(|mailbox| Some(mailbox.as_str()) != unused_codex_identity)
        .filter(|mailbox| !offered.contains(mailbox.as_str()))
        .cloned()
        .collect();

    // "I run it" is offered by its mode, but Connected needs a connection that has worked as the
    // agent, filed or seen (ADEV-437).
    let active: BTreeSet<String> = input
        .active_acts_as
        .iter()
        .map(|mailbox| mailbox.to_lowercase())
        .collect();
    for (mailbox, mode) in &input.modes {
        if *mode != Mode::Polling {
            continue;
        }
        // Codex's polling identity is codex@, not the openai@ its mode is stored under.
        let identity = if mailbox == "openai" {
            "codex"
        } else {
            mailbox
        };
        let names = [identity.to_lowercase(), mailbox.to_lowercase()];
        let last_worked_at = names
            .iter()
            .filter_map(|name| {
                input
                    .last_worked_at
                    .iter()
                    .find(|(key, _)| key.to_lowercase() == *name)
                    .map(|(_, at)| at.as_str())
            })
            .max();
        let is_connected = connected(
            Mode::Polling,
            false,
            names.iter().any(|name| active.contains(name)),
            false,
            last_worked_at,
            input.now,
        );
        if !is_connected && Some(mailbox.as_str()) != unused_codex_identity {
            out.insert(identity.to_string());
        }
    }
    out.into_iter().collect()
}

// ---------------------------------------------------------------------------------------------
// 4. The connection catalog

fn step(kind: &str, text: impl Into<String>) -> Value {
    json!({ "kind": kind, "text": text.into() })
}

/// A coding harness that signs in to the MCP URL.
fn coding_harness(
    harness: &str,
    id: &str,
    name: &str,
    description: &str,
    mailbox: &str,
    app: &str,
    redirect_uris: Option<&[&str]>,
) -> Value {
    let mut entry = json!({
        "id": id,
        "name": name,
        "description": description,
        "direction": "inbound",
        "method": "sign-in",
        "capability": "integrationMcp",
        "worksAs": { "agents": [mailbox], "user": true },
        "steps": [
            step("do", format!("Run the connect command and approve {app} in the browser.")),
            step("do", "Install the queue skill and choose how it runs."),
            step("test", "Ask the tool to run the connection check; an empty queue is a success."),
        ],
        "snippet": { "kind": "loopConnect", "harness": harness },
        "loopTab": id,
    });
    if let Some(uris) = redirect_uris {
        entry["redirectUris"] = json!(uris);
    }
    entry
}

fn mcp_url_steps(app: &str) -> Value {
    json!([
        step("do", "Add the MCP URL as a server in the tool."),
        step("do", format!("Sign in and approve {app}.")),
        step("test", "Ask the tool to list your lists."),
    ])
}

fn provider_key(
    service: &str,
    name: &str,
    agent: &str,
    placeholder: Option<&str>,
    docs_url: &str,
    app: &str,
) -> Value {
    let mut entry = json!({
        "id": format!("provider-{service}"),
        "name": format!("{name} key"),
        "description": format!("Lets {app} run {agent} for you."),
        "direction": "outbound",
        "method": "provider-key",
        "service": service,
        "keyDocsUrl": docs_url,
        "worksAs": { "agents": [], "user": false },
        "steps": [
            step("do", format!("Create a key in your {name} account.")),
            step("do", "Paste it here and save it."),
            step("test", "Test the key."),
        ],
        "snippet": { "kind": "literal", "text": docs_url },
    });
    if let Some(placeholder) = placeholder {
        entry["keyPlaceholder"] = json!(placeholder);
    }
    entry
}

/// The connection catalog: one entry per connectable tool or service, in the order the pickers show
/// them. `app` is the brand's app name and `agent_domain` its agent address domain.
///
/// Each entry carries `id`, `name`, `description`, `direction` (`inbound`: the tool can access the
/// app; `outbound`: the app can access the tool), `method` (`sign-in`, `access-key`, `provider-key`,
/// `authorize`), `worksAs`, at most three `steps` (the last is the test) and a `snippet` descriptor.
/// A `snippet` is `{kind: "loopConnect", harness}`, `{kind: "mcpUrl"}`, `{kind: "actionsQueueGate"}`
/// (the workflow for the entry's mailbox), `{kind: "template", text}` (`{origin}` is the server's
/// base URL) or `{kind: "literal", text}`; the client renders it. Optional: `credential`,
/// `capability` (a brand capability switch gating the entry), `service`, `keyPlaceholder`,
/// `keyDocsUrl`, `somethingElse`, `loopTab`, `redirectUris` and `discovery`.
pub fn catalog(app: &str, agent_domain: &str) -> Value {
    let access_key = |preset: &str| json!({ "kind": "oauth-client", "preset": preset });
    json!([
        coding_harness(
            "claude-code",
            "claude-code",
            "Claude Code",
            "Work your assigned Ready tasks from Claude Code.",
            "claude",
            app,
            None
        ),
        coding_harness(
            "copilot",
            "copilot",
            "Copilot / VS Code",
            "Work your assigned Ready tasks from the GitHub Copilot CLI or VS Code.",
            "copilot",
            app,
            Some(&["http://127.0.0.1:33418", "https://vscode.dev/redirect"])
        ),
        coding_harness(
            "codex",
            "codex",
            "Codex",
            "Work your assigned Ready tasks from Codex.",
            "codex",
            app,
            None
        ),
        coding_harness(
            "muse",
            "muse",
            "Muse Code",
            "Work your assigned Ready tasks from Muse Code.",
            "muse",
            app,
            None
        ),
        {
            "id": "gemini-cli",
            "name": "Gemini CLI",
            "description": "Work your assigned Ready tasks from the Gemini CLI.",
            "direction": "inbound",
            "method": "sign-in",
            "capability": "integrationMcp",
            "worksAs": { "agents": ["gemini"], "user": true },
            "steps": mcp_url_steps(app),
            "snippet": { "kind": "mcpUrl" },
            "loopTab": "gemini",
        },
        {
            "id": "cursor",
            "name": "Cursor",
            "description": format!("Use {app} from Cursor."),
            "direction": "inbound",
            "method": "sign-in",
            "capability": "integrationMcp",
            "worksAs": { "agents": ["claude"], "user": true },
            "steps": mcp_url_steps(app),
            "snippet": { "kind": "mcpUrl" },
            "loopTab": "cursor",
        },
        {
            "id": "github-actions",
            "name": "GitHub Actions",
            "description": "Run an agent from a repository workflow when work arrives.",
            "direction": "inbound",
            "method": "access-key",
            // One kind of key wherever the user starts: the client_credentials pair the
            // queue-gate workflow reads, not an MCP access token (spec §4).
            "credential": access_key("githubActions"),
            // The first is the one the recipe addresses when no agent is pinned.
            "worksAs": { "agents": ["copilot", "claude", "codex"], "user": false },
            "steps": [
                step("do", "Create an access key and save it as the ASTRID_CLIENT_ID and ASTRID_CLIENT_SECRET repository secrets."),
                step("do", "Commit the workflow file."),
                step("test", "Run the workflow by hand; an empty queue is a success."),
            ],
            "snippet": { "kind": "actionsQueueGate" },
            "loopTab": "github",
        },
        {
            "id": "webhook-server",
            "somethingElse": true,
            "name": "Webhook server",
            "description": "A server you host that receives work as soon as it is assigned.",
            "direction": "inbound",
            "method": "access-key",
            "credential": access_key("webhookServer"),
            "worksAs": { "agents": ["claude"], "user": false },
            "steps": [
                step("do", "Create an access key for the server."),
                step("do", "Give the server its URL and key."),
                step("test", "Assign the agent a task and check the server receives it."),
            ],
            "snippet": { "kind": "template", "text": "{origin}/api/v1/oauth/token" },
        },
        {
            "id": "chatgpt-actions",
            "name": "ChatGPT Actions",
            "description": format!("Power custom GPTs with {app} data."),
            "direction": "inbound",
            "method": "sign-in",
            "capability": "integrationChatGptActions",
            "worksAs": { "agents": [], "user": true },
            "steps": [
                step("do", "Import the OpenAPI spec into a custom GPT."),
                step("do", format!("Sign in and approve {app}.")),
                step("test", "Ask the GPT to list your tasks."),
            ],
            "snippet": { "kind": "template", "text": "{origin}/.well-known/astrid-openapi.yaml" },
            "discovery": {
                "tagline": format!("Power custom GPTs with {app} data"),
                "description": format!("Use {app}'s OpenAPI spec and OAuth consent screen to create custom GPT actions. Users connect via OAuth to manage tasks from ChatGPT."),
                "audience": "ChatGPT users, GPT builders",
                "icon": "MessageSquare",
                "docsPath": "/docs/connections/chatgpt-actions",
            },
        },
        {
            "id": "custom-agent",
            "somethingElse": true,
            "name": "Custom Agents",
            "description": "An agent you build, with its own address and a live event stream.",
            "direction": "inbound",
            "method": "access-key",
            "capability": "integrationCustomAgents",
            "credential": access_key("webhookServer"),
            "worksAs": { "agents": ["custom"], "user": false },
            "steps": [
                step("do", "Register the agent and create its access key."),
                step("do", "Open the event stream from your agent."),
                step("test", "Assign the agent a task and check the event arrives."),
            ],
            "snippet": { "kind": "template", "text": "{origin}/api/v1/agent-queue" },
            "discovery": {
                "tagline": "Build custom AI agents with SSE events",
                "description": format!("Open protocol for connecting autonomous AI agents. Your agent gets an @{agent_domain} identity, OAuth credentials, and real-time SSE event stream."),
                "audience": "AI agent developers, custom integrations",
                "icon": "Bot",
                "docsPath": "/docs/custom-agents",
            },
        },
        {
            "id": "rest-api",
            "somethingElse": true,
            "name": "REST API",
            "description": "Scripts and your own apps: tasks, lists and comments over HTTP.",
            "direction": "inbound",
            "method": "access-key",
            "credential": access_key("webhookServer"),
            "worksAs": { "agents": [], "user": true },
            "steps": [
                step("do", "Create an access key."),
                step("do", "Exchange it for a bearer token."),
                step("test", "Call GET /api/v1/lists with the token."),
            ],
            "snippet": { "kind": "template", "text": "{origin}/api/v1/oauth/token" },
            "discovery": {
                "tagline": "CRUD for tasks, lists, and comments",
                "description": "Full REST API with OAuth2 authentication. Create, read, update, and delete tasks, lists, comments, and members programmatically.",
                "audience": "Backend developers, scripts, automation",
                "icon": "Code2",
                "docsPath": "/docs/endpoints",
            },
        },
        {
            "id": "astrid-sdk",
            "somethingElse": true,
            "name": format!("{app} SDK"),
            "description": "The agent runner and a typed client for services you operate.",
            "direction": "inbound",
            "method": "access-key",
            "credential": access_key("webhookServer"),
            "worksAs": { "agents": ["custom"], "user": false },
            "steps": [
                step("do", "Install the package."),
                step("do", "Set the access key in the environment."),
                step("test", "Run astrid-agent queue; an empty queue is a success."),
            ],
            "snippet": { "kind": "literal", "text": "npm install @gracefultools/astrid-sdk" },
            "discovery": {
                "tagline": "Agent runner and typed client for Custom Agents",
                "description": "npm package for an agent service you operate: the astrid-agent command (check the queue, claim, release) for schedulers and CI, and a typed REST client for the queue, claims and comments. Real-time delivery for OpenClaw is the OpenClaw channel plugin. Coding harnesses connect through \"Connect my coding agent\" instead.",
                "audience": "Developers operating a Custom Agent runtime",
                "icon": "Terminal",
                "externalUrl": "https://www.npmjs.com/package/@gracefultools/astrid-sdk",
            },
        },
        // "Astrid can access": services the app holds the key or authorization for.
        {
            "id": "github",
            "name": "GitHub",
            "description": format!("Repositories and projects {app} reads and opens pull requests in."),
            "direction": "outbound",
            "method": "authorize",
            "capability": "githubConnection",
            "worksAs": { "agents": [], "user": false },
            "steps": [
                step("do", format!("Install the {app} GitHub app on your account or organization.")),
                step("do", "Choose the repositories it may use."),
                step("test", "Check the repositories appear under GitHub."),
            ],
            "snippet": { "kind": "template", "text": "{origin}/settings/agents-connections" },
        },
        provider_key("claude", "Anthropic", "Claude", Some("sk-ant-..."), "https://docs.anthropic.com/claude/reference/getting-started", app),
        provider_key("openai", "OpenAI", "Codex", Some("sk-..."), "https://platform.openai.com/docs/api-reference", app),
        provider_key("gemini", "Google Gemini", "Gemini", Some("AIza..."), "https://aistudio.google.com/apikey", app),
        provider_key("muse", "Meta Model API", "Muse", None, "https://developer.meta.com/ai/", app),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOMAIN: &str = "astrid.cc";

    fn now() -> Timestamp {
        date::parse("2026-11-29T12:00:00Z").unwrap()
    }

    #[test]
    fn the_codex_row_has_two_identities_and_the_mode_picks_one_adev_441() {
        let rows = rows();
        let codex = rows.iter().find(|row| row.key == "codex").unwrap();
        assert_eq!(codex.mailboxes, vec!["openai", "codex"]);
        assert_eq!(identity("codex", Mode::Polling), Some("codex"));
        assert_eq!(identity("codex", Mode::Api), Some("openai"));
        assert_eq!(identity("codex", Mode::Off), Some("openai"));
        assert_eq!(identity("nope", Mode::Api), None);
    }

    #[test]
    fn every_connection_lands_in_one_section_adev_441() {
        assert_eq!(
            section("webhook", Some("claude@astrid.cc"), DOMAIN),
            Section::AstridAccesses
        );
        assert_eq!(
            section("customAgent", None, DOMAIN),
            Section::Agent {
                row_key: "custom-agents".into()
            }
        );
        assert_eq!(
            section("accessToken", Some("OpenAI@Astrid.cc"), DOMAIN),
            Section::Agent {
                row_key: "codex".into()
            }
        );
        // Another domain, an unknown mailbox and no identity are all "the user's".
        for acts_as in [Some("claude@example.com"), Some("nobody@astrid.cc"), None] {
            assert_eq!(
                section("accessToken", acts_as, DOMAIN),
                Section::AccessAstrid
            );
        }
    }

    #[test]
    fn work_in_the_last_fourteen_days_counts_and_older_does_not_adev_441() {
        let polling = |worked: Option<&str>, active| {
            connected(Mode::Polling, false, active, false, worked, now())
        };
        assert!(polling(Some("2026-11-20T12:00:00Z"), false));
        assert!(!polling(Some("2026-11-01T12:00:00Z"), false));
        assert!(!polling(Some("not a date"), false));
        assert!(polling(None, true));
        assert!(!connected(Mode::Off, true, true, true, None, now()));
        assert!(connected(Mode::Api, true, false, false, None, now()));
        assert!(connected(Mode::Webhook, false, false, true, None, now()));
    }

    #[test]
    fn the_unused_codex_identity_is_not_called_not_connected_adev_441() {
        let input = NotConnectedInput {
            modes: BTreeMap::from([
                ("openai".to_string(), Mode::Polling),
                ("codex".to_string(), Mode::Polling),
                ("claude".to_string(), Mode::Off),
            ]),
            keyed: vec![],
            harness: vec!["codex".into()],
            active_acts_as: vec![],
            last_worked_at: BTreeMap::new(),
            now: now(),
        };
        assert_eq!(not_connected(&input), vec!["claude", "codex"]);
    }

    #[test]
    fn the_catalog_ends_every_entry_with_the_test_in_three_steps_or_fewer_adev_441() {
        let catalog = catalog("Astrid", DOMAIN);
        for entry in catalog.as_array().unwrap() {
            let steps = entry["steps"].as_array().unwrap();
            assert!(steps.len() <= 3, "{}", entry["id"]);
            assert_eq!(steps.last().unwrap()["kind"], "test", "{}", entry["id"]);
        }
    }
}
