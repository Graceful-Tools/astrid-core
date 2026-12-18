//! The header of a list, a system list, a saved view, a project and a board: which controls it
//! shows, in what order, and what each opens (ADEV-945, from the shared-patterns analysis, row C3).
//!
//! Web assembled the same buttons in four places and needed five fixes to make a project's header
//! the list's (and on a system list the funnel opened settings instead of sort and filters); iOS
//! has three header implementations. The order and the visibility are decided here, once. A
//! client draws the control each id names and opens what `opens` says.
//!
//! The order is web's and the Mac's: **sidebarToggle, title, viewSwitch, funnel, gear, share,
//! chatToggle**. Ids and what they open:
//!
//! | id | shown | opens |
//! |---|---|---|
//! | `sidebarToggle` | a narrow screen always (the sidebar is a drawer); a wide one only while the sidebar is collapsed | `sidebar` |
//! | `title` | always | nothing |
//! | `viewSwitch` | a list with a project board, and a project: List / Board, icons only | `view` |
//! | `funnel` | everywhere the viewer's own sort and filters apply: **every** surface, system lists and saved views included | `sortAndFilters` |
//! | `gear` | a list or a project the viewer may manage; never a system list or a saved view, which have no list to configure | `listSettings` / `projectSettings` |
//! | `share` | a list or a project the viewer may manage | `share` |
//! | `chatToggle` | a list's board, while its messages pane is hidden | `chatPane` |
//!
//! **Read-only browsing hides the funnel, gear and share**: a featured list (browsed to copy it),
//! and a public list the viewer does not manage. The funnel is the viewer's own state, but it is
//! hidden there because web's rule always has been (`canUseListControls`).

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
    /// The list is public.
    #[serde(default)]
    pub public: bool,
    /// Browsing someone else's featured list, read-only.
    #[serde(default)]
    pub featured: bool,
    /// The sidebar is collapsed (a wide screen).
    #[serde(default)]
    pub sidebar_collapsed: bool,
    /// The list's messages pane is hidden.
    #[serde(default)]
    pub chat_pane_hidden: bool,
    /// The list can be drawn as a board (a list with a project board). A project always can.
    #[serde(default)]
    pub has_board: bool,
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
    let named = matches!(input.surface, Surface::List | Surface::Project);
    let read_only = input.featured || (input.public && !input.can_manage);
    let mut out = Vec::new();
    if input.width == Width::Compact || input.sidebar_collapsed {
        out.push(control("sidebarToggle", "sidebar"));
    }
    out.push(Control {
        id: "title",
        opens: None,
    });
    if input.surface == Surface::Project || (input.surface == Surface::List && input.has_board) {
        out.push(control("viewSwitch", "view"));
    }
    // Sort and filters are the viewer's own, so a system list and a saved view have them too;
    // only read-only browsing of a named list takes them away.
    if !(named && read_only) {
        out.push(control("funnel", "sortAndFilters"));
    }
    if named && !read_only {
        let opens = if input.surface == Surface::Project {
            "projectSettings"
        } else {
            "listSettings"
        };
        out.push(control("gear", opens));
        if input.can_manage {
            out.push(control("share", "share"));
        }
    }
    if input.surface == Surface::List && input.view == View::Board && input.chat_pane_hidden {
        out.push(control("chatToggle", "chatPane"));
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
            public: false,
            featured: false,
            sidebar_collapsed: false,
            chat_pane_hidden: false,
            has_board: false,
        }
    }

    fn ids(input: &Input) -> Vec<&'static str> {
        controls(input).iter().map(|control| control.id).collect()
    }

    #[test]
    fn a_list_you_manage_has_title_funnel_gear_share_adev_945() {
        assert_eq!(
            ids(&input(Surface::List)),
            ["title", "funnel", "gear", "share"]
        );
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
    fn a_project_has_the_lists_controls_with_its_own_settings_adev_945() {
        let header = controls(&input(Surface::Project));
        assert_eq!(
            header.iter().map(|c| c.id).collect::<Vec<_>>(),
            ["title", "viewSwitch", "funnel", "gear", "share"]
        );
        assert_eq!(header[3].opens, Some("projectSettings"));
    }

    #[test]
    fn the_view_switch_follows_a_lists_board_adev_945() {
        let with_board = Input {
            has_board: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&with_board)[1], "viewSwitch");
        assert!(!ids(&input(Surface::SavedView)).contains(&"viewSwitch"));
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
    fn a_public_list_you_do_not_manage_and_a_featured_one_are_read_only_adev_945() {
        let public = Input {
            public: true,
            can_manage: false,
            ..input(Surface::List)
        };
        assert_eq!(ids(&public), ["title"]);
        let featured = Input {
            featured: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&featured), ["title"]);
        let own_public = Input {
            public: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&own_public), ["title", "funnel", "gear", "share"]);
    }

    #[test]
    fn a_member_who_does_not_manage_gets_the_gear_but_not_share_adev_945() {
        let member = Input {
            can_manage: false,
            ..input(Surface::List)
        };
        assert_eq!(ids(&member), ["title", "funnel", "gear"]);
    }

    #[test]
    fn a_list_board_with_its_messages_hidden_offers_them_back_adev_945() {
        let board = Input {
            view: View::Board,
            has_board: true,
            chat_pane_hidden: true,
            ..input(Surface::List)
        };
        assert_eq!(ids(&board).last(), Some(&"chatToggle"));
        let shown = Input {
            chat_pane_hidden: false,
            ..board
        };
        assert!(!ids(&shown).contains(&"chatToggle"));
    }
}
