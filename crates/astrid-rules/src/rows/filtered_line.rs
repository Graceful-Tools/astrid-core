//! The "Filtered" line (ADEV-1706): one thin line under a header that says which filters are on, and
//! takes the person back.
//!
//! > **Filtered:** High priority, Assigned to me  **Clear**
//!
//! One rule for a list, a project, My Tasks and a saved filter, in list view or on a board. A shell
//! hands in the view it holds, draws the answer and decides nothing; no answer, no line. It walks
//! [`FilterField::ALL`], as the sheet and `is_filtered` do, so a filter added there is named here.
//!
//! - **A board** does not apply the completion filter ([`filters::keeps_except_completion`]), so that
//!   one neither shows the line nor is cleared there. Sort is not a filter, and a search is not
//!   handed in.
//! - **The words** are phrases, because a pick's own word ("Me", "High") says nothing away from its
//!   group's title. Each is one key, never glued together, so every language has its own grammar.
//! - **What Clear goes back to** is the view the surface starts from: for somebody who follows a
//!   list's default, that default; for a saved filter, the filters that define it; otherwise no
//!   filters. Where the person is already there, there is nothing to clear and no Clear.
//!
//! ## Clear and the sort
//!
//! Clear keeps the sort. Returning to a list's default deletes the person's own view, sort included,
//! so it is only for somebody with no sort to lose: none of their own, or the default's. One who
//! chose another sort keeps it, and the default's filters (`listDefaultView`, ADEV-1713) are written
//! back to their view. Where the list has no default, or an older server did not say, their filters
//! are turned off. `docs/LIST_DEFAULT_VIEW.md` has the table.
//!
//! ## Hide
//!
//! Hide puts the line away and leaves the filters on (ADEV-1751). The shell keeps what
//! [`HideLine::remember`] holds, for that view and on that device, and [`hidden`] says whether the
//! line stays away: while every filter that is on is one of those remembered. An added or changed
//! filter brings it back, whoever changed it; a sort never does. One taken off is forgotten, so
//! adding it again is adding one. A view hides in list view and on a board at once, so the
//! completion filter counts on a board too.

use std::collections::BTreeMap;

use serde::Serialize;

use super::filter_picks::{self, FilterGroup};
use crate::board::BoardColumn;
use crate::filters::FilterField;
use crate::model::{TaskList, User};
use crate::surface_header::View;

const LABEL_KEY: &str = "filtered.label";
const TWO_KEY: &str = "filtered.two";
const MORE_KEY: &str = "filtered.more";
const SENTENCE_ONE_KEY: &str = "filtered.sentence.one";
const SENTENCE_TWO_KEY: &str = "filtered.sentence.two";
const SENTENCE_MORE_KEY: &str = "filtered.sentence.more";
const CLEAR_KEY: &str = "filtered.clear";
const CLEAR_SENTENCE_KEY: &str = "filtered.clear_sentence";
const HIDE_KEY: &str = "filtered.hide";
const HIDE_SENTENCE_KEY: &str = "filtered.hide_sentence";
const ASSIGNED_TO_KEY: &str = "filtered.assignee.person";
const ASSIGNED_BY_KEY: &str = "filtered.assigned_by.person";

/// The values whose word in the sheet does not stand alone, and the phrase the line says instead.
/// Any other value keeps the sheet's word ("Overdue", "Unassigned", "Daily").
const PHRASES: [(FilterField, &str, &str); 13] = [
    (FilterField::Completion, "all", "filtered.completion.all"),
    (
        FilterField::Assignee,
        "current_user",
        "filtered.assignee.me",
    ),
    (
        FilterField::Assignee,
        "not_current_user",
        "filtered.assignee.others",
    ),
    (FilterField::DueDate, "today", "filtered.due.today"),
    (FilterField::DueDate, "this_week", "filtered.due.this_week"),
    (
        FilterField::DueDate,
        "this_month",
        "filtered.due.this_month",
    ),
    (FilterField::Priority, "3", "filtered.priority.highest"),
    (FilterField::Priority, "2", "filtered.priority.high"),
    (FilterField::Priority, "1", "filtered.priority.medium"),
    (FilterField::Priority, "0", "filtered.priority.low"),
    (
        FilterField::AssignedBy,
        "current_user",
        "filtered.assigned_by.me",
    ),
    (
        FilterField::AssignedBy,
        "not_current_user",
        "filtered.assigned_by.others",
    ),
    (
        FilterField::Repeating,
        "custom",
        "filtered.repeating.custom",
    ),
];

/// Every key the line can ask for, beside the sheet's own ([`filter_picks::keys`]).
pub fn keys() -> Vec<&'static str> {
    let mut keys = vec![
        LABEL_KEY,
        TWO_KEY,
        MORE_KEY,
        SENTENCE_ONE_KEY,
        SENTENCE_TWO_KEY,
        SENTENCE_MORE_KEY,
        CLEAR_KEY,
        CLEAR_SENTENCE_KEY,
        HIDE_KEY,
        HIDE_SENTENCE_KEY,
        ASSIGNED_TO_KEY,
        ASSIGNED_BY_KEY,
    ];
    keys.extend(PHRASES.iter().map(|(_, _, key)| *key));
    keys
}

/// What the line is asked about.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    /// The list as saved for this person; for a project or My Tasks, its saved view in a list's
    /// shape, as the sheet takes it.
    pub list: &'a TaskList,
    /// The filters on screen, when the shell holds some it has not saved. Absent: what is saved.
    pub live: Option<&'a TaskList>,
    pub view: View,
    /// The lists "Also in {list}" can name, and whose people a filter by person can.
    pub lists: &'a [TaskList],
    /// The board's columns, which "Board state" counts.
    pub columns: &'a [BoardColumn],
}

/// One filter that is on, in words.
///
/// With a `titleKey`, the shell says that key; `title` is its one argument (`{list}` or `{name}`),
/// and `shown` and `total` are "{shown} of {total} states"' two. With no `titleKey`, `title` is the
/// words themselves: a board column's own name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FilterName {
    pub field: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_key: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<usize>,
}

/// What a tap on Clear does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClearAction {
    /// Write these filters to the view and nothing else, so the sort stays. `null` clears a field.
    Changes {
        changes: BTreeMap<&'static str, Option<String>>,
    },
    /// Return to the list's default view (`returnToListDefaultView`).
    ReturnToDefaultView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ClearFilters {
    pub title_key: &'static str,
    /// What a screen reader says for the button.
    pub sentence_key: &'static str,
    pub action: ClearAction,
}

/// The line's Hide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct HideLine {
    pub title_key: &'static str,
    /// What a screen reader says for the button.
    pub sentence_key: &'static str,
    /// What the shell keeps for this view after a tap, and hands back as `hidden`. Each is one
    /// filter and its value; a shell stores them and reads nothing in them.
    pub remember: Vec<String>,
}

/// Whether a line that was hidden still is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct HiddenLine {
    pub hidden: bool,
    /// What to keep for this view from now on, in place of what was handed in. Empty: keep nothing.
    pub remember: Vec<String>,
}

/// The line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FilteredLine {
    /// "Filtered:", drawn bold.
    pub label_key: &'static str,
    /// Every filter that is on, in the sheet's order. The line names the first, or the first two.
    pub filters: Vec<FilterName>,
    /// How the names are joined: `{first}` and `{second}`, or `{first}` and `{count}`. Absent with
    /// one filter, whose words are the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_key: Option<&'static str>,
    /// `{count}`: how many filters are not named. Only with three or more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more_count: Option<usize>,
    /// The whole sentence for a screen reader, with the same arguments.
    pub sentence_key: &'static str,
    pub hide: HideLine,
    /// Absent where there is nothing to clear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clear: Option<ClearFilters>,
}

/// The filters `view` applies to a list.
fn applied(view: View) -> impl Iterator<Item = FilterField> {
    FilterField::ALL
        .into_iter()
        .filter(move |field| view == View::List || *field != FilterField::Completion)
}

/// What `list` narrows `field` to, `None` when it does not.
fn narrowed(field: FilterField, list: &TaskList) -> Option<&str> {
    field.saved(list).filter(|_| field.narrows(list))
}

/// A list whose filters say what it is, rather than how somebody is looking at it. My Tasks is
/// synthesised as a virtual list and is not one: its filters are the person's own.
fn is_saved_filter(list: &TaskList) -> bool {
    let virtual_type = list.virtual_list_type.as_deref().unwrap_or_default();
    (list.is_virtual == Some(true) || !virtual_type.is_empty())
        && !TaskList::is_synthesised_id(&list.id)
}

/// The name of the person with this id, from anybody the lists carry.
fn person_name(id: &str, input: &Input<'_>) -> Option<String> {
    let named = |user: &User| {
        let name = user.name.as_deref().filter(|name| !name.trim().is_empty());
        (user.id == id)
            .then_some(name)
            .flatten()
            .map(str::to_string)
    };
    std::iter::once(input.list)
        .chain(input.lists)
        .find_map(|list| {
            list.owner
                .iter()
                .chain(list.members.iter().flatten())
                .chain(list.admins.iter().flatten())
                .chain(
                    list.list_members
                        .iter()
                        .flatten()
                        .filter_map(|member| member.user.as_ref()),
                )
                .find_map(named)
        })
}

/// One value of a single-choice filter, in words. A value the sheet does not offer is said as its
/// group's title ("Date"), so the line never names nothing.
fn value_name(
    field: FilterField,
    value: &str,
    group: &FilterGroup,
    input: &Input<'_>,
) -> FilterName {
    let phrase = PHRASES
        .iter()
        .find(|(of, chosen, _)| *of == field && *chosen == value)
        .map(|(_, _, key)| *key);
    let person_key = match field {
        FilterField::Assignee => Some(ASSIGNED_TO_KEY),
        FilterField::AssignedBy => Some(ASSIGNED_BY_KEY),
        _ => None,
    };
    let pick = group.picks.iter().find(|pick| pick.value == value);
    let (title_key, title) = match (phrase, pick, person_key) {
        (Some(key), _, _) => (key, None),
        (None, Some(pick), _) => (pick.title_key, pick.title.clone()),
        (None, None, Some(key)) => match person_name(value, input) {
            Some(name) => (key, Some(name)),
            None => (group.title_key, None),
        },
        (None, None, None) => (group.title_key, None),
    };
    FilterName {
        field: field.name(),
        title_key: Some(title_key),
        title,
        shown: None,
        total: None,
    }
}

/// `field`'s words on the view: one name, but for priorities, which My Tasks can hold several of,
/// comma-separated.
fn names(field: FilterField, view: &TaskList, input: &Input<'_>) -> Vec<FilterName> {
    let Some(value) = narrowed(field, view) else {
        return Vec::new();
    };
    // `None` is a filter the sheet does not offer here (My Tasks' assignee), which nothing applies.
    let Some(group) = filter_picks::filter_group(field, view, input.lists, input.columns) else {
        return Vec::new();
    };
    if let Some(multi) = &group.multi {
        let summary = &multi.summary;
        let counted = summary.title_key.is_some();
        return vec![FilterName {
            field: field.name(),
            title_key: summary.title_key,
            title: summary.title.clone(),
            shown: counted.then_some(summary.shown),
            total: counted.then_some(summary.total),
        }];
    }
    let mut values: Vec<&str> = match field {
        FilterField::Priority => value.split(',').map(str::trim).collect(),
        _ => vec![value],
    };
    let in_sheet = |value: &&str| group.picks.iter().position(|pick| pick.value == *value);
    values.sort_by_key(|value| in_sheet(value).unwrap_or(usize::MAX));
    values
        .into_iter()
        .map(|value| value_name(field, value, &group, input))
        .collect()
}

/// What to save in `field` for it to read as `to`, `None` being no filter.
fn write(field: FilterField, to: Option<&str>) -> Option<String> {
    to.map(str::to_string)
        .or_else(|| (field != FilterField::HiddenStatuses).then(|| field.unset().to_string()))
}

/// What Clear does, `None` when there is nothing to clear.
fn clear(view: &TaskList, input: &Input<'_>) -> Option<ClearAction> {
    let list = input.list;
    let starts_here = is_saved_filter(list) || list.follows_default_view == Some(true);
    // The list's default, for somebody who left it, where the server said what it is.
    let default = match &list.list_default_view {
        Some(Some(default)) if !starts_here => {
            let mut shown = TaskList::default();
            default.clone().show_on(&mut shown);
            Some(shown)
        }
        _ => None,
    };
    // The view this surface starts from, where that is not simply "no filters".
    let start = if starts_here {
        Some(list)
    } else {
        default.as_ref()
    };
    let changes: BTreeMap<_, _> = applied(input.view)
        .filter_map(|field| {
            let to = start.and_then(|start| narrowed(field, start));
            (narrowed(field, view) != to).then(|| (field.name(), write(field, to)))
        })
        .collect();
    if changes.is_empty() {
        return None;
    }
    let sort_to_keep = view
        .chosen_sort()
        .filter(|sort| default.as_ref().and_then(TaskList::chosen_sort) != Some(*sort));
    if !starts_here && list.follows_default_view == Some(false) && sort_to_keep.is_none() {
        return Some(ClearAction::ReturnToDefaultView);
    }
    Some(ClearAction::Changes { changes })
}

/// Whether `field` is one of the filters that say what a saved filter is, unchanged in `shown`.
fn defines_it(field: FilterField, list: &TaskList, shown: &TaskList) -> bool {
    is_saved_filter(list) && narrowed(field, shown) == narrowed(field, list)
}

/// Each filter that is on, with its value: one for each value of a filter that holds several, so
/// taking one of them off adds nothing. Show Tasks counts whichever way the view is drawn.
fn filters_on(list: &TaskList, live: Option<&TaskList>) -> Vec<String> {
    let shown = live.unwrap_or(list);
    let mut on = Vec::new();
    for field in applied(View::List).filter(|field| !defines_it(*field, list, shown)) {
        // A filter the sheet does not offer here is one nothing applies, as in [`names`].
        if filter_picks::filter_group(field, shown, &[], &[]).is_none() {
            continue;
        }
        let values = narrowed(field, shown).unwrap_or_default().split(',');
        for value in values.map(str::trim).filter(|value| !value.is_empty()) {
            let filter = format!("{}={value}", field.name());
            if !on.contains(&filter) {
                on.push(filter);
            }
        }
    }
    on
}

/// Whether the line over `list` stays hidden, given what was `remembered` when it was, and what to
/// remember now. `live` is as for [`Input`].
pub fn hidden(list: &TaskList, live: Option<&TaskList>, remembered: &[String]) -> HiddenLine {
    let on = filters_on(list, live);
    let count = on.len();
    let remember: Vec<String> = on
        .into_iter()
        .filter(|filter| remembered.contains(filter))
        .collect();
    HiddenLine {
        hidden: count > 0 && remember.len() == count,
        remember,
    }
}

/// The line, or `None` when no filter is on.
pub fn line(input: &Input<'_>) -> Option<FilteredLine> {
    let view = input.live.unwrap_or(input.list);
    let filters: Vec<FilterName> = applied(input.view)
        .filter(|field| !defines_it(*field, input.list, view))
        .flat_map(|field| names(field, view, input))
        .collect();
    let (text_key, more_count, sentence_key) = match filters.len() {
        0 => return None,
        1 => (None, None, SENTENCE_ONE_KEY),
        2 => (Some(TWO_KEY), None, SENTENCE_TWO_KEY),
        on => (Some(MORE_KEY), Some(on - 1), SENTENCE_MORE_KEY),
    };
    Some(FilteredLine {
        label_key: LABEL_KEY,
        filters,
        text_key,
        more_count,
        sentence_key,
        hide: HideLine {
            title_key: HIDE_KEY,
            sentence_key: HIDE_SENTENCE_KEY,
            remember: filters_on(input.list, input.live),
        },
        clear: clear(view, input).map(|action| ClearFilters {
            title_key: CLEAR_KEY,
            sentence_key: CLEAR_SENTENCE_KEY,
            action,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn list(fields: Value) -> TaskList {
        let mut list = json!({ "id": "l1", "name": "Work" });
        for (key, value) in fields.as_object().expect("fields") {
            list[key] = value.clone();
        }
        serde_json::from_value(list).expect("a list")
    }

    fn ask(list: &TaskList, live: Option<&TaskList>, view: View) -> Option<FilteredLine> {
        line(&Input {
            list,
            live,
            view,
            lists: &[],
            columns: &crate::board::columns(None),
        })
    }

    fn action(line: Option<FilteredLine>) -> Option<ClearAction> {
        line.and_then(|line| line.clear).map(|clear| clear.action)
    }

    fn changes(pairs: &[(&'static str, Option<&str>)]) -> Option<ClearAction> {
        Some(ClearAction::Changes {
            changes: pairs
                .iter()
                .map(|(field, value)| (*field, value.map(str::to_string)))
                .collect(),
        })
    }

    /// Every filter there is shows the line, is named, and is turned off by Clear; on a board all
    /// but completion. A filter added to [`FilterField`] is held to this with no edit here.
    #[test]
    fn adev_1706_every_filter_is_named_and_cleared() {
        for field in FilterField::ALL {
            let name = field.name();
            let on = list(json!({ name: "waiting" }));
            for view in [View::List, View::Board] {
                let line = ask(&on, None, view);
                if view == View::Board && field == FilterField::Completion {
                    assert_eq!(line, None);
                    continue;
                }
                let line = line.unwrap_or_else(|| panic!("{name} shows no line"));
                assert_eq!(line.filters.len(), 1, "{name}");
                assert_eq!(line.filters[0].field, name);
                let Some(ClearAction::Changes { changes }) = action(Some(line)) else {
                    panic!("{name} is not cleared");
                };
                let cleared = list(json!(changes));
                assert_eq!(changes.len(), 1, "{name}");
                assert_eq!(ask(&cleared, None, view), None, "{name} is still on");
            }
        }
    }

    /// Every filter there is counts for Hide, in list view and on a board: on, it stays hidden;
    /// with another value, or added to a hidden line, it brings the line back.
    #[test]
    fn adev_1751_every_filter_hides_and_returns() {
        for field in FilterField::ALL {
            let name = field.name();
            let on = list(json!({ name: "waiting" }));
            let remember = ask(&on, None, View::List).expect("a line").hide.remember;
            assert_eq!(remember, [format!("{name}=waiting")]);
            assert!(hidden(&on, None, &remember).hidden, "{name}");

            let changed = hidden(&list(json!({ name: "doing" })), None, &remember);
            assert!(!changed.hidden && changed.remember.is_empty(), "{name}");
            assert!(!hidden(&on, None, &[]).hidden, "{name} was added");
        }
    }

    /// Every phrase is for a value the sheet offers, so none can go stale unseen.
    #[test]
    fn adev_1706_every_phrase_is_a_choice_of_the_sheet() {
        let groups = filter_picks::groups_offering(&list(json!({})), &[], &[], false);
        for (field, value, key) in PHRASES {
            assert!(
                groups
                    .iter()
                    .filter(|group| group.field == field.name())
                    .flat_map(|group| &group.picks)
                    .any(|pick| pick.value == value),
                "{key}"
            );
        }
    }

    /// After Clear there is either no line, or one with no Clear: never a button that does nothing.
    #[test]
    fn adev_1706_clear_is_never_offered_twice() {
        let default = json!({ "filterPriority": "3", "filterCompletion": "all" });
        for follows in [None, Some(true), Some(false)] {
            for sort in [None, Some("auto"), Some("when")] {
                for view in [View::List, View::Board] {
                    let mut mine = list(json!({ "filterDueDate": "today", "filterPriority": "1" }));
                    mine.follows_default_view = follows;
                    mine.sort_by = sort.map(str::to_string);
                    let after = match action(ask(&mine, None, view)) {
                        None => continue,
                        Some(ClearAction::ReturnToDefaultView) => {
                            let mut back = list(default.clone());
                            back.follows_default_view = Some(true);
                            back
                        }
                        Some(ClearAction::Changes { changes }) => {
                            let mut after = list(json!(changes));
                            after.sort_by = mine.sort_by.clone();
                            after.follows_default_view = follows;
                            after
                        }
                    };
                    assert_eq!(
                        action(ask(&after, None, view)),
                        None,
                        "{follows:?} {sort:?}"
                    );
                }
            }
        }
    }

    /// A list's default is where its followers start. What they have not saved yet goes back to it.
    #[test]
    fn adev_1706_a_follower_clears_back_to_the_default() {
        let default = list(json!({ "followsDefaultView": true, "filterPriority": "3" }));
        assert!(ask(&default, None, View::List).is_some());
        assert_eq!(action(ask(&default, None, View::List)), None);

        let live = list(json!({ "filterPriority": "1", "filterHiddenStatuses": "waiting" }));
        assert_eq!(
            action(ask(&default, Some(&live), View::List)),
            changes(&[
                ("filterPriority", Some("3")),
                ("filterHiddenStatuses", None)
            ])
        );
    }

    /// Clear on a board leaves the completion filter, which the board never showed.
    #[test]
    fn adev_1706_a_board_clears_only_what_it_names() {
        let both = list(json!({ "filterCompletion": "completed", "filterDueDate": "today" }));
        assert_eq!(
            action(ask(&both, None, View::Board)),
            changes(&[("filterDueDate", Some("all"))])
        );
    }

    /// My Tasks is synthesised as a virtual list; its filters are the person's own all the same.
    /// It can hold several priorities, each of which is a filter to name.
    #[test]
    fn adev_1706_my_tasks_is_not_a_saved_filter() {
        let mut mine = list(json!({ "filterPriority": "2,3", "filterAssignee": "current_user" }));
        mine.id = crate::filters::my_tasks::VIRTUAL_ID.into();
        mine.is_virtual = Some(true);
        let line = ask(&mine, None, View::List).expect("a line");
        let said: Vec<_> = line.filters.iter().map(|name| name.title_key).collect();
        assert_eq!(
            said,
            [
                Some("filtered.priority.highest"),
                Some("filtered.priority.high")
            ]
        );
    }

    /// A person is named from whoever the lists carry, and never by id.
    #[test]
    fn adev_1706_a_filter_by_person_names_them() {
        let on = |id: &str| {
            list(json!({
                "filterAssignee": id,
                "listMembers": [{ "userId": "u2", "user": { "id": "u2", "name": "Ana" } }],
            }))
        };
        let named = ask(&on("u2"), None, View::List).expect("a line");
        assert_eq!(named.filters[0].title_key, Some(ASSIGNED_TO_KEY));
        assert_eq!(named.filters[0].title.as_deref(), Some("Ana"));
        let gone = ask(&on("u9"), None, View::List).expect("a line");
        assert_eq!(gone.filters[0].title_key, Some("tasks.assignee"));
        assert_eq!(gone.filters[0].title, None);
    }
}
