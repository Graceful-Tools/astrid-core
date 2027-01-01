//! The inbox: what happened to work you are involved in (web task ab0572cb).
//!
//! Derived on the server from task events — assigned to you, mentioned, replied to, commented
//! on, status changed, completed — and never written by a client. The wire shape is what
//! `GET /api/v1/notifications` answers, with the task summary the route embeds.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::date;

/// One row of the inbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    pub id: String,
    /// `assigned` | `mentioned` | `replied` | `commented` | `status_changed` | `completed`, and
    /// whatever a newer server adds — kept as text so an unknown kind still draws.
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<String>,
    /// Who caused it. Never the reader — nobody is told what they just did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_id: Option<String>,
    /// The same person, named (ADEV-1407). Absent when nobody can be named, and from a server
    /// older than the name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<NotificationActor>,
    /// What the row says, in the reader's language and the same as its push (ADEV-1695). Drawn as
    /// sent. Absent from an older server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[cfg_attr(feature = "schema", schemars(with = "Option<date::Timestamp>"))]
    #[serde(
        default,
        with = "date::optional",
        skip_serializing_if = "Option::is_none"
    )]
    pub read_at: Option<Timestamp>,
    #[cfg_attr(feature = "schema", schemars(with = "Option<date::Timestamp>"))]
    #[serde(
        default,
        with = "date::optional",
        skip_serializing_if = "Option::is_none"
    )]
    pub created_at: Option<Timestamp>,
    /// The task it is about, as the route summarises it. Absent when the task is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<NotificationTask>,
    /// The chat message it is about, for a mention in a list's messages (ADEV-1701). Such a row has
    /// no task. Absent from an older server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<NotificationChat>,
}

impl Notification {
    pub fn is_read(&self) -> bool {
        self.read_at.is_some()
    }
}

/// Who caused a notification. `name` is drawn as sent: the server has already named an agent for
/// this reader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct NotificationActor {
    pub id: String,
    #[serde(default)]
    pub name: String,
}

/// What the inbox knows about a task without opening it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct NotificationTask {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub completed: bool,
}

/// Where a chat mention was said. Opening the row opens `list_id`'s messages and clears
/// `channel_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct NotificationChat {
    pub channel_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_id: Option<String>,
}

/// The inbox as last fetched: the rows, newest first, and the server's unread count.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inbox {
    #[serde(default)]
    pub notifications: Vec<Notification>,
    #[serde(default)]
    pub unread_count: usize,
}
