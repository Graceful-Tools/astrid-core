//! The envelope every answer travels in — `{ ok, value?, error? }` — shared by both doors.
//!
//! [`crate::rules::run_json`] answers in it, and so does astrid-core's `App::run_json`, which
//! re-exports these types from `astrid_core::app`. One shape, so a shell reads both doors with one
//! decoder. Changing it is a wire change for every client.

use serde::Serialize;

/// The catalog keys of the failures this core words itself (ADEV-1106, rule 10).
///
/// A failure the core words itself carries one in [`Failure::copy_key`], so a shell says it in the
/// person's language instead of drawing `message`. A sentence the server wrote has none.
///
/// An enum rather than a `&'static str`, so a `Failure` stays small enough to travel in a `Result`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CopyKey {
    #[serde(rename = "failure.unauthorized")]
    Unauthorized,
    #[serde(rename = "failure.offline")]
    Offline,
    #[serde(rename = "failure.timeout")]
    Timeout,
    #[serde(rename = "failure.not_found")]
    NotFound,
    #[serde(rename = "failure.cache")]
    Cache,
    #[serde(rename = "failure.unreadable")]
    Unreadable,
}

impl CopyKey {
    /// Every key (`copy::keys`).
    pub const ALL: [CopyKey; 6] = [
        CopyKey::Unauthorized,
        CopyKey::Offline,
        CopyKey::Timeout,
        CopyKey::NotFound,
        CopyKey::Cache,
        CopyKey::Unreadable,
    ];

    /// The catalog key, as it is on the wire.
    pub fn key(self) -> &'static str {
        match self {
            CopyKey::Unauthorized => "failure.unauthorized",
            CopyKey::Offline => "failure.offline",
            CopyKey::Timeout => "failure.timeout",
            CopyKey::NotFound => "failure.not_found",
            CopyKey::Cache => "failure.cache",
            CopyKey::Unreadable => "failure.unreadable",
        }
    }
}

/// What kind of failure it was. The part the shell branches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    /// The shell sent something this build cannot read.
    BadRequest,
    /// The session is gone. Sign in again — retrying will not help.
    Unauthorized,
    /// The server considered it and said no.
    Refused,
    /// It did not reach the server. **Not necessarily a failure**: a write is already journalled
    /// and will go when the network does. The shell shows this as "offline", not as an error.
    Offline,
    /// The thing being acted on is not here.
    NotFound,
    /// The cache could not be read or written.
    Cache,
}

/// Why a command did not work.
///
/// One shape for every failure — a kind, a message, and the two optional details that some kinds
/// carry — rather than a tagged union whose payload differs per case. The shell reads this in C#,
/// where a shape that changes per variant is a `switch` over `JsonElement` at every call site.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub kind: FailureKind,
    /// For a person to read, and for a log. Never the thing to branch on.
    pub message: String,
    /// The HTTP status, when the server gave one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// What was not found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// A machine-readable reason within the kind, when there is one — `WAITING_NEEDS_CONDITION`
    /// (a move into Waiting with no date and no task to wait on: show the picker). The server's
    /// own `code`, when a refusal carried one. Absent otherwise; a shell that does not know a code
    /// treats the failure by its kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The catalog key of a sentence the shell says in the person's language, when this core
    /// worded the failure itself (`unauthorized`, `offline`, a timeout and so on). Absent when the
    /// server wrote the words, or for a malformed request, which a person is not shown. `message`
    /// stays, in English, for older clients and for a log (ADEV-1106).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy_key: Option<CopyKey>,
}

impl Failure {
    fn of(kind: FailureKind, message: impl Into<String>) -> Self {
        Failure {
            kind,
            message: message.into(),
            status: None,
            id: None,
            code: None,
            copy_key: None,
        }
    }

    /// The same failure, with the catalog key a shell says instead of `message`.
    pub fn with_copy_key(self, key: CopyKey) -> Self {
        Failure {
            copy_key: Some(key),
            ..self
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::of(FailureKind::BadRequest, message)
    }

    pub fn unauthorized() -> Self {
        Self::of(FailureKind::Unauthorized, "the session is not valid")
            .with_copy_key(CopyKey::Unauthorized)
    }

    pub fn refused(status: u16, message: impl Into<String>) -> Self {
        Failure {
            status: Some(status),
            ..Self::of(FailureKind::Refused, message)
        }
    }

    pub fn offline(message: impl Into<String>) -> Self {
        Self::of(FailureKind::Offline, message)
    }

    pub fn not_found(what: &str, id: impl Into<String>) -> Self {
        let id = id.into();
        Failure {
            id: Some(id.clone()),
            ..Self::of(FailureKind::NotFound, format!("no {what} with id {id}"))
                .with_copy_key(CopyKey::NotFound)
        }
    }

    /// R2 of `crate::waiting`: a move into Waiting with neither a future date nor an incomplete
    /// blocker. `refused` with no HTTP status (this core said no, not the server) and
    /// `code: "WAITING_NEEDS_CONDITION"`, which is a shell's cue to show the date / task picker.
    pub fn waiting_needs_condition() -> Self {
        let error = crate::waiting::WaitingError::WaitingNeedsCondition;
        Failure {
            code: Some(error.code().to_string()),
            ..Self::of(FailureKind::Refused, error.message())
        }
    }

    /// P1 of `crate::results`: a move into Pending results with nothing to wait for. `refused`
    /// with `code: "RESULTS_NEEDS_CONDITION"`, a shell's cue to show the picker (ADEV-274).
    pub fn results_needs_condition() -> Self {
        let error = crate::results::ResultsError::ResultsNeedsCondition;
        Failure {
            code: Some(error.code().to_string()),
            ..Self::of(FailureKind::Refused, error.message())
        }
    }

    /// R8 of `crate::waiting`: a handoff whose source is already finished. `refused`, with
    /// `code: "HANDOFF_SOURCE_DONE"` (AWTD-1686).
    pub fn handoff_source_done() -> Self {
        let error = crate::waiting::HandoffError::SourceDone;
        Failure {
            code: Some(error.code().to_string()),
            ..Self::of(FailureKind::Refused, error.message())
        }
    }

    /// A refused question or answer (`crate::questions`, AWTD-1687): `refused` with no HTTP
    /// status and the refusal's `code`.
    pub fn question_refused(error: crate::questions::QuestionError) -> Self {
        Failure {
            code: Some(error.code().to_string()),
            ..Self::of(FailureKind::Refused, error.message())
        }
    }

    /// A command this build knows but cannot serve, because the feature it needs was compiled out
    /// (astrid-core's `sync-google`, task `b92569a8`).
    ///
    /// `Refused` with no HTTP status, like [`Self::waiting_needs_condition`]: this core said no,
    /// not the server. The command stays in the vocabulary deliberately — removing it would give
    /// `Command::kinds()` one shape per feature combination, and three repositories' bindings gates
    /// each read that list — so "unavailable" has to be something a shell can *read*, which is what
    /// `code` is for.
    pub fn unavailable_in_this_build(code: impl Into<String>, message: impl Into<String>) -> Self {
        Failure {
            code: Some(code.into()),
            ..Self::of(FailureKind::Refused, message)
        }
    }

    /// The same failure, carrying a machine-readable `code`.
    pub fn with_code(self, code: impl Into<String>) -> Self {
        Failure {
            code: Some(code.into()),
            ..self
        }
    }

    pub fn cache(message: impl Into<String>) -> Self {
        Self::of(FailureKind::Cache, message).with_copy_key(CopyKey::Cache)
    }

    /// Whether this means "sign in again".
    pub fn needs_sign_in(&self) -> bool {
        self.kind == FailureKind::Unauthorized
    }

    /// Whether the work is still going to happen. An offline write is in the journal; showing it
    /// as a failure is how a working offline app comes to look broken.
    pub fn is_still_pending(&self) -> bool {
        self.kind == FailureKind::Offline
    }
}

/// What a command answered.
///
/// `value` is deliberately untyped, and that is a fact the wire schema has to state rather than
/// paper over: the payload differs per command, and what IS describable — the row and detail
/// projections a shell decodes it into — is named in the schema on its own (task 9ef7edb4).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Failure>,
}

impl Response {
    pub fn ok(value: impl Serialize) -> Self {
        Response {
            ok: true,
            value: serde_json::to_value(value).ok(),
            error: None,
        }
    }

    pub fn done() -> Self {
        Response {
            ok: true,
            value: None,
            error: None,
        }
    }

    pub fn failed(failure: Failure) -> Self {
        Response {
            ok: false,
            value: None,
            error: Some(failure),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|error| {
            // Serialising a response cannot normally fail. If it somehow does, the shell still has
            // to get an answer it can read, or it waits forever on a call that already finished.
            format!(
                "{{\"ok\":false,\"error\":{{\"kind\":\"cache\",\"0\":{}}}}}",
                serde_json::Value::String(error.to_string())
            )
        })
    }
}
