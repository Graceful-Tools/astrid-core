//! Stuck task escalation, as a board draws it (ADEV-513; astrid-web
//! `docs/specs/STUCK_TASK_ESCALATION.md`, `lib/task-attention.ts`).
//!
//! The server puts a task that keeps failing in front of a person: it moves it to the Inbox,
//! assigns it to the board's escalation target and records why (`attentionReason`,
//! `attentionAt`). A client draws that as a line under the card title and floats the card to the
//! top of the Inbox. Web and iOS each wrote the rule; Android was the third client, so it lives
//! here, and a client holds none of it. The words are the client's to format; the age is not: a
//! board row's `attention` carries it as `ageLabel` ([`age_label`] against the answer's `now`,
//! ADEV-675), so no client re-implements it.

use jiff::Timestamp;

use crate::model::Task;

/// The reasons this core knows, as web's `TASK_ATTENTION_REASONS` lists them. `agent_question` is
/// an agent's hand-back to a person (ADEV-505 on web, ADEV-516 here). A reason a newer server adds
/// draws nothing here until the core is taught it, which is the safe way to be old.
pub const REASONS: [&str; 3] = ["agent_stalled", "agent_wake_capped", "agent_question"];

/// What a card says about why it is in front of a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attention {
    pub reason: &'static str,
    /// When the server set it, or `None` when the row carries no time.
    pub at: Option<Timestamp>,
}

/// The lanes a card can ask for a person in: the Inbox (no status), and Ready for an agent's
/// handover (ADEV-647 on web, ADEV-648 here).
fn asks_in_lane(status_role: Option<&str>) -> bool {
    matches!(status_role, None | Some("ready"))
}

/// The attention a card shows, or `None`. Answers only for an open Inbox or Ready card (not
/// completed) with a reason this core knows: the server clears the fields when a task moves on, and
/// this guard means a row some other write moved without clearing them draws nothing.
pub fn task_attention(task: &Task) -> Option<Attention> {
    if task.completed || !asks_in_lane(task.status_role.as_deref()) {
        return None;
    }
    let reason = task.attention_reason.as_deref()?;
    let reason = REASONS.iter().find(|known| **known == reason)?;
    Some(Attention {
        reason,
        at: task.attention_at,
    })
}

/// Inbox cards that need the viewer first: attention cards, newest first, ahead of the rest, whose
/// order is kept. Not a sort of the whole column, so the list's own order still decides
/// everything else. A card with no time goes after the ones that have one.
pub fn float_attention_first(cards: Vec<&Task>) -> Vec<&Task> {
    let (mut flagged, rest): (Vec<&Task>, Vec<&Task>) = cards
        .into_iter()
        .partition(|card| task_attention(card).is_some());
    if flagged.is_empty() {
        return rest;
    }
    // Stable, so two cards set in the same instant keep their order.
    flagged.sort_by_key(|card| std::cmp::Reverse(card.attention_at));
    flagged.extend(rest);
    flagged
}

/// How long ago, as a card says it: whole days `3d`, else whole hours `5h`, else minutes, at least
/// `1m`. An instant in the future reads as `1m`.
pub fn age_label(from: Timestamp, now: Timestamp) -> String {
    let seconds = (now.as_second() - from.as_second()).max(0);
    let days = seconds / 86_400;
    if days >= 1 {
        return format!("{days}d");
    }
    let hours = seconds / 3_600;
    if hours >= 1 {
        return format!("{hours}h");
    }
    format!("{}m", (seconds / 60).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn task(value: serde_json::Value) -> Task {
        let mut base = json!({ "id": "t", "title": "t" });
        for (key, field) in value.as_object().expect("an object") {
            base[key] = field.clone();
        }
        serde_json::from_value(base).expect("a task")
    }

    fn stalled(extra: serde_json::Value) -> Task {
        let mut base = json!({ "attentionReason": "agent_stalled",
                               "attentionAt": "2026-11-30T12:00:00Z" });
        for (key, field) in extra.as_object().expect("an object") {
            base[key] = field.clone();
        }
        task(base)
    }

    fn ids(cards: &[&Task]) -> Vec<String> {
        cards.iter().map(|card| card.id.clone()).collect()
    }

    #[test]
    fn adev513_an_open_inbox_card_with_a_known_reason_has_attention() {
        let attention = task_attention(&stalled(json!({}))).expect("attention");
        assert_eq!(attention.reason, "agent_stalled");
        assert_eq!(attention.at, "2026-11-30T12:00:00Z".parse().ok());
        let capped = task(json!({ "attentionReason": "agent_wake_capped" }));
        assert_eq!(task_attention(&capped).expect("attention").at, None);
    }

    #[test]
    fn adev516_an_agents_question_is_attention_and_floats() {
        let question = task(json!({ "id": "q", "attentionReason": "agent_question",
                                    "attentionAt": "2026-12-01T19:22:37Z" }));
        assert_eq!(
            task_attention(&question).expect("attention").reason,
            "agent_question"
        );
        let plain = task(json!({ "id": "a" }));
        assert_eq!(
            ids(&float_attention_first(vec![&plain, &question])),
            ["q", "a"]
        );
    }

    #[test]
    fn adev513_a_completed_card_has_none() {
        assert_eq!(task_attention(&stalled(json!({ "completed": true }))), None);
    }

    #[test]
    fn adev513_a_card_in_a_working_lane_has_none() {
        for role in ["doing", "waiting"] {
            assert_eq!(
                task_attention(&stalled(json!({ "statusRole": role }))),
                None
            );
        }
    }

    #[test]
    fn adev648_a_ready_card_handed_to_a_person_has_attention() {
        let ready = task(
            json!({ "statusRole": "ready", "attentionReason": "agent_question",
                                 "attentionAt": "2026-12-07T00:00:00Z" }),
        );
        assert_eq!(
            task_attention(&ready).expect("attention").reason,
            "agent_question"
        );
        let done = task(json!({ "statusRole": "ready", "completed": true,
                                "attentionReason": "agent_question" }));
        assert_eq!(task_attention(&done), None);
    }

    #[test]
    fn adev513_an_unknown_or_missing_reason_has_none() {
        assert_eq!(
            task_attention(&stalled(json!({ "attentionReason": "something_newer" }))),
            None
        );
        assert_eq!(task_attention(&task(json!({}))), None);
    }

    #[test]
    fn adev513_attention_cards_float_newest_first_and_the_rest_keep_their_order() {
        let cards = [
            task(json!({ "id": "a" })),
            stalled(json!({ "id": "old", "attentionAt": "2026-11-29T00:00:00Z" })),
            task(json!({ "id": "b" })),
            stalled(json!({ "id": "new", "attentionAt": "2026-11-30T00:00:00Z" })),
            stalled(json!({ "id": "undated", "attentionAt": null })),
        ];
        let floated = float_attention_first(cards.iter().collect());
        assert_eq!(ids(&floated), ["new", "old", "undated", "a", "b"]);
    }

    #[test]
    fn adev513_no_attention_leaves_the_order_alone() {
        let cards = [task(json!({ "id": "b" })), task(json!({ "id": "a" }))];
        assert_eq!(
            ids(&float_attention_first(cards.iter().collect())),
            ["b", "a"]
        );
    }

    #[test]
    fn adev513_age_is_days_then_hours_then_at_least_a_minute() {
        let at = |seconds: i64| Timestamp::from_second(seconds).expect("an instant");
        let from = at(1_000_000);
        assert_eq!(age_label(from, at(1_000_000 + 3 * 86_400 + 5)), "3d");
        assert_eq!(age_label(from, at(1_000_000 + 5 * 3_600 + 59)), "5h");
        assert_eq!(age_label(from, at(1_000_000 + 7 * 60)), "7m");
        assert_eq!(age_label(from, at(1_000_000 + 3)), "1m");
        assert_eq!(age_label(from, at(1_000_000 - 500)), "1m");
    }
}
