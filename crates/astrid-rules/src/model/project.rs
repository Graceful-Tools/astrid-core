//! Projects — the status boards.
//!
//! Ported from `astrid-ios/Astrid App/Models/Project.swift`.
//!
//! A board exists when `project_id` is set on a [`TaskList`]. The project holds the shared
//! metadata and members; its `lists` array contains both regular (domain) lists and status lists,
//! one per board column. Inbox and Done stay virtual columns derived from task state and are never
//! stored.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::date;
use super::list::TaskList;
use super::user::User;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    /// The prefix this project's task identifiers carry — `AWTD` in `AWTD-1007`.
    ///
    /// Unique across astrid.cc, and `None` for a project made before identifiers existed. The
    /// server is the only minter; this is read so a client knows which keys the reader can see,
    /// which is what decides whether `AWTD-1007` in a comment becomes a link
    /// ([`crate::identifier::find_links`], task 5f3453e2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<User>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<ProjectMember>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lists: Option<Vec<TaskList>>,
    /// The board's own columns, and renames of the three defaults.
    ///
    /// Free-form JSON on the wire, and read rather than typed: an entry a newer web writes must not
    /// stop a board drawing. [`crate::board::parse_custom_states`] is the only place that reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_states: Option<serde_json::Value>,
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
}

impl Project {
    pub fn display_color(&self) -> &str {
        self.color
            .as_deref()
            .filter(|c| !c.trim().is_empty())
            .unwrap_or("#3b82f6")
    }

    /// What a project is called wherever it is listed: its name, else its key, else empty.
    pub fn display_name(&self) -> &str {
        Some(self.name.as_str())
            .filter(|name| !name.is_empty())
            .or(self.key.as_deref())
            .unwrap_or_default()
    }

    /// The board's columns, in the order the server gave them, excluding the domain lists that
    /// merely belong to the project.
    pub fn status_lists(&self) -> Vec<&TaskList> {
        self.lists
            .iter()
            .flatten()
            .filter(|list| list.is_status_list())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectMember {
    /// Omitted by the embedded member arrays, like [`super::list::ListMember`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub user_id: String,
    #[serde(default)]
    pub role: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,
}

impl ProjectMember {
    pub fn identity(&self) -> &str {
        self.id.as_deref().unwrap_or(&self.user_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_column_is_a_status_list_and_a_domain_list_is_not() {
        let project: Project = serde_json::from_str(
            r#"{"id":"p1","name":"Launch","lists":[
                 {"id":"l1","name":"Ready","listType":"status","statusRole":"ready"},
                 {"id":"l2","name":"Marketing","listType":"regular"}
               ]}"#,
        )
        .expect("decodes");
        let columns: Vec<&str> = project
            .status_lists()
            .into_iter()
            .map(|l| l.id.as_str())
            .collect();
        assert_eq!(columns, vec!["l1"]);
    }

    #[test]
    fn a_project_needs_only_an_id() {
        let project: Project = serde_json::from_str(r#"{"id":"p1"}"#).expect("decodes");
        assert_eq!(project.display_color(), "#3b82f6");
        assert!(project.status_lists().is_empty());
    }

    #[test]
    fn an_embedded_member_without_an_id_is_keyed_by_its_user() {
        let member: ProjectMember =
            serde_json::from_str(r#"{"userId":"u1","role":"admin"}"#).expect("decodes");
        assert_eq!(member.identity(), "u1");
    }
}
