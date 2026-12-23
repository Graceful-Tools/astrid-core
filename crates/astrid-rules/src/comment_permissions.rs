//! Who may edit or delete a comment (ADEV-1022, from ADEV-1016 row W7).
//!
//! Web decided this in `lib/comment-permissions.ts`, beside the server routes, and its comment
//! menu showed Delete to the author only while the server also accepted the task's creator and
//! assignee and anyone who manages a list the task sits on. A client asking the core cannot offer
//! a button the server refuses, or hide one it allows.
//!
//! - **Edit is the author's alone.** A manager may remove a comment they object to, but nobody
//!   puts words in someone else's mouth. A system comment has no author, so no editor.
//! - **Delete is wider**: the author, the task's creator, its assignee, and anyone who
//!   [manages](crate::permissions::can_manage_list) a list the task is on. A system comment
//!   falls through to the task and list clauses.

use serde::{Deserialize, Serialize};

use crate::permissions::{can_manage_list, ListAccess};

/// What the person may do with one comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct CommentAccess {
    pub can_edit: bool,
    pub can_delete: bool,
}

/// The task the comment is on, as far as the decision reads it.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct CommentTask {
    #[serde(default)]
    pub creator_id: Option<String>,
    #[serde(default)]
    pub assignee_id: Option<String>,
    /// Every list the task is on, in the wire shape [`ListAccess`] reads.
    #[serde(default)]
    pub lists: Vec<ListAccess>,
}

/// May `user_id` edit and delete a comment by `author_id` (none for a system comment)?
pub fn access(user_id: &str, author_id: Option<&str>, task: &CommentTask) -> CommentAccess {
    let is_author = author_id == Some(user_id);
    let responsible =
        task.creator_id.as_deref() == Some(user_id) || task.assignee_id.as_deref() == Some(user_id);
    CommentAccess {
        can_edit: is_author,
        can_delete: is_author
            || responsible
            || task.lists.iter().any(|list| can_manage_list(user_id, list)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(owner: &str, members: &[(&str, &str)]) -> ListAccess {
        let members: Vec<_> = members
            .iter()
            .map(|(id, role)| serde_json::json!({ "userId": id, "role": role }))
            .collect();
        serde_json::from_value(serde_json::json!({ "ownerId": owner, "listMembers": members }))
            .expect("a list")
    }

    fn task() -> CommentTask {
        CommentTask {
            creator_id: Some("creator".into()),
            assignee_id: Some("assignee".into()),
            lists: vec![list("owner", &[("boss", "admin"), ("pal", "member")])],
        }
    }

    #[test]
    fn adev_1022_delete_is_offered_to_everyone_the_server_allows() {
        for who in ["author", "creator", "assignee", "owner", "boss"] {
            assert!(access(who, Some("author"), &task()).can_delete, "{who}");
        }
        for who in ["pal", "stranger"] {
            assert!(!access(who, Some("author"), &task()).can_delete, "{who}");
        }
    }

    #[test]
    fn adev_1022_edit_is_the_authors_alone() {
        assert!(access("author", Some("author"), &task()).can_edit);
        for who in ["creator", "assignee", "owner", "boss"] {
            assert!(!access(who, Some("author"), &task()).can_edit, "{who}");
        }
    }

    #[test]
    fn adev_1022_a_system_comment_has_no_editor_but_managers_may_delete_it() {
        assert!(!access("author", None, &task()).can_edit);
        assert!(access("boss", None, &task()).can_delete);
        assert!(!access("stranger", None, &task()).can_delete);
    }
}
