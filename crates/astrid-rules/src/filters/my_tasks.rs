//! My Tasks: what one person is actually holding, wherever it lives.
//!
//! Follows iOS's My Tasks (`TaskListView`, inline) and the `MyTasksPreferences` model; first
//! ported from the Mac's `MacMyTasks.swift`. Not a list and not one of the virtual lists either: a virtual list is a saved set of
//! filters that belongs to the account's list collection, and this is the view the app opens on.
//!
//! ## Why the preferences are shaped differently from a list's
//!
//! A list stores one priority as a string; My Tasks stores a *set* of them, because its filter
//! sheet offers checkboxes. Empty means "all" — and empty is the default, so reading it as "match
//! nothing" blanks the view for everybody who has never opened the sheet. That mistake is why the
//! Mac's port says so in a comment, and it is repeated here.
//!
//! ## Scope is not a filter
//!
//! "Assigned to me" is what My Tasks *is*, not something the sheet can change — iOS's rule
//! (`docs/CONTRACTS.md` D25, resolved toward iOS 2026-10-03). The Mac and this crate used to add
//! unassigned tasks; iOS never did. For the same reason `filter_assignee` is carried for the
//! round trip but never narrows anything: iOS does not read it.

use jiff::tz::Offset;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::model::Task;

/// The id the shell asks for these rows under.
///
/// Not a real list id and deliberately shaped so it cannot collide with one: nothing on the server
/// is named this, so a stale reference resolves to nothing rather than to somebody's list.
pub const VIRTUAL_ID: &str = "virtual:my-tasks";

/// What My Tasks is filtered and sorted by, for this account, on every device.
///
/// Held by the account rather than the machine, which is the whole reason this exists as its own
/// endpoint: filters set on a laptop are the filters on the desktop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    /// Empty means every priority — see the module note.
    #[serde(default)]
    pub filter_priority: Vec<i64>,
    /// Carried so a write keeps what another client stored; never applied — iOS's My Tasks does
    /// not read it, and its scope already is "assigned to me" (D25).
    #[serde(default)]
    pub filter_assignee: Vec<String>,
    #[serde(default = "all")]
    pub filter_due_date: String,
    #[serde(default = "default_completion")]
    pub filter_completion: String,
    #[serde(default = "auto")]
    pub sort_by: String,
    #[serde(default)]
    pub manual_sort_order: Vec<String>,
    /// The filters My Tasks gained when it took a list's sheet (ADEV-1556), each holding what the
    /// list's field of that name does. `None` is "not said", and is left out of a write: an app
    /// that does not know one of these then keeps what another device chose
    /// ([`Preferences::keeping`]). Turned off, it holds the field's own off value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_assigned_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_hidden_statuses: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_repeating: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_in_lists: Option<String>,
    /// What others gave the reader and the date filter must not hide (ADEV-1731): `none`, `recent`
    /// or `all` ([`super::include_assigned`]). Kept, and left out of a write, as the four above are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_assigned: Option<String>,
}

impl Preferences {
    /// These, with anything they do not say taken from `saved`.
    pub fn keeping(mut self, saved: &Preferences) -> Self {
        for (field, held) in [
            (&mut self.filter_assigned_by, &saved.filter_assigned_by),
            (
                &mut self.filter_hidden_statuses,
                &saved.filter_hidden_statuses,
            ),
            (&mut self.filter_repeating, &saved.filter_repeating),
            (&mut self.filter_in_lists, &saved.filter_in_lists),
            (&mut self.include_assigned, &saved.include_assigned),
        ] {
            if field.is_none() {
                field.clone_from(held);
            }
        }
        self
    }
}

fn all() -> String {
    "all".into()
}

fn default_completion() -> String {
    "default".into()
}

fn auto() -> String {
    "auto".into()
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            filter_priority: Vec::new(),
            filter_assignee: Vec::new(),
            filter_due_date: all(),
            filter_completion: default_completion(),
            sort_by: auto(),
            manual_sort_order: Vec::new(),
            filter_assigned_by: None,
            filter_hidden_statuses: None,
            filter_repeating: None,
            filter_in_lists: None,
            include_assigned: None,
        }
    }
}

/// My Tasks, with this account's saved filters applied.
///
/// The preferences are passed in rather than read from anywhere, for the same reason the list
/// filters take the current user id: every rule here is then a test rather than a screen somebody
/// has to set up.
pub fn filter<'a>(
    tasks: &'a [Task],
    current_user_id: Option<&str>,
    preferences: &Preferences,
    now: Timestamp,
    offset: Offset,
) -> Vec<&'a Task> {
    let shape = shape(preferences);
    super::filter_refs(tasks, &shape, current_user_id, now, offset)
        .into_iter()
        .filter(|task| in_account_scope(task, current_user_id, preferences))
        .collect()
}

/// My Tasks as a list shape.
///
/// The list's own filter fields, filled in from the preferences, so completion and due-date mean
/// exactly what they mean everywhere else — including the recently-completed window and the
/// undated-task rule in `docs/CONTRACTS.md` D7. Two implementations of "due this week" is two
/// answers to the same question.
///
/// The sort fields are here too, because My Tasks is sorted and arranged like any list and the
/// row pipeline reads the setting off the shape. It was synthesised twice before this was one
/// function — once for filtering, once for sorting — and the two copies did not carry the same
/// fields (task `c2109ff8`). Nothing that filters reads `is_virtual` or the sort fields, and
/// nothing that sorts reads the filters, so one shape serving both changes no answer.
pub fn shape(preferences: &Preferences) -> crate::model::TaskList {
    let mut shape = crate::model::TaskList::new(VIRTUAL_ID, "");
    shape.is_virtual = Some(true);
    shape.filter_completion = Some(preferences.filter_completion.clone());
    shape.filter_due_date = Some(preferences.filter_due_date.clone());
    shape.sort_by = Some(preferences.sort_by.clone());
    shape.manual_sort_order = Some(preferences.manual_sort_order.clone());
    shape
        .filter_assigned_by
        .clone_from(&preferences.filter_assigned_by);
    shape
        .filter_hidden_statuses
        .clone_from(&preferences.filter_hidden_statuses);
    shape
        .filter_repeating
        .clone_from(&preferences.filter_repeating);
    shape
        .filter_in_lists
        .clone_from(&preferences.filter_in_lists);
    shape
        .include_assigned
        .clone_from(&preferences.include_assigned);
    shape
}

/// The half of My Tasks that is not a list filter: assigned to the reader (D25), and the priority
/// picker, which is a list of priorities rather than the single value a list's filter holds.
pub fn in_account_scope(
    task: &Task,
    current_user_id: Option<&str>,
    preferences: &Preferences,
) -> bool {
    in_scope(task, current_user_id)
        && (preferences.filter_priority.is_empty()
            || preferences
                .filter_priority
                .contains(&task.priority.as_i64()))
}

/// Assigned to the reader — iOS's `task.assigneeId == currentUserId`.
///
/// Signed out, nothing is: iOS shows an empty My Tasks rather than everybody's tasks. The nested
/// `assignee` stands in for a missing `assigneeId`, since some payloads carry only the relation.
fn in_scope(task: &Task, current_user_id: Option<&str>) -> bool {
    let Some(reader) = current_user_id else {
        return false;
    };
    task.assignee_id
        .as_deref()
        .or(task.assignee.as_ref().map(|user| user.id.as_str()))
        == Some(reader)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{date, Priority};

    fn now() -> Timestamp {
        date::parse("2026-09-07T12:00:00Z").expect("an instant")
    }

    fn utc() -> Offset {
        Offset::UTC
    }

    fn task(id: &str, assignee: Option<&str>) -> Task {
        let mut task = Task::new(id, id);
        task.assignee_id = assignee.map(str::to_string);
        task
    }

    /// ADEV-1556: Assigned by, Board state, Repeating and List membership narrow My Tasks as they
    /// narrow a list.
    #[test]
    fn adev_1556_my_tasks_applies_a_lists_other_filters() {
        let read =
            |json: serde_json::Value| -> Task { serde_json::from_value(json).expect("a task") };
        let tasks = vec![
            read(serde_json::json!({
                "id": "plain", "title": "plain", "assigneeId": "u1", "creatorId": "u1",
            })),
            read(serde_json::json!({
                "id": "other", "title": "other", "assigneeId": "u1", "creatorId": "u2",
                "repeating": "daily", "statusRole": "waiting", "listIds": ["l1"],
            })),
        ];
        let kept = |json: serde_json::Value| -> Vec<String> {
            let preferences: Preferences = serde_json::from_value(json).expect("preferences");
            filter(&tasks, Some("u1"), &preferences, now(), utc())
                .iter()
                .map(|task| task.id.clone())
                .collect()
        };
        assert_eq!(kept(serde_json::json!({})), ["plain", "other"]);
        for (chosen, expected) in [
            (serde_json::json!({ "filterRepeating": "daily" }), "other"),
            (
                serde_json::json!({ "filterRepeating": "not_repeating" }),
                "plain",
            ),
            (
                serde_json::json!({ "filterHiddenStatuses": "waiting" }),
                "plain",
            ),
            (
                serde_json::json!({ "filterInLists": "not_in_list" }),
                "plain",
            ),
            (serde_json::json!({ "filterInLists": "list:l1" }), "other"),
            (
                serde_json::json!({ "filterAssignedBy": "not_current_user" }),
                "other",
            ),
        ] {
            assert_eq!(kept(chosen.clone()), [expected], "{chosen}");
        }
    }

    /// ADEV-1556: an app that does not know a filter leaves it out of what it writes, and what
    /// another device chose stays; one that is turned off is said, so it does not come back.
    #[test]
    fn adev_1556_a_filter_left_unsaid_is_kept_and_not_written() {
        let read = |json: serde_json::Value| -> Preferences {
            serde_json::from_value(json).expect("preferences")
        };
        let saved =
            read(serde_json::json!({ "filterRepeating": "daily", "filterInLists": "in_list" }));
        let older = read(serde_json::json!({ "filterDueDate": "today", "filterRepeating": "all" }));
        let written = serde_json::to_value(&older).expect("json");
        assert!(written.get("filterInLists").is_none(), "{written}");

        let kept = older.keeping(&saved);
        assert_eq!(kept.filter_in_lists.as_deref(), Some("in_list"));
        assert_eq!(kept.filter_repeating.as_deref(), Some("all"));
        assert_eq!(kept.filter_due_date, "today");
    }

    /// ADEV-1731: an app that does not know the setting cannot turn it off, and one that turns it
    /// off says so.
    #[test]
    fn adev_1731_include_assigned_is_kept_when_unsaid() {
        let read = |json: serde_json::Value| -> Preferences {
            serde_json::from_value(json).expect("preferences")
        };
        let saved = read(serde_json::json!({ "includeAssigned": "recent" }));
        let older = read(serde_json::json!({ "filterDueDate": "today" }));
        let written = serde_json::to_value(&older).expect("json");
        assert!(written.get("includeAssigned").is_none(), "{written}");
        let kept = older.keeping(&saved);
        assert_eq!(kept.include_assigned.as_deref(), Some("recent"));

        let off = read(serde_json::json!({ "includeAssigned": "none" }));
        let kept = off.keeping(&saved);
        assert_eq!(kept.include_assigned.as_deref(), Some("none"));
    }

    /// D25, resolved toward iOS (`TaskListView`'s inline My Tasks: `assigneeId == currentUserId`):
    /// only what is assigned to the reader. Unassigned tasks — even ones the reader made — are not
    /// held by anybody, so they are not in My Tasks.
    #[test]
    fn d25_my_tasks_is_assigned_to_the_reader_only() {
        let mut made_by_me = task("made-by-me", None);
        made_by_me.creator_id = Some("u1".into());
        let tasks = vec![
            task("mine", Some("u1")),
            task("nobodys", None),
            made_by_me,
            task("theirs", Some("u2")),
        ];

        let held = filter(&tasks, Some("u1"), &Preferences::default(), now(), utc());

        let ids: Vec<&str> = held.iter().map(|task| task.id.as_str()).collect();
        assert_eq!(ids, vec!["mine"]);
        assert!(
            filter(&tasks, None, &Preferences::default(), now(), utc()).is_empty(),
            "signed out, nothing is assigned to the reader"
        );
    }

    /// D25: iOS's My Tasks never reads `filterAssignee` — the scope already is "assigned to me" —
    /// so a value left in the preferences by another client narrows nothing.
    #[test]
    fn d25_my_tasks_ignores_filter_assignee() {
        let tasks = vec![task("mine", Some("u1"))];
        let preferences = Preferences {
            filter_assignee: vec!["u2".into()],
            ..Default::default()
        };

        let held = filter(&tasks, Some("u1"), &preferences, now(), utc());

        assert_eq!(held.len(), 1);
    }

    /// The mistake the Mac's port calls out: empty is the default, so reading it as "match
    /// nothing" blanks the view for everybody who has never opened the filter sheet.
    #[test]
    fn no_priorities_chosen_means_every_priority() {
        let mut high = task("high", Some("u1"));
        high.priority = Priority::from_i64(1);
        let mut low = task("low", Some("u1"));
        low.priority = Priority::from_i64(3);
        let tasks = vec![high, low];

        let held = filter(&tasks, Some("u1"), &Preferences::default(), now(), utc());

        assert_eq!(held.len(), 2);
    }

    #[test]
    fn a_chosen_priority_keeps_only_that_one() {
        let mut high = task("high", Some("u1"));
        high.priority = Priority::from_i64(1);
        let mut low = task("low", Some("u1"));
        low.priority = Priority::from_i64(3);
        let tasks = vec![high, low];

        let preferences = Preferences {
            filter_priority: vec![1],
            ..Default::default()
        };
        let held = filter(&tasks, Some("u1"), &preferences, now(), utc());

        assert_eq!(held.len(), 1);
        assert_eq!(held[0].id, "high");
    }

    /// Completion goes through the shared rule, so "default" here means what it means in a list —
    /// including the recently-completed window.
    #[test]
    fn a_completed_task_is_hidden_by_default() {
        let mut done = task("done", Some("u1"));
        done.completed = true;
        done.completed_at = date::parse("2026-01-01T12:00:00Z");
        let tasks = vec![done, task("open", Some("u1"))];

        let held = filter(&tasks, Some("u1"), &Preferences::default(), now(), utc());

        assert_eq!(held.len(), 1);
        assert_eq!(held[0].id, "open");
    }

    #[test]
    fn asking_for_completed_tasks_shows_them() {
        let mut done = task("done", Some("u1"));
        done.completed = true;
        done.completed_at = date::parse("2026-01-01T12:00:00Z");
        let tasks = vec![done];

        let preferences = Preferences {
            filter_completion: "all".into(),
            ..Default::default()
        };
        let held = filter(&tasks, Some("u1"), &preferences, now(), utc());

        assert_eq!(held.len(), 1);
    }

    /// The server sends a blob it has been storing for years. A field this build has never heard
    /// of, or one that is simply missing, must not stop the view drawing.
    #[test]
    fn preferences_the_server_sends_with_fields_missing_still_read() {
        let read: Preferences =
            serde_json::from_str(r#"{ "sortBy": "when", "unknownField": 7 }"#).expect("reads");

        assert_eq!(read.sort_by, "when");
        assert_eq!(read.filter_due_date, "all");
        assert_eq!(read.filter_completion, "default");
        assert!(read.filter_priority.is_empty());
    }
}
