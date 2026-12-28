//! People, and the AI agents the server presents as people.
//!
//! Ported from `astrid-ios/Astrid App/Models/User.swift`.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::date;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    /// Optional: the public-lists endpoint returns admins without their email addresses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[cfg_attr(feature = "schema", schemars(with = "Option<date::Timestamp>"))]
    #[serde(
        default,
        with = "date::optional",
        skip_serializing_if = "Option::is_none"
    )]
    pub created_at: Option<Timestamp>,
    #[cfg_attr(feature = "schema", schemars(with = "Option<date::Timestamp>"))]
    #[serde(
        default,
        with = "date::optional",
        skip_serializing_if = "Option::is_none"
    )]
    pub updated_at: Option<Timestamp>,
    /// The account's own verification state, as `GET /users/me` merges it into the user (task
    /// 19fd9289): verified outright or through a sign-in provider, whether a change of address is
    /// waiting, and what it is. Only ever present on the signed-in user; absent on everyone else,
    /// and absent from a server older than the fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified: Option<bool>,
    #[serde(
        default,
        rename = "verifiedViaOAuth",
        skip_serializing_if = "Option::is_none"
    )]
    pub verified_via_oauth: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_pending_change: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_pending_verification: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_email: Option<String>,
    /// `HH:MM`, the time of day a new all-day task defaults to when the user gives it a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_due_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_pending: Option<bool>,
    #[serde(default, rename = "isAIAgent", skip_serializing_if = "Option::is_none")]
    pub is_ai_agent: Option<bool>,
    #[serde(
        default,
        rename = "aiAgentType",
        skip_serializing_if = "Option::is_none"
    )]
    pub ai_agent_type: Option<String>,
    /// Whether an agent has a connection, as `/users/search` answers it (web ADEV-414, ADEV-1123).
    /// `Some(false)` is an agent that cannot be given a task yet. Absent for people, and from a
    /// server or a record that does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_connected: Option<bool>,
    /// Whose agent this is and whether the reader may give it work, as `/users/search` answers it
    /// for a personal agent (ADEV-1382). Absent for people, for shared agents, and from a record
    /// that does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<Box<UserAgent>>,
}

/// A personal agent as the server describes it to one reader, on the lists they asked about: what
/// [`crate::personal_agents`] answered there, carried to the client. Every field may be missing, so
/// a server that says less, or says it in words newer than this build, never costs the whole person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct UserAgent {
    /// `claude`, `copilot`… or `custom`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<UserAgentOwner>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<UserAgentWords>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_mine: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_assign: Option<bool>,
    /// Why it cannot be assigned, when it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<UserAgentWords>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct UserAgentOwner {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Words a client says in its own language: `chosen` as it stands, or the pattern `key` with
/// `owner` and `agent` as its arguments, in that order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct UserAgentWords {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

impl User {
    /// Someone we hold only an id for.
    ///
    /// The resolver never answers "nobody" for an id it does not recognise: a minimal record still
    /// renders initials and still resolves a cached photo, where nothing at all left the previously
    /// drawn avatar on screen (task 42013da7).
    pub fn new(id: impl Into<String>) -> Self {
        User {
            id: id.into(),
            email: None,
            name: None,
            image: None,
            created_at: None,
            updated_at: None,
            verified: None,
            verified_via_oauth: None,
            has_pending_change: None,
            has_pending_verification: None,
            pending_email: None,
            default_due_time: None,
            is_pending: None,
            is_ai_agent: None,
            ai_agent_type: None,
            is_connected: None,
            agent: None,
        }
    }

    /// The name we actually hold for somebody, if we hold one.
    ///
    /// `None` when there is neither a name nor an email — which is a real state, and one only the
    /// shell can word. [`User::display_name`] answers it with English, and English must not cross
    /// the boundary (rule 10), so anything projected for the screen uses this and lets the shell
    /// say "Unknown user" in the reader's own language.
    pub fn known_name(&self) -> Option<&str> {
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .or_else(|| {
                self.email
                    .as_deref()
                    .map(str::trim)
                    .filter(|email| !email.is_empty())
            })
    }

    /// What to show where a name goes. Never empty: a person we hold only an id for still has to
    /// render as something.
    ///
    /// **Not for anything the shell draws** — the fallback is English. Use [`User::known_name`]
    /// there. This exists for logs, for sorting, and for the places inside the core that need a
    /// total function.
    pub fn display_name(&self) -> &str {
        self.name
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .or(self.email.as_deref().filter(|e| !e.trim().is_empty()))
            .unwrap_or("Unknown User")
    }

    /// Avatar fallback. One neutral glyph rather than `??` — two question marks read as an error,
    /// and this is simply someone we have no name for yet (task 42013da7).
    pub fn initials(&self) -> String {
        if let Some(name) = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
        {
            let mut words = name.split_whitespace();
            let first = words.next().unwrap_or_default();
            if let Some(second) = words.next() {
                return format!("{}{}", first_char(first), first_char(second)).to_uppercase();
            }
            return name.chars().take(2).collect::<String>().to_uppercase();
        }
        match self
            .email
            .as_deref()
            .map(str::trim)
            .filter(|e| !e.is_empty())
        {
            Some(email) => email.chars().take(2).collect::<String>().to_uppercase(),
            None => "•".to_string(),
        }
    }

    pub fn is_agent(&self) -> bool {
        self.is_ai_agent.unwrap_or(false)
    }
}

fn first_char(word: &str) -> String {
    word.chars().take(1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: Option<&str>, email: Option<&str>) -> User {
        User {
            email: email.map(str::to_string),
            name: name.map(str::to_string),
            ..User::new("u1")
        }
    }

    #[test]
    fn two_word_names_initial_both_words() {
        assert_eq!(user(Some("Ada Lovelace"), None).initials(), "AL");
    }

    #[test]
    fn one_word_names_take_two_letters() {
        assert_eq!(user(Some("Ada"), None).initials(), "AD");
    }

    #[test]
    fn without_a_name_the_email_stands_in() {
        assert_eq!(user(None, Some("ada@example.com")).initials(), "AD");
        assert_eq!(
            user(None, Some("ada@example.com")).display_name(),
            "ada@example.com"
        );
    }

    /// Not "??". See the doc comment on `initials`.
    #[test]
    fn with_neither_it_is_one_neutral_glyph() {
        assert_eq!(user(None, None).initials(), "•");
    }

    /// The server sends `""` for a name that was never set, and an empty avatar is worse than a
    /// missing one because it looks like a rendering fault.
    #[test]
    fn an_empty_name_is_treated_as_no_name() {
        assert_eq!(user(Some("   "), Some("ada@example.com")).initials(), "AD");
        assert_eq!(
            user(Some(""), Some("ada@example.com")).display_name(),
            "ada@example.com"
        );
    }

    /// The `isAIAgent` / `aiAgentType` keys are spelled with a capital AI on the wire. serde's
    /// camelCase rule would ask for `isAiAgent`, which silently reads as "not an agent" — the
    /// agent then renders as an ordinary person with no brand icon.
    #[test]
    fn the_agent_flags_keep_their_wire_spelling() {
        let decoded: User =
            serde_json::from_str(r#"{"id":"u1","isAIAgent":true,"aiAgentType":"claude"}"#)
                .expect("decodes");
        assert!(decoded.is_agent());
        assert_eq!(decoded.ai_agent_type.as_deref(), Some("claude"));
    }

    /// ADEV-1123: `isConnected` was dropped on decoding, so no picker could tell an agent with no
    /// connection from one that has it. Absent stays absent on the way out.
    #[test]
    fn adev_1123_is_connected_survives_the_wire() {
        let wire = r#"{"id":"a","isAIAgent":true,"isConnected":false}"#;
        let decoded: User = serde_json::from_str(wire).expect("decodes");
        assert_eq!(decoded.is_connected, Some(false));
        assert_eq!(serde_json::to_string(&decoded).expect("encodes"), wire);
        let person = serde_json::to_string(&User::new("u")).expect("encodes");
        assert!(!person.contains("isConnected"));
    }

    /// ADEV-1382: what `/users/search` says about a personal agent reaches the client whole, and a
    /// server that says less, or more, still leaves a person that decodes.
    #[test]
    fn adev_1382_a_personal_agent_survives_the_wire() {
        let wire = r#"{"id":"a","agent":{"kind":"claude","owner":{"id":"jon","name":"Jon"},"name":{"key":"agents.personal.name","owner":"Jon","agent":"Claude"},"isMine":false,"canAssign":false,"reason":{"code":"ownerOnly","key":"agents.personal.only_owner","owner":"Jon"}}}"#;
        let decoded: User = serde_json::from_str(wire).expect("decodes");
        assert_eq!(serde_json::to_string(&decoded).expect("encodes"), wire);
        let agent = decoded.agent.expect("a personal agent");
        assert_eq!(agent.can_assign, Some(false));
        for odd in [
            r#"{"id":"a","agent":{}}"#,
            r#"{"id":"a","agent":{"kind":"new","owner":null,"later":1}}"#,
            r#"{"id":"a","agent":null}"#,
        ] {
            serde_json::from_str::<User>(odd).expect("decodes");
        }
    }
}
