//! Turning a wire frame into something the cache can act on.
//!
//! Ported from the buffer handling in `astrid-ios/Astrid App/Core/RealTime/SSEClient.swift`.
//!
//! ## Two frame formats, both live
//!
//! The stream has been through a format change and the client has to read both, because a client
//! can be talking to either deployment:
//!
//! - **Named**: the type is on its own `event:` line, and `data:` is the payload.
//! - **Unnamed**: there is no `event:` line; the payload is `{ "type": …, "data": … }`.
//!
//! Reading only one of them looks like a stream that connects successfully and delivers nothing —
//! the worst failure available here, because the app keeps working (sync still runs) and only
//! feels slow.
//!
//! Pure: a frame is a string in and an [`Event`] out, so every shape can be a test rather than
//! something you reproduce by asking a colleague to edit a task.

use crate::model::{ChatMessage, Comment, Project, Task, TaskList};
use crate::services::project_members::ProjectMembers;

/// A frame as it came off the wire, already split from the stream on the blank line.
pub type Frame<'a> = &'a str;

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EventKind {
    TaskCreated(Task),
    TaskUpdated(Task),
    TaskDeleted(String),
    ListCreated(TaskList),
    ListUpdated(TaskList),
    ListDeleted(String),
    CommentAdded(Comment),
    CommentUpdated(Comment),
    CommentDeleted {
        id: String,
        task_id: String,
    },
    ChatMessageCreated(ChatMessage),
    ChatMessageUpdated(ChatMessage),
    ChatMessageDeleted {
        id: String,
        channel_id: String,
    },
    AgentTyping(Typing),
    /// A message this person sent in the named channel is waiting for, being worked by, or
    /// answered by their own computer (web ADEV-1284). Only says it moved: the state is read.
    ChatComputer(String),
    /// A task changed and the event names it rather than carrying it — the web sends the lean
    /// agent shape of a task (`taskId`, `task: {…}`), which is not the task. Fetched, then applied
    /// as an update.
    TaskTouched(String),
    /// A list changed — its settings, or who is on it — and is fetched rather than taken from
    /// the event, whose row is thinner than the list (no favourite, no roster, no count).
    ListTouched(String),
    /// Who is in a project changed (web ADEV-1581), told to somebody in it, or to the person who
    /// left. The event carries ids alone, so the projects and the people are fetched.
    ProjectPeopleTouched {
        project_id: String,
        list_ids: Vec<String>,
    },
    /// The same, told to somebody who is only on this one list and cannot read the project: the
    /// list's own roster is fetched.
    ListPeopleTouched(String),
    /// What [`EventKind::ProjectPeopleTouched`] stands for once fetched.
    ProjectPeople {
        project_id: String,
        list_ids: Vec<String>,
        projects: Vec<Project>,
        /// Every project was read, so one that is not in `projects` is gone.
        whole: bool,
        /// `None` when the project is gone for this account, or when this read alone failed.
        people: Option<ProjectMembers>,
    },
    /// What [`EventKind::ListPeopleTouched`] stands for once fetched: the member read's answer.
    ListPeople {
        list_id: String,
        answer: serde_json::Value,
    },
    /// A task's thread changed and the event carries only a preview (an agent's reply).
    CommentsTouched(String),
    SettingsUpdated,
    /// The inbox has a new row, or some were cleared on any device (web ADEV-1695). Only says it
    /// moved: the inbox is fetched.
    NotificationsTouched,
    ExternalSyncRefresh,
    Connected,
    Ping,
    /// A type this build does not know. Carried rather than dropped so it can be logged once and
    /// counted, instead of looking like a parse failure.
    Unknown(String),
}

/// Read one frame.
///
/// `None` means there was nothing in it worth acting on — a comment line, a blank keep-alive, a
/// frame with no data. Not an error: SSE is full of those by design.
pub fn parse(frame: Frame<'_>) -> Option<Event> {
    let (event_type, data) = split(frame)?;
    let payload: serde_json::Value = serde_json::from_str(&data).ok()?;

    // Unnamed frames carry the type inside; named ones carry it on the `event:` line. Whichever
    // is present wins, and the inner one is preferred because a deployment that sends both agrees
    // with itself.
    let kind = payload
        .get("type")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .or(event_type)?;

    // The unnamed format nests the real payload under `data`; the named one is the payload.
    let body = payload.get("data").cloned().unwrap_or(payload);

    Some(Event {
        kind: read(&kind, body),
    })
}

/// When a frame was said, on the server's clock, and enough of what it said to know it again —
/// what [`super::catch_up`] needs, whether or not this build understands the event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub kind: String,
    pub at_ms: i64,
    /// A hash of the whole payload: a replayed event is the same bytes.
    pub says: u64,
}

/// Read a frame's [`Stamp`]. `None` for one that does not say when it was sent.
pub(crate) fn stamp(frame: Frame<'_>) -> Option<Stamp> {
    use std::hash::{DefaultHasher, Hash, Hasher};

    #[derive(serde::Deserialize)]
    struct Envelope {
        r#type: Option<String>,
        timestamp: Option<String>,
    }

    let (event_type, data) = split(frame)?;
    let envelope: Envelope = serde_json::from_str(&data).ok()?;
    let at: jiff::Timestamp = envelope.timestamp?.parse().ok()?;
    let mut says = DefaultHasher::new();
    data.hash(&mut says);
    Some(Stamp {
        kind: envelope.r#type.or(event_type)?,
        at_ms: at.as_millisecond(),
        says: says.finish(),
    })
}

/// A frame's `event:` line, if it has one, and its data. `None` when it carries no data.
fn split(frame: Frame<'_>) -> Option<(Option<String>, String)> {
    let mut event_type: Option<String> = None;
    let mut data_lines: Vec<&str> = Vec::new();

    for line in frame.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("event:") {
            event_type = Some(rest.trim().to_string());
        } else if let Some(rest) = line.strip_prefix("data:") {
            // Multi-line data is joined with newlines, which is what the spec says and what a
            // pretty-printed JSON payload needs. Trimming each line and dropping the rest is how
            // a large payload silently becomes unparseable.
            data_lines.push(rest.trim_start());
        }
    }

    if data_lines.is_empty() {
        return None;
    }
    Some((event_type, data_lines.join("\n")))
}

/// An agent starting or stopping a reply — in a list's chat, or on a task's comments.
///
/// The name is what the indicator says ("Claude is typing…"); the web sends it on the start event.
/// A typing event names a channel, a task, or both; one naming neither says nothing and is dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typing {
    pub channel_id: Option<String>,
    pub task_id: Option<String>,
    pub agent_name: Option<String>,
    pub active: bool,
}

fn read(kind: &str, body: serde_json::Value) -> EventKind {
    let id_of = |body: &serde_json::Value, field: &str| {
        body.get(field)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
    };

    match kind {
        // The web names the task (`taskId`) and carries a lean agent projection beside it, not
        // the task. Since AWTD-1040 it also carries `v1Task` — exactly what
        // `GET /api/v1/tasks/{id}` answers — which is applied as the fetch would be (AITD-444).
        // Without it the task is fetched. A body that is the task itself is read as one.
        "task_created" | "task_updated" | "task_completed" | "task_assigned"
            if body.get("taskId").is_some() =>
        {
            decoded(&body, "v1Task")
                .map(EventKind::TaskUpdated)
                .or_else(|| id_of(&body, "taskId").map(EventKind::TaskTouched))
        }
        "task_created" => decode(body).map(EventKind::TaskCreated),
        "task_updated" => decode(body).map(EventKind::TaskUpdated),
        "task_deleted" => id_of(&body, "taskId")
            .or_else(|| id_of(&body, "id"))
            .map(EventKind::TaskDeleted),
        // A list row on the stream is thinner than the list this account sees (per-person
        // favourite and view, roster, count); replacing the cached one with it lost all of those.
        // Since AWTD-1046 the event also carries `v1List`, the list `GET /api/v1/lists/{id}`
        // answers for this recipient, which is applied as the fetch would be (AITD-445).
        "list_created" | "list_updated" => decoded(&body, "v1List")
            .map(EventKind::ListUpdated)
            .or_else(|| {
                id_of(&body, "id")
                    .or_else(|| id_of(&body, "listId"))
                    .map(EventKind::ListTouched)
            }),
        "list_deleted" => id_of(&body, "listId")
            .or_else(|| id_of(&body, "id"))
            .map(EventKind::ListDeleted),
        // Who is on a list changed. Applied from `v1List` when the event carries it; fetched
        // otherwise — the member just removed gets no `v1List`, the fetch answers 403/404 and the
        // list goes.
        "list_member_added"
        | "list_member_removed"
        | "list_member_role_changed"
        | "list_admin_role_granted" => decoded(&body, "v1List")
            .map(EventKind::ListUpdated)
            .or_else(|| id_of(&body, "listId").map(EventKind::ListTouched)),
        // A guest on one list is told its `listId`; the project's people are told `listIds`.
        "project_member_added" | "project_member_updated" | "project_member_removed" => {
            match id_of(&body, "listId") {
                Some(list_id) => Some(EventKind::ListPeopleTouched(list_id)),
                None => {
                    id_of(&body, "projectId").map(|project_id| EventKind::ProjectPeopleTouched {
                        project_id,
                        list_ids: decode(body["listIds"].clone()).unwrap_or_default(),
                    })
                }
            }
        }
        // Both spellings are in the wild; they mean the same thing.
        // The web wraps the row beside the ids (`services/comment.service.ts`, the chat routes)
        // and names deletions by `commentId` / `messageId`. A bare row is read too.
        "comment_added" | "comment_created" => {
            decode(unwrap(&body, "comment", "taskId"))
                .map(EventKind::CommentAdded)
                // An agent's reply arrives as a preview with no row; the thread is fetched.
                .or_else(|| id_of(&body, "taskId").map(EventKind::CommentsTouched))
        }
        "comment_updated" => {
            decode(unwrap(&body, "comment", "taskId")).map(EventKind::CommentUpdated)
        }
        "comment_deleted" => id_of(&body, "commentId")
            .or_else(|| id_of(&body, "id"))
            .map(|id| EventKind::CommentDeleted {
                id,
                task_id: id_of(&body, "taskId").unwrap_or_default(),
            }),
        "chat_message_created" => {
            decode(unwrap(&body, "message", "channelId")).map(EventKind::ChatMessageCreated)
        }
        "chat_message_updated" => {
            decode(unwrap(&body, "message", "channelId")).map(EventKind::ChatMessageUpdated)
        }
        "chat_message_deleted" => id_of(&body, "messageId")
            .or_else(|| id_of(&body, "id"))
            .map(|id| EventKind::ChatMessageDeleted {
                id,
                channel_id: id_of(&body, "channelId").unwrap_or_default(),
            }),
        "agent_typing_start" | "agent_typing_stop" => {
            let typing = Typing {
                channel_id: id_of(&body, "channelId"),
                task_id: id_of(&body, "taskId"),
                agent_name: id_of(&body, "agentName"),
                active: kind == "agent_typing_start",
            };
            (typing.channel_id.is_some() || typing.task_id.is_some())
                .then_some(EventKind::AgentTyping(typing))
        }
        "chat_computer_updated" => id_of(&body, "channelId").map(EventKind::ChatComputer),
        "user_settings_updated" | "my_tasks_preferences_updated" | "feature_flags_updated" => {
            Some(EventKind::SettingsUpdated)
        }
        "notifications_updated" => Some(EventKind::NotificationsTouched),
        "external_sync_refresh" => Some(EventKind::ExternalSyncRefresh),
        "connected" => Some(EventKind::Connected),
        "ping" => Some(EventKind::Ping),
        _ => None,
    }
    // A payload that will not decode is the same to a reader as a type nobody knows: the next sync
    // pass carries the change either way, so it is recorded as unknown rather than thrown.
    .unwrap_or_else(|| EventKind::Unknown(kind.to_string()))
}

/// The row a wrapped event carries under `key`, given the owner id (`owner`) the envelope holds
/// and the row leaves out. The body itself when there is no such wrapper.
fn unwrap(body: &serde_json::Value, key: &str, owner: &str) -> serde_json::Value {
    let Some(row) = body.get(key).filter(|row| row.is_object()) else {
        return body.clone();
    };
    let mut row = row.clone();
    if row.get(owner).is_none() {
        if let Some(id) = body.get(owner) {
            row[owner] = id.clone();
        }
    }
    row
}

fn decode<T: serde::de::DeserializeOwned>(body: serde_json::Value) -> Option<T> {
    serde_json::from_value(body).ok()
}

/// The row the server put whole under `key` — the same one its `GET` answers — if it is there and
/// reads as one. `None` (absent, `null`, or not a row) means fetch it, as before the field existed.
fn decoded<T: serde::de::DeserializeOwned>(body: &serde_json::Value, key: &str) -> Option<T> {
    body.get(key)
        .filter(|row| row.is_object())
        .and_then(|row| decode(row.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The format the current deployment sends.
    #[test]
    fn an_unnamed_frame_carries_its_type_inside() {
        let event = parse(
            "data: {\"type\":\"task_created\",\"data\":{\"id\":\"t1\",\"title\":\"Buy milk\"}}\n\n",
        )
        .expect("parses");
        match event.kind {
            EventKind::TaskCreated(task) => assert_eq!(task.title, "Buy milk"),
            other => panic!("expected a created task, got {other:?}"),
        }
    }

    /// The format an older deployment sends. Reading only one format looks like a stream that
    /// connects and delivers nothing.
    #[test]
    fn a_named_frame_carries_its_type_on_its_own_line() {
        let event =
            parse("event: task_updated\ndata: {\"id\":\"t1\",\"title\":\"Buy oat milk\"}\n\n")
                .expect("parses");
        match event.kind {
            EventKind::TaskUpdated(task) => assert_eq!(task.title, "Buy oat milk"),
            other => panic!("expected an updated task, got {other:?}"),
        }
    }

    /// A pretty-printed payload arrives as several `data:` lines, and joining them is the only way
    /// it parses. Taking the last line is how a large event silently stops working.
    #[test]
    fn a_payload_split_over_several_data_lines_is_rejoined() {
        let event = parse("data: {\"type\":\"task_deleted\",\ndata: \"data\":{\"id\":\"t1\"}}\n\n")
            .expect("parses");
        assert_eq!(event.kind, EventKind::TaskDeleted("t1".into()));
    }

    #[test]
    fn keep_alives_and_comment_lines_are_nothing_to_act_on() {
        assert!(parse(": keep-alive\n\n").is_none());
        assert!(parse("\n\n").is_none());
        assert!(
            parse("event: ping\n\n").is_none(),
            "no data means nothing to read"
        );
    }

    /// Both spellings have been on the wire. They are the same event.
    #[test]
    fn a_comment_arrives_under_either_of_its_two_names() {
        for kind in ["comment_added", "comment_created"] {
            let frame = format!(
                "data: {{\"type\":\"{kind}\",\"data\":{{\"id\":\"c1\",\"taskId\":\"t1\"}}}}\n\n"
            );
            match parse(&frame).expect("parses").kind {
                EventKind::CommentAdded(comment) => assert_eq!(comment.id, "c1"),
                other => panic!("expected a comment, got {other:?}"),
            }
        }
    }

    #[test]
    fn typing_events_carry_their_channel_and_direction() {
        let start =
            parse("data: {\"type\":\"agent_typing_start\",\"data\":{\"channelId\":\"c1\"}}\n\n")
                .expect("parses");
        assert_eq!(
            start.kind,
            EventKind::AgentTyping(Typing {
                channel_id: Some("c1".into()),
                task_id: None,
                agent_name: None,
                active: true
            })
        );
        let stop =
            parse("data: {\"type\":\"agent_typing_stop\",\"data\":{\"channelId\":\"c1\"}}\n\n")
                .expect("parses");
        assert!(matches!(
            stop.kind,
            EventKind::AgentTyping(Typing { active: false, .. })
        ));
    }

    /// The indicator says who is typing, and a reply being written on a task's comments is typing
    /// too — the Apple apps drew both from the stream before the core carried either.
    #[test]
    fn typing_names_the_agent_and_may_be_on_a_task() {
        let start = parse(
            "data: {\"type\":\"agent_typing_start\",\"data\":{\"taskId\":\"t1\",\"agentName\":\"Claude\"}}\n\n",
        )
        .expect("parses");
        assert_eq!(
            start.kind,
            EventKind::AgentTyping(Typing {
                channel_id: None,
                task_id: Some("t1".into()),
                agent_name: Some("Claude".into()),
                active: true
            })
        );
        let nowhere =
            parse("data: {\"type\":\"agent_typing_stop\",\"data\":{}}\n\n").expect("parses");
        assert!(!matches!(nowhere.kind, EventKind::AgentTyping(_)));
    }

    /// A type from a newer server is recorded, not thrown. Whatever it was about arrives on the
    /// next sync pass.
    #[test]
    fn an_unknown_type_is_carried_so_it_can_be_counted() {
        let event = parse("data: {\"type\":\"somethingLater\",\"data\":{}}\n\n").expect("parses");
        assert_eq!(event.kind, EventKind::Unknown("somethingLater".into()));
    }

    /// A payload that will not decode is, to a reader, the same as a type nobody knows.
    #[test]
    fn a_payload_that_will_not_decode_is_unknown_rather_than_a_failure() {
        let event = parse("data: {\"type\":\"task_created\",\"data\":{\"title\":\"no id\"}}\n\n")
            .expect("parses");
        assert_eq!(event.kind, EventKind::Unknown("task_created".into()));
    }

    /// AITD-444 (web AWTD-1040): a task event carries `v1Task`, the row `GET /api/v1/tasks/{id}`
    /// answers, so it is applied as that row and nothing is fetched. `task` beside it is still the
    /// lean projection and is never the row.
    #[test]
    fn aitd_444_a_task_event_carrying_v1_task_is_that_task() {
        for kind in [
            "task_created",
            "task_updated",
            "task_completed",
            "task_assigned",
        ] {
            let frame = format!(
                "data: {{\"type\":\"{kind}\",\"data\":{{\"taskId\":\"t1\",\
                 \"task\":{{\"id\":\"t1\",\"title\":\"lean\"}},\
                 \"v1Task\":{{\"id\":\"t1\",\"title\":\"Whole\",\"assigneeId\":\"u1\"}}}}}}\n\n"
            );
            match parse(&frame).expect("parses").kind {
                EventKind::TaskUpdated(task) => {
                    assert_eq!(task.title, "Whole", "{kind}");
                    assert_eq!(task.assignee_id.as_deref(), Some("u1"), "{kind}");
                }
                other => panic!("{kind}: expected the v1 task, got {other:?}"),
            }
        }
    }

    /// AITD-444: an older server, a recipient no longer on the task's lists, or a load the server
    /// could not make — no usable `v1Task`, so the task is fetched as before.
    #[test]
    fn aitd_444_a_task_event_without_a_usable_v1_task_is_fetched() {
        for v1 in ["", ",\"v1Task\":null", ",\"v1Task\":{\"title\":\"no id\"}"] {
            let frame = format!(
                "data: {{\"type\":\"task_updated\",\"data\":{{\"taskId\":\"t1\",\
                 \"task\":{{\"id\":\"t1\",\"title\":\"lean\"}}{v1}}}}}\n\n"
            );
            assert_eq!(
                parse(&frame).expect("parses").kind,
                EventKind::TaskTouched("t1".into()),
                "{v1:?}"
            );
        }
    }

    /// AITD-445 (web AWTD-1046): list and membership events carry `v1List`, the list
    /// `GET /api/v1/lists/{id}` answers for this recipient — their own favourite and view
    /// included — so it is applied as that row and nothing is fetched.
    #[test]
    fn aitd_445_a_list_event_carrying_v1_list_is_that_list() {
        for kind in [
            "list_created",
            "list_updated",
            "list_member_added",
            "list_member_role_changed",
            "list_admin_role_granted",
            "list_member_removed",
        ] {
            let frame = format!(
                "data: {{\"type\":\"{kind}\",\"data\":{{\"listId\":\"l1\",\
                 \"v1List\":{{\"id\":\"l1\",\"name\":\"Whole\",\"isFavorite\":true}}}}}}\n\n"
            );
            match parse(&frame).expect("parses").kind {
                EventKind::ListUpdated(list) => {
                    assert_eq!(list.id, "l1", "{kind}");
                    assert_eq!(list.name, "Whole", "{kind}");
                }
                other => panic!("{kind}: expected the v1 list, got {other:?}"),
            }
        }
    }

    /// AITD-445: no usable `v1List` — an older server, a read the server could not make, or the
    /// member just removed, who can no longer see the list — so it is fetched as before. For the
    /// removed member that fetch is refused and the list goes.
    #[test]
    fn aitd_445_a_list_event_without_a_usable_v1_list_is_fetched() {
        for kind in ["list_updated", "list_member_removed"] {
            for v1 in ["", ",\"v1List\":null", ",\"v1List\":{\"name\":\"no id\"}"] {
                let frame =
                    format!("data: {{\"type\":\"{kind}\",\"data\":{{\"listId\":\"l1\"{v1}}}}}\n\n");
                assert_eq!(
                    parse(&frame).expect("parses").kind,
                    EventKind::ListTouched("l1".into()),
                    "{kind} {v1:?}"
                );
            }
        }
    }

    #[test]
    fn a_frame_that_is_not_json_is_nothing_to_act_on() {
        assert!(parse("data: not json at all\n\n").is_none());
    }
}
