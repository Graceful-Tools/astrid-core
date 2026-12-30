//! The empty list: which words a list or a project says when it has no tasks, and whether the
//! add-a-task prompt stays under them (ADEV-945, from the shared-patterns analysis, row C3).
//!
//! iOS decided the words in Swift (`EmptyStateMessage.decide`), the Mac had its own `mac.empty.*`
//! keys, iOS's project view showed a bare text, and web's project board drew a dashed box while
//! its project list showed nothing. One rule now answers for every surface; the clients draw the
//! art and say the key.
//!
//! The order of the answer is web's, which iOS's `decide` agrees with, after the first line:
//!
//! 1. **Tasks a filter or a search hides** (`filtered`) say `empty.filtered`, whatever the surface
//!    is (ADEV-1518). Every other line claims there are no tasks, a featured list's included.
//! 2. **A featured list** (browsed read-only, to copy) says `empty.featured`, whatever it is.
//! 3. **A system list** says its own line: Today, My Tasks, Assigned, Not in a list, Public.
//! 4. **A project** with no lists says `empty.no_lists`; with lists but no tasks, `empty.project`.
//! 5. **A list** is Public, else Shared (more than one member), else Personal; a list of no
//!    known kind says `empty.default`, or `empty.default_no_name` with no name to say.
//!
//! **A viewer who may not add a task** (`canAdd: false`) is never asked for one (ADEV-1533): a line
//! above that asks for a task becomes `empty.read_only`. The lines that ask for none stay.
//!
//! `art` is always `astrid`: the character beside a speech bubble. It is in the answer so a
//! surface that later draws something else (a project's dashed box is the one to retire) is a
//! change here and not a fork in a client.
//!
//! **The add-task prompt** (`showAddPrompt`) stays when the viewer can add here and the list is
//! not a featured one; a project with no lists has nowhere to add to. A filter does not change it.

use serde::{Deserialize, Serialize};

/// What is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// A list, a system list included.
    List,
    /// A project: its lists' tasks together.
    Project,
}

/// The system lists that have a line of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum SystemList {
    Today,
    MyTasks,
    Assigned,
    NotInList,
    Public,
}

/// What the rule needs to know about the surface.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub surface: Surface,
    /// Which system list this is, when it is one.
    #[serde(default)]
    pub system: Option<SystemList>,
    /// The list is public.
    #[serde(default)]
    pub public: bool,
    /// People on the list, the owner included. More than one makes it shared.
    #[serde(default)]
    pub member_count: u32,
    /// Browsing a featured list read-only, to copy it.
    #[serde(default)]
    pub featured: bool,
    /// How many lists a project holds. Ignored for a list.
    #[serde(default)]
    pub list_count: u32,
    /// The list's name, if it has one to say.
    #[serde(default)]
    pub list_name: Option<String>,
    /// The viewer may add a task here. Defaults to true.
    #[serde(default = "yes")]
    pub can_add: bool,
    /// There are tasks here, and a filter or a search hides every one of them. Defaults to false.
    #[serde(default)]
    pub filtered: bool,
}

fn yes() -> bool {
    true
}

/// The answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub message_key: &'static str,
    /// The name `empty.default` says, when that is the key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list_name: Option<String>,
    pub art: &'static str,
    pub show_add_prompt: bool,
}

const ALL_KEYS: [&str; 14] = [
    "empty.filtered",
    "empty.read_only",
    "empty.featured",
    "empty.today",
    "empty.my_tasks",
    "empty.assigned",
    "empty.not_in_list",
    "empty.shared",
    "empty.public",
    "empty.personal",
    "empty.default",
    "empty.default_no_name",
    "empty.no_lists",
    "empty.project",
];

/// Every key the rule asks a client to say.
pub fn keys() -> Vec<&'static str> {
    ALL_KEYS.to_vec()
}

/// Whether a line asks the reader to add a task, which a viewer who may not add cannot do.
///
/// `empty.no_lists` asks for a list, not a task: a project with no lists has nowhere to add for
/// anybody, its owner included, so `canAdd: false` there does not mean a read-only seat.
fn asks_for_a_task(message_key: &str) -> bool {
    !matches!(
        message_key,
        "empty.filtered"
            | "empty.featured"
            | "empty.my_tasks"
            | "empty.not_in_list"
            | "empty.no_lists"
    )
}

/// What an empty list or project says.
pub fn decide(input: &Input) -> Answer {
    let mut list_name = None;
    let message_key = if input.filtered {
        "empty.filtered"
    } else if input.featured {
        "empty.featured"
    } else if let Some(system) = input.system {
        match system {
            SystemList::Today => "empty.today",
            SystemList::MyTasks => "empty.my_tasks",
            SystemList::Assigned => "empty.assigned",
            SystemList::NotInList => "empty.not_in_list",
            SystemList::Public => "empty.public",
        }
    } else if input.surface == Surface::Project {
        if input.list_count == 0 {
            "empty.no_lists"
        } else {
            "empty.project"
        }
    } else if input.public {
        "empty.public"
    } else if input.member_count > 1 {
        "empty.shared"
    } else if input.member_count == 1 {
        "empty.personal"
    } else {
        match input.list_name.as_deref().filter(|name| !name.is_empty()) {
            Some(name) => {
                list_name = Some(name.to_string());
                "empty.default"
            }
            None => "empty.default_no_name",
        }
    };
    let message_key = if !input.can_add && asks_for_a_task(message_key) {
        list_name = None;
        "empty.read_only"
    } else {
        message_key
    };
    let nowhere_to_add = input.surface == Surface::Project && input.list_count == 0;
    Answer {
        message_key,
        list_name,
        art: "astrid",
        show_add_prompt: input.can_add && !input.featured && !nowhere_to_add,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Input {
        Input {
            surface: Surface::List,
            system: None,
            public: false,
            member_count: 1,
            featured: false,
            list_count: 0,
            list_name: None,
            can_add: true,
            filtered: false,
        }
    }

    fn key(input: &Input) -> &'static str {
        decide(input).message_key
    }

    #[test]
    fn hidden_tasks_are_not_an_empty_list_whatever_it_is_adev_1518() {
        let my_tasks = Input {
            system: Some(SystemList::MyTasks),
            ..list()
        };
        let named = Input {
            member_count: 0,
            list_name: Some("Groceries".to_string()),
            ..list()
        };
        let public = Input {
            public: true,
            ..list()
        };
        let shared = Input {
            member_count: 2,
            ..list()
        };
        let featured = Input {
            featured: true,
            ..public.clone()
        };
        let project = Input {
            surface: Surface::Project,
            list_count: 2,
            ..list()
        };
        for input in [list(), my_tasks, named, public, shared, featured, project] {
            let filtered = Input {
                filtered: true,
                ..input.clone()
            };
            let answer = decide(&filtered);
            assert_eq!(answer.message_key, "empty.filtered", "{input:?}");
            assert_eq!(answer.list_name, None);
            // The filter changes the words and not who may add.
            assert_eq!(answer.show_add_prompt, decide(&input).show_add_prompt);
        }
    }

    #[test]
    fn a_featured_list_says_copy_it_whatever_it_is_adev_945() {
        let input = Input {
            featured: true,
            public: true,
            ..list()
        };
        assert_eq!(key(&input), "empty.featured");
        assert!(!decide(&input).show_add_prompt);
    }

    #[test]
    fn a_system_list_has_its_own_line_adev_945() {
        for (system, expected) in [
            (SystemList::Today, "empty.today"),
            (SystemList::MyTasks, "empty.my_tasks"),
            (SystemList::Assigned, "empty.assigned"),
            (SystemList::NotInList, "empty.not_in_list"),
            (SystemList::Public, "empty.public"),
        ] {
            let input = Input {
                system: Some(system),
                ..list()
            };
            assert_eq!(key(&input), expected);
        }
    }

    #[test]
    fn a_list_is_public_then_shared_then_personal_adev_945() {
        let public = Input {
            public: true,
            member_count: 3,
            ..list()
        };
        assert_eq!(key(&public), "empty.public");
        let shared = Input {
            member_count: 2,
            ..list()
        };
        assert_eq!(key(&shared), "empty.shared");
        assert_eq!(key(&list()), "empty.personal");
    }

    #[test]
    fn a_list_of_no_known_kind_names_itself_when_it_can_adev_945() {
        let named = Input {
            member_count: 0,
            list_name: Some("Groceries".to_string()),
            ..list()
        };
        let answer = decide(&named);
        assert_eq!(answer.message_key, "empty.default");
        assert_eq!(answer.list_name.as_deref(), Some("Groceries"));
        let nameless = Input {
            member_count: 0,
            list_name: Some(String::new()),
            ..list()
        };
        assert_eq!(key(&nameless), "empty.default_no_name");
        assert_eq!(decide(&nameless).list_name, None);
    }

    #[test]
    fn a_project_says_so_instead_of_drawing_nothing_adev_945() {
        let project = Input {
            surface: Surface::Project,
            list_count: 2,
            ..list()
        };
        assert_eq!(key(&project), "empty.project");
        assert!(decide(&project).show_add_prompt);
        let no_lists = Input {
            list_count: 0,
            ..project
        };
        assert_eq!(key(&no_lists), "empty.no_lists");
        assert!(!decide(&no_lists).show_add_prompt);
    }

    #[test]
    fn a_viewer_who_cannot_add_gets_no_prompt_adev_945() {
        let input = Input {
            can_add: false,
            ..list()
        };
        assert!(!decide(&input).show_add_prompt);
        assert_eq!(decide(&input).art, "astrid");
    }

    #[test]
    fn a_read_only_viewer_is_not_asked_for_a_task_adev_1533() {
        let shared = Input {
            member_count: 2,
            ..list()
        };
        let public = Input {
            public: true,
            ..list()
        };
        let named = Input {
            member_count: 0,
            list_name: Some("Groceries".to_string()),
            ..list()
        };
        let nameless = Input {
            member_count: 0,
            ..list()
        };
        let today = Input {
            system: Some(SystemList::Today),
            ..list()
        };
        let assigned = Input {
            system: Some(SystemList::Assigned),
            ..list()
        };
        let public_tasks = Input {
            system: Some(SystemList::Public),
            ..list()
        };
        let project = Input {
            surface: Surface::Project,
            list_count: 2,
            ..list()
        };
        for input in [
            list(),
            shared,
            public,
            named,
            nameless,
            today,
            assigned,
            public_tasks,
            project,
        ] {
            assert_ne!(key(&input), "empty.read_only", "{input:?}");
            let answer = decide(&Input {
                can_add: false,
                ..input.clone()
            });
            assert_eq!(answer.message_key, "empty.read_only", "{input:?}");
            assert_eq!(answer.list_name, None);
            assert!(!answer.show_add_prompt);
        }
    }

    #[test]
    fn a_line_that_asks_for_no_task_stays_for_a_read_only_viewer_adev_1533() {
        let my_tasks = Input {
            system: Some(SystemList::MyTasks),
            ..list()
        };
        let not_in_list = Input {
            system: Some(SystemList::NotInList),
            ..list()
        };
        let featured = Input {
            featured: true,
            ..list()
        };
        let filtered = Input {
            filtered: true,
            ..list()
        };
        // Nowhere to add yet is not a read-only seat: the owner of a new project gets this too.
        let no_lists = Input {
            surface: Surface::Project,
            ..list()
        };
        for input in [my_tasks, not_in_list, featured, filtered, no_lists] {
            let read_only = Input {
                can_add: false,
                ..input.clone()
            };
            assert_eq!(key(&read_only), key(&input), "{input:?}");
        }
    }

    #[test]
    fn every_key_is_in_the_empty_namespace_adev_945() {
        assert!(keys().iter().all(|key| key.starts_with("empty.")));
    }
}
