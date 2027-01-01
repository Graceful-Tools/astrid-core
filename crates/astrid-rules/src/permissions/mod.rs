//! Who may do what to a list, and to the tasks in it.
//!
//! Canonical: this module, as the rules door's `listAccess` (astrid-web ADEV-304; web asks it and
//! keeps no rule of its own). Locked by `contracts/fixtures/permissions.json`, generated here by
//! `cargo xtask gen-core-contracts` from `crates/xtask/src/permissions_cases.json`.
//!
//! Two rules govern every function here, and both come from rule 8 in README.md — the shell
//! decides nothing:
//!
//! - **The shell never compares a role string.** It asks a question — "may this person delete this
//!   list?" — and renders the answer. A `role == "admin"` written in XAML is the shape of bug where
//!   a control appears for someone who cannot use it, which is exactly what happened on Mac before
//!   `ListPermissions.swift` existed (task da56d096).
//! - **It answers from whatever the caller can see.** Web also derives a role from the list's
//!   project (its owner, its members, and — for a board's status lists — membership of a sibling
//!   list) and from two legacy denormalised arrays, `admins` and `members`. Those are optional
//!   inputs here: astrid-web's server loads them and decides through this crate (AWTD-1061). They
//!   are not on the wire shape a client receives, so a client that sends none of them gets the
//!   answers it always got — see `docs/CONTRACTS.md` §5 for what that still costs a client.
//!
//! The server decides for real on every request. These functions decide what to *offer*, and being
//! wrong in either direction is a bug: too generous and the user gets a 403 from a button we drew,
//! too stingy and a collaborator silently loses their job with no error to explain it.

use serde::{Deserialize, Serialize};

/// Privacy value that opens a list to people with no membership.
///
/// Compared case-sensitively, matching web. Role strings are *not* — see [`normalized_role`] —
/// because roles are free text that has been written inconsistently, while privacy is a database
/// enum that has only ever been uppercase.
const PRIVACY_PUBLIC: &str = "PUBLIC";

/// The `listType` of a board's status list (a column). Compared exactly, as web compares it.
const LIST_TYPE_STATUS: &str = "status";

/// Public lists whose viewers may add tasks. Any other value, including absent, behaves as
/// `copy_only`.
const PUBLIC_TYPE_COLLABORATIVE: &str = "collaborative";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ListRole {
    Owner,
    Admin,
    Member,
    Viewer,
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct UserRef {
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ListMembership {
    pub user_id: String,
    /// Optional because presence in the list IS membership; the role only refines what it allows.
    /// A row with a missing or unrecognised role must never revoke access.
    #[serde(default)]
    pub role: Option<String>,
    /// Some payloads carry the resolved user but a stale `user_id`.
    #[serde(default)]
    pub user: Option<UserRef>,
}

/// The part of a list that decides access.
///
/// A subset of the wire shape rather than the whole list: keeping it small means a caller cannot
/// accidentally make a permission decision depend on the list's colour, and it can be built from
/// any payload that carries these fields.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ListAccess {
    /// Defaulted so a list payload missing it decodes rather than failing: an empty owner matches
    /// nobody, which is the safe answer.
    #[serde(default)]
    pub owner_id: String,
    /// Checked as well as `owner_id`: some payloads carry the relation and a different id, and web
    /// treats either as ownership. A client comparing only `owner_id` locks the real owner out.
    #[serde(default)]
    pub owner: Option<UserRef>,
    /// Defaulted to private for the same reason: a list whose privacy is missing is not public.
    #[serde(default = "private")]
    pub privacy: String,
    #[serde(default)]
    pub public_list_type: Option<String>,
    #[serde(default)]
    pub list_members: Vec<ListMembership>,
    /// `"status"` for a board's status list, which alone inherits access from its siblings (see
    /// [`ProjectAccess::lists`]). Anything else, or absent, is an ordinary list.
    #[serde(default)]
    pub list_type: Option<String>,
    /// Legacy denormalised admins. Server-only: no client receives it. Grants admin, after an
    /// admin membership and before a plain one.
    #[serde(default)]
    pub admins: Option<Vec<UserRef>>,
    /// Legacy denormalised members, the sibling of `admins`. Grants member, after list membership.
    #[serde(default)]
    pub members: Option<Vec<UserRef>>,
    /// The project the list belongs to, with the membership that cascades from it. Server-only.
    /// Absent means the caller did not load it, which can only ever under-grant.
    #[serde(default)]
    pub project: Option<ProjectAccess>,
}

/// The part of a list's project that decides access to the list — what astrid-web's
/// `PROJECT_ACCESS_INCLUDE` loads.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectAccess {
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub members: Option<Vec<ProjectMembership>>,
    /// The project's lists with their members. Read only for a status list: a member of any list
    /// on the board may work its columns (astrid-web task 142e4dd9).
    #[serde(default)]
    pub lists: Option<Vec<ProjectList>>,
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectMembership {
    pub user_id: String,
    /// Optional for the same reason as [`ListMembership::role`]: membership is presence.
    #[serde(default)]
    pub role: Option<String>,
    /// Set when this row is an agent (ADEV-1682). Access is the same with or without it: an agent
    /// reaches the project's lists as a person does. [`crate::project_people`] reads it to say who
    /// may add it, change it and take it out.
    #[serde(default)]
    pub agent: Option<ProjectAgent>,
}

/// Whose an agent in a project is (ADEV-1682). With neither field nobody can say, and then nobody
/// may add it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectAgent {
    /// One of the built-in agents, which belong to nobody.
    #[serde(default)]
    pub shared: bool,
    /// The person a personal agent belongs to. It wins over `shared`.
    #[serde(default)]
    pub owner_id: Option<String>,
}

impl ProjectAgent {
    /// What the server's record of an account says: nothing for a person, and for an agent, whose it
    /// is. Only a personal agent's record carries `agent`.
    pub fn of(user: &crate::model::User) -> Option<Self> {
        user.is_agent().then(|| ProjectAgent {
            shared: user.agent.is_none(),
            owner_id: user
                .agent
                .as_ref()
                .and_then(|agent| agent.owner.as_ref())
                .map(|owner| owner.id.clone()),
        })
    }

    /// The person it belongs to, when it is a personal agent and we know whose.
    pub fn owner(&self) -> Option<&str> {
        self.owner_id.as_deref().filter(|owner| !owner.is_empty())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectList {
    #[serde(default)]
    pub list_members: Option<Vec<ProjectListMember>>,
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectListMember {
    pub user_id: String,
}

fn private() -> String {
    "PRIVATE".to_string()
}

/// Every answer about one person and one list, for a shell that asks them all at once — see
/// [`crate::rules`]. `can_edit_task` is for a task by `task_creator_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Access {
    pub role: Option<ListRole>,
    pub can_view: bool,
    pub can_edit_tasks: bool,
    pub has_explicit_role: bool,
    pub can_manage: bool,
    pub can_manage_members: bool,
    pub can_delete: bool,
    pub can_edit_task: bool,
    pub can_set_default_view: bool,
}

impl Access {
    /// Nobody signed in: no access to anything.
    pub const NONE: Access = Access {
        role: None,
        can_view: false,
        can_edit_tasks: false,
        has_explicit_role: false,
        can_manage: false,
        can_manage_members: false,
        can_delete: false,
        can_edit_task: false,
        can_set_default_view: false,
    };

    pub fn of(user_id: &str, task_creator_id: Option<&str>, list: &ListAccess) -> Access {
        Access {
            role: role_in_list(user_id, list),
            can_view: can_view_list(user_id, list),
            can_edit_tasks: can_edit_tasks(user_id, list),
            has_explicit_role: has_explicit_list_role(user_id, list),
            can_manage: can_manage_list(user_id, list),
            can_manage_members: can_manage_members(user_id, list),
            can_delete: can_delete_list(user_id, list),
            can_edit_task: can_edit_task(user_id, task_creator_id, list),
            can_set_default_view: can_set_list_default_view(user_id, list),
        }
    }
}

/// The part of a list that decides access.
///
/// Built here rather than by the caller so no code path can construct one that leaves out
/// `list_members` and quietly resolves every collaborator to no access.
///
/// The model is the client's wire shape, which carries no project or legacy arrays, so those stay
/// absent; `list_type` is carried because the model has it, and alone it changes nothing. Whether
/// somebody may change or add a **task** is asked with the project joined: [`access_in`].
pub fn access_of(list: &crate::model::TaskList) -> ListAccess {
    use crate::model::Privacy;
    ListAccess {
        owner_id: list.owner_id.clone().unwrap_or_default(),
        owner: list.owner.as_ref().map(|owner| UserRef {
            id: owner.id.clone(),
        }),
        privacy: list
            .privacy
            .map(|privacy| match privacy {
                Privacy::Private => "PRIVATE",
                Privacy::Shared => "SHARED",
                Privacy::Public => "PUBLIC",
            })
            .unwrap_or("PRIVATE")
            .to_string(),
        public_list_type: list.public_list_type.clone(),
        list_members: list
            .list_members
            .iter()
            .flatten()
            .map(|member| ListMembership {
                user_id: member.user_id.clone(),
                role: Some(member.role.clone()),
                user: member.user.as_ref().map(|user| UserRef {
                    id: user.id.clone(),
                }),
            })
            .collect(),
        list_type: list.list_type.clone(),
        admins: None,
        members: None,
        project: None,
    }
}

/// [`access_of`], with the list's project joined from `projects` (ADEV-1507).
///
/// What the server decides a change to an existing **task** by, and adding one to the list
/// (ADEV-1514), so what [`can_edit_task`] and [`can_edit_tasks`] are asked with. A project's people hold no seat on its lists, and without the join they are refused work
/// the server accepts. A project that is not in `projects` leaves the answer as [`access_of`]'s,
/// which can only under-grant.
///
/// **Managing a list's people and its settings is asked with it too** (ADEV-1579, ADEV-1625; rows A6
/// to A8 of `project-people.json`): a project's owner and admins are admins of every list in it, and
/// the server's member routes and `PUT /api/v1/lists/{id}` load the project to say so. Moving a list
/// between projects is not: that reads the list's own seats, by [`access_of`] (D68).
///
/// It is **not the status-list cascade.** The project's sibling lists are left out: a task on a board
/// sits on its column as well as its list, so a read-only seat on the list would become a member's on
/// the column, and edit the task through it.
pub fn access_in(list: &crate::model::TaskList, projects: &[crate::model::Project]) -> ListAccess {
    let project = list
        .project_id
        .as_deref()
        .and_then(|id| projects.iter().find(|project| project.id == id));
    ListAccess {
        project: project.map(|project| ProjectAccess {
            owner_id: project
                .owner_id
                .clone()
                .or_else(|| project.owner.as_ref().map(|owner| owner.id.clone())),
            members: project.members.as_ref().map(|members| {
                members
                    .iter()
                    .map(|member| ProjectMembership {
                        user_id: member.user_id.clone(),
                        role: Some(member.role.clone()),
                        agent: member.user.as_ref().and_then(ProjectAgent::of),
                    })
                    .collect()
            }),
            lists: None,
        }),
        ..access_of(list)
    }
}

impl ListAccess {
    fn is_public(&self) -> bool {
        self.privacy == PRIVACY_PUBLIC
    }

    fn is_public_collaborative(&self) -> bool {
        self.is_public() && self.public_list_type.as_deref() == Some(PUBLIC_TYPE_COLLABORATIVE)
    }

    /// A public list that is not collaborative — including one with no type set at all, which is
    /// the default and the overwhelmingly common case.
    fn is_public_copy_only(&self) -> bool {
        self.is_public() && !self.is_public_collaborative()
    }

    fn membership_of(&self, user_id: &str) -> Option<&ListMembership> {
        self.list_members
            .iter()
            .find(|m| m.user_id == user_id || m.user.as_ref().is_some_and(|u| u.id == user_id))
    }

    fn is_status_list(&self) -> bool {
        self.list_type.as_deref() == Some(LIST_TYPE_STATUS)
    }
}

fn names(refs: Option<&Vec<UserRef>>, user_id: &str) -> bool {
    refs.is_some_and(|refs| refs.iter().any(|r| r.id == user_id))
}

/// The role a user derives from the list's project, or `None`.
///
/// The project owner is deliberately an **admin** here, never the owner: owner is the one role
/// that may delete a list, and owning the project must not grant the power to delete a list
/// somebody else owns and merely attached to it.
fn project_role(user_id: &str, list: &ListAccess) -> Option<ListRole> {
    let project = list.project.as_ref()?;

    if project.owner_id.as_deref() == Some(user_id) {
        return Some(ListRole::Admin);
    }

    if let Some(membership) = project
        .members
        .iter()
        .flatten()
        .find(|m| m.user_id == user_id)
    {
        // Same casing tolerance as list membership.
        let is_admin = membership
            .role
            .as_ref()
            .is_some_and(|role| role.to_lowercase() == "admin");
        return Some(if is_admin {
            ListRole::Admin
        } else {
            ListRole::Member
        });
    }

    // A board's status lists are its shared vocabulary: anyone who can work a list on the board
    // must be able to use its columns (astrid-web task 142e4dd9). Status lists only — applying it
    // to ordinary lists would mean sharing one list in a project silently shares its siblings.
    if list.is_status_list() {
        let in_sibling = project.lists.iter().flatten().any(|sibling| {
            sibling
                .list_members
                .iter()
                .flatten()
                .any(|m| m.user_id == user_id)
        });
        if in_sibling {
            return Some(ListRole::Member);
        }
    }

    None
}

/// Role strings are lowercased before they decide anything.
///
/// Casing must never decide access. Most writes are lowercase, but `app/api/v1/lists` created
/// members as `'MEMBER'`, so uppercase rows exist in the database already; matching exactly would
/// resolve those users to no access at all (astrid-web task e2803305). The Swift port still
/// compares exactly — see `docs/CONTRACTS.md` D6.
fn normalized_role(membership: &ListMembership) -> Option<String> {
    membership.role.as_ref().map(|r| r.to_lowercase())
}

/// The user's role on this list, or `None` for no access.
///
/// Precedence is the contract, not an implementation detail, and it is web's, step for step:
///
/// 1. ownership (`owner_id` or the `owner` relation);
/// 2. an admin list membership, then the legacy `admins` array;
/// 3. a viewer list membership — read-only unless the project grants more;
/// 4. any other list membership, then the legacy `members` array — raised to admin when the
///    project makes this person an admin;
/// 5. the project — its owner (as admin), its members, and the status-list cascade;
/// 6. the public viewer fallback.
///
/// So the higher of the list role and the project role wins: a plain list member who owns or
/// administers the project is an **admin** of the list (Jon, 2026-10-04; until then list
/// membership was consulted first and such a person stayed a member). Never the owner. Any real
/// role beats the viewer fallback, which is what stops a collaborator on a public list being made
/// read-only.
pub fn role_in_list(user_id: &str, list: &ListAccess) -> Option<ListRole> {
    if list.owner_id == user_id || list.owner.as_ref().is_some_and(|o| o.id == user_id) {
        return Some(ListRole::Owner);
    }

    let membership = list.membership_of(user_id);
    if membership.is_some_and(|m| normalized_role(m).as_deref() == Some("admin")) {
        return Some(ListRole::Admin);
    }

    if names(list.admins.as_ref(), user_id) {
        return Some(ListRole::Admin);
    }

    let from_project = project_role(user_id, list);

    // A "viewer" membership is a read-only seat: GitHub Projects materialises a GitHub read
    // permission as one (web spec §8.6). It used to fall through to member below and grant
    // editing (AWTD-1318). A project role still raises it.
    if membership.is_some_and(|m| normalized_role(m).as_deref() == Some("viewer")) {
        return Some(from_project.unwrap_or(ListRole::Viewer));
    }

    // Presence is membership. Deliberately not a match on "member": an unrecognised or empty role
    // still means this person was added to this list.
    //
    // The higher of this and the project role wins (Jon, 2026-10-04): a plain list member who
    // owns or administers the project is an admin of the list. Admin is the ceiling — the project
    // never makes anyone a list's owner (see `project_role`).
    if membership.is_some() || names(list.members.as_ref(), user_id) {
        return Some(match from_project {
            Some(ListRole::Admin) => ListRole::Admin,
            _ => ListRole::Member,
        });
    }

    if let Some(role) = from_project {
        return Some(role);
    }

    if list.is_public() {
        return Some(ListRole::Viewer);
    }

    None
}

pub fn can_view_list(user_id: &str, list: &ListAccess) -> bool {
    role_in_list(user_id, list).is_some()
}

/// May this user add to and change tasks in this list at all?
///
/// The one place a viewer is granted a write: on a public *collaborative* list, anybody who can see
/// it can add to it. That is the entire point of the collaborative type.
pub fn can_edit_tasks(user_id: &str, list: &ListAccess) -> bool {
    let role = role_in_list(user_id, list);

    if list.is_public_collaborative() {
        return role.is_some();
    }

    has_role_at_least_member(role)
}

/// May this user change one specific task?
///
/// `task_creator_id` is `Option` because a task can arrive without one — an old row, or a payload
/// that did not include it. `None` can never equal the user, so an unattributed task on a public
/// collaborative list is not editable by a viewer. That is the safe direction: the server would
/// refuse anyway, and offering a control that 403s is worse than not offering it.
pub fn can_edit_task(user_id: &str, task_creator_id: Option<&str>, list: &ListAccess) -> bool {
    let role = role_in_list(user_id, list);

    if matches!(role, Some(ListRole::Owner) | Some(ListRole::Admin)) {
        return true;
    }

    if list.is_public_copy_only() {
        return role == Some(ListRole::Member);
    }

    if list.is_public_collaborative() {
        // Authorship, not role. A viewer may edit what they wrote; a member may not edit what they
        // did not. Public lists are the only place these two come apart.
        return task_creator_id == Some(user_id);
    }

    role == Some(ListRole::Member)
}

/// Does the user hold a real role, as opposed to being a passer-by on a public list?
///
/// Narrower than [`can_edit_tasks`], which also grants viewers on collaborative lists. The
/// difference matters wherever the client is deciding whether to apply an optimistic update: a
/// collaborative-list viewer must be excluded there, or the UI shows a change the server rejects.
pub fn has_explicit_list_role(user_id: &str, list: &ListAccess) -> bool {
    has_role_at_least_member(role_in_list(user_id, list))
}

/// Rename, image, defaults, filters, sharing.
pub fn can_manage_list(user_id: &str, list: &ListAccess) -> bool {
    matches!(
        role_in_list(user_id, list),
        Some(ListRole::Owner) | Some(ListRole::Admin)
    )
}

pub fn can_manage_members(user_id: &str, list: &ListAccess) -> bool {
    can_manage_list(user_id, list)
}

/// Deliberately its own question rather than an alias for [`can_manage_list`].
///
/// Deleting a shared list destroys other people's work, so it stays with the owner even though an
/// admin may change everything else about it.
pub fn can_delete_list(user_id: &str, list: &ListAccess) -> bool {
    role_in_list(user_id, list) == Some(ListRole::Owner)
}

/// May this user make their current sort and filters the list's default view for everyone who has
/// not chosen their own (ADEV-694)?
///
/// Its own question, not an alias for [`can_manage_list`]: one view fought over by two people is
/// what moved sorting and filters to a per-person row (web task aa4e7eb0), and the answer to "who
/// may set the shared one" should be able to change without touching what else an admin manages.
/// Today it is the same boundary as the list's other shared settings: owner and admin.
pub fn can_set_list_default_view(user_id: &str, list: &ListAccess) -> bool {
    matches!(
        role_in_list(user_id, list),
        Some(ListRole::Owner) | Some(ListRole::Admin)
    )
}

fn has_role_at_least_member(role: Option<ListRole>) -> bool {
    matches!(
        role,
        Some(ListRole::Owner) | Some(ListRole::Admin) | Some(ListRole::Member)
    )
}

/// Bounded proofs for `cargo kani` (`cargo xtask verify-rules`, ADEV-1252). Compiled only under
/// `cfg(kani)`, so nothing here is in a shipped or wasm build.
///
/// Covers the role ladder completely: every [`ListRole`], and every privacy kind that decides an
/// edit. It stops short of `role_in_list` itself. That function reads strings (`to_lowercase`, id
/// comparisons) and vectors; one harness over even a tiny list ran past 12 minutes and 6 GB in CBMC
/// without finishing, so those rules are held by `tests/properties.rs` instead. The rule was not
/// reshaped to suit the tool.
#[cfg(kani)]
mod proofs {
    use super::*;

    fn any_role() -> Option<ListRole> {
        let index: u8 = kani::any();
        kani::assume(index < 5);
        [
            None,
            Some(ListRole::Viewer),
            Some(ListRole::Member),
            Some(ListRole::Admin),
            Some(ListRole::Owner),
        ][usize::from(index)]
    }

    fn rank(role: Option<ListRole>) -> u8 {
        match role {
            None => 0,
            Some(ListRole::Viewer) => 1,
            Some(ListRole::Member) => 2,
            Some(ListRole::Admin) => 3,
            Some(ListRole::Owner) => 4,
        }
    }

    /// Editing needs a real seat: no role and a viewer never have one.
    #[kani::proof]
    fn only_members_and_up_hold_a_seat() {
        let role = any_role();
        if matches!(role, None | Some(ListRole::Viewer)) {
            assert!(!has_role_at_least_member(role));
        } else {
            assert!(has_role_at_least_member(role));
        }
    }

    /// Raising a role never removes the seat.
    #[kani::proof]
    fn raising_a_role_never_removes_the_seat() {
        let low = any_role();
        let high = any_role();
        kani::assume(rank(low) <= rank(high));
        assert!(!has_role_at_least_member(low) || has_role_at_least_member(high));
    }

    /// Managing is the owner's and admin's alone, and so a manager always holds a seat.
    #[kani::proof]
    fn managing_implies_a_seat() {
        let role = any_role();
        let manages = matches!(role, Some(ListRole::Owner) | Some(ListRole::Admin));
        assert!(!manages || has_role_at_least_member(role));
        assert!(!manages || role.is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(privacy: &str, public_type: Option<&str>, members: Vec<ListMembership>) -> ListAccess {
        ListAccess {
            owner_id: "owner".into(),
            owner: None,
            privacy: privacy.into(),
            public_list_type: public_type.map(str::to_string),
            list_members: members,
            list_type: None,
            admins: None,
            members: None,
            project: None,
        }
    }

    fn membership(user_id: &str, role: Option<&str>) -> ListMembership {
        ListMembership {
            user_id: user_id.into(),
            role: role.map(str::to_string),
            user: None,
        }
    }

    /// Covered by the fixture too, but stated here because it is the rule most likely to be
    /// "simplified" by someone who has not read astrid-web task e2803305.
    #[test]
    fn role_casing_never_decides_access() {
        for spelling in ["admin", "ADMIN", "Admin", "aDmIn"] {
            let l = list("PRIVATE", None, vec![membership("me", Some(spelling))]);
            assert_eq!(role_in_list("me", &l), Some(ListRole::Admin), "{spelling}");
        }
    }

    #[test]
    fn a_membership_row_grants_access_whatever_its_role_says() {
        for role in [Some("member"), Some("collaborator"), Some(""), None] {
            let l = list("PRIVATE", None, vec![membership("me", role)]);
            assert_eq!(role_in_list("me", &l), Some(ListRole::Member), "{role:?}");
        }
    }

    #[test]
    fn a_task_with_no_author_is_not_editable_by_a_viewer() {
        // The Option exists for real payloads, and the safe answer is no: the server would refuse,
        // and a control that 403s is worse than one that is absent.
        let l = list("PUBLIC", Some("collaborative"), vec![]);
        assert_eq!(role_in_list("me", &l), Some(ListRole::Viewer));
        assert!(!can_edit_task("me", None, &l));
    }

    #[test]
    fn an_unknown_public_type_is_treated_as_copy_only() {
        // Defaulting the other way would let a typo in one column open every task on a public list
        // to editing by strangers.
        let l = list("PUBLIC", Some("colaborative"), vec![]);
        assert!(!can_edit_tasks("me", &l));
    }

    /// ADEV-694: the list's default view is set by its owner and admins, and by nobody else —
    /// not a member, not a viewer, not a stranger on a public list.
    #[test]
    fn adev_694_only_owners_and_admins_set_the_list_default_view() {
        let l = list(
            "PUBLIC",
            Some("collaborative"),
            vec![
                membership("admin", Some("admin")),
                membership("member", Some("member")),
                membership("viewer", Some("viewer")),
            ],
        );
        assert!(can_set_list_default_view("owner", &l));
        assert!(can_set_list_default_view("admin", &l));
        assert!(!can_set_list_default_view("member", &l));
        assert!(!can_set_list_default_view("viewer", &l));
        assert!(!can_set_list_default_view("stranger", &l));
        assert!(!can_set_list_default_view("", &l));
        let nobody = Access::NONE;
        assert!(!nobody.can_set_default_view);
        assert!(Access::of("admin", None, &l).can_set_default_view);
        assert!(!Access::of("member", None, &l).can_set_default_view);
    }

    /// AWTD-1061: owning the project must not let you delete a list somebody else owns.
    #[test]
    fn the_project_owner_is_an_admin_never_the_owner() {
        let mut l = list("PRIVATE", None, vec![]);
        l.project = Some(ProjectAccess {
            owner_id: Some("me".into()),
            ..ProjectAccess::default()
        });
        assert_eq!(role_in_list("me", &l), Some(ListRole::Admin));
        assert!(!can_delete_list("me", &l));
    }

    /// Jon, 2026-10-04: a plain list member who owns the project is an admin of the list — the
    /// higher role wins — and still never its owner.
    #[test]
    fn a_project_owner_outranks_their_own_plain_list_membership() {
        let mut l = list("PRIVATE", None, vec![membership("me", Some("member"))]);
        l.project = Some(ProjectAccess {
            owner_id: Some("me".into()),
            ..ProjectAccess::default()
        });
        assert_eq!(role_in_list("me", &l), Some(ListRole::Admin));
        assert!(can_manage_members("me", &l));
        assert!(!can_delete_list("me", &l));
    }

    /// AWTD-1061: sibling membership reaches a board's status lists and nothing else.
    #[test]
    fn sibling_membership_cascades_to_status_lists_only() {
        let mut l = list("PRIVATE", None, vec![]);
        l.project = Some(ProjectAccess {
            lists: Some(vec![ProjectList {
                list_members: Some(vec![ProjectListMember {
                    user_id: "me".into(),
                }]),
            }]),
            ..ProjectAccess::default()
        });
        assert_eq!(role_in_list("me", &l), None);
        l.list_type = Some("status".into());
        assert_eq!(role_in_list("me", &l), Some(ListRole::Member));
    }

    /// ADEV-1507: the list model names its project and not the project's people, so they are joined
    /// from the projects a client holds. The sibling lists are not, or a read-only seat would edit
    /// a task through the board column it sits on.
    #[test]
    fn adev_1507_a_projects_people_are_joined_and_its_sibling_lists_are_not() {
        let projects: Vec<crate::model::Project> = serde_json::from_value(serde_json::json!([
            { "id": "p0", "name": "Other", "ownerId": "stranger" },
            {
                "id": "p1", "name": "Launch", "owner": { "id": "boss" },
                "members": [{ "userId": "pal", "role": "member" }, { "userId": "aide", "role": "ADMIN" }],
                "lists": [{
                    "id": "l1", "name": "Web",
                    "listMembers": [{ "userId": "reader", "role": "viewer" }],
                }],
            },
        ]))
        .expect("projects");
        for list_type in ["regular", "status"] {
            let list: crate::model::TaskList = serde_json::from_value(serde_json::json!({
                "id": "l", "name": "L", "ownerId": "owner", "projectId": "p1", "listType": list_type,
            }))
            .expect("a list");
            let role = |user: &str| role_in_list(user, &access_in(&list, &projects));
            assert_eq!(role("owner"), Some(ListRole::Owner));
            assert_eq!(role("boss"), Some(ListRole::Admin));
            assert_eq!(role("aide"), Some(ListRole::Admin));
            assert_eq!(role("pal"), Some(ListRole::Member));
            assert_eq!(role("reader"), None, "{list_type}");
            assert_eq!(role("stranger"), None);
            assert_eq!(role_in_list("pal", &access_in(&list, &[])), None);
        }
    }

    #[test]
    fn privacy_is_matched_exactly_the_way_web_matches_it() {
        // Web compares `privacy === "PUBLIC"`. A lowercase value is not public, and pretending
        // otherwise here would make this client show a list the server treats as private.
        let l = list("public", None, vec![]);
        assert_eq!(role_in_list("me", &l), None);
    }
}
