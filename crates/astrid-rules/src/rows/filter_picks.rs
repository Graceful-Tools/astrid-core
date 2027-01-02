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

use crate::board::BoardColumn;
use crate::filters::{self, include_assigned, FilterField};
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
    /// How it is chosen. A shell leaves out a kind it does not know, never drawing it as a radio
    /// group.
    pub kind: FilterKind,
    /// The choices of a `single` group. Empty for a `multi` one, whose choices are in `multi`.
    pub picks: Vec<FilterPick>,
    /// The choices of a `multi` group, and only of one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multi: Option<FilterToggles>,
}

/// How a group is chosen (ADEV-1448).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum FilterKind {
    /// One of `picks`; a tap writes the pick's `value`.
    Single,
    /// Any number of `multi.toggles`, each on or off; a tap writes the toggle's `value`.
    Multi,
}

/// A multi-select's choices, its closed row's words and its way back to everything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FilterToggles {
    pub toggles: Vec<FilterToggle>,
    pub summary: FilterSummary,
    /// Offered only while something is hidden.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_all: Option<ShowAll>,
}

/// One switch of a multi-select.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FilterToggle {
    pub id: String,
    /// The column's own name, as the board heads it.
    pub title: String,
    /// Whether the view shows it: what the switch is set to.
    pub is_shown: bool,
    /// What a tap writes to the group's field: the whole new value, `null` to show everything.
    pub value: Option<String>,
}

/// What the closed control says: `title` as it is, or else `titleKey` with `{shown}` and `{total}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FilterSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_key: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub shown: usize,
    pub total: usize,
}

/// The row that clears a multi-select. `value` is what it writes, always `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ShowAll {
    pub title_key: &'static str,
    pub value: Option<String>,
}

type Choices = &'static [(&'static str, &'static str)];

// Every group and pick below asks for iOS's key and comes in iOS's order (`ListSortFiltersTab`
// and its Mac twin `MacListFilter`; ADEV-1053, on disagreement follow iOS). The core used to
// ask for keys of its own (`filter.any`, `sort.auto`…), which no Apple string carried and some of
// which said other words — "Any" where iOS says "All" — so the Apple sheets could not draw from
// here. The repeat cadences are the exception: they keep the repeat picker's keys (D49, D60),
// whose words iOS says identically.

/// iOS's choices, in iOS's order (`ListSortFiltersTab`, `MyTasksFilterSheet`; D22).
const COMPLETION: Choices = &[
    ("default", "lists.incomplete_completed_recently"),
    ("all", "lists.all"),
    ("completed", "tasks.completed"),
    ("incomplete", "tasks.incomplete"),
];

const PRIORITY: Choices = &[
    ("all", "lists.all_priorities"),
    // iOS's words and keys (`Localizable.strings`): Highest / High / Medium / Low (D27).
    ("3", "lists.highest_priority"),
    ("2", "lists.high_priority"),
    ("1", "lists.medium_priority"),
    ("0", "lists.low_priority"),
];

const DUE_DATE: Choices = &[
    ("all", "lists.all"),
    ("overdue", "lists.overdue"),
    ("today", "time.today"),
    ("this_week", "lists.this_week"),
    ("this_month", "lists.this_month"),
    ("no_date", "lists.no_date"),
];

const ASSIGNEE: Choices = &[
    ("all", "lists.all"),
    ("current_user", "lists.me"),
    ("not_current_user", "lists.not_me"),
    ("unassigned", "assignee.unassigned"),
];

/// The four cadences and "custom" carry the repeat *picker*'s keys (D49), so the same word is
/// asked for under one spelling whichever sheet is open — this group asked for `repeat.daily`
/// against the picker's `repeating.daily` until D60 was resolved (task `b0b5f3cc`).
///
/// `lists.not_repeating` stays its own key: "Not repeating" is a filter's word for the absence of
/// a repeat, not the picker's "One time only" preset.
const REPEATING: Choices = &[
    ("all", "lists.all"),
    ("not_repeating", "lists.not_repeating"),
    ("daily", "repeating.daily"),
    ("weekly", "repeating.weekly"),
    ("monthly", "repeating.monthly"),
    ("yearly", "repeating.yearly"),
    ("custom", "repeating.custom"),
];

const ASSIGNED_BY: Choices = &[
    ("all", "lists.all"),
    ("current_user", "lists.me"),
    ("not_current_user", "lists.not_me"),
];

/// My Tasks' "Assigned to me by others" (ADEV-1731), drawn under the date filter it gets past.
const INCLUDE_ASSIGNED: Choices = &[
    (include_assigned::NONE, "filter.include_assigned.none"),
    (include_assigned::RECENT, "filter.include_assigned.recent"),
    (include_assigned::ALL, "filter.include_assigned.all"),
];
pub const INCLUDE_ASSIGNED_KEY: &str = "filter.include_assigned.title";

const IN_LISTS: Choices = &[
    ("dont_filter", "lists.all_tasks"),
    ("in_list", "lists.in_any_list"),
    ("not_in_list", "lists.not_in_any_list"),
];

/// "In a public list": a value [`crate::filters`] still matches (D61), which neither iOS nor web
/// offers (ADEV-1053). It is offered only while it is the saved value, so a list already set to it
/// shows why it is narrowed rather than a sheet with nothing ticked.
pub const PUBLIC_LISTS: &str = "public_lists";
pub const PUBLIC_LISTS_KEY: &str = "filter.lists.public";

/// The prefix of the value an "Also in <list>" pick writes: `list:<id>` (D76, ADEV-695).
pub const ALSO_IN_PREFIX: &str = "list:";
/// "Also in {list}", one per other list the viewer can see.
pub const ALSO_IN_KEY: &str = "filter.lists.also_in";
/// A saved `list:<id>` whose list is gone or unreadable. Kept as the selected pick, so the sheet
/// shows why the list is narrowed, rather than falling back to "don't filter" while the rule
/// still hides tasks (ADEV-736, D77).
pub const ALSO_IN_UNAVAILABLE_KEY: &str = "filter.lists.also_in_unavailable";

/// "Board state" (ADEV-1448), in the words web's control says (ADEV-397).
pub const STATES_KEY: &str = "filter.states.title";
/// Nothing hidden.
pub const STATES_ALL_KEY: &str = "filter.states.all";
/// "{shown} of {total} states".
pub const STATES_SHOWN_KEY: &str = "filter.states.shown";
pub const STATES_SHOW_ALL_KEY: &str = "filter.states.show_all";

/// iOS's sort choices in iOS's order, Recently completed (`completedAt`, which
/// `filters::sort_by_setting` already sorts by) included (ADEV-1053).
const SORT_BY: Choices = &[
    ("auto", "lists.auto"),
    ("manual", "lists.manual"),
    ("when", "lists.due_date"),
    ("priority", "tasks.priority"),
    ("createdAt", "lists.created_date"),
    ("completedAt", "lists.recently_completed"),
];

/// A project view's sort choices: a list's, with **List** second (ADEV-786, spec `PROJECT_VIEW.md`
/// rule 5). Its value is [`crate::project_view::LIST_SORT`].
const PROJECT_SORT_BY: Choices = &[
    ("auto", "lists.auto"),
    (crate::project_view::LIST_SORT, PROJECT_SORT_LIST_KEY),
    ("manual", "lists.manual"),
    ("when", "lists.due_date"),
    ("priority", "tasks.priority"),
    ("createdAt", "lists.created_date"),
    ("completedAt", "lists.recently_completed"),
];

/// The word for the List sort, offered only in a project view.
pub const PROJECT_SORT_LIST_KEY: &str = "sort.list";

/// The trade-off policy's order (ADEV-273, ADEV-321): offered last, and only where a policy is
/// stated or it is already the saved sort — what iOS does (ADEV-1053).
pub const POLICY_SORT: &str = "policy";
pub const POLICY_SORT_KEY: &str = "lists.sort_policy";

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
        kind: FilterKind::Single,
        multi: None,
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
        FilterField::InLists.name(),
        "lists.list_membership",
        IN_LISTS,
        FilterField::InLists.saved(list),
        FilterField::InLists.unset(),
    );
    let current = FilterField::InLists.saved(list).unwrap_or("");
    if current == PUBLIC_LISTS {
        group.picks.push(FilterPick {
            field: "filterInLists",
            value: PUBLIC_LISTS.to_string(),
            title_key: PUBLIC_LISTS_KEY,
            title: None,
            is_selected: true,
        });
    }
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

/// "Board state" (ADEV-1448): which of the board's `columns` the view shows, each a switch.
///
/// Not one choice out of several, so it is [`FilterKind::Multi`] with no `picks`: an app that does
/// not know the kind has nothing to draw as a radio group.
fn states_group(list: &TaskList, columns: &[BoardColumn]) -> FilterGroup {
    let field = FilterField::HiddenStatuses;
    let hidden = filters::hidden_statuses(field.saved(list));
    let toggles: Vec<FilterToggle> = columns
        .iter()
        .map(|column| {
            let id = filters::status_filter_id(column);
            let is_shown = !hidden.contains(&id);
            // What the saved value becomes: this column in or out, the others as they are. A saved
            // id this board has no column for is kept, since the column may not have loaded yet.
            let mut after = hidden.clone();
            if is_shown {
                after.push(id);
            } else {
                after.retain(|held| *held != id);
            }
            FilterToggle {
                id: id.to_string(),
                title: column.name.clone(),
                is_shown,
                value: filters::format_hidden_statuses(&after),
            }
        })
        .collect();
    let shown: Vec<&FilterToggle> = toggles.iter().filter(|toggle| toggle.is_shown).collect();
    let (title_key, title) = match shown.as_slice() {
        _ if hidden.is_empty() => (Some(STATES_ALL_KEY), None),
        [only] => (None, Some(only.title.clone())),
        _ => (Some(STATES_SHOWN_KEY), None),
    };
    let summary = FilterSummary {
        title_key,
        title,
        shown: shown.len(),
        total: toggles.len(),
    };
    FilterGroup {
        field: field.name(),
        title_key: STATES_KEY,
        kind: FilterKind::Multi,
        picks: Vec::new(),
        multi: Some(FilterToggles {
            show_all: (!hidden.is_empty()).then_some(ShowAll {
                title_key: STATES_SHOW_ALL_KEY,
                value: None,
            }),
            summary,
            toggles,
        }),
    }
}

/// The group that sets `field`, or `None` where the view has nowhere to save it. Exhaustive, so a
/// field added to [`FilterField`] does not compile until the sheet offers it.
pub(super) fn filter_group(
    field: FilterField,
    list: &TaskList,
    others: &[TaskList],
    columns: &[BoardColumn],
) -> Option<FilterGroup> {
    let single = |title_key, choices| {
        let saved = field.saved(list);
        Some(group(
            field.name(),
            title_key,
            choices,
            saved,
            field.unset(),
        ))
    };
    match field {
        FilterField::Completion => single("lists.task_completion", COMPLETION),
        // My Tasks is what is assigned to the reader (D25), so there is no assignee to choose.
        FilterField::Assignee if TaskList::is_synthesised_id(&list.id) => None,
        FilterField::Assignee => single("tasks.assignee", ASSIGNEE),
        FilterField::DueDate => single("tasks.due_date", DUE_DATE),
        FilterField::Priority => single("tasks.priority", PRIORITY),
        FilterField::AssignedBy => single("lists.assigned_by", ASSIGNED_BY),
        FilterField::HiddenStatuses => Some(states_group(list, columns)),
        FilterField::Repeating => single("lists.repeating", REPEATING),
        FilterField::InLists => Some(in_lists_group(list, others)),
    }
}

/// "Assigned to me by others", or `None` anywhere but My Tasks: a list and a project hold other
/// people's tasks too, so neither has a "given to me" to add back.
fn include_assigned_group(list: &TaskList) -> Option<FilterGroup> {
    (list.id == filters::my_tasks::VIRTUAL_ID).then(|| {
        group(
            include_assigned::FIELD,
            INCLUDE_ASSIGNED_KEY,
            INCLUDE_ASSIGNED,
            list.include_assigned.as_deref(),
            include_assigned::NONE,
        )
    })
}

/// Every filter's group, in [`FilterField::ALL`]'s order, with My Tasks' own under the date's.
fn filter_groups(
    list: &TaskList,
    others: &[TaskList],
    columns: &[BoardColumn],
) -> Vec<FilterGroup> {
    FilterField::ALL
        .into_iter()
        .flat_map(|field| {
            let own = match field {
                FilterField::DueDate => include_assigned_group(list),
                _ => None,
            };
            filter_group(field, list, others, columns)
                .into_iter()
                .chain(own)
        })
        .collect()
}

/// The sort group, with the Policy sort last when `policy_stated` or already saved.
fn sort_group(
    choices: Choices,
    current: Option<&str>,
    fallback: &'static str,
    policy_stated: bool,
) -> FilterGroup {
    let mut sort = group("sortBy", "lists.sort_by", choices, current, fallback);
    let saved = current
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback);
    if policy_stated || saved == POLICY_SORT {
        sort.picks.push(FilterPick {
            field: "sortBy",
            value: POLICY_SORT.to_string(),
            title_key: POLICY_SORT_KEY,
            title: None,
            is_selected: saved == POLICY_SORT,
        });
    }
    sort
}

/// Every group, in iOS's order (ADEV-1053): the filters as `ListSortFiltersTab` draws them, then
/// the sort. `columns` are the board's, which "Board state" offers (ADEV-1448). `policy_stated` is
/// whether a trade-off policy applies to the list, which offers the Policy sort.
pub fn groups_offering(
    list: &TaskList,
    others: &[TaskList],
    columns: &[BoardColumn],
    policy_stated: bool,
) -> Vec<FilterGroup> {
    let mut groups = filter_groups(list, others, columns);
    groups.push(sort_group(
        SORT_BY,
        list.sort_by.as_deref(),
        "auto",
        policy_stated,
    ));
    groups
}

/// What the Sort & Filters sheet draws: whether the list is narrowed, and every group with the
/// saved choice ticked — the `listFilterOptions` rule (ADEV-1053), and what `filterOptions` answers
/// beside the list's default-view flags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FilterOptions {
    pub is_filtered: bool,
    pub groups: Vec<FilterGroup>,
}

/// [`FilterOptions`] for `list`, offering "Also in" each of `others`, the board's `columns` and,
/// when `policy_stated`, the Policy sort. Pure and synchronous: the shell hands in the list it holds.
pub fn options(
    list: &TaskList,
    others: &[TaskList],
    columns: &[BoardColumn],
    policy_stated: bool,
) -> FilterOptions {
    FilterOptions {
        is_filtered: is_filtered(list),
        groups: groups_offering(list, others, columns, policy_stated),
    }
}

/// Every key the sheet can ask for, the conditional picks' included.
pub fn keys() -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = Vec::new();
    for group in groups_offering(&TaskList::new("", ""), &[], &[], true) {
        keys.push(group.title_key);
        keys.extend(group.picks.iter().map(|pick| pick.title_key));
    }
    keys.extend(INCLUDE_ASSIGNED.iter().map(|(_, key)| *key));
    keys.extend([
        INCLUDE_ASSIGNED_KEY,
        PUBLIC_LISTS_KEY,
        ALSO_IN_KEY,
        ALSO_IN_UNAVAILABLE_KEY,
        PROJECT_SORT_LIST_KEY,
        STATES_ALL_KEY,
        STATES_SHOWN_KEY,
        STATES_SHOW_ALL_KEY,
    ]);
    keys
}

/// A project view's Sort & Filters (ADEV-786), filled from the person's saved view (`view`, in the
/// shape of a list) and drawn for a wide screen or a phone — the `projectViewFilterOptions` rule
/// and command.
///
/// A list's filters, every one of them (ADEV-1448), with the "in lists" picks limited to `rows`,
/// the project's resolved lists (rule 4). `sortBy` gains **List** (rule 5), selected when nothing is
/// saved and `wide` — a phone's default stays `auto`. Every `field` and `value` is what the view
/// saves under that name.
pub fn project_view_options(
    view: &TaskList,
    rows: &[TaskList],
    columns: &[BoardColumn],
    wide: bool,
) -> FilterOptions {
    let fallback = if wide {
        crate::project_view::LIST_SORT
    } else {
        "auto"
    };
    let mut groups = filter_groups(view, rows, columns);
    groups.push(sort_group(
        PROJECT_SORT_BY,
        view.sort_by.as_deref(),
        fallback,
        false,
    ));
    FilterOptions {
        is_filtered: is_filtered(view),
        groups,
    }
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
    FilterField::ALL
        .into_iter()
        .any(|field| field.narrows(list))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> TaskList {
        TaskList::new("l1", "Work")
    }

    fn groups(list: &TaskList) -> Vec<FilterGroup> {
        groups_among(list, &[])
    }

    fn groups_among(list: &TaskList, others: &[TaskList]) -> Vec<FilterGroup> {
        groups_offering(list, others, &crate::board::columns(None), false)
    }

    fn project_view_groups(view: &TaskList, rows: &[TaskList], wide: bool) -> Vec<FilterGroup> {
        project_view_options(view, rows, &crate::board::columns(None), wide).groups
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
            vec!["dont_filter", "in_list", "not_in_list"]
        );
    }

    fn picks_of(groups: &[FilterGroup], field: &str) -> Vec<(String, &'static str)> {
        groups
            .iter()
            .find(|group| group.field == field)
            .expect("a group")
            .picks
            .iter()
            .map(|pick| (pick.value.clone(), pick.title_key))
            .collect()
    }

    fn owned(rows: &[(&str, &'static str)]) -> Vec<(String, &'static str)> {
        rows.iter()
            .map(|(value, key)| ((*value).to_string(), *key))
            .collect()
    }

    /// ADEV-1053: the sort offers what iOS's sheet offers, in its order, under its keys —
    /// Recently completed included, and Policy last, only where a trade-off policy is stated.
    #[test]
    fn adev_1053_sort_is_ios_choices_in_ios_order() {
        let ios = [
            ("auto", "lists.auto"),
            ("manual", "lists.manual"),
            ("when", "lists.due_date"),
            ("priority", "tasks.priority"),
            ("createdAt", "lists.created_date"),
            ("completedAt", "lists.recently_completed"),
        ];
        assert_eq!(picks_of(&groups(&list()), "sortBy"), owned(&ios));

        let mut stated = owned(&ios);
        stated.push(("policy".into(), "lists.sort_policy"));
        assert_eq!(
            picks_of(&groups_offering(&list(), &[], &[], true), "sortBy"),
            stated
        );

        // Saved without a policy (it was withdrawn): still offered, and ticked.
        let mut saved = list();
        saved.sort_by = Some("policy".into());
        let sheet = groups(&saved);
        assert_eq!(picks_of(&sheet, "sortBy"), stated);
        assert_eq!(picked(&sheet, "sortBy"), "policy");

        let mut done = list();
        done.sort_by = Some("completedAt".into());
        assert_eq!(picked(&groups(&done), "sortBy"), "completedAt");
    }

    /// ADEV-1053: "In a public list" is no client's choice; it shows only while it is saved.
    #[test]
    fn adev_1053_public_lists_is_offered_only_while_saved() {
        let plain = picks_of(&groups(&list()), "filterInLists");
        assert!(!plain.iter().any(|(value, _)| value == "public_lists"));

        let mut saved = list();
        saved.filter_in_lists = Some("public_lists".into());
        let sheet = groups(&saved);
        assert_eq!(picked(&sheet, "filterInLists"), "public_lists");
        assert!(picks_of(&sheet, "filterInLists")
            .contains(&("public_lists".into(), "filter.lists.public")));
    }

    /// ADEV-1053: the groups come in iOS's order, each titled and worded with iOS's keys.
    #[test]
    fn adev_1053_groups_are_ios_order_and_keys() {
        let groups = groups(&list());
        let titles: Vec<(&str, &str)> = groups
            .iter()
            .map(|group| (group.field, group.title_key))
            .collect();
        assert_eq!(
            titles,
            vec![
                ("filterCompletion", "lists.task_completion"),
                ("filterAssignee", "tasks.assignee"),
                ("filterDueDate", "tasks.due_date"),
                ("filterPriority", "tasks.priority"),
                ("filterAssignedBy", "lists.assigned_by"),
                // After "assigned by", where web's sheet has it (ADEV-1448).
                ("filterHiddenStatuses", "filter.states.title"),
                ("filterRepeating", "lists.repeating"),
                ("filterInLists", "lists.list_membership"),
                ("sortBy", "lists.sort_by"),
            ]
        );
        assert_eq!(
            picks_of(&groups, "filterCompletion"),
            owned(&[
                ("default", "lists.incomplete_completed_recently"),
                ("all", "lists.all"),
                ("completed", "tasks.completed"),
                ("incomplete", "tasks.incomplete"),
            ])
        );
        assert_eq!(
            picks_of(&groups, "filterAssignee"),
            owned(&[
                ("all", "lists.all"),
                ("current_user", "lists.me"),
                ("not_current_user", "lists.not_me"),
                ("unassigned", "assignee.unassigned"),
            ])
        );
        assert_eq!(
            picks_of(&groups, "filterDueDate"),
            owned(&[
                ("all", "lists.all"),
                ("overdue", "lists.overdue"),
                ("today", "time.today"),
                ("this_week", "lists.this_week"),
                ("this_month", "lists.this_month"),
                ("no_date", "lists.no_date"),
            ])
        );
        assert_eq!(
            picks_of(&groups, "filterAssignedBy"),
            owned(&[
                ("all", "lists.all"),
                ("current_user", "lists.me"),
                ("not_current_user", "lists.not_me"),
            ])
        );
        assert_eq!(
            picks_of(&groups, "filterInLists"),
            owned(&[
                ("dont_filter", "lists.all_tasks"),
                ("in_list", "lists.in_any_list"),
                ("not_in_list", "lists.not_in_any_list"),
            ])
        );
        let repeating = picks_of(&groups, "filterRepeating");
        assert_eq!(repeating[0], ("all".into(), "lists.all"));
        assert_eq!(
            repeating[1],
            ("not_repeating".into(), "lists.not_repeating")
        );
    }

    /// ADEV-1053: the rule answers what the command does, and every key it can ask for is named.
    #[test]
    fn adev_1053_options_carry_is_filtered_and_every_key_is_listed() {
        let mut narrowed = list();
        narrowed.filter_priority = Some("3".into());
        let answer = options(&narrowed, &lists(), &[], true);
        assert!(answer.is_filtered);
        assert_eq!(
            answer.groups,
            groups_offering(&narrowed, &lists(), &[], true)
        );

        let keys = keys();
        for key in [
            "lists.sort_policy",
            "lists.recently_completed",
            "filter.lists.public",
            "filter.lists.also_in",
            "sort.list",
        ] {
            assert!(keys.contains(&key), "{key}");
        }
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
                ("all", "lists.all_priorities"),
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
            .skip(3)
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
            .skip(3)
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
            vec![
                "auto",
                "list",
                "manual",
                "when",
                "priority",
                "createdAt",
                "completedAt"
            ]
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
            .skip(3)
            .map(|p| p.value.as_str())
            .collect();
        assert_eq!(offered, vec!["list:l2", "list:l1"]);
    }

    fn states(groups: Vec<FilterGroup>) -> FilterGroup {
        groups
            .into_iter()
            .find(|group| group.field == "filterHiddenStatuses")
            .expect("a board-state group")
    }

    /// ADEV-1448: every `filter*` field of a list is in the one list of filters. The model's source
    /// is read because a field nobody added to [`FilterField`] is exactly what no value can show.
    #[test]
    fn adev_1448_every_filter_field_of_the_model_is_in_the_one_list() {
        let mut in_model: Vec<String> = include_str!("../model/list.rs")
            .lines()
            .filter_map(|line| line.trim().strip_prefix("pub filter_"))
            .filter_map(|line| line.split(':').next())
            .map(|name| {
                let words = name.split('_').map(|word| {
                    let (first, rest) = word.split_at(1);
                    first.to_uppercase() + rest
                });
                format!("filter{}", words.collect::<String>())
            })
            .collect();
        let mut listed: Vec<String> = FilterField::ALL
            .iter()
            .map(|field| field.name().to_string())
            .collect();
        in_model.sort();
        listed.sort();
        assert_eq!(in_model, listed);
    }

    /// ADEV-1448: each filter is offered on a list's sheet and a project's, counted by
    /// `is_filtered`, and applied. One that is in some of those and not the others fails here.
    #[test]
    fn adev_1448_every_filter_is_offered_counted_and_applied() {
        let task: crate::model::Task = serde_json::from_value(serde_json::json!({
            "id": "t", "title": "t", "listIds": ["l1"], "priority": 1, "statusRole": "waiting",
            "assigneeId": "someone", "creatorId": "someone",
        }))
        .expect("a task");
        let now = "2026-12-29T12:00:00Z".parse().expect("a time");
        for field in FilterField::ALL {
            // A value of this filter that the task above does not pass.
            let value = match field {
                FilterField::Completion => "completed",
                FilterField::Assignee => "unassigned",
                FilterField::DueDate => "today",
                FilterField::Priority => "3",
                FilterField::AssignedBy => "current_user",
                FilterField::HiddenStatuses => "waiting",
                FilterField::Repeating => "daily",
                FilterField::InLists => "not_in_list",
            };
            let name = field.name();
            let with = |value: Option<&str>| -> TaskList {
                serde_json::from_value(serde_json::json!({ "id": "l1", name: value }))
                    .expect("a list")
            };
            let keeps = |list: &TaskList| {
                filters::keeps(&task, list, Some("me"), now, jiff::tz::Offset::UTC)
            };
            let (plain, narrowed) = (with(None), with(Some(value)));

            assert_eq!(field.saved(&narrowed), Some(value), "{name}");
            assert!(!is_filtered(&plain) && keeps(&plain), "{name}");
            assert!(is_filtered(&narrowed), "{name} is not counted");
            assert!(!keeps(&narrowed), "{name} is not applied");
            for sheet in [groups(&narrowed), project_view_groups(&narrowed, &[], true)] {
                let offered: Vec<_> = sheet.iter().filter(|group| group.field == name).collect();
                assert_eq!(offered.len(), 1, "{name} is not offered once");
                match &offered[0].multi {
                    Some(multi) => assert!(multi.toggles.iter().any(|toggle| !toggle.is_shown)),
                    None => assert_eq!(picked(&sheet, name), value),
                }
            }
        }
    }

    /// ADEV-1448: the choices are the board's columns, custom and renamed ones included, under the
    /// ids the filter saves. A multi-select has no `picks`, so nothing can draw it as a radio.
    #[test]
    fn adev_1448_board_state_offers_the_boards_columns() {
        let custom = serde_json::json!([
            { "role": "custom-qa", "name": "QA", "order": 1 },
            { "role": "doing", "name": "Building", "order": 0 },
        ]);
        let columns = crate::board::columns(Some(&custom));
        let on_list = states(groups_offering(&list(), &[], &columns, false));
        let on_project = states(project_view_options(&list(), &[], &columns, true).groups);
        assert_eq!(on_list, on_project);
        assert_eq!(on_list.kind, FilterKind::Multi);
        assert!(on_list.picks.is_empty());

        let multi = on_list.multi.expect("toggles");
        let offered: Vec<_> = multi
            .toggles
            .iter()
            .map(|toggle| (toggle.id.as_str(), toggle.title.as_str(), toggle.is_shown))
            .collect();
        assert_eq!(
            offered,
            vec![
                ("waiting", "Waiting", true),
                ("__inbox__", "Ideas/Inbox", true),
                ("ready", "Ready", true),
                ("doing", "Building", true),
                ("custom-qa", "QA", true),
                ("__done__", "Done", true),
            ]
        );
        assert_eq!(multi.summary.title_key, Some("filter.states.all"));
        assert_eq!(multi.show_all, None);
    }

    /// ADEV-1448: a tap writes the whole new value, and turning the last hidden state back on
    /// writes `null`. A saved id with no column on this board survives the tap.
    #[test]
    fn adev_1448_a_tap_on_a_board_state_writes_the_whole_value() {
        let after = |saved: Option<&str>, id: &str| {
            let mut list = list();
            list.filter_hidden_statuses = saved.map(str::to_string);
            let multi = states(groups(&list)).multi.expect("toggles");
            let toggle = multi.toggles.into_iter().find(|toggle| toggle.id == id);
            toggle.expect("a toggle").value
        };
        assert_eq!(after(None, "waiting").as_deref(), Some("waiting"));
        assert_eq!(
            after(Some("waiting"), "__done__").as_deref(),
            Some("waiting,__done__")
        );
        assert_eq!(
            after(Some("waiting, __done__"), "waiting").as_deref(),
            Some("__done__")
        );
        assert_eq!(after(Some("waiting"), "waiting"), None);
        assert_eq!(
            after(Some("custom-gone,waiting"), "waiting").as_deref(),
            Some("custom-gone")
        );
    }

    /// ADEV-1448: the closed control says "All states", the one state shown, or how many are.
    #[test]
    fn adev_1448_board_state_summary() {
        let summary = |saved: &str| {
            let mut list = list();
            list.filter_hidden_statuses = Some(saved.into());
            let multi = states(groups(&list)).multi.expect("toggles");
            assert_eq!(multi.show_all.is_some(), !saved.is_empty(), "{saved}");
            multi.summary
        };
        assert_eq!(summary("").title_key, Some("filter.states.all"));
        let some = summary("waiting,__done__");
        assert_eq!(some.title_key, Some("filter.states.shown"));
        assert_eq!((some.shown, some.total), (3, 5));
        let one = summary("__inbox__,ready,doing,__done__");
        assert_eq!(
            (one.title_key, one.title.as_deref()),
            (None, Some("Waiting"))
        );
    }

    /// ADEV-1731: My Tasks alone offers "Assigned to me by others", under the date filter. It adds
    /// tasks, so it never says My Tasks is filtered.
    #[test]
    fn adev_1731_only_my_tasks_offers_what_others_assigned() {
        let mut mine = TaskList::new(crate::filters::my_tasks::VIRTUAL_ID, "My Tasks");
        let fields: Vec<_> = groups(&mine).iter().map(|group| group.field).collect();
        let at = |name| fields.iter().position(|field| *field == name);
        assert_eq!(at("includeAssigned"), at("filterDueDate").map(|at| at + 1));
        assert_eq!(picked(&groups(&mine), "includeAssigned"), "none");

        mine.include_assigned = Some("recent".into());
        assert_eq!(picked(&groups(&mine), "includeAssigned"), "recent");
        assert!(!is_filtered(&mine));

        for sheet in [groups(&list()), project_view_groups(&list(), &[], true)] {
            assert!(sheet.iter().all(|group| group.field != "includeAssigned"));
        }
    }

    /// ADEV-1556: My Tasks offers every sort and filter a list does but the assignee, which is what
    /// My Tasks is (D25), and one of its own (ADEV-1731).
    #[test]
    fn adev_1556_my_tasks_offers_a_lists_groups_but_the_assignee() {
        let others = [TaskList::new("l2", "Home")];
        let mine = TaskList::new(crate::filters::my_tasks::VIRTUAL_ID, "My Tasks");
        let mut expected = groups_among(&list(), &others);
        expected.retain(|group| group.field != "filterAssignee");
        let mut offered = groups_among(&mine, &others);
        offered.retain(|group| group.field != "includeAssigned");
        assert_eq!(offered, expected);
    }

    /// Virtual lists are not somewhere a card lives, so they are not offered.
    #[test]
    fn adev_736_virtual_lists_are_not_offered() {
        let mut today = TaskList::new("v1", "Today");
        today.is_virtual = Some(true);
        let group = in_lists(groups_among(&list(), &[today]));
        assert_eq!(group.picks.len(), 3);
    }
}
