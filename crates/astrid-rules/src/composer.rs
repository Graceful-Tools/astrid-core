//! The composer: what the add-task input shows and does on one surface (ADEV-943, from
//! `astrid-web/docs/specs/SHARED_PATTERNS.md` row C1).
//!
//! The core already owned the composer's pieces — [`crate::parse::quick_add`] (placement, layout,
//! placeholder, `#list`), [`crate::parse::smart`], `quickAddDefaults`, `assigneeOptions`,
//! [`crate::rows::list_picks`] — but nothing answered the whole question "what does the composer
//! do *here*", so each surface wired the pieces itself and they drifted: web had four different
//! "may this person add here" gates, iOS called `QuickAddTaskView` three ways, and the List row
//! took four fixes across two repos in one week. One question, one answer:
//!
//! - **The gate.** `can_add` is [`crate::permissions::can_edit_tasks`] on the list the task would
//!   land in, with its project joined from `projects` (ADEV-1514: a project's people add to its
//!   lists with no seat there); on a surface with several destinations, any one the viewer may add
//!   to. A viewer of a public list that is not collaborative cannot add, but may copy tasks out:
//!   `copy_only`. Nobody signed in can do neither.
//! - **Placement, layout and placeholder** are [`crate::parse::quick_add`]'s answers for the width
//!   class. A board column, and the share sheet, are always inline — a bar fixed to the bottom of
//!   the screen has no column to belong to.
//!   On a `regular` list or project the bar is `columnFooter`: the foot of the list's own column,
//!   beside the message panel (ADEV-1156). `wide` stays `inline` (the Mac's list composer is on top).
//! - **The rows** the options sheet shows, in order: `list`, `who`, `priority`, `due`.
//!   - `list` only where there is somewhere to choose: more than one destination, or the share
//!     sheet, whose whole job is choosing one. The list surface never has it — the list is where
//!     you are. A project with one list has no row (nothing to choose), and its defaults come from
//!     that list.
//!   - `who` follows the picked list: the client asks `assigneeOptions` for the list the task will
//!     land in. The share sheet has none — it files for yourself.
//!   - **`due` is on every surface** (decided in ADEV-943): iOS's sheet is the reference, and a due
//!     date is the field people reach for first after the title.
//! - **`defaults`** names the list whose defaults the new task takes (what `quickAddDefaults` is
//!   asked with) and the column's status role, and says whether the picked list replaces it.
//! - **`after_create`**: the list and the global entry open the new task; everywhere else the
//!   composer stays for the next one (iOS: the list opens the new task, the board does not).

use serde::{Deserialize, Serialize};

use crate::model::{Project, TaskList};
use crate::parse::quick_add::{placeholder, Layout, Placement};
use crate::permissions::{access_in, can_edit_tasks, role_in_list, ListRole};
use crate::rows::list_picks::{is_destination, ListPick};

/// Where the composer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// One list's task list (or My Tasks, which has no `list`).
    List,
    /// A column of a list's status board.
    BoardColumn,
    /// A project's task list: the destinations are the project's lists.
    Project,
    /// A column of a project's status board.
    ProjectBoardColumn,
    /// The share sheet / extension.
    Share,
    /// The global quick-entry (a hotkey, a widget, the "+" with no list behind it).
    GlobalEntry,
}

/// How much room the surface has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum WidthClass {
    Compact,
    #[default]
    Regular,
    Wide,
}

/// Who is asking.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Viewer {
    /// Absent before anybody is signed in.
    #[serde(default)]
    pub user_id: Option<String>,
}

/// One composer question.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub surface: Surface,
    /// The list the surface is on. Absent for My Tasks and the other synthesised views, and for
    /// the surfaces that have none.
    #[serde(default)]
    pub list: Option<Box<TaskList>>,
    /// The destinations on offer: a project's lists, or every list a share can file into.
    #[serde(default)]
    pub lists: Vec<TaskList>,
    /// The projects those lists are in, with their members (ADEV-1514). Absent, somebody who may
    /// add only through the project is not offered it.
    #[serde(default)]
    pub projects: Vec<Project>,
    /// The column's status role, on a board column.
    #[serde(default)]
    pub status_role: Option<String>,
    #[serde(default)]
    pub viewer: Viewer,
    #[serde(default)]
    pub width_class: WidthClass,
}

/// What to do once the task exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum AfterCreate {
    OpenTask,
    Stay,
}

/// One row of the options sheet. Ids are stable: `list`, `who`, `priority`, `due`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: &'static str,
    /// The `list` row's choices. Absent on the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<ListPick>>,
}

impl Row {
    fn plain(id: &'static str) -> Self {
        Row { id, choices: None }
    }
}

/// The prompt, as [`crate::parse::quick_add::Placeholder`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub key: &'static str,
    pub list_name: Option<String>,
}

/// What a new task starts as: ask `quickAddDefaults` with this list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Defaults {
    /// The list whose defaults apply. `None` is My Tasks (the viewer is the assignee) or a surface
    /// whose destination is not chosen yet.
    pub list_id: Option<String>,
    /// The board column's status role.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_role: Option<String>,
    /// The `list` row replaces `list_id`, and `who` is read again for the list picked.
    pub follows_picked_list: bool,
}

/// The composer, whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Composer {
    pub can_add: bool,
    /// Cannot add, but may copy the list's tasks into their own (a public, non-collaborative list).
    pub copy_only: bool,
    pub placement: &'static str,
    pub layout: &'static str,
    pub placeholder: Prompt,
    pub defaults: Defaults,
    pub rows: Vec<Row>,
    pub after_create: AfterCreate,
}

fn may_add(input: &Input, list: &TaskList) -> bool {
    input
        .viewer
        .user_id
        .as_deref()
        .is_some_and(|user| can_edit_tasks(user, &access_in(list, &input.projects)))
}

/// Answer the composer for one surface.
pub fn composer(input: &Input) -> Composer {
    let surface = input.surface;
    let viewer = &input.viewer;

    // Where a task could land, and the ones this viewer may add to.
    let offered: Vec<&TaskList> = if input.lists.is_empty() {
        input.list.as_deref().into_iter().collect()
    } else {
        input.lists.iter().collect()
    };
    let destinations: Vec<&TaskList> = offered
        .into_iter()
        .filter(|list| is_destination(list) && list.is_domain_list())
        .collect();
    let addable: Vec<&TaskList> = destinations
        .iter()
        .copied()
        .filter(|list| may_add(input, list))
        .collect();

    let signed_in = viewer.user_id.is_some();
    let on_one_list = matches!(surface, Surface::List | Surface::BoardColumn);
    // A surface bound to one list is gated on it; My Tasks (no list) only on being signed in; a
    // surface with several destinations on any one of them.
    let can_add = match (on_one_list, input.list.as_deref()) {
        (true, Some(list)) => may_add(input, list),
        (true, None) if input.lists.is_empty() => signed_in,
        _ => !addable.is_empty(),
    };
    let copy_only = !can_add
        && on_one_list
        && input.list.as_deref().is_some_and(|list| {
            // A viewer by the public fallback only: somebody with a real seat is not "copying".
            viewer.user_id.as_deref().is_some_and(|user| {
                role_in_list(user, &access_in(list, &input.projects)) == Some(ListRole::Viewer)
            }) && list.privacy == Some(crate::model::Privacy::Public)
        });

    let inline_only = matches!(
        surface,
        Surface::BoardColumn | Surface::ProjectBoardColumn | Surface::Share
    );
    // The phone's bar floats over the whole screen; the tablet's belongs to the list column (the iPad
    // app, design/EXCEPTIONS.md W3); the desktop's sits on top of the list (X8, the Mac).
    let placement = match input.width_class {
        _ if inline_only => Placement::Inline,
        WidthClass::Compact => Placement::FixedBottom,
        WidthClass::Regular if matches!(surface, Surface::List | Surface::Project) => {
            Placement::ColumnFooter
        }
        _ => Placement::Inline,
    };
    let layout = match input.width_class {
        WidthClass::Compact => Layout::OneColumn,
        WidthClass::Regular => Layout::TwoColumn,
        WidthClass::Wide => Layout::ThreeColumn,
    };
    let list_name = match surface {
        Surface::List | Surface::BoardColumn => input.list.as_deref().map(|l| l.name.as_str()),
        _ => None,
    };
    // ADEV-1239: the iPhone's board column says "Add a task", as its list bar does.
    let board_column = matches!(surface, Surface::BoardColumn | Surface::ProjectBoardColumn);
    let prompt = if board_column && input.width_class == WidthClass::Compact {
        placeholder(Placement::FixedBottom, Some(layout), None)
    } else {
        placeholder(placement, Some(layout), list_name)
    };

    let shows_list_row = can_add
        && match surface {
            Surface::List => false,
            Surface::Share => !addable.is_empty(),
            _ => addable.len() > 1,
        };
    let mut rows = Vec::new();
    if can_add {
        if shows_list_row {
            rows.push(Row {
                id: "list",
                choices: Some(
                    addable
                        .iter()
                        .map(|list| ListPick {
                            id: list.id.clone(),
                            name: list.name.clone(),
                            color: list.display_color().to_string(),
                        })
                        .collect(),
                ),
            });
        }
        if surface != Surface::Share {
            rows.push(Row::plain("who"));
        }
        rows.push(Row::plain("priority"));
        rows.push(Row::plain("due"));
    }

    // The one list the task lands in, when there is exactly one.
    let list_id = match (on_one_list, input.list.as_deref()) {
        (true, Some(list)) => Some(list.id.clone()),
        _ if addable.len() == 1 => Some(addable[0].id.clone()),
        _ => None,
    };

    Composer {
        can_add,
        copy_only,
        placement: match placement {
            Placement::Inline => "inline",
            Placement::FixedBottom => "fixedBottom",
            Placement::ColumnFooter => "columnFooter",
        },
        layout: match layout {
            Layout::OneColumn => "oneColumn",
            Layout::TwoColumn => "twoColumn",
            Layout::ThreeColumn => "threeColumn",
        },
        placeholder: Prompt {
            key: prompt.key,
            list_name: prompt.list_name,
        },
        defaults: Defaults {
            list_id,
            status_role: input
                .status_role
                .clone()
                .filter(|_| matches!(surface, Surface::BoardColumn | Surface::ProjectBoardColumn)),
            follows_picked_list: shows_list_row,
        },
        rows,
        after_create: match surface {
            Surface::List | Surface::GlobalEntry => AfterCreate::OpenTask,
            _ => AfterCreate::Stay,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Privacy;

    fn owned(id: &str, name: &str) -> TaskList {
        let mut list = TaskList::new(id, name);
        list.owner_id = Some("me".to_string());
        list
    }

    fn ask(surface: Surface, list: Option<TaskList>, lists: Vec<TaskList>) -> Composer {
        composer(&Input {
            surface,
            list: list.map(Box::new),
            lists,
            projects: vec![],
            status_role: None,
            viewer: Viewer {
                user_id: Some("me".to_string()),
            },
            width_class: WidthClass::Regular,
        })
    }

    fn row_ids(composer: &Composer) -> Vec<&'static str> {
        composer.rows.iter().map(|row| row.id).collect()
    }

    #[test]
    fn a_list_has_no_list_row_and_opens_the_new_task_adev_943() {
        let composer = ask(Surface::List, Some(owned("a", "Work")), vec![]);
        assert!(composer.can_add);
        assert_eq!(row_ids(&composer), ["who", "priority", "due"]);
        assert_eq!(composer.after_create, AfterCreate::OpenTask);
        assert_eq!(composer.defaults.list_id.as_deref(), Some("a"));
    }

    #[test]
    fn a_project_with_several_lists_picks_one_and_stays_adev_943() {
        let composer = ask(
            Surface::Project,
            None,
            vec![owned("a", "Work"), owned("b", "Home")],
        );
        assert_eq!(row_ids(&composer), ["list", "who", "priority", "due"]);
        assert_eq!(composer.rows[0].choices.as_ref().map(Vec::len), Some(2));
        assert!(composer.defaults.follows_picked_list);
        assert_eq!(composer.defaults.list_id, None);
        assert_eq!(composer.after_create, AfterCreate::Stay);
    }

    #[test]
    fn a_project_with_one_list_has_nothing_to_choose_adev_943() {
        let composer = ask(Surface::Project, None, vec![owned("a", "Work")]);
        assert_eq!(row_ids(&composer), ["who", "priority", "due"]);
        assert_eq!(composer.defaults.list_id.as_deref(), Some("a"));
        assert!(!composer.defaults.follows_picked_list);
    }

    #[test]
    fn a_read_only_public_list_is_copy_only_adev_943() {
        let mut list = TaskList::new("p", "Recipes");
        list.owner_id = Some("someone-else".to_string());
        list.privacy = Some(Privacy::Public);
        let composer = ask(Surface::List, Some(list), vec![]);
        assert!(!composer.can_add);
        assert!(composer.copy_only);
        assert!(composer.rows.is_empty());
    }

    #[test]
    fn nobody_signed_in_cannot_add_adev_943() {
        let composer = composer(&Input {
            surface: Surface::List,
            list: None,
            lists: vec![],
            projects: vec![],
            status_role: None,
            viewer: Viewer::default(),
            width_class: WidthClass::Regular,
        });
        assert!(!composer.can_add && !composer.copy_only);
    }

    #[test]
    fn a_board_column_is_inline_carries_its_status_and_stays_adev_943() {
        let composer = composer(&Input {
            surface: Surface::BoardColumn,
            list: Some(Box::new(owned("a", "Work"))),
            lists: vec![],
            projects: vec![],
            status_role: Some("doing".to_string()),
            viewer: Viewer {
                user_id: Some("me".to_string()),
            },
            width_class: WidthClass::Compact,
        });
        assert_eq!(composer.placement, "inline");
        assert_eq!(composer.defaults.status_role.as_deref(), Some("doing"));
        assert_eq!(composer.after_create, AfterCreate::Stay);
    }

    /// ADEV-1239: the iPhone's column add bar says "Add a task", not "Add a new task".
    #[test]
    fn a_compact_board_column_says_add_a_task_adev_1239() {
        for surface in [Surface::BoardColumn, Surface::ProjectBoardColumn] {
            let composer = composer(&Input {
                surface,
                list: Some(Box::new(owned("a", "Work"))),
                lists: vec![owned("a", "Work")],
                projects: vec![],
                status_role: Some("doing".to_string()),
                viewer: Viewer {
                    user_id: Some("me".to_string()),
                },
                width_class: WidthClass::Compact,
            });
            assert_eq!(
                composer.placeholder.key, "tasks.addTaskPlaceholder",
                "{surface:?}"
            );
        }
    }

    #[test]
    fn a_compact_list_is_fixed_to_the_bottom_adev_943() {
        let composer = composer(&Input {
            surface: Surface::List,
            list: None,
            lists: vec![],
            projects: vec![],
            status_role: None,
            viewer: Viewer {
                user_id: Some("me".to_string()),
            },
            width_class: WidthClass::Compact,
        });
        assert!(composer.can_add, "My Tasks needs only a signed-in viewer");
        assert_eq!(composer.placement, "fixedBottom");
        assert_eq!(composer.placeholder.key, "tasks.addTaskPlaceholder");
    }

    #[test]
    fn a_regular_list_or_project_has_its_bar_at_the_foot_of_the_column_adev_1156() {
        let list = ask(Surface::List, Some(owned("a", "Work")), vec![]);
        assert_eq!(list.placement, "columnFooter");
        assert_eq!(list.layout, "twoColumn");
        assert_eq!(list.placeholder.key, "tasks.addTaskPlaceholder");
        let project = ask(Surface::Project, None, vec![owned("a", "Work")]);
        assert_eq!(project.placement, "columnFooter");
        for surface in [
            Surface::BoardColumn,
            Surface::ProjectBoardColumn,
            Surface::GlobalEntry,
        ] {
            let other = ask(surface, Some(owned("a", "Work")), vec![owned("a", "Work")]);
            assert_eq!(other.placement, "inline", "{surface:?}");
        }
    }

    #[test]
    fn the_share_sheet_chooses_a_list_and_has_no_who_adev_943() {
        let composer = ask(Surface::Share, None, vec![owned("a", "Work")]);
        assert_eq!(row_ids(&composer), ["list", "priority", "due"]);
    }
}
