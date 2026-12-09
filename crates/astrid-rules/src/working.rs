//! Who is working a Doing task, as a board row draws it (ADEV-677; astrid-web ADEV-676 serves
//! `working`, `docs/AGENT_CLAIM_API.md`).
//!
//! A row carries `working: { agentName, device, session, sessionUrl, ageLabel, live }`. The age
//! is the core's ([`crate::attention::age_label`] against the answer's `now`), so no client
//! re-implements it; the words around it (`waiting to land`) are the client's, as they are for
//! attention. A client draws `agentName · device · ageLabel`, with the session as secondary text
//! or a link, and says it is waiting to land when `live` is false.

use jiff::Timestamp;

use crate::model::Task;

/// What a Doing card says about who is on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingLabel {
    /// The agent's name without its trailing `Agent`: `Claude`, `GitHub Copilot`.
    pub agent_name: String,
    pub device: Option<String>,
    pub session: Option<String>,
    pub session_url: Option<String>,
    /// How long since the claim began; `None` when the server sent no time.
    pub age: Option<String>,
    /// False once the session is over and the work waits to land (PR open, run ended).
    pub live: bool,
    /// The pickup comment a card opens (ADEV-734); `None` when the server sent none.
    pub comment_id: Option<String>,
}

/// The agent's name as a card says it: `Claude Agent` is `Claude`.
fn short_name(name: &str) -> String {
    let name = name.trim();
    match name.strip_suffix(" Agent") {
        Some(rest) if !rest.trim().is_empty() => rest.trim().to_string(),
        _ => name.to_string(),
    }
}

/// A non-empty, trimmed label, or `None`.
fn label(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// The working label for a card, or `None`. Answers only for an open Doing task whose `working`
/// names an agent: the server clears it when the task moves on, and this guard means a row some
/// other write moved without clearing it draws nothing.
pub fn task_working(task: &Task, now: Timestamp) -> Option<WorkingLabel> {
    if task.completed || task.status_role.as_deref() != Some("doing") {
        return None;
    }
    let working = task.working.as_ref()?;
    // The served `agentName` (ADEV-723) first, then the `agent` object's name, then its email.
    let agent = working.agent.as_ref();
    let agent_name = working
        .agent_name
        .as_deref()
        .or_else(|| agent.and_then(|agent| agent.name.as_deref()))
        .map(short_name)
        .filter(|name| !name.is_empty())
        .or_else(|| {
            agent
                .and_then(|agent| agent.email.as_deref())
                .map(str::trim)
                .filter(|email| !email.is_empty())
                .map(str::to_string)
        })?;
    Some(WorkingLabel {
        agent_name,
        device: label(&working.device),
        session: label(&working.session),
        session_url: label(&working.session_url),
        age: working
            .since
            .map(|since| crate::attention::age_label(since, now)),
        live: working.live,
        comment_id: label(&working.comment_id),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doing(working: serde_json::Value) -> Task {
        serde_json::from_value(json!({
            "id": "t", "title": "t", "statusRole": "doing", "working": working
        }))
        .expect("a task")
    }

    fn now() -> Timestamp {
        "2026-12-08T13:00:00Z".parse().expect("a time")
    }

    /// The shape astrid-web serves since ADEV-733 (`lib/tasks/v1-task-working.ts`): a flat
    /// `agentName`, no `agent` object. Before ADEV-723 the whole task failed to decode.
    #[test]
    fn adev_723_the_served_shape_decodes_and_names_the_agent() {
        let task = doing(json!({
            "agentName": "Claude Agent", "device": "Mac", "session": "pid 19944",
            "sessionUrl": null, "since": "2026-12-08T12:46:00Z", "live": true,
            "heartbeatAt": "2026-12-08T12:59:00Z", "commentId": "cmxfr1m9i"
        }));
        let label = task_working(&task, now()).expect("working");
        assert_eq!(label.agent_name, "Claude");
        assert_eq!(label.age.as_deref(), Some("14m"));
        assert_eq!(label.comment_id.as_deref(), Some("cmxfr1m9i"));
        assert!(label.live);
    }

    /// A `working` this build cannot read is dropped, never the task carrying it.
    #[test]
    fn adev_723_an_unreadable_working_never_fails_the_task() {
        let task = doing(json!({ "live": "yes", "since": 42 }));
        assert_eq!(task.title, "t");
        assert_eq!(task_working(&task, now()), None);
    }

    #[test]
    fn adev_677_a_live_cloud_claim_says_agent_device_and_age() {
        let task = doing(json!({
            "agent": { "id": "ai-agent-claude", "name": "Claude Agent", "email": "claude@astrid.cc" },
            "device": "cloud", "session": "run 47754312566 · slot 2",
            "sessionUrl": "https://github.com/Graceful-Tools/astrid-web/actions/runs/47754312566",
            "since": "2026-12-08T12:46:00Z", "live": true, "heartbeatAt": "2026-12-08T12:59:00Z"
        }));
        let label = task_working(&task, now()).expect("working");
        assert_eq!(label.agent_name, "Claude");
        assert_eq!(label.device.as_deref(), Some("cloud"));
        assert_eq!(label.session.as_deref(), Some("run 47754312566 · slot 2"));
        assert_eq!(label.age.as_deref(), Some("14m"));
        assert!(label.live);
    }

    #[test]
    fn adev_734_the_pickup_comment_id_reaches_the_label() {
        let task = doing(json!({
            "agent": { "id": "a", "name": "Claude Agent" }, "commentId": " c123 "
        }));
        let label = task_working(&task, now()).expect("working");
        assert_eq!(label.comment_id.as_deref(), Some("c123"));
        let task = doing(json!({ "agent": { "id": "a", "name": "Claude Agent" } }));
        assert_eq!(
            task_working(&task, now()).expect("working").comment_id,
            None
        );
    }

    #[test]
    fn adev_677_a_claim_with_no_device_or_time_keeps_what_it_has() {
        let task = doing(json!({ "agent": { "id": "a", "name": "GitHub Copilot Agent" } }));
        let label = task_working(&task, now()).expect("working");
        assert_eq!(label.agent_name, "GitHub Copilot");
        assert_eq!(label.device, None);
        assert_eq!(label.age, None);
        assert!(!label.live);
    }

    #[test]
    fn adev_677_only_an_open_doing_card_draws_working() {
        let mut task = doing(json!({ "agent": { "id": "a", "name": "Claude Agent" } }));
        task.status_role = Some("ready".into());
        assert_eq!(task_working(&task, now()), None);
        task.status_role = Some("doing".into());
        task.completed = true;
        assert_eq!(task_working(&task, now()), None);
    }

    #[test]
    fn adev_677_an_agent_with_no_name_falls_back_to_its_email() {
        let task = doing(json!({ "agent": { "id": "a", "email": "claude@astrid.cc" } }));
        let label = task_working(&task, now()).expect("working");
        assert_eq!(label.agent_name, "claude@astrid.cc");
    }
}
