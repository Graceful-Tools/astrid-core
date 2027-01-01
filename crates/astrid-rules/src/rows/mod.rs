//! What a task row shows — decided here, drawn by the shell.
//!
//! Ports `TaskLeadingControl.swift`, `DueDateLabel.swift`, `TaskDisplayMode.swift` and the row
//! assembly the Apple views do, from `astrid-ios/Astrid App/Core/Layout/` and `Models/`.
//!
//! Rule 8 of README.md says the shell decides nothing. A row is where that rule gets
//! tested, because a row is *mostly* presentation — and the parts of it that are not are precisely
//! the parts that went wrong three times on Apple: whether the leading control is a checkbox or a
//! face, whether tapping it completes the task or opens a picker, and which day a date is.
//!
//! ## No user-facing strings
//!
//! Nothing here returns English. A due date comes back as [`DueLabel::Today`] or
//! [`DueLabel::On`], and the shell resolves it against its `.resw` resources. That is rule 10, and
//! it is also what stops the date arithmetic being retyped in XAML — which is how two platforms
//! come to disagree about which day a task is due.

pub mod agent;
pub mod assemble;
pub mod assignee;
pub mod callout;
/// A transcript is markdown all the way down, so it leaves the browser build with the renderer.
#[cfg(feature = "markdown")]
pub mod chat;
pub mod comment;
pub mod credential;
pub mod detail;
pub mod due_picks;
pub mod filter_picks;
pub mod filtered_line;
pub mod github_app;
pub mod identifier;
pub mod json;
pub mod list_default_picks;
pub mod list_picks;
pub mod list_settings;
pub mod nesting;
pub mod recently_completed_picks;
pub mod reminder_picks;
pub mod repeat;
pub mod sidebar;
pub mod triage;
pub mod view_options;

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::Offset;
use jiff::Timestamp;

use crate::filters;
use crate::model::{date, Priority, Project, Task, TaskList, User};

/// Where a leading control is being drawn.
///
/// A surface is something the call site knows and the mode never can. Asking only "which mode is
/// this?" is what handed list-row behaviour to board cards, where the click that reads as "pick
/// this one" finished the task instead, with no way back but hunting it down in the Done column
/// (tasks 9be8cb1b, f9d7ed42).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Surface {
    BoardCard,
    #[default]
    ListRow,
    Detail,
}

impl Surface {
    /// Which surface a row request is drawing.
    ///
    /// Unrecognised means a list row, the commonest surface — and the one whose behaviour is
    /// least surprising if a newer shell asks for something this build has not heard of.
    ///
    /// Here rather than on the App door's `Command`, where it was, because the stateless door
    /// takes the same word and a second copy of this match is a second answer to it
    /// (task `c2109ff8`).
    pub fn from_wire(named: Option<&str>) -> Surface {
        match named {
            Some("boardCard") => Surface::BoardCard,
            Some("detail") => Surface::Detail,
            _ => Surface::ListRow,
        }
    }
}

/// What the control at the leading edge of a task shows (task 42013da7).
///
/// It answers "whose task is this?". It had two answers — someone else's photo, or a checkbox —
/// and unassigned was folded in with "mine", so a task nobody owns looked exactly like a task you
/// own. Nobody-assigned is its own state and gets its own mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeadingControl {
    /// Yours: the checkbox, which is also how you complete it.
    Checkbox,
    /// Someone else's — or, in project mode, yours: their photo, in a priority-coloured square.
    Avatar(String),
    /// Nobody's yet.
    Unassigned,
    /// A task in a public list the reader cannot edit (task f6bc59e8): the web draws its copy
    /// control where the checkbox would be, because copying it is the one thing that can be
    /// done with it.
    Copy,
}

/// What clicking the leading control does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadingAction {
    Complete,
    OpenPicker,
    /// Copy the task to the reader's own tasks.
    Copy,
}

/// Whether a task is one the reader can only copy (task f6bc59e8).
///
/// The web shows its copy control on any task in a PUBLIC list (`lib/public-list-utils.ts`);
/// here it is a task in a public list the signed-in user may not edit by the ported rule
/// ([`crate::permissions::can_edit_task`]) — a passer-by on a public list, or, on a
/// collaborative one, a task somebody else wrote. The owner, the admins and the members keep
/// their checkboxes (CONTRACTS.md D15).
///
/// `projects` is where a project's people are found (ADEV-1507): they hold no seat on its lists, and
/// one who may edit the task completes it rather than copying it.
pub fn copy_only(
    task: &Task,
    lists: &[TaskList],
    projects: &[Project],
    current_user_id: Option<&str>,
) -> bool {
    let me = current_user_id.unwrap_or("");
    task.effective_list_ids()
        .iter()
        .filter_map(|id| lists.iter().find(|list| &list.id == id))
        .any(|list| {
            list.privacy == Some(crate::model::Privacy::Public)
                && !crate::permissions::can_edit_task(
                    me,
                    task.effective_creator_id(),
                    &crate::permissions::access_in(list, projects),
                )
        })
}

impl LeadingControl {
    /// Which control to draw.
    ///
    /// Your own task is the checkbox, because the checkbox is how you complete it; someone
    /// else's shows their photo. The Project task layout, which showed your own photo too, was
    /// removed from every client (ADEV-72), so there is one answer.
    pub fn for_task(assignee_id: Option<&str>, current_user_id: Option<&str>) -> LeadingControl {
        let Some(assignee) = assignee_id.filter(|id| !id.is_empty()) else {
            return LeadingControl::Unassigned;
        };
        if current_user_id == Some(assignee) {
            return LeadingControl::Checkbox;
        }
        LeadingControl::Avatar(assignee.to_string())
    }

    /// Which control a row draws, given whether the task is completed (ADEV-147).
    ///
    /// **A completed task is the checked checkbox, whoever holds it.** The mark has to be able to
    /// read as checked, and neither the unassigned mark nor someone else's photo can — so a
    /// finished task assigned to somebody else looked unfinished on every client (Jon,
    /// 2026-11-20: a checkmark "even when assignment is to another user"). Until then only
    /// completed + unassigned fell back to the checkbox.
    ///
    /// Only the MARK changes. Someone else's task still opens the picker on a tap rather than
    /// reopening it: [`TaskRow::build`] decides the action from the assignee, not from this mark.
    /// `contracts/fixtures/leading-control.json` is astrid-web's `taskLeadingControlKind` run over
    /// the same table.
    ///
    /// **On a board card your own OPEN task is your photo** (ADEV-457; Jon, iOS ADEV-455), the
    /// same mark as anyone else's, so a card never mixes your checkbox with other people's faces.
    /// A completed task stays the checked box, and list rows and detail are unchanged. The tap is
    /// unchanged too: [`LeadingControl::action`] sends a board card to the picker either way.
    pub fn for_row(
        assignee_id: Option<&str>,
        current_user_id: Option<&str>,
        completed: bool,
        surface: Surface,
    ) -> LeadingControl {
        if completed {
            return LeadingControl::Checkbox;
        }
        let control = LeadingControl::for_task(assignee_id, current_user_id);
        if surface == Surface::BoardCard && control == LeadingControl::Checkbox {
            if let Some(me) = current_user_id {
                return LeadingControl::Avatar(me.to_string());
            }
        }
        control
    }

    /// Whether completing the task should ask first (ADEV-201) — astrid-web's
    /// `completionNeedsConfirmation`. Reopening never asks; an unknown reader asks (nothing shows
    /// the task is theirs); otherwise it asks unless the task is the reader's own, so an
    /// unassigned task asks too.
    pub fn completion_needs_confirmation(
        assignee_id: Option<&str>,
        current_user_id: Option<&str>,
        completed: bool,
    ) -> bool {
        if completed {
            return false;
        }
        let Some(reader) = current_user_id.filter(|id| !id.is_empty()) else {
            return true;
        };
        assignee_id != Some(reader)
    }

    /// Complete the task, or open the picker?
    ///
    /// iOS's `TaskLeadingControl.action(surface:kind:currentUserId:)`, which this
    /// follows exactly (task `aa72f990`; Jon, 2026-10-03: on disagreement follow iOS).
    ///
    /// **Someone else's task opens the picker on every surface** (AITD-375), checked before the
    /// surface is looked at. This used to be a list-row-only exception and iOS calls it a
    /// trapdoor: one stray tap finishes another person's work, with nothing on the row to say it
    /// did. A reader who is not signed in counts as someone else's, which is the safe direction.
    ///
    /// A **board card** always opens the picker: a board is where a task has a
    /// status, so the control is how you set it, and completing outright from a card is the
    /// trapdoor described on [`Surface`].
    ///
    /// A **list row and detail are one case**: complete only when the control actually **is** a
    /// checkbox (AITD-382). Detail always applied
    /// the second condition (task 729a190e); the list row did not, so a row nobody owned completed
    /// on click instead of first asking whose it is.
    pub fn action(&self, surface: Surface, current_user_id: Option<&str>) -> LeadingAction {
        // Copy is copy on every surface: a row, a card and the detail all say the same thing
        // about a task that can only be copied.
        if *self == LeadingControl::Copy {
            return LeadingAction::Copy;
        }
        // Before the surface, deliberately (AITD-375).
        if let LeadingControl::Avatar(assignee) = self {
            if current_user_id != Some(assignee.as_str()) {
                return LeadingAction::OpenPicker;
            }
        }
        match surface {
            Surface::BoardCard => LeadingAction::OpenPicker,
            Surface::ListRow | Surface::Detail => {
                if *self == LeadingControl::Checkbox {
                    LeadingAction::Complete
                } else {
                    LeadingAction::OpenPicker
                }
            }
        }
    }

    /// Whether the picker this control opens offers the BOARD STATE as well as who and priority.
    ///
    /// iOS's `pickerShowsProjectState`. A door rather than a Swift copy, for the reason the field
    /// order is written down once: compact detail has no room for a state row, a board card is
    /// where a column means something, and someone else's task is being *triaged* rather than
    /// worked, which is when its column matters most.
    pub fn picker_shows_project_state(surface: Surface, is_someone_elses: bool) -> bool {
        surface == Surface::BoardCard || is_someone_elses
    }

    /// Whether a task belongs to somebody other than the reader.
    ///
    /// iOS's `isSomeoneElsesTask`. **Unassigned is not someone else's** — it is nobody's, and the
    /// two are different states with different marks (task f1a8ff9f). Nobody signed in, however,
    /// *is* someone else's: there is no reader to own it.
    pub fn is_someone_elses_task(assignee_id: Option<&str>, current_user_id: Option<&str>) -> bool {
        match assignee_id.filter(|id| !id.is_empty()) {
            None => false,
            Some(assignee) => current_user_id != Some(assignee),
        }
    }
}

/// What a due-date control says, without saying it in any language.
///
/// The shell turns this into words from its resources. Splitting it here is what keeps the
/// timezone arithmetic in one place: iOS kept it as a private `formatDate` inside a date picker,
/// and porting that control to the Mac would have meant retyping seventy lines of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DueLabel {
    None,
    Yesterday,
    Today,
    Tomorrow,
    /// Far enough out to need naming. The shell formats the date — with its weekday, because when
    /// scheduling, what you want to know about "12 August" is whether it is a Wednesday or a
    /// Saturday, and nothing else on the row says so.
    On {
        day: Date,
        /// The time of day, for a timed task. `None` for an all-day one.
        time: Option<Time>,
    },
}

impl DueLabel {
    /// What to show for this due date, as the reader sees it.
    pub fn for_due(
        due: Option<Timestamp>,
        is_all_day: bool,
        now: Timestamp,
        offset: Offset,
    ) -> DueLabel {
        let Some(due) = due else {
            return DueLabel::None;
        };
        match day_offset(due, is_all_day, now, offset) {
            0 => DueLabel::Today,
            1 => DueLabel::Tomorrow,
            -1 => DueLabel::Yesterday,
            _ => {
                if is_all_day {
                    DueLabel::On {
                        day: date::all_day_date(due),
                        time: None,
                    }
                } else {
                    let local = offset.to_datetime(due);
                    DueLabel::On {
                        day: local.date(),
                        time: Some(local.time()),
                    }
                }
            }
        }
    }
}

/// Whole days from the reader's today to this due date.
///
/// Not private: a quick-pick row needs it to decide which option carries the tick, and comparing
/// dates by hand there is how the tick lands on the wrong row for anybody west of UTC.
///
/// An all-day date is compared as a calendar date — its UTC day against the reader's local day —
/// and a timed one as an instant in the reader's zone. See [`crate::model::date`] for why.
pub fn day_offset(due: Timestamp, is_all_day: bool, now: Timestamp, offset: Offset) -> i64 {
    let today = filters::local_day(now, offset);
    let due_day = if is_all_day {
        date::all_day_date(due)
    } else {
        filters::local_day(due, offset)
    };
    i64::from((due_day - today).get_days())
}

/// Everything one row of a list needs, resolved once.
///
/// Assembled here rather than in the shell so the same task cannot be depicted one way in a list,
/// another in a board card and a third in quick add — which is exactly what happened before
/// `TaskLeadingControl` existed.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskRow {
    pub id: String,
    pub title: String,
    /// `AST-142`, when the task has one. Present whenever the task has an id, because a row is also
    /// where "Copy task id" is offered — see `shows_identifier` for whether it is DRAWN.
    pub identifier: Option<String>,
    /// Whether this row draws its identifier: board cards do, list rows never (`rows::identifier`).
    /// Carried per row rather than asked per surface by the shell, so a list and a board cannot
    /// disagree about one task.
    pub shows_identifier: bool,
    /// Whether the row's menu offers "Copy task id". True whenever there is an id at all, including
    /// on rows that do not draw it.
    pub offers_copy_identifier: bool,
    pub completed: bool,
    /// The day a finished task was finished, where the reader is — `completedAt`, else
    /// `updatedAt` for a task finished before the stamp existed. `None` while it is open. The Done
    /// column's date pill (Jon, 2026-11-19); the shell owns how the day is written.
    pub completed_on: Option<jiff::civil::Date>,
    pub priority: Priority,
    pub due: DueLabel,
    /// For a timed task, its date and time where the reader is; `None` for an all-day one or none.
    /// iOS draws a timed row as "Oct 19 6:00 PM" even when it is today, which `due` cannot say
    /// (AATD-36).
    pub due_at: Option<DateTime>,
    pub is_overdue: bool,
    pub leading: LeadingControl,
    pub action: LeadingAction,
    /// Whether the picker [`LeadingAction::OpenPicker`] opens offers the BOARD STATE as well as
    /// who and priority — [`LeadingControl::picker_shows_project_state`], carried per row.
    ///
    /// Carried rather than asked, for the reason `shows_identifier` is: the rule reads the surface,
    /// the display mode and whose task it is, and a shell that worked out the third of those from
    /// the row it was handed would be deciding what the core already decided. Meaningless when
    /// `action` is not `openPicker`, and false there.
    pub picker_shows_project_state: bool,
    /// Whether completing this task should ask first —
    /// [`LeadingControl::completion_needs_confirmation`], carried so a client reads it rather than
    /// recomputing it (ADEV-201). False on a completed task, whose action is a reopen.
    pub completion_needs_confirmation: bool,
    /// How far to indent, from the subtask chain.
    pub depth: usize,
    /// True when this row still exists only on this device.
    pub is_pending: bool,
    pub is_private: bool,
    pub is_repeating: bool,
    pub has_description: bool,
    pub comment_count: usize,
    pub attachment_count: usize,
    pub subtask_count: usize,
    /// The lists to draw as chips, in the order they were given.
    pub list_chips: Vec<ListChip>,
    /// The assignee, when the row has one to draw.
    pub assignee: Option<User>,
    /// The board column this task sits in, when it has one.
    pub status_role: Option<String>,
    /// Closed as won't-do — iOS's "Won't do" title chip (AATD-36).
    pub is_canceled: bool,
    /// A GitHub-board task not yet all written there: `pending` or `failed` (iOS TaskSyncState).
    pub sync_mark: Option<&'static str>,
    /// The GitHub issue it is, `repo#N`, and its page (iOS's remote chip).
    pub remote_chip: Option<(String, Option<String>)>,
    /// Why the server put this card in front of a person, when it did (ADEV-513).
    pub attention: Option<crate::attention::Attention>,
    /// How long ago that was, as [`crate::attention::age_label`] says it against the answer's
    /// `now`; `None` without attention or a time (ADEV-675).
    pub attention_age: Option<String>,
    /// Who is working a Doing task, and how long (ADEV-677).
    pub working: Option<crate::working::WorkingLabel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListChip {
    pub id: String,
    pub name: String,
    pub color: String,
    /// A tag rather than a place — a label, milestone or iteration (`TaskList::is_tag_list`).
    /// Drawn as a tag, and never opened.
    pub is_label: bool,
    /// The symbol drawn before the name (AATD-36).
    pub glyph: ChipGlyph,
}

/// The symbol before a list chip's name — iOS's TaskRowView: a tag for a label, a globe for a
/// public list, two people for a list with other members, `#` for anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipGlyph {
    Tag,
    Globe,
    People,
    Hash,
}

impl ChipGlyph {
    pub fn for_list(list: &TaskList) -> ChipGlyph {
        if list.is_tag_list() {
            return ChipGlyph::Tag;
        }
        if list.privacy == Some(crate::model::Privacy::Public) {
            return ChipGlyph::Globe;
        }
        let members = list
            .list_members
            .as_ref()
            .map(Vec::len)
            .or_else(|| list.members.as_ref().map(Vec::len))
            .unwrap_or(0);
        if members > 1 {
            ChipGlyph::People
        } else {
            ChipGlyph::Hash
        }
    }

    /// The wire word.
    pub fn as_str(self) -> &'static str {
        match self {
            ChipGlyph::Tag => "tag",
            ChipGlyph::Globe => "globe",
            ChipGlyph::People => "people",
            ChipGlyph::Hash => "hash",
        }
    }
}

/// The lists a task row draws as chips, in the order the task names them.
///
/// `hidden_list_ids` are the lists the surrounding view already shows (the list being viewed, a
/// board's domain list and column), so repeating them on every row would say nothing (AWTD2-216;
/// iOS's `chipListsForTaskRow`).
pub fn list_chips(
    list_ids: &[String],
    lists: &[TaskList],
    hidden_list_ids: &[String],
) -> Vec<ListChip> {
    list_ids
        .iter()
        .filter(|id| !hidden_list_ids.contains(id))
        .filter_map(|id| lists.iter().find(|list| &list.id == id))
        // A board column is a state, not a place. Drawing it as a chip beside "Home" and
        // "Work" tells the reader a task is filed somewhere it is not. A label IS drawn —
        // that is the whole point of a label — marked so the shell draws it as a tag, and so
        // are a milestone and an iteration, which are tags too (AITD-506).
        .filter(|list| !list.is_status_list())
        .map(|list| ListChip {
            id: list.id.clone(),
            name: list.name.clone(),
            color: list.display_color().to_string(),
            is_label: list.is_tag_list(),
            glyph: ChipGlyph::for_list(list),
        })
        .collect()
}

/// What the row builder needs to resolve a task against.
pub struct RowContext<'a> {
    pub current_user_id: Option<&'a str>,
    pub surface: Surface,
    pub now: Timestamp,
    pub offset: Offset,
    /// Every list, for the chips. Only the ones a task is in are read.
    pub lists: &'a [TaskList],
    /// The projects those lists are in, for whether the reader may edit a task ([`copy_only`]).
    pub projects: &'a [Project],
    /// The lists the surrounding view already shows (the list being viewed; on a board its
    /// domain list and column), left off the chips (ADEV-621). Empty for a view that is not one
    /// list: My Tasks, Today, search, profile, triage.
    pub hidden_list_ids: &'a [String],
    /// Everyone known, for the assignee. A row whose assignee is not here draws an avatar with no
    /// name, which is correct — we have an id and nothing else yet.
    pub users: &'a [User],
    /// Subtask depths, from [`crate::filters::subtasks::depth_of`].
    pub depths: &'a std::collections::HashMap<String, usize>,
    /// How many children each task has, for the count badge.
    pub subtask_counts: &'a std::collections::HashMap<String, usize>,
}

impl TaskRow {
    pub fn build(task: &Task, context: &RowContext<'_>) -> TaskRow {
        let assignee_id = task
            .assignee_id
            .as_deref()
            .or(task.assignee.as_ref().map(|user| user.id.as_str()));
        // The mark has to be able to read as checked (ADEV-147): a completed task is the
        // checkbox whoever holds it.
        let mut leading = LeadingControl::for_row(
            assignee_id,
            context.current_user_id,
            task.completed,
            context.surface,
        );
        // A task in a public list the reader cannot edit is copied, not completed (task
        // f6bc59e8): the web swaps the checkbox for its copy control on such rows.
        if copy_only(
            task,
            context.lists,
            context.projects,
            context.current_user_id,
        ) {
            leading = LeadingControl::Copy;
        }
        // The action is decided from the ASSIGNEE, not from the mark: a completed task of someone
        // else's wears the checkbox now, and a tap on it must still open the picker rather than
        // reopen their work (AITD-375). `for_task` is the mark that rule was written against.
        let action = match &leading {
            LeadingControl::Checkbox
                if LeadingControl::is_someone_elses_task(assignee_id, context.current_user_id) =>
            {
                LeadingControl::for_task(assignee_id, context.current_user_id)
                    .action(context.surface, context.current_user_id)
            }
            _ => leading.action(context.surface, context.current_user_id),
        };
        // Answered here rather than left to the shell (task 3c0dfb73): the rule needs the surface,
        // which a row on the wire does not carry, so a client holding only
        // the row could not have worked it out — and the one client that tried would be deciding.
        let picker_shows_project_state = LeadingControl::picker_shows_project_state(
            context.surface,
            LeadingControl::is_someone_elses_task(assignee_id, context.current_user_id),
        );

        let list_chips = list_chips(
            &task.effective_list_ids(),
            context.lists,
            context.hidden_list_ids,
        );

        let has_identifier = task.identifier.as_deref().is_some_and(|id| !id.is_empty());
        let shows_identifier = identifier::shows_identifier(
            context.surface,
            has_identifier,
            detail::is_task_in_project(task, context.lists),
        );

        let attention = crate::attention::task_attention(task);

        TaskRow {
            id: task.id.clone(),
            title: task.title.clone(),
            identifier: task.identifier.clone(),
            shows_identifier,
            offers_copy_identifier: identifier::offers_copy_identifier(has_identifier),
            completed: task.completed,
            completed_on: task
                .completed
                .then(|| task.completed_at.or(task.updated_at))
                .flatten()
                .map(|at| filters::local_day(at, context.offset)),
            priority: task.priority,
            due: DueLabel::for_due(
                task.due_date_time,
                task.is_all_day,
                context.now,
                context.offset,
            ),
            due_at: task
                .due_date_time
                .filter(|_| !task.is_all_day)
                .map(|due| context.offset.to_datetime(due)),
            is_overdue: filters::is_overdue(task, context.now, context.offset),
            leading,
            action,
            picker_shows_project_state,
            completion_needs_confirmation: LeadingControl::completion_needs_confirmation(
                assignee_id,
                context.current_user_id,
                task.completed,
            ),
            depth: context.depths.get(&task.id).copied().unwrap_or(0),
            is_pending: crate::model::is_temp_id(&task.id),
            is_private: task.is_private,
            is_repeating: task.is_repeating(),
            has_description: !task.description_text().trim().is_empty(),
            comment_count: task.comments.as_ref().map(Vec::len).unwrap_or(0),
            attachment_count: task.all_secure_files().len(),
            subtask_count: context.subtask_counts.get(&task.id).copied().unwrap_or(0),
            list_chips,
            assignee: assignee_id.and_then(|id| {
                task.assignee
                    .clone()
                    .or_else(|| context.users.iter().find(|user| user.id == id).cloned())
            }),
            status_role: task.status_role.clone(),
            is_canceled: task.is_canceled(),
            sync_mark: match task.sync_state.as_deref() {
                Some("pending") => Some("pending"),
                Some("error") => Some("failed"),
                _ => None,
            },
            remote_chip: task
                .remote
                .as_ref()
                .and_then(|remote| remote.chip_label().map(|label| (label, remote.url.clone()))),
            attention_age: attention
                .as_ref()
                .and_then(|attention| attention.at)
                .map(|at| crate::attention::age_label(at, context.now)),
            attention,
            working: crate::working::task_working(task, context.now),
        }
    }

    /// Build every row for a list of tasks, in the order given.
    ///
    /// Generic over what the slice holds, so the row pipeline can hand over the references it
    /// already has rather than copying ten thousand tasks to build fifty rows.
    pub fn build_all<T: std::borrow::Borrow<Task>>(
        tasks: &[T],
        context: &RowContext<'_>,
    ) -> Vec<TaskRow> {
        tasks
            .iter()
            .map(|task| TaskRow::build(task.borrow(), context))
            .collect()
    }
}

/// Count each task's children, for the badge on a collapsed parent.
pub fn subtask_counts(tasks: &[Task]) -> std::collections::HashMap<String, usize> {
    let mut counts = std::collections::HashMap::new();
    for task in tasks {
        if let Some(parent) = &task.parent_task_id {
            *counts.entry(parent.clone()).or_insert(0) += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {

    /// Task 3c0dfb73: a row carries what the picker it opens has in it, so the shell that draws
    /// that picker does not work the rule out from a surface the row never mentions.
    #[test]
    fn task_3c0dfb73_a_row_says_whether_its_picker_shows_the_board_state() {
        let lists = Vec::new();
        let users = Vec::new();
        let depths = HashMap::new();
        let counts = HashMap::new();
        let mine: Task = serde_json::from_value(serde_json::json!({
            "id": "t1", "title": "Water roses", "assigneeId": "me"
        }))
        .expect("decodes");
        let theirs: Task = serde_json::from_value(serde_json::json!({
            "id": "t2", "title": "Plant tulips", "assigneeId": "them"
        }))
        .expect("decodes");

        // My own task on a list row completes outright, so there is no picker and nothing in it.
        let row = TaskRow::build(&mine, &context(&lists, &users, &depths, &counts));
        assert_eq!(row.action, LeadingAction::Complete);
        assert!(!row.picker_shows_project_state);

        // Someone else's is being triaged, which is exactly when its column matters.
        let row = TaskRow::build(&theirs, &context(&lists, &users, &depths, &counts));
        assert_eq!(row.action, LeadingAction::OpenPicker);
        assert!(row.picker_shows_project_state);

        // A board card opens the picker in both modes, and a board is where a column means
        // something — even for the reader's own task.
        let mut card = context(&lists, &users, &depths, &counts);
        card.surface = Surface::BoardCard;
        let row = TaskRow::build(&mine, &card);
        assert_eq!(row.action, LeadingAction::OpenPicker);
        assert!(row.picker_shows_project_state);

        // Unassigned is nobody's, not somebody else's (task f1a8ff9f): the list row still opens
        // the picker rather than completing, but without a state row to offer.
        let nobodys: Task =
            serde_json::from_value(serde_json::json!({ "id": "t3", "title": "Prune" }))
                .expect("decodes");
        let row = TaskRow::build(&nobodys, &context(&lists, &users, &depths, &counts));
        assert_eq!(row.action, LeadingAction::OpenPicker);
        assert!(!row.picker_shows_project_state);

        // And it reaches the shell: the field is on the wire, not just in the struct.
        assert_eq!(
            super::json::rows(std::slice::from_ref(&row))[0]["pickerShowsProjectState"],
            serde_json::json!(false)
        );
    }

    /// AATD-36: a row says what iOS's title chips draw — won't do, a GitHub sync mark, `repo#N`.
    #[test]
    fn aatd_36_a_row_carries_its_title_chips() {
        let lists = Vec::new();
        let users = Vec::new();
        let depths = HashMap::new();
        let counts = HashMap::new();
        let task: Task = serde_json::from_value(serde_json::json!({
            "id": "t1", "title": "Fix login", "completed": true, "closedReason": "canceled",
            "syncState": "error",
            "remote": { "kind": "issue", "url": "https://github.com/o/r/issues/7", "nodeId": "n", "repo": "o/r", "number": 7 }
        }))
        .expect("decodes");
        let row = TaskRow::build(&task, &context(&lists, &users, &depths, &counts));
        assert!(row.is_canceled);
        assert_eq!(row.sync_mark, Some("failed"));
        assert_eq!(
            row.remote_chip.as_ref().map(|chip| chip.0.as_str()),
            Some("o/r#7")
        );
    }

    /// A finished card says the day it was finished, where the reader is — `completedAt`, else
    /// `updatedAt` — for the date pill under a Done card's title (Jon, 2026-11-19). An open task
    /// has none.
    #[test]
    fn a_finished_row_carries_the_day_it_was_finished() {
        let lists = Vec::new();
        let users = Vec::new();
        let depths = HashMap::new();
        let counts = HashMap::new();
        let mut reader = context(&lists, &users, &depths, &counts);
        reader.offset = jiff::tz::offset(-8);
        let finished: Task = serde_json::from_value(serde_json::json!({
            "id": "t1", "title": "Ship it", "completed": true,
            "completedAt": "2026-11-19T03:00:00Z", "updatedAt": "2026-11-20T03:00:00Z"
        }))
        .expect("decodes");
        let row = TaskRow::build(&finished, &reader);
        // 03:00 UTC on the 19th is the evening of the 18th in UTC-8.
        assert_eq!(row.completed_on, Some(jiff::civil::date(2026, 11, 18)));
        assert_eq!(
            super::json::rows(std::slice::from_ref(&row))[0]["completedOn"],
            serde_json::json!("2026-11-18")
        );

        let legacy: Task = serde_json::from_value(serde_json::json!({
            "id": "t2", "title": "Old", "completed": true, "updatedAt": "2026-11-10T12:00:00Z"
        }))
        .expect("decodes");
        assert_eq!(
            TaskRow::build(&legacy, &reader).completed_on,
            Some(jiff::civil::date(2026, 11, 10))
        );

        let open: Task = serde_json::from_value(serde_json::json!({
            "id": "t3", "title": "Open", "completedAt": "2026-11-10T12:00:00Z"
        }))
        .expect("decodes");
        let row = TaskRow::build(&open, &reader);
        assert_eq!(row.completed_on, None);
        assert_eq!(
            super::json::rows(std::slice::from_ref(&row))[0]["completedOn"],
            serde_json::Value::Null
        );
    }

    use super::*;
    use std::collections::HashMap;

    fn at(instant: &str) -> Timestamp {
        date::parse(instant).expect("an instant")
    }

    fn utc() -> Offset {
        Offset::UTC
    }

    fn calendar_day(year: i16, month: i8, day: i8) -> Date {
        Date::new(year, month, day).expect("a real day")
    }

    fn context<'a>(
        lists: &'a [TaskList],
        users: &'a [User],
        depths: &'a HashMap<String, usize>,
        counts: &'a HashMap<String, usize>,
    ) -> RowContext<'a> {
        RowContext {
            current_user_id: Some("me"),
            surface: Surface::ListRow,
            now: at("2026-09-07T12:00:00Z"),
            offset: utc(),
            lists,
            projects: &[],
            hidden_list_ids: &[],
            users,
            depths,
            subtask_counts: counts,
        }
    }

    // ── The leading control ──────────────────────────────────────────────────────────────────

    /// Unassigned is its own state. Folding it in with "mine" made a task nobody owns look exactly
    /// like a task you own (task 42013da7).
    #[test]
    fn nobodys_task_looks_like_nobodys() {
        assert_eq!(
            LeadingControl::for_task(None, Some("me")),
            LeadingControl::Unassigned
        );
        assert_eq!(
            LeadingControl::for_task(Some(""), Some("me")),
            LeadingControl::Unassigned
        );
    }

    #[test]
    fn someone_elses_task_shows_their_face() {
        assert_eq!(
            LeadingControl::for_task(Some("them"), Some("me")),
            LeadingControl::Avatar("them".into())
        );
    }

    /// ADEV-72: the Project layout is gone, so your own task is always the checkbox.
    #[test]
    fn adev_72_your_own_task_is_always_a_checkbox() {
        assert_eq!(
            LeadingControl::for_task(Some("me"), Some("me")),
            LeadingControl::Checkbox
        );
    }

    /// A task in a public list the reader may not edit is copied, not completed (task f6bc59e8);
    /// the list's owner and its members, and anybody in a private list, keep the checkbox.
    #[test]
    fn a_task_in_a_public_list_the_reader_cannot_edit_is_copied_not_completed_task_f6bc59e8() {
        let public: TaskList = serde_json::from_value(serde_json::json!({
            "id": "pub", "name": "Recipes", "ownerId": "them", "privacy": "PUBLIC",
            "listMembers": [{ "userId": "friend", "role": "member" }],
        }))
        .expect("a list");
        let private: TaskList = serde_json::from_value(serde_json::json!({
            "id": "home", "name": "Home", "ownerId": "me", "privacy": "PRIVATE",
        }))
        .expect("a list");
        let lists = vec![public, private];
        let in_public: Task = serde_json::from_value(serde_json::json!({
            "id": "t1", "title": "Bake", "listIds": ["pub"],
        }))
        .expect("a task");
        let in_private: Task = serde_json::from_value(serde_json::json!({
            "id": "t2", "title": "Sweep", "listIds": ["home"],
        }))
        .expect("a task");

        assert!(
            copy_only(&in_public, &lists, &[], Some("me")),
            "a passer-by on a public list copies"
        );
        assert!(
            !copy_only(&in_public, &lists, &[], Some("them")),
            "its owner completes"
        );
        assert!(
            !copy_only(&in_public, &lists, &[], Some("friend")),
            "so does a member"
        );
        assert!(
            !copy_only(&in_private, &lists, &[], Some("me")),
            "a private list is not copied"
        );
        assert_eq!(
            LeadingControl::Copy.action(Surface::ListRow, Some("me")),
            LeadingAction::Copy
        );
        assert_eq!(
            LeadingControl::Copy.action(Surface::Detail, Some("me")),
            LeadingAction::Copy
        );
    }

    /// The trapdoor tasks 9be8cb1b and f9d7ed42 closed: on a board, the click that reads as "pick
    /// this one" must not finish the task.
    #[test]
    fn a_board_card_never_completes_from_its_leading_control() {
        assert_eq!(
            LeadingControl::Checkbox.action(Surface::BoardCard, Some("me")),
            LeadingAction::OpenPicker
        );
    }

    #[test]
    fn a_list_row_completes_its_own_checkbox() {
        assert_eq!(
            LeadingControl::Checkbox.action(Surface::ListRow, Some("me")),
            LeadingAction::Complete
        );
    }

    /// Someone else's task opens the picker on EVERY surface (AITD-375).
    ///
    /// This used to be the asymmetry "a list row completes whoever the task belongs to, and detail
    /// refuses unless the control really is a checkbox", written down so it could not be tidied
    /// up. iOS calls the list-row half a trapdoor: one stray tap finishes another person's task,
    /// and there is nothing on the row to say it did. Per Jon's rule of 2026-10-03 the clients
    /// follow iOS on disagreement, so the asymmetry is gone and the guard runs before the surface
    /// is even looked at.
    #[test]
    fn aitd_375_someone_elses_task_opens_the_picker_on_every_surface() {
        let theirs = LeadingControl::Avatar("them".into());
        for surface in [Surface::ListRow, Surface::Detail, Surface::BoardCard] {
            assert_eq!(
                theirs.action(surface, Some("me")),
                LeadingAction::OpenPicker,
                "{surface:?} completed someone else's task"
            );
        }

        // My own avatar is not someone else's, and the ordinary surface rules then apply.
        let mine = LeadingControl::Avatar("me".into());
        assert_eq!(
            mine.action(Surface::ListRow, Some("me")),
            LeadingAction::OpenPicker,
            "an avatar is not a checkbox, so AITD-382 still refuses"
        );

        // Nobody signed in counts as someone else's, which is the safe direction: refuse to
        // complete rather than complete the wrong person's task.
        assert_eq!(
            theirs.action(Surface::ListRow, None),
            LeadingAction::OpenPicker
        );
    }

    /// The two questions iOS asks alongside `action`, exposed so the Apple apps stop answering
    /// them in Swift (task `aa72f990`).
    #[test]
    fn aa72f990_the_picker_and_whose_task_it_is_are_the_cores_answers() {
        // A board card is where a column means something; someone else's task is being triaged
        // rather than worked.
        assert!(LeadingControl::picker_shows_project_state(
            Surface::BoardCard,
            false
        ));
        assert!(LeadingControl::picker_shows_project_state(
            Surface::ListRow,
            true
        ));
        assert!(!LeadingControl::picker_shows_project_state(
            Surface::ListRow,
            false
        ));

        // Unassigned is NOBODY's, not somebody else's — they are different states with different
        // marks (task f1a8ff9f).
        assert!(!LeadingControl::is_someone_elses_task(None, Some("me")));
        assert!(!LeadingControl::is_someone_elses_task(Some(""), Some("me")));
        assert!(!LeadingControl::is_someone_elses_task(
            Some("me"),
            Some("me")
        ));
        assert!(LeadingControl::is_someone_elses_task(
            Some("them"),
            Some("me")
        ));
        // Nobody signed in: there is no reader to own it.
        assert!(LeadingControl::is_someone_elses_task(Some("them"), None));
    }

    /// A list row completes only when the control IS a checkbox (AITD-382) — the same condition
    /// detail already applied, so the two surfaces are now one case.
    ///
    /// The regression is `Unassigned`: a row nobody owns used to complete on click, and iOS opens
    /// the picker so the click first says whose it is.
    #[test]
    fn aitd_382_a_list_row_completes_only_a_real_checkbox() {
        assert_eq!(
            LeadingControl::Unassigned.action(Surface::ListRow, Some("me")),
            LeadingAction::OpenPicker
        );
        assert_eq!(
            LeadingControl::Checkbox.action(Surface::ListRow, Some("me")),
            LeadingAction::Complete
        );
    }

    /// Finishing somebody else's task by clicking their face is not what that click means
    /// (task 729a190e).
    #[test]
    fn detail_completes_only_when_the_control_really_is_a_checkbox() {
        assert_eq!(
            LeadingControl::Checkbox.action(Surface::Detail, Some("me")),
            LeadingAction::Complete
        );
        assert_eq!(
            LeadingControl::Avatar("them".into()).action(Surface::Detail, Some("me")),
            LeadingAction::OpenPicker
        );
        assert_eq!(
            LeadingControl::Unassigned.action(Surface::Detail, Some("me")),
            LeadingAction::OpenPicker
        );
    }

    // ── Due labels ───────────────────────────────────────────────────────────────────────────

    #[test]
    fn the_named_days_are_named() {
        let now = at("2026-09-07T12:00:00Z");
        let day = |offset: i64| {
            Some(date::all_day_instant(
                calendar_day(2026, 9, 7).saturating_add(jiff::Span::new().days(offset)),
            ))
        };
        assert_eq!(DueLabel::for_due(day(0), true, now, utc()), DueLabel::Today);
        assert_eq!(
            DueLabel::for_due(day(1), true, now, utc()),
            DueLabel::Tomorrow
        );
        assert_eq!(
            DueLabel::for_due(day(-1), true, now, utc()),
            DueLabel::Yesterday
        );
        assert_eq!(DueLabel::for_due(None, true, now, utc()), DueLabel::None);
    }

    /// An all-day date is a calendar date. Read locally, a 25 December task prints as the 24th for
    /// everyone west of UTC.
    #[test]
    fn an_all_day_date_keeps_its_own_day_wherever_it_is_read() {
        let california = Offset::from_seconds(-7 * 3600).expect("an offset");
        let christmas = date::all_day_instant(calendar_day(2026, 12, 25));
        let label = DueLabel::for_due(
            Some(christmas),
            true,
            at("2026-12-01T12:00:00Z"),
            california,
        );
        assert_eq!(
            label,
            DueLabel::On {
                day: calendar_day(2026, 12, 25),
                time: None
            }
        );
    }

    /// A timed task belongs to the day the reader sees it on. 23:00 on the 7th in California is
    /// the 8th in UTC, and calling it "tomorrow" would be wrong for the person reading it.
    #[test]
    fn a_timed_date_belongs_to_the_readers_day() {
        let california = Offset::from_seconds(-7 * 3600).expect("an offset");
        // 20:00 on the 7th in California is 03:00 on the 8th in UTC.
        let tonight = at("2026-09-08T03:00:00Z");
        // 12:00 on the 7th in California.
        let now = at("2026-09-07T19:00:00Z");
        assert_eq!(
            DueLabel::for_due(Some(tonight), false, now, california),
            DueLabel::Today
        );
    }

    #[test]
    fn the_day_offset_is_available_for_a_quick_pick_tick() {
        let now = at("2026-09-07T12:00:00Z");
        let in_three_days = date::all_day_instant(calendar_day(2026, 9, 10));
        assert_eq!(day_offset(in_three_days, true, now, utc()), 3);
    }

    // ── The row ──────────────────────────────────────────────────────────────────────────────

    #[test]
    fn a_row_resolves_its_chips_assignee_and_badges() {
        let lists = vec![
            TaskList::new("l1", "Home"),
            serde_json::from_value(serde_json::json!({
                "id": "s1", "name": "Doing", "listType": "status"
            }))
            .expect("decodes"),
        ];
        let users: Vec<User> =
            vec![
                serde_json::from_value(serde_json::json!({ "id": "them", "name": "Ada" }))
                    .expect("decodes"),
            ];
        let depths = HashMap::from([("t1".to_string(), 2)]);
        let counts = HashMap::from([("t1".to_string(), 3)]);

        let mut task = Task::new("t1", "Buy milk");
        task.description = Some("two litres".into());
        task.assignee_id = Some("them".into());
        task.list_ids = Some(vec!["l1".into(), "s1".into()]);
        task.priority = Priority::High;

        let row = TaskRow::build(&task, &context(&lists, &users, &depths, &counts));
        assert_eq!(row.title, "Buy milk");
        assert_eq!(row.depth, 2);
        assert_eq!(row.subtask_count, 3);
        assert!(row.has_description);
        assert_eq!(row.leading, LeadingControl::Avatar("them".into()));
        // Drawn as a face, so it is somebody else's and the click opens the picker rather than
        // finishing their task (AITD-375, task `aa72f990`). This asserted `Complete` until then,
        // on the argument that a row control is the checkbox affordance however it is drawn.
        assert_eq!(row.action, LeadingAction::OpenPicker);
        assert_eq!(
            row.assignee
                .expect("resolved from the known users")
                .display_name(),
            "Ada"
        );
        // A board column is a state, not a place: it is not a chip.
        assert_eq!(
            row.list_chips
                .iter()
                .map(|chip| chip.id.as_str())
                .collect::<Vec<_>>(),
            vec!["l1"]
        );
        assert_eq!(row.list_chips[0].color, "#3b82f6");
    }

    /// ADEV-621: inside list A, a task in A and B carries only B's chip, as iOS's
    /// `chipListsForTaskRow` does. A virtual list (My Tasks) hides nothing.
    #[test]
    fn adev_621_the_rows_door_drops_the_viewed_list_chip() {
        use super::assemble::{assemble, Inputs};
        let lists = vec![TaskList::new("a", "Priorities"), TaskList::new("b", "Home")];
        let mut task = Task::new("t1", "Buy milk");
        task.list_ids = Some(vec!["a".into(), "b".into()]);
        let tasks = vec![task];
        let chips = |viewed: &TaskList| -> Vec<String> {
            let answer = assemble(&Inputs {
                list: viewed,
                my_tasks: None,
                tasks: &tasks,
                subtasks: &[],
                lists: &lists,
                projects: &[],
                users: &[],
                current_user_id: Some("me"),
                subtask_display: None,
                surface: Surface::ListRow,
                now: at("2026-09-07T12:00:00Z"),
                offset: utc(),
                window_offset: 0,
                limit: None,
                ids_only: false,
            });
            answer.rows[0]
                .list_chips
                .iter()
                .map(|chip| chip.id.clone())
                .collect()
        };
        assert_eq!(chips(&lists[0]), vec!["b"]);

        let mut everything = TaskList::new("all", "All");
        everything.is_virtual = Some(true);
        assert_eq!(chips(&everything), vec!["a", "b"]);
    }

    /// AATD-36: iOS draws a timed task's row date as "Oct 19 6:00 PM" even when it is today, and an
    /// all-day one as "Today". The label alone says only "Today", so the row also carries the
    /// reader's local date and time for a timed task.
    #[test]
    fn aatd_36_a_timed_row_carries_its_local_date_and_time() {
        let lists = Vec::new();
        let users = Vec::new();
        let depths = HashMap::new();
        let counts = HashMap::new();
        let mut timed = Task::new("t1", "Call");
        timed.due_date_time = Some(at("2026-09-07T18:30:00Z"));
        timed.is_all_day = false;
        let row = TaskRow::build(&timed, &context(&lists, &users, &depths, &counts));
        assert_eq!(row.due, DueLabel::Today);
        assert_eq!(row.due_at, Some(calendar_day(2026, 9, 7).at(18, 30, 0, 0)));
        let mut all_day = Task::new("t2", "Pay rent");
        all_day.due_date_time = Some(at("2026-09-07T00:00:00Z"));
        all_day.is_all_day = true;
        let row = TaskRow::build(&all_day, &context(&lists, &users, &depths, &counts));
        assert_eq!(row.due_at, None);
    }

    /// AATD-36: a chip's glyph is iOS's — a tag for a label, a globe for a public list, two people
    /// for a list shared with others, `#` otherwise.
    #[test]
    fn aatd_36_a_chip_says_which_glyph_it_draws() {
        let lists: Vec<TaskList> = vec![
            TaskList::new("home", "Home"),
            serde_json::from_value(serde_json::json!({ "id": "pub", "name": "Ideas", "privacy": "PUBLIC" }))
                .expect("decodes"),
            serde_json::from_value(serde_json::json!({
                "id": "fam", "name": "Family", "privacy": "SHARED",
                "listMembers": [{ "userId": "me", "role": "owner" }, { "userId": "mum", "role": "member" }]
            }))
            .expect("decodes"),
            serde_json::from_value(serde_json::json!({ "id": "bug", "name": "bug", "listType": "label" }))
                .expect("decodes"),
        ];
        let users = Vec::new();
        let depths = HashMap::new();
        let counts = HashMap::new();
        let mut task = Task::new("t1", "Plan");
        task.list_ids = Some(vec![
            "home".into(),
            "pub".into(),
            "fam".into(),
            "bug".into(),
        ]);
        let row = TaskRow::build(&task, &context(&lists, &users, &depths, &counts));
        assert_eq!(
            row.list_chips
                .iter()
                .map(|chip| chip.glyph)
                .collect::<Vec<_>>(),
            vec![
                ChipGlyph::Hash,
                ChipGlyph::Globe,
                ChipGlyph::People,
                ChipGlyph::Tag
            ]
        );
    }

    /// A row for a task that has not reached the server yet says so, so the shell can mark it.
    #[test]
    fn a_row_for_an_unsent_task_is_pending() {
        let lists = Vec::new();
        let users = Vec::new();
        let depths = HashMap::new();
        let counts = HashMap::new();
        let row = TaskRow::build(
            &Task::new("temp_abc", "Buy milk"),
            &context(&lists, &users, &depths, &counts),
        );
        assert!(row.is_pending);
    }

    /// An assignee we have only an id for still draws a control. `User::initials` has the
    /// fallback; the row does not invent a name.
    #[test]
    fn an_assignee_nobody_has_resolved_yet_still_draws_a_control() {
        let lists = Vec::new();
        let users = Vec::new();
        let depths = HashMap::new();
        let counts = HashMap::new();
        let mut task = Task::new("t1", "Buy milk");
        task.assignee_id = Some("stranger".into());

        let row = TaskRow::build(&task, &context(&lists, &users, &depths, &counts));
        assert_eq!(row.leading, LeadingControl::Avatar("stranger".into()));
        assert!(row.assignee.is_none());
    }

    #[test]
    fn subtask_counts_are_counted_once_per_parent() {
        let mut a = Task::new("a", "a");
        a.parent_task_id = Some("p".into());
        let mut b = Task::new("b", "b");
        b.parent_task_id = Some("p".into());
        let counts = subtask_counts(&[Task::new("p", "p"), a, b]);
        assert_eq!(counts.get("p"), Some(&2));
    }

    /// ADEV-675: the row's attention carries its age, against the answer's `now`, so no client
    /// re-implements `age_label`.
    #[test]
    fn adev_675_attention_carries_its_age_label() {
        let task: Task = serde_json::from_value(serde_json::json!({
            "id": "t", "title": "t",
            "attentionReason": "agent_stalled", "attentionAt": "2026-09-04T11:00:00Z"
        }))
        .expect("a task");
        let (depths, counts) = (HashMap::new(), HashMap::new());
        let row = TaskRow::build(&task, &context(&[], &[], &depths, &counts));
        let wire = json::rows(&[row]);
        assert_eq!(
            wire[0]["attention"],
            serde_json::json!({
                "reason": "agent_stalled",
                "at": "2026-09-04T11:00:00Z",
                "ageLabel": "3d",
            })
        );

        let untimed: Task = serde_json::from_value(serde_json::json!({
            "id": "u", "title": "u", "attentionReason": "agent_stalled"
        }))
        .expect("a task");
        let row = TaskRow::build(&untimed, &context(&[], &[], &depths, &counts));
        assert!(json::rows(&[row])[0]["attention"]["ageLabel"].is_null());
    }
}
