//! The header of a list, a system list, a saved view, a project and a board: which controls it
//! shows, in what order, and what each opens (ADEV-945, from the shared-patterns analysis, row C3;
//! iOS's controls since ADEV-997, because iOS wins a divergence).
//!
//! Web assembled the same buttons in four places and needed five fixes to make a project's header
//! the list's (and on a system list the funnel opened settings instead of sort and filters); iOS
//! has three header implementations. The order and the visibility are decided here, once. A
//! client draws the control each id names and opens what `opens` says.
//!
//! The order is **sidebarToggle, title, copy, viewSwitch, fullScreen, funnel, gear**. Ids and what
//! they open:
//!
//! | id | shown | opens |
//! |---|---|---|
//! | `sidebarToggle` | a narrow screen always (the sidebar is a drawer); a wide one only while the sidebar is collapsed | `sidebar` |
//! | `title` | always | nothing |
//! | `copy` | a featured list, browsed to copy it | `copyList` |
//! | `viewSwitch` | a project; a list (not featured) with a board, or whose messages are not pinned beside it; a system list whose messages are not beside it. On a list it is the rotator list → messages → board, so it is also the way back to a hidden messages pane | `view` |
//! | `fullScreen` | a board on a wide screen: a project's, or a list's while its messages are beside it | `fullScreen` |
//! | `funnel` | the viewer's own sort and filters: system lists, saved views and projects. A named list has none: its gear is the funnel (it turns into one while filters hide tasks, and opens List Settings › Filters) | `sortAndFilters` |
//! | `gear` | a list the viewer has a role on; a project with Project Mode on. Never a system list or a saved view, which have no list to configure | `listSettings` / `projectSettings` |
//!
//! **No share in the header**: sharing is in a list's or a project's settings. **No chat toggle**:
//! the list's rotator (`viewSwitch`) brings the messages back.
//!
//! **Read-only browsing** is a featured list (browsed to copy it: title and copy) and a public list
//! the viewer has no role on (a passer-by: no gear, but the rotator still turns to its messages).
//! A member who does not administer the list keeps the gear (`ListPermissions.canOpenSettings`).

use serde::{Deserialize, Serialize};

/// What the header sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// A list the viewer can name: private, shared or public.
    List,
    /// Today, My Tasks, Assigned, Not in a list, Public.
    SystemList,
    /// A saved view.
    SavedView,
    /// A project.
    Project,
}

/// Which way the surface is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum View {
    #[default]
    List,
    /// The board, of a list or of a project.
    Board,
}

/// How much room there is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Width {
    /// One column: the sidebar is a drawer.
    Compact,
    /// Two columns or more.
    #[default]
    Regular,
}

const fn yes() -> bool {
    true
}

/// What the header needs to know.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub surface: Surface,
    #[serde(default)]
    pub view: View,
    #[serde(default)]
    pub width: Width,
    /// The viewer owns or administers the list (or the project).
    #[serde(default)]
    pub can_manage: bool,
    /// The viewer has a role on the list without administering it (a member). Only a public list
    /// asks: a private or shared list the viewer can see is one they have a role on.
    #[serde(default)]
    pub member: bool,
    /// The list is public.
    #[serde(default)]
    pub public: bool,
    /// Browsing someone else's featured list, read-only.
    #[serde(default)]
    pub featured: bool,
    /// The sidebar is collapsed (a wide screen).
    #[serde(default)]
    pub sidebar_collapsed: bool,
    /// The list's messages are not pinned in their own pane beside it.
    #[serde(default)]
    pub chat_pane_hidden: bool,
    /// The list can be drawn as a board (a list with a project board). A project always can.
    #[serde(default)]
    pub has_board: bool,
    /// A project's settings are offered (Project Mode is on). Default true.
    #[serde(default = "yes")]
    pub project_mode_offered: bool,
}

/// One control.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Control {
    pub id: &'static str,
    /// What it opens; absent for the title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opens: Option<&'static str>,
}

const fn control(id: &'static str, opens: &'static str) -> Control {
    Control {
        id,
        opens: Some(opens),
    }
}

/// The header's controls, in order.
pub fn controls(input: &Input) -> Vec<Control> {
    let list = input.surface == Surface::List;
    let project = input.surface == Surface::Project;
    // A public list the viewer has no role on: they may look, not configure.
    let passer_by = input.public && !input.can_manage && !input.member;
    let read_only = input.featured || passer_by;
    let board = input.view == View::Board;
    let mut out = Vec::new();
    if input.width == Width::Compact || input.sidebar_collapsed {
        out.push(control("sidebarToggle", "sidebar"));
    }
    out.push(Control {
        id: "title",
        opens: None,
    });
    if list && input.featured {
        out.push(control("copy", "copyList"));
    }
    // On a list the switch is the rotator list → messages → board: it is offered whenever it
    // has somewhere to turn to, a board or messages that are not already beside the list. A
    // system list's messages (My Tasks' are the viewer's own channel) turn the same way.
    let system = input.surface == Surface::SystemList;
    let switches = project
        || (list && !input.featured && (input.has_board || input.chat_pane_hidden))
        || (system && input.chat_pane_hidden);
    if switches {
        out.push(control("viewSwitch", "view"));
    }
    // Full screen drops the messages pane and the picker, so on a list it needs them beside it.
    let full_screen_board =
        project || (list && !input.featured && input.has_board && !input.chat_pane_hidden);
    if board && input.width == Width::Regular && full_screen_board {
        out.push(control("fullScreen", "fullScreen"));
    }
    // Sort and filters are the viewer's own. A named list's are behind its gear.
    if !list && !(project && read_only) {
        out.push(control("funnel", "sortAndFilters"));
    }
    if list && !read_only {
        out.push(control("gear", "listSettings"));
    }
    if project && !read_only && input.project_mode_offered {
        out.push(control("gear", "projectSettings"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(surface: Surface) -> Input {
        Input {
            surface,
            view: View::List,
            width: Width::Regular,
            can_manage: true,
            member: false,
            public: false,
            featured: false,
            sidebar_collapsed: false,
            chat_pane_hidden: false,
            has_board: false,
            project_mode_offered: true,
        }
    }

    fn ids(input: &Input) -> Vec<&'static str> {
        controls(input).iter().map(|control| control.id).collect()
    }

    #[test]
    fn a_list_you_manage_has_one_gear_and_no_share_adev_997() {
        let header = controls(&input(Surface::List));
        assert_eq!(
            header.iter().map(|c| c.id).collect::<Vec<_>>(),
            ["title", "gear"]
        );
        assert_eq!(header[1].opens, Some("listSettings"));
    }

    #[test]
    fn a_system_list_s_funnel_opens_sort_and_filters_not_settings_adev_945() {
        let header = controls(&input(Surface::SystemList));
        assert_eq!(
            header.iter().map(|c| c.id).collect::<Vec<_>>(),
            ["title", "funnel"]
        );
        assert_eq!(header[1].opens, Some("sortAndFilters"));
    }

    #[test]
    fn a_project_keeps_its_sort_and_settings_without_share_adev_997() {
        let header = controls(&input(Surface::Project));
        assert_eq!(
            header.iter().map(|c| c.id).collect::<Vec<_>>(),
            ["title", "viewSwitch", "funnel", "gear"]
        );
        assert_eq!(header[3].opens, Some("projectSettings"));
    }

    #[test]
    fn a_projects_gear_needs_project_mode_adev_997() {
        let off = Input {
            project_mode_offered: false,
            ..input(Surface::Project)
        };
        assert_eq!(ids(&off), ["title", "viewSwitch", "funnel"]);
    }

    #[test]
    fn the_rotator_turns_to_a_board_or_to_messages_not_beside_adev_997() {
        let with_board = Input {
            has_board: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&with_board), ["title", "viewSwitch", "gear"]);
        let messages_hidden = Input {
            chat_pane_hidden: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&messages_hidden), ["title", "viewSwitch", "gear"]);
        assert_eq!(ids(&input(Surface::List)), ["title", "gear"]);
        let my_tasks = Input {
            chat_pane_hidden: true,
            ..input(Surface::SystemList)
        };
        assert_eq!(ids(&my_tasks), ["title", "viewSwitch", "funnel"]);
        assert!(!ids(&input(Surface::SavedView)).contains(&"viewSwitch"));
    }

    #[test]
    fn there_is_no_chat_toggle_or_share_anywhere_adev_997() {
        let board = Input {
            view: View::Board,
            has_board: true,
            chat_pane_hidden: true,
            ..input(Surface::List)
        };
        assert!(!ids(&board).contains(&"chatToggle"));
        assert!(!ids(&board).contains(&"share"));
    }

    #[test]
    fn a_wide_board_has_full_screen_after_the_switch_adev_997() {
        let board = Input {
            view: View::Board,
            has_board: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&board), ["title", "viewSwitch", "fullScreen", "gear"]);
        let narrow = Input {
            width: Width::Compact,
            ..board.clone()
        };
        assert!(!ids(&narrow).contains(&"fullScreen"));
        let messages_hidden = Input {
            chat_pane_hidden: true,
            ..board
        };
        assert!(!ids(&messages_hidden).contains(&"fullScreen"));
        let project_board = Input {
            view: View::Board,
            ..input(Surface::Project)
        };
        assert_eq!(
            ids(&project_board),
            ["title", "viewSwitch", "fullScreen", "funnel", "gear"]
        );
        assert!(!ids(&input(Surface::List)).contains(&"fullScreen"));
    }

    #[test]
    fn a_collapsed_sidebar_or_a_narrow_screen_leads_with_its_toggle_adev_945() {
        let collapsed = Input {
            sidebar_collapsed: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&collapsed)[0], "sidebarToggle");
        let narrow = Input {
            width: Width::Compact,
            ..input(Surface::Project)
        };
        assert_eq!(ids(&narrow)[0], "sidebarToggle");
        assert_ne!(ids(&input(Surface::List))[0], "sidebarToggle");
    }

    #[test]
    fn a_featured_list_offers_copy_after_its_title_adev_997() {
        let featured = Input {
            featured: true,
            chat_pane_hidden: true,
            has_board: true,
            ..input(Surface::List)
        };
        let header = controls(&featured);
        assert_eq!(
            header.iter().map(|c| c.id).collect::<Vec<_>>(),
            ["title", "copy"]
        );
        assert_eq!(header[1].opens, Some("copyList"));
    }

    #[test]
    fn a_public_lists_member_keeps_settings_and_the_rotator_adev_997() {
        let passer_by = Input {
            public: true,
            can_manage: false,
            chat_pane_hidden: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&passer_by), ["title", "viewSwitch"]);
        let member = Input {
            member: true,
            ..passer_by.clone()
        };
        assert_eq!(ids(&member), ["title", "viewSwitch", "gear"]);
        let own_public = Input {
            public: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&own_public), ["title", "gear"]);
    }

    #[test]
    fn a_member_of_a_private_list_gets_the_gear_adev_945() {
        let member = Input {
            can_manage: false,
            ..input(Surface::List)
        };
        assert_eq!(ids(&member), ["title", "gear"]);
    }
}
