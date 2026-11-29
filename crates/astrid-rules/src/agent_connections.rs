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
use serde_json::Value;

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

/// The connection catalog: one entry per connectable tool or service, in the order the pickers show
/// them. `app` is the brand's app name and `agent_domain` its agent address domain.
///
/// Each entry carries `id`, `name`, `description`, `direction` (`inbound`: the tool can access the
/// app; `outbound`: the app can access the tool), `method` (`sign-in`, `access-key`, `provider-key`,
/// `authorize`), `worksAs`, at most three `steps` (the last is the test) and a `snippet` descriptor.
/// A `snippet` is `{kind: "loopConnect", harness}`, `{kind: "mcpUrl"}`, `{kind: "template", text}`
/// (`{origin}` is the server's base URL and `{mailbox}` the agent mailbox the snippet is for,
/// `claude` when the client has none) or `{kind: "literal", text}`; the client renders it. The
/// GitHub Actions entry is a template holding the whole queue-gate workflow (ADEV-465). Optional: `credential`,
/// `capability` (a brand capability switch gating the entry), `service`, `keyPlaceholder`,
/// `keyDocsUrl`, `somethingElse`, `loopTab`, `redirectUris` and `discovery`.
pub fn catalog(app: &str, agent_domain: &str) -> Value {
    // The catalog is data, so it ships as one JSON template rather than as `json!` builders: the
    // builders cost the browser build about 10 KB brotli (ADEV-441). `{app}` and `{agentDomain}`
    // are filled here, JSON-escaped; `{origin}` is left for the client.
    let escaped = |text: &str| {
        let quoted = serde_json::to_string(text).expect("a string serializes");
        quoted[1..quoted.len() - 1].to_string()
    };
    let gate = ACTIONS_QUEUE_GATE.trim_end().replace("{app}", app);
    let filled = CATALOG_TEMPLATE
        .replace("{actionsQueueGate}", &escaped(&gate))
        .replace("{app}", &escaped(app))
        .replace("{agentDomain}", &escaped(agent_domain));
    serde_json::from_str(&filled).expect("the catalog template is valid JSON")
}

const CATALOG_TEMPLATE: &str = include_str!("agent_connections_catalog.json");

/// The GitHub Actions queue-gate workflow: `{app}` is filled by [`catalog`], `{origin}` and
/// `{mailbox}` by the client. It is `contracts/fixtures/actions-queue-gate.yml`, the text web's
/// `actionsQueueGateWorkflow` generates (ADEV-465).
const ACTIONS_QUEUE_GATE: &str = include_str!("../../../contracts/fixtures/actions-queue-gate.yml");

#[cfg(test)]
mod tests {
    use super::*;

    const DOMAIN: &str = "astrid.cc";

    fn now() -> Timestamp {
        date::parse("2026-11-29T12:00:00Z").unwrap()
    }

    #[test]
    fn the_github_actions_entry_carries_the_workflow_text_for_a_native_client_adev_465() {
        let catalog = catalog("Astrid", DOMAIN);
        let entry = catalog
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["id"] == "github-actions")
            .unwrap();
        assert_eq!(entry["snippet"]["kind"], "template");
        let text = entry["snippet"]["text"].as_str().unwrap();
        assert!(text.starts_with("name: Astrid queue gate\n"), "{text}");
        assert!(!text.contains("{app}"));
        // The client fills the origin and the mailbox, wherever they appear.
        let rendered = text
            .replace("{origin}", "https://www.astrid.cc")
            .replace("{mailbox}", "codex");
        assert!(rendered.contains("ASTRID_API_URL: https://www.astrid.cc\n"));
        assert!(rendered.contains("astrid-agent queue --agent codex "));
        assert!(rendered.contains(r#"fromJSON('["codex","any"]')"#));
        assert!(!rendered.contains("{mailbox}") && !rendered.contains("{origin}"));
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
