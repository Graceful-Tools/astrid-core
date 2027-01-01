//! When the live-updates connection is worth holding, and what to ask for on return (ADEV-1673,
//! docs/CONTRACTS.md, the ADEV-1673 section).
//!
//! An open connection costs the server for as long as it is held, whether or not anybody is
//! looking. So it closes after [`HIDDEN_CLOSE_SECS`] off the screen, or [`UNTOUCHED_CLOSE_SECS`] on
//! it with nobody touching it, and showing or touching the app opens it again at once.
//!
//! Pure: how long ago things happened is an argument. `astrid_core::realtime` keeps the clock for
//! the native apps; the browser keeps its own.

use serde::{Deserialize, Serialize};

/// Hidden for this long, the connection closes.
pub const HIDDEN_CLOSE_SECS: u64 = 5 * 60;

/// On screen and untouched for this long, the connection closes. Longer than hidden, because
/// somebody may be watching a board without touching it.
pub const UNTOUCHED_CLOSE_SECS: u64 = 30 * 60;

/// How long the server keeps an event to replay it (astrid-web `EVENT_TTL_SECONDS`).
pub const REPLAY_SECS: u64 = 15 * 60;

/// How far behind the last ping to ask from. A change made on another server can arrive up to 15
/// seconds after a ping that was sent later than it.
pub const OVERLAP_SECS: u64 = 30;

/// Whether the app is on screen, and how long ago that and the last use were.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    /// Whether any of the app is on screen.
    pub on_screen: bool,
    /// Seconds since it was last shown or hidden, whichever it is now.
    pub changed_secs_ago: u64,
    /// Seconds since somebody last touched it. Absent when nobody has. Ignored while hidden.
    #[serde(default)]
    pub used_secs_ago: Option<u64>,
}

/// Whether to hold the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub connect: bool,
    /// Seconds until it closes if nothing else happens. `null` when it should be closed now.
    pub closes_in_secs: Option<u64>,
}

/// Whether the connection is worth holding. Being shown counts as a use; a use while hidden does
/// not, so nothing in the background can keep a connection open.
pub fn connection(presence: &Presence) -> Connection {
    let (waited, limit) = if presence.on_screen {
        let used = presence.used_secs_ago.unwrap_or(u64::MAX);
        (presence.changed_secs_ago.min(used), UNTOUCHED_CLOSE_SECS)
    } else {
        (presence.changed_secs_ago, HIDDEN_CLOSE_SECS)
    };
    let left = limit.saturating_sub(waited);
    Connection {
        connect: left > 0,
        closes_in_secs: (left > 0).then_some(left),
    }
}

/// The last ping heard, and now. Both on the **server's** clock when the client has it (every
/// `connected` and `ping` frame carries it): a device's clock can be wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Absence {
    /// Milliseconds since 1970 of the last ping. Absent when this is the first connection.
    #[serde(default)]
    pub last_ping_ms: Option<i64>,
    pub now_ms: i64,
}

/// What to ask for on connecting again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Resume {
    /// The stream's `since`, or `null` on a first connection, which has missed nothing.
    pub since_ms: Option<i64>,
    /// The server no longer holds everything that was missed, so read everything again.
    pub read_everything: bool,
}

/// The `since` for a last ping.
pub fn since(last_ping_ms: i64) -> i64 {
    last_ping_ms.saturating_sub(OVERLAP_SECS as i64 * 1000)
}

/// Where to ask from, and whether the server can still replay all of it.
pub fn resume(absence: &Absence) -> Resume {
    let since_ms = absence.last_ping_ms.map(since);
    Resume {
        since_ms,
        // Measured from `since`, not from the ping: a change from just before the ping may still
        // be missing, and it expires first.
        read_everything: since_ms
            .is_some_and(|since| absence.now_ms.saturating_sub(since) > REPLAY_SECS as i64 * 1000),
    }
}
