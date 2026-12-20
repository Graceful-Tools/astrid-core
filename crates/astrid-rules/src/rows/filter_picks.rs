//! The filter and sort choices a list can be set to.
//!
//! The rules themselves are [`crate::filters`], ported and tested there. This is the other half:
//! what the sheet offers, in what order, and which choice is on — which nothing had until now,
//! because the Apple sheets build their menus inline and the values are only written down in the
//! `match` arms that read them.
//!
//! **The values are the contract.** They are saved on the list and synced to every client, so a
//! value spelled differently here would be a filter the other clients keep and this one ignores —
//! and the ignoring is silent, because every rule ends in "keep it". Each list below is the exact
//! set [`crate::filters`] matches on.
//!
//! Titles are keys. The shell says the words.

use serde::Serialize;

use crate::model::TaskList;

/// One choice, and whether the list is set to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FilterPick {
    /// The field this choice writes. Carried on the pick as well as the group because a shell
    /// draws picks one at a time, and a radio button that does not know which group it is in is a
    /// radio button that clears the wrong one.
    pub field: &'static str,
    /// The value to write back, exactly as [`crate::filters`] matches it.
    pub value: String,
    pub title_key: &'static str,
    /// The argument `title_key` interpolates, when it has one: a list's name, for the
    /// "Also in {list}" picks (ADEV-736). The shell says `title_key` with `{list}` set to this.
    /// Absent on every static pick, whose key is the whole title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub is_selected: bool,
}

/// One filter: the field it writes, and the choices for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FilterGroup {
    /// The field on the list, as the API spells it — `filterPriority`, `sortBy`, and so on.
    pub field: &'static str,
    pub title_key: &'static str,
    pub picks: Vec<FilterPick>,
}

type Choices = &'static [(&'static str, &'static str)];

/// iOS's choices, in iOS's order (`ListSortFiltersTab`, `MyTasksFilterSheet`; D22).
const COMPLETION: Choices = &[
    ("default", "filter.completion.recent"),
    ("all", "filter.completion.all"),
    ("completed", "filter.completion.completed"),
    ("incomplete", "filter.completion.incomplete"),
];

const PRIORITY: Choices = &[
    ("all", "filter.any"),
    // iOS's words and keys (`Localizable.strings`): Highest / High / Medium / Low (D27).
    ("3", "lists.highest_priority"),
    ("2", "lists.high_priority"),
    ("1", "lists.medium_priority"),
    ("0", "lists.low_priority"),
];

const DUE_DATE: Choices = &[
    ("all", "filter.any"),
    ("overdue", "filter.due.overdue"),
    ("today", "filter.due.today"),
    ("this_week", "filter.due.this_week"),
    ("this_month", "filter.due.this_month"),
    ("no_date", "filter.due.none"),
];

const ASSIGNEE: Choices = &[
    ("all", "filter.any"),
    ("current_user", "filter.assignee.me"),
    ("not_current_user", "filter.assignee.someone_else"),
    ("unassigned", "filter.assignee.nobody"),
];

/// The four cadences and "custom" carry the repeat *picker*'s keys (D49), so the same word is
/// asked for under one spelling whichever sheet is open — this group asked for `repeat.daily`
/// against the picker's `repeating.daily` until D60 was resolved (task `b0b5f3cc`).
///
/// `filter.repeat.never` stays its own key: "Not repeating" is a filter's word for the absence of
/// a repeat, not the picker's "One time only" preset.
const REPEATING: Choices = &[
    ("all", "filter.any"),
    ("not_repeating", "filter.repeat.never"),
    ("daily", "repeating.daily"),
    ("weekly", "repeating.weekly"),
    ("monthly", "repeating.monthly"),
    ("yearly", "repeating.yearly"),
    ("custom", "repeating.custom"),
];

const ASSIGNED_BY: Choices = &[
    ("all", "filter.any"),
    ("current_user", "filter.assigned_by.me"),
    ("not_current_user", "filter.assigned_by.someone_else"),
];

const IN_LISTS: Choices = &[
    ("dont_filter", "filter.any"),
    ("in_list", "filter.lists.in_a_list"),
    ("not_in_list", "filter.lists.not_in_a_list"),
    ("public_lists", "filter.lists.public"),
];

/// The prefix of the value an "Also in <list>" pick writes: `list:<id>` (D76, ADEV-695).
pub const ALSO_IN_PREFIX: &str = "list:";
/// "Also in {list}", one per other list the viewer can see.
pub const ALSO_IN_KEY: &str = "filter.lists.also_in";
/// A saved `list:<id>` whose list is gone or unreadable. Kept as the selected pick, so the sheet
/// shows why the list is narrowed, rather than falling back to "don't filter" while the rule
/// still hides tasks (ADEV-736, D77).
pub const ALSO_IN_UNAVAILABLE_KEY: &str = "filter.lists.also_in_unavailable";

const SORT_BY: Choices = &[
    ("auto", "sort.auto"),
    ("priority", "sort.priority"),
    ("when", "sort.when"),
    ("createdAt", "sort.created"),
    ("manual", "sort.manual"),
];

/// A project view's sort choices: a list's, with **List** added (ADEV-786, spec `PROJECT_VIEW.md`
/// rule 5). Its value is [`crate::project_view::LIST_SORT`].
const PROJECT_SORT_BY: Choices = &[
    ("auto", "sort.auto"),
    (crate::project_view::LIST_SORT, PROJECT_SORT_LIST_KEY),
    ("priority", "sort.priority"),
    ("when", "sort.when"),
    ("createdAt", "sort.created"),
    ("manual", "sort.manual"),
];

/// The word for the List sort, offered only in a project view.
pub const PROJECT_SORT_LIST_KEY: &str = "sort.list";

fn group(
    field: &'static str,
    title_key: &'static str,
    choices: Choices,
    current: Option<&str>,
    fallback: &'static str,
) -> FilterGroup {
    // An unset filter is the list's default rather than nothing selected: a sheet with no choice
    // marked reads as broken, and "all" is what an unset filter means everywhere in `filters`.
    let current = current
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback);
    FilterGroup {
        field,
        title_key,
        picks: choices
            .iter()
            .map(|(value, title_key)| FilterPick {
                field,
                value: (*value).to_string(),
                title_key,
                title: None,
                is_selected: *value == current,
            })
            .collect(),
    }
}

/// The "in lists" group, with one "Also in <list>" pick per other list (ADEV-736).
///
/// `others` is every list the viewer can see; the list itself and any that is not somewhere a card
/// can live (a virtual list, a milestone, an iteration) are left out. They are offered by name so
/// the order is the same on every machine. A saved `list:<id>` that matches none of them stays on
/// the sheet, selected, under [`ALSO_IN_UNAVAILABLE_KEY`] (D77).
fn in_lists_group(list: &TaskList, others: &[TaskList]) -> FilterGroup {
    let mut group = group(
        "filterInLists",
        "filter.lists",
        IN_LISTS,
        list.filter_in_lists.as_deref(),
        "dont_filter",
    );
    let current = list.filter_in_lists.as_deref().unwrap_or("");
    let mut offered: Vec<&TaskList> = others
        .iter()
        .filter(|other| other.id != list.id && super::list_picks::is_destination(other))
        .collect();
    offered.sort_by_key(|other| (other.name.to_lowercase(), other.id.clone()));
    for other in offered {
        let value = format!("{ALSO_IN_PREFIX}{}", other.id);
        group.picks.push(FilterPick {
            field: "filterInLists",
            is_selected: value == current,
            value,
            title_key: ALSO_IN_KEY,
            title: Some(other.name.clone()),
        });
    }
    if current.starts_with(ALSO_IN_PREFIX) && !group.picks.iter().any(|pick| pick.is_selected) {
        group.picks.push(FilterPick {
            field: "filterInLists",
            value: current.to_string(),
            title_key: ALSO_IN_UNAVAILABLE_KEY,
            title: None,
            is_selected: true,
        });
    }
    group
}

/// Every filter a list carries, with the current setting marked, and no "Also in" picks.
pub fn groups(list: &TaskList) -> Vec<FilterGroup> {
    groups_among(list, &[])
}

/// [`groups`], with the "in lists" group offering the other lists in `others`.
pub fn groups_among(list: &TaskList, others: &[TaskList]) -> Vec<FilterGroup> {
    vec![
        group(
            "filterCompletion",
            "filter.completion",
            COMPLETION,
            list.filter_completion.as_deref(),
            "default",
        ),
        group(
            "filterPriority",
            "filter.priority",
            PRIORITY,
            list.filter_priority.as_deref(),
            "all",
        ),
        group(
            "filterDueDate",
            "filter.due",
            DUE_DATE,
            list.filter_due_date.as_deref(),
            "all",
        ),
        group(
            "filterAssignee",
            "filter.assignee",
            ASSIGNEE,
            list.filter_assignee.as_deref(),
            "all",
        ),
        group(
            "filterRepeating",
            "filter.repeat",
            REPEATING,
            list.filter_repeating.as_deref(),
            "all",
        ),
        group(
            "filterAssignedBy",
            "filter.assigned_by",
            ASSIGNED_BY,
            list.filter_assigned_by.as_deref(),
            "all",
        ),
        in_lists_group(list, others),
        group("sortBy", "sort", SORT_BY, list.sort_by.as_deref(), "auto"),
    ]
}

/// A project view's Sort & Filters (ADEV-786), filled from the person's saved view (`view`, in the
/// shape of a list) and drawn for a wide screen or a phone.
///
/// The same groups as a list's, except that `sortBy` gains **List** (rule 5), selected when nothing
/// is saved and `wide` — a phone's default stays `auto` — and the "in lists" picks are limited to
/// `rows`, the project's resolved lists (rule 4). Every pick's `field` and `value` is what the view
/// saves under that name.
pub fn project_view_groups(view: &TaskList, rows: &[TaskList], wide: bool) -> Vec<FilterGroup> {
    let mut groups = groups_among(view, rows);
    if let Some(sort) = groups.iter_mut().find(|group| group.field == "sortBy") {
        let fallback = if wide {
            crate::project_view::LIST_SORT
        } else {
            "auto"
        };
        *sort = group(
            "sortBy",
            "sort",
            PROJECT_SORT_BY,
            view.sort_by.as_deref(),
            fallback,
        );
    }
    groups
}

/// The part of a list window's and a board's answer that says whether the view narrows the list
/// (ADEV-738): `isFiltered` beside `sortBy`, the same test as `filterOptions`' own. The answers are
/// assembled by hand, so this type is what puts the name in the wire schema a shell's bindings gate
/// reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ViewState {
    pub is_filtered: bool,
}

impl ViewState {
    pub fn of(list: &TaskList) -> Self {
        ViewState {
            is_filtered: is_filtered(list),
        }
    }
}

/// Whether any filter is narrowing what the list shows.
///
/// What the button says: a list quietly hiding half its tasks because of a setting somebody made
/// last month is the complaint this answers.
pub fn is_filtered(list: &TaskList) -> bool {
    let set = |value: Option<&str>, default: &str| {
        value
            .filter(|value| !value.is_empty())
            .is_some_and(|value| value != default)
    };
    set(list.filter_completion.as_deref(), "default")
        || set(list.filter_priority.as_deref(), "all")
        || set(list.filter_due_date.as_deref(), "all")
        || set(list.filter_assignee.as_deref(), "all")
        || set(list.filter_repeating.as_deref(), "all")
        || set(list.filter_assigned_by.as_deref(), "all")
        || set(list.filter_in_lists.as_deref(), "dont_filter")
        || !crate::filters::hidden_statuses(list.filter_hidden_statuses.as_deref()).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> TaskList {
        TaskList::new("l1", "Work")
    }

    fn picked(groups: &[FilterGroup], field: &str) -> String {
        groups
            .iter()
            .find(|group| group.field == field)
            .expect("a group")
            .picks
            .iter()
            .filter(|pick| pick.is_selected)
            .map(|pick| pick.value.clone())
            .collect::<Vec<_>>()
            .join(",")
    }

    /// A sheet with no choice marked reads as broken. An unset filter is the default, which is what
    /// an unset filter means everywhere in `filters`.
    #[test]
    fn an_unset_filter_shows_its_default_as_the_choice() {
        let groups = groups(&list());
        assert_eq!(picked(&groups, "filterPriority"), "all");
        assert_eq!(picked(&groups, "filterCompletion"), "default");
        assert_eq!(picked(&groups, "filterInLists"), "dont_filter");
        assert_eq!(picked(&groups, "sortBy"), "auto");
    }

    #[test]
    fn the_saved_setting_is_the_marked_one() {
        let mut list = list();
        list.filter_due_date = Some("today".into());
        list.sort_by = Some("priority".into());
        let groups = groups(&list);
        assert_eq!(picked(&groups, "filterDueDate"), "today");
        assert_eq!(picked(&groups, "sortBy"), "priority");
    }

    /// A value this build has never met leaves nothing marked rather than marking the wrong thing.
    /// The list still shows everything, because every rule in `filters` ends in "keep it".
    #[test]
    fn a_value_from_a_newer_build_marks_nothing() {
        let mut list = list();
        list.filter_due_date = Some("next_quarter".into());
        assert_eq!(picked(&groups(&list), "filterDueDate"), "");
    }

    /// The filter's four cadences and its "custom" are the picker's words, so they are the
    /// picker's keys (D49, D60).
    ///
    /// This group asked for `repeat.daily` while the picker asked for `repeating.daily` — the same
    /// five words under two spellings, depending on which sheet was open. It is asserted against
    /// [`crate::rows::repeat::presets`] rather than against a second written-out list, because a
    /// second list is what let the two drift apart in the first place.
    ///
    /// `not_repeating` is not in it: "Not repeating" is a filter's own word, not a sixth preset.
    #[test]
    fn the_repeat_filter_asks_for_the_pickers_keys_b0b5f3cc() {
        let presets = crate::rows::repeat::presets(None);
        let preset_key = |value: &str| {
            presets
                .iter()
                .find(|preset| preset.value == value)
                .unwrap_or_else(|| panic!("the picker offers {value}"))
                .title_key
                .to_string()
        };

        let repeating = groups(&list())
            .into_iter()
            .find(|group| group.field == "filterRepeating")
            .expect("a repeat group");

        for value in ["daily", "weekly", "monthly", "yearly", "custom"] {
            let pick = repeating
                .picks
                .iter()
                .find(|pick| pick.value == value)
                .unwrap_or_else(|| panic!("the filter offers {value}"));
            assert_eq!(
                pick.title_key,
                preset_key(value),
                "the repeat filter and the repeat picker must ask for one key per word"
            );
        }
    }

    /// The values are the contract: they are saved on the list and read by every client, so this
    /// pins the exact set `crate::filters` matches on.
    #[test]
    fn the_values_are_the_ones_the_rules_match_on() {
        let groups = groups(&list());
        let values = |field: &str| {
            groups
                .iter()
                .find(|group| group.field == field)
                .expect("a group")
                .picks
                .iter()
                .map(|pick| pick.value.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            values("filterDueDate"),
            vec![
                "all",
                "overdue",
                "today",
                "this_week",
                "this_month",
                "no_date"
            ]
        );
        assert_eq!(
            values("filterAssignee"),
            vec!["all", "current_user", "not_current_user", "unassigned"]
        );
        assert_eq!(
            values("filterInLists"),
            vec!["dont_filter", "in_list", "not_in_list", "public_lists"]
        );
    }

    /// D22, resolved toward iOS: the completion picker offers what iOS's list and My Tasks
    /// sheets offer, in their order (`ListSortFiltersTab`, `MyTasksFilterSheet`).
    #[test]
    fn d22_completion_picker_offers_ios_choices() {
        let groups = groups(&list());
        let completion = groups
            .iter()
            .find(|group| group.field == "filterCompletion")
            .expect("a group");
        let values: Vec<&str> = completion
            .picks
            .iter()
            .map(|pick| pick.value.as_str())
            .collect();
        assert_eq!(values, vec!["default", "all", "completed", "incomplete"]);
    }

    /// D27, resolved toward iOS: 3/2/1/0 read Highest / High / Medium / Low, under the keys iOS's
    /// filter sheet resolves (`lists.highest_priority` and friends in `Localizable.strings`).
    #[test]
    fn d27_priority_labels_are_ios_words() {
        let groups = groups(&list());
        let priority = groups
            .iter()
            .find(|group| group.field == "filterPriority")
            .expect("a group");
        let picks: Vec<(&str, &str)> = priority
            .picks
            .iter()
            .map(|pick| (pick.value.as_str(), pick.title_key))
            .collect();
        assert_eq!(
            picks,
            vec![
                ("all", "filter.any"),
                ("3", "lists.highest_priority"),
                ("2", "lists.high_priority"),
                ("1", "lists.medium_priority"),
                ("0", "lists.low_priority"),
            ]
        );
    }

    /// What the button says: a list quietly hiding half its tasks is the complaint this answers.
    #[test]
    fn a_list_says_whether_anything_is_narrowing_it() {
        assert!(!is_filtered(&list()));

        let mut narrowed = list();
        narrowed.filter_priority = Some("3".into());
        assert!(is_filtered(&narrowed));

        // Explicitly set to the default is not narrowing anything.
        let mut plain = list();
        plain.filter_priority = Some("all".into());
        plain.filter_in_lists = Some("dont_filter".into());
        assert!(!is_filtered(&plain));

        // Hiding a board state narrows it (ADEV-993); a value that names nothing does not.
        let mut states = list();
        states.filter_hidden_statuses = Some("waiting".into());
        assert!(is_filtered(&states));
        states.filter_hidden_statuses = Some(" , ".into());
        assert!(!is_filtered(&states));

        // Sorting is not filtering: a list sorted by priority still shows everything.
        let mut sorted = list();
        sorted.sort_by = Some("priority".into());
        assert!(!is_filtered(&sorted));
    }

    fn lists() -> Vec<TaskList> {
        vec![
            TaskList::new("l1", "Work"),
            TaskList::new("l2", "home"),
            TaskList::new("l3", "Alpha"),
        ]
    }

    fn in_lists(groups: Vec<FilterGroup>) -> FilterGroup {
        groups
            .into_iter()
            .find(|group| group.field == "filterInLists")
            .expect("a group")
    }

    /// ADEV-736: the "in lists" filter offers `list:<id>` for every other list, by name, with the
    /// list's name as the title's argument.
    #[test]
    fn adev_736_in_lists_offers_also_in_each_other_list() {
        let groups = groups_among(&list(), &lists());
        let group = in_lists(groups.clone());
        let offered: Vec<(&str, Option<&str>)> = group
            .picks
            .iter()
            .skip(4)
            .map(|pick| (pick.value.as_str(), pick.title.as_deref()))
            .collect();
        // Not itself; ordered by name, ignoring case.
        assert_eq!(
            offered,
            vec![("list:l3", Some("Alpha")), ("list:l2", Some("home"))]
        );
        assert!(group
            .picks
            .iter()
            .skip(4)
            .all(|pick| pick.title_key == ALSO_IN_KEY));
        assert_eq!(picked(&groups, "filterInLists"), "dont_filter");
    }

    #[test]
    fn adev_736_the_saved_also_in_pick_is_the_selected_one() {
        let mut list = list();
        list.filter_in_lists = Some("list:l2".into());
        let groups = groups_among(&list, &lists());
        assert_eq!(picked(&groups, "filterInLists"), "list:l2");
    }

    /// ADEV-736, D77: a saved `list:<id>` that is gone stays selected under a fallback title, since
    /// the rule still narrows by it.
    #[test]
    fn adev_736_a_vanished_list_stays_selected_under_a_fallback_title() {
        let mut list = list();
        list.filter_in_lists = Some("list:gone".into());
        let group = in_lists(groups_among(&list, &lists()));
        let selected: Vec<_> = group.picks.iter().filter(|pick| pick.is_selected).collect();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].value, "list:gone");
        assert_eq!(selected[0].title_key, ALSO_IN_UNAVAILABLE_KEY);
        assert_eq!(selected[0].title, None);
    }

    fn sort_of(groups: &[FilterGroup]) -> &FilterGroup {
        groups.iter().find(|g| g.field == "sortBy").expect("sort")
    }

    /// ADEV-786: a project view's sort offers List, selected by default on a wide screen only.
    #[test]
    fn adev_786_project_sort_offers_list_defaulting_by_screen() {
        let view = TaskList::new("project-view", "");
        let wide = project_view_groups(&view, &[], true);
        let values: Vec<&str> = sort_of(&wide)
            .picks
            .iter()
            .map(|p| p.value.as_str())
            .collect();
        assert_eq!(
            values,
            vec!["auto", "list", "priority", "when", "createdAt", "manual"]
        );
        assert_eq!(picked(&wide, "sortBy"), "list");
        assert_eq!(
            picked(&project_view_groups(&view, &[], false), "sortBy"),
            "auto"
        );

        let mut saved = view.clone();
        saved.sort_by = Some("priority".into());
        assert_eq!(
            picked(&project_view_groups(&saved, &[], true), "sortBy"),
            "priority"
        );
        // A list's own sheet never offers it.
        assert!(!sort_of(&groups(&view))
            .picks
            .iter()
            .any(|p| p.value == "list"));
    }

    /// ADEV-786: "Also in" is the project's lists, not every list the viewer can see.
    #[test]
    fn adev_786_project_in_lists_are_the_projects_lists() {
        let view = TaskList::new("project-view", "");
        let group = in_lists(project_view_groups(&view, &lists()[..2], true));
        let offered: Vec<&str> = group
            .picks
            .iter()
            .skip(4)
            .map(|p| p.value.as_str())
            .collect();
        assert_eq!(offered, vec!["list:l2", "list:l1"]);
    }

    /// Virtual lists are not somewhere a card lives, so they are not offered.
    #[test]
    fn adev_736_virtual_lists_are_not_offered() {
        let mut today = TaskList::new("v1", "Today");
        today.is_virtual = Some(true);
        let group = in_lists(groups_among(&list(), &[today]));
        assert_eq!(group.picks.len(), 4);
    }
}
