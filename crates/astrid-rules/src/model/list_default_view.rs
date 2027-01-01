//! A list's default view: the sort and filters an owner or admin chose for everyone with no view of
//! their own (ADEV-694). The spec is `docs/LIST_DEFAULT_VIEW.md`.

use serde::{Deserialize, Serialize};

use super::list::TaskList;
use crate::rows::filter_picks::is_filtered;

/// `listDefaultView` on the wire (web ADEV-1711), and the body that sets it. Every key is written,
/// `null` for one not set. Board state is not here: it is per person only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct ListDefaultView {
    pub sort_by: Option<String>,
    pub filter_priority: Option<String>,
    pub filter_assignee: Option<String>,
    pub filter_due_date: Option<String>,
    pub filter_completion: Option<String>,
    pub filter_repeating: Option<String>,
    pub filter_assigned_by: Option<String>,
    pub filter_in_lists: Option<String>,
}

impl ListDefaultView {
    /// The view `list` shows, as a default to set.
    pub fn of(list: &TaskList) -> Self {
        ListDefaultView {
            sort_by: list.sort_by.clone(),
            filter_priority: list.filter_priority.clone(),
            filter_assignee: list.filter_assignee.clone(),
            filter_due_date: list.filter_due_date.clone(),
            filter_completion: list.filter_completion.clone(),
            filter_repeating: list.filter_repeating.clone(),
            filter_assigned_by: list.filter_assigned_by.clone(),
            filter_in_lists: list.filter_in_lists.clone(),
        }
    }

    /// Put this view on `list`, as the person who follows it sees it: with no board state hidden.
    pub fn show_on(self, list: &mut TaskList) {
        list.sort_by = self.sort_by;
        list.filter_priority = self.filter_priority;
        list.filter_assignee = self.filter_assignee;
        list.filter_due_date = self.filter_due_date;
        list.filter_completion = self.filter_completion;
        list.filter_repeating = self.filter_repeating;
        list.filter_assigned_by = self.filter_assigned_by;
        list.filter_in_lists = self.filter_in_lists;
        list.filter_hidden_statuses = None;
    }

    /// This view, or `None` when it chooses nothing, which the server calls having no default: no
    /// filter on, and the sort unset or `auto`, as every new list is saved.
    pub fn chosen(self) -> Option<Self> {
        let mut shown = TaskList::default();
        self.clone().show_on(&mut shown);
        (shown.chosen_sort().is_some() || is_filtered(&shown)).then_some(self)
    }
}
