//! The vocabulary the shell speaks.
//!
//! One enum in, one enum out. Both are `serde`-tagged on `kind`, so the wire form is readable in a
//! log and stable enough to write a C# type against by hand.
//!
//! ## What belongs here
//!
//! A command is something a person did — "complete this task", "show me this list". It is not a
//! step in doing it. `SaveTaskThenRefreshThenScroll` would be the shell deciding, which is the one
//! thing it may not do; the core decides what completing a task entails and the shell asks for the
//! result.
//!
//! ## Failures are values
//!
//! Every failure is a [`Failure`] with a machine-readable kind, because the shell has to tell three
//! situations apart and they look identical in a message string: **sign in again** (the session is
//! gone), **it will send later** (offline, and the Outbox has it), and **that did not work**
//! (the server refused). Showing the second as an error is how a working offline app comes to look
//! broken.

use serde::{Deserialize, Serialize};

use crate::rows::Surface;

pub use astrid_rules::envelope::{Failure, FailureKind, Response};

/// A flag that is on unless the caller says otherwise — `enabled`, most often, where
/// omitting it should mean "yes" rather than silently turning something off.
pub(crate) fn yes() -> bool {
    true
}

/// What a move into Waiting can carry: the condition it waits on, and whether to keep the assignee
/// (`astrid_rules::waiting`, R1/R2 — canonical in this core since 2026-11-12).
///
/// Flattened into every command that can put a task in Waiting — `moveTaskToColumn`,
/// `setTaskStatus`, `dropBoardCard`, `addBoardCard`, `setTaskStatusRole` — so each takes the same
/// four optional keys beside its own. All are optional, and a command that sends none behaves as
/// before **except** that entering Waiting now needs a condition and clears the assignee:
///
/// - **`dueDateTime`** (ISO-8601) — wait until then. Written to the task's due date in the same
///   operation; it counts only when strictly in the future (an all-day date, stored at midnight
///   UTC, counts until its day starts). **`isAllDay`** goes with it.
/// - **`waitOnTaskId`** — wait on this task. Attached as a blocker (`addTaskBlocker`) before the
///   move; it counts while that task is incomplete.
/// - **`keepAssignee`** — entering Waiting clears the assignee unless this is `true`.
///
/// A condition already on the task counts too (a future due date, an incomplete blocker). With
/// none, the command fails with `{ kind: "refused", code: "WAITING_NEEDS_CONDITION" }` and writes
/// nothing: the shell's cue to show the "wait until a date / wait on a task" picker and send the
/// command again with the answer.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct WaitOptions {
    #[serde(default)]
    pub due_date_time: Option<String>,
    #[serde(default)]
    pub is_all_day: Option<bool>,
    #[serde(default)]
    pub wait_on_task_id: Option<String>,
    #[serde(default)]
    pub keep_assignee: bool,
}

impl WaitOptions {
    /// Whether the command named a condition of its own.
    pub fn names_a_condition(&self) -> bool {
        self.due_date_time.is_some() || self.wait_on_task_id.is_some()
    }
}

/// What [`Command::ApplySelection`] does to each selected task: the existing single-task actions,
/// each with the arguments the one-task command takes (ADEV-696).
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SelectionAction {
    Complete,
    Reopen,
    SetPriority {
        priority: i64,
    },
    /// `dueDateTime: null` removes the date.
    SetDueDate {
        #[serde(default)]
        due_date_time: Option<String>,
        #[serde(default)]
        is_all_day: Option<bool>,
    },
    /// `assigneeId: null` is "No One".
    SetAssignee {
        #[serde(default)]
        assignee_id: Option<String>,
    },
    AddToList {
        list_id: String,
    },
    RemoveFromList {
        list_id: String,
    },
    MoveToColumn {
        column_id: String,
        #[serde(flatten)]
        wait: WaitOptions,
        /// Whether `columnId` is the Waiting column; only the shell has the board in hand.
        #[serde(default)]
        waiting: bool,
    },
    /// `canceled` | `duplicate` | `not_planned`, or `null` to reopen.
    Close {
        #[serde(default)]
        closed_reason: Option<String>,
    },
    Delete,
}

#[derive(Debug, Clone, Deserialize, strum::VariantNames)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
// `rename_all` names the variants, `rename_all_fields` names the fields inside them. Both are
// needed: without the second, `{"kind":"list","listId":"l1"}` reads as a command with no id and
// every screen that uses it fails as "bad request" with nothing to say why.
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
// `VariantNames` supplies the variant list for [`kinds`], in Rust's spelling. Deliberately
// WITHOUT `#[strum(serialize_all = "camelCase")]`: strum's conversion normalises acronyms, so it
// would spell `CreateOAuthClient` as `createOauthClient`, where serde's `rename_all` lowercases
// the first letter and nothing else. `kinds` applies serde's rule itself, and a test holds the
// two spellings together.
pub enum Command {
    // ── Reads. These never touch the network. ────────────────────────────────────────────────
    /// Every list, for the sidebar.
    Lists,
    /// One list.
    List {
        list_id: String,
    },
    /// The rows to draw for a list, already filtered, sorted, spliced and projected.
    ///
    /// One command rather than "give me the tasks, and here is how I will filter them": the
    /// filtering, the sort, the subtask splice and the row projection are four contracts, and a
    /// shell that ran them itself would be four chances to disagree with web.
    RowsForList {
        list_id: String,
        #[serde(default)]
        surface: Option<String>,
        /// Where to start, for a virtualised list. Absent means the beginning.
        #[serde(default)]
        offset: Option<usize>,
        /// How many rows are wanted. Absent means all of them — which is the right answer for a
        /// list of forty and the wrong one for a list of ten thousand.
        #[serde(default)]
        limit: Option<usize>,
        /// What the shell holds that the cache may not, each winning over the cached one when
        /// given (AITD-460). See [`RowsInputs`].
        #[serde(flatten)]
        inputs: Box<RowsInputs>,
    },
    /// How many tasks each list's saved filters keep — the sidebar's number for a saved filter
    /// (AITD-460). Sourced as `rowsForList` sources: every cached task for a virtual list, its
    /// members for a real one. Subtasks count, because they are tasks the filters kept.
    ListCounts {
        lists: Vec<crate::model::TaskList>,
        #[serde(default)]
        current_user_id: Option<String>,
    },
    /// The sidebar's numbers as iOS's ListTaskCount draws them (AATD-39): a list's open tasks, a
    /// saved filter what its filters keep (as `listCounts`), a public list the server's count, and
    /// — under `my_tasks_id` — the open tasks assigned to the reader.
    ListBadges {
        lists: Vec<crate::model::TaskList>,
        #[serde(default)]
        my_tasks_id: Option<String>,
        #[serde(default)]
        current_user_id: Option<String>,
    },
    /// The sidebar, whole: My Tasks, the favourites, the Projects section (with the `project_mode`
    /// flag, over the cached projects — AWTD-1681) and the rest of the places, each in order and
    /// carrying the badge `listBadges` would give it (task e22621e2).
    ///
    /// One command rather than three calls and a filter, because "which of these is somewhere to
    /// go" is a product question and every shell had been answering it in its own language —
    /// Android's answer (`SidebarViewModel.kt`) hid board columns and labels but offered GitHub
    /// milestones and iterations as lists you could file a task into. The rule is
    /// `astrid_rules::rows::sidebar::sections`.
    Sidebar {
        /// Whose My Tasks badge to count. Absent means the signed-in reader, which is what a
        /// sidebar wants; it is here because `listBadges` takes it and a test must be able to say.
        #[serde(default)]
        current_user_id: Option<String>,
    },
    /// One task in full, for the detail view.
    Task {
        task_id: String,
    },
    /// Cached tasks in their wire shape: every one, or those named (a temporary id reads as the
    /// task it became). For a shell that keeps its own models and filters them itself — the Apple
    /// apps' views bind to `[Task]` — rather than drawing this crate's rows.
    Tasks {
        #[serde(default)]
        ids: Option<Vec<String>>,
    },
    /// Everything one task's detail screen needs: the task, its comments, its subtasks, its list
    /// chips, and the order to lay the fields out in.
    ///
    /// One command rather than five, because the field order is a cross-platform product decision
    /// and a shell that assembled the screen itself would be the fifth place to get it wrong.
    TaskDetail {
        task_id: String,
    },
    /// The quick date and time choices for a task, with the instant each one means and which
    /// one it is already set to.
    ///
    /// Resolved here rather than in the shell because the arithmetic is the part that goes wrong:
    /// a day is 23 or 25 hours across a daylight-saving boundary, an all-day date is stored
    /// differently from a timed one, and "morning" means 09:00 where the reader is rather than in
    /// UTC. Three clients read the same list in the same order — see `astrid_core::rows::due_picks`.
    /// What a chosen calendar day means for this task, as an instant.
    ///
    /// A calendar hands back a DAY; whether that is a date or a date-and-time depends on the task,
    /// and an all-day date written as a local midnight reads back as the day before west of UTC.
    /// So the shell asks rather than computes — the same reason the quick picks carry their
    /// instants. See `rows::due_picks::on_day`.
    DueDateOnDay {
        task_id: String,
        /// The calendar day the reader clicked, as `YYYY-MM-DD`.
        day: String,
    },
    /// A time of day from a picker (24-hour), on the task's own day, as a timed due date — answers
    /// `{ dueDateTime, isAllDay: false }` like a quick pick (AATD-25).
    DueDateAtTime {
        task_id: String,
        hour: u32,
        #[serde(default)]
        minute: u32,
    },
    /// Taking the time off a task: all-day, on the day it was already showing (task 0616f2d1).
    ///
    /// The other half of [`Command::DueDateAtTime`], and it cannot be the shell writing
    /// `{ dueDateTime: <the instant it had>, isAllDay: true }` — nothing normalises that pair, and
    /// an all-day date is read as its UTC day, so a task due in the evening west of UTC would move
    /// to tomorrow. Answers `{ dueDateTime, isAllDay: true }` like a quick pick; a task with no
    /// date has no day to keep and answers a null date rather than inventing today.
    DueDateAllDay {
        task_id: String,
    },
    ///
    /// A date pick is the reader's calendar day as an all-day date, at UTC midnight, whatever the
    /// task held — iOS's quick date (AITD-461, `docs/CONTRACTS.md` D48). An editor holding a date
    /// the cache has not got yet (unsaved, or a task not created yet) sends it as `draft`.
    DueDateOptions {
        #[serde(default)]
        task_id: Option<String>,
        #[serde(default)]
        draft: Option<DueDraft>,
    },
    /// A task's comments.
    Comments {
        task_id: String,
    },
    /// Refresh what one task is waiting on, from the server (task 69a840a4).
    ///
    /// `TaskDetail` already answers with whatever is cached, so the row draws before this returns
    /// and still draws with no network at all. This is the round trip that corrects it — and the
    /// only thing that can tell "a task you cannot see" from "a task this cache has not got yet",
    /// since the ids on the task cannot say which.
    TaskBlockers {
        task_id: String,
    },
    /// Make one task wait on another.
    ///
    /// Optimistic and journalled, like every other write. The server moves statuses off the back
    /// of it — a Ready task with a new blocker becomes Waiting — and those arrive as ordinary task
    /// updates. No client writes `statusRole` for this. To *move* a task to Waiting on a task in
    /// one gesture, send the move with `waitOnTaskId` ([`WaitOptions`]).
    AddTaskBlocker {
        task_id: String,
        blocking_task_id: String,
    },
    RemoveTaskBlocker {
        task_id: String,
        blocking_task_id: String,
    },
    /// A GitHub board's project fields for one task, schema and values (AITD-491; web AWTD-1210).
    ///
    /// Shaped like [`Command::TaskBlockers`]: the round trip that refreshes the cache, which
    /// answers with what is cached when offline. No rows on a task off a GitHub board.
    TaskProjectFields {
        task_id: String,
    },
    /// Set one project field; `value: null` clears it. Sent at once, journalled only when offline.
    SetTaskProjectField {
        task_id: String,
        field_id: String,
        #[serde(default)]
        value: Option<serde_json::Value>,
    },
    /// A project's goals and guardrails, cached (ADEV-187; web ADEV-179).
    ///
    /// The round trip that refreshes the cache, which answers with what is cached when offline.
    /// Both lists empty means show nothing; `canEdit: false` means read-only.
    GetProjectGoals {
        project_id: String,
    },
    /// The goals of the project a list is in. `projectId` and `projectName` are null for a list in
    /// no project. Written by `setListGoals`.
    GetListGoals {
        list_id: String,
    },
    /// Replace a project's goals and guardrails. A row with no `id` is new. Sent at once and
    /// journalled only when offline. The answer is the server's echo, with its ids. A `403` (an
    /// agent, or not an owner or admin) or a `400` (a limit, a duplicate id) is a plain failure.
    SetProjectGoals {
        project_id: String,
        #[serde(default)]
        goals: Vec<crate::services::goals::GoalDraft>,
        #[serde(default)]
        guardrails: Vec<crate::services::goals::GuardrailDraft>,
    },
    /// Replace the goals and guardrails of the project a list is in, from the list (ADEV-588; web
    /// ADEV-476). On a list in no project the first save that states anything gives it a
    /// goals-only project, and the answer's `projectId` then fills in. Journalled and answered
    /// like `setProjectGoals`; a `403` or `400` is a plain failure. Answers as `getListGoals`.
    SetListGoals {
        list_id: String,
        #[serde(default)]
        goals: Vec<crate::services::goals::GoalDraft>,
        #[serde(default)]
        guardrails: Vec<crate::services::goals::GuardrailDraft>,
    },
    /// A project's connectors to outside services, cached (ADEV-590; web ADEV-277). Answers
    /// `{ projectId, connectors }`; offline, the cache answers. A refusal (an agent, not an owner
    /// or admin, the capability off) is a failure: draw no section. A connector never carries its
    /// credential, only `hasCredential`.
    GetProjectConnectors {
        project_id: String,
    },
    /// Connect a service to a project. `endpointUrl` and `credential` only when the service asks
    /// for them (`projectSourceConnectFields`). Online only and never journalled: a credential
    /// is not kept in the journal. Answers the new connector; a refusal is a plain failure.
    ConnectProjectSource {
        project_id: String,
        /// `metric`, `experiment` or `estimator`. Not `kind`, which names the command; it is the
        /// connector's `kind` on the wire.
        source_kind: String,
        service_key: String,
        #[serde(default)]
        endpoint_url: Option<String>,
        #[serde(default)]
        credential: Option<String>,
    },
    /// Call a connector's service once and record how it went. With a `metricKey` the reading for
    /// that key comes back. Online only. A service that did not answer is `ok: false`, not a
    /// failed command. Answers `{ ok, error, reading, connector }`.
    TestProjectConnector {
        project_id: String,
        connector_id: String,
        #[serde(default)]
        metric_key: Option<String>,
    },
    /// Remove a connector. Online only. Answers the project's remaining connectors, as
    /// `getProjectConnectors` does.
    RemoveProjectConnector {
        project_id: String,
        connector_id: String,
    },
    /// A list's orchestration policy (ADEV-590; web AWTD-1693): `{ listId, projectId, list,
    /// project, effective, engine, canEdit }`. `effective.tradeoff` absent means no layer states a
    /// trade-off. Cached; offline, the cache answers, and with none cached it fails.
    GetListOrchestrationPolicy {
        list_id: String,
    },
    /// Save a project's `tradeoff` policy (the "How ideas are judged" switch and thresholds); a
    /// missing or null `tradeoff` switches it off. Only that key is written: the project's other
    /// policy keys are kept as stored. Online only. Answers `{ projectId, project, effective,
    /// engine, canEdit }`. A `403` (an agent, not an owner or admin) or a `400` (a threshold the
    /// rules do not know) is a plain failure.
    SetProjectTradeoff {
        project_id: String,
        #[serde(default)]
        tradeoff: Option<astrid_rules::tradeoff::TradeoffOverride>,
    },
    /// Save a list's own agent-policy override (ADEV-593; web's list settings). `policy` replaces
    /// the stored override whole (`null` clears it: the list follows its project); `preset`
    /// (`person`, `ask` or `own`) is written over its nine autonomy values first. Online only.
    /// Answers what `getListOrchestrationPolicy` does, with `preset` (`custom` when the effective
    /// nine values match none). A `403` or a `400` is a plain failure.
    SetListOrchestrationPolicy {
        list_id: String,
        #[serde(default)]
        policy: Option<astrid_rules::orchestration::PolicyOverride>,
        #[serde(default)]
        preset: Option<astrid_rules::orchestration::AutonomyPreset>,
    },
    /// Save a project's whole agent-policy override, "This project" in list settings (ADEV-593).
    /// Same arguments and rules as `setListOrchestrationPolicy`; answers `{ projectId, project,
    /// effective, preset, engine, canEdit }`.
    SetProjectOrchestrationPolicy {
        project_id: String,
        #[serde(default)]
        policy: Option<astrid_rules::orchestration::PolicyOverride>,
        #[serde(default)]
        preset: Option<astrid_rules::orchestration::AutonomyPreset>,
    },
    /// Which of its project's goals a task serves, its own links and its lists' (ADEV-285; web
    /// ADEV-271). Read-only and cached; offline, the cache answers. A refusal (the capability
    /// off, not granted) is a failure: draw no section.
    GetTaskGoalLinks {
        task_id: String,
    },
    /// Replace a task's own goal links in one project (`[]` clears them; ADEV-328, web ADEV-276).
    /// `projectId` only when the task's lists span several projects. Sent at once, never
    /// journalled: offline or refused (a goal the project does not state, no write access) it
    /// fails and the cache is left alone. Answers the new links, as `getTaskGoalLinks` does, and
    /// announces `taskGoalSignals`.
    SetTaskGoalLinks {
        task_id: String,
        #[serde(default)]
        goal_ids: Vec<String>,
        #[serde(default)]
        project_id: Option<String>,
    },
    /// Remove one of a task's own goal links (ADEV-328). One inherited from a list is unlinked on
    /// the list. Otherwise as `setTaskGoalLinks`.
    UnlinkTaskGoal {
        task_id: String,
        goal_id: String,
        #[serde(default)]
        project_id: Option<String>,
    },
    /// The goals a list serves, `{ listId, projectId, links }` (ADEV-328). Cached; offline, the
    /// cache answers. `projectId` is null for a list in no project.
    GetListGoalLinks {
        list_id: String,
    },
    /// Replace a list's goal links. A list admin only (`403` otherwise); sent at once, never
    /// journalled (ADEV-328).
    SetListGoalLinks {
        list_id: String,
        #[serde(default)]
        goal_ids: Vec<String>,
    },
    /// Remove one of a list's goal links. A list admin only (ADEV-328).
    UnlinkListGoal {
        list_id: String,
        goal_id: String,
    },
    /// A task's latest estimate and history, with the trade-off label and its reasons (`label` is
    /// null where no policy is stated). Read-only and cached (ADEV-285; web ADEV-278).
    GetTaskEstimate {
        task_id: String,
    },
    /// A task's experiment links and verification windows, and whether it is in the Pending
    /// results column. The service's verdict and numbers as sent. Read-only and cached
    /// (ADEV-285; web ADEV-279).
    GetTaskExperiment {
        task_id: String,
    },
    /// What the "Wait on a task…" picker may offer for a query.
    ///
    /// The search is the SERVER's (`GET /api/v1/search`), which is permission-filtered in the
    /// query — unlike [`Command::SearchTasks`], which reads this machine's cache. A picker that
    /// filtered a loaded page locally would offer only what happened to be on screen, which is
    /// the bug web fixed as `5df85b9f`. Two characters is the threshold; below it the answer is
    /// empty rather than everything.
    TaskBlockerCandidates {
        task_id: String,
        query: String,
        #[serde(default)]
        limit: Option<usize>,
    },
    /// Find a task by what it says.
    ///
    /// Over the cache, which is where every client searches: there is no server search endpoint,
    /// and the Apple service's "online" path reads the same cached array its offline path does.
    /// So this is instant, works on a train, and is the same set of rules everywhere.
    ///
    /// The rules are iOS's search box (`services::search::search_tasks`, AITD-459): one phrase as
    /// typed, from the first character, top-level tasks, completed work as a list shows it by
    /// default unless `includeCompleted` says otherwise, highest priority first.
    SearchTasks {
        query: String,
        #[serde(default)]
        list_id: Option<String>,
        #[serde(default)]
        include_completed: Option<bool>,
        #[serde(default)]
        limit: Option<usize>,
        /// Splice each result's subtasks in under it, as iOS's list draws search results
        /// (AITD-460): given, with the account's display mode, the subtasks follow the default
        /// completion window. Absent, the results are flat — the Mac's search, and web's.
        #[serde(default)]
        subtask_display: Option<String>,
        /// The open list's own subtask setting, which iOS's search splice also honours.
        #[serde(default)]
        show_subtasks: Option<bool>,
    },
    /// The board a list belongs to: its columns, and the cards in each.
    ///
    /// Answers with rows, so a card draws like a row — see [`crate::board`] for why a column id is
    /// a role rather than a list id.
    ///
    /// The cards are iOS's (AITD-461, `docs/CONTRACTS.md` D43): top-level tasks only, in the
    /// opened list's manual order, with Done holding recent work as that list's completion filter
    /// and window say. Every card comes back unless `limit` asks for a window.
    Board {
        /// The list the board was opened from: its project is the board, and its manual order
        /// and Done window arrange the cards.
        #[serde(default)]
        list_id: Option<String>,
        /// The board itself, for a shell that knows the project but holds no list of it yet.
        /// The opened list's project wins when both are given.
        #[serde(default)]
        project_id: Option<String>,
        /// How many cards to carry per column. The count comes back whole.
        #[serde(default)]
        limit: Option<usize>,
        /// Each column's card ids rather than rows — for a shell that draws its own copies.
        #[serde(default)]
        ids_only: bool,
        /// How far back Done reaches, when the board's header names a period: an RFC 3339
        /// instant, or `"all"`. Done then holds every card finished since it, in place of the
        /// opened list's completion filter and window (ADEV-140).
        #[serde(default)]
        done_since: Option<String>,
    },
    /// Drop a card at a slot in a column (AITD-461): the move a drag makes, plus the card's new
    /// place in the opened list's manual order — what iOS's board drop writes.
    ///
    /// Unlike [`Command::MoveTaskToColumn`], a drop onto the card's own column is not a no-op:
    /// it is how a column is rearranged.
    DropBoardCard {
        task_id: String,
        column_id: String,
        /// The list the board was opened from, whose manual order the drop rearranges.
        list_id: String,
        /// The slot among the column's cards as the board drew them: 0 is the top, the column's
        /// length the bottom.
        index: usize,
        /// The wait condition and `keepAssignee`, for a drop on Waiting — see [`WaitOptions`].
        #[serde(flatten)]
        wait: WaitOptions,
    },
    /// Move a card to a column.
    ///
    /// Into Waiting, the move needs a wait condition and clears the assignee — see [`WaitOptions`]
    /// for the optional `dueDateTime` / `isAllDay` / `waitOnTaskId` / `keepAssignee`, and for the
    /// `WAITING_NEEDS_CONDITION` refusal.
    MoveTaskToColumn {
        task_id: String,
        column_id: String,
        /// The list the board was opened from, so the move knows which project's columns to
        /// resolve the target against.
        list_id: String,
        #[serde(flatten)]
        wait: WaitOptions,
    },
    /// Add a card at the bottom of a column (task 95c7a68f).
    ///
    /// One request, not a create followed by a move: the column decides the card's lists, its role
    /// and — for Done — that it is finished, and [`crate::board::resolve_create`] is what says so.
    /// A card created bare and moved afterwards is the Mac's AITD-328.
    AddBoardCard {
        /// The list the board was opened from: the card's own list, and where the project's
        /// columns come from.
        list_id: String,
        column_id: String,
        title: String,
        /// What the column field's priority picker chose, if anything (task `71ad20a0`). Absent
        /// leaves the list's own default to fill it, which is what this command always did.
        #[serde(default)]
        priority: Option<i64>,
        /// What its assignee picker chose — a user id, or `unassigned`. Absent, as above.
        ///
        /// Deliberately no `quickAdd` or `locale` beside these (Jon, 2026-11-14): the column
        /// already decides the list and completion, so a date or a `#list` tag read out of the
        /// sentence would be fighting it.
        #[serde(default)]
        assignee_id: Option<String>,
        /// A card typed into Waiting needs its condition — see [`WaitOptions`].
        #[serde(flatten)]
        wait: WaitOptions,
    },
    /// When to be reminded about one task, as offsets from its due time.
    ReminderOptions {
        task_id: String,
    },
    /// Which reminders have come due and have not been shown yet.
    ///
    /// Read while the app is running. The server owns push and email; this is only what a running
    /// client can notice about a reminder whose time has arrived — see [`crate::reminders`].
    RemindersDue,
    /// The earliest reminder still to come — `{ "reminder": {taskId, title, reminderTime, …} | null }`
    /// — for a shell that schedules its own wake-up (Android's AlarmManager, AATD-21).
    NextReminder,
    /// Remember that a reminder was shown, so it is not shown again.
    ReminderShown {
        task_id: String,
    },
    /// Snooze a reminder as iOS does: the task becomes due `minutes` from now (timed), its
    /// `reminderTime` is left alone, and the reminder is shown again then (D24).
    SnoozeReminder {
        task_id: String,
        minutes: i64,
    },
    /// The repeat presets, and how this task's repeat describes itself.
    ///
    /// The summary comes back as parts with resource keys rather than a sentence — see
    /// [`crate::rows::repeat`], where the reason is written down.
    RepeatOptions {
        task_id: String,
    },
    /// Who this task can be assigned to, in the order the picker shows them.
    ///
    /// One rule for every surface: the detail pane, the row picker and later the board all ask
    /// this. On iOS the picker built the list inline, and the board could not offer an AI agent
    /// at all — see [`crate::rows::assignee`].
    ///
    /// A shell may hold the inputs ahead of the cache (AITD-461): an editor's unsaved lists, a
    /// task not created yet, people its search found, the agents it keeps. Each one given wins
    /// over what the cache would say.
    AssigneeOptions {
        /// The task, when it exists. Its lists and current assignee come from the cache unless
        /// `listIds` says otherwise.
        #[serde(default)]
        task_id: Option<String>,
        /// The lists the task is in, as the editor holds them.
        #[serde(default)]
        list_ids: Option<Vec<String>>,
        /// People found some other way — a scoped search, someone just added by email.
        #[serde(default)]
        discovered: Vec<crate::model::User>,
        /// The account's agents as the shell keeps them; the cached ones when absent.
        #[serde(default)]
        agents: Option<Vec<crate::model::User>>,
        /// Who is signed in, as the shell knows them; the account's record when absent.
        #[serde(default)]
        current_user: Option<crate::model::User>,
    },
    /// What quick-add's leading control shows before anything is typed, and who it may offer
    /// (task 8aa5732c).
    ///
    /// The web's quick-add resolves this in the component — its own copy of "what does this list
    /// assign a new task to", of `getPriorityColor`, and of the three states the control has. Asking
    /// for it means the answer is the same one [`Command::CreateTask`] will act on, because both go
    /// through [`crate::services::list_defaults`]; a picker that previewed one thing and created
    /// another would be worse than no picker.
    ///
    /// `list_id` is the list being added to, or `None` for a pseudo-list like My Tasks.
    ///
    /// `assignee_id` and `priority` are what the person has already CHOSEN in the picker, in the
    /// same "said at the door beats the list's default" sense as [`Command::CreateTask`] — so the
    /// control is re-asked after every pick rather than the shell deciding which of the three states
    /// a pick produces.
    ///
    /// `assignee_id` is `"unassigned"` for "nobody, on purpose", the same spelling a list's
    /// `default_assignee_id` uses for the same meaning, and absent for "nothing chosen yet". A bare
    /// `null` cannot carry that distinction: `Option<Option<String>>` collapses a JSON null to
    /// `None` through serde's derive, which is the trap `changes_from_json` is hand-written to avoid.
    QuickAddDefaults {
        list_id: Option<String>,
        assignee_id: Option<String>,
        priority: Option<i64>,
    },
    /// The signed-in user.
    CurrentUser,
    /// Whether there is a stored session. Not whether it is still valid — only the server knows
    /// that, and it says so with a 401.
    IsSignedIn,
    /// The Outbox's state, for the "not synced yet" indicator.
    OutboxStats,
    /// Whether the live stream is connected: `{ "live": bool, "paused": bool }`. Its edges arrive
    /// as `stream` changes. `paused` means it is down because nobody is using the app, so a shell
    /// polls nothing.
    StreamState,
    /// Whether anybody is using the app (ADEV-1673). The shell says only this; the core closes the
    /// live stream after 5 minutes hidden or 30 on screen untouched, and connects again at once.
    ///
    /// - `active` — shown, or touched. Send it when the app comes on screen and on use, at most
    ///   about once a minute while it stays in use. Never for something done while hidden.
    /// - `idle` — on screen, not touched. Needed only when the app appears without anybody
    ///   touching it; the core counts the half hour from the last `active` by itself.
    /// - `hidden` — nothing of it is on screen: every window is closed, covered or minimised.
    ///
    /// A shell that never sends it keeps the connection open. After a return the core says
    /// `{"change":"streamResumed","readEverything":bool}`: `true` means the app was away for longer
    /// than the server keeps changes, so sync and read again whatever thread or chat is open.
    ReportActivity {
        activity: crate::realtime::Activity,
    },
    /// Forget the cached rows (not the journal, not the credentials) and start the next sync
    /// from scratch. For a shell whose isolation guard caught rows that are not this account's.
    ClearCache,
    /// The device is back online: writes waiting for the network go now, the delivery loop is
    /// woken, and the live stream starts over. What a shell calls from its reachability monitor.
    NetworkRestored,
    /// Drop the live stream and connect again now — after the machine wakes, or the network comes
    /// back — rather than waiting out a backoff chosen while it was down.
    ReconnectStream,
    /// What a pressed key means, given what is on screen.
    ///
    /// The shell asks rather than knowing, because the bare-key scheme is a cross-platform
    /// contract locked by `contracts/fixtures/shortcuts.json` — including the part that is easiest
    /// to get wrong, which is *when a key is allowed to fire at all*. A shell that dispatched from
    /// its own table would drift from web the first time somebody added a shortcut there.
    ///
    /// Pure: no cache, no network, no clock. It is safe to ask on the UI thread while a key is
    /// being handled.
    ResolveShortcut {
        key: String,
        #[serde(default)]
        has_selection: bool,
        /// How many tasks are selected (ADEV-696). Any number above zero counts as a selection, so
        /// a shell that reports the count need not also send `hasSelection`.
        #[serde(default)]
        selection_count: usize,
        #[serde(default)]
        is_text_field_focused: bool,
        #[serde(default)]
        is_modal_presented: bool,
    },
    /// Do one action to every selected task (ADEV-696), by expanding it into the same single-task
    /// write each would have made alone: one journal entry per task, so offline, sync and conflict
    /// handling are unchanged. Each task follows its own rules (a repeating task rolls forward,
    /// a move to Waiting needs a condition for that task) and a task the person may not edit is
    /// skipped; nothing is half-applied to a task.
    ///
    /// Answers `{ applied, skipped: [{ id, reason }], failed: [{ id, error }], notice }`, where
    /// `notice` is the data for the one line that says how many were skipped and why.
    ApplySelection {
        task_ids: Vec<String>,
        action: SelectionAction,
    },
    /// The whole scheme, for a shortcuts sheet.
    Shortcuts,

    /// Which real ids these temporary ones became, once their creates reached the server: an
    /// object from each temp id that has one to the id it is now. Ids with nothing to say are left
    /// out, so an empty answer means "nothing has moved".
    ResolveIds {
        ids: Vec<String>,
    },
    /// Put a write another client's journal already applied on screen into this one, to be sent
    /// as it was: the Apple apps' queued writes, carried over on their first launch through this
    /// crate so an offline edit made before the update still reaches the server.
    ///
    /// The cache is not touched — the edit is already in it, from `seedCache` — and the payload is
    /// journaled verbatim, in this journal's own shape for `kind` (`{"body":…}` for `createTask`,
    /// `{"taskId":…,"body":…}` for `updateTask`, and so on). `clientRequestId` is the original
    /// idempotency key, so a write the old journal did send is not made twice.
    ImportJournalEntry {
        #[serde(rename = "entryKind")]
        entry_kind: String,
        payload: serde_json::Value,
        client_request_id: String,
        #[serde(default)]
        temp_id: Option<String>,
    },
    /// Fill an empty cache from a shell's own, once, when it starts speaking through this crate —
    /// the Apple apps' Core Data on their first launch after the move — so an offline first launch
    /// still shows everything. Journals nothing and leaves the sync cursor alone: the first pass
    /// still pulls everything, and the server's answer replaces what was seeded.
    SeedCache {
        /// Who is signed in, recorded as sign-in records it — for a UI-test build, which seeds a
        /// signed-in person without ever reaching the server (AATD-18). Absent, nobody changes.
        #[serde(default)]
        current_user: Option<Box<crate::model::User>>,
        #[serde(default)]
        tasks: Vec<crate::model::Task>,
        #[serde(default)]
        lists: Vec<crate::model::TaskList>,
        #[serde(default)]
        comments: Vec<crate::model::Comment>,
        #[serde(default)]
        users: Vec<crate::model::User>,
        #[serde(default)]
        projects: Vec<crate::model::Project>,
        #[serde(default)]
        channels: Vec<crate::model::ChatChannel>,
        #[serde(default)]
        messages: Vec<crate::model::ChatMessage>,
    },
    // ── Writes. These update the cache and journal the change. ───────────────────────────────
    CreateTask {
        title: String,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        list_ids: Vec<String>,
        #[serde(default)]
        priority: Option<i64>,
        #[serde(default)]
        due_date_time: Option<String>,
        #[serde(default)]
        is_all_day: Option<bool>,
        #[serde(default)]
        assignee_id: Option<String>,
        #[serde(default)]
        parent_task_id: Option<String>,
        /// The board status the task is born with: a role, never a list id (task 95c7a68f). `None`
        /// is the Inbox, which is the absence of a status rather than a status of its own.
        ///
        /// A card typed into a board column has to arrive WITH its role — created bare and moved
        /// afterwards is the Mac's AITD-328, where the role was dropped in between and every card
        /// appeared in the Inbox. See [`Command::AddBoardCard`], which is how a column asks.
        #[serde(default)]
        status_role: Option<String>,
        /// True when the title was typed into the quick-add box, where the web's smart parsing
        /// reads `#list` tags, dates, repeats and priorities out of it when the account has it
        /// on (task 6ac2639a, CONTRACTS.md D11). A subtask typed into a detail is not parsed, as
        /// it is not on the web.
        #[serde(default)]
        quick_add: bool,
        /// The reader's language tag (`en-US`, `de`, `zh-CN`), for the words the quick-add box
        /// reads out of a sentence. Absent means English.
        #[serde(default)]
        locale: Option<String>,
        #[serde(default)]
        repeating: Option<String>,
        #[serde(default)]
        repeating_data: Option<Box<crate::model::CustomRepeatingPattern>>,
        #[serde(default)]
        repeat_from: Option<String>,
        #[serde(default)]
        is_private: Option<bool>,
        /// Fill what the caller left unsaid from the list's defaults. On unless a shell has already
        /// applied them itself — the Apple apps did, before they spoke through here — or is
        /// importing a task that must arrive exactly as it was (a sync provider's).
        #[serde(default = "yes")]
        apply_list_defaults: bool,
        /// Born in Waiting on a task (`statusRole: "waiting"`): attached as a blocker once the
        /// task exists. A new task has no blockers, so it enters Waiting only with this or a
        /// future `dueDateTime`; with neither the create fails with `WAITING_NEEDS_CONDITION`
        /// and nothing is written (`astrid_rules::waiting`, R2; [`WaitOptions`]).
        #[serde(default)]
        wait_on_task_id: Option<String>,
        /// Born in Waiting, a task is unassigned — `assigneeId` and any list default included —
        /// unless this is `true`.
        #[serde(default)]
        keep_assignee: bool,
    },
    /// Edit a task. The body is the same shape the API takes, so a field the shell learns about
    /// needs no change here — see [`crate::services::TaskChanges`] for how absent and null differ.
    ///
    /// The Waiting rules apply here too (`astrid_rules::waiting`): `statusRole: "waiting"` needs a
    /// condition (a future `dueDateTime` in the same body or already on the task, or an
    /// incomplete blocker) or fails with `WAITING_NEEDS_CONDITION`, and clears the assignee unless
    /// the body says `"keepAssignee": true` or sets `assigneeId` itself. An edit of a Waiting task
    /// that takes away its last condition (clears or passes its date) moves it to Ready.
    UpdateTask {
        task_id: String,
        changes: serde_json::Value,
    },
    /// Complete or un-complete a task. **The only way to do either.**
    CompleteTask {
        task_id: String,
        completed: bool,
        /// The task as the person sees it, in the wire shape, when a view let them edit its due
        /// date or repeat first: the rollover anchors on those fields, and the cache may be a sync
        /// behind (rule 3 of the README).
        #[serde(default)]
        task: Option<Box<crate::model::Task>>,
        /// What a timer produced, when the task was completed from one.
        #[serde(default)]
        timer_duration: Option<i64>,
        #[serde(default)]
        last_timer_value: Option<String>,
        /// When it was completed, if not now: a sync provider backdating a tick made elsewhere.
        #[serde(default)]
        completed_at: Option<String>,
        /// Who completed it — `astrid`, `google`, `github`, `apple` — so a provider can tell its
        /// own echo from a person's tick.
        #[serde(default)]
        source: Option<String>,
    },
    DeleteTask {
        task_id: String,
    },
    /// Close a task as something other than done — `canceled` | `duplicate` | `not_planned` — or
    /// reopen it with `null` (task 016ce981). Not a way to complete one: a canceled close does not
    /// roll a repeating task forward, on purpose.
    SetClosedReason {
        task_id: String,
        #[serde(default)]
        closed_reason: Option<String>,
    },
    /// The board columns a task's menu can put it in, and which one it is in now. The project's
    /// own columns when the task is in a project, the defaults every board shares when not.
    TaskStatusOptions {
        task_id: String,
    },
    /// Put a task in a column by id from its menu: the same move a dragged card makes, so the two
    /// cannot disagree — including that Done means completed, and that Waiting needs a condition
    /// ([`WaitOptions`]).
    SetTaskStatus {
        task_id: String,
        column_id: String,
        #[serde(flatten)]
        wait: WaitOptions,
    },
    /// Mint a link to the task that other people can open, as the web's Share does. Online-only.
    ShareTask {
        task_id: String,
    },
    /// Mint a link to a list, as iOS's Share List does (AATD-44). Online-only.
    ShareList {
        list_id: String,
    },
    /// What a share link (`astrid.cc/s/<code>`) opens: `{ targetType, targetId }` (AATD-59).
    ResolveShortcode {
        code: String,
    },
    /// Copy a task into a list, with or without its comments, as the web's Copy does. The server
    /// makes the copy, so this is online-only; the copy comes back and is cached at once.
    CopyTask {
        task_id: String,
        #[serde(default)]
        target_list_id: Option<String>,
        #[serde(default)]
        include_comments: bool,
    },
    SetTaskLists {
        task_id: String,
        list_ids: Vec<String>,
    },
    /// The lists a task can be put in, for the detail's list editor (task d3f3b111): the ones it
    /// is in, the ones that match what was typed, and whether to offer creating what was typed.
    ///
    /// `asToggles` asks for the Apple pickers' shape (AITD-461, `docs/CONTRACTS.md` D50): every list
    /// a task can be filed in — the ones it is in too, marked selected — in the sidebar's order
    /// (favourites first, then by name), filtered by what was typed, with no cap and no create. An
    /// editor holding unsaved lists sends them as `listIds`; a task not created yet has no `taskId`.
    ListPicks {
        #[serde(default)]
        task_id: Option<String>,
        #[serde(default)]
        query: String,
        #[serde(default)]
        list_ids: Option<Vec<String>>,
        #[serde(default)]
        as_toggles: bool,
    },
    AddTaskToList {
        task_id: String,
        list_id: String,
    },
    RemoveTaskFromList {
        task_id: String,
        list_id: String,
    },
    /// Make a list and put the task in it, in one step — the editor's **Create "…"**. The new
    /// list's colour and privacy are the core's decision, see `rows::list_picks`.
    CreateListForTask {
        task_id: String,
        name: String,
    },
    /// A board's columns (task e5214fba), addressed by the list the board was opened from. The
    /// rules are `crate::board`, locked against the web; a refused write is a bad request with
    /// the web's own message.
    AddBoardStatus {
        list_id: String,
        name: String,
    },
    RenameBoardStatus {
        list_id: String,
        role: String,
        name: String,
    },
    ReorderBoardStatus {
        list_id: String,
        role: String,
        /// `up` or `down`.
        direction: String,
    },
    RemoveBoardStatus {
        list_id: String,
        role: String,
    },
    /// What a list's coding-agent settings can be set to (task f44b4a0c): the agents this
    /// account may put on a list, and the repositories its GitHub connection can reach.
    ListAgentOptions {
        list_id: String,
    },
    /// What a list has been doing lately (web AWTD-1329, AWTD-1333): new and completed per day,
    /// the median time to complete, the median stay in each board lane, and the top
    /// contributors. Answers the route's `insights` object unchanged.
    ///
    /// `days` is 7, 30 or 90 — anything else, or none, is read as 30 rather than refused, so a
    /// picker cannot hold an option the server answers 400 to. `timeZone` is an IANA zone and
    /// should be the machine's, so that days bucket like the reader's own calendar; absent
    /// means UTC.
    ListInsights {
        list_id: String,
        #[serde(default)]
        days: Option<u32>,
        #[serde(default)]
        time_zone: Option<String>,
    },
    /// Set a task's role directly. Into Waiting it follows the same rule as a move —
    /// [`WaitOptions`].
    SetTaskStatusRole {
        task_id: String,
        #[serde(default)]
        status_role: Option<String>,
        #[serde(flatten)]
        wait: WaitOptions,
    },
    CreateList {
        name: String,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        description: Option<String>,
        /// `PRIVATE`, `SHARED` or `PUBLIC`; the server's default when absent.
        #[serde(default)]
        privacy: Option<crate::model::Privacy>,
        /// The project the list is born in (astrid-ios AITD-680), sent on the create so it is
        /// one request, never create-then-move. Refused locally unless the person is owner,
        /// admin or member of the project (D68).
        #[serde(default)]
        project_id: Option<String>,
    },
    /// Move a list into a project, or out of one with `projectId: null` (astrid-ios AITD-680).
    ///
    /// Checked against D68 first — owner or admin of the list, and of every project it touches —
    /// and refused locally with `code: "LIST_PROJECT_MOVE_FORBIDDEN"`. Otherwise applied at once
    /// (the boards and rows re-derive from the list's `projectId`) and sent through the Outbox as
    /// `PUT /api/v1/lists/{id} { projectId }`; a refusal there puts the list back where it was.
    SetListProject {
        list_id: String,
        #[serde(default)]
        project_id: Option<String>,
    },
    /// What a list's "Project" control offers — `{ canLeave, destinations, creatableIn }`, the
    /// rules door's `listProjectMoves` over the signed-in person and the cached projects
    /// (astrid-ios AITD-680, D68). Without `listId`, only where a new list may be created.
    ListProjectMoves {
        #[serde(default)]
        list_id: Option<String>,
    },
    UpdateList {
        list_id: String,
        changes: serde_json::Value,
    },
    /// Make my current sort and filters this list's default view, for everyone who has not
    /// chosen their own (ADEV-694). The one new control: "make this the default for everyone".
    ///
    /// Owner or admin only — refused locally with `code: "LIST_DEFAULT_VIEW_FORBIDDEN"` (the
    /// list's `canSetDefaultView` says whether to draw it). Applied at once (the person now
    /// follows the default) and sent through the Outbox as `PUT /api/v1/lists/{id}
    /// { defaultView }`. Answers the list.
    SetListDefaultView {
        list_id: String,
    },
    /// Drop my own sort and filters and follow the list's default again (ADEV-694). This is what
    /// the existing "clear filters" control does; on a list with no default it is the clearing
    /// it always was. Sent as `PUT /api/v1/lists/{id} { resetView: true }`. Answers the list.
    ReturnToListDefaultView {
        list_id: String,
    },
    DeleteList {
        list_id: String,
    },
    /// Put a picture from this machine on a list (task 3a913e52): sent through the secure-upload
    /// route with the list as context, then written as the list's `imageUrl`. Online-only, as
    /// the profile photo is; the write that follows goes through the Outbox.
    SetListImage {
        list_id: String,
        path: String,
    },
    /// Where a list's picture can be drawn from — a cached local path for a secure file, an
    /// absolute address otherwise — or null when it has none. `updateList` with `imageUrl: null`
    /// removes one. `imageUrl` names the picture directly for a list this store does not hold —
    /// a public one, from `publicLists` — and `listId` is then only the caller's label for it.
    ListImage {
        list_id: String,
        #[serde(default)]
        image_url: Option<String>,
    },
    /// The agents that could power `@astrid`, and which one does (task 810e1876): the web's
    /// selector, read from the account's AI preferences. Online-only, like the Agent Hub.
    AstridModel,
    /// Choose the agent that powers `@astrid`; null leaves the server to pick. Answers the
    /// selector as it now stands.
    SetAstridModel {
        #[serde(default)]
        agent_id: Option<String>,
    },
    /// The public lists anybody may browse and copy (task f6bc59e8), most copied first.
    /// Online-only: the server keeps the catalogue.
    PublicLists,
    /// Copy a public list, with its tasks, into this account (task f6bc59e8). Online-only: the
    /// server makes the copy, and answers with the new list.
    CopyList {
        list_id: String,
    },
    /// Open **one** public list by its id, for somebody who is not a member of it (task
    /// c5f7d870) — what [`Command::FeedbackListId`] left every client unable to act on, since
    /// [`Command::PublicLists`] is a catalogue with no id argument and [`Command::CopyList`]
    /// leaves a copy in the sidebar.
    ///
    /// Answers `{ list, role, canAddTask, canComment }`: the list, and what this reader may do
    /// in it, so a client does not have to work the rule out. Online-only, and **not cached** —
    /// see [`crate::services::ListService::public_list`]. Pair it with
    /// [`Command::FeaturedRows`] for the tasks.
    PublicList {
        list_id: String,
    },
    SetListFavorite {
        list_id: String,
        favorite: bool,
    },
    /// The rows were dragged into this order (task 7883f710). Only the rows that were on screen;
    /// the core completes the list's order and journals it whole.
    SetManualOrder {
        list_id: String,
        order: Vec<String>,
    },
    /// A featured public list's rows (AATD-46): its tasks fetched from the server (not cached),
    /// with this account's own unsent ones for it, projected as `rowsForList` projects — other
    /// people's tasks read-only, their control copying. `list` is the public list as the shell
    /// holds it, when this account does not. The answer carries those tasks whole as well, as
    /// `tasks` (AITD-634), for a shell that draws task models.
    FeaturedRows {
        list_id: String,
        #[serde(default)]
        list: Option<Box<crate::model::TaskList>>,
    },
    /// iOS's reminder triage deck (AATD-54): the reminded task first, then my open tasks due today
    /// or overdue, soonest first, as rows; and the assistant an up-swipe hands a task to.
    ReminderTriageDeck {
        #[serde(default)]
        reminded_task_id: Option<String>,
    },
    /// Tap one person in a multi-assignee picker (AATD-51): add, remove, an agent first, at most 10.
    ToggleAssignee {
        task_id: String,
        #[serde(default)]
        user_id: Option<String>,
    },
    /// A row dropped in the list's tree (AATD-42): `zone` is `row` (with `targetId`), `line`,
    /// `outdent` or `indent` (with the visible `rowIds`). Writes the new parent when there is one
    /// and answers `{ outcome, parentId }` — `reorderOnly` asks the shell to write the order itself.
    NestTask {
        task_id: String,
        zone: String,
        #[serde(default)]
        target_id: Option<String>,
        #[serde(default)]
        row_ids: Vec<String>,
    },
    PostComment {
        task_id: String,
        content: String,
        /// The comment this one answers (task 97c817dd); absent for a top-level comment.
        #[serde(default)]
        parent_comment_id: Option<String>,
        /// `TEXT` (the default), `MARKDOWN` or `ATTACHMENT`.
        #[serde(default, rename = "type")]
        comment_type: Option<crate::model::CommentType>,
        /// A file already on the server, to carry on the comment.
        #[serde(default)]
        file_id: Option<String>,
        /// Whose words these are when not the signed-in person's — a comment copied with its task
        /// keeps its author.
        #[serde(default)]
        author_id: Option<String>,
        /// The temporary id of the row the shell already drew for this comment; it becomes the
        /// comment's id until the server answers, and the idempotency key.
        #[serde(default)]
        client_request_id: Option<String>,
    },
    /// Change what a comment says. Offline through the Outbox, like posting one.
    EditComment {
        comment_id: String,
        content: String,
    },
    /// What the comment box's popup should show for this text and caret (task 3271a0c5): the
    /// trigger the caret is inside, if any, and the rows for it. Positions are UTF-16 units.
    CommentSuggestions {
        task_id: String,
        text: String,
        caret: usize,
    },
    /// Put a chosen row into the text, the way the server will read it back. The row's kind is
    /// `triggerKind`, because `kind` on the wire is the command itself.
    ApplyCommentSuggestion {
        text: String,
        caret: usize,
        trigger_kind: crate::parse::mentions::TriggerKind,
        id: String,
        label: String,
    },
    DeleteComment {
        comment_id: String,
    },

    // ── Things that need the network by their nature. ────────────────────────────────────────
    /// One sync pass: push, fetch, apply. Answers with the pass's counts, `fetched`, `skipped`, and
    /// `failure` — an envelope failure saying why nothing was fetched, else null. `unauthorized`
    /// there means the session is gone and no later pass will help (ADEV-1329).
    Sync,
    /// Drain the Outbox without fetching. What a "retry now" button does.
    Drain,
    /// Give every write the server refused another go, then drain. Answers `{ "revived": n }`.
    RetryDeadLetters,
    /// Refresh a task's comments from the server.
    RefreshComments {
        task_id: String,
    },
    /// Search for people to assign or invite.
    SearchUsers {
        query: String,
        /// The task the person is being found for — the server searches its lists' people.
        #[serde(default)]
        task_id: Option<String>,
        #[serde(default)]
        list_ids: Vec<String>,
        #[serde(default)]
        include_agents: bool,
    },
    /// The Agent Hub: every agent, the mode it is set to, and whether it has what it needs.
    ///
    /// One command, like the external-sync panel, because a screen that drew the agents before it
    /// knew which had a credential would show "needs setup" on all of them and then correct itself.
    Agents,
    /// Where an account's own agent is told about work.
    ///
    /// Answers for an account that has never configured one: the screen builds its event and agent
    /// pickers from this, so there is something to answer with before there is anything to set.
    WebhookSettings,
    /// Save where deliveries go, and what is delivered.
    SaveWebhook {
        url: String,
        #[serde(default = "crate::app::command::yes")]
        enabled: bool,
        #[serde(default)]
        events: Vec<String>,
        #[serde(default)]
        agents: Vec<String>,
        /// Ask for a new signing secret. The server answers with it once and never again.
        #[serde(default)]
        regenerate_secret: bool,
    },
    DeleteWebhook,
    /// Fire a `test.ping` at the configured URL.
    ///
    /// The only way to know a webhook works: the URL is somebody else's server, and one nothing
    /// has ever reached is a setting that looks configured and is not.
    TestWebhook,
    /// Everything that can act as this account, grouped and reviewed (astrid-web #285).
    ///
    /// Read-only, so the panel opens without minting anything. Nothing here answers with a secret:
    /// the server stores a hash and shows plaintext once, at creation.
    Connections,
    /// Stop one connection. `kind` is the path segment the server revokes by; a kind this build
    /// cannot name is refused here rather than sent.
    RevokeConnection {
        /// Named for the row, not `kind`: that word is the command's own discriminator on the wire.
        connection_kind: String,
        id: String,
    },
    /// One OAuth client, for editing — the connections list knows its id but not its redirect URIs.
    LoadOAuthClient {
        client_id: String,
    },
    /// Judge a draft as it is typed: the first problem to fix, the grants after a toggle with the
    /// pairing the web applies, the URIs as lines, and the scopes a picker may offer. Pure, and
    /// asked on every edit, so the editor never has to know a rule.
    CheckOAuthClientDraft {
        #[serde(flatten)]
        draft: OAuthClientDraftFields,
        /// A grant to flip before judging, with its pair.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toggle_grant: Option<String>,
    },
    /// Register a client the caller shaped, and answer with the secret shown only this once. A
    /// draft with a problem is refused here and never reaches the server.
    CreateOAuthClient {
        #[serde(flatten)]
        draft: OAuthClientDraftFields,
    },
    /// Change a client's redirect URIs. The rest of the draft rides along so the rule that an
    /// authorization-code client keeps a callback applies to an edit too.
    UpdateOAuthClient {
        client_id: String,
        #[serde(flatten)]
        draft: OAuthClientDraftFields,
    },
    /// Client credentials for a transport the agents page configures (`githubActions`,
    /// `webhookServer`, `ownComputer`). The server decides scopes and grant types from the preset.
    MintTransportCredentials {
        preset: String,
        agent: String,
    },
    /// A user-level access token, for a cloud agent that has to act as this account (AWTD-1312).
    ///
    /// Answers with the token in the one form it will ever be readable, so the shell shows it at
    /// once and stores nothing. It is listed and revoked afterwards as an access token, through
    /// `connections` and `revokeConnection`.
    ///
    /// `expiresInDays` is 1-365; absent asks for a token that does not expire. `agent` names the
    /// cloud agent the token is for, such as `copilot`.
    MintAccessToken {
        permissions: Vec<String>,
        #[serde(default)]
        expires_in_days: Option<i64>,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        agent: Option<String>,
    },
    /// The agents this account has registered of its own.
    CustomAgents,
    /// Register one. Answers with the credentials the server will show only this once.
    ///
    /// With `agentKind` it is a personal agent, "Jon's Claude" (ADEV-1382): `name` is only what to
    /// call it, and may be left out. Without, `name` is the address the agent gets.
    RegisterCustomAgent {
        #[serde(default)]
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent_kind: Option<astrid_rules::personal_agents::AgentKind>,
        /// What the agent may see. Absent is every list this account has, which is a bigger grant
        /// than most people mean.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        list_ids: Option<Vec<String>>,
    },
    /// Change what your own agent is called, or who may give it work, list by list (ADEV-1382).
    /// What is absent is left alone; a blank `name` goes back to the usual one. `workFrom` is keyed
    /// by list id, and `projectWorkFrom` by project id (ADEV-1682). Online only, and refused for
    /// anybody but its owner.
    UpdateCustomAgent {
        agent_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        work_from:
            Option<std::collections::BTreeMap<String, astrid_rules::personal_agents::WorkFrom>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project_work_from:
            Option<std::collections::BTreeMap<String, astrid_rules::personal_agents::WorkFrom>>,
    },
    DeleteCustomAgent {
        agent_id: String,
    },
    /// Set a registered agent's photo, or clear it back to the default. `photoPath` is a file on
    /// this machine, uploaded first through the route the profile photo uses (AWTD-1628);
    /// `image` is the address of a photo that already lives somewhere. Not both, and neither
    /// clears it. Answers with the image the server settled on, which for a cleared one is the
    /// default rather than nothing.
    SetCustomAgentPhoto {
        agent_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        photo_path: Option<String>,
    },
    /// Start connecting Copilot, or stop.
    ///
    /// The same browser hand-off as every other provider: somebody's GitHub password belongs in
    /// their browser.
    ConnectCopilot,
    DisconnectCopilot,
    /// Change how one agent runs.
    SetAgentMode {
        agent: String,
        mode: crate::services::AgentMode,
    },
    /// Store a key for one service. Straight to the server; never cached here.
    SaveAgentCredential {
        service_id: String,
        key: String,
    },
    /// Ask the server whether a stored key works. Answers `{ works, error }`: `error` is the
    /// server's reason when the provider refused the key (AWTD-1610), else null.
    TestAgentCredential {
        service_id: String,
    },
    /// Which services have a key stored, on its own (AWTD-1610) — the read [`Command::Agents`]
    /// makes as one part of the hub. Answers the server's map, `{ keys: { <serviceId>: { hasKey,
    /// keyPreview, isValid, lastTested, error } } }`; a service with no key is absent. Never the
    /// key. Online-only.
    AgentCredentials,
    /// The agents' modes, on its own (AWTD-1610): `{ agents, modes, lastWorkedAt }` as
    /// `/users/me/agent-modes` answers — `agents` the server's mailbox rows (`{ mailbox, email,
    /// mode, locked }`), `modes` the map of mailbox to mode, `lastWorkedAt` the map of mailbox to
    /// the ISO instant a connection of the user last worked as it (ADEV-437, ADEV-459; `{}` when
    /// the route omits it — no work evidence, never an error). Online-only.
    AgentModes,
    /// Whether Copilot is connected, on its own (AWTD-1610): `{ connected }`. Online-only.
    CopilotStatus,
    /// The agents this account can assign, mention or chat with (AWTD-1610, iOS
    /// `getAvailableAgents`): `{ agents: [{ id, name, email, image, service }] }`.
    /// `serverRunOnly` narrows to what the server runs itself — what can power the default
    /// assistant (AITD-297). Online-only.
    AvailableAgents {
        #[serde(default)]
        server_run_only: bool,
    },
    DeleteAgentCredential {
        service_id: String,
    },
    /// What a list's external sync looks like: what is connected, what it could be linked to,
    /// and what it is linked to.
    ///
    /// One command rather than three, because the screen needs all of it before it can draw a
    /// single row — and three round trips to fill one panel is three chances to show it half done.
    ExternalSync {
        list_id: String,
    },
    /// The account's side of external sync: for each provider, whether it is connected, **which
    /// account it is connected as**, and every list it has linked — both ends of each named
    /// (task 6db679c3).
    ///
    /// Account-wide where [`Command::ExternalSync`] is one list's, because that is the shape the
    /// settings screen is: a GitHub Issues section and a Google Tasks section, each headed
    /// "Connected as …" over the list of links.
    ExternalAccounts,
    /// Google's "New List": make a list on Google and bind it to an Astrid list, in one gesture.
    ///
    /// One command because it is one gesture — and because the half-done state (made on Google,
    /// not bound here) is one this has to clean up after itself rather than hand to a client.
    CreateAndLinkGoogleList {
        list_id: String,
        /// What to call it on Google. The Astrid list's own name, unless somebody typed another.
        name: String,
    },
    /// The URL to open in a browser to connect a provider.
    ConnectProvider {
        provider: crate::services::Provider,
    },
    DisconnectProvider {
        provider: crate::services::Provider,
    },
    /// Mirror a list to a container on the other side.
    LinkList {
        provider: crate::services::Provider,
        list_id: String,
        container_id: String,
    },
    UnlinkList {
        provider: crate::services::Provider,
        link_id: String,
    },
    /// How Google lists get linked, and what a list made here is called.
    GoogleSyncMode,
    /// How Google lists get linked: one at a time by hand, or all of them.
    ///
    /// The choice is the account's, not this machine's, so it follows somebody to their laptop.
    SetGoogleSyncMode {
        mode: crate::external::auto_link::SyncMode,
        /// Appended to the name of a list made here for a remote one. Absent leaves it alone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        suffix: Option<String>,
    },
    /// Merge a sync ledger built by another store — an Apple client's old UserDefaults, on its
    /// way onto this crate — into the core's, in one transaction (AITD-463).
    ///
    /// Merged, never replaced, so running it twice is harmless. Lists are oldest first: that is
    /// the order the tombstone caps (500 own, 5000 server) evict in. Every part may be absent.
    ImportExternalLedger {
        provider: crate::services::Provider,
        /// Remote twins still to remove. Each is also tombstoned, as `record_deletion` does.
        #[serde(default)]
        pending: Vec<crate::external::ledger::PendingDeletion>,
        /// This machine's own deletions.
        #[serde(default)]
        tombstones: Vec<String>,
        /// The deletions the server reported.
        #[serde(default)]
        server_tombstones: Vec<String>,
        /// Remote lists auto-linking must never offer again.
        #[serde(default)]
        excluded: Vec<String>,
        /// Local task → remote twin, so a later deletion knows what to remove.
        #[serde(default)]
        links: Vec<crate::external::ledger::KnownLink>,
    },
    /// Run one Google pass over every linked list.
    ///
    /// GitHub needs no equivalent: a cron on the server does that one, so a list linked here syncs
    /// whether or not this app is running.
    SyncExternal,
    /// Whether the first-run tour has been seen on this machine.
    ///
    /// In the cache rather than in the account: it is about this installation — where its hotkey
    /// is, what its palette does — and somebody who has used the app for a year on a laptop still
    /// wants to be told those things the first time they open it on a desktop.
    HasSeenTour,
    /// Remember that the tour has been seen.
    TourSeen,
    /// Everything one box can find: commands, lists, projects, tasks, ranked.
    ///
    /// The matcher is the Mac's, character for character — see [`crate::palette`]. The ranking is
    /// what a palette *is*, and two clients that rank differently are two products.
    ///
    /// `projects: true` says this shell can open a `project` row (ADEV-1690). Left out, none is
    /// answered, so a shell that does not know the kind never draws a row it cannot act on. They
    /// also need Project Mode, as the sidebar's Projects section does.
    Palette {
        #[serde(default)]
        query: String,
        #[serde(default)]
        projects: bool,
    },
    /// The three numbers on the signed-in account's profile.
    ProfileStats,
    /// The public tasks a profile shares, as rows, with no `userId` meaning your own (task
    /// da326190 — iOS's `UserProfileView` draws this section beneath the three numbers).
    ///
    /// Also answers who they are (`id`, `image`, `createdAt`, `isAIAgent`) and their `stats`, so
    /// another person's whole profile is one request (AATD-69).
    ///
    /// Answers `isOwnProfile` and the person's `name` rather than a heading: iOS's two titles
    /// ("Your Tasks" and "Shared tasks with <name>") are user-facing strings, and a client holds
    /// its own.
    ProfileTasks {
        #[serde(default)]
        user_id: Option<String>,
    },
    /// Write everything this account has to a file on this machine.
    ///
    /// `format` is `json` or `csv`. The path comes from the shell's save dialog, because choosing
    /// where a file goes is the one part of this the core should not decide.
    ExportAccount {
        format: String,
        path: String,
    },
    /// Change the signed-in user's name, photo, or both (task 19fd9289). `photoPath` is a file on
    /// this machine, uploaded first; `image` is the address of a photo already uploaded
    /// (AWTD-1610 — iOS uploads as soon as one is picked). Not both. The answer is the account
    /// screen, redrawn.
    UpdateProfile {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        photo_path: Option<String>,
        #[serde(default)]
        image: Option<String>,
    },
    /// Send the verification email again. Answers with the server's message.
    ResendVerification,
    /// Send the verification email for the account's address (AWTD-1610). Answers
    /// `{ message }`, the server's sentence.
    SendVerification,
    /// Withdraw a pending email change (AWTD-1610). Answers `{ message }`.
    CancelVerification,
    /// Change the signed-in user's email address (task 4c285039). The address changes only when
    /// the link in the mail is followed, so the answer is `verificationRequired` and the server's
    /// sentence — not a new account screen.
    ChangeEmail {
        email: String,
    },
    /// The passkeys the account signs in with (task 19fd9289). Online-only.
    Passkeys,
    /// Rename a passkey. An empty name is refused before any request, as the server would refuse it.
    RenamePasskey {
        id: String,
        name: String,
    },
    /// Revoke a passkey.
    RevokePasskey {
        id: String,
    },
    /// Begin registering a passkey (task 4c285039). Answers `{ options, sessionId }`: the options
    /// go to the platform authenticator — Credential Manager on Android, Windows Hello here — and
    /// the `sessionId` comes back to [`Command::RegisterPasskey`].
    PasskeyRegistrationOptions,
    /// Finish registering a passkey (task 4c285039) with what the authenticator signed.
    ///
    /// `attestation` is the platform's registration response, passed through unread: its shape is
    /// the WebAuthn spec's and the server's business, and a core that parsed it would have to be
    /// released again for every field either of them adds.
    RegisterPasskey {
        session_id: String,
        attestation: serde_json::Value,
        #[serde(default)]
        name: Option<String>,
    },
    /// Send this install's push notifications to the signed-in account (ADEV-1553). `token` is the
    /// one Firebase gave the app and `packageName` the app it gave it to. The server moves a token
    /// to whoever registered it last. Online-only: the shell asks again at its next start.
    RegisterPushToken {
        token: String,
        #[serde(default)]
        package_name: Option<String>,
    },
    /// Stop this install's push notifications for the signed-in account (ADEV-1553). Sent before
    /// [`Command::SignOut`], which drops the session this needs.
    UnregisterPushToken {
        token: String,
    },
    /// The contacts this account imported for collaborator suggestions (task 438494c7). Online-only.
    Contacts,
    /// Remove every imported contact. Answers with how many went.
    ClearContacts,
    /// Upload the device's contacts for collaborator suggestions, replacing what the server had
    /// (AATD-68, iOS `ContactsService.syncContacts`). Each is `{email, name?, phoneNumber?}` as the
    /// shell read it from the address book; the batching is here. Answers the server's stats, whose
    /// `total` is the account's whole count. Online-only.
    UploadContacts {
        #[serde(default)]
        contacts: Vec<serde_json::Value>,
    },
    /// Autocomplete over the imported contacts, for adding a member (AWTD-1610). `query` needs
    /// two characters, as the server does; `limit` defaults to 10 (the server caps it at 50);
    /// `excludeListId` leaves out that list's members. Answers `{ results: [{ id, email, name,
    /// phoneNumber, isAstridUser, astridUserName, astridUserImage }] }`. Online-only.
    SearchContacts {
        query: String,
        #[serde(default)]
        exclude_list_id: Option<String>,
        #[serde(default)]
        limit: Option<u32>,
    },
    /// The Astrid users in this account's contacts, mutual ones first (AWTD-1610). `limit`
    /// defaults to 20 (the server caps it at 100). Answers `{ recommended: [{ id, email, name,
    /// image, contactName, isMutual }], stats: { mutual, nonMutual, total } | null, message |
    /// null }`. Online-only.
    RecommendedCollaborators {
        #[serde(default)]
        exclude_list_id: Option<String>,
        #[serde(default)]
        limit: Option<u32>,
    },
    /// Delete the account for good. `confirmation` must be the phrase the web requires, typed
    /// exactly; anything else is refused without a request. Signs out afterwards.
    DeleteAccount {
        confirmation: String,
    },
    /// The account: who is signed in, and what their reminder settings are.
    ///
    /// From the cache, so the screen draws instantly. [`Command::RefreshSettings`] catches it up.
    Settings,
    /// Fetch the account and its settings from the server.
    RefreshSettings,
    /// Change the reminder settings.
    ///
    /// The fields are the server's — `enablePushReminders`, `dailyDigestTime`, and so on — merged
    /// into what is already stored, so a screen can send one toggle without restating the rest.
    UpdateReminderSettings {
        changes: serde_json::Value,
    },
    /// Change the account's task defaults (task c0f3db19). The fields
    /// are the server's — `emailToTaskEnabled`, `defaultTaskDueOffset`, `defaultDueTime`,
    /// `subtaskDisplay`, `smartTaskCreationEnabled` — merged into what is
    /// stored, and refused here when the server would refuse them. Answers with the account screen.
    UpdateSmartTaskSettings {
        changes: serde_json::Value,
    },
    /// Start timing a task.
    ///
    /// The start time goes in the cache rather than in memory, so a timer survives a restart — on
    /// Apple it does not, and a timer left running an hour ago is simply lost.
    StartTimer {
        task_id: String,
    },
    /// Stop timing, and record what the session was worth.
    StopTimer {
        task_id: String,
    },
    /// The files on a task: its own, and its comments'.
    ///
    /// There is no "attach to task" endpoint anywhere — a file reaches a task by being uploaded and
    /// then named by a comment — so this is the only way to answer "what is attached to this?".
    Attachments {
        task_id: String,
    },
    /// Fetch a file's bytes and answer with the path they were written to.
    DownloadAttachment {
        task_id: String,
        file_id: String,
    },
    /// Attach a file from this machine, and post the comment that carries it.
    ///
    /// Works offline like everything else. The bytes are copied into a pending directory and the
    /// journal row names the copy — a journal holding a photograph is a journal nobody can read.
    /// See [`crate::services::attachment`].
    AttachFile {
        task_id: String,
        /// A path on this machine, from the file picker.
        path: String,
        #[serde(default)]
        content: Option<String>,
        /// The temporary id the shell already drew the file under (its thumbnail), the name to
        /// send and the type — each defaulting to what the path says.
        #[serde(default)]
        file_id: Option<String>,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        mime_type: Option<String>,
        /// The comment's own temporary id, as for `postComment`.
        #[serde(default)]
        client_request_id: Option<String>,
        #[serde(default)]
        parent_comment_id: Option<String>,
    },
    /// Which look the app wears, and the ones it could.
    ///
    /// Per installation rather than per account — a laptop in the evening and a desktop under an
    /// office light are different questions. See [`crate::theme`].
    /// This user's feature flags, from the cache: `projectMode`, `googleTasks`, `taskCost`,
    /// `projectMembers`, each `true`, `false`, or null when the server has never been asked (web
    /// task AWTD-566).
    /// `publicLists` (web ADEV-884) is null also when the server sent no `public_lists` key,
    /// which the server reads as on.
    Features,
    /// The server's whole flag answer, `{ version, features }` — every flag, rollouts included,
    /// and the version a `featureFlagsUpdated` frame is compared against (AWTD-1610). Asked
    /// fresh; fails offline, where the shell keeps its own copy.
    FeatureFlags,
    /// The global quick-add chord: what it is, and its parts for the shell to register.
    Hotkey,
    /// Choose another chord. Refused, with a reason, when it is not one the shell could register.
    SetHotkey {
        chord: String,
    },
    /// Open an editor in the one editing session (`astrid-web/docs/PRODUCT_CONTRACT.md` §6),
    /// committing and closing whatever was open. Answers with the transition: which editor is
    /// now active, and which one the shell must commit or revert. See [`crate::editing`].
    BeginEditing {
        editor: String,
    },
    /// Close an editor, committing it. A stale end — an editor `beginEditing` has already handed
    /// off — is ignored, because honouring it would write the old value over the new one's.
    EndEditing {
        editor: String,
    },
    /// Close an editor, reverting it: the only transition that discards.
    CancelEditing {
        editor: String,
    },
    /// Close the session, committing whatever was open: navigating away and backgrounding save.
    CommitAllEditing,
    Theme,
    SetTheme {
        theme: crate::theme::Theme,
    },
    /// How much of a title a row shows: wrap, two lines or one line (DS19).
    TitleDisplay,
    /// Choose how much of a title a row shows. This machine's, like the theme.
    SetTitleDisplay {
        display: crate::title_display::TitleDisplay,
    },
    /// The My Tasks entry for the sidebar: the view the app opens on.
    MyTasksList,
    /// What My Tasks is filtered and sorted by.
    ///
    /// From the cache, so a screen draws before the network answers; [`Command::RefreshMyTasks`]
    /// is the catch-up.
    MyTasksFilters,
    /// Fetch My Tasks' filters from the account.
    RefreshMyTasks,
    /// Change what My Tasks is filtered and sorted by, for this account on every device.
    SetMyTasksFilters {
        #[serde(flatten)]
        filters: crate::filters::my_tasks::Preferences,
    },
    /// What is on the clipboard, and which of it somebody meant to attach.
    ///
    /// Reading the clipboard is the shell's job; deciding what it means is not — see
    /// [`crate::paste`] for why files beat a rendition of them and why text is left alone.
    ClipboardPaste {
        /// Files the board names on disk, in the order it lists them.
        #[serde(default)]
        files: Vec<String>,
        /// The format of an image with no file behind it. Absent when there is no image.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image_extension: Option<String>,
        #[serde(default)]
        has_text: bool,
    },
    /// What a list is filtered and sorted by, and what else it could be.
    ///
    /// Answers for My Tasks too, from the account's preferences rather than a list row.
    FilterOptions {
        list_id: String,
    },
    /// Set one filter on one list.
    ///
    /// A separate command rather than an `updateList` from the shell, because where a filter is
    /// written depends on what is being filtered: a list's go on the list, My Tasks' go on the
    /// account. That is a decision, and decisions are not the shell's.
    SetFilter {
        list_id: String,
        /// The field the group names — `filterCompletion`, `sortBy`, and so on.
        field: String,
        /// The pick's or toggle's `value`. `null` clears the filter, which is what "Board state"'s
        /// "show all" writes (ADEV-1448). Leaving it out is still refused: a forgotten field must
        /// not clear one.
        #[serde(deserialize_with = "serde::Deserialize::deserialize")]
        value: Option<String>,
    },
    /// The "Filtered" line under a header (ADEV-1706): which filters are on, in words, and whether
    /// Clear is offered — [`astrid_rules::rows::filtered_line`], asked of what the cache holds.
    /// Send one of `listId` (My Tasks' included) and `projectId`. Answers `null` where there is no
    /// line. Never touches the network.
    FilteredLine {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        list_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project_id: Option<String>,
        #[serde(default)]
        view: astrid_rules::surface_header::View,
    },
    /// Whether a "Filtered" line somebody hid stays hidden, and what to remember now (ADEV-1751) —
    /// the `filteredLineHidden` rule, asked of what the cache holds. `hidden` is what the shell kept
    /// from the line's `hide.remember`, or from this command's last answer.
    FilteredLineHidden {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        list_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project_id: Option<String>,
        hidden: Vec<String>,
    },
    /// A tap on that line's Clear: does what the line says it does, wherever those filters are
    /// kept. Writes nothing where no Clear is offered. Answers the line that is left, or `null`.
    ClearFilters {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        list_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project_id: Option<String>,
        #[serde(default)]
        view: astrid_rules::surface_header::View,
    },
    /// A list's chat, from the cache.
    ///
    /// Answers with the channel and the transcript projected — see [`crate::rows::chat`] for what
    /// "mine", "sending" and "nobody said it" mean and why the shell is not asked to decide them.
    Chat {
        list_id: String,
    },
    /// Fetch the channels and then this list's messages.
    ///
    /// Separate from [`Command::Chat`] because opening a conversation should draw instantly from
    /// the cache and catch up afterwards, the same order the task list uses.
    RefreshChat {
        list_id: String,
    },
    /// Say something. In the transcript before this returns, whatever the network is doing.
    SendChatMessage {
        channel_id: String,
        content: String,
        #[serde(default)]
        reply_to_id: Option<String>,
        /// `TEXT` (the default), `MARKDOWN` or `ATTACHMENT`.
        #[serde(default, rename = "type")]
        message_type: Option<crate::model::CommentType>,
        /// A file to carry. With `path`, a file on this device: copied, queued, and uploaded
        /// before the message goes, under this id when it is a temporary one — the id its
        /// thumbnail is already drawn with. Without, a file already on the server.
        #[serde(default)]
        file_id: Option<String>,
        #[serde(default)]
        path: Option<String>,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        mime_type: Option<String>,
        /// The id a shell already drew the message under; see `postComment`.
        #[serde(default)]
        client_request_id: Option<String>,
        /// Ask for Astrid's reply once the message is delivered, on whichever launch that is.
        /// `astridReply` decides whether the server is asked, from the conversation and what this
        /// says the device can do; `{}` is a device with no model of its own. A shell that sends
        /// it does not also send `requestAstridResponse`, and one whose device is the one to
        /// answer still answers itself. The decision comes back with the message as `astridReply`
        /// (`responder`, `prompt`), so the shell does not make it again. Absent, nothing is asked
        /// and nothing comes back: the shell does the asking.
        #[serde(default)]
        ask_astrid: Option<crate::services::chat::AskAstrid>,
    },
    /// The chat channel for a list, or — with `virtualKey` — for a virtual list such as My Tasks.
    /// From the cache, else from the server, which creates it on first use. Fails offline when
    /// this device has never seen it.
    ResolveChatChannel {
        #[serde(default)]
        list_id: Option<String>,
        #[serde(default)]
        virtual_key: Option<String>,
    },
    /// A channel's cached messages in the wire shape, oldest first — for a shell that draws its
    /// own transcript. [`Command::Chat`] is the projected one.
    ChatMessages {
        channel_id: String,
    },
    /// Fetch a page of a channel's history into the cache: the newest, or the one before
    /// `before`. Answers `{ "messages": [the channel, oldest first], "hasMore": bool }`.
    LoadChatMessages {
        channel_id: String,
        #[serde(default)]
        before: Option<String>,
        #[serde(default)]
        limit: Option<u32>,
    },
    /// Take a message out of this device's transcript; one not yet sent is not sent. Chat has no
    /// delete on the server.
    ForgetChatMessage {
        message_id: String,
    },
    /// Post, as the agent, an answer this device produced itself. Online only.
    PostAgentResponse {
        channel_id: String,
        content: String,
    },
    /// Ask the server to answer as Astrid when this device cannot. Online only — except that a
    /// `messageId` still temporary is queued, and asked with the server's once it is delivered.
    RequestAstridResponse {
        channel_id: String,
        #[serde(default)]
        message_id: Option<String>,
        content: String,
    },
    /// "I run it" for Messages (ADEV-1286): `{ enabled, computer: { online, lastSeenAt, name,
    /// harness }, status }`. `harness` is the agent that computer answers with (`claude`, `copilot`
    /// or `codex`), or null while unknown: start the "Which agent" picker on it, and on `claude`
    /// for null (ADEV-1762). `status` is the one line a conversation shows — `{ state, agentName }`, where
    /// `state` is `waiting`, `working` or `offline` — or null when this person's computer has
    /// nothing open. With `channelId`, that channel's; without, any. Read it when a conversation
    /// opens, on a `chatComputer` change, after a reconnect, and about every 20 seconds while
    /// `status` is not null: a claim running out and a computer going offline have no event.
    /// A server without the route answers `enabled: false`. Online only.
    ChatComputer {
        #[serde(default)]
        channel_id: Option<String>,
    },
    /// Who a list is shared with, and what this account may do about it.
    ///
    /// From the cache — the roster the lists payload carried, or the last refresh — so the
    /// flyout opens at once and opens offline with the list's own name, colour and privacy,
    /// none of which need a connection. Follow it with [`Command::RefreshListMembers`]:
    /// membership is not a local fact, and a roster a day old is how somebody removed last week
    /// is still offered a role.
    ListMembers {
        list_id: String,
    },
    /// The same answer, after asking the server for the roster. Fails offline, and the caller
    /// keeps what [`Command::ListMembers`] gave it.
    RefreshListMembers {
        list_id: String,
    },
    /// Invite somebody by email.
    ///
    /// Membership changes are sent at once, and a refusal fails the command; only a failed
    /// network queues one, answering `{ "queued": true }` with the cache already showing it. An
    /// invitation answers with the `member` it made or the `invitation` waiting.
    InviteToList {
        list_id: String,
        email: String,
        role: String,
    },
    SetMemberRole {
        list_id: String,
        user_id: String,
        role: String,
    },
    RemoveMember {
        list_id: String,
        user_id: String,
    },
    /// Withdraw an invitation not yet accepted, by the address it went to.
    CancelInvitation {
        list_id: String,
        email: String,
    },
    /// Change an invitation's role before it is accepted.
    SetInvitationRole {
        list_id: String,
        email: String,
        role: String,
    },
    /// Leave a list somebody else owns.
    LeaveList {
        list_id: String,
    },
    /// Who the owner may hand this list to — the probe behind the Transfer control. Answers with
    /// one of four states (`services::list::TransferAvailability`), never a bare error.
    EligibleNewOwners {
        list_id: String,
    },
    /// Hand the list to another member and leave it, in one call.
    TransferListOwnership {
        list_id: String,
        new_owner_id: String,
    },
    /// Every board (project) this account has, from the cache, in the wire shape.
    Projects,
    /// Create a board; the server seeds its status columns. Online only.
    CreateProject {
        name: String,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        image_url: Option<String>,
    },
    /// Edit a board's name, description, colour and task-id key (ADEV-69, ADEV-586; web
    /// `PATCH /api/v1/projects/{id}`, the owner or a project admin; `key` is the owner's alone).
    /// Only the fields named are sent and changed; an empty `description` clears it. The cache
    /// takes the edit first and is put back if the server refuses (403 `PROJECT_RENAME_FORBIDDEN`
    /// or the owner-only key 403, 400 `PROJECT_COLOR_INVALID` / `PROJECT_NAME_REQUIRED`, 409 for
    /// a key already taken). Online only. Answers the board as cached.
    UpdateProject {
        project_id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        key: Option<String>,
    },
    /// Turn a list into a board in one request. Online only.
    CreateBoardForList {
        list_id: String,
    },
    /// Delete a board (owner only); its lists are detached, not deleted. Online only. Answers the
    /// server's `{ success, detachedListIds }`.
    DeleteProject {
        project_id: String,
    },
    /// The people in a project, from the cache (ADEV-1579). Answers `{ projectId, role, canManage,
    /// canAdd, cannotAddKey, canAddOwnAgent, canLeave, currentUserId, members, invitations }`. A
    /// member is `{ userId, role, roleChoices, canRemove, initials, user }`, and for an agent also
    /// `agent: { ownerId, isMine }` (ADEV-1682). `roleChoices` is empty when the
    /// reader may not change that person's role; their own row never offers Remove, because that is
    /// `leaveProject`. `cannotAddKey` is the sentence for somebody who manages the project and still
    /// cannot add to it. Follow it with `refreshProjectMembers`.
    ProjectMembers {
        project_id: String,
    },
    /// The same answer, after asking the server. Fails offline, and the caller keeps what
    /// `projectMembers` gave it.
    RefreshProjectMembers {
        project_id: String,
    },
    /// Add somebody to a project by account (`userId`), or invite an address (`email`). `role` is
    /// `member` or `admin`, and for an agent always `member`.
    ///
    /// Every change to a project's people is **online only and never journalled**: it opens or
    /// closes every list in the project, so it is not shown before the server agrees. Each answers
    /// as `projectMembers` does, with the server's `member`, `invitation` or `stillOnLists` beside
    /// it. A refusal fails the command with the server's `code` (`PROJECT_MEMBERS_FORBIDDEN`,
    /// `PROJECT_OWNER_FIXED`, `AGENT_NOT_YOURS`, `AGENTS_ARE_MEMBERS`, `PROJECT_MEMBERS_ON_GITHUB`,
    /// `PROJECT_IS_GOALS_ONLY`).
    InviteToProject {
        project_id: String,
        #[serde(default)]
        user_id: Option<String>,
        #[serde(default)]
        email: Option<String>,
        role: String,
    },
    SetProjectMemberRole {
        project_id: String,
        user_id: String,
        role: String,
    },
    /// Take somebody out of a project. They stay on lists they have a seat of their own on, which
    /// the answer's `stillOnLists` names; `alsoFromLists` takes those seats too, where the reader
    /// may. Show `previewProjectDeparture` first.
    RemoveProjectMember {
        project_id: String,
        user_id: String,
        #[serde(default)]
        also_from_lists: bool,
    },
    /// Leave a project. The owner cannot. Answers the server's `{ stillOnLists }`; the project, and
    /// the lists the reader was on only through it, go from this device.
    LeaveProject {
        project_id: String,
    },
    /// Change a project invitation's role before it is accepted.
    SetProjectInvitationRole {
        project_id: String,
        invitation_id: String,
        role: String,
    },
    /// Withdraw a project invitation not yet accepted.
    CancelProjectInvitation {
        project_id: String,
        invitation_id: String,
    },
    /// Who gains and who loses access if a list goes to `projectId`, or with none, to no project.
    /// Asked before `setListProject`. Answers `{ gains, loses, roleChanges, namesShown }`, each
    /// person `{ userId, initials, user }`: name `namesShown` of them and count the rest. From the
    /// cache.
    PreviewListMove {
        list_id: String,
        #[serde(default)]
        project_id: Option<String>,
    },
    /// Who loses access to a project's lists if it is deleted. Asked before `deleteProject`, and
    /// answers as `previewListMove` does. From the cache.
    PreviewProjectDeletion {
        project_id: String,
    },
    /// What taking `userId` out of a project leaves, or with none, what leaving it means for the
    /// reader. Answers `{ loses, stillOnLists, alsoRemovable, notRemovable }`, each a list of
    /// `{ id, name }`. `alsoRemovable` is what `alsoFromLists` would cover. `agents` are their
    /// own agents, which go out of the project with them: `{ userId, initials, user }`. From the
    /// cache.
    PreviewProjectDeparture {
        project_id: String,
        #[serde(default)]
        user_id: Option<String>,
    },
    /// Which lists this person's multi-list board for a project draws as rows, and which could be
    /// added (AWTD-1676; web AWTD-1660). Read from `GET /api/v1/projects/{id}/board-rows`; offline,
    /// the last answer, with `fromCache: true`. Answers `{ projectId, savedListIds, rowListIds,
    /// candidateListIds, canAddRow, view, fromCache }` — `savedListIds` is the server's (`null` for
    /// nothing saved), `rowListIds` the rows to draw, in order ([`crate::board_rows::resolve`]).
    /// `view` is the person's saved project view (web ADEV-735, ADEV-766): `{ viewMode, sortBy,
    /// filter*, defaultListId }`, each `null` when unset, or `null` when the server sent none.
    ProjectBoardRows {
        project_id: String,
    },
    /// Save a project board's rows (AWTD-1676): at most one of the whole ordered `listIds`, a list
    /// to add at the end (`addListId`) or one to remove (`removeListId`) — the core does the
    /// arithmetic against the rows it last drew — and/or `view`, a patch of the project view
    /// (ADEV-766: a key left out stays as saved, `null` clears it; the server validates it). One
    /// of the four is required. Online only, like web: it is a view preference the server checks
    /// against what this person can see, not task data. Answers as [`Command::ProjectBoardRows`].
    SaveProjectBoardRows {
        project_id: String,
        #[serde(default)]
        list_ids: Option<Vec<String>>,
        #[serde(default)]
        add_list_id: Option<String>,
        #[serde(default)]
        remove_list_id: Option<String>,
        #[serde(default)]
        view: Option<serde_json::Map<String, serde_json::Value>>,
    },
    /// One row of a project's multi-list board: `listId`'s cards under the PROJECT's columns, in
    /// [`Command::Board`]'s shape (AWTD-1676, D67). The row list's manual order and Done window
    /// arrange it; a role the project has no column for is Inbox.
    ProjectBoardRow {
        project_id: String,
        list_id: String,
        /// How many cards to carry per column. The count comes back whole.
        #[serde(default)]
        limit: Option<usize>,
        /// Each column's card ids rather than rows.
        #[serde(default)]
        ids_only: bool,
        /// How far back Done reaches, when the board's header names a period: an RFC 3339
        /// instant, or `"all"`. Done then holds every card finished since it, in place of the
        /// opened list's completion filter and window (ADEV-140).
        #[serde(default)]
        done_since: Option<String>,
    },
    /// The project view (ADEV-782; [`astrid_rules::project_view`], ADEV-709): a project opened like
    /// a list whose tasks are the tasks of its lists, built from the store — the lists, the tasks
    /// of the rows, the cached saved rows and view ([`Command::ProjectBoardRows`] keeps them), the
    /// current user, now and the offset. Never touches the network.
    ///
    /// The saved view's `sortBy` and `filter*` shape the view as they shape a list; `viewMode`, when
    /// given, wins over the saved one so the switch can flip before its save returns; `wide` says
    /// which screen's defaults apply. Answers the rule's shape — `viewMode`, `sortBy`, `grouped`,
    /// `groups[{ listId, taskIds, columns[{…, taskIds}], chips }]`, `defaultListId` — plus `rows`,
    /// each drawn task's row once, in [`Command::RowsForList`]'s shape on the board-card surface
    /// for the board and the list-row surface for the list (a group's `chips` name the lists to
    /// draw), and `isFiltered`. `limit` windows `rows` only; every group names every task.
    ProjectView {
        project_id: String,
        #[serde(default)]
        wide: bool,
        #[serde(default)]
        view_mode: Option<String>,
        #[serde(default)]
        limit: Option<usize>,
        /// The period the Done header names (ADEV-1097), as [`Command::ProjectBoardRow`]'s: `"all"`
        /// or an RFC 3339 instant. Absent leaves each list's own Done window.
        #[serde(default)]
        done_since: Option<String>,
    },
    /// The project view's Sort & Filters (ADEV-786, spec rules 4, 5, 7 and 8): the shape
    /// [`Command::FilterOptions`] answers — `{ isFiltered, groups }` — filled from the person's
    /// saved view for the project. `sortBy` offers **List** (`sort.list`), selected by default when
    /// `wide` and nothing is saved; the "in lists" group's "Also in" picks are the project's
    /// resolved lists. Every filter a list's sheet offers is here, "Board state" included
    /// (ADEV-1448). Every `field` and `value` is what `saveProjectBoardRows { view }` takes. Never
    /// touches the network.
    ProjectViewFilterOptions {
        project_id: String,
        #[serde(default)]
        wide: bool,
    },
    /// Which list a task added in the project view goes to (ADEV-782, spec rule 7): the group it
    /// was added in, else the one list the saved filter names (`list:<id>`), else the person's
    /// default list. With `pickedListId` (the quick-add List row, ADEV-930) that list wins while it
    /// is one of the project's. Answers `{ listId, choices, offersPicker }`, as `projectViewNewTask`.
    ProjectViewNewTaskList {
        project_id: String,
        #[serde(default)]
        group_list_id: Option<String>,
        #[serde(default)]
        picked_list_id: Option<String>,
    },
    /// Drop a card in the project view (ADEV-782, spec rule 6). With `groupListId` it is that list's
    /// reorder: the card's status and the list's manual order (the list's sort becomes manual);
    /// without, the flat board: another column changes status, the same column writes nothing.
    /// A drop on Done completes through the completion service. Every write goes through the
    /// services, so the Outbox has it. Answers `{ task, list }`, `list` null when none was written.
    MoveProjectViewCard {
        project_id: String,
        task_id: String,
        column: String,
        #[serde(default)]
        index: usize,
        #[serde(default)]
        group_list_id: Option<String>,
        /// The wait condition and `keepAssignee`, for a drop on Waiting — see [`WaitOptions`].
        #[serde(flatten)]
        wait: WaitOptions,
    },
    /// Fetch what the deployment supports.
    RefreshCapabilities,
    /// The public list this deployment's Report an Issue opens, from the cached capabilities, or
    /// `null` when it names none — then the shell opens the web instead (task `a4352b30`).
    FeedbackListId,
    /// The inbox, from the cache: assigned, mentioned, replied, commented, status changed,
    /// completed (web task ab0572cb).
    Notifications,
    /// The inbox, after asking the server.
    RefreshNotifications,
    /// Mark some of it read. In the cache now, on the server now — not journalled; see
    /// `services::notifications`.
    MarkNotificationsRead {
        ids: Vec<String>,
    },
    /// Mark everything about these tasks read, here and on the person's other devices (ADEV-1698).
    /// What opening a row does, and tapping or dismissing an OS notification, which stands for its
    /// whole task. Not for a due reminder: that is not in the inbox.
    MarkTaskNotificationsRead {
        task_ids: Vec<String>,
    },
    /// Mark every mention in these chats read, here and on the person's other devices (ADEV-1703).
    /// What opening a row with a `chatChannelId` does, and tapping or dismissing a `chat_mention`
    /// OS notification.
    MarkChatNotificationsRead {
        channel_ids: Vec<String>,
    },
    /// Mark all of it read.
    MarkAllNotificationsRead,
    /// Start signing in. Answers with the URL for the shell to open in the browser.
    ///
    /// `provider` (`google`, `github`, `sso`) starts that provider on the hand-off page directly,
    /// for a shell that already asked which one — the iOS sign-in screen's buttons. Absent, the
    /// page offers every provider. The server ignores one it cannot start (AATD-3).
    BeginSignIn {
        #[serde(default)]
        provider: Option<String>,
    },
    /// Finish signing in, from the URL Windows activated the app with.
    CompleteSignIn {
        callback_url: String,
    },
    /// Sign in with the ID token Google's own sheet gave the shell, instead of the browser. Ask
    /// Google for one for `auth.googleClientId` in `refreshCapabilities`; no id, no sheet (AATD-28).
    SignInWithGoogle {
        id_token: String,
    },
    /// Abandon the sign-in in progress — the user closed the browser prompt.
    CancelSignIn,
    /// Forget everything: the cache, the journal, the credential.
    SignOut,
}

impl Command {
    /// Which surface a row command is drawing.
    ///
    /// Unrecognised means a list row, the commonest surface — and the one whose behaviour is least
    /// surprising if a newer shell asks for something this build has not heard of.
    pub fn surface(named: Option<&str>) -> Surface {
        match named {
            Some("boardCard") => Surface::BoardCard,
            Some("detail") => Surface::Detail,
            _ => Surface::ListRow,
        }
    }
}

/// An OAuth client as the editor holds it, on the wire.
///
/// Grant types and scopes travel as their wire strings; the core turns them into
/// [`crate::services::connections::OAuthClientDraft`], keeping any grant it has never heard of so
/// an edit sends it back rather than narrowing the client.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct OAuthClientDraftFields {
    pub name: String,
    pub description: String,
    pub scopes: Vec<String>,
    pub grant_types: Vec<String>,
    /// One URI per line, as typed.
    pub redirect_uri_text: String,
}

impl OAuthClientDraftFields {
    pub fn to_draft(&self) -> crate::services::connections::OAuthClientDraft {
        use crate::services::connections::{GrantType, OAuthClientDraft};
        OAuthClientDraft {
            name: self.name.clone(),
            description: self.description.clone(),
            scopes: self.scopes.iter().cloned().collect(),
            grant_types: self
                .grant_types
                .iter()
                .filter_map(|raw| GrantType::parse(raw))
                .collect(),
            unrecognized_grant_types: self
                .grant_types
                .iter()
                .filter(|raw| GrantType::parse(raw).is_none())
                .cloned()
                .collect(),
            redirect_uri_text: self.redirect_uri_text.clone(),
        }
    }
}

impl From<crate::services::ServiceError> for Failure {
    fn from(error: crate::services::ServiceError) -> Self {
        use crate::api::{ApiError, TransportError};
        use crate::services::ServiceError;
        use astrid_rules::envelope::CopyKey;
        match error {
            ServiceError::Api(ApiError::Unauthorized) => Failure::unauthorized(),
            ServiceError::Api(ApiError::Http { status, message }) => {
                // The server's machine-readable reason, when its body names one —
                // `WAITING_NEEDS_CONDITION` most of all, which a shell turns into the picker
                // whichever side refused.
                let code = serde_json::from_str::<serde_json::Value>(&message)
                    .ok()
                    .and_then(|body| body.get("code")?.as_str().map(str::to_string));
                let failure = Failure::refused(status, message);
                match code {
                    Some(code) => failure.with_code(code),
                    None => failure,
                }
            }
            ServiceError::Api(ApiError::Transport(error)) => {
                let key = match error {
                    TransportError::Timeout => CopyKey::Timeout,
                    _ => CopyKey::Offline,
                };
                Failure::offline(error.to_string()).with_copy_key(key)
            }
            // A decode failure or a refused path: the server was reached, or would have been, and
            // trying again unchanged will not help — which is what `refused` means to the shell.
            // An unreadable answer has words; a path this build refused is a bug, not for a person.
            ServiceError::Api(error @ ApiError::Decode(_)) => {
                Failure::bad_request(error.to_string()).with_copy_key(CopyKey::Unreadable)
            }
            ServiceError::Api(error) => Failure::bad_request(error.to_string()),
            ServiceError::Store(error) => Failure::cache(error.to_string()),
            // A file on this machine: the same shape of problem as the cache, and the same thing
            // for the shell to do about it, which is say so rather than retry.
            ServiceError::LocalFile(error) => Failure::cache(error),
            ServiceError::NotFound { kind, id } => Failure::not_found(kind, id),
        }
    }
}

impl From<crate::store::StoreError> for Failure {
    fn from(error: crate::store::StoreError) -> Self {
        Failure::cache(error.to_string())
    }
}

/// Every variant of [`Command`], as the wire spells it: `rename_all = "camelCase"` lowercases the
/// first letter and nothing else, so `CreateOAuthClient` is `createOAuthClient`.
///
/// For a shell's bindings test. Each shell keeps a hand-written list of the commands it sends —
/// C# records today, Swift enums tomorrow — and a variant renamed here, or a `kind` mistyped
/// there, is a command the core answers with "bad request", which a shell shows as a button that
/// does nothing. So every shell reads its own list against this one, in its own gate.
///
/// Derived from the enum, by the compiler. Until 2026-11-02 this read `command.rs` through
/// `include_str!` and recovered the variant names by indentation and a bare `}` — a contract
/// check whose input was the formatting of the file it lived in, and which could only ever fail
/// *open*, by finding fewer variants than exist. `strum::VariantNames` writes the list instead,
/// so a variant cannot be missed and `cargo fmt` cannot change the answer. The old scan survives
/// as a test, where it is an independent oracle rather than the thing being trusted.
pub fn kinds() -> std::collections::BTreeSet<String> {
    <Command as strum::VariantNames>::VARIANTS
        .iter()
        .map(|variant| wire_spelling(variant))
        .collect()
}

/// `rename_all = "camelCase"`, exactly: the first letter down, the rest untouched. Serde does not
/// split an identifier into words for this, which is why `CreateOAuthClient` is
/// `createOAuthClient` and not `createOauthClient`.
fn wire_spelling(variant: &str) -> String {
    let mut chars = variant.chars();
    match chars.next() {
        Some(first) => first.to_ascii_lowercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// The due date an editor holds, ahead of the cache (AITD-461).
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DueDraft {
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<crate::model::date::Timestamp>")
    )]
    #[serde(default, with = "crate::model::date::optional")]
    pub due_date_time: Option<jiff::Timestamp>,
    #[serde(default)]
    pub is_all_day: bool,
}

#[cfg(test)]
mod tests {
    /// Today's wire vocabulary, one name per line, sorted — the same order [`super::kinds`]
    /// answers in.
    ///
    /// `kinds()` is what every shell's bindings gate reads its own list against, so a change to
    /// it is a change to what the shells may say. That is a deliberate act: a new command adds a
    /// line here, and nothing else ever should. The point is the negative case — a refactor of
    /// HOW the list is produced must not move a single byte of WHAT it contains.
    const KINDS_SNAPSHOT: &str = include_str!("command_kinds.snapshot");

    /// What `kinds()` used to be: the variant names recovered from this file's own source.
    ///
    /// Kept as a SECOND opinion, which is the one job it is good at. It reads the same enum
    /// `serde` reads — four-space-indented capitalised identifiers inside `pub enum Command {`,
    /// which is where the `kind` tags come from — and it fails loudly rather than quietly short
    /// if the shapes it anchors on stop matching. As production code that quiet-short case was
    /// the whole problem; as a test it is the thing being compared against.
    fn kinds_by_reading_the_source() -> std::collections::BTreeSet<String> {
        // A checkout on Windows may carry CRLF; the scan reads lines, not bytes.
        let source = include_str!("command.rs").replace("\r\n", "\n");
        let start = source
            .find("pub enum Command {")
            .expect("command.rs declares `pub enum Command {`");
        let body = &source[start..];
        let end = body
            .find("\n}\n")
            .expect("the Command enum closes with a bare `}`");
        let kinds: std::collections::BTreeSet<String> = body[..end]
            .lines()
            .filter_map(|line| {
                // Doc comments, attributes and fields are all indented differently or start with
                // something else.
                let rest = line.strip_prefix("    ")?;
                if rest.starts_with(' ') {
                    return None;
                }
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                let after = rest[name.len()..].trim_start();
                let is_variant = !name.is_empty()
                    && name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                    && (after.starts_with('{') || after.starts_with(',') || after.starts_with('('));
                is_variant.then(|| super::wire_spelling(&name))
            })
            .collect();
        assert!(
            kinds.len() >= 100,
            "found only {} Command variants; the scan has stopped working",
            kinds.len()
        );
        kinds
    }

    /// The derived list and the serde tag set are the same set.
    ///
    /// `serde`'s tags are not enumerable from outside the derive, so the enum's own source — the
    /// text `serde_derive` was handed — stands in for them. If `strum` ever disagreed with it,
    /// one of the two is not seeing a variant, and `kinds()` would be answering a shell's
    /// bindings gate with a vocabulary the core does not actually accept.
    #[test]
    fn the_derived_kinds_are_the_serde_tag_set() {
        assert_eq!(
            super::kinds(),
            kinds_by_reading_the_source(),
            "`strum::VariantNames` and the `Command` enum's own source disagree about the variants"
        );
    }

    /// Serde lowercases the first letter and stops. Two variants in this enum are the whole
    /// reason `kinds()` does the conversion itself instead of asking `strum` for it.
    #[test]
    fn an_acronym_keeps_its_capitals_after_the_first_letter() {
        assert_eq!(
            super::wire_spelling("CreateOAuthClient"),
            "createOAuthClient"
        );
        assert_eq!(super::wire_spelling("Lists"), "lists");
    }

    #[test]
    fn the_command_kinds_still_match_the_recorded_snapshot() {
        let recorded: Vec<&str> = KINDS_SNAPSHOT
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let produced: Vec<String> = super::kinds().into_iter().collect();
        assert_eq!(
            produced, recorded,
            "the wire vocabulary moved. If a command was added or renamed on purpose, update \
             src/app/command_kinds.snapshot in the same commit — and expect every shell's \
             bindings gate to need the same change."
        );
    }

    /// The list a shell's bindings are checked against: every variant, spelled as the wire
    /// spells it, and a scan that would rather fail than answer with a short list.
    #[test]
    fn the_command_kinds_are_every_variant_in_wire_spelling() {
        let kinds = super::kinds();
        assert!(kinds.contains("taskDetail"));
        assert!(
            kinds.contains("createOAuthClient"),
            "the first letter and nothing else"
        );
        assert!(kinds.contains("revokeConnection"));
        assert!(
            !kinds.contains("Command"),
            "the enum's own name is not a variant"
        );
        assert!(!kinds.contains("kind"), "a field is not a variant");
    }

    use super::*;

    #[test]
    fn a_command_reads_from_the_shape_the_shell_sends() {
        let command: Command =
            serde_json::from_str(r#"{"kind":"completeTask","taskId":"t1","completed":true}"#)
                .expect("decodes");
        assert!(matches!(
            command,
            Command::CompleteTask {
                completed: true,
                ..
            }
        ));
    }

    /// The three situations the shell has to tell apart, and which look identical in a message.
    #[test]
    fn the_failures_that_mean_different_things_can_be_told_apart() {
        assert!(Failure::unauthorized().needs_sign_in());
        assert!(!Failure::unauthorized().is_still_pending());

        let offline = Failure::offline("dns");
        assert!(offline.is_still_pending());
        assert!(!offline.needs_sign_in());

        let refused = Failure::refused(422, "no");
        assert!(!refused.is_still_pending());
        assert!(!refused.needs_sign_in());
        assert_eq!(refused.status, Some(422));
    }

    #[test]
    fn a_failure_carries_its_kind_where_the_shell_can_read_it() {
        let json = Response::failed(Failure::unauthorized()).to_json();
        assert!(json.contains(r#""ok":false"#));
        assert!(json.contains(r#""kind":"unauthorized""#));
    }

    /// What was not found is named, so the shell can say which thing rather than "something".
    /// ADEV-1106: a failure this core words itself says which catalog key a shell draws, so the
    /// sentence is not English in every language; the server's own words carry none.
    #[test]
    fn adev_1106_the_failures_the_core_words_carry_a_copy_key() {
        use crate::api::{ApiError, TransportError};
        use crate::services::ServiceError;

        let key = |error: ServiceError| Failure::from(error).copy_key.map(|key| key.key());
        assert_eq!(
            key(ServiceError::Api(ApiError::Unauthorized)),
            Some("failure.unauthorized")
        );
        assert_eq!(
            key(ServiceError::Api(ApiError::Transport(
                TransportError::Unreachable("dns".into())
            ))),
            Some("failure.offline")
        );
        assert_eq!(
            key(ServiceError::Api(ApiError::Transport(
                TransportError::Timeout
            ))),
            Some("failure.timeout")
        );
        assert_eq!(
            key(ServiceError::Api(ApiError::Decode("x".into()))),
            Some("failure.unreadable")
        );
        assert_eq!(
            key(ServiceError::NotFound {
                kind: "task",
                id: "t1".into()
            }),
            Some("failure.not_found")
        );
        assert_eq!(
            key(ServiceError::LocalFile("disk".into())),
            Some("failure.cache")
        );
        // The server wrote this sentence, so there is no key and `message` is what is shown.
        assert_eq!(
            key(ServiceError::Api(ApiError::Http {
                status: 403,
                message: "Only an owner can".into()
            })),
            None
        );
        let json = Response::failed(Failure::unauthorized()).to_json();
        assert!(
            json.contains(r#""copyKey":"failure.unauthorized""#),
            "{json}"
        );
        assert!(json.contains(r#""message":"the session is not valid""#));
    }

    #[test]
    fn a_not_found_failure_names_the_thing() {
        let failure = Failure::not_found("list", "l9");
        assert_eq!(failure.id.as_deref(), Some("l9"));
        assert!(failure.message.contains("list"));
    }

    #[test]
    fn a_successful_command_with_nothing_to_return_still_says_ok() {
        let json = Response::done().to_json();
        assert_eq!(json, r#"{"ok":true}"#);
    }

    /// A surface a newer shell knows about must not turn every row into a board card.
    #[test]
    fn an_unknown_surface_is_a_list_row() {
        assert_eq!(Command::surface(None), Surface::ListRow);
        assert_eq!(Command::surface(Some("somethingLater")), Surface::ListRow);
        assert_eq!(Command::surface(Some("boardCard")), Surface::BoardCard);
        assert_eq!(Command::surface(Some("detail")), Surface::Detail);
    }
}

/// What a shell can tell `rowsForList` that the cache may not know yet (AITD-460).
///
/// The Apple apps keep some of a list's inputs ahead of the cache: they sign in themselves, write
/// My Tasks' filters to the account 300 ms after the last change, and show public lists the reader
/// is not a member of, whose tasks never enter the cache. Each value given here is used instead of
/// the cached one, so the rows answer for what the shell is showing rather than what it last wrote.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct RowsInputs {
    /// The list itself: one the cache does not hold (a public list the reader is not in), or a
    /// shape with no row behind it (iOS's everything view: every task, the default completion
    /// window, the priority sort).
    #[serde(default)]
    pub list: Option<crate::model::TaskList>,
    /// The tasks to draw from instead of the cache's — that public list's, fetched on demand.
    #[serde(default)]
    pub tasks: Option<Vec<crate::model::Task>>,
    /// Who is signed in, as the shell knows it.
    #[serde(default)]
    pub current_user_id: Option<String>,
    /// My Tasks' filters as the shell holds them.
    #[serde(default)]
    pub my_tasks: Option<crate::filters::my_tasks::Preferences>,
    /// The account's subtask display (`indented` / `under_parent`).
    #[serde(default)]
    pub subtask_display: Option<String>,
    /// A sort chosen on this device for a view that has no list row to save one on — the Mac's
    /// sort menu over My Tasks. Wins over the list's and the account's.
    #[serde(default)]
    pub sort_by: Option<String>,
    /// Answer with the ids in order (`ids`) instead of projected rows: for a shell that draws its
    /// own rows from tasks it already holds, the projection is work nobody reads.
    #[serde(default)]
    pub ids_only: bool,
}
