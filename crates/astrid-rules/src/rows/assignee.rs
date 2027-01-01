//! Who a task can be assigned to, and in what order.
//!
//! Ports `astrid-ios/Astrid App/Core/Layout/AssigneeOptions.swift` and `AssigneeResolver.swift`
//! (tasks 1484ea4a and 42013da7), together with what the Mac's `MacAssigneeOptions` adds.
//!
//! Both Apple platforms had already learnt that this is a rule and not a view detail: on iOS the
//! picker built its option list inline, so "who can this be assigned to" differed with whatever
//! the surrounding screen happened to have loaded, and the board could not offer an AI agent at
//! all. Here it is one function, so the detail pane, the row picker and later the board cannot
//! drift.
//!
//! ## The two Apple platforms disagree about the order
//!
//! iOS sorts agents first, then you, then everyone by name. The Mac offers "no one" first, sorts
//! you first, and has no agents at all — its picker predates agents being assignable. This takes
//! iOS's ordering, because that is the one written to stop the surfaces drifting, and the Mac's
//! unassigned row, because unassigned is a real choice and a picker that cannot express it cannot
//! clear an assignee. Recorded in `docs/CONTRACTS.md` as D8.
//!
//! ## AI agents are not list members
//!
//! The account's agents come from the account, not from the task's lists. On a list, only the
//! agents somebody added to it are offered, connected or not (ADEV-1190). The account's connected
//! ones are offered where no list says otherwise: a task on no list, or one whose lists' members
//! are not known yet, which is the board's case: its cards carry a project list plus a status list,
//! and neither is guaranteed to be present.
//!
//! Nothing here returns English. Unassigned is [`AssigneeOption::user_id`] being `None`, and the
//! shell names it from its `.resw` resources.

use serde::Serialize;

use crate::model::{TaskList, User};

/// One row of the picker. `user_id: None` is the unassigned choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AssigneeOption {
    pub user_id: Option<String>,
    /// What to show where a name goes, or `None` for the unassigned row — which the shell names
    /// from its resources rather than being handed a word.
    pub name: Option<String>,
    /// Avatar fallback. Empty for the unassigned row, which has its own glyph.
    pub initials: String,
    pub image: Option<String>,
    pub is_current_user: bool,
    pub is_agent: bool,
    /// Whether the row can be picked. False only for a list's agent with no connection (ADEV-1123),
    /// or a personal agent whose owner takes no work for it from this person (ADEV-1382;
    /// `user.agent.reason` says why): it is drawn, because it is a member, but a task cannot be
    /// given to it.
    pub is_assignable: bool,
    /// The person's record as the pools hold it, for a shell that draws its own avatar from a
    /// user (the Apple apps). `None` for the unassigned row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,
}

impl AssigneeOption {
    /// The unassigned row, which every picker offers first.
    pub fn unassigned() -> Self {
        AssigneeOption {
            user_id: None,
            name: None,
            initials: String::new(),
            image: None,
            is_current_user: false,
            is_agent: false,
            is_assignable: true,
            user: None,
        }
    }

    fn person(user: &User, current_user_id: Option<&str>) -> Self {
        AssigneeOption {
            user_id: Some(user.id.clone()),
            // `known_name`, not `display_name`: the latter falls back to English, and the shell
            // says the word for somebody we hold only an id for.
            name: user.known_name().map(str::to_string),
            initials: user.initials(),
            image: user.image.clone(),
            is_current_user: current_user_id == Some(user.id.as_str()),
            is_agent: user.is_agent(),
            // The web's `isAssignable`: only agents are ever sent the flags. A personal agent also
            // needs its owner's yes (ADEV-1382).
            is_assignable: user.is_connected != Some(false)
                && user.agent.as_ref().and_then(|agent| agent.can_assign) != Some(false),
            user: Some(user.clone()),
        }
    }
}

/// Everything the picker needs to know about the surface asking.
#[derive(Debug, Default)]
pub struct AssigneeSources<'a> {
    /// The lists this surface has loaded. Only those the task is on contribute members.
    pub lists: &'a [TaskList],
    /// The lists the task is on.
    pub task_list_ids: &'a [String],
    /// People found some other way — a scoped search, or someone just added by email (8ffe30ce).
    pub discovered: &'a [User],
    /// The account's AI agents. Not list members; see the module note.
    pub agents: &'a [User],
    /// The agents in the projects the task's lists are in. They are on those lists as much as an agent
    /// with a seat is (ADEV-1682).
    pub project_agents: &'a [User],
    /// Who holds the task now, when that is someone the lists do not carry. Without this the
    /// picker cannot represent its own current value.
    pub current_assignee: Option<&'a User>,
    pub current_user: Option<&'a User>,
}

/// Build the picker's rows: unassigned, then agents, then you, then everyone else by name.
///
/// iOS's rule (`AssigneeOptions.build`, AITD-461 — `docs/CONTRACTS.md` D47), on disagreement:
///
/// - a list member whose user never hydrated is left out — there is nobody to draw;
/// - you are offered whenever the task's lists name nobody, not only when no list resolves
///   (AITD-413: a cached list that knows nobody, offline, left the picker empty);
/// - names sort as written (`name`, else email), capitals before lower case, the id breaking ties;
/// - who holds the task now is offered only when a caller passes [`AssigneeSources::current_assignee`]
///   — the task pickers do not, as iOS's do not;
/// - an agent is offered only when it is on one of the task's lists (ADEV-1190), by a seat or through
///   the list's project (ADEV-1682). Where no list's
///   members are known, the account's connected agents are.
pub fn options(sources: &AssigneeSources<'_>) -> Vec<AssigneeOption> {
    let mut people: Vec<User> = Vec::new();
    let mut note = |user: &User| match people.iter_mut().find(|held| held.id == user.id) {
        Some(held) => {
            // Only the search says whether an agent is connected; a list's record of the same
            // agent does not, and must not hide the answer (ADEV-1123).
            // Nor does it say whose a personal agent is (ADEV-1382).
            let is_connected = held.is_connected.or(user.is_connected);
            let agent = held.agent.take().or_else(|| user.agent.clone());
            // The richest record wins: a hydrated member beats the bare id a board card carries.
            if held.name.is_none() && user.name.is_some() {
                *held = user.clone();
            }
            held.is_connected = is_connected;
            held.agent = agent;
        }
        None => people.push(user.clone()),
    };

    let mut from_lists = false;
    for list in sources
        .lists
        .iter()
        .filter(|list| sources.task_list_ids.contains(&list.id))
    {
        if let Some(owner) = &list.owner {
            note(owner);
            from_lists = true;
        }
        for user in list
            .list_members
            .iter()
            .flatten()
            .filter_map(|member| member.user.as_ref())
        {
            note(user);
            from_lists = true;
        }
    }

    for user in sources.discovered {
        note(user);
    }
    // A task whose lists name nobody — "My Tasks", a board card whose lists this screen has not
    // loaded, or a list cached before its roster was — still has to offer you, or the picker
    // comes up empty.
    if !from_lists {
        if let Some(me) = sources.current_user {
            note(me);
        }
    }
    for agent in sources.agents.iter().chain(sources.project_agents) {
        note(agent);
    }
    if let Some(assignee) = sources.current_assignee {
        note(assignee);
    }

    // An agent is worth a row only where somebody put it on the list, connected or not
    // (ADEV-1190). By the member's id, not its record: an unhydrated member is still a member.
    let task_lists = || {
        sources
            .lists
            .iter()
            .filter(|list| sources.task_list_ids.contains(&list.id))
    };
    let on_the_lists = |id: &str| {
        task_lists().any(|list| {
            list.owner.as_ref().is_some_and(|owner| owner.id == id)
                || list
                    .list_members
                    .iter()
                    .flatten()
                    .any(|member| member.user_id == id)
        })
    };
    // A list cached without its members, or with nobody at all (AITD-413), says nothing about
    // which agents are on it. Neither does a saved filter, which no task is filed in.
    let members_known = task_lists().any(|list| {
        !list.is_virtual.unwrap_or(false)
            && list
                .list_members
                .as_ref()
                .is_some_and(|members| !members.is_empty() || list.owner.is_some())
    });
    people.retain(|user| {
        let offered_anyway = if user.is_agent() {
            !members_known && user.is_connected != Some(false)
        } else {
            true
        };
        offered_anyway
            || on_the_lists(&user.id)
            || sources
                .project_agents
                .iter()
                .any(|agent| agent.id == user.id)
            || sources
                .current_assignee
                .is_some_and(|held| held.id == user.id)
    });

    let current_user_id = sources.current_user.map(|user| user.id.as_str());
    let sort_name = |user: &User| -> String {
        user.name
            .clone()
            .or_else(|| user.email.clone())
            .unwrap_or_default()
    };
    people.sort_by(|a, b| {
        // Yourself among people, your own among agents (ADEV-1382).
        let mine = |user: &User| {
            current_user_id == Some(user.id.as_str())
                || user.agent.as_ref().and_then(|agent| agent.is_mine) == Some(true)
        };
        b.is_agent()
            .cmp(&a.is_agent())
            .then_with(|| mine(b).cmp(&mine(a)))
            .then_with(|| sort_name(a).cmp(&sort_name(b)))
            // Id as the tiebreaker, so the order is stable rather than the order they arrived in.
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut all = vec![AssigneeOption::unassigned()];
    all.extend(
        people
            .iter()
            .map(|user| AssigneeOption::person(user, current_user_id)),
    );
    all
}

/// Turn an assignee id into the richest [`User`] any of the pools holds for it.
///
/// The avatar used to be resolved from the current list's members alone, so picking anyone that
/// list did not hold resolved to nothing and the view kept drawing whoever it had drawn last —
/// the "sometimes the profile photo doesn't change" report (42013da7). Every pool is consulted in
/// the order given, and an unknown id still produces a user rather than nothing.
///
/// The id being asked for always wins over the task's embedded assignee: a stale embedded record
/// is precisely how the previous person stays on screen.
pub fn resolve(id: Option<&str>, pools: &[&[User]], task_assignee: Option<&User>) -> Option<User> {
    let id = id.filter(|id| !id.is_empty())?;
    for pool in pools {
        if let Some(found) = pool.iter().find(|user| user.id == id) {
            return Some(found.clone());
        }
    }
    if let Some(assignee) = task_assignee.filter(|assignee| assignee.id == id) {
        return Some(assignee.clone());
    }
    Some(User::new(id))
}

/// iOS's AssigneeSelection.maximum: the most people one task can be given to.
pub const MAXIMUM_ASSIGNEES: usize = 10;

/// iOS's AssigneeSelection.toggling (AATD-51): tapping someone already chosen removes them; an agent
/// goes first and replaces any other agent; anyone else is added at the end, up to the maximum.
/// No id at all clears the choice.
pub fn toggling(id: Option<&str>, current: &[String], agent_ids: &[String]) -> Vec<String> {
    let Some(id) = id.filter(|id| !id.is_empty()) else {
        return Vec::new();
    };
    if current.iter().any(|held| held == id) {
        return current.iter().filter(|held| *held != id).cloned().collect();
    }
    if agent_ids.iter().any(|agent| agent == id) {
        return std::iter::once(id.to_string())
            .chain(
                current
                    .iter()
                    .filter(|held| !agent_ids.contains(held))
                    .cloned(),
            )
            .collect();
    }
    if current.len() >= MAXIMUM_ASSIGNEES {
        return current.to_vec();
    }
    current
        .iter()
        .cloned()
        .chain(std::iter::once(id.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {

    /// AATD-51, iOS AssigneeSelectionTests: add, remove, an agent first, the cap.
    #[test]
    fn aatd_51_toggling_assignees_as_ios_does() {
        let held = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        let agents = held(&["claude", "codex"]);
        assert_eq!(
            toggling(Some("bo"), &held(&["me"]), &agents),
            held(&["me", "bo"])
        );
        assert_eq!(
            toggling(Some("me"), &held(&["me", "bo"]), &agents),
            held(&["bo"])
        );
        assert_eq!(
            toggling(Some("claude"), &held(&["me", "codex"]), &agents),
            held(&["claude", "me"])
        );
        let ten: Vec<String> = (0..10).map(|n| format!("u{n}")).collect();
        assert_eq!(toggling(Some("extra"), &ten, &agents), ten);
        assert!(toggling(None, &held(&["me"]), &agents).is_empty());
    }

    use super::*;
    use crate::model::list::ListMember;

    fn user(id: &str, name: &str) -> User {
        User {
            name: Some(name.into()),
            email: Some(format!("{id}@astrid.cc")),
            ..User::new(id)
        }
    }

    fn agent(id: &str, name: &str) -> User {
        User {
            is_ai_agent: Some(true),
            ..user(id, name)
        }
    }

    fn member(list_id: &str, user_id: &str, user: Option<&User>) -> ListMember {
        ListMember {
            id: Some(format!("lm-{user_id}")),
            list_id: Some(list_id.into()),
            user_id: user_id.into(),
            role: "MEMBER".into(),
            created_at: None,
            updated_at: None,
            user: user.cloned(),
        }
    }

    fn list(id: &str, owner: Option<&User>, members: &[User]) -> TaskList {
        TaskList {
            owner: owner.cloned(),
            list_members: Some(
                members
                    .iter()
                    .map(|person| member(id, &person.id, Some(person)))
                    .collect(),
            ),
            ..TaskList::new(id, format!("List {id}"))
        }
    }

    fn ids(options: &[AssigneeOption]) -> Vec<&str> {
        options
            .iter()
            .filter_map(|option| option.user_id.as_deref())
            .collect()
    }

    /// THE BUG (1484ea4a): agents belong in the list even when the task's lists resolve to
    /// nothing, which is the board's case.
    #[test]
    fn agents_are_offered_even_when_the_tasks_lists_are_not_loaded() {
        let me = user("me", "Jon");
        let list_ids = vec!["project-list".to_string(), "status-doing".to_string()];
        let agents = vec![agent("agent-claude", "Claude")];
        let found = options(&AssigneeSources {
            task_list_ids: &list_ids,
            agents: &agents,
            current_user: Some(&me),
            ..Default::default()
        });
        assert!(ids(&found).contains(&"agent-claude"));
    }

    /// Task 8ffe30ce: people found by a scoped search fill the picker before the lists load.
    #[test]
    fn people_found_some_other_way_are_offered() {
        let me = user("me", "Jon");
        let lists = vec![TaskList::new("project-list", "Project")];
        let list_ids = vec!["project-list".to_string(), "status-doing".to_string()];
        let discovered = vec![user("dana", "Dana")];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            discovered: &discovered,
            current_user: Some(&me),
            ..Default::default()
        });
        assert!(ids(&found).contains(&"dana"));
    }

    /// Agents first, then you, then everyone else by name. Stating the order here is what stops
    /// one surface sorting differently from another.
    #[test]
    fn agents_come_first_then_you_then_the_rest_by_name() {
        let me = user("me", "Jon");
        let lists = vec![list(
            "l",
            Some(&me),
            &[
                user("zoe", "Zoe"),
                user("amy", "Amy"),
                agent("agent-b", "Beta"),
                agent("agent-a", "Alpha"),
            ],
        )];
        let list_ids = vec!["l".to_string()];
        let agents = vec![agent("agent-b", "Beta"), agent("agent-a", "Alpha")];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            agents: &agents,
            current_user: Some(&me),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["agent-a", "agent-b", "me", "amy", "zoe"]);
    }

    /// Unassigned is a real choice: a picker that cannot express it cannot clear an assignee.
    #[test]
    fn unassigned_is_always_offered_first() {
        let found = options(&AssigneeSources::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].user_id, None);
        // No word — the shell names it from its resources.
        assert_eq!(found[0].name, None);
    }

    /// A task with no lists at all still offers you, or "My Tasks" has an empty picker.
    #[test]
    fn a_task_with_no_lists_still_offers_you() {
        let me = user("me", "Jon");
        let found = options(&AssigneeSources {
            current_user: Some(&me),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["me"]);
    }

    #[test]
    fn a_person_on_two_of_the_tasks_lists_is_offered_once() {
        let me = user("me", "Jon");
        let dana = user("dana", "Dana");
        let lists = vec![
            list("a", Some(&me), std::slice::from_ref(&dana)),
            list("b", Some(&me), std::slice::from_ref(&dana)),
        ];
        let list_ids = vec!["a".to_string(), "b".to_string()];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            current_user: Some(&me),
            ..Default::default()
        });
        assert_eq!(ids(&found).iter().filter(|id| **id == "dana").count(), 1);
    }

    /// D47 (iOS): who holds the task is offered only when the caller passes them — the task
    /// pickers do not. A caller that does (quick-add's preview) still gets them.
    #[test]
    fn aitd461_the_current_assignee_is_offered_only_when_passed() {
        let outsider = user("outsider", "Outside Person");
        let lists = vec![list("l", None, &[user("u1", "Adam")])];
        let list_ids = vec!["l".to_string()];
        let without = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            ..Default::default()
        });
        assert!(!ids(&without).contains(&"outsider"));
        let with = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            current_assignee: Some(&outsider),
            ..Default::default()
        });
        assert!(ids(&with).contains(&"outsider"));
    }

    #[test]
    fn a_member_who_is_also_the_assignee_appears_once() {
        let adam = user("u1", "Adam");
        let lists = vec![list("l", None, std::slice::from_ref(&adam))];
        let list_ids = vec!["l".to_string()];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            current_assignee: Some(&adam),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["u1"]);
    }

    /// D47 (iOS): a member whose user record never hydrated is left out — there is nobody to
    /// draw, and never a raw id.
    #[test]
    fn aitd461_an_unhydrated_member_is_left_out() {
        let raw = "8f14e45f-ceea-467a-9f8b-2d3c7f9a1b2c";
        let lists = vec![TaskList {
            list_members: Some(vec![member("l", raw, None)]),
            ..TaskList::new("l", "List")
        }];
        let list_ids = vec!["l".to_string()];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            ..Default::default()
        });
        assert!(!ids(&found).contains(&raw));
    }

    /// D47 (iOS AITD-413): a list that resolves but names nobody — offline, cached before its
    /// roster was — still offers you.
    #[test]
    fn aitd461_a_list_that_knows_nobody_still_offers_you() {
        let me = user("me", "Jon");
        let lists = vec![TaskList::new("l", "List")];
        let list_ids = vec!["l".to_string()];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            current_user: Some(&me),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["me"]);
    }

    /// D47 (iOS): names sort as written — capitals before lower case.
    #[test]
    fn aitd461_names_sort_as_written() {
        let lists = vec![list("l", None, &[user("a", "amy"), user("z", "Zoe")])];
        let list_ids = vec!["l".to_string()];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["z", "a"]);
    }

    /// A hydrated record beats a bare one for the same person, whichever order they arrive in.
    #[test]
    fn the_richest_record_of_a_person_wins() {
        let lists = vec![TaskList {
            list_members: Some(vec![member("l", "dana", None)]),
            ..TaskList::new("l", "List")
        }];
        let list_ids = vec!["l".to_string()];
        let discovered = vec![user("dana", "Dana")];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            discovered: &discovered,
            ..Default::default()
        });
        assert_eq!(found[1].name.as_deref(), Some("Dana"));
    }

    /// ADEV-1190: an agent with no connection that none of the task's lists has as a member is not
    /// offered, whichever pool named it.
    #[test]
    fn adev_1190_an_unconnected_agent_off_the_list_is_not_offered() {
        let me = user("me", "Jon");
        let with = |id: &str, connected| User {
            is_connected: Some(connected),
            ..agent(id, id)
        };
        let agents = vec![
            with("claude", false),
            with("codex", false),
            with("gemini", false),
            with("neo", true),
        ];
        // Claude is on the task's list, codex only on another one, and gemini is a member whose
        // record never hydrated: the account's record of it is drawn.
        let mut mine = list("l", Some(&me), &[agent("claude", "claude")]);
        mine.list_members
            .get_or_insert_default()
            .push(member("l", "gemini", None));
        let lists = vec![mine, list("other", Some(&me), &[agent("codex", "codex")])];
        let list_ids = vec!["l".to_string()];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            discovered: &agents[1..2],
            agents: &agents,
            current_user: Some(&me),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["claude", "gemini", "me"]);

        // No list at all: only what is connected.
        let found = options(&AssigneeSources {
            agents: &agents,
            current_user: Some(&me),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["neo", "me"]);

        // A caller that names who holds the task still gets them (D47).
        let found = options(&AssigneeSources {
            agents: &agents,
            current_assignee: Some(&agents[1]),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["codex", "neo"]);
    }

    /// An agent in the project is on every list in it, so its pickers offer it, connected or not.
    #[test]
    fn adev_1682_an_agent_in_the_lists_project_is_offered() {
        let me = user("me", "Jon");
        let lists = vec![list("l", Some(&me), &[])];
        let list_ids = vec!["l".to_string()];
        let project_agents = vec![agent("claude", "Claude")];
        let account = vec![User {
            is_connected: Some(true),
            ..agent("codex", "Codex")
        }];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            agents: &account,
            project_agents: &project_agents,
            current_user: Some(&me),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["claude", "me"]);
    }

    /// ADEV-1190, Jon's second report: Codex and Custom Agent are connected but nobody put them on
    /// the list, and its pickers offered them. On a list, only its own agents are offered.
    #[test]
    fn adev_1190_a_connected_agent_off_the_list_is_not_offered() {
        let me = user("me", "Jon");
        let with = |id: &str, connected| User {
            is_connected: Some(connected),
            ..agent(id, id)
        };
        let agents = vec![
            with("claude", true),
            with("codex", true),
            with("custom", true),
            with("muse", false),
        ];
        let mut ios = list("ios", Some(&me), &[agent("claude", "claude")]);
        ios.list_members
            .get_or_insert_default()
            .push(member("ios", "muse", None));
        let web = list("web", Some(&me), &[agent("codex", "codex")]);
        let bare = |id: &str| TaskList {
            list_members: None,
            ..list(id, Some(&me), &[])
        };
        let filter = TaskList {
            is_virtual: Some(true),
            ..list("filter", Some(&me), &[])
        };
        let mine = list("mine", Some(&me), &[]);
        let lists = vec![ios, web, mine, bare("bare"), filter];
        let offered = |on: &[&str]| {
            let list_ids: Vec<String> = on.iter().map(|id| id.to_string()).collect();
            ids(&options(&AssigneeSources {
                lists: &lists,
                task_list_ids: &list_ids,
                // The search that names them does not put them on the list either.
                discovered: &agents[1..2],
                agents: &agents,
                current_user: Some(&me),
                ..Default::default()
            }))
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
        };
        assert_eq!(offered(&["ios"]), ["claude", "muse", "me"]);
        assert_eq!(offered(&["ios", "web"]), ["claude", "codex", "muse", "me"]);
        assert_eq!(offered(&["mine"]), ["me"], "a list with no agents on it");
        // No list, a saved filter, or lists whose members are not known yet: the connected ones.
        for unknown in [&[][..], &["not-loaded"], &["bare"], &["filter"]] {
            assert_eq!(offered(unknown), ["claude", "codex", "custom", "me"]);
        }
    }

    /// ADEV-1123: a list's agent with no connection is offered, in its usual place, but cannot be
    /// picked. Everyone else can: people, connected agents, and agents nobody has said anything
    /// about.
    #[test]
    fn adev_1123_an_agent_that_is_not_connected_cannot_be_picked() {
        let me = user("me", "Jon");
        let on_it = [
            agent("claude", "Claude"),
            agent("neo", "neo"),
            agent("astrid", "Astrid"),
        ];
        let lists = vec![list("l", Some(&me), &on_it)];
        let list_ids = vec!["l".to_string()];
        let agents = vec![
            User {
                is_connected: Some(true),
                ..agent("neo", "neo")
            },
            User {
                is_connected: Some(false),
                ..agent("claude", "Claude")
            },
            agent("astrid", "Astrid"),
        ];
        let found = options(&AssigneeSources {
            lists: &lists,
            task_list_ids: &list_ids,
            agents: &agents,
            current_user: Some(&me),
            ..Default::default()
        });
        assert_eq!(ids(&found), vec!["astrid", "claude", "neo", "me"]);
        let refused: Vec<_> = found
            .iter()
            .filter(|option| !option.is_assignable)
            .map(|option| option.user_id.as_deref())
            .collect();
        assert_eq!(refused, vec![Some("claude")]);
    }

    /// ADEV-1123: a list's member record of an agent does not say whether it is connected. It must
    /// not hide what the search said, whichever arrives first and whichever has the name.
    #[test]
    fn adev_1123_a_merged_record_keeps_is_connected() {
        let on_the_list = agent("claude", "Claude");
        let searched = User {
            is_connected: Some(false),
            ..agent("claude", "Claude")
        };
        let nameless = User {
            name: None,
            ..searched.clone()
        };
        let list_ids = vec!["l".to_string()];
        for (member, discovered, agents) in [
            (&on_the_list, None, &searched),
            (&searched, None, &on_the_list),
            (&nameless, None, &on_the_list),
            (&on_the_list, Some(&on_the_list), &nameless),
        ] {
            let lists = vec![list("l", None, std::slice::from_ref(member))];
            let found = options(&AssigneeSources {
                lists: &lists,
                task_list_ids: &list_ids,
                discovered: discovered.map(std::slice::from_ref).unwrap_or_default(),
                agents: std::slice::from_ref(agents),
                ..Default::default()
            });
            assert_eq!(ids(&found), vec!["claude"]);
            assert_eq!(found[1].name.as_deref(), Some("Claude"));
            assert!(!found[1].is_assignable);
            let record = found[1].user.as_ref().expect("a record");
            assert_eq!(record.is_connected, Some(false));
        }
    }

    /// ADEV-1382: two people's agents on one list. Yours comes first of the agents. Theirs is drawn
    /// but not picked while its owner keeps it to themselves, and the list's own record of it, which
    /// says nothing of owners, does not hide that.
    #[test]
    fn adev_1382_a_personal_agent_is_yours_first_and_picked_only_with_its_owners_yes() {
        use crate::model::user::UserAgent;
        let personal = |id: &str, name: &str, is_mine, can_assign| User {
            is_connected: Some(true),
            agent: Some(Box::new(UserAgent {
                is_mine: Some(is_mine),
                can_assign: Some(can_assign),
                ..Default::default()
            })),
            ..agent(id, name)
        };
        let me = user("me", "Jon");
        let members = [
            agent("cathys", "Cathy's Claude"),
            agent("jons", "Jon's Claude"),
            agent("claude", "Claude"),
        ];
        let lists = vec![list("l", Some(&me), &members)];
        let list_ids = vec!["l".to_string()];
        for cathy_agrees in [false, true] {
            let searched = [
                personal("cathys", "Cathy's Claude", false, cathy_agrees),
                personal("jons", "Jon's Claude", true, true),
            ];
            let found = options(&AssigneeSources {
                lists: &lists,
                task_list_ids: &list_ids,
                agents: &searched,
                current_user: Some(&me),
                ..Default::default()
            });
            assert_eq!(ids(&found), vec!["jons", "cathys", "claude", "me"]);
            let cathys = &found[2];
            assert_eq!(cathys.is_assignable, cathy_agrees);
            assert!(cathys
                .user
                .as_ref()
                .is_some_and(|held| held.agent.is_some()));
            assert!(found[1].is_assignable && found[3].is_assignable);
        }
    }

    /// THE BUG (42013da7): an id no pool holds must still resolve to that person, or the view
    /// keeps whoever it drew last.
    #[test]
    fn an_unknown_id_still_resolves_to_someone() {
        let others = vec![user("someone-else", "Else")];
        let resolved = resolve(Some("new-person"), &[others.as_slice()], None).expect("a user");
        assert_eq!(resolved.id, "new-person");
    }

    #[test]
    fn the_richest_pool_wins() {
        let members = vec![User {
            image: Some("https://example.com/dana.jpg".into()),
            ..user("u1", "Dana")
        }];
        let embedded = User::new("u1");
        let resolved = resolve(Some("u1"), &[members.as_slice()], Some(&embedded)).expect("a user");
        assert_eq!(resolved.name.as_deref(), Some("Dana"));
        assert_eq!(
            resolved.image.as_deref(),
            Some("https://example.com/dana.jpg")
        );
    }

    #[test]
    fn it_falls_back_to_the_tasks_own_assignee() {
        let sam = user("u2", "Sam");
        let resolved = resolve(Some("u2"), &[], Some(&sam)).expect("a user");
        assert_eq!(resolved.name.as_deref(), Some("Sam"));
    }

    /// A stale embedded assignee must never win over the id being asked for — that is the exact
    /// shape of "the photo shows the previous person".
    #[test]
    fn a_stale_embedded_assignee_is_ignored() {
        let previous = user("old-person", "Previous");
        let resolved = resolve(Some("new-person"), &[], Some(&previous)).expect("a user");
        assert_eq!(resolved.id, "new-person");
        assert_ne!(resolved.name.as_deref(), Some("Previous"));
    }

    /// An agent assignee is not a list member, so without its own pool it resolved to a bare id.
    #[test]
    fn it_resolves_from_the_agent_pool_too() {
        let members: Vec<User> = Vec::new();
        let agents = vec![agent("agent-1", "Astrid")];
        let resolved = resolve(
            Some("agent-1"),
            &[members.as_slice(), agents.as_slice()],
            None,
        )
        .expect("a user");
        assert_eq!(resolved.initials(), "AS");
    }

    #[test]
    fn unassigned_resolves_to_nobody() {
        let members = vec![user("u1", "Adam")];
        assert!(resolve(None, &[members.as_slice()], None).is_none());
        // An empty id is unassigned, not a user whose id is the empty string.
        assert!(resolve(Some(""), &[], None).is_none());
    }
}
