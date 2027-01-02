//! How a list's saved filters and sort setting turn every task into what is shown.
//!
//! Ported from `astrid-ios/Astrid App/Core/Filters/ListTaskFiltering.swift`, which is itself the
//! shared module iOS and Mac call so neither reimplements it. This crate is the third
//! implementation of these rules and the last one that should ever be written: the shell calls
//! these functions and renders the answer.
//!
//! Pure throughout. The current user id, the manual order, the clock and the reader's UTC offset
//! are all passed in, so every rule is a test rather than a screen somebody has to set up.
//!
//! ## One rule worth stating twice
//!
//! **An unrecognised filter value keeps everything.** These values are saved on the server and
//! synced between clients, so a build from six months ago will see values it has never heard of.
//! Treating an unknown value as "matches nothing" empties the list — the user's list, on their
//! screen, for no reason they can see. Every `match` here therefore ends in "keep it" — except the
//! completion filter, which reads an unknown value as `default` the way iOS does (open tasks plus
//! recent completions, so still never an empty list; `docs/CONTRACTS.md` D22).
//!
//! The due-date filter has one gap in that rule, inherited from iOS rather than chosen: a task with
//! no due date is decided before the filter is read, so an unrecognised value hides undated tasks
//! while keeping dated ones. Web keeps them; this follows iOS (`docs/CONTRACTS.md` D7, measured by
//! `contracts/fixtures/filters.json`).

pub mod include_assigned;
pub mod my_tasks;
pub mod recently_completed;
pub mod subtasks;

use jiff::civil::{Date, Time};
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};

use crate::model::{Privacy, Task, TaskList};

/// Apply every saved filter on `list` to `tasks`, keeping what passes.
///
/// Borrowed, because the caller that matters — one list's rows, on every refresh — has ten
/// thousand tasks and no use for a second copy of them. [`filter_for_list`] is the owned version
/// for anything that does.
pub fn filter_refs<'a>(
    tasks: &'a [Task],
    list: &TaskList,
    current_user_id: Option<&str>,
    now: Timestamp,
    offset: Offset,
) -> Vec<&'a Task> {
    tasks
        .iter()
        .filter(|task| keeps(task, list, current_user_id, now, offset))
        .collect()
}

/// Whether every saved filter on `list` keeps this one task — [`filter_refs`] for a single task.
///
/// Split out so a caller that already holds references, rather than a `&[Task]` it may sort in
/// place, filters without first copying them: [`crate::rows::assemble::select`] sorts into
/// `Vec<&Task>` before anything else runs, and had no way to apply the saved filters to it.
pub fn keeps(
    task: &Task,
    list: &TaskList,
    current_user_id: Option<&str>,
    now: Timestamp,
    offset: Offset,
) -> bool {
    // Completion is first in the list: it hides most of what is hidden, and every other filter is
    // cheaper to skip than to run.
    FilterField::ALL
        .into_iter()
        .all(|field| field.keeps(task, list, current_user_id, now, offset))
}

/// Every filter a list or a project view saves (ADEV-1448).
///
/// **The one list of them.** What the sheet offers ([`crate::rows::filter_picks`]), whether a view
/// is narrowed (`is_filtered`) and which tasks it keeps ([`keeps`]) all walk [`FilterField::ALL`],
/// so a filter added here reaches a list and a project, in every app, at once. Board state was once
/// in two of the three, and each app drew its own control for it, on a list only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterField {
    Completion,
    Assignee,
    DueDate,
    Priority,
    AssignedBy,
    HiddenStatuses,
    Repeating,
    InLists,
}

impl FilterField {
    /// In the order the sheet draws them (ADEV-1053, D81).
    pub const ALL: [FilterField; 8] = [
        FilterField::Completion,
        FilterField::Assignee,
        FilterField::DueDate,
        FilterField::Priority,
        FilterField::AssignedBy,
        FilterField::HiddenStatuses,
        FilterField::Repeating,
        FilterField::InLists,
    ];

    /// The field on the list and in the saved project view, as the API spells it.
    pub const fn name(self) -> &'static str {
        match self {
            FilterField::Completion => "filterCompletion",
            FilterField::Assignee => "filterAssignee",
            FilterField::DueDate => "filterDueDate",
            FilterField::Priority => "filterPriority",
            FilterField::AssignedBy => "filterAssignedBy",
            FilterField::HiddenStatuses => "filterHiddenStatuses",
            FilterField::Repeating => "filterRepeating",
            FilterField::InLists => "filterInLists",
        }
    }

    /// What `list` has saved for it.
    pub fn saved(self, list: &TaskList) -> Option<&str> {
        match self {
            FilterField::Completion => &list.filter_completion,
            FilterField::Assignee => &list.filter_assignee,
            FilterField::DueDate => &list.filter_due_date,
            FilterField::Priority => &list.filter_priority,
            FilterField::AssignedBy => &list.filter_assigned_by,
            FilterField::HiddenStatuses => &list.filter_hidden_statuses,
            FilterField::Repeating => &list.filter_repeating,
            FilterField::InLists => &list.filter_in_lists,
        }
        .as_deref()
    }

    /// The value that means the same as nothing saved. Board state has none: its "show all" is
    /// `null`.
    pub const fn unset(self) -> &'static str {
        match self {
            FilterField::Completion => "default",
            FilterField::InLists => "dont_filter",
            FilterField::HiddenStatuses => "",
            FilterField::Assignee
            | FilterField::DueDate
            | FilterField::Priority
            | FilterField::AssignedBy
            | FilterField::Repeating => "all",
        }
    }

    /// Whether it is set to something other than its default on `list`.
    pub fn narrows(self, list: &TaskList) -> bool {
        let saved = self.saved(list);
        match self {
            // A value that names no column hides nothing.
            FilterField::HiddenStatuses => !hidden_statuses(saved).is_empty(),
            _ => saved.is_some_and(|value| !value.is_empty() && value != self.unset()),
        }
    }

    /// Whether what `list` has saved for it keeps `task`.
    pub fn keeps(
        self,
        task: &Task,
        list: &TaskList,
        current_user_id: Option<&str>,
        now: Timestamp,
        offset: Offset,
    ) -> bool {
        let saved = self.saved(list);
        match self {
            FilterField::Completion => shown_by_completion(task, list, now, offset),
            FilterField::Assignee => matches_assignee(task, saved, current_user_id),
            FilterField::DueDate => {
                matches_due_date(task, saved, now, offset)
                    || include_assigned::keeps(task, list, current_user_id, now, offset)
            }
            FilterField::Priority => matches_priority(task, saved),
            FilterField::AssignedBy => matches_assigned_by(task, saved, current_user_id),
            FilterField::HiddenStatuses => matches_hidden_statuses(task, saved),
            FilterField::Repeating => matches_repeating(task, saved),
            FilterField::InLists => matches_in_lists(task, saved),
        }
    }
}

/// [`keeps`] without the completion filter: every other [`FilterField`]. The board reads exactly
/// these from the list it was opened from and decides completion itself, through its Done column
/// and window (ADEV-695).
pub fn keeps_except_completion(
    task: &Task,
    list: &TaskList,
    current_user_id: Option<&str>,
    now: Timestamp,
    offset: Offset,
) -> bool {
    FilterField::ALL
        .into_iter()
        .filter(|field| *field != FilterField::Completion)
        .all(|field| field.keeps(task, list, current_user_id, now, offset))
}

/// The board-state column of a task with no state — "Ideas/Inbox" (web `INBOX_COLUMN_ID`).
pub const INBOX_COLUMN_ID: &str = "__inbox__";
/// The board-state column of a completed task (web `DONE_COLUMN_ID`).
pub const DONE_COLUMN_ID: &str = "__done__";

/// Which board-state column `task` sits in for `filterHiddenStatuses` (ADEV-993; web
/// `taskColumnId`): Done when completed, whatever its role; otherwise its role, and Inbox when it
/// has none.
pub fn column_id(task: &Task) -> &str {
    if task.completed {
        return DONE_COLUMN_ID;
    }
    match task.status_role.as_deref() {
        Some(role) if !role.is_empty() => role,
        _ => INBOX_COLUMN_ID,
    }
}

/// The column ids a stored `filterHiddenStatuses` hides, in order, once each (web
/// `parseHiddenStatuses`). Tolerant: anything unreadable hides nothing.
pub fn hidden_statuses(value: Option<&str>) -> Vec<&str> {
    let mut hidden: Vec<&str> = Vec::new();
    for id in value.unwrap_or_default().split(',').map(str::trim) {
        if !id.is_empty() && !hidden.contains(&id) {
            hidden.push(id);
        }
    }
    hidden
}

/// The value to save for a set of hidden column ids (web `formatHiddenStatuses`): `None` shows all.
pub fn format_hidden_statuses(hidden: &[&str]) -> Option<String> {
    (!hidden.is_empty()).then(|| hidden.join(","))
}

/// The id `filterHiddenStatuses` saves for a board column. A state column's is its role; Inbox and
/// Done have ids of the filter's own, not the board's `__virtual_*` ones.
pub fn status_filter_id(column: &crate::board::BoardColumn) -> &str {
    match column.kind {
        crate::board::ColumnKind::Inbox => INBOX_COLUMN_ID,
        crate::board::ColumnKind::Done => DONE_COLUMN_ID,
        crate::board::ColumnKind::Status => &column.id,
    }
}

/// Whether `task`'s board state is not one `filter` hides (web `matchesStatusFilter`, ADEV-397).
/// Nothing hidden keeps everything. It only narrows: a completed task the completion filter
/// already dropped is not brought back by keeping Done.
pub fn matches_hidden_statuses(task: &Task, filter: Option<&str>) -> bool {
    let hidden = hidden_statuses(filter);
    hidden.is_empty() || !hidden.contains(&column_id(task))
}

/// Whether `list`'s completion filter — with its recently-completed window — keeps `task`.
///
/// The one filter a spliced subtask obeys (AITD-460). iOS draws a parent's subtasks by the
/// completion setting of the view they sit in and nothing else, so a subtask of a different
/// priority, assignee or due date than the list's filters ask for still shows under a parent that
/// passed them: the filters choose which tasks lead a row, not which of their parts are listed.
pub fn shown_by_completion(task: &Task, list: &TaskList, now: Timestamp, offset: Offset) -> bool {
    let completion = list.filter_completion.as_deref().unwrap_or("default");
    if task.completed {
        recently_completed::should_show_completed(
            Some(completion),
            task.completed_at,
            task.updated_at,
            list.recently_completed_window.as_ref(),
            now,
            offset,
        )
    } else {
        recently_completed::should_show_open(Some(completion))
    }
}

/// The order every list draws from before its own sort: due date (undated last), then newest
/// created, then id — iOS's `TaskOrdering`, the order its task store is kept in (AITD-460).
///
/// Not a sort anybody picks. It decides ties: every list sort is stable, so two tasks a sort
/// cannot tell apart — the same priority and no due date under "priority", say — keep this order,
/// and a cache read in storage order would put them differently on every client.
pub fn display_order(a: &Task, b: &Task) -> std::cmp::Ordering {
    due_date_order(a, b)
        .then_with(|| created_at_of(b).cmp(&created_at_of(a)))
        .then_with(|| a.id.cmp(&b.id))
}

/// The same, owned. One clone of everything that passed.
pub fn filter_for_list(
    tasks: &[Task],
    list: &TaskList,
    current_user_id: Option<&str>,
    now: Timestamp,
    offset: Offset,
) -> Vec<Task> {
    filter_refs(tasks, list, current_user_id, now, offset)
        .into_iter()
        .cloned()
        .collect()
}

fn matches_priority(task: &Task, filter: Option<&str>) -> bool {
    match filter {
        Some(value) if value != "all" => match value.parse::<i64>() {
            Ok(priority) => task.priority.as_i64() == priority,
            // A priority filter that is not a number is a value this build does not understand.
            Err(_) => true,
        },
        _ => true,
    }
}

/// The time-bound due-date buckets.
///
/// All-day tasks compare in UTC and timed tasks in the reader's local time, because that is what
/// each of them means: an all-day task is a calendar day (see [`crate::model::date`]) and a timed
/// one is an instant that belongs to the day the reader sees it on.
///
/// Overdue incomplete tasks surface in every forward-looking bucket. A "today" list that hid what
/// was due yesterday and never done is a list that helps you forget.
pub fn matches_due_date(task: &Task, filter: Option<&str>, now: Timestamp, offset: Offset) -> bool {
    let Some(filter) = filter.filter(|value| *value != "all") else {
        return true;
    };
    // Undated tasks are answered before the filter is examined, which is what makes an
    // unrecognised value hide them. Faithful to the Swift implementation (web keeps them); see the
    // module note and `docs/CONTRACTS.md` D7.
    let Some(due) = task.due_date_time else {
        return filter == "no_date";
    };
    if filter == "no_date" {
        return false;
    }

    let (today, due_day) = if task.is_all_day {
        (
            start_of_day_utc(local_day(now, offset)),
            start_of_day_utc(crate::model::date::all_day_date(due)),
        )
    } else {
        (start_of_day_at(now, offset), start_of_day_at(due, offset))
    };

    let overdue_incomplete = due_day < today && !task.completed;
    match filter {
        "overdue" => due_day < today && !task.completed,
        "today" => due_day == today || overdue_incomplete,
        "this_week" => {
            (due_day >= today && due_day <= crate::model::date::plus(today, days(7)))
                || overdue_incomplete
        }
        "this_month" => {
            (due_day >= today && due_day <= crate::model::date::plus(today, days(30)))
                || overdue_incomplete
        }
        _ => true,
    }
}

fn matches_assignee(task: &Task, filter: Option<&str>, current_user_id: Option<&str>) -> bool {
    let Some(filter) = filter.filter(|value| *value != "all") else {
        return true;
    };
    let assignee = task
        .assignee_id
        .as_deref()
        .or(task.assignee.as_ref().map(|user| user.id.as_str()));
    match filter {
        // Signed out, "assigned to me" matches nothing rather than everything. Showing every task
        // as if it were yours is the more alarming of the two failures.
        "current_user" => current_user_id.is_some() && assignee == current_user_id,
        "not_current_user" => assignee.is_some() && assignee != current_user_id,
        "unassigned" => assignee.is_none(),
        id => assignee == Some(id),
    }
}

/// The repeating filter.
///
/// It was persisted and synced by every client and applied by none, so the control did nothing
/// anywhere until this was written.
fn matches_repeating(task: &Task, filter: Option<&str>) -> bool {
    let Some(filter) = filter.filter(|value| *value != "all") else {
        return true;
    };
    let cadence = task
        .repeating
        .and_then(|repeating| serde_json::to_value(repeating).ok())
        .and_then(|value| value.as_str().map(str::to_string));
    match filter {
        "not_repeating" => !task.is_repeating(),
        "daily" | "weekly" | "monthly" | "yearly" | "custom" => cadence.as_deref() == Some(filter),
        _ => true,
    }
}

/// Whether what `list` shows depends on who gave each task ([`Task::giver_id`]). A caller filtering
/// from a cache that does not keep the assigner must read whole tasks when it does.
pub fn reads_giver(list: &TaskList) -> bool {
    FilterField::AssignedBy.narrows(list) || include_assigned::is_on(list)
}

/// Who gave the task ([`Task::giver_id`]), not who created it (ADEV-1742): a task the reader made
/// and an agent handed back is the agent's doing.
fn matches_assigned_by(task: &Task, filter: Option<&str>, current_user_id: Option<&str>) -> bool {
    let Some(filter) = filter.filter(|value| *value != "all") else {
        return true;
    };
    let giver = task.giver_id();
    match filter {
        "current_user" => current_user_id.is_some() && giver == current_user_id,
        "not_current_user" => current_user_id.is_none() || giver != current_user_id,
        id => giver == Some(id),
    }
}

/// Which lists a task is on, as a filter.
///
/// `in_list` and `not_in_list` ask only whether the task is filed anywhere, which
/// [`Task::effective_list_ids`] answers from `listIds` or the nested `lists`, whichever the payload
/// carries. **`public_lists` is different on purpose**: privacy is a property of the *list*, and an
/// id carries no privacy, so the only thing a `&Task` can read it from is the nested `lists`. A
/// task whose payload has `listIds` and no inline list therefore does not match `public_lists`,
/// even when one of those ids names a public list the cache knows about.
///
/// Task `a09a1e2c` asked whether that is a bug to fix before `rowsForList` moves onto
/// `TaskSummary` — a `task_lists_membership × lists.privacy` join would be *strictly more
/// permissive* than this. It is **not** a bug, and the behaviour is pinned below:
///
/// - `public_lists` is this crate's own choice (`rows::filter_picks::IN_LISTS`), not a shared one.
///   `astrid-web`'s `filterInLists` is typed `"dont_filter" | "not_in_list" | "in_list"`
///   (`types/task.ts`) and `applyVirtualListFilter` has no fourth arm, so no cross-client contract
///   turns on the answer.
/// - `contracts/fixtures/filters.json` carries no `inLists` case at all, so nothing is locked.
/// - Widening it would silently *start* showing rows that are hidden today. That is a product
///   decision with no caller asking for it, not a refactor's to take in passing.
///
/// So a summary-backed `rowsForList` must reproduce nested-lists-only here rather than let the
/// join answer this one arm. See `docs/CONTRACTS.md` → D61.
fn matches_in_lists(task: &Task, filter: Option<&str>) -> bool {
    let Some(filter) = filter.filter(|value| *value != "dont_filter") else {
        return true;
    };
    let in_a_list = !task.effective_list_ids().is_empty();
    match filter {
        "not_in_list" => !in_a_list,
        "in_list" => in_a_list,
        "public_lists" => task
            .lists
            .iter()
            .flatten()
            .any(|list| list.privacy == Some(Privacy::Public)),
        // One named list, regular or label (a label is a flavour of list): "also in that list",
        // which is how a board is filtered by another list (ADEV-695). A build that predates this
        // reads the value as unknown and keeps everything.
        other => match other.strip_prefix("list:") {
            Some(id) => task
                .effective_list_ids()
                .iter()
                .any(|list_id| list_id == id),
            None => true,
        },
    }
}

/// Where a saved manual order puts each id, built once so a sort never searches the order per task
/// (ADEV-1567). An id saved twice keeps its first place.
pub(crate) fn manual_places(order: &[String]) -> std::collections::HashMap<&str, usize> {
    let mut places = std::collections::HashMap::with_capacity(order.len());
    for (at, id) in order.iter().enumerate() {
        places.entry(id.as_str()).or_insert(at);
    }
    places
}

/// The sort orders a list can be set to.
///
/// Completed tasks sink to the bottom in the value-based orders: a list where a finished task sits
/// between two live ones reads as unsorted, whatever the setting says.
///
/// Generic over what the slice holds so a caller that has references — which the row pipeline does,
/// to avoid copying ten thousand tasks per refresh — sorts them without owning them first.
pub fn sort_by_setting<T: std::borrow::Borrow<Task>>(
    tasks: &mut [T],
    sort_by: Option<&str>,
    manual_order: Option<&[String]>,
) {
    let completed_last = |a: &T, b: &T| completed_last(a.borrow(), b.borrow());
    let due_date_order = |a: &T, b: &T| due_date_order(a.borrow(), b.borrow());
    let created_at_of = |task: &T| created_at_of(task.borrow());
    let priority_of = |task: &T| task.borrow().priority;
    match sort_by.unwrap_or("auto") {
        "priority" => tasks.sort_by(|a, b| {
            completed_last(a, b)
                .then_with(|| priority_of(b).cmp(&priority_of(a)))
                .then_with(|| due_date_order(a, b))
        }),
        "when" => tasks.sort_by(|a, b| {
            completed_last(a, b)
                .then_with(|| due_date_order(a, b))
                .then_with(|| priority_of(b).cmp(&priority_of(a)))
        }),
        "createdAt" => tasks.sort_by_key(|task| std::cmp::Reverse(created_at_of(task))),
        // "Recently completed" (web's `lib/task-sort.ts`, iOS's `sortTasksByListSetting`, task
        // c6e87fb8): completed tasks LEAD, most recently completed first — `completedAt`, else
        // `updatedAt`, and a task with neither last — and the open half keeps auto's order.
        "completedAt" => tasks.sort_by(|a, b| {
            let (a, b) = (a.borrow(), b.borrow());
            b.completed.cmp(&a.completed).then_with(|| {
                if a.completed {
                    completion_stamp(b).cmp(&completion_stamp(a))
                } else {
                    auto_order(a, b)
                }
            })
        }),
        "manual" => match manual_order.filter(|order| !order.is_empty()) {
            Some(order) => {
                let places = manual_places(order);
                tasks.sort_by_cached_key(|task| {
                    let task: &Task = task.borrow();
                    match places.get(task.id.as_str()) {
                        Some(place) => (*place, None),
                        // A task the saved order has never seen — created since, or on another
                        // device — goes after the arranged ones rather than to the top, where it
                        // would look like the arrangement had been lost. Newest first among them.
                        None => (
                            usize::MAX,
                            Some(std::cmp::Reverse(self::created_at_of(task))),
                        ),
                    }
                })
            }
            // Set to manual with nothing arranged yet: newest first, the same as `createdAt`.
            None => tasks.sort_by_key(|task| std::cmp::Reverse(created_at_of(task))),
        },
        // The trade-off policy's order (ADEV-273, docs/GOAL_SIGNALS.md §5). It compares the key the
        // server stored with the estimate and never evaluates, so it needs no policy and is in
        // every build. A task with no key goes after every task with one, in auto's order; equal
        // keys tie through `display_order`. A client pinned before this reads the name as Auto.
        "policy" => tasks.sort_by(|a, b| {
            let (a, b) = (a.borrow(), b.borrow());
            fn key(task: &Task) -> Option<&Vec<i64>> {
                task.estimate.as_ref().map(|e| &e.sort_key)
            }
            self::completed_last(a, b).then_with(|| match (key(a), key(b)) {
                (Some(a_key), Some(b_key)) => a_key.cmp(b_key).then_with(|| display_order(a, b)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => auto_order(a, b),
            })
        }),
        // "auto", and anything a newer build introduced.
        _ => tasks.sort_by(|a, b| auto_order(a.borrow(), b.borrow())),
    }
}

/// Auto: open before completed, then priority (highest first), due date, and age.
fn auto_order(a: &Task, b: &Task) -> std::cmp::Ordering {
    completed_last(a, b)
        .then_with(|| b.priority.cmp(&a.priority))
        .then_with(|| due_date_order(a, b))
        .then_with(|| created_at_of(a).cmp(&created_at_of(b)))
}

/// When a completed task was finished, for "Recently completed": `completedAt` is the real stamp
/// (backdatable by sync), `updatedAt` the legacy fallback. `None` sorts before every stamp.
fn completion_stamp(task: &Task) -> Option<Timestamp> {
    task.completed_at.or(task.updated_at)
}

fn completed_last(a: &Task, b: &Task) -> std::cmp::Ordering {
    a.completed.cmp(&b.completed)
}

/// Earlier dates first; a task with no date sorts after every task that has one.
fn due_date_order(a: &Task, b: &Task) -> std::cmp::Ordering {
    match (a.due_date_time, b.due_date_time) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn created_at_of(task: &Task) -> Timestamp {
    task.created_at.unwrap_or(Timestamp::MIN)
}

/// `count` whole days of elapsed time, which is what the buckets above add to a start of day.
fn days(count: i64) -> SignedDuration {
    SignedDuration::from_hours(24 * count)
}

fn start_of_day_utc(date: Date) -> Timestamp {
    Offset::UTC
        .to_timestamp(date.to_datetime(Time::midnight()))
        .unwrap_or(Timestamp::MIN)
}

fn start_of_day_at(instant: Timestamp, offset: Offset) -> Timestamp {
    let midnight = offset
        .to_datetime(instant)
        .date()
        .to_datetime(Time::midnight());
    offset
        .to_timestamp(midnight)
        .or_else(|_| Offset::UTC.to_timestamp(midnight))
        .unwrap_or(Timestamp::MIN)
}

/// The day part of an instant as the reader sees it. Used by anything that groups by day.
pub fn local_day(instant: Timestamp, offset: Offset) -> Date {
    offset.to_datetime(instant).date()
}

/// Whether a task is overdue for the reader right now.
pub fn is_overdue(task: &Task, now: Timestamp, offset: Offset) -> bool {
    if task.completed {
        return false;
    }
    let Some(due) = task.due_date_time else {
        return false;
    };
    if task.is_all_day {
        // An all-day task is late once the reader's day has moved past its day — not at midnight
        // UTC, which is mid-afternoon for a third of the world.
        return crate::model::date::all_day_date(due) < local_day(now, offset);
    }
    due < now
}

/// Is this task due on the reader's today?
pub fn is_due_today(task: &Task, now: Timestamp, offset: Offset) -> bool {
    let Some(due) = task.due_date_time else {
        return false;
    };
    let today = local_day(now, offset);
    if task.is_all_day {
        crate::model::date::all_day_date(due) == today
    } else {
        local_day(due, offset) == today
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{date, Priority, Repeating};

    fn at(instant: &str) -> Timestamp {
        date::parse(instant).expect("an instant")
    }

    fn utc() -> Offset {
        Offset::UTC
    }

    fn now() -> Timestamp {
        at("2026-09-07T12:00:00Z")
    }

    fn list(filters: serde_json::Value) -> TaskList {
        let mut value = serde_json::json!({ "id": "l1", "name": "Home" });
        for (key, filter) in filters.as_object().expect("an object") {
            value[key] = filter.clone();
        }
        serde_json::from_value(value).expect("decodes")
    }

    fn task(id: &str) -> Task {
        Task::new(id, format!("Task {id}"))
    }

    fn ids(tasks: &[Task]) -> Vec<&str> {
        tasks.iter().map(|task| task.id.as_str()).collect()
    }

    /// ADEV-694: sharing a view never shares a task. A saved filter — whoever is a member of it,
    /// whatever filters its default carries — applies those filters to the tasks the viewer already
    /// has and returns a subset of them. A task nobody handed it can never appear, so two members
    /// of one saved filter see different contents, and joining one grants access to no task.
    #[test]
    fn adev_694_a_saved_filter_only_ever_narrows_what_the_viewer_already_has() {
        let mut saved = list(serde_json::json!({ "isVirtual": true, "filterCompletion": "all" }));
        saved.list_members = Some(vec![serde_json::from_value(
            serde_json::json!({ "userId": "newcomer", "role": "member" }),
        )
        .expect("a member")]);

        let mut urgent = task("urgent");
        urgent.priority = Priority::High;
        let calm = task("calm");

        let mine = [urgent.clone(), calm.clone()];
        let theirs = [calm.clone()];
        let seen_by = |tasks: &[Task]| -> Vec<String> {
            filter_refs(tasks, &saved, Some("newcomer"), now(), utc())
                .into_iter()
                .map(|task| task.id.clone())
                .collect()
        };
        // Each viewer's contents are drawn from their own tasks, and from nothing else.
        assert_eq!(seen_by(&mine), vec!["urgent", "calm"]);
        assert_eq!(seen_by(&theirs), vec!["calm"]);
        assert!(seen_by(&[]).is_empty(), "membership alone shows no task");

        // Narrower filters can only remove more.
        let narrowed =
            list(serde_json::json!({ "filterPriority": "3", "filterCompletion": "all" }));
        let kept = filter_refs(&mine, &narrowed, Some("newcomer"), now(), utc());
        assert!(kept
            .iter()
            .all(|task| mine.iter().any(|own| own.id == task.id)));
    }

    // ── Board state (ADEV-993) ───────────────────────────────────────────────────────────────

    fn in_state(id: &str, role: Option<&str>, completed: bool) -> Task {
        let mut task = task(id);
        task.status_role = role.map(str::to_string);
        task.completed = completed;
        task.completed_at = completed.then(now);
        task
    }

    /// web `lib/status-filter.ts` (ADEV-397), as its own tests state it: completed is Done
    /// whatever its role, no state (or an empty one) is Inbox, otherwise the state; nothing hidden
    /// shows all.
    #[test]
    fn adev_993_the_board_state_filter_hides_the_columns_it_names() {
        let tasks = [
            in_state("inbox", None, false),
            in_state("blank", Some(""), false),
            in_state("doing", Some("doing"), false),
            in_state("waiting", Some("waiting"), false),
            in_state("review", Some("in-review"), false),
            in_state("done-waiting", Some("waiting"), true),
        ];
        let shown = |hidden: serde_json::Value| -> Vec<String> {
            let list = list(serde_json::json!({
                "filterCompletion": "all", "filterHiddenStatuses": hidden,
            }));
            filter_refs(&tasks, &list, None, now(), utc())
                .into_iter()
                .map(|task| task.id.clone())
                .collect()
        };
        let all = [
            "inbox",
            "blank",
            "doing",
            "waiting",
            "review",
            "done-waiting",
        ];
        assert_eq!(shown(serde_json::Value::Null), all);
        assert_eq!(shown(serde_json::json!("")), all);
        assert_eq!(shown(serde_json::json!(" ,, ")), all, "junk hides nothing");
        assert_eq!(
            shown(serde_json::json!("waiting, __done__,,")),
            ["inbox", "blank", "doing", "review"]
        );
        assert_eq!(
            shown(serde_json::json!("__inbox__")),
            ["doing", "waiting", "review", "done-waiting"]
        );
        assert_eq!(
            shown(serde_json::json!("in-review")),
            ["inbox", "blank", "doing", "waiting", "done-waiting"]
        );
        // A completed task is Done, whatever role it still carries.
        assert_eq!(
            shown(serde_json::json!("waiting")),
            ["inbox", "blank", "doing", "review", "done-waiting"]
        );
        assert_eq!(
            hidden_statuses(Some("waiting, __done__,,waiting")),
            ["waiting", "__done__"]
        );
        assert_eq!(column_id(&tasks[1]), INBOX_COLUMN_ID);
        assert_eq!(column_id(&tasks[5]), DONE_COLUMN_ID);
    }

    /// It narrows what the completion filter lets through and never widens it.
    #[test]
    fn adev_993_keeping_only_done_still_obeys_task_completion() {
        let tasks = [
            in_state("open", None, false),
            in_state("finished", None, true),
        ];
        let list = list(serde_json::json!({
            "filterCompletion": "incomplete", "filterHiddenStatuses": "__inbox__",
        }));
        assert!(filter_refs(&tasks, &list, None, now(), utc()).is_empty());
    }

    // ── Completion ───────────────────────────────────────────────────────────────────────────

    #[test]
    fn the_default_completion_filter_hides_what_was_finished_yesterday() {
        let mut fresh = task("fresh");
        fresh.completed = true;
        fresh.completed_at = Some(at("2026-09-07T11:00:00Z"));
        let mut stale = task("stale");
        stale.completed = true;
        stale.completed_at = Some(at("2026-09-01T11:00:00Z"));

        let filtered = filter_for_list(
            &[task("open"), fresh, stale],
            &list(serde_json::json!({})),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&filtered), vec!["open", "fresh"]);
    }

    /// D22, resolved toward iOS (`RecentlyCompletedPresets.applyCompletionFilterWithWindow`):
    /// `completed` is only finished tasks, `incomplete` only open ones, `all` everything, and
    /// `default` — and `hide`, `show` or any value iOS does not know — open tasks plus what was
    /// finished inside the window.
    #[test]
    fn d22_completion_filter_reads_ios_values() {
        let mut fresh = task("fresh");
        fresh.completed = true;
        fresh.completed_at = Some(at("2026-09-07T11:00:00Z"));
        let mut stale = task("stale");
        stale.completed = true;
        stale.completed_at = Some(at("2020-01-01T00:00:00Z"));
        let tasks = vec![task("open"), fresh, stale];

        let shown = |value: &str| {
            ids(&filter_for_list(
                &tasks,
                &list(serde_json::json!({ "filterCompletion": value })),
                None,
                now(),
                utc(),
            ))
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
        };

        assert_eq!(shown("all"), vec!["open", "fresh", "stale"]);
        assert_eq!(shown("completed"), vec!["fresh", "stale"]);
        assert_eq!(shown("incomplete"), vec!["open"]);
        assert_eq!(shown("default"), vec!["open", "fresh"]);
        for read_as_default in ["hide", "show", "somethingLater"] {
            assert_eq!(
                shown(read_as_default),
                vec!["open", "fresh"],
                "{read_as_default} reads as default"
            );
        }
    }

    // ── The rule that keeps lists from emptying ──────────────────────────────────────────────

    /// These values are synced between clients. A build that has never heard of one must show
    /// everything rather than nothing — the alternative is somebody's list going blank for a
    /// reason they cannot see.
    #[test]
    fn a_filter_value_this_build_does_not_know_keeps_everything() {
        let tasks = vec![task("a"), task("b")];
        for filter in [
            serde_json::json!({ "filterPriority": "somethingLater" }),
            serde_json::json!({ "filterRepeating": "somethingLater" }),
            serde_json::json!({ "filterInLists": "somethingLater" }),
            serde_json::json!({ "filterCompletion": "somethingLater" }),
            serde_json::json!({ "filterAssignee": "somebody-elses-id" }),
        ] {
            let filtered = filter_for_list(&tasks, &list(filter.clone()), None, now(), utc());
            assert_eq!(
                filtered.len(),
                if filter.get("filterAssignee").is_some() {
                    0
                } else {
                    2
                },
                "for {filter}"
            );
        }
    }

    /// The one gap in that rule, and it is inherited: the due-date filter decides undated tasks
    /// before it reads the filter value, so an unrecognised value keeps dated tasks and hides
    /// undated ones. Reproduced rather than fixed — see `docs/CONTRACTS.md` D7.
    #[test]
    fn an_unknown_due_date_filter_keeps_dated_tasks_and_drops_undated_ones() {
        let mut dated = task("dated");
        dated.due_date_time = Some(at("2026-09-07T12:00:00Z"));
        let filtered = filter_for_list(
            &[dated, task("undated")],
            &list(serde_json::json!({ "filterDueDate": "somethingLater" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&filtered), vec!["dated"]);
    }

    // ── Priority ─────────────────────────────────────────────────────────────────────────────

    #[test]
    fn the_priority_filter_matches_the_number_the_server_stores() {
        let mut high = task("high");
        high.priority = Priority::High;
        let filtered = filter_for_list(
            &[task("none"), high],
            &list(serde_json::json!({ "filterPriority": "3" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&filtered), vec!["high"]);
    }

    // ── Due date ─────────────────────────────────────────────────────────────────────────────

    /// A "today" list that hides what was due yesterday and never done is a list that helps you
    /// forget.
    #[test]
    fn overdue_work_surfaces_in_every_forward_looking_bucket() {
        let mut overdue = task("overdue");
        overdue.due_date_time = Some(at("2026-09-01T12:00:00Z"));
        let mut today = task("today");
        today.due_date_time = Some(at("2026-09-07T12:00:00Z"));
        let mut later = task("later");
        later.due_date_time = Some(at("2026-10-30T12:00:00Z"));

        for bucket in ["today", "this_week", "this_month"] {
            let filtered = filter_for_list(
                &[overdue.clone(), today.clone(), later.clone()],
                &list(serde_json::json!({ "filterDueDate": bucket })),
                None,
                now(),
                utc(),
            );
            assert!(ids(&filtered).contains(&"overdue"), "for {bucket}");
        }
    }

    /// A completed task that is past its date is not overdue — it is done.
    #[test]
    fn a_finished_task_is_never_overdue() {
        let mut done = task("done");
        done.completed = true;
        done.due_date_time = Some(at("2026-09-01T12:00:00Z"));
        let filtered = filter_for_list(
            &[done],
            &list(serde_json::json!({ "filterDueDate": "overdue", "filterCompletion": "show" })),
            None,
            now(),
            utc(),
        );
        assert!(filtered.is_empty());
    }

    #[test]
    fn no_date_selects_exactly_the_tasks_with_no_date() {
        let mut dated = task("dated");
        dated.due_date_time = Some(at("2026-09-07T12:00:00Z"));
        let filtered = filter_for_list(
            &[task("undated"), dated],
            &list(serde_json::json!({ "filterDueDate": "no_date" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&filtered), vec!["undated"]);
    }

    /// A timed task at 23:00 on the 7th in UTC-5 is due today for its reader, and tomorrow for
    /// UTC. The list has to agree with their calendar.
    #[test]
    fn a_timed_task_belongs_to_the_readers_day() {
        let new_york = Offset::from_seconds(-5 * 3600).expect("an offset");
        let mut tonight = task("tonight");
        // 23:00 on the 7th in New York is 04:00 on the 8th in UTC.
        tonight.is_all_day = false;
        tonight.due_date_time = Some(at("2026-09-08T04:00:00Z"));

        // 18:00 on the 7th in New York.
        let evening = at("2026-09-07T23:00:00Z");
        let filtered = filter_for_list(
            &[tonight],
            &list(serde_json::json!({ "filterDueDate": "today" })),
            None,
            evening,
            new_york,
        );
        assert_eq!(ids(&filtered), vec!["tonight"]);
    }

    // ── Assignee ─────────────────────────────────────────────────────────────────────────────

    #[test]
    fn the_assignee_filters_read_both_shapes_the_assignee_arrives_in() {
        let mut mine = task("mine");
        mine.assignee_id = Some("me".into());
        let embedded: Task =
            serde_json::from_str(r#"{"id":"also-mine","assignee":{"id":"me"}}"#).expect("decodes");
        let mut theirs = task("theirs");
        theirs.assignee_id = Some("them".into());

        let tasks = vec![mine, embedded, theirs, task("unassigned")];
        let filtered = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterAssignee": "current_user" })),
            Some("me"),
            now(),
            utc(),
        );
        assert_eq!(ids(&filtered), vec!["mine", "also-mine"]);

        let others = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterAssignee": "not_current_user" })),
            Some("me"),
            now(),
            utc(),
        );
        assert_eq!(ids(&others), vec!["theirs"]);

        let unassigned = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterAssignee": "unassigned" })),
            Some("me"),
            now(),
            utc(),
        );
        assert_eq!(ids(&unassigned), vec!["unassigned"]);
    }

    /// Signed out, "assigned to me" matches nothing. Showing every task as if it were yours is the
    /// more alarming of the two ways to be wrong.
    #[test]
    fn assigned_to_me_with_nobody_signed_in_matches_nothing() {
        let mut assigned = task("assigned");
        assigned.assignee_id = Some("someone".into());
        let filtered = filter_for_list(
            &[assigned],
            &list(serde_json::json!({ "filterAssignee": "current_user" })),
            None,
            now(),
            utc(),
        );
        assert!(filtered.is_empty());
    }

    // ── Repeating ────────────────────────────────────────────────────────────────────────────

    /// Saved and synced by every client, applied by none — the control did nothing anywhere.
    #[test]
    fn the_repeating_filter_finally_does_something() {
        let mut daily = task("daily");
        daily.repeating = Some(Repeating::Daily);
        let mut never = task("never");
        never.repeating = Some(Repeating::Never);
        let tasks = vec![daily, never, task("plain")];

        let repeating = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterRepeating": "daily" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&repeating), vec!["daily"]);

        let one_offs = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterRepeating": "not_repeating" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&one_offs), vec!["never", "plain"]);
    }

    // ── In lists ─────────────────────────────────────────────────────────────────────────────

    #[test]
    fn the_in_lists_filter_powers_the_virtual_lists() {
        let mut filed = task("filed");
        filed.list_ids = Some(vec!["l1".into()]);
        let tasks = vec![filed, task("loose")];

        let loose = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterInLists": "not_in_list" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&loose), vec!["loose"]);

        let filed_only = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterInLists": "in_list" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&filed_only), vec!["filed"]);
    }

    /// D61, task `a09a1e2c`: `public_lists` reads the task's **nested** lists, because privacy is
    /// a property of the list and an id carries none. A payload with `listIds` and no inline list
    /// does not match, even when the id names a list the cache knows to be public.
    ///
    /// This is the behaviour a summary-backed `rowsForList` must reproduce: a
    /// `task_lists_membership × lists.privacy` join would answer `true` for `by_id_only` below,
    /// which is strictly more permissive than the rule it would be replacing.
    #[test]
    fn the_public_lists_filter_reads_the_nested_lists_a09a1e2c() {
        let mut inline = task("inline");
        inline.lists = Some(vec![serde_json::from_value(serde_json::json!({
            "id": "open",
            "name": "Open to all",
            "privacy": "PUBLIC",
        }))
        .expect("a list")]);

        let mut by_id_only = task("by_id_only");
        by_id_only.list_ids = Some(vec!["open".into()]);

        let mut inline_private = task("inline_private");
        inline_private.lists = Some(vec![serde_json::from_value(serde_json::json!({
            "id": "shut",
            "name": "Mine",
            "privacy": "PRIVATE",
        }))
        .expect("a list")]);

        let tasks = vec![inline, by_id_only, inline_private];

        let public = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterInLists": "public_lists" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&public), vec!["inline"]);

        // The sibling arm reads `effective_list_ids()`, so it keeps all three. The two arms
        // disagreeing about `by_id_only` is the point, not an oversight.
        let filed = filter_for_list(
            &tasks,
            &list(serde_json::json!({ "filterInLists": "in_list" })),
            None,
            now(),
            utc(),
        );
        assert_eq!(ids(&filed), vec!["inline", "by_id_only", "inline_private"]);
    }

    // ── Sorting ──────────────────────────────────────────────────────────────────────────────

    /// A finished task sitting between two live ones reads as unsorted, whatever the setting says.
    #[test]
    fn completed_tasks_sink_in_the_value_based_orders() {
        let mut done = task("done");
        done.completed = true;
        done.priority = Priority::High;
        let mut open = task("open");
        open.priority = Priority::Low;

        for order in ["auto", "priority", "when"] {
            let mut tasks = vec![done.clone(), open.clone()];
            sort_by_setting(&mut tasks, Some(order), None);
            assert_eq!(ids(&tasks), vec!["open", "done"], "for {order}");
        }
    }

    #[test]
    fn auto_is_priority_then_due_date_then_age() {
        let mut high = task("high");
        high.priority = Priority::High;
        let mut soon = task("soon");
        soon.due_date_time = Some(at("2026-09-08T12:00:00Z"));
        let mut later = task("later");
        later.due_date_time = Some(at("2026-09-30T12:00:00Z"));

        let mut tasks = vec![later, soon, high];
        sort_by_setting(&mut tasks, Some("auto"), None);
        assert_eq!(ids(&tasks), vec!["high", "soon", "later"]);
    }

    /// A task with no date sorts after every task that has one, in every order that considers
    /// dates. Undated work at the top of a "when" list is the complaint this prevents.
    #[test]
    fn an_undated_task_sorts_after_every_dated_one() {
        let mut dated = task("dated");
        dated.due_date_time = Some(at("2026-12-31T12:00:00Z"));
        let mut tasks = vec![task("undated"), dated];
        sort_by_setting(&mut tasks, Some("when"), None);
        assert_eq!(ids(&tasks), vec!["dated", "undated"]);
    }

    /// A task created since the arrangement was saved goes after the arranged ones. Putting it
    /// first would look like the arrangement had been lost.
    #[test]
    fn manual_order_puts_unarranged_tasks_after_the_arranged_ones() {
        let order = vec!["b".to_string(), "a".to_string()];
        let mut new_one = task("new");
        new_one.created_at = Some(at("2026-09-07T12:00:00Z"));
        let mut tasks = vec![task("a"), new_one, task("b")];
        sort_by_setting(&mut tasks, Some("manual"), Some(&order));
        assert_eq!(ids(&tasks), vec!["b", "a", "new"]);
    }

    /// ADEV-1567: each task's place was searched for inside the comparator, so the cost grew with
    /// the square of the list. Counted rather than timed: a sort reads each task a fixed number of
    /// times, however long the saved order is.
    #[test]
    fn adev1567_manual_order_looks_each_place_up_once() {
        struct Counted<'a> {
            task: Task,
            reads: &'a std::cell::Cell<usize>,
        }
        impl std::borrow::Borrow<Task> for Counted<'_> {
            fn borrow(&self) -> &Task {
                self.reads.set(self.reads.get() + 1);
                &self.task
            }
        }

        const LEN: usize = 300;
        let order: Vec<String> = (0..LEN).map(|at| format!("t{at}")).collect();
        let reads = std::cell::Cell::new(0);
        // 7 shares no factor with 300, so this visits every id once, well out of order.
        let mut tasks: Vec<Counted> = (0..LEN)
            .map(|at| Counted {
                task: task(&format!("t{}", at * 7 % LEN)),
                reads: &reads,
            })
            .collect();
        sort_by_setting(&mut tasks, Some("manual"), Some(&order));

        let sorted: Vec<&str> = tasks.iter().map(|held| held.task.id.as_str()).collect();
        assert_eq!(sorted, order);
        assert!(
            reads.get() <= LEN * 2,
            "{} reads for {LEN} tasks",
            reads.get()
        );
    }

    /// ADEV-1567: an id saved twice keeps its first place, and tasks the order does not name stay
    /// newest first after it.
    #[test]
    fn adev1567_an_id_saved_twice_keeps_its_first_place() {
        let order = ["b", "a", "c", "b"].map(String::from);
        let mut old = task("old");
        old.created_at = Some(at("2026-01-01T12:00:00Z"));
        let mut recent = task("recent");
        recent.created_at = Some(at("2026-09-07T12:00:00Z"));
        let mut tasks = vec![old, task("c"), task("a"), recent, task("b")];
        sort_by_setting(&mut tasks, Some("manual"), Some(&order));
        assert_eq!(ids(&tasks), vec!["b", "a", "c", "recent", "old"]);
    }

    /// "Recently completed" sorted as auto on this crate while web and iOS lead with what was
    /// finished last (task c6e87fb8); found by `tests/filters_contract.rs`.
    #[test]
    fn recently_completed_leads_with_the_latest_completion_task_c6e87fb8() {
        let mut open_high = task("open-high");
        open_high.priority = Priority::High;
        let mut early = task("early");
        early.completed = true;
        early.completed_at = Some(at("2026-09-01T12:00:00Z"));
        let mut late = task("late");
        late.completed = true;
        late.completed_at = Some(at("2026-09-06T12:00:00Z"));
        let mut legacy = task("legacy");
        legacy.completed = true;
        legacy.updated_at = Some(at("2026-09-03T12:00:00Z"));
        let mut unstamped = task("unstamped");
        unstamped.completed = true;

        let mut tasks = vec![task("open-none"), unstamped, early, open_high, legacy, late];
        sort_by_setting(&mut tasks, Some("completedAt"), None);
        assert_eq!(
            ids(&tasks),
            vec![
                "late",
                "legacy",
                "early",
                "unstamped",
                "open-high",
                "open-none"
            ]
        );
    }

    #[test]
    fn manual_with_nothing_arranged_yet_is_newest_first() {
        let mut old = task("old");
        old.created_at = Some(at("2026-01-01T12:00:00Z"));
        let mut recent = task("recent");
        recent.created_at = Some(at("2026-09-07T12:00:00Z"));
        let mut tasks = vec![old, recent];
        sort_by_setting(&mut tasks, Some("manual"), None);
        assert_eq!(ids(&tasks), vec!["recent", "old"]);
    }

    fn estimated(id: &str, label: &str, key: &[i64]) -> Task {
        let mut task = task(id);
        task.estimate = Some(crate::model::task::EstimateSummary {
            label: label.into(),
            sort_key: key.to_vec(),
        });
        task
    }

    /// ADEV-273: the `policy` sort compares the stored key — lexicographically, smaller first —
    /// and never evaluates; a task with no key goes after every task with one, in auto's order.
    #[test]
    fn policy_compares_the_stored_key_and_leaves_unlabelled_tasks_last_adev_273() {
        let mut urgent = task("unlabelled-urgent");
        urgent.priority = Priority::High;
        let mut tasks = vec![
            task("unlabelled-plain"),
            estimated("review", "needs-review", &[2, 0]),
            urgent,
            estimated("later", "do-now", &[0, 1, 5]),
            estimated("first", "do-now", &[0, 0, 9]),
        ];
        sort_by_setting(&mut tasks, Some("policy"), None);
        assert_eq!(
            ids(&tasks),
            vec![
                "first",
                "later",
                "review",
                "unlabelled-urgent",
                "unlabelled-plain"
            ]
        );
    }

    /// Equal keys tie through the display order, and a finished task still sinks.
    #[test]
    fn policy_breaks_ties_by_display_order_and_sinks_finished_tasks_adev_273() {
        let mut soon = estimated("soon", "do-now", &[0]);
        soon.due_date_time = Some(at("2026-09-08T12:00:00Z"));
        let mut later = estimated("later", "do-now", &[0]);
        later.due_date_time = Some(at("2026-09-30T12:00:00Z"));
        let mut done = estimated("done", "do-now", &[0, 0]);
        done.completed = true;
        let mut tasks = vec![later, done, soon];
        sort_by_setting(&mut tasks, Some("policy"), None);
        assert_eq!(ids(&tasks), vec!["soon", "later", "done"]);
    }

    /// A sort order from a newer build falls back to auto rather than leaving the list in whatever
    /// order the database happened to return.
    #[test]
    fn an_unknown_sort_order_falls_back_to_auto() {
        let mut high = task("high");
        high.priority = Priority::High;
        let mut tasks = vec![task("none"), high];
        sort_by_setting(&mut tasks, Some("somethingLater"), None);
        assert_eq!(ids(&tasks), vec!["high", "none"]);
    }

    // ── Overdue and today ────────────────────────────────────────────────────────────────────

    /// An all-day task is late once the reader's day has moved past its day. Comparing instants
    /// would make it overdue at noon UTC, which is breakfast in California.
    #[test]
    fn an_all_day_task_is_overdue_by_the_readers_calendar() {
        let california = Offset::from_seconds(-7 * 3600).expect("an offset");
        let mut task = task("t1");
        task.is_all_day = true;
        task.due_date_time = Some(date::all_day_instant(
            Date::new(2026, 9, 7).expect("a real day"),
        ));

        // 08:00 on the 7th in California: due today, not overdue, even though the anchor instant
        // (noon UTC) has already passed.
        let breakfast = at("2026-09-07T15:00:00Z");
        assert!(!is_overdue(&task, breakfast, california));
        assert!(is_due_today(&task, breakfast, california));

        // The next morning, it is overdue.
        assert!(is_overdue(&task, at("2026-09-08T15:00:00Z"), california));
    }
}
