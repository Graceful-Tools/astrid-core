//! Reply, Reassign & Ready: whom the comment composer offers to hand a task back to (ADEV-360,
//! ADEV-393, ADEV-399).
//!
//! Answering a question in a task's comments used to leave the task assigned to whoever answered,
//! so the agent or person who asked never got it back without a trip to the assignee picker. The
//! composer's one blue button ("like Gmail's Send & Archive") posts the reply and hands the task
//! back in one tap. This rule says when that button is offered and to whom; the clients only draw
//! it. It was mirrored by hand in astrid-ios `ReplyHandBack.swift` and astrid-web
//! `lib/reply-hand-back.ts` until ADEV-399 moved it here; the Swift tests were the specification.
//!
//! - **Only on an open task assigned to you.** Handing back something that isn't yours is
//!   reassignment, which the assignee picker already does.
//! - **The asker is the newest comment by someone else.** System lines (no author) and your own
//!   replies are skipped, so it still points at the asker after you answer. Comments are ordered
//!   by `createdAt`, oldest first; the order given breaks ties, so an untimed row keeps its place
//!   (and sorts before every timed one).
//! - **An `AGENT-HANDBACK: <mailbox>` line names the asker** as agent `ai-agent-<mailbox>`,
//!   whoever the comment is signed as: an agent posting with its owner's credentials signs as them.
//! - **The assignment counts too.** When someone else gave you the task (`assignedBy`, from the
//!   server's TaskEvent trail) and that is at least as new as the asker's comment, the task goes
//!   back to them. An agent that assigns you a task without a word is still the one to hand it to.
//! - **An agent goes back in Ready**: an agent's queue is Ready tasks assigned to it, so assigning
//!   without Ready hands it to an agent that never looks. A person keeps the column (`null`).
//!
//! Display names are the client's to resolve (a person's display name, email or id); the rule
//! falls back to the id when none is given.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::model::date;

/// The board column the hand-back writes for an agent.
pub const READY: &str = "ready";

/// Who gave the task its current assignee.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Assigner {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, rename = "isAIAgent")]
    pub is_ai_agent: bool,
}

/// One comment, flattened: replies are sent alongside their parents.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct HandBackComment {
    /// `null` for a system line.
    #[serde(default)]
    pub author_id: Option<String>,
    #[serde(default)]
    pub author_name: Option<String>,
    #[serde(default)]
    pub author_is_agent: bool,
    #[serde(default)]
    pub content: String,
    #[cfg_attr(feature = "schema", schemars(with = "Option<date::Timestamp>"))]
    #[serde(default, with = "date::optional")]
    pub created_at: Option<Timestamp>,
}

/// Everything [`target`] reads.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct HandBackInput {
    #[serde(default)]
    pub assignee_id: Option<String>,
    #[serde(default)]
    pub current_user_id: Option<String>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub comments: Vec<HandBackComment>,
    #[serde(default)]
    pub assigned_by: Option<Assigner>,
    #[cfg_attr(feature = "schema", schemars(with = "Option<date::Timestamp>"))]
    #[serde(default, with = "date::optional")]
    pub assigned_at: Option<Timestamp>,
}

/// Who the task goes back to, and the column the hand-back writes (`null` = unchanged).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct HandBackTarget {
    pub user_id: String,
    pub name: String,
    pub is_agent: bool,
    pub status_role: Option<String>,
}

impl HandBackTarget {
    fn new(user_id: &str, name: Option<&str>, is_agent: bool) -> Self {
        HandBackTarget {
            user_id: user_id.to_string(),
            name: name
                .filter(|name| !name.is_empty())
                .unwrap_or(user_id)
                .to_string(),
            is_agent,
            status_role: is_agent.then(|| READY.to_string()),
        }
    }
}

/// The target of the composer's hand-back, or `None` when it is not offered.
pub fn target(input: &HandBackInput) -> Option<HandBackTarget> {
    let me = input
        .current_user_id
        .as_deref()
        .filter(|me| !me.is_empty())?;
    if input.completed || input.assignee_id.as_deref() != Some(me) {
        return None;
    }
    // Oldest first; a stable sort keeps the given order on ties, and `None` sorts first.
    let mut ordered: Vec<&HandBackComment> = input.comments.iter().collect();
    ordered.sort_by_key(|comment| comment.created_at);
    let asked = ordered
        .iter()
        .rev()
        .find_map(|comment| asker(comment, me).map(|target| (target, comment.created_at)));

    if let Some(by) = input
        .assigned_by
        .as_ref()
        .filter(|by| !by.id.is_empty() && by.id != me)
    {
        if asked
            .as_ref()
            .is_none_or(|(_, at)| input.assigned_at >= *at)
        {
            return Some(HandBackTarget::new(
                &by.id,
                by.name.as_deref(),
                by.is_ai_agent,
            ));
        }
    }
    asked.map(|(target, _)| target)
}

/// Whom a comment counts as asking: the agent its marker names, else its author, unless that is
/// you or nobody (a system line).
fn asker(comment: &HandBackComment, me: &str) -> Option<HandBackTarget> {
    if let Some(mailbox) = crate::questions::marker_mailbox(&comment.content) {
        let id = format!("ai-agent-{mailbox}");
        if id == me {
            return None;
        }
        let name = if comment.author_id.as_deref() == Some(id.as_str()) {
            comment
                .author_name
                .clone()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| id.clone())
        } else {
            let mut chars = mailbox.chars();
            let first = chars.next().map(|c| c.to_uppercase().collect::<String>());
            format!("{}{} Agent", first.unwrap_or_default(), chars.as_str())
        };
        return Some(HandBackTarget::new(&id, Some(&name), true));
    }
    let author = comment
        .author_id
        .as_deref()
        .filter(|author| !author.is_empty() && *author != me)?;
    Some(HandBackTarget::new(
        author,
        comment.author_name.as_deref(),
        comment.author_is_agent,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "me";

    fn at(seconds: i64) -> Option<Timestamp> {
        Some(Timestamp::from_second(1_000 + seconds).unwrap())
    }

    fn comment(by: Option<&str>, name: Option<&str>, agent: bool, seconds: i64) -> HandBackComment {
        HandBackComment {
            author_id: by.map(str::to_string),
            author_name: name.map(str::to_string),
            author_is_agent: agent,
            content: "c".into(),
            created_at: at(seconds),
        }
    }

    fn input(comments: Vec<HandBackComment>) -> HandBackInput {
        HandBackInput {
            assignee_id: Some(ME.into()),
            current_user_id: Some(ME.into()),
            completed: false,
            comments,
            assigned_by: None,
            assigned_at: None,
        }
    }

    fn agent_asked() -> Vec<HandBackComment> {
        vec![
            comment(Some("ai-agent-claude"), Some("Claude Agent"), true, 0),
            comment(None, None, false, 5),
            comment(Some(ME), Some("Jon"), false, 10),
        ]
    }

    fn claude() -> Assigner {
        Assigner {
            id: "ai-agent-claude".into(),
            name: Some("Claude Agent".into()),
            is_ai_agent: true,
        }
    }

    fn claude_target() -> HandBackTarget {
        HandBackTarget {
            user_id: "ai-agent-claude".into(),
            name: "Claude Agent".into(),
            is_agent: true,
            status_role: Some("ready".into()),
        }
    }

    #[test]
    fn adev_399_an_agents_question_goes_back_to_the_agent_in_ready() {
        assert_eq!(target(&input(agent_asked())), Some(claude_target()));
    }

    #[test]
    fn adev_399_a_person_gets_it_back_without_a_column_change() {
        let got = target(&input(vec![
            comment(Some("sam"), Some("Sam"), false, 0),
            comment(Some(ME), None, false, 10),
        ]))
        .unwrap();
        assert_eq!(got.user_id, "sam");
        assert_eq!(got.name, "Sam");
        assert_eq!(got.status_role, None);
    }

    #[test]
    fn adev_399_the_newest_other_author_is_the_asker_by_time_not_position() {
        let got = target(&input(vec![
            comment(Some("sam"), Some("Sam"), false, 20),
            comment(Some("ai-agent-claude"), None, true, 0),
        ]));
        assert_eq!(got.unwrap().user_id, "sam");
    }

    #[test]
    fn adev_399_untimed_comments_keep_their_place_before_timed_ones() {
        let mut untimed = comment(Some("sam"), None, false, 0);
        untimed.created_at = None;
        let got = target(&input(vec![comment(Some("ana"), None, false, 0), untimed]));
        assert_eq!(got.unwrap().user_id, "ana");
    }

    #[test]
    fn adev_399_not_offered_on_someone_elses_task_a_done_one_or_signed_out() {
        let mut theirs = input(agent_asked());
        theirs.assignee_id = Some("sam".into());
        assert_eq!(target(&theirs), None);
        let mut done = input(agent_asked());
        done.completed = true;
        assert_eq!(target(&done), None);
        let mut nobody = input(agent_asked());
        nobody.assignee_id = None;
        nobody.current_user_id = None;
        assert_eq!(target(&nobody), None);
    }

    #[test]
    fn adev_399_not_offered_when_only_you_and_the_system_have_spoken() {
        let got = target(&input(vec![
            comment(None, None, false, 0),
            comment(Some(ME), None, false, 10),
        ]));
        assert_eq!(got, None);
    }

    #[test]
    fn adev_399_an_agent_that_assigned_it_without_a_word_gets_it_back() {
        let mut silent = input(vec![
            comment(None, None, false, 0),
            comment(Some(ME), Some("Jon"), false, 20),
        ]);
        silent.assigned_by = Some(claude());
        silent.assigned_at = at(0);
        assert_eq!(target(&silent), Some(claude_target()));
        silent.comments.clear();
        assert_eq!(target(&silent), Some(claude_target()), "no comments at all");
    }

    #[test]
    fn adev_399_whichever_came_last_wins_and_a_tie_goes_to_the_assignment() {
        let mut task = input(vec![comment(Some("sam"), Some("Sam"), false, 10)]);
        task.assigned_by = Some(claude());
        task.assigned_at = at(20);
        assert_eq!(target(&task).unwrap().user_id, "ai-agent-claude");
        task.assigned_at = at(10);
        assert_eq!(target(&task).unwrap().user_id, "ai-agent-claude");
        task.assigned_at = at(0);
        assert_eq!(target(&task).unwrap().user_id, "sam");
    }

    #[test]
    fn adev_399_assigning_it_to_yourself_is_not_someone_to_hand_back_to() {
        let mut task = input(vec![comment(Some(ME), None, false, 0)]);
        task.assigned_by = Some(Assigner {
            id: ME.into(),
            name: Some("Jon".into()),
            is_ai_agent: false,
        });
        task.assigned_at = at(0);
        assert_eq!(target(&task), None);
    }

    #[test]
    fn adev_399_an_agent_question_signed_with_your_name_goes_back_to_the_agent() {
        let mut asked = comment(Some(ME), Some("Jon"), false, 0);
        asked.content = "**Decision:** Which?\n\n- **1.** This\n\nAGENT-HANDBACK: claude".into();
        let got = target(&input(vec![asked, comment(Some(ME), None, false, 10)]));
        assert_eq!(got, Some(claude_target()));
    }

    #[test]
    fn adev_399_a_marker_naming_you_is_your_own_comment() {
        let mut task = input(Vec::new());
        task.assignee_id = Some("ai-agent-codex".into());
        task.current_user_id = Some("ai-agent-codex".into());
        let mut mine = comment(Some("sam"), None, false, 10);
        mine.content = "AGENT-HANDBACK: codex".into();
        task.comments = vec![comment(Some("ana"), Some("Ana"), false, 0), mine];
        assert_eq!(target(&task).unwrap().user_id, "ana");
    }

    #[test]
    fn adev_399_a_name_falls_back_to_the_id() {
        let got = target(&input(vec![comment(Some("sam"), Some(""), false, 0)])).unwrap();
        assert_eq!(got.name, "sam");
    }
}
