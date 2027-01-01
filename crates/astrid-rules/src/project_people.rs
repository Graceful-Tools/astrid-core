//! The people in a project, and what being in it means for the lists there (ADEV-1579).
//!
//! The spec is astrid-web's `docs/specs/PROJECT_MEMBERSHIP.md` (ADEV-1578); its rules are named here
//! as it names them, R1 to R11. In short: people in a project are on every list in it, a list can
//! have people of its own as well, and the higher role wins. **Who has access** is still
//! [`crate::permissions::role_in_list`] and nothing here decides it a second time. This module answers
//! the four questions around it:
//!
//! - [`roster`]: who is on a list, in the two groups a Membership tab draws, and what the reader may do
//!   to each of them;
//! - [`people`] and [`may`]: who may see, add, change and remove a project's people, and leave;
//! - [`access_change`]: who gains and who loses access when lists change project, or lose theirs;
//! - [`departure`]: what somebody leaving a project keeps, and what the remover may take away too.
//!
//! Pure, and in ids: the caller holds the names and photos. Every answer is made from what the caller
//! passes, so a project it did not load can only under-grant. A project role is read as
//! `permissions` reads it: the owner is `ownerId`, `admin` in any case is an admin, and any other row
//! is a member, because presence is membership.
//!
//! **Agents are in a project the way people are** (ADEV-1682, R8), and reach its lists by the same
//! rule. What differs is who may put one in: a shared agent, whoever manages the people; a personal
//! one, its owner alone. An agent is never an admin of a project, because whoever holds its key would
//! be one too. It goes when its owner goes ([`Departure::agents`]).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::list_project_moves::ProjectRole;
use crate::permissions::{
    can_manage_list, can_view_list, has_explicit_list_role, role_in_list, ListAccess, ListRole,
    ProjectAccess, ProjectAgent, ProjectMembership,
};

/// How many people a move names before it counts the rest ("Ann, Bob, Cy and 4 more").
pub const NAMES_SHOWN: usize = 3;

/// What sort of project it is, where that decides who may be added (R11).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum ProjectKind {
    #[default]
    Ordinary,
    /// It only holds one list's goals, so it is not a group of lists.
    GoalsOnly,
    /// GitHub decides who is on the board.
    GithubBacked,
}

/// A role somebody can be given. Owner is not one: a project has exactly one, for good (R1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum GivenRole {
    #[default]
    Member,
    Admin,
}

const GIVEN_ROLES: [GivenRole; 2] = [GivenRole::Member, GivenRole::Admin];

/// One change to a project's people.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    /// Add an account, or invite an address. Adding somebody who is already in is allowed and
    /// changes nothing, their role included.
    Add {
        #[serde(default)]
        role: GivenRole,
        #[serde(default)]
        is_agent: bool,
        /// Whose agent it is. `isAgent` without it is refused: nobody can say who may add it.
        #[serde(default)]
        agent: Option<ProjectAgent>,
    },
    SetRole {
        person_id: String,
        role: GivenRole,
    },
    /// Take somebody out. Naming yourself is leaving.
    Remove {
        person_id: String,
    },
    Leave,
}

/// Why a change is refused. `code` and `status` are the API's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not in the project: the same answer as a project that does not exist.
    ProjectNotFound,
    /// In it, and may not manage its people.
    Forbidden,
    OwnerFixed,
    /// The person named is not in the project.
    PersonNotFound,
    /// A personal agent is added by its owner alone, as on a list.
    NotYourAgent,
    /// An agent is a member of a project and nothing more.
    AgentRole,
    OnGithub,
    GoalsOnly,
}

const FORBIDDEN: &str = "project_people.refused.forbidden";
const OWNER_FIXED: &str = "project_people.refused.owner_fixed";
const AGENT_ROLE: &str = "project_people.refused.agent_role";
const ON_GITHUB: &str = "project_people.refused.on_github";
const GOALS_ONLY: &str = "project_people.refused.goals_only";

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Refusal::ProjectNotFound => "PROJECT_NOT_FOUND",
            Refusal::Forbidden => "PROJECT_MEMBERS_FORBIDDEN",
            Refusal::OwnerFixed => "PROJECT_OWNER_FIXED",
            Refusal::PersonNotFound => "PROJECT_MEMBER_NOT_FOUND",
            Refusal::NotYourAgent => "AGENT_NOT_YOURS",
            Refusal::AgentRole => "AGENTS_ARE_MEMBERS",
            Refusal::OnGithub => "PROJECT_MEMBERS_ON_GITHUB",
            Refusal::GoalsOnly => "PROJECT_IS_GOALS_ONLY",
        }
    }

    pub fn status(self) -> u16 {
        match self {
            Refusal::ProjectNotFound | Refusal::PersonNotFound => 404,
            Refusal::Forbidden | Refusal::NotYourAgent => 403,
            Refusal::AgentRole => 400,
            Refusal::OwnerFixed | Refusal::OnGithub | Refusal::GoalsOnly => 409,
        }
    }

    /// The words for it, where a person can meet it. The two "not found" answers have none: a
    /// client says there what it says for anything else that is gone.
    fn message_key(self) -> Option<&'static str> {
        match self {
            Refusal::ProjectNotFound | Refusal::PersonNotFound => None,
            Refusal::Forbidden => Some(FORBIDDEN),
            Refusal::OwnerFixed => Some(OWNER_FIXED),
            Refusal::NotYourAgent => Some(crate::personal_agents::NOT_YOUR_AGENT),
            Refusal::AgentRole => Some(AGENT_ROLE),
            Refusal::OnGithub => Some(ON_GITHUB),
            Refusal::GoalsOnly => Some(GOALS_ONLY),
        }
    }
}

/// Whether a change is allowed, and if not, why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub allowed: bool,
    pub code: Option<&'static str>,
    pub status: Option<u16>,
    pub message_key: Option<&'static str>,
}

impl From<Result<(), Refusal>> for Verdict {
    fn from(result: Result<(), Refusal>) -> Self {
        let refusal = result.err();
        Verdict {
            allowed: refusal.is_none(),
            code: refusal.map(Refusal::code),
            status: refusal.map(Refusal::status),
            message_key: refusal.and_then(Refusal::message_key),
        }
    }
}

/// This person's role in the project, read as [`crate::permissions`] reads it, so a role shown here
/// never differs from the access it gives. There is no read-only project role (R1).
pub fn role_in_project(user_id: &str, project: &ProjectAccess) -> Option<ProjectRole> {
    if user_id.is_empty() {
        return None;
    }
    if project.owner_id.as_deref() == Some(user_id) {
        return Some(ProjectRole::Owner);
    }
    let row = project
        .members
        .iter()
        .flatten()
        .find(|member| member.user_id == user_id)?;
    let is_admin = row
        .role
        .as_ref()
        .is_some_and(|role| role.to_lowercase() == "admin");
    Some(if is_admin {
        ProjectRole::Admin
    } else {
        ProjectRole::Member
    })
}

/// The agent this id is in the project, or `None` for a person and for anybody not in it.
fn agent_in<'a>(id: &str, project: &'a ProjectAccess) -> Option<&'a ProjectAgent> {
    project
        .members
        .iter()
        .flatten()
        .find(|member| member.user_id == id)?
        .agent
        .as_ref()
}

fn is_mine(actor: &str, agent: &ProjectAgent) -> bool {
    !actor.is_empty() && agent.owner() == Some(actor)
}

/// May `actor` make this change to the project's people (R3, and R8 for agents)?
///
/// In the order the API answers: a stranger is told the project does not exist, whatever they
/// asked; then the owner is fixed, whoever asks; then the right to manage; then what is wrong with
/// the request itself.
pub fn may(
    actor: &str,
    project: &ProjectAccess,
    kind: ProjectKind,
    change: &Change,
) -> Result<(), Refusal> {
    let mine = role_in_project(actor, project).ok_or(Refusal::ProjectNotFound)?;
    let target = match change {
        Change::Add { .. } => None,
        Change::SetRole { person_id, .. } | Change::Remove { person_id } => {
            Some(person_id.as_str())
        }
        Change::Leave => Some(actor),
    };
    let theirs = target.map(|person| role_in_project(person, project));
    if theirs == Some(Some(ProjectRole::Owner)) {
        return Err(Refusal::OwnerFixed);
    }
    let leaving = match change {
        Change::Leave => true,
        Change::Remove { person_id } => person_id == actor,
        _ => false,
    };
    if leaving {
        return Ok(());
    }
    let manages = mine >= ProjectRole::Admin;
    match change {
        Change::Add {
            role,
            is_agent,
            agent,
        } => {
            let agent = agent
                .clone()
                .or_else(|| is_agent.then(ProjectAgent::default));
            match &agent {
                // Anybody in the project may bring their own, and nobody else may bring it.
                Some(agent) if agent.owner().is_some() || !agent.shared => {
                    if !is_mine(actor, agent) {
                        return Err(Refusal::NotYourAgent);
                    }
                }
                _ if !manages => return Err(Refusal::Forbidden),
                _ => {}
            }
            if agent.is_some() && *role != GivenRole::Member {
                return Err(Refusal::AgentRole);
            }
            match kind {
                ProjectKind::GithubBacked => Err(Refusal::OnGithub),
                ProjectKind::GoalsOnly => Err(Refusal::GoalsOnly),
                ProjectKind::Ordinary => Ok(()),
            }
        }
        // Their own agent, whatever they are in the project.
        Change::Remove { person_id }
            if agent_in(person_id, project).is_some_and(|agent| is_mine(actor, agent)) =>
        {
            Ok(())
        }
        _ if !manages => Err(Refusal::Forbidden),
        _ if theirs == Some(None) => Err(Refusal::PersonNotFound),
        Change::SetRole {
            person_id,
            role: GivenRole::Admin,
        } if agent_in(person_id, project).is_some() => Err(Refusal::AgentRole),
        _ => Ok(()),
    }
}

/// The roles `actor` may give somebody in the project. None for an agent: it has only one.
fn role_choices(
    actor: &str,
    project: &ProjectAccess,
    kind: ProjectKind,
    person: &str,
) -> Vec<GivenRole> {
    let may_give = |role: GivenRole| {
        let change = Change::SetRole {
            person_id: person.to_string(),
            role,
        };
        may(actor, project, kind, &change).is_ok()
    };
    if GIVEN_ROLES.into_iter().all(may_give) {
        GIVEN_ROLES.to_vec()
    } else {
        Vec::new()
    }
}

fn may_take_out(actor: &str, project: &ProjectAccess, kind: ProjectKind, person: &str) -> bool {
    let change = Change::Remove {
        person_id: person.to_string(),
    };
    // Your own row offers Leave, not Remove.
    actor != person && may(actor, project, kind, &change).is_ok()
}

fn may_add(actor: &str, project: &ProjectAccess, kind: ProjectKind) -> Result<(), Refusal> {
    let change = Change::Add {
        role: GivenRole::Member,
        is_agent: false,
        agent: None,
    };
    may(actor, project, kind, &change)
}

/// May `actor` bring an agent of their own into the project?
fn may_add_own_agent(actor: &str, project: &ProjectAccess, kind: ProjectKind) -> bool {
    let change = Change::Add {
        role: GivenRole::Member,
        is_agent: true,
        agent: Some(ProjectAgent {
            shared: false,
            owner_id: Some(actor.to_string()),
        }),
    };
    may(actor, project, kind, &change).is_ok()
}

/// What a row says of an agent in the project, so that a screen draws it as one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRow {
    /// Whose it is; `null` for a shared one.
    pub owner_id: Option<String>,
    /// The reader's own. They alone choose who gives it work.
    pub is_mine: bool,
}

fn agent_row(reader: &str, id: &str, project: &ProjectAccess) -> Option<AgentRow> {
    let agent = agent_in(id, project)?;
    Some(AgentRow {
        owner_id: agent.owner().map(str::to_string),
        is_mine: is_mine(reader, agent),
    })
}

/// Everybody in the project, once each, the owner first.
fn everyone_in(project: &ProjectAccess) -> Vec<&str> {
    distinct(
        project.owner_id.iter().map(String::as_str).chain(
            project
                .members
                .iter()
                .flatten()
                .map(|member| member.user_id.as_str()),
        ),
    )
}

/// Everybody a list names itself, once each, its owner first. A row that carries the person as well
/// as an id is that person: the id beside it can be stale (`permissions`, D6).
fn everyone_on(list: &ListAccess) -> Vec<&str> {
    let owner = list
        .owner
        .as_ref()
        .map_or(list.owner_id.as_str(), |owner| owner.id.as_str());
    let seats = list.list_members.iter().map(|row| {
        row.user
            .as_ref()
            .map_or(row.user_id.as_str(), |user| user.id.as_str())
    });
    let legacy = [&list.admins, &list.members]
        .into_iter()
        .flatten()
        .flatten()
        .map(|user| user.id.as_str());
    distinct(std::iter::once(owner).chain(seats).chain(legacy))
}

fn distinct<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = BTreeSet::new();
    ids.filter(|id| !id.is_empty() && seen.insert(*id))
        .collect()
}

/// The list as if it were in no project and nobody could browse to it: what is left is exactly the
/// access the list itself gives.
fn on_its_own(list: &ListAccess) -> ListAccess {
    ListAccess {
        project: None,
        privacy: "PRIVATE".to_string(),
        ..list.clone()
    }
}

fn in_project(list: &ListAccess, project: Option<&ProjectAccess>) -> ListAccess {
    ListAccess {
        project: project.cloned(),
        ..list.clone()
    }
}

// ─── The roster ───────────────────────────────────────────────────────────────────────────────

/// A role somebody can be given on one list, and the seat of their own that gives it: `null` is no
/// seat. A project member set back to member needs none, so theirs goes (R4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListRoleChoice {
    pub role: GivenRole,
    pub seat: Option<GivenRole>,
}

/// One person on a list, and what the reader may do to them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterPerson {
    pub user_id: String,
    /// What they can do on this list: the higher of the two below (R2).
    pub role: Option<ListRole>,
    /// Their role in the project, when they are in it.
    pub project_role: Option<ProjectRole>,
    /// The role of their own seat on this list, when they have one.
    pub list_role: Option<ListRole>,
    /// Their own seat gives them more than the project does: "Admin on this list".
    pub admin_on_list: bool,
    /// May the reader be shown their address (R9)? Somebody on one list only is not shown the
    /// addresses of people who are there through the project.
    pub shows_email: bool,
    /// The roles the reader may give them on this list; empty when none.
    pub list_role_choices: Vec<ListRoleChoice>,
    /// May the reader take them off this list, so that they can no longer open it? Never somebody
    /// who is there through the project (R4).
    pub can_remove: bool,
    /// May the reader delete their own seat here, whatever the project still gives them? What the
    /// server asks: without a seat the answer is `MEMBER_VIA_PROJECT`.
    pub can_remove_seat: bool,
    pub project_role_choices: Vec<GivenRole>,
    pub can_remove_from_project: bool,
    /// Set for an agent that is here through the project. Absent for a person, and for an agent with
    /// only a seat of its own, which the caller's record of it describes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentRow>,
}

/// What "Leave" means for the reader on this list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Leave {
    List,
    /// They are here through the project, so leaving is leaving that.
    Project,
}

/// Who is on a list, in the two groups the Membership tab draws.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Roster {
    /// Everybody in the project, including those with a seat of their own here as well.
    pub from_project: Vec<RosterPerson>,
    pub only_on_list: Vec<RosterPerson>,
    /// May the reader add somebody to this list, and to the whole project?
    pub can_add_to_list: bool,
    pub can_add_to_project: bool,
    /// May the reader bring their own agent into the whole project? Anybody in it may.
    pub can_add_own_agent_to_project: bool,
    pub leave: Option<Leave>,
}

/// The people on `list`, for `viewer`. `list.project` is the project with its people loaded.
///
/// Empty for anybody without a real role here (R10): somebody browsing a public list, and a
/// read-only seat, as the server has always answered.
pub fn roster(viewer: &str, list: &ListAccess, kind: ProjectKind) -> Roster {
    if viewer.is_empty() || !has_explicit_list_role(viewer, list) {
        return Roster::default();
    }
    let alone = on_its_own(list);
    let project = list.project.as_ref();
    let viewer_in_project = project.is_some_and(|p| role_in_project(viewer, p).is_some());
    // GitHub keeps such a board's people, so no seat on it is Astrid's to change.
    let manages = can_manage_list(viewer, list) && kind != ProjectKind::GithubBacked;

    let person = |id: &str| -> RosterPerson {
        let project_role = project.and_then(|project| role_in_project(id, project));
        let list_role = role_in_list(id, &alone);
        let owns_list = list_role == Some(ListRole::Owner);
        let agent = project.and_then(|project| agent_in(id, project));
        // An admin seat for somebody's agent is an admin seat for them. So it is offered only where
        // its owner is an admin by a seat of their own, and not through the project (ADEV-1592).
        let owner_may_not = agent
            .and_then(ProjectAgent::owner)
            .is_some_and(|owner| !can_manage_list(owner, &alone));
        let list_role_choices = match project_role {
            _ if !manages || owns_list || owner_may_not => Vec::new(),
            // Already an admin of every list, which no seat can lower.
            Some(ProjectRole::Owner | ProjectRole::Admin) => Vec::new(),
            Some(_) => GIVEN_ROLES
                .map(|role| ListRoleChoice {
                    role,
                    seat: (role == GivenRole::Admin).then_some(role),
                })
                .to_vec(),
            None => GIVEN_ROLES
                .map(|role| ListRoleChoice {
                    role,
                    seat: Some(role),
                })
                .to_vec(),
        };
        let can_remove_seat = manages && list_role.is_some() && !owns_list;
        RosterPerson {
            user_id: id.to_string(),
            role: role_in_list(id, list),
            project_role,
            list_role,
            admin_on_list: project_role == Some(ProjectRole::Member)
                && list_role == Some(ListRole::Admin),
            shows_email: viewer_in_project || list_role.is_some(),
            list_role_choices,
            can_remove: can_remove_seat && project_role.is_none() && id != viewer,
            can_remove_seat,
            project_role_choices: project
                .map(|project| role_choices(viewer, project, kind, id))
                .unwrap_or_default(),
            can_remove_from_project: project
                .is_some_and(|project| may_take_out(viewer, project, kind, id)),
            agent: project.and_then(|project| agent_row(viewer, id, project)),
        }
    };

    let mut from_project: Vec<RosterPerson> = project
        .map(everyone_in)
        .unwrap_or_default()
        .into_iter()
        .map(&person)
        .collect();
    from_project.sort_by_key(|person| std::cmp::Reverse(person.project_role));
    let mut only_on_list: Vec<RosterPerson> = everyone_on(list)
        .into_iter()
        .map(&person)
        .filter(|person| person.project_role.is_none())
        .collect();
    only_on_list.sort_by_key(|person| rank(person.role));

    let owns = role_in_list(viewer, &alone) == Some(ListRole::Owner);
    let leave = if owns {
        None
    } else if viewer_in_project {
        project
            .filter(|project| may(viewer, project, kind, &Change::Leave).is_ok())
            .map(|_| Leave::Project)
    } else {
        (kind != ProjectKind::GithubBacked).then_some(Leave::List)
    };
    Roster {
        from_project,
        only_on_list,
        can_add_to_list: manages,
        can_add_to_project: project.is_some_and(|project| may_add(viewer, project, kind).is_ok()),
        can_add_own_agent_to_project: project
            .is_some_and(|project| may_add_own_agent(viewer, project, kind)),
        leave,
    }
}

/// Owner first. The sort is stable, so people of one role keep the order they came in.
fn rank(role: Option<ListRole>) -> u8 {
    match role {
        Some(ListRole::Owner) => 0,
        Some(ListRole::Admin) => 1,
        Some(ListRole::Member) => 2,
        Some(ListRole::Viewer) => 3,
        None => 4,
    }
}

// ─── The project's people ─────────────────────────────────────────────────────────────────────

/// One person in a project, and what the reader may do to them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPerson {
    pub user_id: String,
    pub role: Option<ProjectRole>,
    pub role_choices: Vec<GivenRole>,
    pub can_remove: bool,
    /// Set for an agent, and absent for a person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentRow>,
}

/// A project's people, for one reader (R3). All of it is empty for somebody outside the project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPeople {
    pub role: Option<ProjectRole>,
    /// May the reader change who is in it? Pending invitations are for them alone.
    pub can_manage: bool,
    pub can_add: bool,
    /// Why somebody who manages the project still can't add to it, as a string key.
    pub cannot_add_key: Option<&'static str>,
    /// May the reader bring their own agent in? Anybody in the project may.
    pub can_add_own_agent: bool,
    pub can_leave: bool,
    pub people: Vec<ProjectPerson>,
}

pub fn people(viewer: &str, project: &ProjectAccess, kind: ProjectKind) -> ProjectPeople {
    let Some(role) = role_in_project(viewer, project) else {
        return ProjectPeople::default();
    };
    let can_manage = role >= ProjectRole::Admin;
    let add = may_add(viewer, project, kind);
    let mut people: Vec<ProjectPerson> = everyone_in(project)
        .into_iter()
        .map(|id| ProjectPerson {
            user_id: id.to_string(),
            role: role_in_project(id, project),
            role_choices: role_choices(viewer, project, kind, id),
            can_remove: may_take_out(viewer, project, kind, id),
            agent: agent_row(viewer, id, project),
        })
        .collect();
    people.sort_by_key(|person| std::cmp::Reverse(person.role));
    ProjectPeople {
        role: Some(role),
        can_manage,
        can_add: add.is_ok(),
        cannot_add_key: add
            .err()
            .filter(|_| can_manage)
            .and_then(Refusal::message_key),
        can_add_own_agent: may_add_own_agent(viewer, project, kind),
        can_leave: may(viewer, project, kind, &Change::Leave).is_ok(),
        people,
    }
}

// ─── Lists that change project ────────────────────────────────────────────────────────────────

/// A list, by id, as access to it is decided. Any project on it is ignored: the caller names it.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct NamedList {
    pub id: String,
    #[serde(flatten)]
    pub access: ListAccess,
}

/// Whose access changes, by person. With several lists, somebody is in `gains` or `loses` when it is
/// so of any of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessChange {
    pub gains: Vec<String>,
    pub loses: Vec<String>,
    /// People who can open the list before and after, with another role: on a public list, say,
    /// somebody who could edit and now can only read.
    pub role_changes: Vec<String>,
    /// How many to name before counting the rest: [`NAMES_SHOWN`].
    pub names_shown: usize,
}

/// Who gains and who loses access when `lists` go from one project to another (R6). `None` is no
/// project: a list moving out, or, with every list of a project, the project being deleted. Board
/// columns are not passed: they are the project's own, and stay or go with it.
pub fn access_change(
    lists: &[NamedList],
    from: Option<&ProjectAccess>,
    to: Option<&ProjectAccess>,
) -> AccessChange {
    // Only a project's people can be affected: a seat on the list itself does not move.
    let affected = distinct(
        from.into_iter()
            .chain(to)
            .flat_map(|project| everyone_in(project)),
    );
    let mut change = AccessChange {
        names_shown: NAMES_SHOWN,
        ..AccessChange::default()
    };
    let states: Vec<(ListAccess, ListAccess)> = lists
        .iter()
        .map(|list| (in_project(&list.access, from), in_project(&list.access, to)))
        .collect();
    for person in affected {
        let (mut gains, mut loses, mut other) = (false, false, false);
        for (before, after) in &states {
            match (role_in_list(person, before), role_in_list(person, after)) {
                (None, Some(_)) => gains = true,
                (Some(_), None) => loses = true,
                (before, after) => other |= before != after,
            }
        }
        if gains {
            change.gains.push(person.to_string());
        }
        if loses {
            change.loses.push(person.to_string());
        }
        if other && !gains && !loses {
            change.role_changes.push(person.to_string());
        }
    }
    change
}

/// What somebody going out of a project leaves behind, by list id (R5).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Departure {
    /// The lists they can no longer open.
    pub loses: Vec<String>,
    /// The lists they are still on, by a seat of their own or as its owner. Named before they go.
    pub still_on_lists: Vec<String>,
    /// Of those, the ones "Remove from those too" (`alsoFromLists`) covers: where the person removing
    /// them may manage people. Empty for somebody leaving by themselves.
    pub also_removable: Vec<String>,
    /// And the ones it does not, to be named in the answer.
    pub not_removable: Vec<String>,
    /// Their own agents in the project, by user id. They go out of it in the same step, so that an
    /// agent's access never outlives its owner's (R8). A seat of its own follows the list's rule.
    pub agents: Vec<String>,
}

/// `lists` are the project's. Asked before the change, with the project as it still is: an admin's
/// right to manage a list can come from the project itself.
pub fn departure(
    actor: &str,
    person: &str,
    project: &ProjectAccess,
    lists: &[NamedList],
) -> Departure {
    let owned = |member: &&ProjectMembership| {
        let agent = member.agent.as_ref();
        member.user_id != person && agent.is_some_and(|agent| is_mine(person, agent))
    };
    let mut answer = Departure {
        agents: project
            .members
            .iter()
            .flatten()
            .filter(owned)
            .map(|member| member.user_id.clone())
            .collect(),
        ..Departure::default()
    };
    // An owner takes their own agent off any list, as they put it on.
    let own_agent = agent_in(person, project).is_some_and(|agent| is_mine(actor, agent));
    let without = ProjectAccess {
        owner_id: project.owner_id.clone().filter(|owner| owner != person),
        members: project.members.as_ref().map(|members| {
            members
                .iter()
                .filter(|member| member.user_id != person)
                .cloned()
                .collect()
        }),
        lists: project.lists.clone(),
    };
    for list in lists {
        let now = in_project(&list.access, Some(project));
        let own = role_in_list(person, &on_its_own(&list.access));
        if let Some(own) = own {
            answer.still_on_lists.push(list.id.clone());
            let may_take_seat = own_agent || can_manage_list(actor, &now);
            if own != ListRole::Owner && actor != person && may_take_seat {
                answer.also_removable.push(list.id.clone());
            } else {
                answer.not_removable.push(list.id.clone());
            }
        } else if can_view_list(person, &now)
            && !can_view_list(person, &in_project(&list.access, Some(&without)))
        {
            answer.loses.push(list.id.clone());
        }
    }
    answer
}

// ─── Words ────────────────────────────────────────────────────────────────────────────────────

/// What the screens say around these answers, for every client (rule 10: keys, never English).
const WORDS: [&str; 20] = [
    "project_people.add.only_this_list",
    "project_people.add.whole_project",
    "project_people.add.whole_project_note",
    "project_people.admin_on_list",
    "project_people.agent_here_through_project",
    "project_people.delete.lose_access",
    "project_people.group.from_project",
    "project_people.group.only_on_list",
    "project_people.here_through_project",
    "project_people.leave.action",
    "project_people.leave.still_on",
    "project_people.move.gain_access",
    "project_people.move.lose_access",
    "project_people.names_and_more",
    "project_people.remove.action",
    "project_people.remove.agents_leave",
    "project_people.remove.also_from_lists",
    "project_people.remove.loses_lists",
    "project_people.remove.not_removed",
    "project_people.remove.still_on",
];

/// Every string key this module emits or names, for [`crate::copy::keys`].
pub fn keys() -> Vec<&'static str> {
    let mut keys = WORDS.to_vec();
    keys.extend([FORBIDDEN, OWNER_FIXED, AGENT_ROLE, ON_GITHUB, GOALS_ONLY]);
    keys
}
