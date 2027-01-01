//! Personal agents, "Jon's Claude" and "Cathy's Copilot" (ADEV-1376, astrid-web
//! `docs/specs/TEAM_AGENTS.md`): what one is called, and who may give it work.
//!
//! A personal agent belongs to one person and runs on that person's computer and plan. So the
//! owner decides who may give it work, list by list: **only me**, the default, or **everyone on this
//! list**. A list's owner and admins get no exception, and a viewer never may.
//!
//! In a project the owner chooses once for all its lists (ADEV-1682). A seat of the agent's own on
//! one list carries its own choice, and that one wins there.
//!
//! The shared built-in agents (`claude@` and the rest) have no owner and are not asked about here:
//! [`crate::rows::assignee`] and [`crate::agent_connections`] keep their rules.
//!
//! Who can edit a list is [`crate::permissions`]'s answer, never decided again here. It is
//! [`has_explicit_list_role`] and not `can_edit_tasks`, because the latter lets a passer-by add
//! tasks to a public collaborative list, and that person is a viewer.
//!
//! Nothing here returns a sentence. A name nobody chose is a key with its arguments: English says
//! "Jon's Claude", Spanish "Claude de Jon", and only a translated pattern can hold both.

use serde::{Deserialize, Serialize};

use crate::permissions::{has_explicit_list_role, ListAccess};

/// Which tool a personal agent is. A kind this build does not know reads as [`AgentKind::Custom`],
/// so an older app still names and draws it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    Claude,
    Copilot,
    Codex,
    Gemini,
    Muse,
    #[default]
    #[serde(other)]
    Custom,
}

impl AgentKind {
    /// The product's name, the same in every language. A custom agent has none.
    fn product(self) -> Option<&'static str> {
        match self {
            AgentKind::Claude => Some("Claude"),
            AgentKind::Copilot => Some("Copilot"),
            AgentKind::Codex => Some("Codex"),
            AgentKind::Gemini => Some("Gemini"),
            AgentKind::Muse => Some("Muse"),
            AgentKind::Custom => None,
        }
    }
}

/// Who the owner lets give the agent work on one list. Anything this build does not know reads as
/// the default: a setting that cannot be understood must not open somebody's computer to a list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum WorkFrom {
    EveryoneOnList,
    #[default]
    #[serde(other)]
    OnlyMe,
}

/// A person, as far as naming their agent needs. A wire user decodes as one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Person {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
}

/// One personal agent, as it stands on the list being asked about.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct PersonalAgent {
    pub id: String,
    pub owner_id: String,
    /// The owner's record. Absent, they are looked up among the `people` of the request.
    #[serde(default)]
    pub owner: Option<Person>,
    #[serde(default)]
    pub kind: Option<AgentKind>,
    /// The name its owner chose, if they chose one.
    #[serde(default)]
    pub name: Option<String>,
    /// The owner's choice for this list. Absent is [`WorkFrom::OnlyMe`].
    #[serde(default)]
    pub work_from: Option<WorkFrom>,
    /// The owner's choice for the project the list is in. It counts where the agent is in the project
    /// and has no seat of its own on the list. Absent is [`WorkFrom::OnlyMe`].
    #[serde(default)]
    pub project_work_from: Option<WorkFrom>,
    /// False when it has no working connection. Absent is not known, and does not stop anybody.
    #[serde(default)]
    pub is_connected: Option<bool>,
}

// ---------------------------------------------------------------------------------------------
// The name

const NAME: &str = "agents.personal.name";
const NAME_CUSTOM: &str = "agents.personal.name_custom";
const NAME_NO_OWNER: &str = "agents.personal.name_no_owner";
const NAME_CUSTOM_NO_OWNER: &str = "agents.personal.name_custom_no_owner";

/// What to call an agent: `chosen` as it stands, or else the pattern `key` with `owner` and `agent`
/// as its arguments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentName {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<&'static str>,
    /// Whose it is, told apart from the other people given. Sent beside a chosen name too, since
    /// anybody may call their agent "Jon's Claude".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<&'static str>,
}

/// `text` with its spacing tidied, or `None` when there is nothing in it.
fn tidy(text: Option<&str>) -> Option<String> {
    let words: Vec<&str> = text?.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The shortest thing that says which person owns the agent: the first name, the full name when
/// somebody else shares the first, the email address when they share both or there is no name.
fn owner_label(agent: &PersonalAgent, people: &[Person]) -> Option<String> {
    let listed = people.iter().find(|person| person.id == agent.owner_id);
    let field = |read: fn(&Person) -> Option<&str>| {
        [agent.owner.as_ref(), listed]
            .into_iter()
            .flatten()
            .find_map(|person| tidy(read(person)))
    };
    let email = field(|person| person.email.as_deref());
    let Some(full) = field(|person| person.name.as_deref()) else {
        return email;
    };
    let first = |name: &str| name.split(' ').next().unwrap_or_default().to_lowercase();
    let others: Vec<String> = people
        .iter()
        .filter(|person| person.id != agent.owner_id)
        .filter_map(|person| tidy(person.name.as_deref()))
        .collect();
    if !others.iter().any(|other| first(other) == first(&full)) {
        return full.split(' ').next().map(str::to_string);
    }
    if !others
        .iter()
        .any(|other| other.to_lowercase() == full.to_lowercase())
    {
        return Some(full);
    }
    email.or(Some(full))
}

/// What to call `agent` among `people`, the people on the list it is shown on.
pub fn name(agent: &PersonalAgent, people: &[Person]) -> AgentName {
    let owner = owner_label(agent, people);
    if let Some(chosen) = tidy(agent.name.as_deref()) {
        return AgentName {
            chosen: Some(chosen),
            key: None,
            owner,
            agent: None,
        };
    }
    let product = agent.kind.unwrap_or_default().product();
    AgentName {
        chosen: None,
        key: Some(match (product.is_some(), owner.is_some()) {
            (true, true) => NAME,
            (false, true) => NAME_CUSTOM,
            (true, false) => NAME_NO_OWNER,
            (false, false) => NAME_CUSTOM_NO_OWNER,
        }),
        owner,
        agent: product,
    }
}

// ---------------------------------------------------------------------------------------------
// Who may

/// Why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// The person cannot change tasks on this list.
    CannotEditList,
    /// The agent's owner keeps it to themselves here.
    OwnerOnly,
    /// Only its owner may put an agent on a list.
    NotYourAgent,
    /// Its owner has not connected it, so nothing would pick the work up.
    NotConnected,
}

const CANNOT_EDIT_LIST: &str = "agents.personal.cannot_edit_list";
const ONLY_OWNER: &str = "agents.personal.only_owner";
const ONLY_OWNER_NO_NAME: &str = "agents.personal.only_owner_no_name";
pub(crate) const NOT_YOUR_AGENT: &str = "agents.personal.not_your_agent";

/// A refusal and the words for it: the pattern `key`, with `owner` as its argument when it has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reason {
    pub code: Refusal,
    pub key: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

impl Reason {
    fn new(code: Refusal, agent: &PersonalAgent, people: &[Person]) -> Self {
        let owner = match code {
            Refusal::OwnerOnly => owner_label(agent, people),
            _ => None,
        };
        let key = match code {
            Refusal::CannotEditList => CANNOT_EDIT_LIST,
            Refusal::OwnerOnly if owner.is_some() => ONLY_OWNER,
            Refusal::OwnerOnly => ONLY_OWNER_NO_NAME,
            Refusal::NotYourAgent => NOT_YOUR_AGENT,
            Refusal::NotConnected => crate::agent_connections::STATUS_KEYS[1],
        };
        Reason { code, key, owner }
    }
}

/// Yes, or no and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub allowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
}

impl Verdict {
    fn from(refusal: Option<Refusal>, agent: &PersonalAgent, people: &[Person]) -> Self {
        Verdict {
            allowed: refusal.is_none(),
            reason: refusal.map(|code| Reason::new(code, agent, people)),
        }
    }
}

/// An empty id is nobody. Without this, a list payload with no owner would make nobody its owner.
fn edits(actor: &str, list: &ListAccess) -> bool {
    !actor.is_empty() && has_explicit_list_role(actor, list)
}

fn has_own_seat(agent: &PersonalAgent, list: &ListAccess) -> bool {
    list.list_members.iter().any(|member| {
        member.user_id == agent.id || member.user.as_ref().is_some_and(|u| u.id == agent.id)
    })
}

fn is_in_project(agent: &PersonalAgent, list: &ListAccess) -> bool {
    let project = list.project.as_ref();
    project
        .and_then(|project| project.members.as_ref())
        .is_some_and(|members| members.iter().any(|member| member.user_id == agent.id))
}

/// The owner's choice that counts on `list`: its own seat's, or else the project's.
fn work_from_on(agent: &PersonalAgent, list: &ListAccess) -> WorkFrom {
    let chosen = if !has_own_seat(agent, list) && is_in_project(agent, list) {
        agent.project_work_from
    } else {
        agent.work_from
    };
    chosen.unwrap_or_default()
}

fn work_refusal(actor: &str, agent: &PersonalAgent, list: &ListAccess) -> Option<Refusal> {
    if !edits(actor, list) {
        Some(Refusal::CannotEditList)
    } else if actor == agent.owner_id || work_from_on(agent, list) == WorkFrom::EveryoneOnList {
        None
    } else {
        Some(Refusal::OwnerOnly)
    }
}

/// May `actor` give `agent` work on `list`? The owner may where they can edit tasks; anybody else
/// who can edit may only where the owner chose everyone, on this list or for its project.
///
/// `actor` is whoever is doing it. Another agent handing work over is judged as itself, so it needs
/// the owner's yes like anybody else.
pub fn may_give_work(
    actor: &str,
    agent: &PersonalAgent,
    list: &ListAccess,
    people: &[Person],
) -> Verdict {
    Verdict::from(work_refusal(actor, agent, list), agent, people)
}

/// May `actor` put `agent` on `list`? Their own, on a list they can edit. Nobody adds somebody
/// else's, a list's owner and admins included.
pub fn may_add(actor: &str, agent: &PersonalAgent, list: &ListAccess) -> Verdict {
    let refusal = if !edits(actor, list) {
        Some(Refusal::CannotEditList)
    } else if actor != agent.owner_id {
        Some(Refusal::NotYourAgent)
    } else {
        None
    };
    Verdict::from(refusal, agent, &[])
}

// ---------------------------------------------------------------------------------------------
// The picker

/// One personal agent in a "who" picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentChoice {
    pub id: String,
    pub kind: AgentKind,
    pub name: AgentName,
    pub is_mine: bool,
    pub can_pick: bool,
    /// Why it cannot be picked, to say under its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
}

/// The personal agents to show `actor` for a task on `list`: every one that is on the list, by a seat
/// or through its project (ADEV-1682), as ADEV-1190 settled for the shared ones. One that cannot be picked stays, with the reason, because
/// it is a member people can see. The actor's own come first, then the rest by owner.
pub fn picker(
    actor: &str,
    agents: &[PersonalAgent],
    list: &ListAccess,
    people: &[Person],
) -> Vec<AgentChoice> {
    let on_list = |agent: &&PersonalAgent| has_own_seat(agent, list) || is_in_project(agent, list);
    let shown: Vec<&PersonalAgent> = agents.iter().filter(on_list).collect();
    // The owners count among the people a name has to be told apart from, in case the roster given
    // does not hold them.
    let mut everyone = people.to_vec();
    everyone.extend(shown.iter().filter_map(|agent| {
        agent.owner.as_ref().map(|owner| Person {
            id: agent.owner_id.clone(),
            ..owner.clone()
        })
    }));
    let mut rows: Vec<AgentChoice> = shown
        .into_iter()
        .map(|agent| {
            let refusal = work_refusal(actor, agent, list)
                .or((agent.is_connected == Some(false)).then_some(Refusal::NotConnected));
            AgentChoice {
                id: agent.id.clone(),
                kind: agent.kind.unwrap_or_default(),
                name: name(agent, &everyone),
                is_mine: !actor.is_empty() && actor == agent.owner_id,
                can_pick: refusal.is_none(),
                reason: refusal.map(|code| Reason::new(code, agent, &everyone)),
            }
        })
        .collect();
    rows.sort_by_cached_key(|row| {
        (
            !row.is_mine,
            row.name.owner.as_deref().map(str::to_lowercase),
            row.kind,
            row.id.clone(),
        )
    });
    rows
}

// ---------------------------------------------------------------------------------------------
// The owner's setting

const WORK_FROM_TITLE: &str = "agents.personal.work_from.title";
const ONLY_ME: &str = "agents.personal.work_from.only_me";
const EVERYONE_ON_LIST: &str = "agents.personal.work_from.everyone_on_list";
const EVERYONE_IN_PROJECT: &str = "agents.personal.work_from.everyone_in_project";

/// Where the setting is: on one list, or on a project for all its lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum WorkFromScope {
    #[default]
    List,
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkFromChoice {
    pub value: WorkFrom,
    pub title_key: &'static str,
    pub is_selected: bool,
}

/// The owner's "Who can give it work" setting, as rows to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkFromSetting {
    pub title_key: &'static str,
    pub choices: Vec<WorkFromChoice>,
}

/// The values are the same in both places. For a project, everyone means everyone who can change
/// tasks on the list in question.
pub fn work_from_setting(chosen: Option<WorkFrom>, scope: WorkFromScope) -> WorkFromSetting {
    let everyone = match scope {
        WorkFromScope::List => EVERYONE_ON_LIST,
        WorkFromScope::Project => EVERYONE_IN_PROJECT,
    };
    let choice = |value: WorkFrom, title_key: &'static str| WorkFromChoice {
        value,
        title_key,
        is_selected: value == chosen.unwrap_or_default(),
    };
    WorkFromSetting {
        title_key: WORK_FROM_TITLE,
        choices: vec![
            choice(WorkFrom::OnlyMe, ONLY_ME),
            choice(WorkFrom::EveryoneOnList, everyone),
        ],
    }
}

/// Every key this module can answer, for [`crate::copy::keys`].
pub fn keys() -> Vec<&'static str> {
    vec![
        NAME,
        NAME_CUSTOM,
        NAME_NO_OWNER,
        NAME_CUSTOM_NO_OWNER,
        CANNOT_EDIT_LIST,
        ONLY_OWNER,
        ONLY_OWNER_NO_NAME,
        NOT_YOUR_AGENT,
        WORK_FROM_TITLE,
        ONLY_ME,
        EVERYONE_ON_LIST,
        EVERYONE_IN_PROJECT,
    ]
}
