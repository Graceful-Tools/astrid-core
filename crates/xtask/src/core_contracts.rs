//! Fixtures generated FROM this crate: the core-first contracts.
//!
//! Every shared rule is defined in core (ADEV-1797). These fixtures are generated here by sending
//! each case through the rules door (`astrid_rules::rules::run_json`, the very function the
//! WebAssembly build exports as `runJson`) and recording the answer. Web copies these files, and
//! its TypeScript mirror (where it keeps one) must answer every case the same. The other fixtures
//! in `contracts/fixtures/` are still generated in astrid-web and copied here: the wire ones,
//! which stay there, and the rule ones whose generator has not moved yet (`contracts/README.md`).
//!
//! Each case also carries an `expect`: the part of the answer a person wrote down. Generation
//! fails when the rule answers otherwise, so a regenerated fixture cannot quietly record a
//! regression as the new truth.

mod board_and_controls;

use serde_json::{json, Value};
use std::path::Path;

use crate::list_rule_fixtures::{
    filters_fixture, manual_order_fixture, my_tasks_fixture, reminders_fixture, repeating_fixture,
};
use crate::text_fixtures;

/// The fixtures this repository generates, which `check-contracts` does not expect astrid-web to
/// generate. Most come from [`generate_all`]; `repeat-summary-l10n.json` is written by the ignored
/// `write_the_fixture_3564db06` test in `crates/astrid-rules/tests/repeat_summary_l10n.rs`
/// (task 3564db06), because the renderer it needs lives in that test.
pub const CORE_OWNED: &[&str] = &[
    "waiting.json",
    "results.json",
    "list-default-picks.json",
    "recently-completed-picks.json",
    "view-options.json",
    "list-filter-options.json",
    "mention-candidates.json",
    "palette.json",
    "board.json",
    "statuses.json",
    "leading-control.json",
    "editing.json",
    "shortcuts.json",
    "empathy-art.json",
    "board-rows.json",
    "task-attention.json",
    "board-view.json",
    "project-view.json",
    "task-working.json",
    "list-project-moves.json",
    "repeat-summary-l10n.json",
    "callout-placement.json",
    "empty-art.json",
    "board-column-symbol.json",
    "sidebar-projects.json",
    "orchestration.json",
    "tradeoff.json",
    "questions.json",
    "hand-back.json",
    "comment-attach-menu.json",
    "comment-access.json",
    "composer.json",
    "empty-state.json",
    "surface-header.json",
    "agents-connections.json",
    "search.json",
    "smart.json",
    "task-identifiers.json",
    "markdown.json",
    "decisions.json",
    "decision-grid.json",
    "permissions.json",
    "list-settings.json",
    "selection.json",
    "row-swipe.json",
    "list-opening.json",
    "live-updates.json",
    "astrid-reply.json",
    "personal-agents.json",
    "status-filter.json",
    "assigned-by-filter.json",
    "my-tasks-include-assigned.json",
    "project-people.json",
    "filtered-line.json",
    "filters.json",
    "manual-order.json",
    "my-tasks.json",
    "reminders.json",
    "repeating.json",
];

const NOW: &str = "2026-11-12T12:00:00.000Z";

struct Case {
    name: &'static str,
    rule: &'static str,
    request: Value,
    expect: Value,
}

fn case(name: &'static str, rule: &'static str, request: Value, expect: Value) -> Case {
    Case {
        name,
        rule,
        request,
        expect,
    }
}

fn write(task: Value, blockers: Value, change: Value) -> Value {
    json!({ "kind": "waitingWrite", "task": task, "blockers": blockers, "change": change, "now": NOW })
}

fn wake_at(task: Value, blockers: Value, now: &str) -> Value {
    json!({ "kind": "waitingWake", "task": task, "blockers": blockers, "now": now })
}

fn settle(task: Value, blockers: Value) -> Value {
    json!({ "kind": "waitingSettle", "task": task, "blockers": blockers, "now": NOW })
}

fn ok(value: Value) -> Value {
    json!({ "ok": true, "value": value })
}

fn refused() -> Value {
    json!({ "ok": false, "error": { "kind": "refused", "code": "WAITING_NEEDS_CONDITION" } })
}

fn entered(assignee: &str) -> Value {
    ok(json!({ "statusRole": "waiting", "assignee": assignee, "transition": "enter" }))
}

fn waiting_cases() -> Vec<Case> {
    let to_waiting = json!({ "statusRole": "waiting" });
    vec![
        // ── R1/R2: entering Waiting ─────────────────────────────────────────────────────────
        case(
            "enter/future-date-already-on-task",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "ready", "dueDateTime": "2026-11-20T09:00:00.000Z", "assigneeId": "agent" }),
                json!([]),
                to_waiting.clone(),
            ),
            entered("clear"),
        ),
        case(
            "enter/future-date-supplied-in-the-write",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "doing", "assigneeId": "agent" }),
                json!([]),
                json!({ "statusRole": "waiting", "dueDateTime": "2026-11-15T00:00:00.000Z" }),
            ),
            entered("clear"),
        ),
        case(
            "enter/incomplete-blocker-already-attached",
            "R2",
            write(
                json!({ "id": "t", "assigneeId": "jon" }),
                json!([{ "id": "b1", "completed": false }]),
                to_waiting.clone(),
            ),
            entered("clear"),
        ),
        case(
            "enter/blocker-attached-in-the-write",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "ready" }),
                json!([]),
                json!({ "statusRole": "waiting", "addBlockers": [{ "id": "b2", "completed": false }] }),
            ),
            entered("keep"),
        ),
        case(
            "enter/only-complete-blockers-is-refused",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "doing" }),
                json!([{ "id": "b1", "completed": true }, { "id": "b2", "completed": true }]),
                to_waiting.clone(),
            ),
            refused(),
        ),
        case(
            "enter/past-date-is-refused",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "doing", "dueDateTime": "2026-11-11T09:00:00.000Z" }),
                json!([]),
                to_waiting.clone(),
            ),
            refused(),
        ),
        case(
            "enter/date-exactly-now-is-refused",
            "R2",
            write(
                json!({ "id": "t", "dueDateTime": NOW }),
                json!([]),
                to_waiting.clone(),
            ),
            refused(),
        ),
        case(
            "enter/past-date-supplied-in-the-write-is-refused",
            "R2",
            write(
                json!({ "id": "t" }),
                json!([]),
                json!({ "statusRole": "waiting", "dueDateTime": "2026-11-12T11:59:59.000Z" }),
            ),
            refused(),
        ),
        case(
            "enter/all-day-today-has-started-and-is-refused",
            "R2",
            write(
                json!({ "id": "t", "dueDateTime": "2026-11-12T00:00:00.000Z", "isAllDay": true }),
                json!([]),
                to_waiting.clone(),
            ),
            refused(),
        ),
        case(
            "enter/all-day-tomorrow-counts",
            "R2",
            write(
                json!({ "id": "t", "dueDateTime": "2026-11-13T00:00:00.000Z", "isAllDay": true }),
                json!([]),
                to_waiting.clone(),
            ),
            entered("keep"),
        ),
        case(
            "enter/no-condition-is-refused",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "ready", "assigneeId": "agent" }),
                json!([]),
                to_waiting.clone(),
            ),
            refused(),
        ),
        case(
            "enter/date-cleared-in-the-same-write-is-refused",
            "R2",
            write(
                json!({ "id": "t", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
                json!([]),
                json!({ "statusRole": "waiting", "dueDateTime": null }),
            ),
            refused(),
        ),
        case(
            "enter/blocker-removed-in-the-same-write-is-refused",
            "R2",
            write(
                json!({ "id": "t" }),
                json!([{ "id": "b1", "completed": false }]),
                json!({ "statusRole": "waiting", "removeBlockerIds": ["b1"] }),
            ),
            refused(),
        ),
        case(
            "enter/keep-assignee-true-keeps-it",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "doing", "dueDateTime": "2026-11-20T09:00:00.000Z", "assigneeId": "jon" }),
                json!([]),
                json!({ "statusRole": "waiting", "keepAssignee": true }),
            ),
            entered("keep"),
        ),
        case(
            "enter/keep-assignee-false-clears-it",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "doing", "dueDateTime": "2026-11-20T09:00:00.000Z", "assigneeId": "jon" }),
                json!([]),
                json!({ "statusRole": "waiting", "keepAssignee": false }),
            ),
            entered("clear"),
        ),
        case(
            "enter/from-done-is-entering",
            "R2",
            write(
                json!({ "id": "t", "completed": true, "statusRole": "waiting", "assigneeId": "jon" }),
                json!([{ "id": "b1", "completed": false }]),
                to_waiting.clone(),
            ),
            entered("clear"),
        ),
        // ── R2 at birth: a new task (no role, no blockers) created in Waiting ──────────────
        case(
            "create/with-a-future-date-is-born-waiting-unassigned",
            "R2",
            write(
                json!({ "id": "", "assigneeId": "jon" }),
                json!([]),
                json!({ "statusRole": "waiting", "dueDateTime": "2026-11-13T00:00:00.000Z" }),
            ),
            entered("clear"),
        ),
        case(
            "create/waiting-on-a-task-is-born-waiting",
            "R2",
            write(
                json!({ "id": "" }),
                json!([]),
                json!({ "statusRole": "waiting", "addBlockers": [{ "id": "b1", "completed": false }] }),
            ),
            entered("keep"),
        ),
        case(
            "create/keep-assignee-keeps-it",
            "R2",
            write(
                json!({ "id": "", "assigneeId": "jon" }),
                json!([]),
                json!({ "statusRole": "waiting", "dueDateTime": "2026-11-13T00:00:00.000Z", "keepAssignee": true }),
            ),
            entered("keep"),
        ),
        case(
            "create/with-no-condition-is-refused",
            "R2",
            write(
                json!({ "id": "", "assigneeId": "jon" }),
                json!([]),
                json!({ "statusRole": "waiting" }),
            ),
            refused(),
        ),
        case(
            "create/with-a-past-date-is-refused",
            "R2",
            write(
                json!({ "id": "" }),
                json!([]),
                json!({ "statusRole": "waiting", "dueDateTime": "2026-11-12T00:00:00.000Z" }),
            ),
            refused(),
        ),
        // ── R2: a task already in Waiting is not entering ──────────────────────────────────
        case(
            "within/an-edit-that-keeps-the-condition-stays",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-20T09:00:00.000Z", "assigneeId": "jon" }),
                json!([]),
                json!({}),
            ),
            ok(json!({ "statusRole": "waiting", "assignee": "keep", "transition": "stay" })),
        ),
        case(
            "within/moving-it-to-waiting-again-does-not-clear-the-assignee",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "waiting", "assigneeId": "jon" }),
                json!([{ "id": "b1", "completed": false }]),
                to_waiting.clone(),
            ),
            ok(json!({ "statusRole": "waiting", "assignee": "keep", "transition": "stay" })),
        ),
        case(
            "within/clearing-the-last-date-wakes-to-ready",
            "R2+R3",
            write(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
                json!([]),
                json!({ "dueDateTime": null }),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "wake" })),
        ),
        case(
            "within/moving-the-date-into-the-past-wakes-to-ready",
            "R2+R3",
            write(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
                json!([]),
                json!({ "dueDateTime": "2026-11-01T09:00:00.000Z" }),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "wake" })),
        ),
        case(
            "within/removing-the-last-incomplete-blocker-wakes-to-ready",
            "R2+R3",
            write(
                json!({ "id": "t", "statusRole": "waiting", "assigneeId": "jon" }),
                json!([{ "id": "b1", "completed": false }]),
                json!({ "removeBlockerIds": ["b1"] }),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "wake" })),
        ),
        case(
            "within/removing-one-of-two-blockers-stays",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "waiting" }),
                json!([{ "id": "b1", "completed": false }, { "id": "b2", "completed": false }]),
                json!({ "removeBlockerIds": ["b1"] }),
            ),
            ok(json!({ "statusRole": "waiting", "assignee": "keep", "transition": "stay" })),
        ),
        case(
            "within/legacy-no-condition-edit-goes-to-inbox",
            "R3",
            write(
                json!({ "id": "t", "statusRole": "waiting", "assigneeId": "jon" }),
                json!([]),
                json!({}),
            ),
            ok(json!({ "statusRole": null, "assignee": "keep", "transition": "inbox" })),
        ),
        // ── Writes that are not about Waiting ──────────────────────────────────────────────
        case(
            "other/leaving-waiting-for-doing-keeps-the-assignee",
            "R2",
            write(
                json!({ "id": "t", "statusRole": "waiting", "assigneeId": "jon" }),
                json!([]),
                json!({ "statusRole": "doing" }),
            ),
            ok(json!({ "statusRole": "doing", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "other/inbox-to-ready-is-untouched",
            "R2",
            write(
                json!({ "id": "t", "assigneeId": "agent" }),
                json!([]),
                json!({ "statusRole": "ready" }),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "other/the-testing-preset-needs-no-condition",
            "R7",
            write(
                json!({ "id": "t", "statusRole": "doing", "assigneeId": "agent" }),
                json!([]),
                json!({ "statusRole": "testing" }),
            ),
            ok(json!({ "statusRole": "testing", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "other/to-inbox",
            "R4",
            write(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
                json!([]),
                json!({ "statusRole": null }),
            ),
            ok(json!({ "statusRole": null, "assignee": "keep", "transition": "none" })),
        ),
        // ── R10: an edit that adds a condition moves the task itself (ADEV-1445) ───────────
        case(
            "edit/a-future-date-moves-ready-to-waiting-keeping-the-assignee",
            "R10",
            write(
                json!({ "id": "t", "statusRole": "ready", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "dueDateTime": "2026-11-20T09:00:00.000Z" }),
            ),
            entered("keep"),
        ),
        case(
            "edit/a-future-date-moves-inbox-to-waiting-keeping-the-assignee",
            "R10",
            write(
                json!({ "id": "t", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "dueDateTime": "2026-11-20T09:00:00.000Z" }),
            ),
            entered("keep"),
        ),
        case(
            "edit/an-open-blocker-moves-inbox-to-waiting-keeping-the-assignee",
            "R10",
            write(
                json!({ "id": "t", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "addBlockers": [{ "id": "b1", "completed": false }] }),
            ),
            entered("keep"),
        ),
        case(
            "edit/an-open-blocker-moves-ready-to-waiting-unassigned",
            "R10",
            write(
                json!({ "id": "t", "statusRole": "ready", "assigneeId": "agent" }),
                json!([]),
                json!({ "onBoard": true, "addBlockers": [{ "id": "b1", "completed": false }] }),
            ),
            entered("clear"),
        ),
        case(
            "edit/a-date-and-a-blocker-together-keep-the-assignee",
            "R10",
            write(
                json!({ "id": "t", "statusRole": "ready", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "dueDateTime": "2026-11-20T09:00:00.000Z", "addBlockers": [{ "id": "b1", "completed": false }] }),
            ),
            entered("keep"),
        ),
        case(
            "edit/a-complete-blocker-moves-nothing",
            "R10",
            write(
                json!({ "id": "t", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "addBlockers": [{ "id": "b1", "completed": true }] }),
            ),
            ok(json!({ "statusRole": null, "assignee": "keep", "transition": "none" })),
        ),
        case(
            "edit/a-date-exactly-now-moves-nothing",
            "R10",
            write(
                json!({ "id": "t", "statusRole": "ready", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "dueDateTime": NOW }),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "edit/the-date-it-already-had-moves-nothing",
            "R10",
            write(
                json!({ "id": "t", "statusRole": "ready", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
                json!([]),
                json!({ "onBoard": true, "dueDateTime": "2026-11-20T09:00:00.000Z" }),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "edit/a-blocker-it-already-had-moves-nothing",
            "R10",
            write(
                json!({ "id": "t", "statusRole": "ready" }),
                json!([{ "id": "b1", "completed": false }]),
                json!({ "onBoard": true, "addBlockers": [{ "id": "b1", "completed": false }] }),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "edit/a-future-date-leaves-doing-alone",
            "R10",
            write(
                json!({ "id": "t", "statusRole": "doing", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "dueDateTime": "2026-11-20T09:00:00.000Z" }),
            ),
            ok(json!({ "statusRole": "doing", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "edit/a-custom-column-stays-put",
            "R10",
            write(
                json!({ "id": "t", "statusRole": "custom-review", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "addBlockers": [{ "id": "b1", "completed": false }] }),
            ),
            ok(json!({ "statusRole": "custom-review", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "edit/a-lane-named-in-the-write-wins",
            "R10",
            write(
                json!({ "id": "t", "assigneeId": "jon" }),
                json!([]),
                json!({ "onBoard": true, "statusRole": "ready", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "edit/off-a-board-a-future-date-moves-nothing",
            "R10",
            write(
                json!({ "id": "t", "assigneeId": "jon" }),
                json!([]),
                json!({ "dueDateTime": "2026-11-20T09:00:00.000Z" }),
            ),
            ok(json!({ "statusRole": null, "assignee": "keep", "transition": "none" })),
        ),
        // ── R3: waking ─────────────────────────────────────────────────────────────────────
        case(
            "wake/date-reached",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-12T09:00:00.000Z" }),
                json!([]),
                NOW,
            ),
            ok(json!({ "action": "wakeToReady" })),
        ),
        case(
            "wake/date-in-the-future-stays",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-12T12:00:01.000Z" }),
                json!([]),
                NOW,
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "wake/all-day-wakes-at-the-start-of-its-day",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-12T00:00:00.000Z", "isAllDay": true }),
                json!([]),
                "2026-11-12T00:00:00.000Z",
            ),
            ok(json!({ "action": "wakeToReady" })),
        ),
        case(
            "wake/all-day-the-second-before-its-day-stays",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-12T00:00:00.000Z", "isAllDay": true }),
                json!([]),
                "2026-11-11T23:59:59.000Z",
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "wake/last-blocker-completes",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting" }),
                json!([{ "id": "b1", "completed": true }, { "id": "b2", "completed": true }]),
                NOW,
            ),
            ok(json!({ "action": "wakeToReady" })),
        ),
        case(
            "wake/one-blocker-still-open-stays",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting" }),
                json!([{ "id": "b1", "completed": true }, { "id": "b2", "completed": false }]),
                NOW,
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "wake/date-reached-but-a-blocker-is-open-stays",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-10T09:00:00.000Z" }),
                json!([{ "id": "b1", "completed": false }]),
                NOW,
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "wake/blockers-done-but-the-date-is-future-stays",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
                json!([{ "id": "b1", "completed": true }]),
                NOW,
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "wake/legacy-no-condition-resolves-to-inbox",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "waiting", "assigneeId": "jon" }),
                json!([]),
                NOW,
            ),
            ok(json!({ "action": "resolveToInbox" })),
        ),
        case(
            "wake/not-in-waiting-stays",
            "R3",
            wake_at(
                json!({ "id": "t", "statusRole": "doing", "dueDateTime": "2026-11-10T09:00:00.000Z" }),
                json!([]),
                NOW,
            ),
            ok(json!({ "action": "stay" })),
        ),
        // ── R3 + R5: what the scheduled job does ───────────────────────────────────────────
        case(
            "settle/waiting-date-reached-wakes-keeping-the-assignee",
            "R3",
            settle(
                json!({ "id": "t", "statusRole": "waiting", "dueDateTime": "2026-11-12T00:00:00.000Z", "isAllDay": true, "assigneeId": "jon" }),
                json!([]),
            ),
            ok(json!({ "action": "wakeToReady", "statusRole": "ready", "assignee": "keep" })),
        ),
        case(
            "settle/legacy-no-condition-to-inbox-keeping-the-assignee",
            "R3",
            settle(
                json!({ "id": "t", "statusRole": "waiting", "assigneeId": "jon" }),
                json!([]),
            ),
            ok(json!({ "action": "resolveToInbox", "statusRole": null, "assignee": "keep" })),
        ),
        case(
            "settle/waiting-still-blocked-stays",
            "R3",
            settle(
                json!({ "id": "t", "statusRole": "waiting" }),
                json!([{ "id": "b1", "completed": false }]),
            ),
            ok(json!({ "action": "stay", "statusRole": "waiting", "assignee": "keep" })),
        ),
        case(
            "settle/ready-with-a-future-date-parks-in-waiting-unassigned",
            "R5",
            settle(
                json!({ "id": "t", "statusRole": "ready", "dueDateTime": "2026-11-13T00:00:00.000Z", "isAllDay": true, "assigneeId": "agent" }),
                json!([]),
            ),
            ok(json!({ "action": "parkInWaiting", "statusRole": "waiting", "assignee": "clear" })),
        ),
        case(
            "settle/ready-with-a-future-date-and-no-assignee-parks",
            "R5",
            settle(
                json!({ "id": "t", "statusRole": "ready", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
                json!([]),
            ),
            ok(json!({ "action": "parkInWaiting", "statusRole": "waiting", "assignee": "keep" })),
        ),
        case(
            "settle/ready-due-today-stays",
            "R5",
            settle(
                json!({ "id": "t", "statusRole": "ready", "dueDateTime": "2026-11-12T00:00:00.000Z", "isAllDay": true, "assigneeId": "agent" }),
                json!([]),
            ),
            ok(json!({ "action": "stay", "statusRole": "ready", "assignee": "keep" })),
        ),
        case(
            "settle/ready-with-an-open-blocker-and-no-date-stays",
            "R5",
            settle(
                json!({ "id": "t", "statusRole": "ready" }),
                json!([{ "id": "b1", "completed": false }]),
            ),
            ok(json!({ "action": "stay", "statusRole": "ready", "assignee": "keep" })),
        ),
        case(
            "settle/doing-with-a-future-date-stays",
            "R6",
            settle(
                json!({ "id": "t", "statusRole": "doing", "dueDateTime": "2026-11-20T09:00:00.000Z", "assigneeId": "agent" }),
                json!([]),
            ),
            ok(json!({ "action": "stay", "statusRole": "doing", "assignee": "keep" })),
        ),
        case(
            "settle/testing-with-a-future-date-stays",
            "R7",
            settle(
                json!({ "id": "t", "statusRole": "testing", "dueDateTime": "2026-11-20T09:00:00.000Z" }),
                json!([]),
            ),
            ok(json!({ "action": "stay", "statusRole": "testing", "assignee": "keep" })),
        ),
        case(
            "settle/a-finished-task-stays",
            "R3",
            settle(
                json!({ "id": "t", "completed": true, "statusRole": "waiting" }),
                json!([]),
            ),
            ok(json!({ "action": "stay", "statusRole": "waiting", "assignee": "keep" })),
        ),
        // ── R4 ─────────────────────────────────────────────────────────────────────────────
        case(
            "hand-back/inbox-assigned-to-the-person",
            "R4",
            json!({ "kind": "handBack", "assigneeId": "u-jon" }),
            ok(json!({ "statusRole": null, "assigneeId": "u-jon", "completed": false })),
        ),
        // ── R8: handing off (AWTD-1686) ────────────────────────────────────────────────────
        // The round trip: the plan, the half completing, the source waking to its holder.
        case(
            "handoff/doing-source-waits-unassigned-and-remembers-its-holder",
            "R8",
            json!({ "kind": "waitingHandoff", "source": { "id": "src", "statusRole": "doing", "assigneeId": "agent" }, "blockers": [], "now": NOW }),
            ok(json!({
                "half": { "statusRole": "ready", "originTaskId": "src" },
                "source": { "statusRole": "waiting", "assignee": "clear", "transition": "enter" },
                "returnAssigneeId": "agent"
            })),
        ),
        case(
            "handoff/ready-source-with-nobody-assigned-remembers-nobody",
            "R8",
            json!({ "kind": "waitingHandoff", "source": { "id": "src", "statusRole": "ready" }, "blockers": [], "now": NOW }),
            ok(json!({
                "half": { "statusRole": "ready", "originTaskId": "src" },
                "source": { "statusRole": "waiting", "assignee": "keep", "transition": "enter" },
                "returnAssigneeId": null
            })),
        ),
        case(
            "handoff/source-already-waiting-keeps-the-remembered-holder",
            "R8",
            json!({ "kind": "waitingHandoff", "source": { "id": "src", "statusRole": "waiting" }, "blockers": [{ "id": "half-1", "completed": false }], "returnAssigneeId": "agent", "now": NOW }),
            ok(json!({
                "source": { "statusRole": "waiting", "assignee": "keep", "transition": "stay" },
                "returnAssigneeId": "agent"
            })),
        ),
        case(
            "handoff/a-finished-source-is-refused",
            "R8",
            json!({ "kind": "waitingHandoff", "source": { "id": "src", "statusRole": "doing", "completed": true, "assigneeId": "agent" }, "blockers": [], "now": NOW }),
            json!({ "ok": false, "error": { "kind": "refused", "code": "HANDOFF_SOURCE_DONE" } }),
        ),
        case(
            "handoff/half-done-source-wakes-to-ready-back-with-its-holder",
            "R3/R8",
            json!({ "kind": "waitingSettle", "task": { "id": "src", "statusRole": "waiting" }, "blockers": [{ "id": "half", "completed": true }], "returnAssigneeId": "agent", "now": NOW }),
            ok(
                json!({ "action": "wakeToReady", "statusRole": "ready", "assignee": "return", "returnAssigneeId": "agent" }),
            ),
        ),
        case(
            "handoff/half-still-open-source-stays-and-returns-nobody",
            "R3/R8",
            json!({ "kind": "waitingSettle", "task": { "id": "src", "statusRole": "waiting" }, "blockers": [{ "id": "half", "completed": false }], "returnAssigneeId": "agent", "now": NOW }),
            ok(json!({ "action": "stay", "statusRole": "waiting", "assignee": "keep" })),
        ),
        case(
            "handoff/somebody-assigned-during-the-wait-wins",
            "R3/R8",
            json!({ "kind": "waitingSettle", "task": { "id": "src", "statusRole": "waiting", "assigneeId": "u-jon" }, "blockers": [{ "id": "half", "completed": true }], "returnAssigneeId": "agent", "now": NOW }),
            ok(json!({ "action": "wakeToReady", "statusRole": "ready", "assignee": "keep" })),
        ),
        case(
            "handoff/removing-the-half-wakes-the-source-back-to-its-holder",
            "R2/R8",
            json!({ "kind": "waitingWrite", "task": { "id": "src", "statusRole": "waiting" }, "blockers": [{ "id": "half", "completed": false }], "change": { "removeBlockerIds": ["half"] }, "returnAssigneeId": "agent", "now": NOW }),
            ok(
                json!({ "statusRole": "ready", "assignee": "return", "transition": "wake", "returnAssigneeId": "agent" }),
            ),
        ),
        case(
            "handoff/a-plain-wake-remembers-nobody",
            "R3/R8",
            settle(
                json!({ "id": "t", "statusRole": "waiting" }),
                json!([{ "id": "b1", "completed": true }]),
            ),
            ok(json!({ "action": "wakeToReady", "statusRole": "ready", "assignee": "keep" })),
        ),
        // ── R7 ─────────────────────────────────────────────────────────────────────────────
        case(
            "presets/a-board-with-no-columns-of-its-own",
            "R7",
            json!({ "kind": "boardPresets" }),
            ok(json!([testing_preset(), results_preset()])),
        ),
        case(
            "presets/a-board-with-other-columns",
            "R7",
            json!({ "kind": "boardPresets", "customStates": [{ "role": "custom-review", "name": "Review", "order": 0 }, { "role": "doing", "name": "In progress", "order": 1 }] }),
            ok(json!([testing_preset(), results_preset()])),
        ),
        case(
            "presets/a-board-that-added-testing",
            "R7",
            json!({ "kind": "boardPresets", "customStates": [{ "role": "testing", "name": "Testing", "description": "Deploying, in canary, or in an experiment.", "order": 0 }] }),
            ok(json!([results_preset()])),
        ),
        case(
            "presets/a-board-that-added-pending-results",
            "R7",
            json!({ "kind": "boardPresets", "customStates": [{ "role": "results", "name": "Pending results", "order": 0 }] }),
            ok(json!([testing_preset()])),
        ),
        case(
            "presets/a-board-with-both-presets",
            "R7",
            json!({ "kind": "boardPresets", "customStates": [{ "role": "testing", "name": "Testing", "order": 0 }, { "role": "results", "name": "Pending results", "order": 1 }] }),
            ok(json!([])),
        ),
        case(
            "presets/a-board-with-its-own-column-named-testing",
            "R7",
            json!({ "kind": "boardPresets", "customStates": [{ "role": "custom-testing", "name": "testing", "order": 0 }] }),
            ok(json!([results_preset()])),
        ),
    ]
}

fn testing_preset() -> Value {
    json!({ "role": "testing", "name": "Testing", "description": "Deploying, in canary, or in an experiment." })
}

fn results_preset() -> Value {
    json!({ "role": "results", "name": "Pending results", "description": "Built and released; waiting for an experiment or a verification to report." })
}

fn results_write(task: Value, conditions: Value, change: Value) -> Value {
    json!({ "kind": "resultsWrite", "task": task, "conditions": conditions, "change": change, "now": NOW })
}

fn results_settle(task: Value, conditions: Value) -> Value {
    json!({ "kind": "resultsSettle", "task": task, "conditions": conditions, "escalateToAssigneeId": "jon", "now": NOW })
}

fn open_experiment() -> Value {
    json!({ "kind": "experiment", "state": "open" })
}

fn verification(state: &str, verdict: Option<&str>, decide_by: &str) -> Value {
    json!({ "kind": "verification", "state": state, "verdict": verdict, "decideBy": decide_by })
}

fn experiment_found(verdict: &str, decide_by: Option<&str>) -> Value {
    json!({ "kind": "experiment", "state": "concluded", "verdict": verdict, "decideBy": decide_by })
}

fn in_results() -> Value {
    json!({ "id": "t", "statusRole": "results", "assigneeId": null })
}

fn handed_back(reason: &str) -> Value {
    ok(
        json!({ "action": "handBack", "reason": reason, "statusRole": null, "assigneeId": "jon", "completed": false }),
    )
}

fn results_refused() -> Value {
    json!({ "ok": false, "error": { "kind": "refused", "code": "RESULTS_NEEDS_CONDITION" } })
}

fn results_cases() -> Vec<Case> {
    let to_results = json!({ "statusRole": "results" });
    vec![
        // ── P1, P2 ─────────────────────────────────────────────────────────────────────────
        case(
            "enter/an-open-experiment-unassigns-and-remembers-the-holder",
            "P1/P2",
            results_write(
                json!({ "id": "t", "statusRole": "doing", "assigneeId": "agent" }),
                json!([open_experiment()]),
                to_results.clone(),
            ),
            ok(
                json!({ "statusRole": "results", "assignee": "clear", "transition": "enter", "rememberAssigneeId": "agent" }),
            ),
        ),
        case(
            "enter/a-verification-with-its-deadline-ahead",
            "P1",
            results_write(
                json!({ "id": "t", "statusRole": "doing" }),
                json!([verification("open", None, "2026-11-26T00:00:00.000Z")]),
                to_results.clone(),
            ),
            ok(json!({ "statusRole": "results", "assignee": "keep", "transition": "enter" })),
        ),
        case(
            "enter/keep-assignee-keeps-it",
            "P2",
            results_write(
                json!({ "id": "t", "statusRole": "doing", "assigneeId": "jon" }),
                json!([open_experiment()]),
                json!({ "statusRole": "results", "keepAssignee": true }),
            ),
            ok(json!({ "statusRole": "results", "assignee": "keep", "transition": "enter" })),
        ),
        case(
            "enter/no-condition-is-refused",
            "P1",
            results_write(
                json!({ "id": "t", "statusRole": "doing" }),
                json!([]),
                to_results.clone(),
            ),
            results_refused(),
        ),
        case(
            "enter/a-concluded-experiment-is-refused",
            "P1",
            results_write(
                json!({ "id": "t", "statusRole": "doing" }),
                json!([experiment_found("improving", None)]),
                to_results.clone(),
            ),
            results_refused(),
        ),
        case(
            "enter/a-verification-past-its-deadline-is-refused",
            "P1",
            results_write(
                json!({ "id": "t", "statusRole": "doing" }),
                json!([verification("open", None, "2026-11-12T11:00:00.000Z")]),
                to_results.clone(),
            ),
            results_refused(),
        ),
        // ── P6 ─────────────────────────────────────────────────────────────────────────────
        case(
            "leave/by-hand-is-always-allowed",
            "P6",
            results_write(in_results(), json!([]), json!({ "statusRole": "doing" })),
            ok(json!({ "statusRole": "doing", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "leave/an-unrelated-write-is-not-the-lanes-business",
            "P6",
            results_write(
                json!({ "id": "t", "statusRole": "ready" }),
                json!([]),
                json!({}),
            ),
            ok(json!({ "statusRole": "ready", "assignee": "keep", "transition": "none" })),
        ),
        case(
            "stay/a-task-already-in-the-lane",
            "P6",
            results_write(in_results(), json!([]), to_results.clone()),
            ok(json!({ "statusRole": "results", "assignee": "keep", "transition": "stay" })),
        ),
        // ── P3 ─────────────────────────────────────────────────────────────────────────────
        case(
            "settle/every-condition-improving-completes",
            "P3",
            results_settle(
                in_results(),
                json!([
                    experiment_found("improving", None),
                    verification("concluded", Some("improving"), "2026-12-01T00:00:00.000Z")
                ]),
            ),
            ok(json!({ "action": "complete" })),
        ),
        // ── P4 ─────────────────────────────────────────────────────────────────────────────
        case(
            "settle/regressing-hands-back-at-once",
            "P4",
            results_settle(
                in_results(),
                json!([
                    experiment_found("regressing", Some("2026-12-01T00:00:00.000Z")),
                    open_experiment()
                ]),
            ),
            handed_back("regressing"),
        ),
        case(
            "settle/inconclusive-at-the-deadline-hands-back",
            "P4",
            results_settle(
                in_results(),
                json!([experiment_found(
                    "inconclusive",
                    Some("2026-11-12T12:00:00.000Z")
                )]),
            ),
            handed_back("inconclusive"),
        ),
        case(
            "settle/a-silent-source-at-the-deadline-hands-back",
            "P4",
            results_settle(
                in_results(),
                json!([verification("open", None, "2026-11-12T11:00:00.000Z")]),
            ),
            handed_back("silent"),
        ),
        case(
            "settle/nothing-measuring-it-hands-back",
            "P4",
            results_settle(in_results(), json!([])),
            handed_back("noCondition"),
        ),
        // ── P5 ─────────────────────────────────────────────────────────────────────────────
        case(
            "settle/inconclusive-before-the-deadline-stays",
            "P5",
            results_settle(
                in_results(),
                json!([experiment_found(
                    "inconclusive",
                    Some("2026-11-13T00:00:00.000Z")
                )]),
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "settle/a-stale-source-before-the-deadline-stays",
            "P5",
            results_settle(
                in_results(),
                json!([{ "kind": "verification", "state": "open", "decideBy": "2026-11-13T00:00:00.000Z", "fetchedAt": "2026-11-01T00:00:00.000Z" }]),
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "settle/an-experiment-with-no-deadline-waits",
            "P5",
            results_settle(in_results(), json!([open_experiment()])),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "settle/mixed-conditions-wait-for-the-latest-deadline",
            "P5",
            results_settle(
                in_results(),
                json!([
                    experiment_found("improving", None),
                    verification("open", None, "2026-11-30T00:00:00.000Z")
                ]),
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "settle/mixed-conditions-hand-back-once-the-latest-deadline-has-come",
            "P4/P5",
            results_settle(
                in_results(),
                json!([
                    experiment_found("improving", None),
                    verification("open", None, "2026-11-12T12:00:00.000Z")
                ]),
            ),
            handed_back("silent"),
        ),
        // ── outside the lane ───────────────────────────────────────────────────────────────
        case(
            "settle/a-task-outside-the-lane-stays",
            "P6",
            results_settle(
                json!({ "id": "t", "statusRole": "doing" }),
                json!([experiment_found("regressing", None)]),
            ),
            ok(json!({ "action": "stay" })),
        ),
        case(
            "settle/a-finished-task-stays",
            "P6",
            results_settle(
                json!({ "id": "t", "statusRole": "results", "completed": true }),
                json!([experiment_found("regressing", None)]),
            ),
            ok(json!({ "action": "stay" })),
        ),
    ]
}

/// The text of `results.json` (ADEV-274).
pub fn results_fixture() -> Result<String, String> {
    render(
        results_cases(),
        "crates/astrid-rules/src/results.rs",
        json!({
            "resultsNeedsCondition": "RESULTS_NEEDS_CONDITION",
            "canonicalSource": "astrid-core crates/astrid-rules/src/results.rs — core-first (ADEV-274, D74). The Pending results preset is in waiting.json's `presets/` cases.",
        }),
    )
}

/// Whether `actual` says at least what `expected` says: every key of an expected object present
/// and matching, arrays as long as expected with each element saying at least what its expected
/// one says, scalars equal.
fn contains(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => expected.iter().all(|(key, value)| {
            actual
                .get(key)
                .is_some_and(|candidate| contains(candidate, value))
        }),
        (Value::Array(actual), Value::Array(expected)) => {
            actual.len() == expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(candidate, value)| contains(candidate, value))
        }
        _ => actual == expected,
    }
}

/// One pick of a list-defaults picker, as the door serialises it.
fn pick(value: Value, key: Value, is_selected: bool) -> Value {
    json!({ "value": value, "key": key, "isSelected": is_selected })
}

/// `listDefaultPicks` with only the fields a case cares about; the rest are absent, which is what
/// an unconfigured list sends.
fn defaults(chosen: Value) -> Value {
    let mut request = json!({ "kind": "listDefaultPicks" });
    if let (Value::Object(request), Value::Object(chosen)) = (&mut request, chosen) {
        request.extend(chosen);
    }
    request
}

/// The hours a native client offers for a list's default time, written out.
const QUICK_HOURS: [&str; 17] = [
    "06:00", "07:00", "08:00", "09:00", "10:00", "11:00", "12:00", "13:00", "14:00", "15:00",
    "16:00", "17:00", "18:00", "19:00", "20:00", "21:00", "22:00",
];

/// The time picker: all-day, then these times in this order, with `selected` ticked.
fn times(order: &[&str], selected: Option<&str>) -> Value {
    let mut rows = vec![pick(
        Value::Null,
        json!("defaults.all_day"),
        selected.is_none(),
    )];
    rows.extend(
        order
            .iter()
            .map(|time| pick(json!(time), Value::Null, selected == Some(*time))),
    );
    Value::Array(rows)
}

/// [`QUICK_HOURS`] with one more time, claimed to belong at `at` — the ordering each case asserts.
fn hours_plus(at: usize, time: &'static str) -> Vec<&'static str> {
    let mut order = QUICK_HOURS.to_vec();
    order.insert(at, time);
    order
}

/// What a list's defaults editor offers (task 92830d81).
///
/// `expect` spells every picker out, hours included: where a free-form time lands in clock order
/// is the claim worth writing down, and `at` is written rather than computed so the fixture
/// cannot agree with the rule by sharing its arithmetic.
fn list_default_picks_cases() -> Vec<Case> {
    let rule = "rows::list_default_picks";
    let priorities = |selected: i64| {
        json!([
            pick(json!("0"), json!("priority.none"), selected == 0),
            pick(json!("1"), json!("priority.low"), selected == 1),
            pick(json!("2"), json!("priority.medium"), selected == 2),
            pick(json!("3"), json!("priority.high"), selected == 3),
        ])
    };
    let repeats = |selected: &str| {
        json!([
            pick(
                json!("never"),
                json!("repeating.one_time_only"),
                selected == "never"
            ),
            pick(
                json!("daily"),
                json!("repeating.daily"),
                selected == "daily"
            ),
            pick(
                json!("weekly"),
                json!("repeating.weekly"),
                selected == "weekly"
            ),
            pick(
                json!("monthly"),
                json!("repeating.monthly"),
                selected == "monthly"
            ),
            pick(
                json!("yearly"),
                json!("repeating.yearly"),
                selected == "yearly"
            ),
        ])
    };
    let whens = |selected: &str| {
        json!([
            pick(
                json!("none"),
                json!("picker.no_due_date"),
                selected == "none"
            ),
            pick(json!("today"), json!("picker.today"), selected == "today"),
            pick(
                json!("tomorrow"),
                json!("picker.tomorrow"),
                selected == "tomorrow"
            ),
            pick(
                json!("next_week"),
                json!("picker.next_week"),
                selected == "next_week"
            ),
        ])
    };

    vec![
        // ── What is offered, and what an unconfigured list ticks ────────────────────────────
        case(
            "unset/a-list-nobody-has-configured",
            rule,
            defaults(json!({})),
            ok(json!({
                "priority": priorities(0),
                "repeating": repeats("never"),
                "dueDate": whens("none"),
                // `defaultDueTime` absent means all-day, and all-day leads the picker.
                "dueTime": times(&QUICK_HOURS, None),
            })),
        ),
        // ── The list's own defaults are the ones ticked ─────────────────────────────────────
        case(
            "selected/priority-and-repeat-and-when",
            rule,
            defaults(json!({ "priority": 3, "repeating": "weekly", "dueDate": "tomorrow" })),
            ok(json!({
                "priority": priorities(3),
                "repeating": repeats("weekly"),
                "dueDate": whens("tomorrow"),
            })),
        ),
        case(
            "selected/the-middle-of-each-picker",
            rule,
            defaults(json!({ "priority": 1, "repeating": "monthly", "dueDate": "today" })),
            ok(json!({
                "priority": priorities(1),
                "repeating": repeats("monthly"),
                "dueDate": whens("today"),
            })),
        ),
        // ── Unset and unrecognised are different ───────────────────────────────────────────
        case(
            "unrecognised/a-stored-value-the-picker-cannot-draw-ticks-nothing",
            rule,
            defaults(json!({ "priority": 9, "repeating": "custom", "dueDate": "next_month" })),
            ok(json!({
                "priority": priorities(-1),
                "repeating": repeats(""),
                "dueDate": whens(""),
            })),
        ),
        // ── The time picks ─────────────────────────────────────────────────────────────────
        case(
            "time/a-quick-hour-is-ticked-and-not-duplicated",
            rule,
            defaults(json!({ "dueTime": "14:00" })),
            ok(json!({ "dueTime": times(&QUICK_HOURS, Some("14:00")) })),
        ),
        case(
            "time/a-free-form-time-is-offered-in-clock-order",
            rule,
            defaults(json!({ "dueTime": "09:15" })),
            // The web's TimePicker can store any minute; 09:15 belongs after 09:00, which is the
            // fourth hour offered.
            ok(json!({ "dueTime": times(&hours_plus(4, "09:15"), Some("09:15")) })),
        ),
        case(
            "time/a-time-before-the-working-day",
            rule,
            defaults(json!({ "dueTime": "05:30" })),
            ok(json!({ "dueTime": times(&hours_plus(0, "05:30"), Some("05:30")) })),
        ),
        case(
            "time/a-time-after-the-working-day",
            rule,
            defaults(json!({ "dueTime": "23:45" })),
            ok(json!({ "dueTime": times(&hours_plus(17, "23:45"), Some("23:45")) })),
        ),
    ]
}

/// The lists of web's `tests/lib/project-board-rows-awtd-1660.test.ts`, plus the Mac test's
/// virtual list (`ProjectBoardRowsTests`), which *Add list* must never offer.
fn board_row_lists() -> Value {
    json!([
        { "id": "web", "name": "Web", "projectId": "p1", "createdAt": "2026-01-01T00:00:00.000Z" },
        { "id": "ios", "name": "iOS", "projectId": "p1", "createdAt": "2026-02-01T00:00:00.000Z" },
        { "id": "status-row", "name": "Ready", "projectId": "p1", "listType": "status" },
        { "id": "label", "name": "Bug", "projectId": "p1", "listType": "label" },
        { "id": "groceries", "name": "Groceries" },
        { "id": "other-project", "name": "Other", "projectId": "p2" },
        { "id": "smart", "name": "Smart", "isVirtual": true },
    ])
}

/// `boardRows` over six of the project's lists arriving in the order `arriving` names them
/// (ADEV-1278): two made at the same instant, one with no creation time, one with an unreadable one.
fn board_rows_arriving(arriving: [&str; 6], saved: Value) -> Value {
    let lists: Vec<Value> = arriving
        .iter()
        .map(|id| {
            let mut list = json!({ "id": id, "name": id, "projectId": "p1" });
            let created_at = match *id {
                "old" => "2026-01-01T00:00:00.000Z",
                "tie-a" | "tie-b" => "2026-02-01T00:00:00.000Z",
                "new" => "2026-03-01T00:00:00.000Z",
                "unreadable" => "yesterday",
                _ => return list,
            };
            list["createdAt"] = json!(created_at);
            list
        })
        .collect();
    json!({ "kind": "boardRows", "projectId": "p1", "savedListIds": saved, "lists": lists })
}

/// `boardRows` over [`board_row_lists`], with `saved` as the server's `listIds`.
fn board_rows(saved: Value) -> Value {
    json!({ "kind": "boardRows", "projectId": "p1", "savedListIds": saved, "lists": board_row_lists() })
}

/// web's swimlane test board: the three defaults and a Review column.
fn review_board() -> Value {
    json!([{ "role": "review", "name": "Review", "order": 3 }])
}

/// The cards of web's "puts each card in its list's row" test. Done is timed by `updatedAt` on the
/// native board and by `completedAt` on web's (D43), so the finished card carries both.
fn board_row_tasks() -> Value {
    json!([
        { "id": "a", "listIds": ["web"], "statusRole": "doing" },
        { "id": "b", "listIds": ["ios"], "statusRole": "review" },
        { "id": "c", "listIds": ["web"] },
        { "id": "d", "listIds": ["ios"], "completed": true,
          "completedAt": "2026-11-12T11:00:00.000Z", "updatedAt": "2026-11-12T11:00:00.000Z" },
        { "id": "e", "listIds": ["groceries"], "statusRole": "ready" },
        { "id": "shared", "listIds": ["web", "ios"], "statusRole": "ready" },
        { "id": "foreign", "listIds": ["groceries"], "statusRole": "custom-qa" },
    ])
}

/// `boardRow` for `row` under the review board.
fn board_row(row: &str, lists: Value) -> Value {
    json!({ "kind": "boardRow", "rowListId": row, "customStates": review_board(),
            "lists": lists, "tasks": board_row_tasks(), "now": NOW })
}

/// One answered column of `boardRow`: its id and its cards' ids.
fn cell(id: &str, task_ids: Value) -> Value {
    json!({ "id": id, "taskIds": task_ids })
}

/// What the multi-list project board draws (AWTD-1676; web AWTD-1660).
///
/// The rule came from web's TypeScript, so every `expect` here is one of web's own test assertions
/// (`tests/lib/project-board-rows-awtd-1660.test.ts`) or the Mac's (`ProjectBoardRowsTests`),
/// written out rather than computed. The last two cases are D67: a list with no board, and a role
/// the project has no column for. The `rows/default-order-*` cases are ADEV-1278: one default
/// order, whatever order the lists arrive in.
fn board_rows_cases() -> Vec<Case> {
    let rule = "board_rows";
    let row_lists = || board_row_lists();
    let oldest_first = ["old", "tie-a", "tie-b", "new", "absent", "unreadable"];
    let newest_first = ["unreadable", "absent", "new", "tie-b", "tie-a", "old"];
    let shuffled = ["tie-b", "unreadable", "old", "new", "absent", "tie-a"];
    vec![
        case(
            "rows/default-order-is-oldest-first-when-lists-arrive-oldest-first",
            rule,
            board_rows_arriving(oldest_first, Value::Null),
            ok(json!({ "rowListIds": oldest_first })),
        ),
        case(
            "rows/default-order-is-oldest-first-when-lists-arrive-newest-first",
            rule,
            board_rows_arriving(newest_first, Value::Null),
            ok(json!({ "rowListIds": oldest_first })),
        ),
        case(
            "rows/default-order-is-oldest-first-when-lists-arrive-shuffled",
            rule,
            board_rows_arriving(shuffled, Value::Null),
            ok(json!({ "rowListIds": oldest_first })),
        ),
        case(
            "rows/a-saved-order-ignores-the-lists-ages",
            rule,
            board_rows_arriving(shuffled, json!(["new", "absent", "old"])),
            ok(json!({ "rowListIds": ["new", "absent", "old"] })),
        ),
        case(
            "rows/nothing-saved-is-the-projects-own-domain-lists",
            rule,
            board_rows(Value::Null),
            ok(json!({ "rowListIds": ["web", "ios"] })),
        ),
        case(
            "rows/saved-rows-draw-in-the-saved-order",
            rule,
            board_rows(json!(["groceries", "web"])),
            ok(json!({ "rowListIds": ["groceries", "web"] })),
        ),
        case(
            "rows/an-emptied-board-stays-empty",
            rule,
            board_rows(json!([])),
            ok(json!({ "rowListIds": [] })),
        ),
        case(
            "rows/unseen-repeated-and-non-domain-ids-are-dropped",
            rule,
            board_rows(json!(["gone", "web", "web", "label", "status-row"])),
            ok(json!({ "rowListIds": ["web"] })),
        ),
        case(
            "candidates/domain-lists-not-virtual-not-rows-by-name",
            rule,
            board_rows(json!(["web"])),
            ok(
                json!({ "rowListIds": ["web"], "candidateListIds": ["groceries", "ios", "other-project"] }),
            ),
        ),
        case(
            "row/each-card-in-its-lists-row-and-its-status-column",
            rule,
            board_row("web", row_lists()),
            ok(json!([
                cell("waiting", json!([])),
                cell("__virtual_inbox__", json!(["c"])),
                cell("ready", json!(["shared"])),
                cell("doing", json!(["a"])),
                cell("review", json!([])),
                cell("__virtual_done__", json!([])),
            ])),
        ),
        case(
            "row/a-card-on-two-row-lists-shows-in-both-and-done-keeps-recent-work",
            rule,
            board_row("ios", row_lists()),
            ok(json!([
                cell("waiting", json!([])),
                cell("__virtual_inbox__", json!([])),
                cell("ready", json!(["shared"])),
                cell("doing", json!([])),
                cell("review", json!(["b"])),
                cell("__virtual_done__", json!(["d"])),
            ])),
        ),
        case(
            "row/a-list-with-no-board-draws-its-cards-and-a-role-the-project-lacks-is-inbox",
            "board_rows (D67)",
            board_row("groceries", row_lists()),
            ok(json!([
                cell("waiting", json!([])),
                cell("__virtual_inbox__", json!(["foreign"])),
                cell("ready", json!(["e"])),
                cell("doing", json!([])),
                cell("review", json!([])),
                cell("__virtual_done__", json!([])),
            ])),
        ),
        case(
            "row/the-row-lists-manual-order-arranges-a-column",
            rule,
            board_row(
                "web",
                json!([{ "id": "web", "name": "Web", "projectId": "p1", "manualSortOrder": ["shared", "c"] }]),
            ),
            ok(json!([
                cell("waiting", json!([])),
                cell("__virtual_inbox__", json!(["c"])),
                cell("ready", json!(["shared"])),
                cell("doing", json!(["a"])),
                cell("review", json!([])),
                cell("__virtual_done__", json!([])),
            ])),
        ),
    ]
}

/// The projects every `listProjectMoves` case sees: one of each standing "me" can have.
fn move_projects() -> Value {
    json!([
        { "id": "mine", "name": "Alpha", "ownerId": "me" },
        { "id": "run", "name": "Beta", "ownerId": "boss", "members": [{ "userId": "me", "role": "admin" }] },
        { "id": "join", "name": "Gamma", "ownerId": "boss", "members": [{ "userId": "me", "role": "member" }] },
        { "id": "look", "name": "Delta", "ownerId": "boss", "members": [{ "userId": "me", "role": "viewer" }] },
        { "id": "away", "name": "Epsilon", "ownerId": "boss" },
    ])
}

/// A list "me" holds `role` on (`owner`, a membership role, or `none`), in `project`.
fn move_list(role: &str, project: Value) -> Value {
    let (owner, members) = match role {
        "owner" => ("me", json!([])),
        "none" => ("someone", json!([])),
        role => ("someone", json!([{ "userId": "me", "role": role }])),
    };
    json!({ "id": "l1", "name": "Groceries", "ownerId": owner, "projectId": project, "listMembers": members })
}

fn moves_request(list: Value) -> Value {
    json!({ "kind": "listProjectMoves", "userId": "me", "list": list, "projects": move_projects() })
}

fn moves_answer(can_leave: bool, destinations: Value) -> Value {
    ok(json!({
        "canLeave": can_leave,
        "destinations": destinations,
        "creatableIn": ["mine", "run", "join"],
    }))
}

/// Moving a list into or out of a project, and creating one in a project (astrid-ios AITD-680,
/// D68): owner/admin/member/viewer of the list by owner/admin/member/viewer/stranger of the
/// project. Core-first: no client had the rule, so the expectations are D68's table written out.
fn list_project_moves_cases() -> Vec<Case> {
    let rule = "list_project_moves (D68)";
    let none = json!([]);
    vec![
        case(
            "loose/list-owner-moves-into-projects-they-own-or-admin-by-name",
            rule,
            moves_request(move_list("owner", Value::Null)),
            moves_answer(false, json!(["mine", "run"])),
        ),
        case(
            "loose/list-admin-moves-a-list-they-do-not-own",
            rule,
            moves_request(move_list("admin", Value::Null)),
            moves_answer(false, json!(["mine", "run"])),
        ),
        case(
            "loose/list-member-moves-nothing",
            rule,
            moves_request(move_list("member", Value::Null)),
            moves_answer(false, none.clone()),
        ),
        case(
            "loose/list-viewer-moves-nothing",
            rule,
            moves_request(move_list("viewer", Value::Null)),
            moves_answer(false, none.clone()),
        ),
        case(
            "in-project/admin-of-the-project-left-may-detach-and-move-on-never-to-its-own",
            rule,
            moves_request(move_list("owner", json!("run"))),
            moves_answer(true, json!(["mine"])),
        ),
        case(
            "in-project/a-list-admin-who-is-a-plain-member-of-the-project-left-can-neither-detach-nor-move-it",
            rule,
            moves_request(move_list("admin", json!("join"))),
            moves_answer(false, none.clone()),
        ),
        case(
            "in-project/a-list-admin-who-views-the-project-left-cannot-move-it",
            rule,
            moves_request(move_list("admin", json!("look"))),
            moves_answer(false, none.clone()),
        ),
        case(
            "in-project/a-project-a-list-admin-cannot-see-holds-the-list",
            rule,
            moves_request(move_list("admin", json!("unseen"))),
            moves_answer(false, none.clone()),
        ),
        // M4 of astrid-web docs/specs/PROJECT_MEMBERSHIP.md (ADEV-1579): an owner's own list always
        // comes out, and goes on to any project they run.
        case(
            "in-project/the-list-owner-takes-it-out-as-a-plain-member-of-the-project-adev-1579",
            rule,
            moves_request(move_list("owner", json!("join"))),
            moves_answer(true, json!(["mine", "run"])),
        ),
        case(
            "in-project/the-list-owner-takes-it-out-with-no-role-in-the-project-adev-1579",
            rule,
            moves_request(move_list("owner", json!("away"))),
            moves_answer(true, json!(["mine", "run"])),
        ),
        case(
            "in-project/the-list-owner-takes-it-out-of-a-project-they-cannot-see-adev-1579",
            rule,
            moves_request(move_list("owner", json!("unseen"))),
            moves_answer(true, json!(["mine", "run"])),
        ),
        case(
            "in-project/a-list-admin-with-no-role-in-the-project-cannot-take-it-out-adev-1579",
            rule,
            moves_request(move_list("admin", json!("away"))),
            moves_answer(false, none.clone()),
        ),
        case(
            "in-project/a-project-admin-who-is-nobody-on-the-list-cannot-carry-it-off",
            rule,
            moves_request(move_list("none", json!("run"))),
            moves_answer(false, none.clone()),
        ),
        case(
            "in-project/a-status-list-is-a-column-and-never-moves",
            rule,
            moves_request(json!({
                "id": "col", "name": "Ready", "ownerId": "me", "projectId": "mine",
                "listType": "status", "statusRole": "ready",
            })),
            moves_answer(false, none.clone()),
        ),
        case(
            "create/no-list-answers-only-where-a-list-may-be-made",
            rule,
            json!({ "kind": "listProjectMoves", "userId": "me", "projects": move_projects() }),
            moves_answer(false, none.clone()),
        ),
        case(
            "create/a-stranger-to-every-project-may-create-in-none",
            rule,
            json!({ "kind": "listProjectMoves", "userId": "stranger", "list": move_list("owner", Value::Null), "projects": move_projects() }),
            ok(json!({ "canLeave": false, "destinations": [], "creatableIn": [] })),
        ),
    ]
}

// ─── The people in a project (ADEV-1579) ──────────────────────────────────────────────────────
//
// The access test matrix of astrid-web docs/specs/PROJECT_MEMBERSHIP.md, for every row a pure rule
// decides. People: `po` project owner, `pa` project admin, `pm` project member, `lo` list owner with
// no project role, `la` list admin only, `lm` list member only, `lv` read-only seat only, `pmla` and
// `pmlv` both, `x` stranger, `ag` an agent with a seat. A name ending in `L1` is that person there.

/// A name built from the table it is a row of. The generator runs once and exits.
fn named(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

const MATRIX_PEOPLE: [&str; 10] = [
    "po", "pa", "pm", "lo", "la", "lm", "lv", "pmla", "pmlv", "x",
];

/// The project every matrix case is about.
fn people_project() -> Value {
    json!({ "ownerId": "po", "members": [
        { "userId": "po", "role": "owner" },
        { "userId": "pa", "role": "admin" },
        { "userId": "pm", "role": "member" },
        { "userId": "pmla", "role": "member" },
        { "userId": "pmlv", "role": "member" },
    ] })
}

fn seat(user: &str, role: &str) -> Value {
    json!({ "userId": user, "role": role })
}

/// `L1`: private, in the project, with a seat of every kind.
fn l1() -> Value {
    json!({
        "id": "L1", "ownerId": "lo", "privacy": "PRIVATE", "project": people_project(),
        "listMembers": [
            seat("la", "admin"), seat("lm", "member"), seat("lv", "viewer"),
            seat("pmla", "admin"), seat("pmlv", "viewer"), seat("ag", "member"),
        ],
    })
}

/// Another list of `l1`'s, owned by somebody else, with `over` laid on it.
fn sibling(id: &str, over: Value) -> Value {
    let mut list = json!({
        "id": id, "ownerId": "other", "privacy": "PRIVATE", "project": people_project(),
        "listMembers": [],
    });
    if let (Value::Object(list), Value::Object(over)) = (&mut list, over) {
        list.extend(over);
    }
    list
}

fn without_project(mut list: Value) -> Value {
    if let Value::Object(list) = &mut list {
        list.remove("project");
    }
    list
}

/// One row of the matrix: for each person, in [`MATRIX_PEOPLE`]'s order, whether `field` of
/// `listAccess` is true. `creator` is who wrote the task asked about.
fn access_row(
    row: &str,
    list: &Value,
    field: &str,
    creator: Option<&str>,
    answers: &str,
) -> Vec<Case> {
    assert_eq!(answers.len(), MATRIX_PEOPLE.len(), "{row}");
    MATRIX_PEOPLE
        .iter()
        .zip(answers.chars())
        .map(|(person, answer)| {
            let mut request = json!({ "kind": "listAccess", "userId": person, "list": list });
            if let Some(creator) = creator {
                request["taskCreatorId"] = json!(creator);
            }
            let mut expect = json!({});
            expect[field] = json!(answer == 'y');
            case(
                named(format!(
                    "{row}/{person}-{}",
                    if answer == 'y' { "yes" } else { "no" }
                )),
                "listAccess",
                request,
                ok(expect),
            )
        })
        .collect()
}

/// The same project with agents in it (ADEV-1682): `cl` is a shared one, `pmag` is `pm`'s and
/// `pmlaag` is `pmla`'s.
fn agents_project() -> Value {
    let mut project = people_project();
    if let Some(members) = project["members"].as_array_mut() {
        members.extend([
            json!({ "userId": "cl", "role": "member", "agent": { "shared": true } }),
            json!({ "userId": "pmag", "role": "member", "agent": { "ownerId": "pm" } }),
            json!({ "userId": "pmlaag", "role": "member", "agent": { "ownerId": "pmla" } }),
        ]);
    }
    project
}

fn change_case(name: String, actor: &str, kind: &str, change: Value, code: Option<&str>) -> Case {
    change_case_in(people_project(), name, actor, kind, change, code)
}

fn change_case_in(
    project: Value,
    name: String,
    actor: &str,
    kind: &str,
    change: Value,
    code: Option<&str>,
) -> Case {
    let status = code.map(|code| match code {
        "PROJECT_NOT_FOUND" | "PROJECT_MEMBER_NOT_FOUND" => 404,
        "PROJECT_MEMBERS_FORBIDDEN" | "AGENT_NOT_YOURS" => 403,
        "AGENTS_ARE_MEMBERS" => 400,
        _ => 409,
    });
    case(
        named(name),
        "projectPeopleChange",
        json!({
            "kind": "projectPeopleChange", "userId": actor, "project": project,
            "projectKind": kind, "change": change,
        }),
        ok(json!({ "allowed": code.is_none(), "code": code, "status": status })),
    )
}

/// R3's table, every cell, and the refusals of B3 to B7.
fn project_change_cases() -> Vec<Case> {
    let forbidden = Some("PROJECT_MEMBERS_FORBIDDEN");
    let hidden = Some("PROJECT_NOT_FOUND");
    let fixed = Some("PROJECT_OWNER_FIXED");
    let mut cases = Vec::new();
    for actor in MATRIX_PEOPLE {
        let manages = match actor {
            "po" | "pa" => None,
            "pm" | "pmla" | "pmlv" => forbidden,
            _ => hidden,
        };
        let other = if actor == "pm" { "pmla" } else { "pm" };
        for role in ["member", "admin"] {
            cases.push(change_case(
                format!("B1/{actor}-adds-somebody-as-{role}"),
                actor,
                "ordinary",
                json!({ "action": "add", "role": role }),
                manages,
            ));
            cases.push(change_case(
                format!("B1/{actor}-sets-a-member-to-{role}"),
                actor,
                "ordinary",
                json!({ "action": "setRole", "personId": other, "role": role }),
                manages,
            ));
        }
        cases.push(change_case(
            format!("B1/{actor}-removes-a-member"),
            actor,
            "ordinary",
            json!({ "action": "remove", "personId": other }),
            manages,
        ));
        cases.push(change_case(
            format!("B1/{actor}-leaves"),
            actor,
            "ordinary",
            json!({ "action": "leave" }),
            match actor {
                "po" => fixed,
                "pa" | "pm" | "pmla" | "pmlv" => None,
                _ => hidden,
            },
        ));
        let touches_owner = if manages == hidden { hidden } else { fixed };
        cases.push(change_case(
            format!("B3/{actor}-removes-the-owner"),
            actor,
            "ordinary",
            json!({ "action": "remove", "personId": "po" }),
            touches_owner,
        ));
        cases.push(change_case(
            format!("B3/{actor}-changes-the-owners-role"),
            actor,
            "ordinary",
            json!({ "action": "setRole", "personId": "po", "role": "member" }),
            touches_owner,
        ));
    }
    cases.extend([
        change_case(
            "B2/an-admin-sets-another-admin-back-to-member".into(),
            "po",
            "ordinary",
            json!({ "action": "setRole", "personId": "pa", "role": "member" }),
            None,
        ),
        change_case(
            "B1/removing-yourself-is-leaving".into(),
            "pm",
            "ordinary",
            json!({ "action": "remove", "personId": "pm" }),
            None,
        ),
        change_case(
            "B1/a-person-who-is-not-in-the-project-cannot-be-removed-from-it".into(),
            "pa",
            "ordinary",
            json!({ "action": "remove", "personId": "lm" }),
            Some("PROJECT_MEMBER_NOT_FOUND"),
        ),
        change_case(
            "B7/nobody-is-added-to-a-github-backed-board".into(),
            "po",
            "githubBacked",
            json!({ "action": "add" }),
            Some("PROJECT_MEMBERS_ON_GITHUB"),
        ),
        change_case(
            "B7/nobody-is-added-to-a-goals-only-project".into(),
            "po",
            "goalsOnly",
            json!({ "action": "add" }),
            Some("PROJECT_IS_GOALS_ONLY"),
        ),
        change_case(
            "B7/a-member-learns-they-may-not-before-what-is-wrong-with-the-project".into(),
            "pm",
            "goalsOnly",
            json!({ "action": "add" }),
            forbidden,
        ),
        case(
            "B1/nobody-signed-in-is-a-stranger",
            "projectPeopleChange",
            json!({
                "kind": "projectPeopleChange", "project": people_project(),
                "change": { "action": "leave" },
            }),
            ok(json!({ "allowed": false, "code": "PROJECT_NOT_FOUND" })),
        ),
    ]);
    cases.extend(agent_change_cases());
    cases
}

/// Who puts an agent in a project, and who takes it out (B6, ADEV-1682).
fn agent_change_cases() -> Vec<Case> {
    let forbidden = Some("PROJECT_MEMBERS_FORBIDDEN");
    let hidden = Some("PROJECT_NOT_FOUND");
    let not_yours = Some("AGENT_NOT_YOURS");
    let only_member = Some("AGENTS_ARE_MEMBERS");
    let add = |agent: Value| json!({ "action": "add", "isAgent": true, "agent": agent });
    let own = |owner: &str| add(json!({ "ownerId": owner }));
    let mut cases = Vec::new();
    for actor in MATRIX_PEOPLE {
        let (in_project, manages) = match actor {
            "po" | "pa" => (true, true),
            "pm" | "pmla" | "pmlv" => (true, false),
            _ => (false, false),
        };
        // `None` is allowed. A stranger to the project hears only that there is none.
        let unless_hidden = |refusal| if in_project { refusal } else { hidden };
        let as_manager = unless_hidden(if manages { None } else { forbidden });
        let mut push = |what: &str, change: Value, code| {
            cases.push(change_case_in(
                agents_project(),
                format!("B6/{actor}-{what}"),
                actor,
                "ordinary",
                change,
                code,
            ));
        };
        push(
            "adds-a-shared-agent",
            add(json!({ "shared": true })),
            as_manager,
        );
        push("adds-their-own-agent", own(actor), unless_hidden(None));
        push(
            "adds-somebody-elses-agent",
            own("somebody"),
            unless_hidden(not_yours),
        );
        push(
            "removes-a-shared-agent",
            json!({ "action": "remove", "personId": "cl" }),
            as_manager,
        );
        push(
            "removes-pms-agent",
            json!({ "action": "remove", "personId": "pmag" }),
            if actor == "pm" { None } else { as_manager },
        );
    }
    let mut one = |name: &str, actor: &str, kind: &str, change: Value, code| {
        cases.push(change_case_in(
            agents_project(),
            format!("B6/{name}"),
            actor,
            kind,
            change,
            code,
        ));
    };
    one(
        "an-agent-nobody-describes-is-not-added",
        "po",
        "ordinary",
        json!({ "action": "add", "isAgent": true }),
        not_yours,
    );
    one(
        "an-agent-with-an-owner-is-theirs-even-when-called-shared",
        "po",
        "ordinary",
        add(json!({ "shared": true, "ownerId": "pm" })),
        not_yours,
    );
    one(
        "a-shared-agent-is-never-an-admin",
        "po",
        "ordinary",
        json!({ "action": "add", "role": "admin", "isAgent": true, "agent": { "shared": true } }),
        only_member,
    );
    one(
        "your-own-agent-is-never-an-admin",
        "pa",
        "ordinary",
        json!({ "action": "add", "role": "admin", "isAgent": true, "agent": { "ownerId": "pa" } }),
        only_member,
    );
    one(
        "an-agent-in-the-project-is-not-made-an-admin",
        "po",
        "ordinary",
        json!({ "action": "setRole", "personId": "cl", "role": "admin" }),
        only_member,
    );
    one(
        "an-owner-who-manages-nothing-does-not-change-their-agents-role",
        "pm",
        "ordinary",
        json!({ "action": "setRole", "personId": "pmag", "role": "admin" }),
        forbidden,
    );
    for (kind, project, code) in [
        (
            "githubBacked",
            "a-github-backed-board",
            "PROJECT_MEMBERS_ON_GITHUB",
        ),
        ("goalsOnly", "a-goals-only-project", "PROJECT_IS_GOALS_ONLY"),
    ] {
        one(
            &format!("no-shared-agent-joins-{project}"),
            "po",
            kind,
            add(json!({ "shared": true })),
            Some(code),
        );
        one(
            &format!("nobodys-own-agent-joins-{project}"),
            "pm",
            kind,
            own("pm"),
            Some(code),
        );
    }
    cases
}

fn people_request(viewer: &str, kind: &str) -> Value {
    json!({ "kind": "projectPeople", "userId": viewer, "project": people_project(), "projectKind": kind })
}

fn project_people_list_cases() -> Vec<Case> {
    let rule = "projectPeople";
    let both = json!(["member", "admin"]);
    let row = |id: &str, role: &str, choices: &Value, can_remove: bool| json!({ "userId": id, "role": role, "roleChoices": choices, "canRemove": can_remove });
    let none = json!([]);
    vec![
        case(
            "B1/an-admin-sees-everybody-and-manages-all-but-the-owner",
            rule,
            people_request("pa", "ordinary"),
            ok(json!({
                "role": "admin", "canManage": true, "canAdd": true, "cannotAddKey": null, "canLeave": true,
                "people": [
                    row("po", "owner", &none, false),
                    // Their own row: a role they may give up, and Leave instead of Remove.
                    row("pa", "admin", &both, false),
                    row("pm", "member", &both, true),
                    row("pmla", "member", &both, true),
                    row("pmlv", "member", &both, true),
                ],
            })),
        ),
        case(
            "B1/the-owner-manages-and-cannot-leave",
            rule,
            people_request("po", "ordinary"),
            ok(json!({ "role": "owner", "canManage": true, "canAdd": true, "canLeave": false })),
        ),
        case(
            "B1/a-member-sees-everybody-changes-nobody-and-may-leave",
            rule,
            people_request("pm", "ordinary"),
            ok(json!({
                "role": "member", "canManage": false, "canAdd": false, "cannotAddKey": null, "canLeave": true,
                "people": [
                    row("po", "owner", &none, false),
                    row("pa", "admin", &none, false),
                    row("pm", "member", &none, false),
                    row("pmla", "member", &none, false),
                    row("pmlv", "member", &none, false),
                ],
            })),
        ),
        case(
            "R8/somebody-on-one-list-sees-none-of-the-project",
            rule,
            people_request("lm", "ordinary"),
            ok(
                json!({ "role": null, "canManage": false, "canAdd": false, "canLeave": false, "people": [] }),
            ),
        ),
        case(
            "B7/a-goals-only-project-says-why-nobody-can-be-added",
            rule,
            people_request("po", "goalsOnly"),
            ok(
                json!({ "canManage": true, "canAdd": false, "cannotAddKey": "project_people.refused.goals_only" }),
            ),
        ),
        case(
            "B7/a-github-backed-board-says-why-nobody-can-be-added",
            rule,
            people_request("po", "githubBacked"),
            ok(
                json!({ "canManage": true, "canAdd": false, "cannotAddKey": "project_people.refused.on_github" }),
            ),
        ),
    ]
}

/// Agents that are in the project, wherever its people are shown (H1, H2, L5, L6; ADEV-1682).
fn agents_in_project_cases() -> Vec<Case> {
    let with_agents = |mut list: Value| {
        list["project"] = agents_project();
        list
    };
    let l1 = || with_agents(l1());
    let l2 = || with_agents(sibling("L2", json!({})));
    let access = |name: &'static str, agent: &str, list: Value, expect: Value| {
        case(
            name,
            "listAccess",
            json!({ "kind": "listAccess", "userId": agent, "list": list }),
            ok(expect),
        )
    };
    let member =
        || json!({ "canView": true, "canEditTasks": true, "canManage": false, "canDelete": false });
    let people = |viewer: &str| json!({ "kind": "projectPeople", "userId": viewer, "project": agents_project() });
    let agent = |id: &str, owner: Option<&str>, is_mine: bool, can_remove: bool| {
        json!({
            "userId": id, "role": "member", "roleChoices": [], "canRemove": can_remove,
            "agent": { "ownerId": owner, "isMine": is_mine },
        })
    };
    let both = json!([{ "role": "member", "seat": null }, { "role": "admin", "seat": "admin" }]);
    let departure = |actor: &str, person: &str, first: Value| {
        json!({
            "kind": "projectDeparture", "userId": actor, "personId": person,
            "project": agents_project(), "lists": [first, l2()],
        })
    };
    let seated = |id: &str| {
        let mut list = l1();
        if let Some(seats) = list["listMembers"].as_array_mut() {
            seats.push(seat(id, "member"));
        }
        list
    };
    vec![
        access(
            "H1/a-shared-agent-works-on-a-list-of-the-project",
            "cl",
            l1(),
            member(),
        ),
        access(
            "H1/a-personal-agent-works-on-a-list-of-the-project",
            "pmag",
            l1(),
            member(),
        ),
        access("H1/and-on-a-list-added-later", "pmag", l2(), member()),
        access(
            "H1/and-on-none-outside-it",
            "pmag",
            without_project(sibling("L9", json!({}))),
            json!({ "canView": false }),
        ),
        case(
            "H2/the-owner-sees-whose-each-agent-is-and-can-give-none-a-role",
            "projectPeople",
            people("po"),
            ok(json!({
                "canAdd": true, "canAddOwnAgent": true,
                "people": [
                    {}, {}, {}, {}, {},
                    agent("cl", None, false, true),
                    agent("pmag", Some("pm"), false, true),
                    agent("pmlaag", Some("pmla"), false, true),
                ],
            })),
        ),
        case(
            "H2/a-member-adds-and-removes-only-their-own-agent",
            "projectPeople",
            people("pm"),
            ok(json!({
                "canAdd": false, "canAddOwnAgent": true,
                "people": [
                    {}, {}, {}, {}, {},
                    agent("cl", None, false, false),
                    agent("pmag", Some("pm"), true, true),
                    agent("pmlaag", Some("pmla"), false, false),
                ],
            })),
        ),
        case(
            "H2/a-goals-only-project-takes-no-agents",
            "projectPeople",
            json!({
                "kind": "projectPeople", "userId": "po", "project": agents_project(),
                "projectKind": "goalsOnly",
            }),
            ok(json!({ "canAdd": false, "canAddOwnAgent": false })),
        ),
        case(
            "H2/a-guest-adds-no-agent-to-the-project",
            "listRoster",
            roster_request("lm", l1()),
            ok(json!({ "canAddToProject": false, "canAddOwnAgentToProject": false })),
        ),
        case(
            "H2/an-agent-in-the-project-is-not-taken-off-one-list",
            "listRoster",
            roster_request("la", l1()),
            ok(json!({
                "fromProject": [
                    {}, {}, {}, {}, {},
                    { "userId": "cl", "role": "member", "projectRole": "member", "listRoleChoices": both,
                      "canRemove": false, "canRemoveSeat": false, "canRemoveFromProject": false,
                      "agent": { "ownerId": null, "isMine": false } },
                    // Its owner is a member here, so it is never offered more than they have.
                    { "userId": "pmag", "listRoleChoices": [], "canRemove": false,
                      "agent": { "ownerId": "pm", "isMine": false } },
                    // Its owner is an admin by a seat of their own.
                    { "userId": "pmlaag", "listRoleChoices": both, "canRemove": false },
                ],
            })),
        ),
        case(
            "H2/nobody-makes-their-own-agent-an-admin-through-the-project",
            "listRoster",
            roster_request("pa", {
                let mut list = l1();
                if let Some(members) = list["project"]["members"].as_array_mut() {
                    members.push(json!({
                        "userId": "paag", "role": "member", "agent": { "ownerId": "pa" },
                    }));
                }
                list
            }),
            ok(json!({
                "canAddOwnAgentToProject": true,
                "fromProject": [
                    {}, {}, {}, {}, {}, {}, {}, {},
                    { "userId": "paag", "listRoleChoices": [], "projectRoleChoices": [],
                      "canRemoveFromProject": true, "agent": { "ownerId": "pa", "isMine": true } },
                ],
            })),
        ),
        case(
            "L5/an-agent-leaves-the-project-with-its-owner",
            "projectDeparture",
            departure("pa", "pm", l1()),
            ok(json!({ "loses": ["L1", "L2"], "stillOnLists": [], "agents": ["pmag"] })),
        ),
        case(
            "L6/the-owner-keeps-a-list-and-the-agent-still-leaves-the-project",
            "projectDeparture",
            departure("pa", "pmla", seated("pmlaag")),
            ok(json!({ "loses": ["L2"], "stillOnLists": ["L1"], "agents": ["pmlaag"] })),
        ),
        case(
            "L6/removing-an-agent-leaves-its-own-seat-and-offers-it-to-its-owner",
            "projectDeparture",
            departure("pm", "pmag", seated("pmag")),
            ok(json!({
                "loses": ["L2"], "stillOnLists": ["L1"], "alsoRemovable": ["L1"],
                "notRemovable": [], "agents": [],
            })),
        ),
        case(
            "L6/somebody-with-no-agents-takes-none",
            "projectDeparture",
            departure("pa", "pmlv", l1()),
            ok(json!({ "agents": [] })),
        ),
    ]
}

fn roster_request(viewer: &str, list: Value) -> Value {
    json!({ "kind": "listRoster", "userId": viewer, "list": list })
}

fn roster_cases() -> Vec<Case> {
    let rule = "listRoster";
    let ids = |ids: &[&str]| -> Value {
        Value::Array(ids.iter().map(|id| json!({ "userId": id })).collect())
    };
    // A project member's seat comes and goes with "admin on this list"; anybody else's is their place.
    let through_project =
        json!([{ "role": "member", "seat": null }, { "role": "admin", "seat": "admin" }]);
    let by_seat =
        json!([{ "role": "member", "seat": "member" }, { "role": "admin", "seat": "admin" }]);
    let nobody = ok(json!({
        "fromProject": [], "onlyOnList": [], "canAddToList": false, "canAddToProject": false, "leave": null,
    }));
    let mut github = roster_request("po", l1());
    github["projectKind"] = json!("githubBacked");
    vec![
        case(
            "R1/each-person-once-a-list-admin-manages-seats-and-never-the-project",
            rule,
            roster_request("la", l1()),
            ok(json!({
                "fromProject": [
                    { "userId": "po", "role": "admin", "projectRole": "owner", "listRole": null,
                      "showsEmail": false, "listRoleChoices": [], "canRemove": false, "canRemoveSeat": false,
                      "projectRoleChoices": [], "canRemoveFromProject": false },
                    { "userId": "pa", "role": "admin", "projectRole": "admin", "listRoleChoices": [], "canRemove": false },
                    { "userId": "pm", "role": "member", "projectRole": "member", "listRole": null,
                      "adminOnList": false, "showsEmail": false, "listRoleChoices": through_project,
                      "canRemove": false, "canRemoveSeat": false, "canRemoveFromProject": false },
                    { "userId": "pmla", "role": "admin", "projectRole": "member", "listRole": "admin",
                      "adminOnList": true, "showsEmail": true, "listRoleChoices": through_project,
                      "canRemove": false, "canRemoveSeat": true },
                    { "userId": "pmlv", "role": "member", "projectRole": "member", "listRole": "viewer",
                      "adminOnList": false, "canRemove": false },
                ],
                "onlyOnList": [
                    { "userId": "lo", "role": "owner", "projectRole": null, "listRoleChoices": [],
                      "canRemove": false, "canRemoveSeat": false },
                    { "userId": "la", "role": "admin", "canRemove": false },
                    { "userId": "lm", "role": "member", "listRoleChoices": by_seat, "canRemove": true, "canRemoveSeat": true },
                    { "userId": "ag", "role": "member", "canRemove": true },
                    { "userId": "lv", "role": "viewer", "canRemove": true },
                ],
                "canAddToList": true, "canAddToProject": false, "leave": "list",
            })),
        ),
        case(
            "R2/a-guest-sees-everybody-without-the-projects-addresses",
            rule,
            roster_request("lm", l1()),
            ok(json!({
                "fromProject": [
                    { "userId": "po", "showsEmail": false }, { "userId": "pa", "showsEmail": false },
                    { "userId": "pm", "showsEmail": false }, { "userId": "pmla", "showsEmail": true },
                    { "userId": "pmlv", "showsEmail": true },
                ],
                "onlyOnList": [
                    { "userId": "lo", "showsEmail": true, "listRoleChoices": [] },
                    { "userId": "la", "showsEmail": true, "listRoleChoices": [], "canRemove": false },
                    { "userId": "lm" }, { "userId": "ag" }, { "userId": "lv" },
                ],
                "canAddToList": false, "canAddToProject": false, "leave": "list",
            })),
        ),
        case(
            "R2/a-project-member-sees-every-address-and-leaves-the-project-not-the-list",
            rule,
            roster_request("pm", l1()),
            ok(json!({
                "fromProject": [
                    { "userId": "po", "showsEmail": true }, { "userId": "pa", "showsEmail": true },
                    { "userId": "pm", "showsEmail": true }, {}, {},
                ],
                "canAddToList": false, "canAddToProject": false, "leave": "project",
            })),
        ),
        case(
            "R1/a-project-admin-manages-the-list-and-the-project-from-it",
            rule,
            roster_request("pa", l1()),
            ok(json!({
                "fromProject": [
                    { "userId": "po", "projectRoleChoices": [], "canRemoveFromProject": false },
                    { "userId": "pa", "canRemoveFromProject": false },
                    { "userId": "pm", "listRoleChoices": through_project,
                      "projectRoleChoices": ["member", "admin"], "canRemoveFromProject": true },
                    {}, {},
                ],
                "onlyOnList": [
                    { "userId": "lo", "canRemove": false }, { "userId": "la", "canRemove": true },
                    {}, {}, {},
                ],
                "canAddToList": true, "canAddToProject": true, "leave": "project",
            })),
        ),
        case(
            "R1/the-list-owner-has-nothing-to-leave",
            rule,
            roster_request("lo", l1()),
            ok(json!({ "canAddToList": true, "canAddToProject": false, "leave": null })),
        ),
        case(
            "R3/people-of-another-list-are-never-in-it",
            rule,
            roster_request(
                "pm",
                sibling("L2", json!({ "listMembers": [seat("two", "member")] })),
            ),
            ok(json!({
                "fromProject": ids(&["po", "pa", "pm", "pmla", "pmlv"]),
                "onlyOnList": ids(&["other", "two"]),
            })),
        ),
        case(
            "R4/a-stranger-on-a-public-list-gets-an-empty-roster",
            rule,
            roster_request(
                "x",
                sibling(
                    "L3",
                    json!({ "privacy": "PUBLIC", "publicListType": "copy_only" }),
                ),
            ),
            nobody.clone(),
        ),
        case(
            "R4/a-read-only-seat-gets-an-empty-roster-as-today",
            rule,
            roster_request("lv", l1()),
            nobody.clone(),
        ),
        case(
            "R4/nobody-signed-in-gets-an-empty-roster",
            rule,
            json!({ "kind": "listRoster", "list": l1() }),
            nobody,
        ),
        case(
            "R6/a-project-member-made-admin-here-and-set-back-has-no-seat-left",
            rule,
            roster_request(
                "la",
                json!({ "ownerId": "lo", "project": people_project(), "listMembers": [
                    seat("la", "admin"), seat("pm", "admin"),
                ] }),
            ),
            ok(json!({ "fromProject": [
                {}, {},
                { "userId": "pm", "role": "admin", "adminOnList": true, "listRoleChoices": through_project },
                {}, {},
            ] })),
        ),
        case(
            "R11/a-list-in-no-project-has-only-its-own-people",
            rule,
            roster_request("la", without_project(l1())),
            ok(json!({
                "fromProject": [],
                "onlyOnList": ids(&["lo", "la", "pmla", "lm", "ag", "lv", "pmlv"]),
                "canAddToList": true, "canAddToProject": false, "leave": "list",
            })),
        ),
        case(
            "R11/nobody-is-added-to-or-taken-off-a-github-backed-board",
            rule,
            github,
            ok(json!({
                "onlyOnList": [{ "userId": "lo" }, { "userId": "la", "listRoleChoices": [], "canRemove": false }, {}, {}, {}],
                "canAddToList": false, "canAddToProject": false,
            })),
        ),
    ]
}

fn access_change_cases() -> Vec<Case> {
    let rule = "projectAccessChange";
    let request = |lists: Value, from: Value, to: Value| json!({ "kind": "projectAccessChange", "lists": lists, "from": from, "to": to });
    let answer = |gains: Value, loses: Value, role_changes: Value| {
        ok(json!({ "gains": gains, "loses": loses, "roleChanges": role_changes, "namesShown": 3 }))
    };
    let l9 = json!({ "id": "L9", "ownerId": "lo", "listMembers": [seat("nine", "member")] });
    let second =
        json!({ "ownerId": "qo", "members": [seat("qm", "member"), seat("pm", "member")] });
    let public = sibling("L3", json!({ "privacy": "PUBLIC" }));
    vec![
        case(
            "M1/a-list-moving-in-is-gained-by-everybody-in-the-project",
            rule,
            request(json!([l9]), Value::Null, people_project()),
            answer(
                json!(["po", "pa", "pm", "pmla", "pmlv"]),
                json!([]),
                json!([]),
            ),
        ),
        case(
            "M2/a-list-moving-out-is-lost-by-those-without-a-seat",
            rule,
            request(json!([l1()]), people_project(), Value::Null),
            answer(json!([]), json!(["po", "pa", "pm"]), json!(["pmlv"])),
        ),
        case(
            "M3/a-list-changing-project-names-both-sides-and-not-whoever-is-in-both",
            rule,
            request(json!([l1()]), people_project(), second),
            answer(json!(["qo", "qm"]), json!(["po", "pa"]), json!(["pmlv"])),
        ),
        case(
            "M8/nobody-loses-a-public-list-but-their-role-on-it-changes",
            rule,
            request(json!([public]), people_project(), Value::Null),
            answer(
                json!([]),
                json!([]),
                json!(["po", "pa", "pm", "pmla", "pmlv"]),
            ),
        ),
        case(
            "L10/deleting-the-project-names-whoever-loses-any-of-its-lists",
            rule,
            request(
                json!([l1(), sibling("L2", json!({}))]),
                people_project(),
                Value::Null,
            ),
            answer(
                json!([]),
                json!(["po", "pa", "pm", "pmla", "pmlv"]),
                json!([]),
            ),
        ),
        case(
            "L10/a-project-with-no-lists-takes-nothing-from-anybody",
            rule,
            request(json!([]), people_project(), Value::Null),
            answer(json!([]), json!([]), json!([])),
        ),
    ]
}

fn departure_cases() -> Vec<Case> {
    let rule = "projectDeparture";
    let lists = json!([
        l1(),
        sibling("L2", json!({})),
        // Theirs: they stay its owner, and nobody may take them off it.
        sibling("Lown", json!({ "ownerId": "pmla" })),
    ]);
    let request = |actor: &str, person: &str| {
        json!({
            "kind": "projectDeparture", "userId": actor, "personId": person,
            "project": people_project(), "lists": lists,
        })
    };
    vec![
        case(
            "L1/somebody-here-only-through-the-project-loses-every-list",
            rule,
            request("pa", "pm"),
            ok(json!({
                "loses": ["L1", "L2", "Lown"], "stillOnLists": [], "alsoRemovable": [], "notRemovable": [],
            })),
        ),
        case(
            "L2/seats-of-their-own-stay-and-are-named",
            rule,
            request("pa", "pmla"),
            ok(json!({
                "loses": ["L2"], "stillOnLists": ["L1", "Lown"],
                "alsoRemovable": ["L1"], "notRemovable": ["Lown"],
            })),
        ),
        case(
            "L3/also-from-lists-covers-only-lists-the-remover-manages",
            rule,
            request("pm", "pmla"),
            ok(json!({
                "stillOnLists": ["L1", "Lown"], "alsoRemovable": [], "notRemovable": ["L1", "Lown"],
            })),
        ),
        case(
            "L8/leaving-by-yourself-names-the-lists-and-offers-nothing-more",
            rule,
            request("pmla", "pmla"),
            ok(json!({
                "loses": ["L2"], "stillOnLists": ["L1", "Lown"],
                "alsoRemovable": [], "notRemovable": ["L1", "Lown"],
            })),
        ),
    ]
}

fn project_people_cases() -> Vec<Case> {
    let l1 = l1();
    let l2 = sibling("L2", json!({}));
    let later = sibling("later", json!({ "ownerId": "po" }));
    let column = {
        let mut project = people_project();
        project["lists"] = json!([{ "listMembers": [
            seat("lo", "admin"), seat("la", "admin"), seat("lm", "member"), seat("lv", "viewer"),
        ] }]);
        sibling("S", json!({ "listType": "status", "project": project }))
    };
    let l9 = without_project(sibling("L9", json!({})));
    let copy_only = sibling(
        "L3",
        json!({ "privacy": "PUBLIC", "publicListType": "copy_only" }),
    );
    let collaborative = sibling(
        "L4",
        json!({ "privacy": "PUBLIC", "publicListType": "collaborative" }),
    );
    let mut cases = Vec::new();
    // Columns: po pa pm lo la lm lv pmla pmlv x
    for (row, list, field, creator, answers) in [
        ("A1/open-L1", &l1, "canView", None, "yyyyyyyyyn"),
        (
            "A2/add-a-task-to-L1",
            &l1,
            "canEditTasks",
            None,
            "yyyyyynyyn",
        ),
        (
            "A2/change-somebody-elses-task-on-L1",
            &l1,
            "canEditTask",
            Some("someone"),
            "yyyyyynyyn",
        ),
        (
            "A6/change-L1s-settings",
            &l1,
            "canManage",
            None,
            "yynyynnynn",
        ),
        (
            "A7/manage-L1s-people",
            &l1,
            "canManageMembers",
            None,
            "yynyynnynn",
        ),
        ("A8/delete-L1", &l1, "canDelete", None, "nnnynnnnnn"),
        ("A9/open-L2", &l2, "canView", None, "yyynnnnyyn"),
        (
            "A10/open-a-list-added-later",
            &later,
            "canView",
            None,
            "yyynnnnyyn",
        ),
        (
            "A11/use-the-boards-columns",
            &column,
            "canView",
            None,
            "yyyyyyyyyn",
        ),
        (
            "A13/open-L9-outside-the-project",
            &l9,
            "canView",
            None,
            "nnnnnnnnnn",
        ),
        (
            "A14/change-a-task-on-the-public-L3",
            &copy_only,
            "canEditTask",
            Some("someone"),
            "yyynnnnyyn",
        ),
        (
            "A14/read-the-public-L3",
            &copy_only,
            "canView",
            None,
            "yyyyyyyyyy",
        ),
        (
            "A15/change-somebody-elses-task-on-the-collaborative-L4",
            &collaborative,
            "canEditTask",
            Some("someone"),
            "yynnnnnnnn",
        ),
        (
            "A15/add-a-task-to-the-collaborative-L4",
            &collaborative,
            "canEditTasks",
            None,
            "yyyyyyyyyy",
        ),
    ] {
        cases.extend(access_row(row, list, field, creator, answers));
    }
    cases.push(case(
        "A15/a-stranger-changes-their-own-task-on-the-collaborative-L4",
        "listAccess",
        json!({ "kind": "listAccess", "userId": "x", "taskCreatorId": "x", "list": collaborative }),
        ok(json!({ "canEditTask": true, "canManage": false })),
    ));
    cases.extend(project_change_cases());
    cases.extend(project_people_list_cases());
    cases.extend(roster_cases());
    cases.extend(access_change_cases());
    cases.extend(departure_cases());
    cases.extend(agents_in_project_cases());
    cases
}

/// The text of `project-people.json` (ADEV-1579).
pub fn project_people_fixture() -> Result<String, String> {
    render(
        project_people_cases(),
        "crates/astrid-rules/src/project_people.rs, crates/astrid-rules/src/permissions/mod.rs (listAccess)",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/project_people.rs — core-first (ADEV-1579). The access test matrix of astrid-web docs/specs/PROJECT_MEMBERSHIP.md, for every row a pure rule decides; each name starts with its row there. Moving a list (M4 to M7) is list-project-moves.json.",
        }),
    )
}

/// The lists every `sidebar` case sees: two projects' lists, a board column and a label inside
/// one, a favourite inside one, a list naming a project the reader cannot see, and a plain list.
fn sidebar_lists() -> Value {
    json!([
        { "id": "web", "name": "Web", "projectId": "astrid" },
        { "id": "api", "name": "api", "projectId": "astrid" },
        { "id": "starred", "name": "Roadmap", "projectId": "astrid",
          "isFavorite": true, "favoriteOrder": 0 },
        { "id": "doing", "name": "Doing", "projectId": "astrid", "listType": "status" },
        { "id": "bug", "name": "Bug", "projectId": "astrid", "listType": "label" },
        { "id": "garden", "name": "Garden", "projectId": "home" },
        { "id": "secret", "name": "Elsewhere", "projectId": "unseen" },
        { "id": "groceries", "name": "Groceries" },
    ])
}

/// The projects the reader can see: one with lists, one with a list, one with none, and one with
/// no name but a key. Astrid's nested `lists` is stale — it still claims Garden, which moved to
/// Home since the projects were read.
fn sidebar_projects() -> Value {
    json!([
        { "id": "home", "name": "home", "color": "#22c55e" },
        { "id": "astrid", "name": "Astrid", "color": "#ef4444",
          "lists": [{ "id": "web", "name": "Web" }, { "id": "garden", "name": "Garden" }] },
        { "id": "empty", "name": "Someday" },
        { "id": "keyed", "name": "", "key": "MOB" },
    ])
}

/// `sidebar` over [`sidebar_lists`], with `projects` as given (`null` is Project Mode off).
fn sidebar(lists: Value, projects: Value) -> Value {
    json!({ "kind": "sidebar", "lists": lists, "projects": projects })
}

/// A project row as the section draws it: its id, name and the ids of the lists under it.
fn project_row(id: &str, name: &str, list_ids: &[&str]) -> Value {
    let lists: Vec<Value> = list_ids.iter().map(|id| json!({ "id": id })).collect();
    json!({ "id": id, "name": name, "lists": lists })
}

/// The sidebar's Projects section (AWTD-1681, docs/CONTRACTS.md D70).
///
/// Web's `components/TaskManager/Sidebar/ProjectsSection.tsx` (AWTD-1660) is the behaviour; the
/// decisions it left implicit — which list belongs where when two sources disagree, the order of
/// the lists under a project — are settled in `rows::sidebar` and written out here.
fn sidebar_projects_cases() -> Vec<Case> {
    let rule = "sidebar_projects";
    vec![
        case(
            "mode-off/no-section-whatever-projects-exist",
            rule,
            sidebar(sidebar_lists(), Value::Null),
            ok(json!({ "projects": null })),
        ),
        case(
            "mode-on/no-projects-draws-no-section",
            rule,
            sidebar(sidebar_lists(), json!([])),
            ok(json!({ "projects": null })),
        ),
        case(
            "projects/every-visible-project-by-name-each-with-its-own-lists",
            rule,
            sidebar(sidebar_lists(), sidebar_projects()),
            ok(json!({ "projects": [
                project_row("astrid", "Astrid", &["api", "starred", "web"]),
                project_row("home", "home", &["garden"]),
                project_row("keyed", "MOB", &[]),
                project_row("empty", "Someday", &[]),
            ] })),
        ),
        case(
            "projects/a-project-with-no-lists-is-still-a-row",
            rule,
            sidebar(
                json!([{ "id": "groceries", "name": "Groceries" }]),
                json!([{ "id": "empty", "name": "Someday" }]),
            ),
            ok(
                json!({ "projects": [{ "id": "empty", "name": "Someday", "color": "#3b82f6", "lists": [] }] }),
            ),
        ),
        case(
            "lists/a-list-claimed-by-two-projects-sits-under-its-own-projectId-once",
            rule,
            sidebar(
                json!([
                    { "id": "garden", "name": "Garden", "projectId": "home" },
                    { "id": "garden", "name": "Garden", "projectId": "home" },
                ]),
                sidebar_projects(),
            ),
            ok(json!({ "projects": [
                project_row("astrid", "Astrid", &[]),
                project_row("home", "home", &["garden"]),
                project_row("keyed", "MOB", &[]),
                project_row("empty", "Someday", &[]),
            ] })),
        ),
        case(
            "favorites/a-favourite-in-a-project-is-in-favorites-and-under-the-project",
            rule,
            sidebar(
                sidebar_lists(),
                json!([{ "id": "astrid", "name": "Astrid" }]),
            ),
            ok(json!({
                "favorites": [{ "id": "starred" }],
                "projects": [project_row("astrid", "Astrid", &["api", "starred", "web"])],
            })),
        ),
        case(
            "lists/the-lists-section-keeps-project-lists-and-columns-labels-stay-out",
            rule,
            sidebar(sidebar_lists(), sidebar_projects()),
            ok(json!({ "lists": [
                { "id": "api" }, { "id": "secret" }, { "id": "garden" },
                { "id": "groceries" }, { "id": "web" },
            ] })),
        ),
        case(
            "badges/lists-under-a-project-carry-their-badge",
            rule,
            json!({ "kind": "sidebar", "lists": [{ "id": "web", "name": "Web", "projectId": "astrid", "taskCount": 90 }],
                    "badges": { "web": 4 }, "projects": [{ "id": "astrid", "name": "Astrid" }] }),
            ok(
                json!({ "projects": [{ "id": "astrid", "lists": [{ "id": "web", "taskCount": 4 }] }] }),
            ),
        ),
        case(
            "order/the-sections-top-to-bottom-are-named-on-the-wire",
            rule,
            sidebar(sidebar_lists(), Value::Null),
            ok(json!({ "order": [
                "myTasks", "favorites", "projects", "lists", "publicSharedLists", "publicLists",
            ] })),
        ),
        case(
            "public/each-public-section-shows-two-and-says-there-are-more-adev-1042",
            rule,
            json!({ "kind": "sidebar", "viewerId": "me", "lists": [],
                    "publicSharedLists": [
                        { "id": "a", "name": "A", "privacy": "PUBLIC", "ownerId": "other" },
                        { "id": "mine", "name": "Mine", "privacy": "PUBLIC", "ownerId": "me" },
                        { "id": "b", "name": "B", "privacy": "PUBLIC", "ownerId": "other" },
                        { "id": "c", "name": "C", "privacy": "PUBLIC", "ownerId": "other" },
                    ],
                    "publicLists": [
                        { "id": "s1", "name": "S1", "privacy": "PUBLIC", "ownerId": "other" },
                        { "id": "s2", "name": "S2", "privacy": "PUBLIC", "ownerId": "other" },
                    ] }),
            ok(json!({
                "publicSharedLists": { "lists": [{ "id": "a" }, { "id": "b" }], "total": 3, "seeAll": true },
                "publicLists": { "lists": [{ "id": "s1" }, { "id": "s2" }], "total": 2, "seeAll": false },
            })),
        ),
        case(
            "public/lists-keep-a-public-list-only-when-the-reader-manages-it-adev-1042",
            rule,
            json!({ "kind": "sidebar", "viewerId": "me", "lists": [
                        { "id": "mine", "name": "Mine", "privacy": "PUBLIC", "ownerId": "me" },
                        { "id": "theirs", "name": "Theirs", "privacy": "PUBLIC", "ownerId": "other" },
                        { "id": "plain", "name": "Plain" },
                    ] }),
            ok(json!({ "lists": [{ "id": "mine" }, { "id": "plain" }],
                       "publicSharedLists": null, "publicLists": null })),
        ),
    ]
}

/// Runs every case through the door, checks it against what a person wrote down, and renders the
/// fixture.
fn render(cases: Vec<Case>, generated_from: &str, extra: Value) -> Result<String, String> {
    let mut recorded = Vec::new();
    for case in cases {
        let answer: Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .map_err(|error| format!("{}: the door answered non-JSON: {error}", case.name))?;
        if !contains(&answer, &case.expect) {
            return Err(format!(
                "{}: expected {} but the rule answered {}",
                case.name, case.expect, answer
            ));
        }
        recorded.push(json!({
            "name": case.name,
            "rule": case.rule,
            "request": case.request,
            "answer": answer,
        }));
    }
    let mut fixture = json!({
        "$comment": "GENERATED by astrid-core `cargo xtask gen-core-contracts` — do not edit. Source of truth: astrid-core (a core-first contract; contracts/README.md).",
        "generatedFrom": generated_from,
        "door": "astrid_rules::rules::run_json — the WebAssembly build's runJson. Send `request`, expect `answer`.",
        "cases": recorded,
    });
    if let (Value::Object(fixture), Value::Object(extra)) = (&mut fixture, extra) {
        fixture.extend(extra);
    }
    serde_json::to_string_pretty(&fixture)
        .map(|text| text + "\n")
        .map_err(|error| error.to_string())
}

/// The text of `waiting.json`, or the first case whose answer is not what its `expect` says.
pub fn waiting_fixture() -> Result<String, String> {
    render(
        waiting_cases(),
        "crates/astrid-rules/src/waiting.rs, crates/astrid-rules/src/board.rs (presets)",
        json!({ "waitingNeedsCondition": "WAITING_NEEDS_CONDITION", "handoffSourceDone": "HANDOFF_SOURCE_DONE" }),
    )
}

/// The text of `list-default-picks.json` (task 92830d81).
pub fn list_default_picks_fixture() -> Result<String, String> {
    render(
        list_default_picks_cases(),
        "crates/astrid-rules/src/rows/list_default_picks.rs",
        json!({
            "canonicalSource": "astrid-web components/list-admin/DefaultTaskSettingsSection.tsx — its repeat and when options are inline SelectItems, so there is no table to export and the rule is core-first. Web's TimePicker is free-form, so the hours are the native clients'.",
        }),
    )
}

/// The text of `recently-completed-picks.json` (ADEV-577).
pub fn recently_completed_picks_fixture() -> Result<String, String> {
    render(
        recently_completed_picks_cases(),
        "crates/astrid-rules/src/rows/recently_completed_picks.rs",
        json!({
            "canonicalSource": "astrid-web lib/recently-completed-presets.ts (RECENTLY_COMPLETED_PRESETS, findPresetForWindow) — its table written out by hand, in its order. No exporter driver reads it yet, so the rule is core-first and web's table should be compared against this file.",
        }),
    )
}

/// The Recently completed window picker (ADEV-577): web's `RECENTLY_COMPLETED_PRESETS` written out
/// in its order, with the row each stored window ticks.
///
/// The rows are spelled out rather than computed, so the fixture cannot agree with the rule by
/// sharing its table.
fn recently_completed_picks_cases() -> Vec<Case> {
    let rule = "rows::recently_completed_picks";
    let days = |amount: i64| json!({ "kind": "duration", "amount": amount, "unit": "day" });
    let rows = |selected: Option<usize>| {
        let table = [
            ("recently_completed.preset.default_24h", Value::Null),
            ("recently_completed.preset.last_7_days", days(7)),
            ("recently_completed.preset.last_14_days", days(14)),
            ("recently_completed.preset.last_28_days", days(28)),
            ("recently_completed.preset.last_30_days", days(30)),
            (
                "recently_completed.preset.since_last_sunday",
                json!({ "kind": "since-weekday", "weekday": 0 }),
            ),
            (
                "recently_completed.preset.since_last_monday",
                json!({ "kind": "since-weekday", "weekday": 1 }),
            ),
            (
                "recently_completed.preset.since_first_of_month",
                json!({ "kind": "since-day-of-month", "day": 1 }),
            ),
            ("recently_completed.preset.since_specific_date", Value::Null),
        ];
        Value::Array(
            table
                .into_iter()
                .enumerate()
                .map(|(at, (key, window))| {
                    json!({ "key": key, "window": window, "isSelected": selected == Some(at) })
                })
                .collect(),
        )
    };
    let ask = |window: Value| {
        let mut request = json!({ "kind": "recentlyCompletedPicks" });
        if !window.is_null() {
            request["window"] = window;
        }
        request
    };
    vec![
        case(
            "unset/the-legacy-24-hour-default",
            rule,
            ask(Value::Null),
            ok(rows(Some(0))),
        ),
        case("duration/7-days", rule, ask(days(7)), ok(rows(Some(1)))),
        case("duration/30-days", rule, ask(days(30)), ok(rows(Some(4)))),
        case(
            "weekday/since-last-sunday",
            rule,
            ask(json!({ "kind": "since-weekday", "weekday": 0 })),
            ok(rows(Some(5))),
        ),
        case(
            "weekday/since-last-monday",
            rule,
            ask(json!({ "kind": "since-weekday", "weekday": 1 })),
            ok(rows(Some(6))),
        ),
        case(
            "day-of-month/the-1st",
            rule,
            ask(json!({ "kind": "since-day-of-month", "day": 1 })),
            ok(rows(Some(7))),
        ),
        case(
            "date/any-date-is-the-specific-date-row",
            rule,
            ask(json!({ "kind": "since-date", "date": "2026-11-01" })),
            ok(rows(Some(8))),
        ),
        case(
            "unrecognised/a-window-no-row-offers-ticks-nothing",
            rule,
            ask(days(3)),
            ok(rows(None)),
        ),
        case(
            "unrecognised/the-15th-is-not-the-1st",
            rule,
            ask(json!({ "kind": "since-day-of-month", "day": 15 })),
            ok(rows(None)),
        ),
    ]
}

/// The text of `view-options.json` (ADEV-1043).
pub fn view_options_fixture() -> Result<String, String> {
    render(
        view_options_cases(),
        "crates/astrid-rules/src/rows/view_options.rs",
        json!({
            "canonicalSource": "astrid-web lib/board-done-since.ts (DONE_SINCE_PRESETS, doneSinceCutoff) and astrid-ios Core/Board/DoneSince.swift, written out by hand: core-first (ADEV-1043). The sort and filter option sets are filterOptions, in iOS's order.",
        }),
    )
}

/// The text of `list-filter-options.json` (ADEV-1053).
pub fn list_filter_options_fixture() -> Result<String, String> {
    render(
        list_filter_options_cases(),
        "crates/astrid-rules/src/rows/filter_picks.rs",
        json!({
            "canonicalSource": "astrid-ios Astrid App/Views/Lists/ListSortFiltersTab.swift and its Mac twin Astrid Mac/Views/MacListFilter.swift, written out by hand: core-first, on disagreement follow iOS (ADEV-1053). Web's components/list-settings/filter-options.tsx offers the same values; its words are its own until it moves onto this rule.",
        }),
    )
}

/// iOS's Sort & Filters sheet (ADEV-1053): its groups, choices, order and keys, with the saved
/// choice ticked, Policy offered only where stated or saved, and "In a public list" only while
/// saved.
///
/// Written out row by row so the fixture cannot agree with the rule by sharing its table.
fn list_filter_options_cases() -> Vec<Case> {
    let rule = "rows::filter_picks::options";
    type Rows = &'static [(&'static str, &'static str)];
    let group = |field: &str, title: &str, rows: Rows, selected: &str, extra: Vec<Value>| {
        let mut picks: Vec<Value> = rows
            .iter()
            .map(|(value, key)| {
                json!({ "field": field, "value": value, "titleKey": key, "isSelected": *value == selected })
            })
            .collect();
        picks.extend(extra);
        json!({ "field": field, "titleKey": title, "kind": "single", "picks": picks })
    };
    // "Board state" (ADEV-1448): each row is a column's id, its name, whether it is shown and what
    // a tap writes. `summary` is the closed control's words.
    type States = &'static [(&'static str, &'static str, bool, Option<&'static str>)];
    let states = |rows: States, summary: Value, show_all: bool| {
        let toggles: Vec<Value> = rows
            .iter()
            .map(|(id, title, shown, value)| {
                json!({ "id": id, "title": title, "isShown": shown, "value": value })
            })
            .collect();
        let mut multi = json!({ "toggles": toggles, "summary": summary });
        if show_all {
            multi["showAll"] = json!({ "titleKey": "filter.states.show_all", "value": null });
        }
        json!({
            "field": "filterHiddenStatuses", "titleKey": "filter.states.title", "kind": "multi",
            "picks": [], "multi": multi,
        })
    };
    let all_states = || {
        states(
            &[
                ("waiting", "Waiting", true, Some("waiting")),
                ("__inbox__", "Ideas/Inbox", true, Some("__inbox__")),
                ("ready", "Ready", true, Some("ready")),
                ("doing", "Doing", true, Some("doing")),
                ("__done__", "Done", true, Some("__done__")),
            ],
            json!({ "titleKey": "filter.states.all", "shown": 5, "total": 5 }),
            false,
        )
    };
    // Waiting and Done hidden, on a board with a column of its own and a renamed default.
    let custom_states = || {
        json!([
            { "role": "custom-qa", "name": "QA", "order": 1 },
            { "role": "doing", "name": "Building", "order": 0 },
        ])
    };
    let two_hidden = || {
        states(
            &[
                ("waiting", "Waiting", false, Some("__done__")),
                (
                    "__inbox__",
                    "Ideas/Inbox",
                    true,
                    Some("waiting,__done__,__inbox__"),
                ),
                ("ready", "Ready", true, Some("waiting,__done__,ready")),
                ("doing", "Building", true, Some("waiting,__done__,doing")),
                ("custom-qa", "QA", true, Some("waiting,__done__,custom-qa")),
                ("__done__", "Done", false, Some("waiting")),
            ],
            json!({ "titleKey": "filter.states.shown", "shown": 4, "total": 6 }),
            true,
        )
    };
    const COMPLETION: Rows = &[
        ("default", "lists.incomplete_completed_recently"),
        ("all", "lists.all"),
        ("completed", "tasks.completed"),
        ("incomplete", "tasks.incomplete"),
    ];
    const ASSIGNEE: Rows = &[
        ("all", "lists.all"),
        ("current_user", "lists.me"),
        ("not_current_user", "lists.not_me"),
        ("unassigned", "assignee.unassigned"),
    ];
    const DUE: Rows = &[
        ("all", "lists.all"),
        ("overdue", "lists.overdue"),
        ("today", "time.today"),
        ("this_week", "lists.this_week"),
        ("this_month", "lists.this_month"),
        ("no_date", "lists.no_date"),
    ];
    const PRIORITY: Rows = &[
        ("all", "lists.all_priorities"),
        ("3", "lists.highest_priority"),
        ("2", "lists.high_priority"),
        ("1", "lists.medium_priority"),
        ("0", "lists.low_priority"),
    ];
    const ASSIGNED_BY: Rows = &[
        ("all", "lists.all"),
        ("current_user", "lists.me"),
        ("not_current_user", "lists.not_me"),
    ];
    const REPEATING: Rows = &[
        ("all", "lists.all"),
        ("not_repeating", "lists.not_repeating"),
        ("daily", "repeating.daily"),
        ("weekly", "repeating.weekly"),
        ("monthly", "repeating.monthly"),
        ("yearly", "repeating.yearly"),
        ("custom", "repeating.custom"),
    ];
    const IN_LISTS: Rows = &[
        ("dont_filter", "lists.all_tasks"),
        ("in_list", "lists.in_any_list"),
        ("not_in_list", "lists.not_in_any_list"),
    ];
    const SORT: Rows = &[
        ("auto", "lists.auto"),
        ("manual", "lists.manual"),
        ("when", "lists.due_date"),
        ("priority", "tasks.priority"),
        ("createdAt", "lists.created_date"),
        ("completedAt", "lists.recently_completed"),
    ];
    const PROJECT_SORT: Rows = &[
        ("auto", "lists.auto"),
        ("list", "sort.list"),
        ("manual", "lists.manual"),
        ("when", "lists.due_date"),
        ("priority", "tasks.priority"),
        ("createdAt", "lists.created_date"),
        ("completedAt", "lists.recently_completed"),
    ];
    let policy = |selected: bool| json!({ "field": "sortBy", "value": "policy", "titleKey": "lists.sort_policy", "isSelected": selected });
    // The sheet with each group's selection, the extra picks for "in lists" and the sort.
    struct Sheet {
        filtered: bool,
        completion: &'static str,
        priority: &'static str,
        states: Value,
        in_lists: &'static str,
        in_lists_extra: Vec<Value>,
        sort_rows: Rows,
        sort: &'static str,
        sort_extra: Vec<Value>,
    }
    let sheet = |s: Sheet| {
        ok(json!({
            "isFiltered": s.filtered,
            "groups": [
                group("filterCompletion", "lists.task_completion", COMPLETION, s.completion, vec![]),
                group("filterAssignee", "tasks.assignee", ASSIGNEE, "all", vec![]),
                group("filterDueDate", "tasks.due_date", DUE, "all", vec![]),
                group("filterPriority", "tasks.priority", PRIORITY, s.priority, vec![]),
                group("filterAssignedBy", "lists.assigned_by", ASSIGNED_BY, "all", vec![]),
                s.states,
                group("filterRepeating", "lists.repeating", REPEATING, "all", vec![]),
                group("filterInLists", "lists.list_membership", IN_LISTS, s.in_lists, s.in_lists_extra),
                group("sortBy", "lists.sort_by", s.sort_rows, s.sort, s.sort_extra),
            ],
        }))
    };
    let plain = || Sheet {
        filtered: false,
        completion: "default",
        priority: "all",
        states: all_states(),
        in_lists: "dont_filter",
        in_lists_extra: vec![],
        sort_rows: SORT,
        sort: "auto",
        sort_extra: vec![],
    };
    let project_rule = "rows::filter_picks::project_view_options";
    // Two lists of the project and one that is not.
    let project_lists = || {
        json!([
            { "id": "web", "name": "Web", "projectId": "p1", "createdAt": "2026-01-01T00:00:00.000Z" },
            { "id": "ios", "name": "iOS", "projectId": "p1", "createdAt": "2026-02-01T00:00:00.000Z" },
            { "id": "home", "name": "Home" },
        ])
    };
    let also_in = |selected: &str| -> Vec<Value> {
        [("ios", "iOS"), ("web", "Web")]
            .iter()
            .map(|(id, name)| {
                json!({ "field": "filterInLists", "value": format!("list:{id}"), "titleKey": "filter.lists.also_in", "title": name, "isSelected": *id == selected })
            })
            .collect()
    };
    let ask = |list: Value| json!({ "kind": "listFilterOptions", "list": list });
    vec![
        case(
            "unset/every-group-ticks-its-default",
            rule,
            ask(json!({ "id": "l1", "name": "Work" })),
            sheet(plain()),
        ),
        case(
            "saved/recently-completed-sort-and-a-priority",
            rule,
            ask(
                json!({ "id": "l1", "name": "Work", "sortBy": "completedAt", "filterPriority": "3", "filterCompletion": "all" }),
            ),
            sheet(Sheet {
                filtered: true,
                completion: "all",
                priority: "3",
                sort: "completedAt",
                ..plain()
            }),
        ),
        case(
            "policy/stated-offers-the-policy-sort-last",
            rule,
            json!({ "kind": "listFilterOptions", "list": { "id": "l1", "name": "Work" }, "policyStated": true }),
            sheet(Sheet {
                sort_extra: vec![policy(false)],
                ..plain()
            }),
        ),
        case(
            "policy/saved-without-a-policy-is-still-offered-and-ticked",
            rule,
            ask(json!({ "id": "l1", "name": "Work", "sortBy": "policy" })),
            sheet(Sheet {
                sort: "policy",
                sort_extra: vec![policy(true)],
                ..plain()
            }),
        ),
        case(
            "in-lists/public-lists-only-while-saved",
            rule,
            ask(json!({ "id": "l1", "name": "Work", "filterInLists": "public_lists" })),
            sheet(Sheet {
                filtered: true,
                in_lists: "public_lists",
                in_lists_extra: vec![
                    json!({ "field": "filterInLists", "value": "public_lists", "titleKey": "filter.lists.public", "isSelected": true }),
                ],
                ..plain()
            }),
        ),
        case(
            "in-lists/also-in-each-other-list-by-name",
            rule,
            json!({
                "kind": "listFilterOptions",
                "list": { "id": "l1", "name": "Work", "filterInLists": "list:l2" },
                "lists": [
                    { "id": "l1", "name": "Work" },
                    { "id": "l2", "name": "home" },
                    { "id": "l3", "name": "Alpha" },
                ],
            }),
            sheet(Sheet {
                filtered: true,
                in_lists: "list:l2",
                in_lists_extra: vec![
                    json!({ "field": "filterInLists", "value": "list:l3", "titleKey": "filter.lists.also_in", "title": "Alpha", "isSelected": false }),
                    json!({ "field": "filterInLists", "value": "list:l2", "titleKey": "filter.lists.also_in", "title": "home", "isSelected": true }),
                ],
                ..plain()
            }),
        ),
        case(
            "unrecognised/a-value-no-pick-offers-ticks-nothing",
            rule,
            ask(json!({ "id": "l1", "name": "Work", "sortBy": "next_quarter" })),
            sheet(Sheet {
                sort: "next_quarter",
                ..plain()
            }),
        ),
        case(
            "board-state/the-boards-own-columns-with-two-hidden",
            rule,
            json!({
                "kind": "listFilterOptions",
                "list": { "id": "l1", "name": "Work", "filterHiddenStatuses": "waiting,__done__" },
                "customStates": custom_states(),
            }),
            sheet(Sheet {
                filtered: true,
                states: two_hidden(),
                ..plain()
            }),
        ),
        case(
            "board-state/the-last-hidden-one-clears-to-null",
            rule,
            ask(json!({ "id": "l1", "name": "Work", "filterHiddenStatuses": "waiting" })),
            sheet(Sheet {
                filtered: true,
                states: states(
                    &[
                        ("waiting", "Waiting", false, None),
                        ("__inbox__", "Ideas/Inbox", true, Some("waiting,__inbox__")),
                        ("ready", "Ready", true, Some("waiting,ready")),
                        ("doing", "Doing", true, Some("waiting,doing")),
                        ("__done__", "Done", true, Some("waiting,__done__")),
                    ],
                    json!({ "titleKey": "filter.states.shown", "shown": 4, "total": 5 }),
                    true,
                ),
                ..plain()
            }),
        ),
        case(
            "board-state/only-one-shown-says-its-name",
            rule,
            ask(
                json!({ "id": "l1", "name": "Work", "filterHiddenStatuses": "__inbox__,ready,doing,__done__" }),
            ),
            sheet(Sheet {
                filtered: true,
                states: states(
                    &[
                        (
                            "waiting",
                            "Waiting",
                            true,
                            Some("__inbox__,ready,doing,__done__,waiting"),
                        ),
                        (
                            "__inbox__",
                            "Ideas/Inbox",
                            false,
                            Some("ready,doing,__done__"),
                        ),
                        ("ready", "Ready", false, Some("__inbox__,doing,__done__")),
                        ("doing", "Doing", false, Some("__inbox__,ready,__done__")),
                        ("__done__", "Done", false, Some("__inbox__,ready,doing")),
                    ],
                    json!({ "title": "Waiting", "shown": 1, "total": 5 }),
                    true,
                ),
                ..plain()
            }),
        ),
        case(
            "project/wide-with-nothing-saved-sorts-by-list",
            project_rule,
            json!({ "kind": "projectViewFilterOptions", "projectId": "p1", "lists": project_lists(), "wide": true }),
            sheet(Sheet {
                in_lists_extra: also_in(""),
                sort_rows: PROJECT_SORT,
                sort: "list",
                ..plain()
            }),
        ),
        case(
            "project/phone-with-a-saved-view-offers-what-a-list-does",
            project_rule,
            json!({
                "kind": "projectViewFilterOptions",
                "projectId": "p1",
                "lists": project_lists(),
                "customStates": custom_states(),
                "view": { "id": "project-view", "name": "", "filterPriority": "3", "filterInLists": "list:ios", "filterHiddenStatuses": "waiting,__done__" },
            }),
            sheet(Sheet {
                filtered: true,
                priority: "3",
                states: two_hidden(),
                in_lists: "list:ios",
                in_lists_extra: also_in("ios"),
                sort_rows: PROJECT_SORT,
                ..plain()
            }),
        ),
    ]
}

/// The text of `mention-candidates.json` (ADEV-1041).
pub fn mention_candidates_fixture() -> Result<String, String> {
    render(
        mention_candidates_cases(),
        "crates/astrid-rules/src/parse/mentions.rs",
        json!({
            "canonicalSource": "astrid-web hooks/use-chat-mentions.ts and components/task-detail/CommentInputBar.tsx (mentionableUsers) — core-first (ADEV-1041, design/EXCEPTIONS.md W16 and AP3). Where the clients disagreed (the Mac's six of each, members only, completed tasks dropped) the core takes iOS: lists ten, tasks fifteen, completed tasks last rather than dropped.",
        }),
    )
}

/// What the command palette finds besides commands (ADEV-1690). No command's title matches these
/// queries, so each answer is the whole answer and a new shortcut does not change it.
fn palette_cases() -> Vec<Case> {
    let rule = "palette::search";
    let lists = json!([
        { "id": "l1", "name": "Zephyr list" },
        { "id": "l2", "name": "Groceries" },
        { "id": "s1", "name": "Zephyr", "listType": "status" },
    ]);
    let tasks = json!([
        { "id": "t1", "title": "Zephyr party", "listIds": ["l1"] },
        { "id": "t2", "title": "Zephyr done", "completed": true },
    ]);
    let list = json!({ "kind": "list", "id": "l1", "title": "Zephyr list" });
    let task =
        json!({ "kind": "task", "id": "t1", "title": "Zephyr party", "subtitle": "Zephyr list" });
    let project = |id: &str, title: &str| json!({ "kind": "project", "id": id, "title": title });
    vec![
        case(
            "list/no-projects-sent-answers-lists-then-tasks",
            rule,
            json!({ "kind": "palette", "query": "zephyr", "lists": lists, "tasks": tasks }),
            ok(json!([list, task])),
        ),
        case(
            "project/found-by-name-after-the-lists-and-before-the-tasks",
            rule,
            json!({
                "kind": "palette", "query": "zephyr", "lists": lists, "tasks": tasks,
                "projects": [{ "id": "p1", "name": "Zephyr" }, { "id": "p2", "name": "Garden" }],
            }),
            ok(json!([list, project("p1", "Zephyr"), task])),
        ),
        case(
            "project/an-equal-score-goes-to-the-shorter-name",
            rule,
            json!({
                "kind": "palette", "query": "zephyr",
                "projects": [{ "id": "p1", "name": "Zephyr launch" }, { "id": "p2", "name": "Zephyr" }],
            }),
            ok(json!([
                project("p2", "Zephyr"),
                project("p1", "Zephyr launch")
            ])),
        ),
        case(
            "project/without-a-name-it-goes-by-its-key",
            rule,
            json!({
                "kind": "palette", "query": "zzq",
                "projects": [{ "id": "p1", "name": "", "key": "ZZQ" }, { "id": "p2", "name": "" }],
            }),
            ok(json!([project("p1", "ZZQ")])),
        ),
        case(
            "project/eight-at-most",
            rule,
            json!({
                "kind": "palette", "query": "zephyr",
                "projects": (0..10)
                    .map(|i| json!({ "id": format!("p{i}"), "name": format!("Zephyr {i}") }))
                    .collect::<Vec<_>>(),
            }),
            ok(Value::Array(
                (0..8)
                    .map(|i| project(&format!("p{i}"), &format!("Zephyr {i}")))
                    .collect(),
            )),
        ),
    ]
}

/// The text of `palette.json` (ADEV-1690).
pub fn palette_fixture() -> Result<String, String> {
    render(
        palette_cases(),
        "crates/astrid-rules/src/palette.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/palette.rs — core-first (ADEV-1690). Lists, projects and tasks the command palette finds, in that order, eight of each at most. Commands come from shortcuts.json and no query here matches one.",
        }),
    )
}

/// The Done-since menu and where each period starts (ADEV-1043).
///
/// Written out row by row so the fixture cannot agree with the rule by sharing its table.
/// 2026-12-21 is a Monday.
fn view_options_cases() -> Vec<Case> {
    let rule = "rows::view_options";
    let rows = |selected: &str, starts: [Option<&str>; 4]| {
        let table = [
            ("today", "done_since.today", starts[0]),
            ("this_week", "done_since.this_week", starts[1]),
            ("this_month", "done_since.this_month", starts[2]),
            ("this_year", "done_since.this_year", starts[3]),
            ("date", "done_since.pick_date", None),
            ("all_time", "done_since.all_time", None),
        ];
        let picks: Vec<Value> = table
            .into_iter()
            .map(|(kind, key, start)| {
                let mut pick =
                    json!({ "kind": kind, "titleKey": key, "isSelected": kind == selected });
                if let Some(start) = start {
                    pick["start"] = json!(start);
                }
                pick
            })
            .collect();
        ok(json!({
            "weekStart": 1,
            "menuTitleKey": "done_since.menu_title",
            "doneSince": picks,
        }))
    };
    let none = [None; 4];
    vec![
        case(
            "unset/this-week-is-ticked-and-nothing-has-a-start",
            rule,
            json!({ "kind": "viewOptions" }),
            rows("this_week", none),
        ),
        case(
            "saved/all-time",
            rule,
            json!({ "kind": "viewOptions", "doneSince": "all_time" }),
            rows("all_time", none),
        ),
        case(
            "saved/a-picked-date",
            rule,
            json!({ "kind": "viewOptions", "doneSince": "date" }),
            rows("date", none),
        ),
        case(
            "unrecognised/a-kind-no-row-offers-ticks-nothing",
            rule,
            json!({ "kind": "viewOptions", "doneSince": "last_decade" }),
            rows("", none),
        ),
        case(
            "starts/on-a-monday-the-week-starts-today",
            rule,
            json!({ "kind": "viewOptions", "today": "2026-12-21" }),
            rows(
                "this_week",
                [
                    Some("2026-12-21"),
                    Some("2026-12-21"),
                    Some("2026-12-01"),
                    Some("2026-01-01"),
                ],
            ),
        ),
        case(
            "starts/on-a-sunday-the-week-started-six-days-ago",
            rule,
            json!({ "kind": "viewOptions", "today": "2026-12-20" }),
            rows(
                "this_week",
                [
                    Some("2026-12-20"),
                    Some("2026-12-14"),
                    Some("2026-12-01"),
                    Some("2026-01-01"),
                ],
            ),
        ),
        case(
            "starts/a-week-can-begin-in-the-previous-year",
            rule,
            json!({ "kind": "viewOptions", "today": "2027-01-01" }),
            rows(
                "this_week",
                [
                    Some("2027-01-01"),
                    Some("2026-12-28"),
                    Some("2027-01-01"),
                    Some("2027-01-01"),
                ],
            ),
        ),
        case(
            "starts/an-unreadable-day-gives-none",
            rule,
            json!({ "kind": "viewOptions", "today": "yesterday" }),
            rows("this_week", none),
        ),
    ]
}

/// Who and what `@`, `#` and `!` offer (ADEV-1041): the people, the order and the limits, which
/// web, iOS and the Mac each decided for themselves.
///
/// The rows are spelled out rather than computed, so the fixture cannot agree with the rule by
/// sharing its code.
fn mention_candidates_cases() -> Vec<Case> {
    let rule = "parse::mentions::suggestions";
    let person = |id: &str, name: &str, agent: bool| json!({ "id": id, "name": name, "email": format!("{id}@x.io"), "isAIAgent": agent });
    let ask = |trigger_kind: &str, query: &str, extra: Value| {
        let mut request = json!({
            "kind": "mentionCandidates",
            "triggerKind": trigger_kind,
            "query": query,
            "task": { "id": "t1", "title": "Plan" },
        });
        if let (Value::Object(request), Value::Object(extra)) = (&mut request, extra) {
            request.extend(extra);
        }
        request
    };
    let row = |kind: &str, id: &str, label: &str, secondary: Value, agent: bool, done: bool| {
        json!({
            "kind": kind, "id": id, "label": label, "secondary": secondary,
            "isAgent": agent, "completed": done,
        })
    };

    // The task is Carol's, assigned to the reader; list `l1` is Owen's with Dana a member and
    // Carol an admin; Astrid is the account's agent.
    let people = json!({
        "task": {
            "id": "t1", "title": "Plan", "listIds": ["l1"],
            "creator": person("carol", "Carol", false),
            "assignee": person("me", "Me", false),
        },
        "lists": [{
            "id": "l1", "name": "Work",
            "owner": person("owen", "Owen", false),
            "listMembers": [{ "userId": "dana", "role": "member", "user": person("dana", "Dana", false) }],
            "admins": [person("carol", "Carol", false)],
        }],
        "users": [person("ai-agent-astrid", "Astrid", true), person("me", "Me", false)],
        "me": "me",
    });
    let astrid = row(
        "mention",
        "ai-agent-astrid",
        "Astrid",
        json!("ai-agent-astrid@x.io"),
        true,
        false,
    );
    let carol = row(
        "mention",
        "carol",
        "Carol",
        json!("carol@x.io"),
        false,
        false,
    );
    let owen = row("mention", "owen", "Owen", json!("owen@x.io"), false, false);
    let dana = row("mention", "dana", "Dana", json!("dana@x.io"), false, false);

    // The same task, with its list in project `p1`: Pia owns the project, Mia is a member of it, and
    // Dana, already on the list, is too. Nobody from project `p2` is on this list (ADEV-1690).
    let mut through_project = people.clone();
    through_project["lists"][0]["projectId"] = json!("p1");
    through_project["projects"] = json!([
        {
            "id": "p1", "name": "Launch", "owner": person("pia", "Pia", false),
            "members": [
                { "userId": "dana", "role": "member", "user": person("dana", "Dana", false) },
                { "userId": "mia", "role": "member", "user": person("mia", "Mia", false) },
                { "userId": "me", "role": "admin", "user": person("me", "Me", false) },
            ],
        },
        { "id": "p2", "name": "Elsewhere", "owner": person("eve", "Eve", false) },
    ]);
    let mut project_not_sent = through_project.clone();
    project_not_sent["projects"] = json!([]);
    let pia = row("mention", "pia", "Pia", json!("pia@x.io"), false, false);
    let mia = row("mention", "mia", "Mia", json!("mia@x.io"), false, false);

    // Twelve real lists, a virtual one and a status column.
    let mut many_lists: Vec<Value> = (0..12)
        .map(|i| json!({ "id": format!("l{i}"), "name": format!("List {i}") }))
        .collect();
    many_lists.push(json!({ "id": "today", "name": "Today", "isVirtual": true }));
    many_lists.push(json!({ "id": "ready", "name": "Ready", "listType": "status" }));
    let list_row = |i: usize, secondary: Value| {
        row(
            "list",
            &format!("l{i}"),
            &format!("List {i}"),
            secondary,
            false,
            false,
        )
    };

    // Twenty unfinished tasks in `l1`, edited a minute apart, and one older one elsewhere.
    let mut crowd: Vec<Value> = (0..20)
        .map(|i| {
            json!({
                "id": format!("c{i:02}"), "title": format!("Chore {i}"), "listIds": ["l1"],
                "updatedAt": format!("2026-09-01T00:{i:02}:00Z"),
            })
        })
        .collect();
    crowd.push(json!({
        "id": "far", "title": "Chore far", "listIds": ["other"], "updatedAt": "2026-09-09T00:00:00Z",
    }));
    let crowd_rows: Vec<Value> = (5..20)
        .rev()
        .map(|i| {
            row(
                "task",
                &format!("c{i:02}"),
                &format!("Chore {i}"),
                json!("Groceries"),
                false,
                false,
            )
        })
        .collect();

    vec![
        case(
            "mention/the-agent-then-the-creator-then-each-list-s-people-never-the-reader",
            rule,
            ask("mention", "", people.clone()),
            ok(json!([astrid, carol, owen, dana])),
        ),
        case(
            "mention/what-was-typed-matches-a-name-in-any-case",
            rule,
            ask("mention", "DA", people.clone()),
            ok(json!([dana])),
        ),
        case(
            "mention/what-was-typed-matches-an-email-too",
            rule,
            ask("mention", "owen@", people.clone()),
            ok(json!([owen])),
        ),
        case(
            "mention/the-reader-is-never-offered-even-when-typed",
            rule,
            ask("mention", "me", people),
            ok(json!([])),
        ),
        case(
            "mention/a-list-in-a-project-offers-the-project-s-people-after-its-own-each-once",
            rule,
            ask("mention", "", through_project.clone()),
            ok(json!([astrid, carol, owen, dana, pia, mia])),
        ),
        case(
            "mention/what-was-typed-matches-somebody-there-through-the-project",
            rule,
            ask("mention", "mi", through_project),
            ok(json!([mia])),
        ),
        case(
            "mention/a-project-the-reader-was-not-sent-offers-nobody",
            rule,
            ask("mention", "", project_not_sent),
            ok(json!([astrid, carol, owen, dana])),
        ),
        case(
            "list/real-lists-only-ten-at-most",
            rule,
            ask("list", "", json!({ "lists": many_lists })),
            ok(Value::Array(
                (0..10).map(|i| list_row(i, Value::Null)).collect(),
            )),
        ),
        case(
            "list/the-query-narrows-before-the-limit",
            rule,
            ask("list", "list 1", json!({ "lists": many_lists })),
            ok(json!([
                list_row(1, Value::Null),
                list_row(10, Value::Null),
                list_row(11, Value::Null)
            ])),
        ),
        case(
            "list/sharing-is-the-secondary-line",
            rule,
            ask(
                "list",
                "",
                json!({ "lists": [
                { "id": "a", "name": "Alone", "privacy": "PRIVATE" },
                { "id": "s", "name": "Team", "privacy": "SHARED" },
                { "id": "p", "name": "Open", "privacy": "PUBLIC" },
            ] }),
            ),
            ok(json!([
                row("list", "a", "Alone", Value::Null, false, false),
                row("list", "s", "Team", json!("Shared"), false, false),
                row("list", "p", "Open", json!("Public"), false, false),
            ])),
        ),
        case(
            "task/the-open-list-first-unfinished-before-finished-newest-edit-first",
            rule,
            ask(
                "task",
                "buy",
                json!({
                    "selectedListId": "l1",
                    "lists": [{ "id": "l1", "name": "Groceries" }, { "id": "other", "name": "Elsewhere" }],
                    "tasks": [
                        { "id": "a", "title": "Buy apples", "listIds": ["other"], "updatedAt": "2026-09-01T00:00:00Z" },
                        { "id": "b", "title": "Buy bread", "listIds": ["l1"], "completed": true, "updatedAt": "2026-09-05T00:00:00Z" },
                        { "id": "c", "title": "Buy cheese", "listIds": ["l1"], "updatedAt": "2026-09-02T00:00:00Z" },
                        { "id": "d", "title": "Buy dates", "listIds": ["l1"], "updatedAt": "2026-09-04T00:00:00Z" },
                        { "id": "e", "title": "Sell eggs", "listIds": ["l1"], "updatedAt": "2026-09-06T00:00:00Z" },
                    ],
                }),
            ),
            ok(json!([
                row("task", "d", "Buy dates", json!("Groceries"), false, false),
                row("task", "c", "Buy cheese", json!("Groceries"), false, false),
                row("task", "b", "Buy bread", json!("Groceries"), false, true),
                row("task", "a", "Buy apples", json!("Elsewhere"), false, false),
            ])),
        ),
        case(
            "task/fifteen-at-most-and-the-open-list-fills-them-before-another-list-s-newer-task",
            rule,
            ask(
                "task",
                "chore",
                json!({
                    "selectedListId": "l1",
                    "lists": [{ "id": "l1", "name": "Groceries" }, { "id": "other", "name": "Elsewhere" }],
                    "tasks": crowd,
                }),
            ),
            ok(Value::Array(crowd_rows)),
        ),
        case(
            "task/no-open-list-orders-everything-by-state-then-edit",
            rule,
            ask(
                "task",
                "",
                json!({ "tasks": [
                { "id": "old", "title": "Old", "updatedAt": "2026-09-01T00:00:00Z" },
                { "id": "done", "title": "Done", "completed": true, "updatedAt": "2026-09-09T00:00:00Z" },
                { "id": "new", "title": "New", "updatedAt": "2026-09-02T00:00:00Z" },
            ] }),
            ),
            ok(json!([
                row("task", "new", "New", Value::Null, false, false),
                row("task", "old", "Old", Value::Null, false, false),
                row("task", "done", "Done", Value::Null, false, true),
            ])),
        ),
    ]
}

/// Where a task callout opens, and where its arrow points (task `011080d4`); it touches its
/// anchor (astrid-ios AITD-679).
///
/// A 1400x900 window throughout, with a 320-wide column and a 64-tall row in it, because the
/// numbers only mean anything relative to each other and one frame makes the table readable.
fn callout_placement_cases() -> Vec<Case> {
    let viewport = json!({ "left": 0.0, "top": 0.0, "width": 1400.0, "height": 900.0 });
    let ask = |left: f64, top: f64, height: f64, callout_h: f64| {
        json!({
            "kind": "calloutPlacement",
            "anchor": { "left": left, "top": top, "width": 320.0, "height": height },
            "viewport": viewport,
            "width": 420.0,
            "height": callout_h,
        })
    };

    vec![
        case(
            "side/room-on-the-right",
            "calloutPlacement",
            ask(40.0, 300.0, 64.0, 520.0),
            ok(json!({ "side": "right", "left": 360.0 })),
        ),
        case(
            "side/room-on-the-left",
            "calloutPlacement",
            ask(1000.0, 300.0, 64.0, 520.0),
            ok(json!({ "side": "left", "left": 580.0 })),
        ),
        case(
            "side/equal-room-opens-right",
            "calloutPlacement",
            ask(540.0, 300.0, 64.0, 520.0),
            ok(json!({ "side": "right" })),
        ),
        case(
            "arrow/points-at-the-rows-middle",
            "calloutPlacement",
            ask(40.0, 300.0, 64.0, 520.0),
            ok(json!({ "top": 72.0, "arrowOffset": 260.0 })),
        ),
        case(
            "arrow/row-near-the-top-walks-the-arrow-up",
            "calloutPlacement",
            ask(40.0, 10.0, 64.0, 520.0),
            ok(json!({ "top": 8.0, "arrowOffset": 34.0 })),
        ),
        case(
            "arrow/row-near-the-bottom-walks-it-down",
            "calloutPlacement",
            ask(40.0, 800.0, 64.0, 520.0),
            ok(json!({ "top": 372.0, "arrowOffset": 460.0 })),
        ),
        case(
            "arrow/kept-off-the-near-corner",
            "calloutPlacement",
            ask(40.0, 0.0, 24.0, 120.0),
            ok(json!({ "arrowOffset": 20.0 })),
        ),
        case(
            "arrow/kept-off-the-far-corner",
            "calloutPlacement",
            ask(40.0, 880.0, 64.0, 120.0),
            ok(json!({ "arrowOffset": 100.0 })),
        ),
    ]
}

pub fn callout_placement_fixture() -> Result<String, String> {
    render(
        callout_placement_cases(),
        "crates/astrid-rules/src/rows/callout.rs",
        json!({
            "canonicalSource": "astrid-core. Core-first: no client had this rule — Windows' board spliced detail into the column as another card rather than opening a callout at all (task 011080d4), and the Mac, iPad and Android tablet each compute their own. The caller measures the callout, its arrow included; this places it. The callout touches its anchor: its near edge, where the arrow tip is, sits on the anchor's edge (astrid-ios AITD-679), and the gutter is only the clearance from the viewport.",
            "coordinates": "Logical pixels in the window's space, y increasing downward. The caller has already divided by its scale factor.",
            "gutter": astrid_rules::rows::callout::GUTTER,
            "arrowMargin": astrid_rules::rows::callout::ARROW_MARGIN,
        }),
    )
}

/// The cases `empty-art.json` records (ADEV-1356): how wide the art is in the row each phone width
/// leaves (the phone less the empty state's 24 margins), and in a board column.
fn empty_art_cases() -> Vec<Case> {
    let row = |name, row_width: f64, art: f64| {
        case(
            name,
            "emptyArt",
            json!({ "kind": "emptyArt", "rowWidth": row_width }),
            ok(json!({ "art": art })),
        )
    };
    vec![
        row("phone-320/the-art-stops-at-its-smallest", 272.0, 96.0),
        row("phone-375/the-words-keep-184", 327.0, 99.0),
        row("phone-390/the-words-keep-184", 342.0, 114.0),
        row("phone-402/the-words-keep-184", 354.0, 126.0),
        row("phone-430/the-words-keep-184", 382.0, 154.0),
        row("phone-440/there-is-room-for-the-whole-art", 392.0, 160.0),
        row("edge/the-last-row-at-the-smallest-art", 324.0, 96.0),
        row("edge/the-first-row-with-the-whole-art", 388.0, 160.0),
        row(
            "board-column/a-300-column-draws-the-smallest-art",
            300.0,
            96.0,
        ),
        row("tablet/never-wider-than-the-token", 1000.0, 160.0),
        row("no-room/never-below-the-smallest", 0.0, 96.0),
    ]
}

/// The text of `empty-art.json` (ADEV-1356).
pub fn empty_art_fixture() -> Result<String, String> {
    use astrid_rules::empty_art;
    render(
        empty_art_cases(),
        "crates/astrid-rules/src/empty_art.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/empty_art.rs — core-first (ADEV-1356). At the comfortable density the art beside an empty state's speech bubble gives way on a narrow phone, so a long word fits the bubble; it was a fixed 160 on every client. The compact density stays at 96. docs/CONTRACTS.md, the ADEV-1356 section.",
            "coordinates": "Logical pixels. rowWidth is the art, the gap and the bubble together, the side margins already taken off.",
            "art": empty_art::ART,
            "artMin": empty_art::ART_MIN,
            "bubbleMinWidth": empty_art::BUBBLE_MIN_WIDTH,
            "gap": empty_art::GAP,
        }),
    )
}

/// Which symbol leads a column's header, by column kind and id (ADEV-512, register row DS41).
fn board_column_symbol_cases() -> Vec<Case> {
    let ask =
        |id: &str, kind: &str| json!({ "kind": "boardColumnSymbol", "id": id, "columnKind": kind });
    let named = |name, id: &str, kind: &str, symbol: Value| {
        case(name, "boardColumnSymbol", ask(id, kind), ok(symbol))
    };
    vec![
        named(
            "inbox/by-kind",
            "__virtual_inbox__",
            "inbox",
            json!("ideas"),
        ),
        named("done/by-kind", "__virtual_done__", "done", json!("done")),
        named("ready/by-id", "ready", "status", json!("ready")),
        named("doing/by-id", "doing", "status", json!("doing")),
        named("waiting/by-id", "waiting", "status", json!("waiting")),
        named("results/by-id", "results", "status", json!("results")),
        named("custom/has-none", "review", "status", Value::Null),
        named("done/kind-beats-id", "ready", "done", json!("done")),
        // ADEV-818 (iOS ADEV-817): a column someone added that reads as testing or experimenting,
        // by its name or, without one, its role. A built-in keeps its own whatever it is called.
        titled(
            "testing/by-name",
            "custom-1a2b",
            "status",
            "QA",
            json!("testing"),
        ),
        titled(
            "testing/a-then-b",
            "custom-3c4d",
            "status",
            "A/B tests",
            json!("testing"),
        ),
        named("testing/by-role", "testing", "status", json!("testing")),
        titled(
            "custom/other-name-has-none",
            "custom-5e6f",
            "status",
            "Review",
            Value::Null,
        ),
        titled(
            "ready/name-does-not-matter",
            "ready",
            "status",
            "Testing",
            json!("ready"),
        ),
    ]
}

/// A [`board_column_symbol_cases`] case for a column with a title (ADEV-818).
fn titled(name: &'static str, id: &str, kind: &str, title: &str, symbol: Value) -> Case {
    let ask = json!({ "kind": "boardColumnSymbol", "id": id, "columnKind": kind, "name": title });
    case(name, "boardColumnSymbol", ask, ok(symbol))
}

/// The text of `board-column-symbol.json` (ADEV-512).
pub fn board_column_symbol_fixture() -> Result<String, String> {
    render(
        board_column_symbol_cases(),
        "crates/astrid-rules/src/board.rs (board_column_symbol)",
        json!({
            "canonicalSource": "astrid-core. Core-first since ADEV-512: web's lib/board-column-symbol.ts and iOS's BoardColumnSymbol.forColumn each kept this table; both now read the rule. The symbol's wire name is its asset: design/assets/board-state/board-state-<name>.svg. A custom column answers null.",
        }),
    )
}

/// One task through the `rows` door as a board card: its `attention`, as the shell reads it.
fn attention_row(task: Value, expect: Value) -> (Value, Value) {
    let id = task["id"].clone();
    (
        json!({ "kind": "rows", "tasks": [task], "surface": "boardCard", "now": NOW }),
        ok(json!({ "rows": [{ "id": id, "attention": expect }] })),
    )
}

/// `boardRow` over `web`, whose Inbox column is what a card's attention floats in.
fn attention_board(tasks: Value, lists: Value) -> Value {
    json!({ "kind": "boardRow", "rowListId": "web", "lists": lists, "tasks": tasks, "now": NOW })
}

/// One answered Inbox column of `boardRow`, with the other default columns empty.
fn attention_inbox(task_ids: Value) -> Value {
    ok(json!([
        cell("waiting", json!([])),
        cell("__virtual_inbox__", task_ids),
        cell("ready", json!([])),
        cell("doing", json!([])),
        cell("__virtual_done__", json!([])),
    ]))
}

/// Stuck task escalation on a native board (ADEV-514): who needs a person, and where that card
/// sits in the Inbox.
///
/// Ported from astrid-web `lib/task-attention.ts` (`taskAttention`, `floatAttentionFirst`) and its
/// spec, `docs/specs/STUCK_TASK_ESCALATION.md`, once a third client would have copied them: the
/// rules answer here for Windows, Android and the Apple apps alike. Core-first, because web draws
/// its own copy in TypeScript and replays this file against it.
fn task_attention_cases() -> Vec<Case> {
    let rule = "taskAttention";
    let at = "2026-11-30T12:00:00.000Z";
    let mut cases = Vec::new();
    let mut row = |name: &'static str, task: Value, expect: Value| {
        let (request, answer) = attention_row(task, expect);
        cases.push(case(name, rule, request, answer));
    };
    row(
        "attention/an-open-inbox-card-with-a-known-reason",
        json!({ "id": "t", "attentionReason": "agent_stalled", "attentionAt": at }),
        // The core writes whole seconds when there are no milliseconds (`model::date::format`).
        // `ageLabel` is `attention::age_label` against `now`; `at` is after `now` here, so `1m`.
        json!({ "reason": "agent_stalled", "at": "2026-11-30T12:00:00Z", "ageLabel": "1m" }),
    );
    row(
        "attention/the-age-label-is-days-hours-or-minutes-against-now",
        json!({ "id": "t", "attentionReason": "agent_stalled", "attentionAt": "2026-11-09T11:00:00.000Z" }),
        json!({ "reason": "agent_stalled", "at": "2026-11-09T11:00:00Z", "ageLabel": "3d" }),
    );
    row(
        "attention/the-other-known-reason",
        json!({ "id": "t", "attentionReason": "agent_wake_capped", "attentionAt": at }),
        json!({ "reason": "agent_wake_capped", "at": "2026-11-30T12:00:00Z", "ageLabel": "1m" }),
    );
    row(
        "attention/an-agents-question-to-a-person",
        json!({ "id": "t", "attentionReason": "agent_question", "attentionAt": at }),
        json!({ "reason": "agent_question", "at": "2026-11-30T12:00:00Z", "ageLabel": "1m" }),
    );
    row(
        "attention/a-missing-time-is-still-attention",
        json!({ "id": "t", "attentionReason": "agent_stalled" }),
        json!({ "reason": "agent_stalled", "at": null, "ageLabel": null }),
    );
    row(
        "attention/a-card-with-a-working-status-draws-nothing",
        json!({ "id": "t", "statusRole": "doing", "attentionReason": "agent_stalled", "attentionAt": at }),
        Value::Null,
    );
    row(
        "attention/a-ready-card-handed-to-a-person",
        json!({ "id": "t", "statusRole": "ready", "attentionReason": "agent_question", "attentionAt": at }),
        json!({ "reason": "agent_question", "at": "2026-11-30T12:00:00Z", "ageLabel": "1m" }),
    );
    row(
        "attention/an-unknown-reason-draws-nothing",
        json!({ "id": "t", "attentionReason": "something_newer", "attentionAt": at }),
        Value::Null,
    );
    row(
        "attention/a-task-nobody-escalated-draws-nothing",
        json!({ "id": "t" }),
        Value::Null,
    );
    // A finished card is not a row of an open list at all, so the rows door answers none; the
    // rule itself says `None` for it (`attention::tests`), and a Done card never floats.
    cases.push(case(
        "attention/a-completed-card-is-no-row-and-draws-nothing",
        rule,
        json!({ "kind": "rows", "surface": "boardCard", "now": NOW, "tasks": [
            { "id": "t", "completed": true, "attentionReason": "agent_stalled", "attentionAt": at }
        ] }),
        ok(json!({ "rows": [] })),
    ));

    let lists = json!([{ "id": "web", "name": "Web", "projectId": "p1" }]);
    let in_web = |task: Value| {
        let mut task = task;
        task["listIds"] = json!(["web"]);
        task
    };
    cases.push(case(
        "float/attention-first-newest-first-a-missing-time-last-ties-keep-their-order",
        rule,
        attention_board(
            json!([
                in_web(json!({ "id": "plain1" })),
                in_web(json!({ "id": "old", "attentionReason": "agent_stalled", "attentionAt": "2026-11-29T09:00:00.000Z" })),
                in_web(json!({ "id": "plain2" })),
                in_web(json!({ "id": "new", "attentionReason": "agent_wake_capped", "attentionAt": "2026-11-30T09:00:00.000Z" })),
                in_web(json!({ "id": "untimed", "attentionReason": "agent_stalled" })),
                in_web(json!({ "id": "tie", "attentionReason": "agent_stalled", "attentionAt": "2026-11-30T09:00:00.000Z" })),
            ]),
            lists.clone(),
        ),
        attention_inbox(json!(["new", "tie", "old", "untimed", "plain1", "plain2"])),
    ));
    cases.push(case(
        "float/the-rest-keep-the-lists-manual-order",
        rule,
        attention_board(
            json!([
                in_web(json!({ "id": "plain1" })),
                in_web(json!({ "id": "esc", "attentionReason": "agent_stalled", "attentionAt": "2026-11-30T09:00:00.000Z" })),
                in_web(json!({ "id": "plain2" })),
            ]),
            json!([{ "id": "web", "name": "Web", "projectId": "p1", "sortBy": "manual",
                     "manualSortOrder": ["plain2", "plain1"] }]),
        ),
        attention_inbox(json!(["esc", "plain2", "plain1"])),
    ));
    cases.push(case(
        "float/a-card-that-does-not-qualify-is-not-floated",
        rule,
        attention_board(
            json!([
                in_web(json!({ "id": "plain" })),
                in_web(json!({ "id": "unknown", "attentionReason": "something_newer", "attentionAt": "2026-11-30T09:00:00.000Z" })),
                in_web(json!({ "id": "esc", "attentionReason": "agent_stalled", "attentionAt": "2026-11-29T09:00:00.000Z" })),
            ]),
            lists,
        ),
        attention_inbox(json!(["esc", "plain", "unknown"])),
    ));
    cases.push(case(
        "float/ready-floats-an-agents-handover-first",
        rule,
        attention_board(
            json!([
                in_web(json!({ "id": "plain", "statusRole": "ready" })),
                in_web(json!({ "id": "asked", "statusRole": "ready", "attentionReason": "agent_question", "attentionAt": "2026-11-30T09:00:00.000Z" })),
            ]),
            json!([{ "id": "web", "name": "Web", "projectId": "p1" }]),
        ),
        ok(json!([
            cell("waiting", json!([])),
            cell("__virtual_inbox__", json!([])),
            cell("ready", json!(["asked", "plain"])),
            cell("doing", json!([])),
            cell("__virtual_done__", json!([])),
        ])),
    ));
    cases
}

/// Who is working a Doing card, as the shell reads its row's `working` (ADEV-677). Core-first:
/// `ageLabel` is `attention::age_label` of `since` against `now`.
fn task_working_cases() -> Vec<Case> {
    let rule = "taskWorking";
    let agent =
        json!({ "id": "ai-agent-claude", "name": "Claude Agent", "email": "claude@astrid.cc" });
    let mut cases = Vec::new();
    let mut row = |name: &'static str, task: Value, expect: Value| {
        let id = task["id"].clone();
        let request =
            json!({ "kind": "rows", "tasks": [task], "surface": "boardCard", "now": NOW });
        let answer = ok(json!({ "rows": [{ "id": id, "working": expect }] }));
        cases.push(case(name, rule, request, answer));
    };
    row(
        "working/a-live-cloud-claim",
        json!({ "id": "t", "statusRole": "doing", "working": {
            "agent": agent, "device": "cloud", "session": "run 47754312566 · slot 2",
            "sessionUrl": "https://github.com/Graceful-Tools/astrid-web/actions/runs/47754312566",
            "since": "2026-11-12T11:46:00.000Z", "live": true,
            "heartbeatAt": "2026-11-12T11:59:00.000Z",
            "commentId": "cmxfkg8kf006q08jvjhdn7aj8" } }),
        json!({ "agentName": "Claude", "device": "cloud", "session": "run 47754312566 · slot 2",
            "sessionUrl": "https://github.com/Graceful-Tools/astrid-web/actions/runs/47754312566",
            "ageLabel": "14m", "live": true, "commentId": "cmxfkg8kf006q08jvjhdn7aj8" }),
    );
    row(
        "working/a-claim-that-is-waiting-to-land",
        json!({ "id": "t", "statusRole": "doing", "working": {
            "agent": { "id": "ai-agent-copilot", "name": "GitHub Copilot Agent" },
            "device": "Jons-MacBook-Air", "session": "pid 922",
            "since": "2026-11-09T11:00:00.000Z", "live": false } }),
        json!({ "agentName": "GitHub Copilot", "device": "Jons-MacBook-Air", "session": "pid 922",
            "sessionUrl": null, "ageLabel": "3d", "live": false, "commentId": null }),
    );
    row(
        "working/no-device-and-no-time",
        json!({ "id": "t", "statusRole": "doing", "working": { "agent": agent, "live": true } }),
        json!({ "agentName": "Claude", "device": null, "session": null, "sessionUrl": null,
            "ageLabel": null, "live": true, "commentId": null }),
    );
    row(
        "working/a-card-that-is-not-doing-draws-nothing",
        json!({ "id": "t", "statusRole": "ready", "working": { "agent": agent, "live": true } }),
        Value::Null,
    );
    row(
        "working/a-doing-card-nobody-claimed-draws-nothing",
        json!({ "id": "t", "statusRole": "doing" }),
        Value::Null,
    );
    cases
}

/// The text of `task-working.json` (ADEV-677).
pub fn task_working_fixture() -> Result<String, String> {
    render(
        task_working_cases(),
        "crates/astrid-rules/src/working.rs (task_working) and rows/json.rs",
        json!({
            "canonicalSource": "astrid-core. Core-first (ADEV-677): astrid-web ADEV-676 serves `working` on a Doing task; the row carries `working: { agentName, device, session, sessionUrl, ageLabel, live, commentId }` (commentId, ADEV-734: the pickup comment a card opens) so no client re-implements the age. The words around it (`waiting to land`) are the client's.",
        }),
    )
}

/// The text of `task-attention.json` (ADEV-514).
pub fn task_attention_fixture() -> Result<String, String> {
    render(
        task_attention_cases(),
        "crates/astrid-rules/src/attention.rs (task_attention, float_attention_first) and board_cards.rs (column_cards)",
        json!({
            "canonicalSource": "astrid-web lib/task-attention.ts (taskAttention, floatAttentionFirst) and docs/specs/STUCK_TASK_ESCALATION.md. Generated here, core-first, so the rule is one the native clients ask rather than copy (ADEV-514). The expectations are the web functions' own cases.",
        }),
    )
}

/// `board` over project `p1`, opened from `web` with `view` merged into it: the list's own filters
/// and sort, which the board follows (ADEV-695).
fn view_board(view: Value, tasks: Value) -> Value {
    let mut opened = json!({ "id": "web", "name": "Web", "projectId": "p1" });
    for (key, value) in view.as_object().expect("a view is an object") {
        opened[key] = value.clone();
    }
    let in_web = |task: Value| {
        let mut task = task;
        if task.get("listIds").is_none() {
            task["listIds"] = json!(["web"]);
        }
        task
    };
    let tasks: Vec<Value> = tasks
        .as_array()
        .expect("tasks are an array")
        .iter()
        .cloned()
        .map(in_web)
        .collect();
    json!({
        "kind": "board", "projectId": "p1", "boardListId": "web", "currentUserId": "me",
        "lists": [
            opened,
            { "id": "ios", "name": "iOS", "projectId": "p1" },
            { "id": "bug", "name": "Bug", "projectId": "p1", "listType": "label" },
        ],
        "tasks": tasks, "now": NOW,
    })
}

/// The Inbox and Done cards of a default board; the columns between are empty.
fn inbox_and_done(inbox: Value, done: Value) -> Value {
    ok(json!([
        cell("waiting", json!([])),
        cell("__virtual_inbox__", inbox),
        cell("ready", json!([])),
        cell("doing", json!([])),
        cell("__virtual_done__", done),
    ]))
}

/// The board follows the list it was opened from (ADEV-695): the cards the list view would show,
/// in the order it would show them, with Done and the float of cards that need a person kept by
/// the board. Core-first; web replays this file against the rule through the WebAssembly build.
fn board_view_cases() -> Vec<Case> {
    let rule = "boardView";
    let plain = || {
        json!([
            { "id": "p1", "priority": 1, "assigneeId": "me" },
            { "id": "p3", "priority": 3, "assigneeId": "me" },
            { "id": "p3-you", "priority": 3, "assigneeId": "you" },
            { "id": "p3-ios", "priority": 3, "assigneeId": "me", "listIds": ["web", "ios"] },
            { "id": "p2-bug", "priority": 2, "assigneeId": "me", "listIds": ["web", "bug"] },
        ])
    };
    // The store order leads with the dated card, so newest first is told apart from it.
    let unplaced = || {
        json!([
            { "id": "dated", "createdAt": "2026-11-02T09:00:00.000Z",
              "dueDateTime": "2026-11-20T09:00:00.000Z" },
            { "id": "middle", "createdAt": "2026-11-03T09:00:00.000Z" },
            { "id": "newest", "createdAt": "2026-11-04T09:00:00.000Z" },
            { "id": "placed", "createdAt": "2026-11-01T09:00:00.000Z" },
        ])
    };
    vec![
        case(
            "view/no-filters-shows-every-open-card",
            rule,
            view_board(json!({}), plain()),
            inbox_and_done(json!(["p3", "p3-ios", "p3-you", "p2-bug", "p1"]), json!([])),
        ),
        case(
            "view/a-priority-filter-keeps-that-priority",
            rule,
            view_board(json!({ "filterPriority": "3" }), plain()),
            inbox_and_done(json!(["p3", "p3-ios", "p3-you"]), json!([])),
        ),
        case(
            "view/an-assignee-filter-is-relative-to-the-viewer",
            rule,
            view_board(
                json!({ "filterPriority": "3", "filterAssignee": "current_user" }),
                plain(),
            ),
            inbox_and_done(json!(["p3", "p3-ios"]), json!([])),
        ),
        case(
            "view/in-lists-against-a-second-regular-list",
            rule,
            view_board(json!({ "filterInLists": "list:ios" }), plain()),
            inbox_and_done(json!(["p3-ios"]), json!([])),
        ),
        case(
            "view/in-lists-against-a-label-list",
            rule,
            view_board(json!({ "filterInLists": "list:bug" }), plain()),
            inbox_and_done(json!(["p2-bug"]), json!([])),
        ),
        case(
            "view/an-unknown-filter-value-keeps-the-card",
            rule,
            view_board(
                json!({ "filterInLists": "a_value_from_a_newer_build" }),
                plain(),
            ),
            inbox_and_done(json!(["p3", "p3-ios", "p3-you", "p2-bug", "p1"]), json!([])),
        ),
        case(
            "view/a-sort-orders-the-column",
            rule,
            view_board(json!({ "sortBy": "priority" }), plain()),
            inbox_and_done(json!(["p3", "p3-ios", "p3-you", "p2-bug", "p1"]), json!([])),
        ),
        case(
            "view/a-manual-sort-keeps-the-manual-order",
            rule,
            view_board(
                json!({ "sortBy": "manual", "manualSortOrder": ["p2-bug", "p1", "p3"] }),
                plain(),
            ),
            inbox_and_done(json!(["p2-bug", "p1", "p3", "p3-ios", "p3-you"]), json!([])),
        ),
        // The order `rows` draws the same list in (ADEV-1810).
        case(
            "view/a-manual-sort-puts-cards-nobody-placed-last-newest-first",
            rule,
            view_board(
                json!({ "sortBy": "manual", "manualSortOrder": ["placed"] }),
                unplaced(),
            ),
            inbox_and_done(json!(["placed", "newest", "middle", "dated"]), json!([])),
        ),
        case(
            "view/a-manual-sort-with-nothing-placed-is-newest-first",
            rule,
            view_board(json!({ "sortBy": "manual" }), unplaced()),
            inbox_and_done(json!(["newest", "middle", "dated", "placed"]), json!([])),
        ),
        case(
            "view/no-saved-sort-is-automatic-whatever-the-manual-order",
            rule,
            view_board(
                json!({ "manualSortOrder": ["p1", "p2-bug", "p3"] }),
                plain(),
            ),
            inbox_and_done(json!(["p3", "p3-ios", "p3-you", "p2-bug", "p1"]), json!([])),
        ),
        case(
            "view/cards-that-need-a-person-float-above-the-sort",
            rule,
            view_board(
                json!({ "sortBy": "priority" }),
                json!([
                    { "id": "high", "priority": 3 },
                    { "id": "asked", "priority": 0, "attentionReason": "agent_question",
                      "attentionAt": "2026-11-12T09:00:00.000Z" },
                    { "id": "low", "priority": 1 },
                ]),
            ),
            inbox_and_done(json!(["asked", "high", "low"]), json!([])),
        ),
        case(
            "view/completion-is-the-boards-through-done-and-its-window",
            rule,
            view_board(
                json!({ "filterCompletion": "default" }),
                json!([
                    { "id": "open" },
                    { "id": "finished", "completed": true, "completedAt": "2026-11-12T10:00:00.000Z",
                      "updatedAt": "2026-11-12T10:00:00.000Z" },
                    { "id": "long-ago", "completed": true, "completedAt": "2026-10-01T10:00:00.000Z",
                      "updatedAt": "2026-10-01T10:00:00.000Z" },
                ]),
            ),
            inbox_and_done(json!(["open"]), json!(["finished"])),
        ),
        case(
            "view/the-other-filters-still-apply-to-a-finished-card",
            rule,
            view_board(
                json!({ "filterPriority": "3" }),
                json!([
                    { "id": "finished-high", "priority": 3, "completed": true,
                      "completedAt": "2026-11-12T10:00:00.000Z", "updatedAt": "2026-11-12T10:00:00.000Z" },
                    { "id": "finished-low", "priority": 1, "completed": true,
                      "completedAt": "2026-11-12T10:00:00.000Z", "updatedAt": "2026-11-12T10:00:00.000Z" },
                ]),
            ),
            inbox_and_done(json!([]), json!(["finished-high"])),
        ),
    ]
}

/// The text of `board-view.json` (ADEV-695).
pub fn board_view_fixture() -> Result<String, String> {
    render(
        board_view_cases(),
        "crates/astrid-rules/src/board_cards.rs (BoardView, column_cards) and filters::keeps_except_completion",
        json!({
            "canonicalSource": "astrid-core board_cards::column_cards, core-first (ADEV-695): the board shows the cards the list view would show, in its order, keeping Done's window and the float of cards that need a person. Web replaces lib/board-live-filters.ts and the row sort with this. `filterInLists` takes `list:<id>` besides in_list, not_in_list and public_lists.",
        }),
    )
}

/// The tasks every list-view case of `status-filter.json` filters: one per kind of column.
fn status_filter_tasks() -> Value {
    json!([
        { "id": "a-idea", "title": "Idea" },
        { "id": "b-empty-role", "title": "Empty role", "statusRole": "" },
        { "id": "c-doing", "title": "Doing", "statusRole": "doing" },
        { "id": "d-waiting", "title": "Waiting", "statusRole": "waiting" },
        { "id": "e-review", "title": "In review", "statusRole": "in-review" },
        { "id": "f-done-waiting", "title": "Done, still Waiting", "statusRole": "waiting",
          "completed": true, "completedAt": NOW, "updatedAt": NOW },
    ])
}

/// `rows` over [`status_filter_tasks`] for a list whose `filterHiddenStatuses` is `hidden`.
fn status_rows(hidden: Value, completion: &str) -> Value {
    json!({
        "kind": "rows", "now": NOW, "idsOnly": true,
        "list": { "id": "l", "filterCompletion": completion, "filterHiddenStatuses": hidden },
        "tasks": status_filter_tasks(),
    })
}

fn shown_ids(ids: Value) -> Value {
    json!({ "ok": true, "value": { "ids": ids } })
}

/// The board-state filter (web `lib/status-filter.ts`, ADEV-397; astrid-ios ADEV-993). Core-first
/// because web's rule is a TypeScript function no exporter driver runs yet; every `expect` is one
/// of web's own assertions (`tests/lib/status-filter-adev-397.test.ts`) written out over the list
/// view and the board.
fn status_filter_cases() -> Vec<Case> {
    let rule = "statusFilter";
    let every = json!([
        "a-idea",
        "b-empty-role",
        "c-doing",
        "d-waiting",
        "e-review",
        "f-done-waiting"
    ]);
    vec![
        case(
            "rows/nothing-hidden-shows-every-state",
            rule,
            status_rows(Value::Null, "all"),
            shown_ids(every.clone()),
        ),
        case(
            "rows/hides-waiting-and-done-keeps-the-rest",
            rule,
            status_rows(json!("waiting,__done__"), "all"),
            shown_ids(json!(["a-idea", "b-empty-role", "c-doing", "e-review"])),
        ),
        case(
            "rows/no-state-is-inbox",
            rule,
            status_rows(json!("__inbox__"), "all"),
            shown_ids(json!([
                "c-doing",
                "d-waiting",
                "e-review",
                "f-done-waiting"
            ])),
        ),
        case(
            "rows/a-custom-state-by-its-role",
            rule,
            status_rows(json!("in-review"), "all"),
            shown_ids(json!([
                "a-idea",
                "b-empty-role",
                "c-doing",
                "d-waiting",
                "f-done-waiting"
            ])),
        ),
        case(
            "rows/a-completed-task-is-done-whatever-its-role",
            rule,
            status_rows(json!("waiting"), "all"),
            shown_ids(json!([
                "a-idea",
                "b-empty-role",
                "c-doing",
                "e-review",
                "f-done-waiting"
            ])),
        ),
        case(
            "rows/the-stored-value-is-read-tolerantly",
            rule,
            status_rows(json!(" waiting, __done__,,waiting"), "all"),
            shown_ids(json!(["a-idea", "b-empty-role", "c-doing", "e-review"])),
        ),
        case(
            "rows/junk-hides-nothing",
            rule,
            status_rows(json!(" , ,"), "all"),
            shown_ids(every),
        ),
        case(
            "rows/it-narrows-task-completion-and-never-widens-it",
            rule,
            status_rows(json!("__inbox__,doing,waiting,in-review"), "incomplete"),
            shown_ids(json!([])),
        ),
        case(
            "board/hides-the-same-states-on-the-board",
            rule,
            view_board(
                json!({ "filterHiddenStatuses": "waiting,__done__" }),
                json!([
                    { "id": "idea" },
                    { "id": "doing", "statusRole": "doing" },
                    { "id": "waiting", "statusRole": "waiting" },
                    { "id": "finished", "completed": true, "completedAt": "2026-11-12T10:00:00.000Z",
                      "updatedAt": "2026-11-12T10:00:00.000Z" },
                ]),
            ),
            ok(json!([
                cell("waiting", json!([])),
                cell("__virtual_inbox__", json!(["idea"])),
                cell("ready", json!([])),
                cell("doing", json!(["doing"])),
                cell("__virtual_done__", json!([])),
            ])),
        ),
    ]
}

/// The text of `status-filter.json` (ADEV-993).
pub fn status_filter_fixture() -> Result<String, String> {
    render(
        status_filter_cases(),
        "crates/astrid-rules/src/filters/mod.rs (matches_hidden_statuses, column_id, hidden_statuses), through filters::keeps and keeps_except_completion",
        json!({
            "canonicalSource": "astrid-web lib/status-filter.ts (parseHiddenStatuses, matchesStatusFilter) and lib/task-status.ts (taskColumnId), ADEV-397. A list's `filterHiddenStatuses` names the hidden board columns, comma-separated: a state role, `__inbox__` for no state, `__done__` for a completed task whatever its role. Generated here, core-first (astrid-ios ADEV-993): the expectations are web's own test cases.",
            "inboxColumnId": "__inbox__",
            "doneColumnId": "__done__",
        }),
    )
}

/// The "Assigned by" filter (ADEV-1742), over the tasks of one reader, `me`.
fn assigned_by_filter_cases() -> Vec<Case> {
    let rule = "filters::matches_assigned_by";
    let agent = json!({ "id": "ai-agent-claude", "name": "Claude Agent", "isAIAgent": true });
    let tasks = json!([
        { "id": "a-handed-back-to-me", "title": "t", "creatorId": "me", "assigneeId": "me", "assignedBy": agent },
        { "id": "b-picked-up-by-an-agent", "title": "t", "creatorId": "me", "assigneeId": "ai-agent-claude", "assignedBy": agent },
        { "id": "c-anns-i-gave-away", "title": "t", "creatorId": "ann", "assigneeId": "ai-agent-claude", "assignedBy": { "id": "me" } },
        { "id": "d-anns-i-took", "title": "t", "creatorId": "ann", "assigneeId": "me", "assignedBy": { "id": "me" } },
        { "id": "e-born-mine-from-ann", "title": "t", "creatorId": "ann", "assigneeId": "me", "assignedBy": null },
        { "id": "f-my-own", "title": "t", "creatorId": "me", "assigneeId": "me" },
        { "id": "g-nobodys", "title": "t", "creatorId": "me" },
    ]);
    let rows = |reader: Value, filters: Value| {
        let mut list = json!({ "id": "l", "filterCompletion": "all" });
        for (key, value) in filters.as_object().expect("filters are an object") {
            list[key] = value.clone();
        }
        json!({
            "kind": "rows", "now": NOW, "idsOnly": true, "currentUserId": reader,
            "list": list, "tasks": tasks,
        })
    };
    let by = |who: &str| json!({ "filterAssignedBy": who });
    let from_others = json!([
        "a-handed-back-to-me",
        "d-anns-i-took",
        "e-born-mine-from-ann"
    ]);
    vec![
        case(
            "rows/me-is-what-i-gave-or-made",
            rule,
            rows(json!("me"), by("current_user")),
            shown_ids(json!([
                "b-picked-up-by-an-agent",
                "c-anns-i-gave-away",
                "f-my-own",
                "g-nobodys"
            ])),
        ),
        case(
            "rows/not-me-has-what-an-agent-handed-back",
            rule,
            rows(json!("me"), by("not_current_user")),
            shown_ids(from_others.clone()),
        ),
        case(
            "rows/one-person-by-id",
            rule,
            rows(json!("me"), by("ai-agent-claude")),
            shown_ids(json!(["a-handed-back-to-me"])),
        ),
        case(
            "rows/taking-a-task-leaves-its-creator-as-the-giver",
            rule,
            rows(json!("me"), by("ann")),
            shown_ids(json!(["d-anns-i-took", "e-born-mine-from-ann"])),
        ),
        case(
            "rows/ive-assigned-keeps-a-task-an-agent-picked-up",
            rule,
            rows(
                json!("me"),
                json!({ "filterAssignedBy": "current_user", "filterAssignee": "not_current_user" }),
            ),
            shown_ids(json!(["b-picked-up-by-an-agent", "c-anns-i-gave-away"])),
        ),
        case(
            "rows/signed-out-gave-nothing",
            rule,
            rows(Value::Null, by("current_user")),
            shown_ids(json!([])),
        ),
        case(
            "board/reads-the-giver-too",
            rule,
            view_board(by("not_current_user"), tasks.clone()),
            ok(json!([
                cell("waiting", json!([])),
                cell("__virtual_inbox__", from_others),
                cell("ready", json!([])),
                cell("doing", json!([])),
                cell("__virtual_done__", json!([])),
            ])),
        ),
    ]
}

/// The text of `assigned-by-filter.json` (ADEV-1742).
pub fn assigned_by_filter_fixture() -> Result<String, String> {
    render(
        assigned_by_filter_cases(),
        "crates/astrid-rules/src/filters/mod.rs (matches_assigned_by) and model/task.rs (Task::giver_id)",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/model/task.rs (Task::giver_id), core-first (ADEV-1742). `filterAssignedBy` reads who gave the task to its assignee: `assignedBy` when the server sent it, else the creator. Somebody assigning a task to themselves did not give it, so its creator still did.",
        }),
    )
}

/// My Tasks' "Assigned to me by others" (ADEV-1731), over the tasks of one reader, `me`.
fn my_tasks_include_assigned_cases() -> Vec<Case> {
    let rule = "filters::include_assigned";
    let agent = json!({ "id": "ai-agent-claude", "name": "Claude Agent", "isAIAgent": true });
    let old = "2026-10-01T12:00:00.000Z";
    let recent = "2026-11-12T10:00:00.000Z";
    let tasks = json!([
        { "id": "due-today", "title": "t", "assigneeId": "me", "creatorId": "me",
          "dueDateTime": "2026-11-12T00:00:00.000Z", "isAllDay": true, "createdAt": old },
        { "id": "my-own-undated", "title": "t", "assigneeId": "me", "creatorId": "me",
          "createdAt": recent },
        { "id": "handed-back-now", "title": "t", "assigneeId": "me", "creatorId": "me",
          "createdAt": "2026-10-04T12:00:00.000Z", "assignedBy": agent, "assignedAt": recent, "priority": 3 },
        { "id": "handed-back-before", "title": "t", "assigneeId": "me", "creatorId": "me",
          "createdAt": "2026-10-03T12:00:00.000Z", "assignedBy": agent, "assignedAt": "2026-11-02T10:00:00.000Z" },
        { "id": "born-mine", "title": "t", "assigneeId": "me", "creatorId": "ann",
          "createdAt": recent },
        { "id": "taken-by-me", "title": "t", "assigneeId": "me", "creatorId": "ann",
          "createdAt": recent, "assignedBy": { "id": "me" }, "assignedAt": recent },
        { "id": "done-long-ago", "title": "t", "assigneeId": "me", "creatorId": "ann",
          "createdAt": old, "assignedBy": agent, "assignedAt": recent,
          "completed": true, "completedAt": old, "updatedAt": old },
        { "id": "anns", "title": "t", "assigneeId": "ann", "creatorId": "ann",
          "createdAt": recent, "assignedBy": agent, "assignedAt": recent },
    ]);
    let rows = |preferences: Value| {
        json!({
            "kind": "rows", "now": NOW, "idsOnly": true, "currentUserId": "me",
            "myTasks": preferences, "tasks": tasks,
        })
    };
    let today = |include: Value| {
        rows(json!({ "filterDueDate": "today", "sortBy": "when", "includeAssigned": include }))
    };
    vec![
        case(
            "rows/unset-follows-the-date-filter",
            rule,
            rows(json!({ "filterDueDate": "today", "sortBy": "when" })),
            shown_ids(json!(["due-today"])),
        ),
        case(
            "rows/none-follows-the-date-filter",
            rule,
            today(json!("none")),
            shown_ids(json!(["due-today"])),
        ),
        case(
            "rows/recent-adds-what-others-gave-me-in-the-last-day",
            rule,
            today(json!("recent")),
            shown_ids(json!(["due-today", "handed-back-now", "born-mine"])),
        ),
        case(
            "rows/all-adds-it-whenever-it-was",
            rule,
            today(json!("all")),
            shown_ids(json!([
                "due-today",
                "handed-back-now",
                "born-mine",
                "handed-back-before"
            ])),
        ),
        case(
            "rows/a-value-from-a-newer-build-adds-nothing",
            rule,
            today(json!("next_quarter")),
            shown_ids(json!(["due-today"])),
        ),
        case(
            "rows/the-other-filters-still-decide",
            rule,
            rows(json!({
                "filterDueDate": "today", "sortBy": "when", "includeAssigned": "all",
                "filterPriority": [3],
            })),
            shown_ids(json!(["handed-back-now"])),
        ),
        case(
            "rows/it-takes-nothing-away-without-a-date-filter",
            rule,
            rows(json!({ "sortBy": "when", "includeAssigned": "recent", "filterPriority": [3] })),
            shown_ids(json!(["handed-back-now"])),
        ),
        case(
            "line/it-is-not-a-filter-to-clear",
            rule,
            json!({
                "kind": "filteredLine",
                "list": { "id": "virtual:my-tasks", "name": "My Tasks", "includeAssigned": "all" },
            }),
            ok(Value::Null),
        ),
    ]
}

/// The text of `my-tasks-include-assigned.json` (ADEV-1731).
pub fn my_tasks_include_assigned_fixture() -> Result<String, String> {
    render(
        my_tasks_include_assigned_cases(),
        "crates/astrid-rules/src/filters/include_assigned.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/filters/include_assigned.rs, core-first (ADEV-1731). My Tasks' `includeAssigned` preference: `recent` and `all` show what somebody else assigned to the reader although the date filter hides it; `none`, unset and unknown values add nothing. Who assigned it is `assignedBy`, else the creator.",
        }),
    )
}

/// The project view (ADEV-709): a project opened like a list of its lists' tasks.
fn project_view_cases() -> Vec<Case> {
    let rule = "projectView";
    let lists = || {
        json!([
            { "id": "web", "name": "Web", "projectId": "p1", "createdAt": "2026-01-01T00:00:00.000Z" },
            { "id": "ios", "name": "iOS", "projectId": "p1", "createdAt": "2026-02-01T00:00:00.000Z" },
            { "id": "home", "name": "Home" },
        ])
    };
    let tasks = || {
        json!([
            { "id": "a", "listIds": ["web"] },
            { "id": "b", "listIds": ["ios", "web", "home", "secret"] },
            { "id": "c", "listIds": ["ios"] },
            { "id": "elsewhere", "listIds": ["home"] },
        ])
    };
    let view = |wide: bool, view: Value, lists: Value| {
        json!({
            "kind": "projectView", "projectId": "p1", "lists": lists, "tasks": tasks(),
            "view": view, "wide": wide, "now": NOW,
        })
    };
    let new_task = |group: Value, filter: Value, default: Value| {
        json!({
            "kind": "projectViewNewTask", "projectId": "p1", "lists": lists(),
            "groupListId": group, "filterInLists": filter, "defaultListId": default,
        })
    };
    let picked = |group: Value, picked: &str| {
        json!({
            "kind": "projectViewNewTask", "projectId": "p1", "lists": lists(),
            "groupListId": group, "pickedListId": picked, "filterInLists": "list:web",
            "defaultListId": "web",
        })
    };
    let drop_req = |group: Value, column: &str| {
        json!({
            "kind": "projectViewDrop", "projectId": "p1", "column": column, "index": 0,
            "groupListId": group, "now": NOW,
            "lists": [
                { "id": "web", "name": "Web", "projectId": "p1", "manualSortOrder": ["x"] },
                { "id": "ios", "name": "iOS", "projectId": "p1" },
            ],
            "task": { "id": "a", "listIds": ["web"], "statusRole": "doing" },
            "tasks": [
                { "id": "a", "listIds": ["web"], "statusRole": "doing" },
                { "id": "x", "listIds": ["web"], "statusRole": "ready" },
            ],
        })
    };
    vec![
        case(
            "sorted-by-list/one-group-per-list-a-task-in-two-is-in-both-and-drops-the-groups-own-chip",
            rule,
            view(true, json!({ "id": "v", "name": "v" }), lists()),
            ok(json!({
                "viewMode": "board", "sortBy": "list", "grouped": true, "defaultListId": "web",
                "groups": [
                    { "listId": "web", "taskIds": ["a", "b"],
                      "chips": { "a": [], "b": ["ios", "home"] } },
                    { "listId": "ios", "taskIds": ["b", "c"],
                      "chips": { "b": ["web", "home"], "c": [] } },
                ],
            })),
        ),
        case(
            "phone/opens-in-list-view-with-the-automatic-sort-and-every-chip-of-the-projects-lists",
            rule,
            view(false, json!({ "id": "v", "name": "v" }), lists()),
            ok(json!({
                "viewMode": "list", "sortBy": null, "grouped": false,
                "groups": [{
                    "listId": null, "taskIds": ["a", "b", "c"],
                    "chips": { "a": ["web"], "b": ["web", "ios", "home"], "c": ["ios"] },
                }],
            })),
        ),
        case(
            "chips/a-list-the-viewer-cannot-see-is-never-named",
            rule,
            view(false, json!({ "id": "v", "name": "v" }), lists()),
            ok(json!({ "groups": [{ "chips": { "b": ["web", "ios", "home"] } }] })),
        ),
        case(
            "filter/in-lists-limits-the-project-view-to-one-list",
            rule,
            view(
                false,
                json!({ "id": "v", "name": "v", "filterInLists": "list:ios" }),
                lists(),
            ),
            ok(json!({ "groups": [{ "taskIds": ["b", "c"] }] })),
        ),
        case(
            "project-with-one-list/yields-no-groups-and-no-chip-for-that-list",
            rule,
            view(
                true,
                json!({ "id": "v", "name": "v" }),
                json!([{ "id": "web", "name": "Web", "projectId": "p1" }]),
            ),
            ok(json!({
                "grouped": false,
                "groups": [{ "listId": null, "taskIds": ["a", "b"], "chips": { "a": [], "b": [] } }],
            })),
        ),
        case(
            "new-task/in-a-group-goes-to-that-groups-list",
            "projectViewNewTask",
            new_task(json!("ios"), json!("list:web"), json!("web")),
            ok(json!({ "listId": "ios" })),
        ),
        case(
            "new-task/filtered-to-one-list-goes-there",
            "projectViewNewTask",
            new_task(Value::Null, json!("list:ios"), json!("web")),
            ok(json!({ "listId": "ios" })),
        ),
        case(
            "new-task/otherwise-the-chosen-default",
            "projectViewNewTask",
            new_task(Value::Null, Value::Null, json!("ios")),
            ok(json!({ "listId": "ios" })),
        ),
        case(
            "new-task/a-default-no-longer-among-the-lists-is-the-first",
            "projectViewNewTask",
            new_task(Value::Null, Value::Null, json!("gone")),
            ok(json!({ "listId": "web" })),
        ),
        case(
            "new-task/a-quick-add-pick-wins-over-the-filter-and-the-default",
            "projectViewNewTask",
            picked(Value::Null, "ios"),
            ok(json!({ "listId": "ios", "choices": ["web", "ios"], "offersPicker": true })),
        ),
        case(
            "new-task/a-quick-add-pick-never-beats-the-group",
            "projectViewNewTask",
            picked(json!("web"), "ios"),
            ok(json!({ "listId": "web", "choices": ["web", "ios"], "offersPicker": false })),
        ),
        case(
            "new-task/a-pick-no-longer-among-the-lists-falls-back",
            "projectViewNewTask",
            picked(Value::Null, "home"),
            ok(json!({ "listId": "web", "choices": ["web", "ios"], "offersPicker": true })),
        ),
        case(
            "drop/in-a-group-writes-that-lists-manual-order",
            "projectViewDrop",
            drop_req(json!("web"), "ready"),
            ok(json!({ "columnMove": { "statusRole": "ready" }, "manualOrder": ["a", "x"] })),
        ),
        case(
            "drop/flat-board-another-column-changes-status-and_writes-no-order",
            "projectViewDrop",
            drop_req(Value::Null, "ready"),
            ok(json!({ "columnMove": { "statusRole": "ready" }, "manualOrder": null })),
        ),
        case(
            "drop/flat-board-within-a-column-writes-nothing",
            "projectViewDrop",
            drop_req(Value::Null, "doing"),
            ok(json!({ "columnMove": null, "manualOrder": null })),
        ),
    ]
}

/// The text of `project-view.json` (ADEV-709).
pub fn project_view_fixture() -> Result<String, String> {
    render(
        project_view_cases(),
        "crates/astrid-rules/src/project_view.rs",
        json!({
            "canonicalSource": "astrid-web docs/specs/PROJECT_VIEW.md, core-first (ADEV-709): a project opens like a list whose tasks are the tasks of its lists. Sorted by List it is the lane board `board-rows.json` draws; otherwise one flat list or board. docs/CONTRACTS.md D78.",
        }),
    )
}

/// The text of `board-rows.json` (AWTD-1676).
pub fn board_rows_fixture() -> Result<String, String> {
    render(
        board_rows_cases(),
        "crates/astrid-rules/src/board_rows.rs",
        json!({
            "canonicalSource": "astrid-web lib/project-board-rows.ts (resolveBoardRows, boardRowCandidates, buildSwimlanes) — the expectations are web's own test cases (tests/lib/project-board-rows-awtd-1660.test.ts). Generated here until web's exporter takes it over; docs/CONTRACTS.md D67.",
        }),
    )
}

/// The text of `list-project-moves.json` (astrid-ios AITD-680).
pub fn list_project_moves_fixture() -> Result<String, String> {
    render(
        list_project_moves_cases(),
        "crates/astrid-rules/src/list_project_moves.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/list_project_moves.rs — core-first; the expectations are docs/CONTRACTS.md D68's permission table written out. astrid-web's PUT /api/v1/lists/{id} and POST /api/v1/lists enforce the same table (AWTD-1702).",
        }),
    )
}

/// The text of `sidebar-projects.json` (AWTD-1681).
pub fn sidebar_projects_fixture() -> Result<String, String> {
    render(
        sidebar_projects_cases(),
        "crates/astrid-rules/src/rows/sidebar.rs",
        json!({
            "canonicalSource": "astrid-web components/TaskManager/Sidebar/ProjectsSection.tsx (AWTD-1660) is the behaviour; the decisions it leaves implicit are settled core-first in crates/astrid-rules/src/rows/sidebar.rs — docs/CONTRACTS.md D70.",
            "decisions": {
                "whichProjects": "Every project the reader can see (GET /api/v1/projects: owned or member), including one with no lists. `projects` is null when Project Mode is off or there are no projects; never [].",
                "order": "Projects by name (falling back to the key), case folded, then id. The project's order, the same for every reader. Lists under a project by name, case folded, then id.",
                "listsUnderAProject": "Domain lists (no board columns, labels, milestones, iterations) whose own projectId names the project. Never Project.lists (a nested copy, stale after a move) and never saved board rows. A list sits under at most one project; repeats collapse. A list naming a project the reader cannot see is only in Lists.",
                "favorites": "A favourited list in a project shows in Favorites AND under its project. The Lists section is unchanged: a project's non-favourite lists stay in it, as on web.",
                "archivedOrHidden": "The server's Project has no archived or hidden field, so every visible project is a row.",
            },
        }),
    )
}

/// Astrid's own boards as one stored project policy: astrid-web `docs/FIXALL_WORKFLOW.md` →
/// *Autonomy* (Jon, 2026-11-15). Merge and deploy on green gates, additive migrations ship,
/// destructive ones and anything outward-facing (a store submission, money) ask Jon.
fn astrid_policy() -> Value {
    json!({
        "autonomy": {
            "merge": "allowed",
            "deploy": "allowed",
            "migrate": { "additive": "allowed", "destructive": "ask" },
            "release": "ask",
            "spend": "ask"
        },
        "escalation": { "to": "people", "userIds": ["jon"] }
    })
}

fn orch(kind: &str, project: Value, list: Value, rest: Value) -> Value {
    let mut request = json!({ "kind": kind, "project": project, "list": list });
    if let (Value::Object(request), Value::Object(rest)) = (&mut request, rest) {
        request.extend(rest);
    }
    request
}

fn may_req(project: Value, list: Value, agent: &str, action: &str, migration: Value) -> Value {
    orch(
        "orchestrationMay",
        project,
        list,
        json!({ "agent": agent, "action": action, "migration": migration }),
    )
}

fn decided(decision: &str, reason: &str) -> Value {
    ok(json!({ "decision": decision, "mustAsk": decision == "ask", "reason": reason }))
}

fn orchestration_cases() -> Vec<Case> {
    let none = Value::Null;
    let astrid = astrid_policy;
    let merge_asks = || json!({ "autonomy": { "merge": "ask" } });
    let set = || json!({ "routing": { "agents": ["claude", "copilot"] } });
    let routed = || json!({ "routing": { "assignTo": "codex", "agents": ["claude"] } });
    // A project that lets agents promote an idea, on a policy that asks for high confidence.
    let promoter = || {
        json!({
            "autonomy": { "promoteIdea": "allowed" },
            "tradeoff": { "minConfidenceToAct": "high" }
        })
    };
    let promote_req = |label: &str, confidence: &str| {
        orch(
            "orchestrationMay",
            promoter(),
            Value::Null,
            json!({ "agent": "claude", "action": "promoteIdea", "label": label, "confidence": confidence }),
        )
    };
    let route = |project: Value, agent: &str| {
        orch(
            "orchestrationRoute",
            project,
            Value::Null,
            json!({ "agent": agent }),
        )
    };
    let escalate = |project: Value, creator: Value| {
        orch(
            "orchestrationEscalate",
            project,
            Value::Null,
            json!({ "listOwnerId": "owner", "taskCreatorId": creator }),
        )
    };
    vec![
        case(
            "resolve/nothing-stored-is-todays-behaviour",
            "orchestrationPolicy",
            orch("orchestrationPolicy", none.clone(), none.clone(), json!({})),
            ok(json!({
                "routing": { "assignTo": null, "agents": null },
                "autonomy": {
                    "merge": "never", "deploy": "never",
                    "migrate": { "additive": "never", "destructive": "never" },
                    "release": "never", "spend": "never",
                    "promoteIdea": "never", "experimentStart": "never", "experimentStop": "never"
                },
                "escalation": { "to": "listOwner" }
            })),
        ),
        case(
            "resolve/astrid-fixall-autonomy-as-a-project-policy",
            "orchestrationPolicy",
            orch("orchestrationPolicy", astrid(), none.clone(), json!({})),
            ok(json!({
                "routing": { "assignTo": null, "agents": null },
                "autonomy": astrid()["autonomy"],
                "escalation": astrid()["escalation"]
            })),
        ),
        case(
            "resolve/a-list-overrides-one-field-and-inherits-the-rest",
            "orchestrationPolicy",
            orch("orchestrationPolicy", astrid(), merge_asks(), json!({})),
            ok(json!({ "autonomy": { "merge": "ask", "deploy": "allowed" } })),
        ),
        case(
            "resolve/a-list-with-no-project-has-only-its-own",
            "orchestrationPolicy",
            orch("orchestrationPolicy", none.clone(), merge_asks(), json!({})),
            ok(json!({ "autonomy": { "merge": "ask", "deploy": "never" } })),
        ),
        case(
            "resolve/a-null-assign-to-overrides-the-projects-agent",
            "orchestrationPolicy",
            orch(
                "orchestrationPolicy",
                json!({ "routing": { "assignTo": "claude" } }),
                json!({ "routing": { "assignTo": null } }),
                json!({}),
            ),
            ok(json!({ "routing": { "assignTo": null } })),
        ),
        case(
            "may/default-never-merges",
            "orchestrationMay",
            may_req(none.clone(), none.clone(), "claude", "merge", none.clone()),
            decided("never", "policy"),
        ),
        case(
            "may/default-never-deploys",
            "orchestrationMay",
            may_req(none.clone(), none.clone(), "claude", "deploy", none.clone()),
            decided("never", "policy"),
        ),
        case(
            "may/astrid-merges",
            "orchestrationMay",
            may_req(astrid(), none.clone(), "claude", "merge", none.clone()),
            decided("allowed", "policy"),
        ),
        case(
            "may/astrid-deploys",
            "orchestrationMay",
            may_req(astrid(), none.clone(), "claude", "deploy", none.clone()),
            decided("allowed", "policy"),
        ),
        case(
            "may/astrid-ships-an-additive-migration",
            "orchestrationMay",
            may_req(
                astrid(),
                none.clone(),
                "claude",
                "migrate",
                json!("additive"),
            ),
            decided("allowed", "policy"),
        ),
        case(
            "may/astrid-asks-before-a-destructive-migration",
            "orchestrationMay",
            may_req(
                astrid(),
                none.clone(),
                "claude",
                "migrate",
                json!("destructive"),
            ),
            decided("ask", "policy"),
        ),
        case(
            "may/an-unclassified-migration-is-destructive",
            "orchestrationMay",
            may_req(astrid(), none.clone(), "claude", "migrate", none.clone()),
            decided("ask", "unclassifiedMigration"),
        ),
        case(
            "may/astrid-asks-before-a-store-release",
            "orchestrationMay",
            may_req(astrid(), none.clone(), "claude", "release", none.clone()),
            decided("ask", "policy"),
        ),
        case(
            "may/astrid-asks-before-spending",
            "orchestrationMay",
            may_req(astrid(), none.clone(), "claude", "spend", none.clone()),
            decided("ask", "policy"),
        ),
        case(
            "may/a-list-that-asks-to-merge-overrides-the-project",
            "orchestrationMay",
            may_req(astrid(), merge_asks(), "claude", "merge", none.clone()),
            decided("ask", "policy"),
        ),
        case(
            "may/a-destructive-migration-is-never-freer-than-an-additive-one",
            "orchestrationMay",
            may_req(
                json!({ "autonomy": { "migrate": { "additive": "never", "destructive": "allowed" } } }),
                none.clone(),
                "claude",
                "migrate",
                json!("destructive"),
            ),
            decided("never", "destructiveFloor"),
        ),
        case(
            "may/an-agent-the-list-does-not-admit-may-do-nothing",
            "orchestrationMay",
            may_req(set(), none.clone(), "codex", "merge", none.clone()),
            decided("never", "notAdmitted"),
        ),
        case(
            "route/default-any-agent-the-claim-decides",
            "orchestrationRoute",
            route(none.clone(), "codex"),
            ok(json!({ "take": true, "reason": "anyAdmittedAgent" })),
        ),
        case(
            "route/an-admitted-agent-takes",
            "orchestrationRoute",
            route(set(), "Copilot"),
            ok(json!({ "take": true, "reason": "anyAdmittedAgent" })),
        ),
        case(
            "route/an-agent-off-the-set-does-not",
            "orchestrationRoute",
            route(set(), "codex"),
            ok(json!({ "take": false, "reason": "notAdmitted" })),
        ),
        case(
            "route/the-routed-agent-takes-even-off-the-set",
            "orchestrationRoute",
            route(routed(), "codex"),
            ok(json!({ "take": true, "reason": "routed" })),
        ),
        case(
            "route/every-other-agent-leaves-it",
            "orchestrationRoute",
            route(routed(), "claude"),
            ok(json!({ "take": false, "reason": "routedElsewhere" })),
        ),
        case(
            "escalate/default-the-list-owner",
            "orchestrationEscalate",
            escalate(none.clone(), json!("ana")),
            ok(json!({
                "notify": ["owner"],
                "handBack": { "statusRole": null, "assigneeId": "owner", "completed": false }
            })),
        ),
        case(
            "escalate/astrid-asks-jon",
            "orchestrationEscalate",
            escalate(astrid(), json!("ana")),
            ok(json!({ "notify": ["jon"], "handBack": { "assigneeId": "jon" } })),
        ),
        case(
            "escalate/the-creator-or-else-the-owner",
            "orchestrationEscalate",
            escalate(
                json!({ "escalation": { "to": "taskCreator" } }),
                none.clone(),
            ),
            ok(json!({ "notify": ["owner"] })),
        ),
        case(
            "escalate/people-in-order-without-repeats",
            "orchestrationEscalate",
            escalate(
                json!({ "escalation": { "to": "people", "userIds": ["jon", "ana", "jon"] } }),
                none.clone(),
            ),
            ok(json!({ "notify": ["jon", "ana"], "handBack": { "assigneeId": "jon" } })),
        ),
        case(
            "escalate/nobody-named-falls-back-to-the-owner",
            "orchestrationEscalate",
            escalate(
                json!({ "escalation": { "to": "people", "userIds": [] } }),
                none.clone(),
            ),
            ok(json!({ "notify": ["owner"] })),
        ),
        case(
            "resolve/a-tradeoff-key-is-laid-over-the-defaults-field-by-field",
            "orchestrationPolicy",
            orch(
                "orchestrationPolicy",
                json!({ "tradeoff": { "goalOrder": ["g2", "g1"], "risk": { "reviewAt": "low" } } }),
                json!({ "tradeoff": { "risk": { "refuseAt": "medium" } } }),
                json!({}),
            ),
            ok(json!({ "tradeoff": {
                "goalOrder": ["g2", "g1"],
                "risk": { "reviewAt": "low", "refuseAt": "medium" },
                "guardrail": { "reviewAtBreachProbability": 0.1, "refuseAtBreachProbability": 0.5 },
                "experimentFirst": { "confidenceBelow": "medium", "riskAtLeast": "medium" },
                "minConfidenceToAct": "medium"
            } })),
        ),
        case(
            "may/the-new-actions-default-to-never",
            "orchestrationMay",
            may_req(
                none.clone(),
                none.clone(),
                "claude",
                "experimentStart",
                none.clone(),
            ),
            decided("never", "policy"),
        ),
        case(
            "may/an-agent-may-start-an-experiment-when-the-policy-allows-it",
            "orchestrationMay",
            may_req(
                json!({ "autonomy": { "experimentStart": "allowed", "experimentStop": "ask" } }),
                none.clone(),
                "claude",
                "experimentStart",
                none.clone(),
            ),
            decided("allowed", "policy"),
        ),
        case(
            "may/stopping-an-experiment-can-ask",
            "orchestrationMay",
            may_req(
                json!({ "autonomy": { "experimentStart": "allowed", "experimentStop": "ask" } }),
                none.clone(),
                "claude",
                "experimentStop",
                none.clone(),
            ),
            decided("ask", "policy"),
        ),
        case(
            "may/promote-idea-without-an-estimate-is-never",
            "orchestrationMay",
            may_req(
                promoter(),
                none.clone(),
                "claude",
                "promoteIdea",
                none.clone(),
            ),
            decided("never", "noEstimate"),
        ),
        case(
            "may/promote-idea-needs-the-do-now-label",
            "orchestrationMay",
            promote_req("experiment-first", "high"),
            decided("never", "notDoNow"),
        ),
        case(
            "may/promote-idea-needs-the-confidence-the-policy-asks",
            "orchestrationMay",
            promote_req("do-now", "medium"),
            decided("never", "belowConfidence"),
        ),
        case(
            "may/promote-idea-on-a-confident-do-now-follows-the-policy",
            "orchestrationMay",
            promote_req("do-now", "high"),
            decided("allowed", "policy"),
        ),
        case(
            "may/promote-idea-with-the-default-autonomy-stays-never",
            "orchestrationMay",
            orch(
                "orchestrationMay",
                none.clone(),
                none.clone(),
                json!({ "agent": "claude", "action": "promoteIdea", "label": "do-now", "confidence": "high" }),
            ),
            decided("never", "policy"),
        ),
        case(
            "refused/an-unknown-autonomy-word",
            "orchestrationMay",
            may_req(
                json!({ "autonomy": { "merge": "sometimes" } }),
                none.clone(),
                "claude",
                "merge",
                none,
            ),
            json!({ "ok": false }),
        ),
    ]
}

/// The text of `orchestration.json` (AWTD-1685).
pub fn orchestration_fixture() -> Result<String, String> {
    render(
        orchestration_cases(),
        "crates/astrid-rules/src/orchestration.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/orchestration.rs — core-first (AWTD-1685); design in docs/ORCHESTRATION_POLICY.md, decision docs/CONTRACTS.md D71. astrid-web stores the policy on Project and the override on TaskList, and its server asks these rules wherever an agent acts.",
            "astridPolicy": astrid_policy(),
            "astridPolicySource": "astrid-web docs/FIXALL_WORKFLOW.md → Autonomy (Jon, 2026-11-15): additive migrations ship, destructive ones and anything outward-facing wait for Jon. `jon` stands for his user id.",
        }),
    )
}

/// The trade-off policy (ADEV-273): the label an estimate earns, and the `policy` sort that
/// compares the key the server stored. Both are core-first: no client has them yet.
fn tradeoff_cases() -> Vec<Case> {
    let policy = || json!({ "tradeoff": { "goalOrder": ["g2", "g1"] } });
    let good = || {
        json!({
            "goalImpacts": [
                { "goalId": "g1", "delta": 5.0, "low": 2.0, "high": 8.0 },
                { "goalId": "g2", "delta": 1.0, "low": -1.0, "high": 3.0 }
            ],
            "guardrailImpacts": [{ "guardrailId": "r1", "breachProbability": 0.01 }],
            "risk": { "level": "low" },
            "confidence": "high",
            "source": "service",
            "createdAt": "2026-11-20T00:00:00Z"
        })
    };
    let edited = |edit: Value| {
        let mut estimate = good();
        if let (Value::Object(estimate), Value::Object(edit)) = (&mut estimate, edit) {
            estimate.extend(edit);
        }
        estimate
    };
    let evaluate = |project: Value, estimate: Value| json!({ "kind": "tradeoffEvaluate", "project": project, "list": null, "estimate": estimate });
    let label = |label: &str| ok(json!({ "label": label }));
    let rows = |tasks: Value| {
        json!({
            "kind": "rows", "now": NOW, "idsOnly": true,
            "list": { "id": "l", "sortBy": "policy", "filterCompletion": "all" },
            "tasks": tasks
        })
    };
    vec![
        case(
            "evaluate/no-policy-answers-null",
            "tradeoffEvaluate",
            evaluate(Value::Null, good()),
            ok(Value::Null),
        ),
        case(
            "evaluate/a-clear-estimate-is-do-now",
            "tradeoffEvaluate",
            evaluate(policy(), good()),
            ok(json!({
                "label": "do-now",
                "reasons": [
                    { "code": "goalImproves", "goalId": "g1", "delta": 5.0 },
                    { "code": "goalImproves", "goalId": "g2", "delta": 1.0 }
                ]
            })),
        ),
        case(
            "evaluate/no-estimate-needs-review",
            "tradeoffEvaluate",
            evaluate(policy(), Value::Null),
            ok(json!({ "label": "needs-review", "reasons": [{ "code": "noEstimate" }] })),
        ),
        case(
            "evaluate/a-stale-estimate-needs-review",
            "tradeoffEvaluate",
            evaluate(policy(), edited(json!({ "stale": true }))),
            ok(json!({ "label": "needs-review", "reasons": [{ "code": "stale" }] })),
        ),
        case(
            "evaluate/a-guardrail-at-the-review-threshold-needs-review",
            "tradeoffEvaluate",
            evaluate(
                policy(),
                edited(
                    json!({ "guardrailImpacts": [{ "guardrailId": "r1", "breachProbability": 0.1 }] }),
                ),
            ),
            ok(json!({
                "label": "needs-review",
                "reasons": [{ "code": "guardrailAtReview", "guardrailId": "r1", "breachProbability": 0.1, "threshold": 0.1 }]
            })),
        ),
        case(
            "evaluate/a-guardrail-at-the-refuse-threshold-is-dont",
            "tradeoffEvaluate",
            evaluate(
                policy(),
                edited(
                    json!({ "guardrailImpacts": [{ "guardrailId": "r1", "breachProbability": 0.5 }] }),
                ),
            ),
            ok(json!({
                "label": "dont",
                "reasons": [{ "code": "guardrailAtRefuse", "guardrailId": "r1", "breachProbability": 0.5, "threshold": 0.5 }]
            })),
        ),
        case(
            "evaluate/risk-at-the-review-level-needs-review",
            "tradeoffEvaluate",
            evaluate(policy(), edited(json!({ "risk": { "level": "medium" } }))),
            label("needs-review"),
        ),
        case(
            "evaluate/risk-at-the-refuse-level-is-dont",
            "tradeoffEvaluate",
            evaluate(policy(), edited(json!({ "risk": { "level": "high" } }))),
            label("dont"),
        ),
        case(
            "evaluate/low-confidence-runs-an-experiment-first",
            "tradeoffEvaluate",
            evaluate(policy(), edited(json!({ "confidence": "low" }))),
            ok(
                json!({ "label": "experiment-first", "reasons": [{ "code": "confidenceLow", "confidence": "low" }] }),
            ),
        ),
        case(
            "evaluate/the-policys-experiment-first-bar",
            "tradeoffEvaluate",
            evaluate(
                json!({ "tradeoff": {
                    "risk": { "reviewAt": "high" },
                    "experimentFirst": { "confidenceBelow": "high", "riskAtLeast": "medium" }
                } }),
                edited(json!({ "confidence": "medium", "risk": { "level": "medium" } })),
            ),
            ok(json!({
                "label": "experiment-first",
                "reasons": [{ "code": "experimentFirst", "confidence": "medium", "risk": "medium" }]
            })),
        ),
        case(
            "evaluate/an-unreturned-risk-is-unknown-and-never-good",
            "tradeoffEvaluate",
            evaluate(policy(), {
                let mut estimate = good();
                estimate.as_object_mut().map(|o| o.remove("risk"));
                estimate
            }),
            ok(json!({ "label": "needs-review", "reasons": [{ "code": "riskUnknown" }] })),
        ),
        case(
            "evaluate/unchecked-guardrails-on-a-project-that-states-them-need-review",
            "tradeoffEvaluate",
            evaluate(policy(), {
                let mut estimate = edited(json!({ "guardrailsStated": true }));
                estimate
                    .as_object_mut()
                    .map(|o| o.remove("guardrailImpacts"));
                estimate
            }),
            ok(json!({ "label": "needs-review", "reasons": [{ "code": "guardrailsUnknown" }] })),
        ),
        case(
            "evaluate/no-goal-improving-needs-review",
            "tradeoffEvaluate",
            evaluate(
                policy(),
                edited(
                    json!({ "goalImpacts": [{ "goalId": "g1", "delta": -1.0, "low": -2.0, "high": 0.0 }] }),
                ),
            ),
            ok(json!({ "label": "needs-review", "reasons": [{ "code": "noGoalImproves" }] })),
        ),
        case(
            "evaluate/a-goal-that-improves-downward",
            "tradeoffEvaluate",
            evaluate(
                policy(),
                edited(json!({ "goalImpacts": [
                    { "goalId": "g1", "delta": -1.0, "low": -2.0, "high": 0.0, "direction": "down" }
                ] })),
            ),
            label("do-now"),
        ),
        case(
            "evaluate/a-builtin-estimate-is-capped-at-experiment-first",
            "tradeoffEvaluate",
            evaluate(policy(), edited(json!({ "source": "builtin_llm" }))),
            ok(json!({
                "label": "experiment-first",
                "reasons": [
                    { "code": "builtinCapped" },
                    { "code": "goalImproves", "goalId": "g1", "delta": 5.0 },
                    { "code": "goalImproves", "goalId": "g2", "delta": 1.0 }
                ]
            })),
        ),
        case(
            "evaluate/a-builtin-estimate-can-still-be-refused",
            "tradeoffEvaluate",
            evaluate(
                policy(),
                edited(json!({ "source": "builtin_llm", "risk": { "level": "high" } })),
            ),
            label("dont"),
        ),
        case(
            "evaluate/the-sort-key-is-a-tuple-not-a-score",
            "tradeoffEvaluate",
            evaluate(policy(), edited(json!({ "costMicrocents": 250 }))),
            // [label do-now 0, guardrails at review 0, g2 band 1 (expected gain only), g1 band 0
            // (gains even at the low end), risk low 0, cost 250, newer: minus the epoch millis].
            ok(json!({ "sortKey": [0, 0, 1, 0, 0, 250, -1_795_132_800_000_i64] })),
        ),
        case(
            "evaluate/a-stored-value-outside-the-vocabulary-is-refused",
            "tradeoffEvaluate",
            evaluate(
                json!({ "tradeoff": { "risk": { "reviewAt": "scary" } } }),
                good(),
            ),
            json!({ "ok": false }),
        ),
        case(
            "evaluate/a-probability-outside-0-to-1-is-refused",
            "tradeoffEvaluate",
            evaluate(
                json!({ "tradeoff": { "guardrail": { "refuseAtBreachProbability": 1.5 } } }),
                good(),
            ),
            json!({ "ok": false }),
        ),
        case(
            "sort/policy-compares-the-stored-keys-and-leaves-unlabelled-tasks-last",
            "rows",
            rows(json!([
                { "id": "unlabelled", "title": "unlabelled" },
                { "id": "review", "title": "review", "estimate": { "label": "needs-review", "sortKey": [2, 0] } },
                { "id": "later", "title": "later", "estimate": { "label": "do-now", "sortKey": [0, 1, 5] } },
                { "id": "first", "title": "first", "estimate": { "label": "do-now", "sortKey": [0, 0, 9] } }
            ])),
            ok(json!({ "ids": ["first", "later", "review", "unlabelled"] })),
        ),
        case(
            "sort/policy-sinks-a-finished-task-and-ties-by-display-order",
            "rows",
            rows(json!([
                { "id": "done", "title": "done", "completed": true, "estimate": { "label": "do-now", "sortKey": [0] } },
                { "id": "b", "title": "b", "dueDateTime": "2026-12-02T09:00:00Z", "estimate": { "label": "do-now", "sortKey": [0, 1] } },
                { "id": "a", "title": "a", "dueDateTime": "2026-12-01T09:00:00Z", "estimate": { "label": "do-now", "sortKey": [0, 1] } }
            ])),
            ok(json!({ "ids": ["a", "b", "done"] })),
        ),
    ]
}

/// The text of `tradeoff.json` (ADEV-273).
pub fn tradeoff_fixture() -> Result<String, String> {
    render(
        tradeoff_cases(),
        "crates/astrid-rules/src/tradeoff.rs, crates/astrid-rules/src/filters/mod.rs (the `policy` sort)",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/tradeoff.rs — core-first (ADEV-273); design in docs/GOAL_SIGNALS.md §2 and §5, decision records docs/CONTRACTS.md D72 and D75. The server stores each estimate's sort key and compares it; the `policy` sort cases are here rather than in filters.json because that file was generated from web's implementation, which had no policy sort, until ADEV-1798.",
        }),
    )
}

fn question_cases() -> Vec<Case> {
    let ask_req = |edit: Value| {
        let mut base = json!({
            "kind": "questionAsk", "questionId": "q1", "taskId": "t1", "listId": "l1",
            "askerId": "claude", "askerIsAgent": true, "answererId": "jon",
            "questionCommentId": "c1", "resumeStatusRole": "doing",
            "now": "2026-11-16T10:00:00.000Z"
        });
        if let (Value::Object(base), Value::Object(edit)) = (&mut base, edit) {
            base.extend(edit);
        }
        base
    };
    let open = json!({
        "id": "q1", "taskId": "t1", "listId": "l1", "askerId": "claude", "askerIsAgent": true,
        "answererId": "jon", "questionCommentId": "c1", "resumeStatusRole": "doing",
        "askedAt": "2026-11-16T10:00:00Z", "state": "open"
    });
    let answer_req = |question: Value, author: &str, at: &str| {
        json!({
            "kind": "questionAnswer", "question": question,
            "reply": { "commentId": "c2", "authorId": author, "at": at }
        })
    };
    let refused = |code: &str| json!({ "ok": false, "error": { "kind": "refused", "code": code } });
    let waiting_q = |id: &str, who: &str, at: &str, state: &str| {
        let mut question = open.clone();
        question["id"] = json!(id);
        question["answererId"] = json!(who);
        question["askedAt"] = json!(at);
        question["state"] = json!(state);
        question
    };
    vec![
        case(
            "ask/records-the-question-and-hands-the-task-to-the-answerer",
            "questionAsk",
            ask_req(json!({})),
            ok(json!({
                "question": open.clone(),
                "handBack": { "statusRole": null, "assigneeId": "jon", "completed": false },
                "notify": ["jon"]
            })),
        ),
        case(
            "ask/a-person-may-ask-an-agent",
            "questionAsk",
            ask_req(
                json!({ "askerId": "jon", "askerIsAgent": false, "answererId": "claude", "resumeStatusRole": "ready" }),
            ),
            ok(json!({ "handBack": { "assigneeId": "claude" }, "notify": ["claude"] })),
        ),
        case(
            "ask/refused-to-oneself",
            "questionAsk",
            ask_req(json!({ "answererId": "claude" })),
            refused("QUESTION_NEEDS_ANOTHER_PERSON"),
        ),
        case(
            "ask/refused-on-a-finished-task",
            "questionAsk",
            ask_req(json!({ "taskCompleted": true })),
            refused("QUESTION_TASK_DONE"),
        ),
        case(
            "ask/refused-while-another-question-is-open",
            "questionAsk",
            ask_req(json!({ "openQuestionId": "q0" })),
            refused("QUESTION_ALREADY_OPEN"),
        ),
        case(
            "ask/refused-to-resume-in-waiting",
            "questionAsk",
            ask_req(json!({ "resumeStatusRole": "waiting" })),
            refused("QUESTION_BAD_RESUME_ROLE"),
        ),
        case(
            "answer/closes-it-and-returns-the-task-to-the-asker",
            "questionAnswer",
            answer_req(open.clone(), "jon", "2026-11-16T11:00:00.000Z"),
            ok(json!({
                "question": {
                    "state": "answered", "answerCommentId": "c2",
                    "answeredAt": "2026-11-16T11:00:00Z"
                },
                "write": { "statusRole": "doing", "assigneeId": "claude", "completed": false },
                "notify": ["claude"],
                "resume": { "questionId": "q1", "questionCommentId": "c1", "replyCommentId": "c2" }
            })),
        ),
        case(
            "answer/refused-from-anyone-but-the-answerer",
            "questionAnswer",
            answer_req(open.clone(), "ana", "2026-11-16T11:00:00.000Z"),
            refused("QUESTION_NOT_ANSWERER"),
        ),
        case(
            "answer/refused-before-the-question-was-asked",
            "questionAnswer",
            answer_req(open.clone(), "jon", "2026-11-16T09:00:00.000Z"),
            refused("QUESTION_REPLY_BEFORE_ASK"),
        ),
        case(
            "answer/refused-twice",
            "questionAnswer",
            answer_req(
                waiting_q("q1", "jon", "2026-11-16T10:00:00.000Z", "answered"),
                "jon",
                "2026-11-16T12:00:00.000Z",
            ),
            refused("QUESTION_CLOSED"),
        ),
        case(
            "waiting-on/my-open-questions-oldest-first-across-lists",
            "questionsWaitingOn",
            json!({
                "kind": "questionsWaitingOn", "personId": "jon",
                "questions": [
                    waiting_q("q2", "jon", "2026-11-16T10:00:00.000Z", "open"),
                    waiting_q("q3", "ana", "2026-11-16T09:00:00.000Z", "open"),
                    waiting_q("q1", "jon", "2026-11-14T10:00:00.000Z", "open"),
                    waiting_q("q0", "jon", "2026-11-13T10:00:00.000Z", "answered")
                ]
            }),
            ok(json!([
                { "id": "q1" },
                { "id": "q2" }
            ])),
        ),
        case(
            "marker/the-old-text-marker-is-still-read",
            "questionMarker",
            json!({ "kind": "questionMarker", "comment": "Which one?\n\nAGENT-HANDBACK: claude\n" }),
            ok(json!("claude")),
        ),
        case(
            "marker/no-marker-no-mailbox",
            "questionMarker",
            json!({ "kind": "questionMarker", "comment": "Just a comment" }),
            ok(json!(null)),
        ),
    ]
}

/// The text of `questions.json` (AWTD-1687).
pub fn questions_fixture() -> Result<String, String> {
    render(
        question_cases(),
        "crates/astrid-rules/src/questions.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/questions.rs — core-first (AWTD-1687). An open question is recorded on the task; astrid-web stores it, drives get_agent_queue attention from it (the AGENT-HANDBACK text marker stays accepted for one release) and lists the signed-in user's open questions.",
        }),
    )
}

fn hb_comment(
    by: Option<&str>,
    name: Option<&str>,
    agent: bool,
    at: Option<&str>,
    content: &str,
) -> Value {
    json!({ "authorId": by, "authorName": name, "authorIsAgent": agent, "content": content, "createdAt": at })
}

fn hb_request(comments: Value, rest: Value) -> Value {
    let mut request = json!({
        "kind": "replyHandBack", "assigneeId": "me", "currentUserId": "me", "completed": false,
        "comments": comments,
    });
    if let (Value::Object(request), Value::Object(rest)) = (&mut request, rest) {
        request.extend(rest);
    }
    request
}

fn hb_target(user_id: &str, name: &str, is_agent: bool) -> Value {
    ok(json!({
        "userId": user_id, "name": name, "isAgent": is_agent,
        "statusRole": if is_agent { json!("ready") } else { Value::Null },
    }))
}

const T0: &str = "2026-11-28T10:00:00.000Z";
const T1: &str = "2026-11-28T10:00:10.000Z";
const T2: &str = "2026-11-28T10:00:20.000Z";

fn claude_assigner() -> Value {
    json!({ "id": "ai-agent-claude", "name": "Claude Agent", "isAIAgent": true })
}

/// The cases `hand-back.json` records (ADEV-399): the astrid-ios `ReplyHandBackTests`, which
/// were the specification while iOS and web each kept a copy of the rule.
fn hand_back_cases() -> Vec<Case> {
    let agent_asked = json!([
        hb_comment(
            Some("ai-agent-claude"),
            Some("Claude Agent"),
            true,
            Some(T0),
            "Which one?"
        ),
        hb_comment(
            None,
            None,
            false,
            Some("2026-11-28T10:00:05.000Z"),
            "Status changed"
        ),
        hb_comment(Some("me"), Some("Jon"), false, Some(T1), "This one"),
    ]);
    let sam_at_t1 = json!([hb_comment(Some("sam"), Some("Sam"), false, Some(T1), "?")]);
    vec![
        case(
            "asker/an-agents-question-goes-back-to-the-agent-in-ready",
            "replyHandBack",
            hb_request(agent_asked.clone(), json!({})),
            hb_target("ai-agent-claude", "Claude Agent", true),
        ),
        case(
            "asker/a-person-gets-it-back-without-a-column-change",
            "replyHandBack",
            hb_request(
                json!([
                    hb_comment(Some("sam"), Some("Sam"), false, Some(T0), "?"),
                    hb_comment(Some("me"), None, false, Some(T1), "!"),
                ]),
                json!({}),
            ),
            hb_target("sam", "Sam", false),
        ),
        case(
            "asker/the-newest-other-author-by-time-not-position",
            "replyHandBack",
            hb_request(
                json!([
                    hb_comment(Some("sam"), Some("Sam"), false, Some(T2), "?"),
                    hb_comment(Some("ai-agent-claude"), None, true, Some(T0), "?"),
                ]),
                json!({}),
            ),
            hb_target("sam", "Sam", false),
        ),
        case(
            "asker/an-untimed-comment-sorts-before-the-timed-ones",
            "replyHandBack",
            hb_request(
                json!([
                    hb_comment(Some("ana"), Some("Ana"), false, Some(T0), "?"),
                    hb_comment(Some("sam"), Some("Sam"), false, None, "?"),
                ]),
                json!({}),
            ),
            hb_target("ana", "Ana", false),
        ),
        case(
            "asker/a-name-falls-back-to-the-id",
            "replyHandBack",
            hb_request(
                json!([hb_comment(Some("sam"), None, false, Some(T0), "?")]),
                json!({}),
            ),
            hb_target("sam", "sam", false),
        ),
        case(
            "offered/not-on-someone-elses-task",
            "replyHandBack",
            hb_request(agent_asked.clone(), json!({ "assigneeId": "sam" })),
            ok(Value::Null),
        ),
        case(
            "offered/not-on-a-done-task",
            "replyHandBack",
            hb_request(agent_asked.clone(), json!({ "completed": true })),
            ok(Value::Null),
        ),
        case(
            "offered/not-signed-out",
            "replyHandBack",
            hb_request(
                agent_asked,
                json!({ "assigneeId": null, "currentUserId": null }),
            ),
            ok(Value::Null),
        ),
        case(
            "offered/not-when-only-you-and-the-system-have-spoken",
            "replyHandBack",
            hb_request(
                json!([
                    hb_comment(None, None, false, Some(T0), "Status changed"),
                    hb_comment(Some("me"), None, false, Some(T1), "note"),
                ]),
                json!({}),
            ),
            ok(Value::Null),
        ),
        case(
            "assigned/an-agent-that-assigned-it-without-a-word-gets-it-back",
            "replyHandBack",
            hb_request(
                json!([hb_comment(Some("me"), Some("Jon"), false, Some(T2), "note")]),
                json!({ "assignedBy": claude_assigner(), "assignedAt": T0 }),
            ),
            hb_target("ai-agent-claude", "Claude Agent", true),
        ),
        case(
            "assigned/no-comments-at-all",
            "replyHandBack",
            hb_request(
                json!([]),
                json!({ "assignedBy": claude_assigner(), "assignedAt": T0 }),
            ),
            hb_target("ai-agent-claude", "Claude Agent", true),
        ),
        case(
            "assigned/a-newer-assignment-beats-an-older-comment",
            "replyHandBack",
            hb_request(
                sam_at_t1.clone(),
                json!({ "assignedBy": claude_assigner(), "assignedAt": T2 }),
            ),
            hb_target("ai-agent-claude", "Claude Agent", true),
        ),
        case(
            "assigned/a-tie-goes-to-the-assignment",
            "replyHandBack",
            hb_request(
                sam_at_t1.clone(),
                json!({ "assignedBy": claude_assigner(), "assignedAt": T1 }),
            ),
            hb_target("ai-agent-claude", "Claude Agent", true),
        ),
        case(
            "assigned/a-newer-comment-beats-an-older-assignment",
            "replyHandBack",
            hb_request(
                sam_at_t1,
                json!({ "assignedBy": claude_assigner(), "assignedAt": T0 }),
            ),
            hb_target("sam", "Sam", false),
        ),
        case(
            "assigned/assigning-it-to-yourself-is-nobody-to-hand-back-to",
            "replyHandBack",
            hb_request(
                json!([hb_comment(Some("me"), None, false, Some(T0), "note")]),
                json!({ "assignedBy": { "id": "me", "name": "Jon" }, "assignedAt": T0 }),
            ),
            ok(Value::Null),
        ),
        case(
            "marker/an-agent-question-signed-with-your-name-goes-back-to-the-agent",
            "replyHandBack",
            hb_request(
                json!([
                    hb_comment(
                        Some("me"),
                        Some("Jon"),
                        false,
                        Some(T0),
                        "**Decision:** Which?\n\n- **1.** This\n\nAGENT-HANDBACK: claude"
                    ),
                    hb_comment(Some("me"), None, false, Some(T1), "1 — This"),
                ]),
                json!({}),
            ),
            hb_target("ai-agent-claude", "Claude Agent", true),
        ),
        case(
            "marker/an-agent-signed-as-itself-keeps-its-own-name",
            "replyHandBack",
            hb_request(
                json!([hb_comment(
                    Some("ai-agent-codex"),
                    Some("Codex"),
                    true,
                    Some(T0),
                    "Which?\n\nAGENT-HANDBACK: codex"
                )]),
                json!({}),
            ),
            hb_target("ai-agent-codex", "Codex", true),
        ),
        case(
            "marker/a-marker-naming-you-is-your-own-comment",
            "replyHandBack",
            hb_request(
                json!([
                    hb_comment(Some("ana"), Some("Ana"), false, Some(T0), "?"),
                    hb_comment(
                        Some("sam"),
                        Some("Sam"),
                        false,
                        Some(T1),
                        "AGENT-HANDBACK: codex"
                    ),
                ]),
                json!({ "assigneeId": "ai-agent-codex", "currentUserId": "ai-agent-codex" }),
            ),
            hb_target("ana", "Ana", false),
        ),
    ]
}

/// The text of `hand-back.json` (ADEV-399).
pub fn hand_back_fixture() -> Result<String, String> {
    render(
        hand_back_cases(),
        "crates/astrid-rules/src/reply_hand_back.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/reply_hand_back.rs — core-first (ADEV-399). Whom the comment composer's Reply, Reassign & Ready button hands a task back to; astrid-ios ReplyHandBack and astrid-web lib/reply-hand-back.ts ask it instead of keeping copies. Clients flatten replies into `comments` and resolve display names themselves.",
        }),
    )
}

/// The cases `comment-attach-menu.json` records (ADEV-755): the entries under the comment bar's
/// paperclip, per surface and platform capability.
fn comment_attach_menu_cases() -> Vec<Case> {
    let request = |surface: &str, camera: bool, photo_library: bool| {
        json!({
            "kind": "commentAttachMenu", "surface": surface,
            "capabilities": { "camera": camera, "photoLibrary": photo_library },
        })
    };
    let entry = |id: &str| json!({ "id": id, "labelKey": format!("comment_attach.{id}") });
    let menu = |ids: &[&str]| ok(Value::Array(ids.iter().map(|id| entry(id)).collect()));
    vec![
        case(
            "ios/task-comment-asks-for-a-decision-then-camera-documents-photos",
            "commentAttachMenu",
            request("taskComment", true, true),
            menu(&["decision", "camera", "documents", "photos"]),
        ),
        case(
            "web/task-comment-asks-for-a-decision-then-attaches-a-file",
            "commentAttachMenu",
            request("taskComment", false, false),
            menu(&["decision", "file"]),
        ),
        case(
            "no-camera/a-device-without-one-drops-the-entry",
            "commentAttachMenu",
            request("taskComment", false, true),
            menu(&["decision", "documents", "photos"]),
        ),
        case(
            "camera-without-a-photo-library/camera-then-the-single-file-entry",
            "commentAttachMenu",
            request("taskComment", true, false),
            menu(&["decision", "camera", "file"]),
        ),
        case(
            "list-chat/has-no-decision-with-a-photo-library",
            "commentAttachMenu",
            request("listChat", true, true),
            menu(&["camera", "documents", "photos"]),
        ),
        case(
            "list-chat/has-no-decision-on-the-web",
            "commentAttachMenu",
            request("listChat", false, false),
            menu(&["file"]),
        ),
        case(
            "capabilities/omitted-means-none",
            "commentAttachMenu",
            json!({ "kind": "commentAttachMenu", "surface": "taskComment" }),
            menu(&["decision", "file"]),
        ),
    ]
}

/// The cases `comment-access.json` records (ADEV-1022): who may edit and delete a comment.
fn comment_access_cases() -> Vec<Case> {
    let request = |user: &str, author: Option<&str>| {
        json!({
            "kind": "commentAccess", "userId": user, "commentAuthorId": author,
            "task": {
                "creatorId": "creator", "assigneeId": "assignee",
                "lists": [{
                    "ownerId": "owner",
                    "listMembers": [
                        { "userId": "boss", "role": "admin" },
                        { "userId": "pal", "role": "member" },
                    ],
                }],
            },
        })
    };
    let answer = |can_edit: bool, can_delete: bool| {
        ok(json!({ "canEdit": can_edit, "canDelete": can_delete }))
    };
    vec![
        case(
            "author/edits-and-deletes",
            "commentAccess",
            request("author", Some("author")),
            answer(true, true),
        ),
        case(
            "task-creator/deletes-but-does-not-edit",
            "commentAccess",
            request("creator", Some("author")),
            answer(false, true),
        ),
        case(
            "task-assignee/deletes-but-does-not-edit",
            "commentAccess",
            request("assignee", Some("author")),
            answer(false, true),
        ),
        case(
            "list-owner/deletes-but-does-not-edit",
            "commentAccess",
            request("owner", Some("author")),
            answer(false, true),
        ),
        case(
            "list-admin/deletes-but-does-not-edit",
            "commentAccess",
            request("boss", Some("author")),
            answer(false, true),
        ),
        case(
            "list-member/neither",
            "commentAccess",
            request("pal", Some("author")),
            answer(false, false),
        ),
        case(
            "stranger/neither",
            "commentAccess",
            request("stranger", Some("author")),
            answer(false, false),
        ),
        case(
            "system-comment/has-no-editor-but-a-manager-deletes-it",
            "commentAccess",
            request("boss", None),
            answer(false, true),
        ),
    ]
}

/// The text of `comment-access.json` (ADEV-1022).
pub fn comment_access_fixture() -> Result<String, String> {
    render(
        comment_access_cases(),
        "crates/astrid-rules/src/comment_permissions.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/comment_permissions.rs — core-first (ADEV-1022). Who may edit (the author alone) and delete (the author, the task's creator and assignee, and anyone who manages a list the task is on) a comment; astrid-web's lib/comment-permissions.ts asks it instead of keeping a copy. docs/CONTRACTS.md, the ADEV-1022 section.",
        }),
    )
}

/// The cases `row-swipe.json` records (ADEV-1100, D80): a task row has no swipe actions (ADEV-1262).
fn row_swipe_cases() -> Vec<Case> {
    let request = |row: Value, surface: Option<&str>| {
        let mut request = json!({ "kind": "rowSwipe", "row": row });
        if let Some(surface) = surface {
            request["surface"] = json!(surface);
        }
        request
    };
    let nothing = || ok(json!({ "leading": [], "trailing": [] }));
    vec![
        case(
            "owner/list-row-has-no-swipe",
            "rowSwipe",
            request(json!({ "id": "mine", "canEdit": true }), Some("list")),
            nothing(),
        ),
        case(
            "surface-absent/offers-nothing",
            "rowSwipe",
            request(json!({ "id": "mine" }), None),
            nothing(),
        ),
        case(
            "completed-row/offers-nothing",
            "rowSwipe",
            request(json!({ "id": "done", "canEdit": true }), Some("list")),
            nothing(),
        ),
        case(
            "viewer-who-cannot-edit/offers-nothing",
            "rowSwipe",
            request(json!({ "id": "theirs", "canEdit": false }), Some("list")),
            nothing(),
        ),
        case(
            "row-not-in-cache/offers-nothing",
            "rowSwipe",
            request(json!({ "id": "gone", "found": false }), Some("list")),
            nothing(),
        ),
        case(
            "board-card/has-no-swipe",
            "rowSwipe",
            request(json!({ "id": "mine", "canEdit": true }), Some("board")),
            nothing(),
        ),
    ]
}

/// The text of `row-swipe.json` (ADEV-1100).
pub fn row_swipe_fixture() -> Result<String, String> {
    render(
        row_swipe_cases(),
        "crates/astrid-rules/src/row_swipe.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/row_swipe.rs — core-first (ADEV-1100, ADEV-1262). A task row has no swipe actions on any platform: a swipe that deleted was confused with the one that opens the sidebar. `leading` and `trailing` are always empty: the row does not move. docs/CONTRACTS.md D80 and the ADEV-1100 section.",
            "thresholds": {
                "minDistance": "gesture.swipe-min-distance",
                "commitDistance": "gesture.swipe-commit-distance",
                "commitPredicted": "gesture.swipe-commit-predicted",
            },
        }),
    )
}

/// The cases `live-updates.json` records (ADEV-1673): when the live-updates connection closes, and
/// what to ask for on return.
fn live_updates_cases() -> Vec<Case> {
    let presence = |on_screen: bool, changed: u64, used: Option<u64>| {
        json!({
            "kind": "liveConnection", "onScreen": on_screen, "changedSecsAgo": changed,
            "usedSecsAgo": used,
        })
    };
    let hidden = |changed: u64, used: Option<u64>| presence(false, changed, used);
    let shown = |changed: u64, used: Option<u64>| presence(true, changed, used);
    let holds = |secs: u64| ok(json!({ "connect": true, "closesInSecs": secs }));
    let closes = || ok(json!({ "connect": false, "closesInSecs": null }));
    // 2027-01-01T12:00:00Z.
    let ping: i64 = 1_798_804_800_000;
    let back_after = |secs: i64| json!({ "kind": "liveResume", "lastPingMs": ping, "nowMs": ping + secs * 1000 });
    let resumes = |read_everything: bool| {
        ok(json!({ "sinceMs": ping - 30_000, "readEverything": read_everything }))
    };
    let rows: Vec<(&'static str, Value, Value)> = vec![
        ("hidden/just-now-holds", hidden(0, None), holds(300)),
        ("hidden/one-second-short-holds", hidden(299, None), holds(1)),
        ("hidden/five-minutes-closes", hidden(300, None), closes()),
        (
            "hidden/use-while-hidden-does-not-count",
            hidden(300, Some(0)),
            closes(),
        ),
        ("on-screen/just-shown-holds", shown(0, None), holds(1800)),
        (
            "on-screen/shown-counts-as-a-use",
            shown(0, Some(7200)),
            holds(1800),
        ),
        (
            "on-screen/five-minutes-untouched-holds",
            shown(300, Some(300)),
            holds(1500),
        ),
        (
            "on-screen/one-second-short-holds",
            shown(7200, Some(1799)),
            holds(1),
        ),
        (
            "on-screen/thirty-minutes-untouched-closes",
            shown(7200, Some(1800)),
            closes(),
        ),
        (
            "on-screen/never-touched-counts-from-when-it-was-shown",
            shown(1800, None),
            closes(),
        ),
        (
            "on-screen/touched-holds-again",
            shown(7200, Some(0)),
            holds(1800),
        ),
        (
            "return/first-connection-asks-for-nothing",
            json!({ "kind": "liveResume", "nowMs": ping }),
            ok(json!({ "sinceMs": null, "readEverything": false })),
        ),
        (
            "return/at-once-asks-from-behind-the-ping",
            back_after(1),
            resumes(false),
        ),
        (
            "return/ten-minutes-is-replayed",
            back_after(600),
            resumes(false),
        ),
        (
            "return/last-moment-the-replay-covers",
            back_after(870),
            resumes(false),
        ),
        (
            "return/just-past-the-replay-reads-everything",
            back_after(871),
            resumes(true),
        ),
        (
            "return/sixteen-minutes-reads-everything",
            back_after(960),
            resumes(true),
        ),
        (
            "return/a-clock-that-went-back-is-not-an-absence",
            back_after(-60),
            resumes(false),
        ),
    ];
    rows.into_iter()
        .map(|(name, request, expect)| {
            let rule = if name.starts_with("return/") {
                "liveResume"
            } else {
                "liveConnection"
            };
            case(name, rule, request, expect)
        })
        .collect()
}

/// The text of `live-updates.json` (ADEV-1673).
pub fn live_updates_fixture() -> Result<String, String> {
    use astrid_rules::live_updates as rule;
    render(
        live_updates_cases(),
        "crates/astrid-rules/src/live_updates.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/live_updates.rs — core-first (ADEV-1673). When a client closes its live-updates connection because nobody is using the app, and what it asks the server for on return. docs/CONTRACTS.md, the ADEV-1673 section.",
            "limits": {
                "hiddenCloseSecs": rule::HIDDEN_CLOSE_SECS,
                "untouchedCloseSecs": rule::UNTOUCHED_CLOSE_SECS,
                "replaySecs": rule::REPLAY_SECS,
                "overlapSecs": rule::OVERLAP_SECS,
            },
        }),
    )
}

/// The cases `list-opening.json` records (ADEV-1240, ADEV-1690): which view a chosen list or
/// project opens in.
fn list_opening_cases() -> Vec<Case> {
    let project = |mut request: Value| {
        request["kind"] = json!("listOpening");
        request["openingFor"] = json!("project");
        request
    };
    let request = |has_board: bool, wide: bool, touch: bool, names_task: bool| {
        json!({
            "kind": "listOpening", "hasBoard": has_board, "wide": wide, "touch": touch,
            "namesTask": names_task,
        })
    };
    let opens = |view: &str| ok(json!({ "view": view }));
    vec![
        case(
            "phone-or-upright-tablet/opens-the-board",
            "listOpening",
            request(true, false, true, false),
            opens("board"),
        ),
        case(
            "tablet-on-its-side/opens-the-board-too",
            "listOpening",
            request(true, true, true, false),
            opens("board"),
        ),
        case(
            "wide-window-with-a-mouse/keeps-the-view-last-used",
            "listOpening",
            request(true, true, false, false),
            opens("keep"),
        ),
        case(
            "narrow-window-with-a-mouse/opens-the-board-as-a-phone-does",
            "listOpening",
            request(true, false, false, false),
            opens("board"),
        ),
        case(
            "no-board/opens-as-rows",
            "listOpening",
            request(false, false, true, false),
            opens("list"),
        ),
        case(
            "no-board-on-a-wide-window/opens-as-rows",
            "listOpening",
            request(false, true, false, false),
            opens("list"),
        ),
        case(
            "link-names-a-task/leaves-the-view-alone",
            "listOpening",
            request(true, false, true, true),
            opens("keep"),
        ),
        case(
            "only-has-board-given/opens-the-board",
            "listOpening",
            json!({ "kind": "listOpening", "hasBoard": true }),
            opens("board"),
        ),
        // A project (ADEV-1690): the answer `projectView` gives, D78.
        case(
            "project/nothing-saved-on-a-phone-opens-as-a-list",
            "listOpening",
            project(json!({ "wide": false, "touch": true })),
            opens("list"),
        ),
        case(
            "project/nothing-saved-on-a-wide-screen-opens-its-board",
            "listOpening",
            project(json!({ "wide": true })),
            opens("board"),
        ),
        case(
            "project/a-saved-board-wins-on-a-phone",
            "listOpening",
            project(json!({ "wide": false, "touch": true, "savedView": "board" })),
            opens("board"),
        ),
        case(
            "project/a-saved-list-wins-on-a-wide-screen",
            "listOpening",
            project(json!({ "wide": true, "savedView": "list" })),
            opens("list"),
        ),
        case(
            "project/a-link-that-names-a-task-leaves-the-view-alone",
            "listOpening",
            project(json!({ "wide": true, "savedView": "list", "namesTask": true })),
            opens("keep"),
        ),
        case(
            "list/a-saved-view-is-a-project-s-and-changes-nothing",
            "listOpening",
            json!({ "kind": "listOpening", "openingFor": "list", "hasBoard": true, "savedView": "list" }),
            opens("board"),
        ),
    ]
}

/// The text of `list-opening.json` (ADEV-1240).
pub fn list_opening_fixture() -> Result<String, String> {
    render(
        list_opening_cases(),
        "crates/astrid-rules/src/list_opening.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/list_opening.rs — core-first (ADEV-1240). On a phone or tablet a list with a board opens on its board each time it is chosen, upright or on its side (iOS TaskListView.swift, .onChange(of: selectedListId)); a wide window with a mouse keeps the view last used (the Mac app's contentMode). A project (openingFor: project, ADEV-1690) opens in the view saved for it, else a board when wide and a list on a phone, as projectView draws it. docs/CONTRACTS.md, the ADEV-1240 section.",
        }),
    )
}

/// The cases `astrid-reply.json` records (ADEV-1292): who answers a chat message as Astrid.
fn astrid_reply_cases() -> Vec<Case> {
    // `None` is My Tasks, as a client that names no list asks it.
    let sent = |content: &str, list: Option<&str>| {
        let mut request = json!({ "kind": "astridReply", "content": content });
        if let Some(list) = list {
            request["listId"] = json!(list);
        }
        request
    };
    let on_device = |mut request: Value, chosen: bool, available: bool| {
        request["onDeviceChosen"] = json!(chosen);
        request["onDeviceAvailable"] = json!(available);
        request
    };
    // The conversation's list, and the message just before this one (ADEV-1557).
    let within = |mut request: Value, list: Value| {
        request["list"] = list;
        request
    };
    let after = |mut request: Value, previous: Value| {
        request["previous"] = previous;
        request
    };
    let member =
        |id: &str, agent: bool| json!({ "userId": id, "user": { "id": id, "isAIAgent": agent } });
    let just_me = || {
        json!({ "ownerId": "me", "privacy": "PRIVATE",
            "listMembers": [member("me", false), member("ai-agent-claude", true)] })
    };
    let shared =
        || json!({ "ownerId": "me", "privacy": "SHARED", "listMembers": [member("ann", false)] });
    let by_astrid = |content: &str| {
        json!({ "content": content,
            "author": { "isAIAgent": true, "aiAgentType": "astrid_agent" } })
    };
    let plank = "I can't restore the old one. Want me to add **Plank** to Health, starting today?";
    let list = Some("list-1");
    let rows = [
        (
            "just-me/every-message-is-hers",
            within(sent("where did Plank go?", list), just_me()),
            ("server", "where did Plank go?"),
        ),
        (
            "just-me/a-list-with-no-members-but-its-owner",
            within(sent("hi", list), json!({ "ownerId": "me" })),
            ("server", "hi"),
        ),
        (
            "just-me/answered-on-this-device-when-the-model-is-ready",
            on_device(within(sent("hi", list), just_me()), true, true),
            ("onDevice", "hi"),
        ),
        (
            "just-me/a-mention-of-another-agent-is-that-agents",
            within(sent("@[Claude](ai-agent-claude) hi", list), just_me()),
            ("nobody", ""),
        ),
        (
            "just-me/naming-myself-is-still-said-to-her",
            within(sent("assign Plank to @[Me](me)", list), just_me()),
            ("server", "assign Plank to"),
        ),
        (
            "just-me/a-second-person-ends-it",
            within(sent("morning all", list), shared()),
            ("nobody", ""),
        ),
        (
            "just-me/a-member-of-unknown-kind-is-a-person",
            within(
                sent("morning all", list),
                json!({ "ownerId": "me", "listMembers": [{ "userId": "x" }] }),
            ),
            ("nobody", ""),
        ),
        (
            "just-me/a-public-list-anyone-may-write-in-is-not-just-me",
            within(
                sent("morning all", list),
                json!({ "ownerId": "me", "privacy": "PUBLIC", "publicListType": "collaborative" }),
            ),
            ("nobody", ""),
        ),
        (
            "just-me/a-list-with-no-known-owner-is-not-just-me",
            within(sent("morning all", list), json!({})),
            ("nobody", ""),
        ),
        (
            "answer/to-her-question-in-a-shared-list-is-hers",
            after(within(sent("Yes", list), shared()), by_astrid(plank)),
            ("server", "Yes"),
        ),
        (
            "answer/to-her-question-when-the-list-is-unknown-is-hers",
            after(sent("Yes", list), by_astrid(plank)),
            ("server", "Yes"),
        ),
        (
            "answer/to-her-question-signed-by-the-computer-that-ran-it",
            after(
                sent("Yes", list),
                json!({ "content": plank, "clientRequestId": "astrid-reply:m1",
                    "author": { "isAIAgent": true, "aiAgentType": "claude" } }),
            ),
            ("server", "Yes"),
        ),
        (
            "answer/a-question-in-the-middle-still-asks",
            after(
                sent("Yes", list),
                by_astrid("Shall I add it? Say yes and I will."),
            ),
            ("server", "Yes"),
        ),
        (
            "answer/a-full-width-question-mark-asks",
            after(sent("はい", list), by_astrid("追加しますか？")),
            ("server", "はい"),
        ),
        (
            "answer/after-a-statement-is-not-one",
            after(sent("thanks", list), by_astrid("Done: Plank is on Health.")),
            ("nobody", ""),
        ),
        (
            "answer/a-link-with-a-query-is-not-a-question",
            after(
                sent("ok", list),
                by_astrid("See https://example.com/?q=plank for more."),
            ),
            ("nobody", ""),
        ),
        (
            "answer/to-a-persons-question-is-not-hers",
            after(
                sent("Yes", list),
                json!({ "content": "Lunch?", "author": { "isAIAgent": false } }),
            ),
            ("nobody", ""),
        ),
        (
            "answer/to-another-agents-question-is-not-hers",
            after(
                sent("Yes", list),
                json!({ "content": "Ship it?",
                    "author": { "isAIAgent": true, "aiAgentType": "claude" } }),
            ),
            ("nobody", ""),
        ),
        (
            "answer/that-mentions-somebody-is-said-to-them",
            after(
                sent("@[Ann](ann) what do you think", list),
                by_astrid(plank),
            ),
            ("nobody", ""),
        ),
        (
            "mention/in-a-list-is-hers",
            sent("@[Astrid](u1) what is due today?", list),
            ("server", "what is due today?"),
        ),
        (
            "mention/lowercase-is-hers",
            sent("@[astrid](u1) hi", list),
            ("server", "hi"),
        ),
        (
            "mention/beside-another-agent-is-hers",
            sent("@[Claude](u2) @[Astrid](u1) hi", list),
            ("server", "hi"),
        ),
        (
            "mention/her-name-without-the-markup-is-not-one",
            sent("ask Astrid about it", list),
            ("nobody", ""),
        ),
        (
            "mention/of-another-agent-in-a-list-is-not-hers",
            sent("@[Claude](u2) hi", list),
            ("nobody", ""),
        ),
        (
            "list/no-mention-asks-nobody-even-with-the-model-ready",
            on_device(sent("morning all", list), true, true),
            ("nobody", ""),
        ),
        (
            "my-tasks/every-message-is-hers",
            sent("what is due today?", None),
            ("server", "what is due today?"),
        ),
        (
            "my-tasks/by-the-id-ios-uses",
            sent("hello", Some("my-tasks")),
            ("server", "hello"),
        ),
        (
            "my-tasks/by-the-core-virtual-list-id",
            sent("hello", Some("virtual:my-tasks")),
            ("server", "hello"),
        ),
        (
            "my-tasks/another-agent-mentioned-is-still-hers",
            sent("@[Claude](u2) hi", Some("my-tasks")),
            ("server", "hi"),
        ),
        (
            "on-device/chosen-and-available-answers-here",
            on_device(sent("@[Astrid](u1) hi", list), true, true),
            ("onDevice", "hi"),
        ),
        (
            "on-device/chosen-but-unavailable-asks-the-server",
            on_device(sent("@[Astrid](u1) hi", None), true, false),
            ("server", "hi"),
        ),
        (
            "on-device/available-but-not-chosen-asks-the-server",
            on_device(sent("@[Astrid](u1) hi", None), false, true),
            ("server", "hi"),
        ),
        (
            "prompt/every-mention-is-taken-out-and-the-rest-trimmed",
            sent("  @[Astrid](u1) ping @[Bob](u2)  ", list),
            ("server", "ping"),
        ),
        (
            "prompt/list-and-task-references-stay",
            sent("@[Astrid](u1) sort #[Home](l1) by ![Paint](t1)", list),
            ("server", "sort #[Home](l1) by ![Paint](t1)"),
        ),
        (
            "prompt/only-a-mention-asks-nobody",
            sent("@[Astrid](u1)", list),
            ("nobody", ""),
        ),
        (
            "prompt/only-a-mention-asks-nobody-with-the-model-ready",
            on_device(sent("@[Astrid](u1) ", None), true, true),
            ("nobody", ""),
        ),
        (
            "prompt/an-empty-message-asks-nobody",
            sent("", None),
            ("nobody", ""),
        ),
    ];
    rows.into_iter()
        .map(|(name, request, (responder, prompt))| {
            case(
                name,
                "astridReply",
                request,
                ok(json!({ "responder": responder, "prompt": prompt })),
            )
        })
        .collect()
}

/// The text of `astrid-reply.json` (ADEV-1292).
pub fn astrid_reply_fixture() -> Result<String, String> {
    render(
        astrid_reply_cases(),
        "crates/astrid-rules/src/astrid_reply.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/astrid_reply.rs — core-first (ADEV-1292, ADEV-1557). A mention of Astrid is hers anywhere, and every message in My Tasks is hers. So is one in a list only one person is in, and one straight after a question of hers, unless it mentions somebody else. The on-device model answers when it is chosen and available, the server otherwise. docs/CONTRACTS.md, the ADEV-1292 section.",
        }),
    )
}

/// The cases `personal-agents.json` records (ADEV-1376): what a personal agent is called, who may
/// give it work, who may add it, and what a picker shows.
fn personal_agents_cases() -> Vec<Case> {
    let person = |id: &str, name: &str| json!({ "id": id, "name": name, "email": format!("{id}@example.com") });
    let jon = person("jon", "Jon Paris");
    let cathy = person("cathy", "Cathy Lee");
    let team = json!([jon, cathy]);
    let with = |mut base: Value, extra: Value| {
        for (key, value) in extra.as_object().expect("an object") {
            base[key] = value.clone();
        }
        base
    };
    let claude = json!({ "id": "jons-claude", "ownerId": "jon", "kind": "claude" });
    let copilot = json!({ "id": "cathys-copilot", "ownerId": "cathy", "kind": "copilot" });
    let named = |agent: Value, people: Value| json!({ "kind": "personalAgentName", "agent": agent, "people": people });
    let called = |key: &str, owner: Option<&str>, agent: Option<&str>| {
        ok(json!({ "key": key, "owner": owner, "agent": agent }))
    };

    // Dana owns the list and Ed administers it; Jon and Cathy are members, Vic a viewer.
    let list = json!({
        "ownerId": "dana", "privacy": "PRIVATE",
        "listMembers": [
            { "userId": "ed", "role": "admin" },
            { "userId": "jon", "role": "member" },
            { "userId": "cathy", "role": "member" },
            { "userId": "vic", "role": "viewer" },
            { "userId": "jons-claude", "role": "member" },
            { "userId": "cathys-copilot", "role": "member" },
        ],
    });
    let shared = with(claude.clone(), json!({ "workFrom": "everyoneOnList" }));
    let give = |actor: Option<&str>, agent: &Value, list: &Value| {
        json!({
            "kind": "mayGiveWork", "actorId": actor, "agent": agent, "list": list, "people": team,
        })
    };
    let add = |actor: Option<&str>, agent: &Value, list: &Value| json!({ "kind": "mayAddAgent", "actorId": actor, "agent": agent, "list": list });
    let yes = || ok(json!({ "allowed": true }));
    let no = |code: &str, key: &str| {
        ok(json!({ "allowed": false, "reason": { "code": code, "key": key } }))
    };
    let only_jon = || {
        ok(json!({
            "allowed": false,
            "reason": { "code": "ownerOnly", "key": "agents.personal.only_owner", "owner": "Jon" },
        }))
    };
    let cannot_edit = || no("cannotEditList", "agents.personal.cannot_edit_list");
    let public =
        |kind: &str| json!({ "ownerId": "dana", "privacy": "PUBLIC", "publicListType": kind });
    // The same people on a list of a project Jon's Claude is in, with no seat of its own (ADEV-1682).
    let in_project = json!({
        "ownerId": "dana", "privacy": "PRIVATE",
        "project": { "ownerId": "pat", "members": [
            { "userId": "jon", "role": "member" },
            { "userId": "jons-claude", "role": "member", "agent": { "ownerId": "jon" } },
        ] },
        "listMembers": [
            { "userId": "cathy", "role": "member" },
            { "userId": "vic", "role": "viewer" },
        ],
    });
    let seated = {
        let mut list = in_project.clone();
        list["listMembers"] = json!([
            { "userId": "cathy", "role": "member" },
            { "userId": "jons-claude", "role": "member" },
        ]);
        list
    };
    let project_open = with(
        claude.clone(),
        json!({ "projectWorkFrom": "everyoneOnList" }),
    );

    let name = "personalAgentName";
    let work = "mayGiveWork";
    let adds = "mayAddAgent";
    let picks = "personalAgentPicker";
    vec![
        // ── What it is called ───────────────────────────────────────────────────────────────
        case(
            "name/the-owners-first-name-and-the-kind",
            name,
            named(claude.clone(), team.clone()),
            called("agents.personal.name", Some("Jon"), Some("Claude")),
        ),
        case(
            "name/the-owner-sent-with-the-agent-is-enough",
            name,
            named(with(copilot.clone(), json!({ "owner": cathy })), json!([])),
            called("agents.personal.name", Some("Cathy"), Some("Copilot")),
        ),
        case(
            "name/the-one-its-owner-chose-with-the-owner-beside-it",
            name,
            named(
                with(claude.clone(), json!({ "name": "  Night   shift " })),
                team.clone(),
            ),
            ok(json!({ "chosen": "Night shift", "owner": "Jon" })),
        ),
        case(
            "name/a-blank-one-is-not-chosen",
            name,
            named(with(claude.clone(), json!({ "name": "  " })), team.clone()),
            called("agents.personal.name", Some("Jon"), Some("Claude")),
        ),
        case(
            "name/two-people-share-a-first-name",
            name,
            named(claude.clone(), json!([jon, person("jon2", "jon Smith")])),
            called("agents.personal.name", Some("Jon Paris"), Some("Claude")),
        ),
        case(
            "name/two-people-share-the-whole-name",
            name,
            named(claude.clone(), json!([jon, person("jon2", "Jon Paris")])),
            called(
                "agents.personal.name",
                Some("jon@example.com"),
                Some("Claude"),
            ),
        ),
        case(
            "name/an-owner-with-no-name-goes-by-email",
            name,
            named(
                claude.clone(),
                json!([{ "id": "jon", "name": "", "email": "jon@example.com" }]),
            ),
            called(
                "agents.personal.name",
                Some("jon@example.com"),
                Some("Claude"),
            ),
        ),
        case(
            "name/an-owner-nothing-is-known-of",
            name,
            named(claude.clone(), json!([])),
            ok(json!({ "key": "agents.personal.name_no_owner", "agent": "Claude" })),
        ),
        case(
            "name/a-custom-agent-has-no-product-name",
            name,
            named(
                with(claude.clone(), json!({ "kind": "custom" })),
                team.clone(),
            ),
            ok(json!({ "key": "agents.personal.name_custom", "owner": "Jon" })),
        ),
        case(
            "name/a-kind-this-build-does-not-know-is-custom",
            name,
            named(
                with(claude.clone(), json!({ "kind": "somethingNew" })),
                json!([]),
            ),
            ok(json!({ "key": "agents.personal.name_custom_no_owner" })),
        ),
        // ── Who may give it work ────────────────────────────────────────────────────────────
        case(
            "work/its-owner",
            work,
            give(Some("jon"), &claude, &list),
            yes(),
        ),
        case(
            "work/only-me-is-the-default/another-member",
            work,
            give(Some("cathy"), &claude, &list),
            only_jon(),
        ),
        case(
            "work/only-me/the-lists-owner-gets-no-exception",
            work,
            give(Some("dana"), &claude, &list),
            only_jon(),
        ),
        case(
            "work/only-me/an-admin-gets-no-exception",
            work,
            give(Some("ed"), &claude, &list),
            only_jon(),
        ),
        case(
            "work/only-me/said-out-loud",
            work,
            give(
                Some("cathy"),
                &with(claude.clone(), json!({ "workFrom": "onlyMe" })),
                &list,
            ),
            only_jon(),
        ),
        case(
            "work/a-setting-this-build-does-not-know-is-only-me",
            work,
            give(
                Some("cathy"),
                &with(claude.clone(), json!({ "workFrom": "somethingNew" })),
                &list,
            ),
            only_jon(),
        ),
        case(
            "work/only-me/an-owner-with-no-name",
            work,
            json!({ "kind": work, "actorId": "cathy", "agent": claude, "list": list }),
            no("ownerOnly", "agents.personal.only_owner_no_name"),
        ),
        case(
            "work/everyone-on-this-list/another-member",
            work,
            give(Some("cathy"), &shared, &list),
            yes(),
        ),
        case(
            "work/everyone-on-this-list/a-viewer-never",
            work,
            give(Some("vic"), &shared, &list),
            cannot_edit(),
        ),
        case(
            "work/everyone-on-this-list/somebody-not-on-it",
            work,
            give(Some("sam"), &shared, &list),
            cannot_edit(),
        ),
        case(
            "work/everyone-on-this-list/a-passer-by-on-a-public-collaborative-list",
            work,
            give(Some("sam"), &shared, &public("collaborative")),
            cannot_edit(),
        ),
        case(
            "work/its-owner-where-they-only-view",
            work,
            give(
                Some("jon"),
                &claude,
                &json!({
                    "ownerId": "dana", "privacy": "PRIVATE",
                    "listMembers": [{ "userId": "jon", "role": "viewer" }],
                }),
            ),
            cannot_edit(),
        ),
        case(
            "work/its-owner-off-the-list",
            work,
            give(Some("jon"), &claude, &public("copy_only")),
            cannot_edit(),
        ),
        case(
            "work/nobody-signed-in",
            work,
            give(None, &shared, &list),
            cannot_edit(),
        ),
        case(
            "work/nobody-is-not-the-owner-of-a-list-with-no-owner",
            work,
            give(None, &json!({ "id": "a", "ownerId": "" }), &json!({})),
            cannot_edit(),
        ),
        // ── In a project (ADEV-1682) ────────────────────────────────────────────────────────
        case(
            "project/its-owner",
            work,
            give(Some("jon"), &claude, &in_project),
            yes(),
        ),
        case(
            "project/only-me-is-the-default",
            work,
            give(Some("cathy"), &claude, &in_project),
            only_jon(),
        ),
        case(
            "project/only-me/the-projects-owner-gets-no-exception",
            work,
            give(Some("pat"), &claude, &in_project),
            only_jon(),
        ),
        case(
            "project/everyone/somebody-on-this-list-only",
            work,
            give(Some("cathy"), &project_open, &in_project),
            yes(),
        ),
        case(
            "project/everyone/a-viewer-never",
            work,
            give(Some("vic"), &project_open, &in_project),
            cannot_edit(),
        ),
        case(
            "project/a-choice-for-a-list-it-has-no-seat-on-does-not-count",
            work,
            give(Some("cathy"), &shared, &in_project),
            only_jon(),
        ),
        case(
            "project/its-own-seats-only-me-wins-there",
            work,
            give(
                Some("cathy"),
                &with(project_open.clone(), json!({ "workFrom": "onlyMe" })),
                &seated,
            ),
            only_jon(),
        ),
        case(
            "project/its-own-seat-with-nothing-chosen-is-only-me",
            work,
            give(Some("cathy"), &project_open, &seated),
            only_jon(),
        ),
        case(
            "project/its-own-seats-everyone-wins-there",
            work,
            give(Some("cathy"), &shared, &seated),
            yes(),
        ),
        case(
            "project/a-projects-choice-says-nothing-where-the-agent-is-not-in-it",
            work,
            give(Some("cathy"), &project_open, &list),
            only_jon(),
        ),
        // ── Who may add it ──────────────────────────────────────────────────────────────────
        case(
            "add/their-own-as-an-ordinary-member",
            adds,
            add(Some("jon"), &claude, &list),
            yes(),
        ),
        case(
            "add/somebody-elses-even-as-the-lists-owner",
            adds,
            add(Some("dana"), &claude, &list),
            no("notYourAgent", "agents.personal.not_your_agent"),
        ),
        case(
            "add/somebody-elses-open-to-everyone-is-still-not-theirs",
            adds,
            add(Some("cathy"), &shared, &list),
            no("notYourAgent", "agents.personal.not_your_agent"),
        ),
        case(
            "add/their-own-as-a-viewer",
            adds,
            add(
                Some("vic"),
                &json!({ "id": "vics", "ownerId": "vic", "kind": "codex" }),
                &list,
            ),
            cannot_edit(),
        ),
        // ── What the picker shows ───────────────────────────────────────────────────────────
        case(
            "picker/mine-first-and-why-the-other-cannot-be-picked",
            picks,
            json!({
                "kind": picks, "actorId": "jon", "list": list, "people": team,
                "agents": [
                    copilot, claude,
                    { "id": "not-on-the-list", "ownerId": "jon", "kind": "codex" },
                ],
            }),
            ok(json!([
                {
                    "id": "jons-claude", "kind": "claude", "isMine": true, "canPick": true,
                    "name": { "key": "agents.personal.name", "owner": "Jon", "agent": "Claude" },
                },
                {
                    "id": "cathys-copilot", "kind": "copilot", "isMine": false, "canPick": false,
                    "name": { "key": "agents.personal.name", "owner": "Cathy", "agent": "Copilot" },
                    "reason": { "code": "ownerOnly", "key": "agents.personal.only_owner", "owner": "Cathy" },
                },
            ])),
        ),
        case(
            "picker/open-to-everyone-but-not-connected",
            picks,
            json!({
                "kind": picks, "actorId": "cathy", "list": list, "people": team,
                "agents": [with(shared.clone(), json!({ "isConnected": false })), copilot],
            }),
            ok(json!([
                { "id": "cathys-copilot", "isMine": true, "canPick": true },
                {
                    "id": "jons-claude", "isMine": false, "canPick": false,
                    "reason": { "code": "notConnected", "key": "agents.status.not_connected" },
                },
            ])),
        ),
        case(
            "picker/two-owners-with-one-first-name-are-told-apart",
            picks,
            json!({
                "kind": picks, "actorId": "dana", "list": list,
                "agents": [
                    with(claude.clone(), json!({ "owner": jon })),
                    { "id": "cathys-copilot", "ownerId": "jon2", "kind": "claude", "owner": { "name": "Jon Smith" } },
                ],
            }),
            ok(json!([
                { "id": "jons-claude", "name": { "owner": "Jon Paris" }, "reason": { "owner": "Jon Paris" } },
                { "id": "cathys-copilot", "name": { "owner": "Jon Smith" }, "reason": { "owner": "Jon Smith" } },
            ])),
        ),
        case(
            "picker/one-that-is-here-through-the-project",
            picks,
            json!({
                "kind": picks, "actorId": "cathy", "list": in_project, "people": team,
                "agents": [project_open, copilot],
            }),
            ok(json!([{ "id": "jons-claude", "isMine": false, "canPick": true }])),
        ),
        // ── The owner's setting ─────────────────────────────────────────────────────────────
        case(
            "setting/for-a-project",
            "personalAgentWorkFrom",
            json!({ "kind": "personalAgentWorkFrom", "scope": "project" }),
            ok(json!({
                "titleKey": "agents.personal.work_from.title",
                "choices": [
                    { "value": "onlyMe", "titleKey": "agents.personal.work_from.only_me", "isSelected": true },
                    { "value": "everyoneOnList", "titleKey": "agents.personal.work_from.everyone_in_project", "isSelected": false },
                ],
            })),
        ),
        case(
            "setting/only-me-unless-chosen",
            "personalAgentWorkFrom",
            json!({ "kind": "personalAgentWorkFrom" }),
            ok(json!({
                "titleKey": "agents.personal.work_from.title",
                "choices": [
                    { "value": "onlyMe", "titleKey": "agents.personal.work_from.only_me", "isSelected": true },
                    { "value": "everyoneOnList", "titleKey": "agents.personal.work_from.everyone_on_list", "isSelected": false },
                ],
            })),
        ),
        case(
            "setting/everyone-chosen",
            "personalAgentWorkFrom",
            json!({ "kind": "personalAgentWorkFrom", "chosen": "everyoneOnList" }),
            ok(json!({ "choices": [{ "isSelected": false }, { "isSelected": true }] })),
        ),
    ]
}

/// The text of `personal-agents.json` (ADEV-1376).
pub fn personal_agents_fixture() -> Result<String, String> {
    render(
        personal_agents_cases(),
        "crates/astrid-rules/src/personal_agents.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/personal_agents.rs — core-first (ADEV-1376). A personal agent belongs to one person. Its owner may give it work where they can edit tasks; anyone else who can edit may only when the owner chose everyone on this list, and a list's owner and admins get no exception. In a project that choice is made once for all its lists, and a seat of the agent's own on a list keeps its own choice there (ADEV-1682). docs/CONTRACTS.md, the ADEV-1376 section.",
        }),
    )
}

/// The cases `composer.json` records (ADEV-943): what the add-task input shows and does on each
/// surface — the gate, the prompt, the sheet's rows and what follows a create.
fn composer_cases() -> Vec<Case> {
    let mine = |id: &str, name: &str| json!({ "id": id, "name": name, "ownerId": "me", "color": "#ef4444" });
    let viewer = json!({ "userId": "me" });
    let prompt = |key: &str, name: Value| json!({ "key": key, "listName": name });
    let pick = |id: &str, name: &str| json!({ "id": id, "name": name, "color": "#ef4444" });
    let defaults =
        |list_id: Value, follows: bool| json!({ "listId": list_id, "followsPickedList": follows });
    let sheet = |rows: &[&str]| {
        rows.iter()
            .map(|id| json!({ "id": id }))
            .collect::<Vec<_>>()
    };
    let answer = |can_add: bool,
                  copy_only: bool,
                  placement: &str,
                  layout: &str,
                  placeholder: Value,
                  defaults: Value,
                  rows: Vec<Value>,
                  after: &str| {
        ok(json!({
            "canAdd": can_add, "copyOnly": copy_only, "placement": placement, "layout": layout,
            "placeholder": placeholder, "defaults": defaults, "rows": rows, "afterCreate": after,
        }))
    };
    let public_list =
        json!({ "id": "p", "name": "Recipes", "ownerId": "someone-else", "privacy": "PUBLIC" });
    // Lists in a project somebody else owns, where `me` has no seat unless the case gives one.
    let theirs = |id: &str, name: &str| json!({ "id": id, "name": name, "ownerId": "someone-else", "color": "#ef4444", "projectId": "p1" });
    let project_with = |member: &str| {
        json!([{ "id": "p1", "name": "Launch", "ownerId": "someone-else",
                 "members": [{ "userId": member, "role": "member" }] }])
    };
    let mut their_public = theirs("a", "Work");
    their_public["privacy"] = json!("PUBLIC");
    their_public["publicListType"] = json!("copy_only");
    let mut read_only = theirs("a", "Work");
    read_only["listMembers"] = json!([{ "userId": "me", "role": "viewer" }]);
    let both = vec![pick("a", "Work"), pick("b", "Home")];
    let with_list_row = |choices: Vec<Value>, rest: &[&str]| {
        let mut rows = vec![json!({ "id": "list", "choices": choices })];
        rows.extend(sheet(rest));
        rows
    };
    vec![
        case(
            "list/the-owner-adds-and-the-new-task-opens",
            "composer",
            json!({ "kind": "composer", "surface": "list", "list": mine("a", "Work"),
                    "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("a"), false),
                sheet(&["who", "priority", "due"]),
                "openTask",
            ),
        ),
        case(
            "list/wide-names-the-list-in-the-prompt",
            "composer",
            json!({ "kind": "composer", "surface": "list", "list": mine("a", "Work"),
                    "viewer": viewer, "widthClass": "wide" }),
            answer(
                true,
                false,
                "inline",
                "threeColumn",
                prompt("tasks.addTaskToList", json!("Work")),
                defaults(json!("a"), false),
                sheet(&["who", "priority", "due"]),
                "openTask",
            ),
        ),
        case(
            "list/compact-is-fixed-to-the-bottom",
            "composer",
            json!({ "kind": "composer", "surface": "list", "list": mine("a", "Work"),
                    "viewer": viewer, "widthClass": "compact" }),
            answer(
                true,
                false,
                "fixedBottom",
                "oneColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("a"), false),
                sheet(&["who", "priority", "due"]),
                "openTask",
            ),
        ),
        case(
            "list/my-tasks-needs-only-a-signed-in-viewer",
            "composer",
            json!({ "kind": "composer", "surface": "list", "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(Value::Null, false),
                sheet(&["who", "priority", "due"]),
                "openTask",
            ),
        ),
        case(
            "list/a-read-only-public-list-is-copy-only",
            "composer",
            json!({ "kind": "composer", "surface": "list", "list": public_list,
                    "viewer": viewer, "widthClass": "regular" }),
            answer(
                false,
                true,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("p"), false),
                vec![],
                "openTask",
            ),
        ),
        case(
            "list/nobody-signed-in-can-neither-add-nor-copy",
            "composer",
            json!({ "kind": "composer", "surface": "list", "list": mine("a", "Work"), "widthClass": "regular" }),
            answer(
                false,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("a"), false),
                vec![],
                "openTask",
            ),
        ),
        // ADEV-1514: a project's people add to its lists with no seat there.
        case(
            "list/a-project-member-with-no-seat-may-add",
            "composer",
            json!({ "kind": "composer", "surface": "list", "list": theirs("a", "Work"),
                    "projects": project_with("me"), "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("a"), false),
                sheet(&["who", "priority", "due"]),
                "openTask",
            ),
        ),
        case(
            "list/a-project-member-adds-to-its-public-list-rather-than-copying",
            "composer",
            json!({ "kind": "composer", "surface": "list", "list": their_public,
                    "projects": project_with("me"), "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("a"), false),
                sheet(&["who", "priority", "due"]),
                "openTask",
            ),
        ),
        case(
            "list/a-read-only-seat-with-no-project-role-may-not-add",
            "composer",
            json!({ "kind": "composer", "surface": "list", "list": read_only,
                    "projects": project_with("them"), "viewer": viewer, "widthClass": "regular" }),
            answer(
                false,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("a"), false),
                vec![],
                "openTask",
            ),
        ),
        case(
            "project/a-project-member-with-no-seat-is-offered-its-lists",
            "composer",
            json!({ "kind": "composer", "surface": "project",
                    "lists": [theirs("a", "Work"), theirs("b", "Home")],
                    "projects": project_with("me"), "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(Value::Null, true),
                with_list_row(both.clone(), &["who", "priority", "due"]),
                "stay",
            ),
        ),
        case(
            "boardColumn/is-inline-carries-its-status-and-stays",
            "composer",
            json!({ "kind": "composer", "surface": "boardColumn", "list": mine("a", "Work"),
                    "statusRole": "doing", "viewer": viewer, "widthClass": "compact" }),
            ok(json!({
                "canAdd": true, "copyOnly": false, "placement": "inline", "layout": "oneColumn",
                "placeholder": prompt("tasks.addTaskPlaceholder", Value::Null),
                "defaults": { "listId": "a", "statusRole": "doing", "followsPickedList": false },
                "rows": sheet(&["who", "priority", "due"]), "afterCreate": "stay",
            })),
        ),
        case(
            "project/several-lists-offer-the-list-row-and-stay",
            "composer",
            json!({ "kind": "composer", "surface": "project", "lists": [mine("a", "Work"), mine("b", "Home")],
                    "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(Value::Null, true),
                with_list_row(both.clone(), &["who", "priority", "due"]),
                "stay",
            ),
        ),
        case(
            "project/one-list-has-nothing-to-choose",
            "composer",
            json!({ "kind": "composer", "surface": "project", "lists": [mine("a", "Work")],
                    "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("a"), false),
                sheet(&["who", "priority", "due"]),
                "stay",
            ),
        ),
        case(
            "project/lists-the-viewer-cannot-add-to-are-not-offered",
            "composer",
            json!({ "kind": "composer", "surface": "project",
                    "lists": [mine("a", "Work"), public_list],
                    "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "columnFooter",
                "twoColumn",
                prompt("tasks.addTaskPlaceholder", Value::Null),
                defaults(json!("a"), false),
                sheet(&["who", "priority", "due"]),
                "stay",
            ),
        ),
        case(
            "projectBoardColumn/offers-the-list-row-inside-the-column",
            "composer",
            json!({ "kind": "composer", "surface": "projectBoardColumn", "statusRole": "todo",
                    "lists": [mine("a", "Work"), mine("b", "Home")], "viewer": viewer, "widthClass": "wide" }),
            ok(json!({
                "canAdd": true, "copyOnly": false, "placement": "inline", "layout": "threeColumn",
                "placeholder": prompt("tasks.addTaskToCurrentList", Value::Null),
                "defaults": { "listId": null, "statusRole": "todo", "followsPickedList": true },
                "rows": with_list_row(both.clone(), &["who", "priority", "due"]),
                "afterCreate": "stay",
            })),
        ),
        case(
            "share/chooses-a-list-and-has-no-who-row",
            "composer",
            json!({ "kind": "composer", "surface": "share", "lists": [mine("a", "Work")],
                    "viewer": viewer, "widthClass": "compact" }),
            answer(
                true,
                false,
                "inline",
                "oneColumn",
                prompt("tasks.addNewTask", Value::Null),
                defaults(json!("a"), true),
                with_list_row(vec![pick("a", "Work")], &["priority", "due"]),
                "stay",
            ),
        ),
        case(
            "globalEntry/offers-the-list-row-and-opens-the-task",
            "composer",
            json!({ "kind": "composer", "surface": "globalEntry", "lists": [mine("a", "Work"), mine("b", "Home")],
                    "viewer": viewer, "widthClass": "regular" }),
            answer(
                true,
                false,
                "inline",
                "twoColumn",
                prompt("tasks.addTaskShort", Value::Null),
                defaults(Value::Null, true),
                with_list_row(both, &["who", "priority", "due"]),
                "openTask",
            ),
        ),
    ]
}

/// The text of `composer.json` (ADEV-943).
pub fn composer_fixture() -> Result<String, String> {
    render(
        composer_cases(),
        "crates/astrid-rules/src/composer.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/composer.rs — core-first (ADEV-943). What the add-task input shows and does on one surface: the gate (canAdd / copyOnly), placement, layout, placeholder, defaults, the options sheet's rows in order, and what follows a create. Surfaces: list, boardColumn, project, projectBoardColumn, share, globalEntry. docs/CONTRACTS.md, the ADEV-943 section.",
        }),
    )
}

/// The text of `comment-attach-menu.json` (ADEV-755).
pub fn comment_attach_menu_fixture() -> Result<String, String> {
    render(
        comment_attach_menu_cases(),
        "crates/astrid-rules/src/comment_attach_menu.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/comment_attach_menu.rs — core-first (ADEV-755). The entries under the comment bar's paperclip and their order; astrid-ios and astrid-web render the menu from it. Ids: decision, camera, documents, photos, file. docs/CONTRACTS.md, the ADEV-755 section.",
        }),
    )
}

/// The cases `empty-state.json` records (ADEV-945): what an empty list or project says, and
/// whether the add-task prompt stays.
fn empty_state_cases() -> Vec<Case> {
    let answer = |key: &str, prompt: bool| {
        ok(json!({ "messageKey": key, "art": "astrid", "showAddPrompt": prompt }))
    };
    vec![
        case(
            "personal/a-list-of-one-says-capture-your-thoughts",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "memberCount": 1 }),
            answer("empty.personal", true),
        ),
        case(
            "shared/more-than-one-member-says-collaborate",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "memberCount": 3 }),
            answer("empty.shared", true),
        ),
        case(
            "public/a-public-list-says-so-whoever-is-on-it",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "public": true, "memberCount": 3 }),
            answer("empty.public", true),
        ),
        case(
            "public/a-public-list-the-viewer-cannot-add-to-has-no-prompt",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "public": true, "memberCount": 1, "canAdd": false }),
            answer("empty.read_only", false),
        ),
        case(
            "featured/browsing-a-list-to-copy-it-has-no-prompt",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "public": true, "featured": true, "memberCount": 1 }),
            answer("empty.featured", false),
        ),
        case(
            "system/today",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "system": "today" }),
            answer("empty.today", true),
        ),
        case(
            "system/my-tasks",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "system": "myTasks" }),
            answer("empty.my_tasks", true),
        ),
        case(
            "system/assigned",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "system": "assigned" }),
            answer("empty.assigned", true),
        ),
        case(
            "system/not-in-a-list",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "system": "notInList" }),
            answer("empty.not_in_list", true),
        ),
        case(
            "default/an-unknown-list-names-itself",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "listName": "Groceries" }),
            ok(
                json!({ "messageKey": "empty.default", "listName": "Groceries", "art": "astrid", "showAddPrompt": true }),
            ),
        ),
        case(
            "default/an-unknown-list-with-no-name-says-the-short-line",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list" }),
            answer("empty.default_no_name", true),
        ),
        case(
            "project/with-lists-and-no-tasks-says-so",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "project", "listCount": 2 }),
            answer("empty.project", true),
        ),
        case(
            "project/one-list-says-the-same",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "project", "listCount": 1 }),
            answer("empty.project", true),
        ),
        case(
            "project/with-no-lists-asks-for-the-first-and-has-nowhere-to-add",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "project", "listCount": 0 }),
            answer("empty.no_lists", false),
        ),
        // ── A filter or a search hides every task (ADEV-1518) ───────────────────────────────
        case(
            "filtered/my-tasks-is-not-all-caught-up",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "system": "myTasks", "filtered": true }),
            answer("empty.filtered", true),
        ),
        case(
            "filtered/a-list-does-not-ask-for-its-first-task",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "memberCount": 3, "filtered": true }),
            answer("empty.filtered", true),
        ),
        case(
            "filtered/a-list-of-no-known-kind-does-not-say-its-name",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "listName": "Groceries", "filtered": true }),
            answer("empty.filtered", true),
        ),
        case(
            "filtered/a-search-that-finds-nothing-is-no-list-at-all",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "canAdd": false, "filtered": true }),
            answer("empty.filtered", false),
        ),
        case(
            "filtered/a-featured-list-is-not-empty-and-still-has-no-prompt",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "public": true, "featured": true, "memberCount": 1, "filtered": true }),
            answer("empty.filtered", false),
        ),
        case(
            "filtered/a-project-says-the-same",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "project", "listCount": 2, "filtered": true }),
            answer("empty.filtered", true),
        ),
        case(
            "filtered/false-is-an-empty-list-like-any-other",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "system": "myTasks", "filtered": false }),
            answer("empty.my_tasks", true),
        ),
        // ── The viewer may not add here (ADEV-1533) ─────────────────────────────────────────
        case(
            "read-only/a-shared-list-does-not-ask-for-a-task",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "memberCount": 3, "canAdd": false }),
            answer("empty.read_only", false),
        ),
        case(
            "read-only/a-member-who-may-add-is-still-asked",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "memberCount": 3, "canAdd": true }),
            answer("empty.shared", true),
        ),
        case(
            "read-only/a-list-of-no-known-kind-does-not-say-its-name",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "listName": "Groceries", "canAdd": false }),
            answer("empty.read_only", false),
        ),
        case(
            "read-only/a-system-list-that-asks-for-a-task-stops-asking",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "system": "today", "canAdd": false }),
            answer("empty.read_only", false),
        ),
        case(
            "read-only/my-tasks-asks-for-nothing-and-keeps-its-line",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "system": "myTasks", "canAdd": false }),
            answer("empty.my_tasks", false),
        ),
        case(
            "read-only/a-featured-list-still-offers-the-copy",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "list", "public": true, "featured": true, "memberCount": 1, "canAdd": false }),
            answer("empty.featured", false),
        ),
        case(
            "read-only/a-project-does-not-ask-for-a-task",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "project", "listCount": 2, "canAdd": false }),
            answer("empty.read_only", false),
        ),
        case(
            "read-only/a-project-with-no-lists-still-asks-for-the-first",
            "emptyState",
            json!({ "kind": "emptyState", "surface": "project", "listCount": 0, "canAdd": false }),
            answer("empty.no_lists", false),
        ),
    ]
}

/// The text of `empty-state.json` (ADEV-945).
pub fn empty_state_fixture() -> Result<String, String> {
    render(
        empty_state_cases(),
        "crates/astrid-rules/src/empty_state.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/empty_state.rs — core-first (ADEV-945). What an empty list or project says and whether the add-task prompt stays, per surface; web's emptyState.* and iOS's EmptyStateMessage.decide were the two decisions. docs/CONTRACTS.md, the ADEV-945 section.",
        }),
    )
}

/// The cases `filtered-line.json` records (ADEV-1706): which filters a header's line names on each
/// surface, and what its Clear does.
fn filtered_line_cases() -> Vec<Case> {
    let of = |id: &str, fields: Value| {
        let mut list = json!({ "id": id, "name": "Work" });
        for (key, value) in fields.as_object().expect("fields are an object") {
            list[key] = value.clone();
        }
        list
    };
    let list = |fields: Value| of("l1", fields);
    let project = |fields: Value| of("project-view", fields);
    let my_tasks = |fields: Value| {
        let mut list = of("virtual:my-tasks", fields);
        list["isVirtual"] = json!(true);
        list
    };
    let saved_filter = || {
        list(json!({
            "isVirtual": true, "virtualListType": "custom",
            "filterPriority": "3", "filterDueDate": "overdue",
        }))
    };
    let ask =
        |list: Value, view: &str| json!({ "kind": "filteredLine", "list": list, "view": view });
    let with_live = |list: Value, live: Value| json!({ "kind": "filteredLine", "list": list, "live": live, "view": "list" });

    let priority = || json!({ "field": "filterPriority", "titleKey": "filtered.priority.high" });
    let mine = || json!({ "field": "filterAssignee", "titleKey": "filtered.assignee.me" });
    let today = || json!({ "field": "filterDueDate", "titleKey": "filtered.due.today" });
    let by_me = || json!({ "field": "filterAssignedBy", "titleKey": "filtered.assigned_by.me" });
    let clear = |action: Value| {
        json!({
            "titleKey": "filtered.clear",
            "sentenceKey": "filtered.clear_sentence",
            "action": action,
        })
    };
    let back = || clear(json!({ "kind": "returnToDefaultView" }));
    let changes = |changes: Value| clear(json!({ "kind": "changes", "changes": changes }));
    let line = |filters: Vec<Value>, clear: Option<Value>| {
        let (text, sentence) = match filters.len() {
            1 => (None, "filtered.sentence.one"),
            2 => (Some("filtered.two"), "filtered.sentence.two"),
            _ => (Some("filtered.more"), "filtered.sentence.more"),
        };
        // Hide remembers every filter that is on, with its value (ADEV-1751).
        let remember: Vec<&str> = filters
            .iter()
            .map(|name| match name["titleKey"].as_str() {
                Some("filtered.priority.highest") => "filterPriority=3",
                Some("filtered.priority.high") => "filterPriority=2",
                Some("filtered.assignee.me") => "filterAssignee=current_user",
                Some("filtered.due.today") => "filterDueDate=today",
                Some("filtered.assigned_by.me") => "filterAssignedBy=current_user",
                Some("tasks.incomplete") => "filterCompletion=incomplete",
                Some("filter.states.shown") => "filterHiddenStatuses=waiting",
                other => panic!("what does Hide remember for {other:?}?"),
            })
            .collect();
        let mut line = json!({
            "labelKey": "filtered.label",
            "filters": filters,
            "sentenceKey": sentence,
            "hide": {
                "titleKey": "filtered.hide",
                "sentenceKey": "filtered.hide_sentence",
                "remember": remember,
            },
        });
        if let Some(text) = text {
            line["textKey"] = json!(text);
        }
        if filters.len() > 2 {
            line["moreCount"] = json!(filters.len() - 1);
        }
        if let Some(clear) = clear {
            line["clear"] = clear;
        }
        ok(line)
    };
    let none = || ok(Value::Null);
    let rule = "filteredLine";

    const HIGH: &str = "filterPriority=2";
    const MINE: &str = "filterAssignee=current_user";
    let hidden_rule = "filteredLineHidden";
    let hidden = |list: Value, remembered: &[&str]| json!({ "kind": "filteredLineHidden", "list": list, "hidden": remembered });
    let still =
        |hidden: bool, remember: &[&str]| ok(json!({ "hidden": hidden, "remember": remember }));

    let one = json!({ "filterPriority": "2" });
    let two = json!({ "filterPriority": "2", "filterAssignee": "current_user" });
    let four = json!({
        "filterPriority": "2", "filterAssignee": "current_user",
        "filterDueDate": "today", "filterAssignedBy": "current_user",
    });
    let one_off = || json!({ "filterPriority": "all" });
    let two_off = || json!({ "filterPriority": "all", "filterAssignee": "all" });
    let four_off = || {
        json!({
            "filterPriority": "all", "filterAssignee": "all",
            "filterDueDate": "all", "filterAssignedBy": "all",
        })
    };
    let two_named = || vec![mine(), priority()];
    let four_named = || vec![mine(), today(), priority(), by_me()];
    let following = |follows: bool, sort: Option<&str>| {
        let mut fields = two.clone();
        fields["followsDefaultView"] = json!(follows);
        if let Some(sort) = sort {
            fields["sortBy"] = json!(sort);
        }
        list(fields)
    };
    // A person's own view of a list whose default the server sent; `null` is a list with none.
    let with_default = |sort: Option<&str>, default: Value| {
        let mut list = following(false, sort);
        list["listDefaultView"] = default;
        list
    };

    vec![
        // A list.
        case(
            "list/no-filters-no-line",
            rule,
            ask(list(json!({})), "list"),
            none(),
        ),
        case(
            "list/a-sort-alone-is-not-a-filter",
            rule,
            ask(
                list(json!({ "sortBy": "priority", "followsDefaultView": false })),
                "list",
            ),
            none(),
        ),
        case(
            "list/one-filter-is-named",
            rule,
            ask(list(one.clone()), "list"),
            line(vec![priority()], Some(changes(one_off()))),
        ),
        case(
            "list/two-filters-are-named-in-the-sheets-order",
            rule,
            ask(list(two.clone()), "list"),
            line(two_named(), Some(changes(two_off()))),
        ),
        case(
            "list/four-filters-are-the-first-and-a-count",
            rule,
            ask(list(four.clone()), "list"),
            line(four_named(), Some(changes(four_off()))),
        ),
        case(
            "list/the-completion-filter-counts",
            rule,
            ask(list(json!({ "filterCompletion": "incomplete" })), "list"),
            line(
                vec![json!({ "field": "filterCompletion", "titleKey": "tasks.incomplete"})],
                Some(changes(json!({ "filterCompletion": "default" }))),
            ),
        ),
        case(
            "list/filters-on-screen-and-not-saved-are-the-ones-named",
            rule,
            with_live(list(json!({})), list(one.clone())),
            line(vec![priority()], Some(changes(one_off()))),
        ),
        // The same list on a board.
        case(
            "list-board/no-filters-no-line",
            rule,
            ask(list(json!({})), "board"),
            none(),
        ),
        case(
            "list-board/a-board-ignores-completion-so-the-line-does",
            rule,
            ask(list(json!({ "filterCompletion": "incomplete" })), "board"),
            none(),
        ),
        case(
            "list-board/one-filter-beside-a-completion-filter-left-alone",
            rule,
            ask(
                list(json!({ "filterCompletion": "incomplete", "filterPriority": "2" })),
                "board",
            ),
            {
                // Hide is for the list view too, where the completion filter is on.
                let mut line = line(vec![priority()], Some(changes(one_off())));
                line["value"]["hide"]["remember"] =
                    json!(["filterCompletion=incomplete", "filterPriority=2"]);
                line
            },
        ),
        case(
            "list-board/two-filters",
            rule,
            ask(list(two.clone()), "board"),
            line(two_named(), Some(changes(two_off()))),
        ),
        case(
            "list-board/four-filters",
            rule,
            ask(list(four.clone()), "board"),
            line(four_named(), Some(changes(four_off()))),
        ),
        // A list's default view.
        case(
            "default-view/following-one-that-hides-tasks-has-no-clear",
            rule,
            ask(following(true, None), "list"),
            line(two_named(), None),
        ),
        case(
            "default-view/following-one-on-a-board-has-no-clear",
            rule,
            ask(following(true, None), "board"),
            line(two_named(), None),
        ),
        case(
            "default-view/changed-from-it-with-no-sort-returns-to-it",
            rule,
            ask(following(false, None), "list"),
            line(two_named(), Some(back())),
        ),
        case(
            "default-view/the-automatic-sort-is-no-sort-to-keep",
            rule,
            ask(following(false, Some("auto")), "board"),
            line(two_named(), Some(back())),
        ),
        case(
            "default-view/changed-from-it-with-a-sort-keeps-the-sort",
            rule,
            ask(following(false, Some("when")), "list"),
            line(two_named(), Some(changes(two_off()))),
        ),
        // The same, where the server says what the default is (ADEV-1713).
        case(
            "default-view/known-a-chosen-sort-stays-and-its-filters-come-back",
            rule,
            ask(
                with_default(
                    Some("when"),
                    json!({ "sortBy": "priority", "filterPriority": "3" }),
                ),
                "list",
            ),
            line(
                two_named(),
                Some(changes(
                    json!({ "filterPriority": "3", "filterAssignee": "all" }),
                )),
            ),
        ),
        case(
            "default-view/known-no-sort-returns-to-it",
            rule,
            ask(with_default(None, json!({ "filterPriority": "3" })), "list"),
            line(two_named(), Some(back())),
        ),
        case(
            "default-view/known-the-defaults-own-sort-is-no-sort-to-keep",
            rule,
            ask(
                with_default(
                    Some("when"),
                    json!({ "sortBy": "when", "filterPriority": "3" }),
                ),
                "list",
            ),
            line(two_named(), Some(back())),
        ),
        case(
            "default-view/known-and-already-showing-its-filters-has-no-clear",
            rule,
            ask(with_default(Some("when"), two.clone()), "list"),
            line(two_named(), None),
        ),
        case(
            "default-view/none-on-the-list-and-a-chosen-sort-turns-filters-off",
            rule,
            ask(with_default(Some("when"), Value::Null), "list"),
            line(two_named(), Some(changes(two_off()))),
        ),
        case(
            "default-view/none-on-the-list-and-no-sort-returns-to-it",
            rule,
            ask(with_default(None, Value::Null), "list"),
            line(two_named(), Some(back())),
        ),
        case(
            "default-view/an-unsaved-change-goes-back-to-the-default",
            rule,
            with_live(
                following(true, None),
                list(json!({ "filterPriority": "2", "filterDueDate": "today" })),
            ),
            line(
                vec![today(), priority()],
                Some(changes(
                    json!({ "filterAssignee": "current_user", "filterDueDate": "all" }),
                )),
            ),
        ),
        // A project, whose saved view is asked about as a list.
        case(
            "project/no-filters-no-line",
            rule,
            ask(project(json!({})), "list"),
            none(),
        ),
        case(
            "project/one-filter",
            rule,
            ask(project(one.clone()), "list"),
            line(vec![priority()], Some(changes(one_off()))),
        ),
        case(
            "project/two-filters-keep-the-sort",
            rule,
            ask(
                project(
                    json!({ "filterPriority": "2", "filterAssignee": "current_user", "sortBy": "when" }),
                ),
                "list",
            ),
            line(two_named(), Some(changes(two_off()))),
        ),
        case(
            "project/four-filters",
            rule,
            ask(project(four.clone()), "list"),
            line(four_named(), Some(changes(four_off()))),
        ),
        case(
            "project-board/completion-alone-no-line",
            rule,
            ask(project(json!({ "filterCompletion": "all" })), "board"),
            none(),
        ),
        case(
            "project-board/hidden-states-say-how-many-are-shown",
            rule,
            ask(
                project(json!({ "filterHiddenStatuses": "waiting" })),
                "board",
            ),
            line(
                vec![json!({
                    "field": "filterHiddenStatuses", "titleKey": "filter.states.shown",
                    "shown": 4, "total": 5,
                })],
                Some(changes(json!({ "filterHiddenStatuses": null }))),
            ),
        ),
        case(
            "project-board/four-filters",
            rule,
            ask(project(four.clone()), "board"),
            line(four_named(), Some(changes(four_off()))),
        ),
        // My Tasks.
        case(
            "my-tasks/no-filters-no-line",
            rule,
            ask(my_tasks(json!({})), "list"),
            none(),
        ),
        case(
            "my-tasks/one-filter-is-the-persons-own",
            rule,
            ask(my_tasks(one.clone()), "list"),
            line(vec![priority()], Some(changes(one_off()))),
        ),
        case(
            "my-tasks/two-priorities-are-two-filters",
            rule,
            ask(my_tasks(json!({ "filterPriority": "3,2" })), "list"),
            line(
                vec![
                    json!({ "field": "filterPriority", "titleKey": "filtered.priority.highest" }),
                    priority(),
                ],
                Some(changes(one_off())),
            ),
        ),
        case(
            "my-tasks/more-than-two",
            rule,
            ask(
                my_tasks(
                    json!({ "filterPriority": "3,2", "filterDueDate": "today", "filterCompletion": "incomplete" }),
                ),
                "list",
            ),
            line(
                vec![
                    json!({ "field": "filterCompletion", "titleKey": "tasks.incomplete"}),
                    today(),
                    json!({ "field": "filterPriority", "titleKey": "filtered.priority.highest" }),
                    priority(),
                ],
                Some(changes(json!({
                    "filterCompletion": "default", "filterDueDate": "all", "filterPriority": "all",
                }))),
            ),
        ),
        case(
            "my-tasks-board/completion-alone-no-line",
            rule,
            ask(
                my_tasks(json!({ "filterCompletion": "incomplete" })),
                "board",
            ),
            none(),
        ),
        // A saved filter: what defines it is not "filtered".
        case(
            "saved-filter/its-own-filters-no-line",
            rule,
            ask(saved_filter(), "list"),
            none(),
        ),
        case(
            "saved-filter/its-own-filters-on-a-board",
            rule,
            ask(saved_filter(), "board"),
            none(),
        ),
        case(
            "saved-filter/only-what-is-added-is-named-and-cleared",
            rule,
            with_live(
                saved_filter(),
                list(json!({
                    "filterPriority": "3", "filterDueDate": "overdue", "filterAssignee": "current_user",
                })),
            ),
            line(
                vec![mine()],
                Some(changes(json!({ "filterAssignee": "all" }))),
            ),
        ),
        case(
            "saved-filter/a-filter-changed-goes-back-to-its-own",
            rule,
            with_live(
                saved_filter(),
                list(json!({ "filterPriority": "2", "filterDueDate": "overdue" })),
            ),
            line(
                vec![priority()],
                Some(changes(json!({ "filterPriority": "3" }))),
            ),
        ),
        // Whether a line that was hidden still is (ADEV-1751).
        case(
            "hidden/the-same-filters-stay-hidden-in-any-order",
            hidden_rule,
            hidden(list(two.clone()), &[HIGH, MINE]),
            still(true, &[MINE, HIGH]),
        ),
        case(
            "hidden/a-sort-does-not-bring-it-back",
            hidden_rule,
            hidden(
                list(json!({ "filterPriority": "2", "sortBy": "when" })),
                &[HIGH],
            ),
            still(true, &[HIGH]),
        ),
        case(
            "hidden/an-added-filter-brings-it-back",
            hidden_rule,
            hidden(list(two.clone()), &[HIGH]),
            still(false, &[HIGH]),
        ),
        case(
            "hidden/a-changed-filter-brings-it-back",
            hidden_rule,
            hidden(list(json!({ "filterPriority": "3" })), &[HIGH]),
            still(false, &[]),
        ),
        case(
            "hidden/one-taken-off-stays-hidden-and-is-forgotten",
            hidden_rule,
            hidden(list(one.clone()), &[MINE, HIGH]),
            still(true, &[HIGH]),
        ),
        case(
            "hidden/no-filter-left-forgets-them-all",
            hidden_rule,
            hidden(list(json!({})), &[MINE, HIGH]),
            still(false, &[]),
        ),
        case(
            "hidden/nothing-remembered-is-not-hidden",
            hidden_rule,
            hidden(list(one.clone()), &[]),
            still(false, &[]),
        ),
        case(
            "hidden/show-tasks-counts-with-no-view-to-ask-about",
            hidden_rule,
            hidden(
                project(json!({ "filterPriority": "2", "filterCompletion": "all" })),
                &[HIGH],
            ),
            still(false, &[HIGH]),
        ),
        case(
            "hidden/filters-on-screen-and-not-saved-are-the-ones-that-count",
            hidden_rule,
            {
                let mut request = hidden(list(one.clone()), &[HIGH]);
                request["live"] = list(two.clone());
                request
            },
            still(false, &[HIGH]),
        ),
        case(
            "hidden/my-tasks-one-of-two-priorities-taken-off",
            hidden_rule,
            hidden(
                my_tasks(json!({ "filterPriority": "2" })),
                &["filterPriority=3", HIGH],
            ),
            still(true, &[HIGH]),
        ),
        case(
            "hidden/a-board-state-shown-again-stays-hidden",
            hidden_rule,
            hidden(
                project(json!({ "filterHiddenStatuses": "waiting" })),
                &[
                    "filterHiddenStatuses=waiting",
                    "filterHiddenStatuses=testing",
                ],
            ),
            still(true, &["filterHiddenStatuses=waiting"]),
        ),
        case(
            "hidden/another-board-state-put-away-brings-it-back",
            hidden_rule,
            hidden(
                project(json!({ "filterHiddenStatuses": "waiting,testing" })),
                &["filterHiddenStatuses=waiting"],
            ),
            still(false, &["filterHiddenStatuses=waiting"]),
        ),
        case(
            "hidden/a-saved-filters-own-filters-do-not-count",
            hidden_rule,
            {
                let mut request = hidden(saved_filter(), &[MINE]);
                request["live"] = list(json!({
                    "filterPriority": "3", "filterDueDate": "overdue", "filterAssignee": "current_user",
                }));
                request
            },
            still(true, &[MINE]),
        ),
    ]
}

/// The text of `filtered-line.json` (ADEV-1706).
pub fn filtered_line_fixture() -> Result<String, String> {
    render(
        filtered_line_cases(),
        "crates/astrid-rules/src/rows/filtered_line.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/rows/filtered_line.rs — core-first (ADEV-1706). The thin line under a header that says which filters are on and takes them off: one rule for a list, a project, My Tasks and a saved filter, in list view and on a board. Each `filters` entry is a key and its arguments; the line names the first, or the first two. The `hidden/` cases are `filteredLineHidden` (ADEV-1751): whether a line somebody hid stays hidden, and what to remember. docs/CONTRACTS.md, the ADEV-1706 section.",
        }),
    )
}

/// The cases `surface-header.json` records (ADEV-945): the controls of each surface's header, in
/// order, and what each opens.
fn surface_header_cases() -> Vec<Case> {
    let controls = |entries: &[(&str, Option<&str>)]| {
        ok(Value::Array(
            entries
                .iter()
                .map(|(id, opens)| match opens {
                    Some(opens) => json!({ "id": id, "opens": opens }),
                    None => json!({ "id": id }),
                })
                .collect(),
        ))
    };
    let title = ("title", None);
    let funnel = ("funnel", Some("sortAndFilters"));
    let list_gear = ("gear", Some("listSettings"));
    let project_gear = ("gear", Some("projectSettings"));
    let view_switch = ("viewSwitch", Some("view"));
    let request = |fields: Value| {
        let mut request = json!({ "kind": "surfaceHeader" });
        for (key, value) in fields.as_object().expect("fields are an object") {
            request[key] = value.clone();
        }
        request
    };
    vec![
        case(
            "list/the-owner-gets-title-and-one-gear-no-share",
            "surfaceHeader",
            request(json!({ "surface": "list", "canManage": true })),
            controls(&[title, list_gear]),
        ),
        case(
            "list/a-member-has-the-gear",
            "surfaceHeader",
            request(json!({ "surface": "list", "canManage": false })),
            controls(&[title, list_gear]),
        ),
        case(
            "list/with-a-board-gets-the-rotator",
            "surfaceHeader",
            request(json!({ "surface": "list", "canManage": true, "hasBoard": true })),
            controls(&[title, view_switch, list_gear]),
        ),
        case(
            "list/messages-not-beside-get-the-rotator-without-a-board",
            "surfaceHeader",
            request(json!({ "surface": "list", "canManage": true, "chatPaneHidden": true })),
            controls(&[title, view_switch, list_gear]),
        ),
        case(
            "list/board-with-messages-hidden-turns-to-them-with-the-rotator",
            "surfaceHeader",
            request(json!({
                "surface": "list", "canManage": true, "hasBoard": true,
                "view": "board", "chatPaneHidden": true,
            })),
            controls(&[title, view_switch, list_gear]),
        ),
        case(
            "list/wide-board-has-the-lists-header-no-full-screen",
            "surfaceHeader",
            request(json!({
                "surface": "list", "canManage": true, "hasBoard": true, "view": "board",
            })),
            controls(&[title, view_switch, list_gear]),
        ),
        case(
            "list/narrow-board-has-the-toggle-and-the-rotator",
            "surfaceHeader",
            request(json!({
                "surface": "list", "canManage": true, "hasBoard": true, "view": "board",
                "width": "compact", "chatPaneHidden": true,
            })),
            controls(&[
                ("sidebarToggle", Some("sidebar")),
                title,
                view_switch,
                list_gear,
            ]),
        ),
        case(
            "list/collapsed-sidebar-leads-with-its-toggle",
            "surfaceHeader",
            request(json!({ "surface": "list", "canManage": true, "sidebarCollapsed": true })),
            controls(&[("sidebarToggle", Some("sidebar")), title, list_gear]),
        ),
        case(
            "list/narrow-screen-always-has-the-toggle",
            "surfaceHeader",
            request(json!({ "surface": "list", "canManage": true, "width": "compact" })),
            controls(&[("sidebarToggle", Some("sidebar")), title, list_gear]),
        ),
        case(
            "public-list/a-passer-by-gets-the-title-and-the-rotator",
            "surfaceHeader",
            request(json!({
                "surface": "list", "public": true, "canManage": false, "chatPaneHidden": true,
            })),
            controls(&[title, view_switch]),
        ),
        case(
            "public-list/a-member-keeps-settings-and-the-rotator",
            "surfaceHeader",
            request(json!({
                "surface": "list", "public": true, "canManage": false, "member": true,
                "chatPaneHidden": true,
            })),
            controls(&[title, view_switch, list_gear]),
        ),
        case(
            "public-list/its-owner-keeps-every-control",
            "surfaceHeader",
            request(json!({ "surface": "list", "public": true, "canManage": true })),
            controls(&[title, list_gear]),
        ),
        case(
            "featured/browsing-to-copy-offers-copy",
            "surfaceHeader",
            request(json!({
                "surface": "list", "featured": true, "canManage": true, "chatPaneHidden": true,
            })),
            controls(&[title, ("copy", Some("copyList"))]),
        ),
        case(
            "system-list/the-funnel-opens-sort-and-filters-not-settings",
            "surfaceHeader",
            request(json!({ "surface": "systemList" })),
            controls(&[title, funnel]),
        ),
        case(
            "system-list/messages-not-beside-get-the-rotator",
            "surfaceHeader",
            request(json!({ "surface": "systemList", "chatPaneHidden": true })),
            controls(&[title, view_switch, funnel]),
        ),
        case(
            "saved-view/has-the-funnel-and-no-list-to-configure",
            "surfaceHeader",
            request(json!({ "surface": "savedView" })),
            controls(&[title, funnel]),
        ),
        case(
            "project/has-its-sort-and-its-own-settings",
            "surfaceHeader",
            request(json!({ "surface": "project", "canManage": true })),
            controls(&[title, view_switch, funnel, project_gear]),
        ),
        case(
            "project/a-wide-board-has-the-projects-header-no-full-screen",
            "surfaceHeader",
            request(json!({ "surface": "project", "canManage": true, "view": "board" })),
            controls(&[title, view_switch, funnel, project_gear]),
        ),
        case(
            "project/a-member-has-the-same-header",
            "surfaceHeader",
            request(json!({ "surface": "project", "canManage": false })),
            controls(&[title, view_switch, funnel, project_gear]),
        ),
        case(
            "project/the-gear-needs-project-mode",
            "surfaceHeader",
            request(
                json!({ "surface": "project", "canManage": true, "projectModeOffered": false }),
            ),
            controls(&[title, view_switch, funnel]),
        ),
    ]
}

/// The text of `surface-header.json` (ADEV-945).
pub fn surface_header_fixture() -> Result<String, String> {
    render(
        surface_header_cases(),
        "crates/astrid-rules/src/surface_header.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/surface_header.rs — core-first (ADEV-945). The controls of a list's, system list's, saved view's, project's and board's header, in order, and what each opens. docs/CONTRACTS.md, the ADEV-945 section.",
        }),
    )
}

const NOW_AC: &str = "2026-11-29T12:00:00.000Z";

fn ac_section(kind: &str, acts_as: Value) -> Value {
    json!({ "kind": "agentSection", "connectionKind": kind, "actsAs": acts_as, "agentDomain": "astrid.cc" })
}

fn ac_status(mode: &str, rest: Value) -> Value {
    let mut request = json!({ "kind": "agentRowStatus", "mode": mode, "now": NOW_AC });
    if let (Value::Object(request), Value::Object(rest)) = (&mut request, rest) {
        request.extend(rest);
    }
    request
}

fn ac_not_connected(modes: Value, rest: Value) -> Value {
    let mut request = json!({ "kind": "agentNotConnected", "modes": modes, "now": NOW_AC });
    if let (Value::Object(request), Value::Object(rest)) = (&mut request, rest) {
        request.extend(rest);
    }
    request
}

fn ac_section_answer(section: &str, row_key: Option<&str>) -> Value {
    match row_key {
        Some(row_key) => ok(json!({ "section": section, "rowKey": row_key })),
        None => ok(json!({ "section": section })),
    }
}

fn ac_connected(connected: bool, last_seen: Value) -> Value {
    let key = if connected {
        "agents.status.connected"
    } else {
        "agents.status.not_connected"
    };
    ok(json!({ "connected": connected, "statusKey": key, "lastSeen": last_seen }))
}

/// The cases `agents-connections.json` records (ADEV-441): the rules web's Agents & Connections
/// page decided in TypeScript (`sectionForConnection`, `agentRowStatus`, `isAgentConnected`,
/// `getNotConnectedAgentEmails`, the agent rows and the catalog) before they moved here.
fn agents_connections_cases() -> Vec<Case> {
    let recent = "2026-11-25T12:00:00.000Z";
    let stale = "2026-11-01T12:00:00.000Z";
    vec![
        // ── 1. which section a connection belongs to ────────────────────────────────────────
        case(
            "section/a-webhook-server-is-astrid-calling-out",
            "agentSection",
            ac_section("webhook", json!("claude@astrid.cc")),
            ac_section_answer("astrid-accesses", None),
        ),
        case(
            "section/a-custom-agent-is-its-own-row",
            "agentSection",
            ac_section("customAgent", json!("bot.oc@astrid.cc")),
            ac_section_answer("agent", Some("custom-agents")),
        ),
        case(
            "section/a-token-working-as-claude-is-on-claudes-row",
            "agentSection",
            ac_section("accessToken", json!("claude@astrid.cc")),
            ac_section_answer("agent", Some("claude")),
        ),
        case(
            "section/the-codex-row-holds-codex-and-openai",
            "agentSection",
            ac_section("authorizedApp", json!("codex@astrid.cc")),
            ac_section_answer("agent", Some("codex")),
        ),
        case(
            "section/openai-is-on-the-codex-row-too-in-any-case",
            "agentSection",
            ac_section("accessToken", json!("OpenAI@Astrid.cc")),
            ac_section_answer("agent", Some("codex")),
        ),
        case(
            "section/a-tool-working-as-the-user-can-access-astrid",
            "agentSection",
            ac_section("accessToken", Value::Null),
            ac_section_answer("access-astrid", None),
        ),
        case(
            "section/another-domain-is-not-an-agent-identity",
            "agentSection",
            ac_section("oauthClient", json!("claude@example.com")),
            ac_section_answer("access-astrid", None),
        ),
        case(
            "section/an-unknown-mailbox-is-the-users",
            "agentSection",
            ac_section("oauthClient", json!("nobody@astrid.cc")),
            ac_section_answer("access-astrid", None),
        ),
        // ── 2. whether an agent is connected ────────────────────────────────────────────────
        case(
            "status/off-is-never-connected",
            "agentRowStatus",
            ac_status(
                "off",
                json!({ "credentialConfigured": true, "webhookActive": true, "attached": [{ "status": "active" }] }),
            ),
            ac_connected(false, Value::Null),
        ),
        case(
            "status/astrid-runs-it-needs-the-key",
            "agentRowStatus",
            ac_status("api", json!({ "credentialConfigured": true })),
            ac_connected(true, Value::Null),
        ),
        case(
            "status/astrid-runs-it-without-a-key-is-not-connected",
            "agentRowStatus",
            ac_status("api", json!({ "attached": [{ "status": "active" }] })),
            ac_connected(false, Value::Null),
        ),
        case(
            "status/a-webhook-agent-needs-its-server",
            "agentRowStatus",
            ac_status("webhook", json!({ "webhookActive": true })),
            ac_connected(true, Value::Null),
        ),
        case(
            "status/i-run-it-with-a-live-connection",
            "agentRowStatus",
            ac_status(
                "polling",
                json!({ "attached": [{ "status": "revoked", "lastUsedAt": stale }, { "status": "active", "lastUsedAt": recent }] }),
            ),
            ac_connected(true, json!(recent)),
        ),
        case(
            "status/i-run-it-with-only-revoked-connections-is-not-connected",
            "agentRowStatus",
            ac_status(
                "polling",
                json!({ "attached": [{ "status": "revoked", "lastUsedAt": stale }] }),
            ),
            ac_connected(false, json!(stale)),
        ),
        case(
            "status/a-harness-that-worked-in-the-last-14-days-is-connected-adev-437",
            "agentRowStatus",
            ac_status("polling", json!({ "lastWorkedAt": recent })),
            ac_connected(true, json!(recent)),
        ),
        case(
            "status/work-older-than-14-days-is-not-a-connection-adev-437",
            "agentRowStatus",
            ac_status("polling", json!({ "lastWorkedAt": stale })),
            ac_connected(false, json!(stale)),
        ),
        case(
            "status/last-seen-is-the-latest-of-connections-and-work",
            "agentRowStatus",
            ac_status(
                "polling",
                json!({ "lastWorkedAt": "2026-11-27T00:00:00.000Z", "attached": [{ "status": "active", "lastUsedAt": recent }] }),
            ),
            ac_connected(true, json!("2026-11-27T00:00:00.000Z")),
        ),
        case(
            "notConnected/off-and-keyless-api-agents-are-named",
            "agentNotConnected",
            ac_not_connected(
                json!({ "claude": "off", "gemini": "api", "copilot": "api", "muse": "polling" }),
                json!({ "keyed": ["copilot"], "activeActsAs": ["muse"] }),
            ),
            ok(json!(["claude", "gemini"])),
        ),
        case(
            "notConnected/a-polling-agent-with-no-sign-of-life-is-named-adev-437",
            "agentNotConnected",
            ac_not_connected(
                json!({ "claude": "polling", "gemini": "polling" }),
                json!({ "lastWorkedAt": { "claude": recent, "gemini": stale } }),
            ),
            ok(json!(["gemini"])),
        ),
        case(
            "notConnected/an-active-connection-works-as-the-agent",
            "agentNotConnected",
            ac_not_connected(
                json!({ "claude": "polling" }),
                json!({ "activeActsAs": ["Claude"] }),
            ),
            ok(json!([])),
        ),
        case(
            "notConnected/codex-polling-leaves-openai-out-of-it",
            "agentNotConnected",
            ac_not_connected(
                json!({ "openai": "polling", "codex": "polling" }),
                json!({ "harness": ["codex"] }),
            ),
            ok(json!(["codex"])),
        ),
        case(
            "notConnected/codex-polling-is-connected-by-its-own-identity",
            "agentNotConnected",
            ac_not_connected(
                json!({ "openai": "polling", "codex": "polling" }),
                json!({ "harness": ["codex"], "activeActsAs": ["codex"] }),
            ),
            ok(json!([])),
        ),
        case(
            "notConnected/codex-in-api-mode-leaves-codex-out",
            "agentNotConnected",
            ac_not_connected(
                json!({ "openai": "api", "codex": "polling" }),
                json!({ "keyed": ["openai"], "harness": ["codex"] }),
            ),
            ok(json!([])),
        ),
        case(
            "notConnected/codex-off-silences-both-identities",
            "agentNotConnected",
            ac_not_connected(
                json!({ "openai": "off", "codex": "polling" }),
                json!({ "keyed": ["openai"], "harness": ["codex"] }),
            ),
            ok(json!(["codex", "openai"])),
        ),
        // ── 3. the agent rows and their identities ──────────────────────────────────────────
        case(
            "rows/the-rows-in-page-order",
            "agentRows",
            json!({ "kind": "agentRows" }),
            ok(json!([
                { "key": "claude", "mailboxes": ["claude"] },
                { "key": "codex", "modeMailbox": "openai", "pollMailbox": "codex", "mailboxes": ["openai", "codex"] },
                { "key": "muse", "mailboxes": ["muse"] },
                { "key": "copilot", "oauth": true, "mailboxes": ["copilot"] },
                { "key": "gemini", "mailboxes": ["gemini"] },
            ])),
        ),
        case(
            "identity/codex-polling-is-codex",
            "agentIdentity",
            json!({ "kind": "agentIdentity", "rowKey": "codex", "mode": "polling" }),
            ok(json!("codex")),
        ),
        case(
            "identity/codex-run-by-astrid-is-openai",
            "agentIdentity",
            json!({ "kind": "agentIdentity", "rowKey": "codex", "mode": "api" }),
            ok(json!("openai")),
        ),
        case(
            "identity/claude-is-claude-in-every-mode",
            "agentIdentity",
            json!({ "kind": "agentIdentity", "rowKey": "claude", "mode": "off" }),
            ok(json!("claude")),
        ),
        case(
            "identity/an-unknown-row-has-none",
            "agentIdentity",
            json!({ "kind": "agentIdentity", "rowKey": "custom-agents", "mode": "api" }),
            ok(Value::Null),
        ),
        // ── 4. the connection catalog ───────────────────────────────────────────────────────
        case(
            "catalog/every-tool-and-service-as-data",
            "connectionCatalog",
            json!({ "kind": "connectionCatalog", "app": "Astrid", "agentDomain": "astrid.cc" }),
            json!({ "ok": true }),
        ),
    ]
}

pub fn agents_connections_fixture() -> Result<String, String> {
    render(
        agents_connections_cases(),
        "crates/astrid-rules/src/agent_connections.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/agent_connections.rs — core-first (ADEV-441). Which section a connection is shown in, whether an agent is connected (one rule, ADEV-437), the agent rows and their identities, and the connection catalog. astrid-web's Agents & Connections page asks it instead of deciding in TypeScript; the native apps ask the same rules through UniFFI. `now` and the brand's `app` and `agentDomain` are arguments.",
        }),
    )
}

/// The queries `search.json` records, each with the part of the parse a person wrote down
/// (defaults — empty text, null, `[]` — are left out). Generation fails when the core parses
/// otherwise. These were web's queries while web's parser generated the fixture (AWTD-1062); the
/// core is canonical since ADEV-305, so the fixture is generated here and web copies it.
fn search_cases() -> Vec<(&'static str, Value, bool)> {
    vec![
        ("", json!({}), true),
        ("   ", json!({}), true),
        ("rollover", json!({ "text": "rollover" }), false),
        ("buy oat milk", json!({ "text": "buy oat milk" }), false),
        (
            "assignee:me priority:high overdue rollover",
            json!({ "text": "overdue rollover", "assignee": "me", "priorities": ["high"] }),
            false,
        ),
        ("owner:@dana", json!({ "assignee": "dana" }), false),
        (
            "assignee:dana@example.test",
            json!({ "assignee": "dana@example.test" }),
            false,
        ),
        ("list:Work", json!({ "listNames": ["Work"] }), false),
        (
            "list:\"Bugs and Polish\" crash",
            json!({ "text": "crash", "listNames": ["Bugs and Polish"] }),
            false,
        ),
        (
            "label:bug tag:polish",
            json!({ "labelNames": ["bug", "polish"] }),
            false,
        ),
        (
            "priority:high p:3 p:urgent",
            json!({ "priorities": ["high", "high", "high"] }),
            false,
        ),
        (
            "priority:none p:0 p:low p:1 p:med p:medium p:2",
            json!({ "priorities": ["none", "none", "low", "low", "medium", "medium", "medium"] }),
            false,
        ),
        (
            "priority:sky-high",
            json!({ "text": "priority:sky-high" }),
            false,
        ),
        ("due:today", json!({ "due": "today" }), false),
        ("due:overdue due:late", json!({ "due": "overdue" }), false),
        ("due:week due:this-week", json!({ "due": "week" }), false),
        ("due:month due:this-month", json!({ "due": "month" }), false),
        ("due:none due:never", json!({ "due": "none" }), false),
        ("due:someday", json!({ "text": "due:someday" }), false),
        ("is:open is:incomplete", json!({ "state": "open" }), false),
        (
            "is:done is:complete is:completed",
            json!({ "state": "done" }),
            false,
        ),
        (
            "is:canceled is:cancelled",
            json!({ "state": "canceled" }),
            false,
        ),
        ("is:whatever", json!({ "text": "is:whatever" }), false),
        ("is:", json!({ "text": "is:" }), false),
        (":leading", json!({ "text": ":leading" }), false),
        (
            "status:ready status:Doing",
            json!({ "statuses": ["ready", "doing"] }),
            false,
        ),
        ("status:none", json!({ "statuses": ["none"] }), false),
        ("status:", json!({ "text": "status:" }), false),
        ("AST-142", json!({ "identifier": "AST-142" }), false),
        (
            "ast-142 and some words",
            json!({ "text": "and some words", "identifier": "AST-142" }),
            false,
        ),
        ("a-1", json!({ "text": "a-1" }), false),
        ("toolong-1", json!({ "text": "toolong-1" }), false),
        ("AST-142-extra", json!({ "text": "AST-142-extra" }), false),
        ("hostname:foo", json!({ "text": "hostname:foo" }), false),
        (
            "\"quoted words\" and:not-a-key",
            json!({ "text": "quoted words and:not-a-key" }),
            false,
        ),
        (
            "assignee:me list:Work label:bug priority:high due:week is:open status:ready text",
            json!({
                "text": "text", "assignee": "me", "listNames": ["Work"], "labelNames": ["bug"],
                "priorities": ["high"], "due": "week", "state": "open", "statuses": ["ready"],
            }),
            false,
        ),
    ]
}

/// The text of `search.json` (ADEV-305): every query sent through the rules door's `searchParse`,
/// the very function web's server and the Apple apps ask. The shape is the one web used to
/// generate (`queries[].{query, parsed, isEmpty}`, `priorityNumbers`), so web's copy and
/// `tests/search_contract.rs` read it unchanged.
pub fn search_fixture() -> Result<String, String> {
    let mut queries = Vec::new();
    for (query, expect, is_empty) in search_cases() {
        let answer: Value = serde_json::from_str(&astrid_rules::rules::run_json(
            &json!({ "kind": "searchParse", "query": query }).to_string(),
        ))
        .map_err(|error| format!("search {query:?}: the door answered non-JSON: {error}"))?;
        let Some(Value::Object(mut parsed)) = answer.get("value").cloned() else {
            return Err(format!("search {query:?}: the door answered {answer}"));
        };
        let reported = parsed.remove("isEmpty");
        if reported != Some(json!(is_empty)) {
            return Err(format!(
                "search {query:?}: expected isEmpty {is_empty} but the rule answered {reported:?}"
            ));
        }
        let parsed = Value::Object(parsed);
        // Everything a case does not name must be the default, so nothing passes unremarked.
        let mut want = json!({
            "text": "", "assignee": null, "listNames": [], "labelNames": [], "priorities": [],
            "due": null, "state": null, "statuses": [], "identifier": null,
        });
        if let (Value::Object(want), Value::Object(expect)) = (&mut want, expect) {
            want.extend(expect);
        }
        if parsed != want {
            return Err(format!(
                "search {query:?}: expected {want} but the rule parsed {parsed}"
            ));
        }
        queries.push(json!({ "query": query, "parsed": parsed, "isEmpty": is_empty }));
    }
    let priority_numbers: serde_json::Map<String, Value> = ["none", "low", "medium", "high"]
        .into_iter()
        .map(|word| {
            (
                word.to_string(),
                json!(astrid_rules::parse::search::priority_to_number(word)),
            )
        })
        .collect();
    let fixture = json!({
        "$comment": "GENERATED by astrid-core `cargo xtask gen-core-contracts` — do not edit. Source of truth: astrid-core (a core-first contract; contracts/README.md).",
        "generatedFrom": "crates/astrid-rules/src/parse/search.rs, through the rules door's searchParse",
        "priorityNumbers": priority_numbers,
        "queries": queries,
    });
    serde_json::to_string_pretty(&fixture)
        .map(|text| text + "\n")
        .map_err(|error| error.to_string())
}

/// The inputs for `permissions.json`: names, lists and the answers a person wrote down.
const PERMISSIONS_CASES: &str = include_str!("permissions_cases.json");

/// The cases of `selection.json` as written down (ADEV-696): each gesture and each skip rule with
/// the answer a person expects. Generation sends them through the door and fails on a difference.
const SELECTION_CASES: &str = include_str!("selection_cases.json");

/// The text of `selection.json` (ADEV-696).
pub fn selection_fixture() -> Result<String, String> {
    let inputs: Value = serde_json::from_str(SELECTION_CASES)
        .map_err(|error| format!("selection_cases.json: {error}"))?;
    let leak = |text: &Value| -> &'static str {
        Box::leak(
            text.as_str()
                .unwrap_or_default()
                .to_string()
                .into_boxed_str(),
        )
    };
    let mut cases = Vec::new();
    for input in inputs["selection"].as_array().into_iter().flatten() {
        let mut request = json!({
            "kind": "selection",
            "displayed": input["displayed"],
            "selection": input["selection"],
            "gesture": input["gesture"],
        });
        if !input["visible"].is_null() {
            request["visible"] = input["visible"].clone();
        }
        cases.push(case(
            leak(&input["id"]),
            "selection::step",
            request,
            ok(input["expect"].clone()),
        ));
    }
    for input in inputs["plans"].as_array().into_iter().flatten() {
        cases.push(case(
            leak(&input["id"]),
            "selection::plan",
            json!({
                "kind": "selectionPlan",
                "action": input["action"],
                "targets": input["targets"],
            }),
            ok(json!({ "applied": input["applied"], "skipped": input["skipped"] })),
        ));
    }
    render(
        cases,
        "crates/astrid-rules/src/selection.rs",
        json!({ "gestures": inputs["gestures"] }),
    )
}

/// The text of `permissions.json` (ADEV-304): list permissions, `listAccess`, canonical here.
///
/// Generated in astrid-web from `lib/list-permissions.ts` until that TypeScript rule was deleted
/// (step B of astrid-web docs/architecture/CORE_RULES_FALLBACK_RETIREMENT.md); web now asks this
/// crate in the browser and on the server, and vendors this file. The shape is unchanged, so
/// `crates/astrid-rules/tests/permissions_contract.rs` and web's parity tests read it as before:
/// each case's list, and every answer for the fixture's user, asked through the rules door twice
/// (once for a task they wrote, once for someone else's).
pub fn permissions_fixture() -> Result<String, String> {
    let inputs: Value = serde_json::from_str(PERMISSIONS_CASES)
        .map_err(|error| format!("permissions_cases.json: {error}"))?;
    let field = |key: &str| -> Result<Value, String> {
        inputs
            .get(key)
            .cloned()
            .ok_or_else(|| format!("permissions_cases.json has no {key}"))
    };
    let user_id = field("userId")?;
    let own = field("ownTaskCreatorId")?;
    let others = field("othersTaskCreatorId")?;
    let cases = inputs
        .get("cases")
        .and_then(Value::as_array)
        .ok_or("permissions_cases.json has no cases")?;

    let ask = |name: &str, list: &Value, creator: &Value| -> Result<Value, String> {
        let request = json!({ "kind": "listAccess", "userId": user_id, "taskCreatorId": creator, "list": list });
        let reply: Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&request.to_string()))
                .map_err(|error| format!("{name}: the door answered non-JSON: {error}"))?;
        match reply.get("ok") {
            Some(Value::Bool(true)) => reply
                .get("value")
                .cloned()
                .ok_or_else(|| format!("{name}: the door answered no value")),
            _ => Err(format!("{name}: the door refused the request: {reply}")),
        }
    };

    let mut recorded = Vec::new();
    for case in cases {
        let name = case
            .get("name")
            .and_then(Value::as_str)
            .ok_or("a permissions case has no name")?;
        let list = case.get("list").ok_or_else(|| format!("{name}: no list"))?;
        let mine = ask(name, list, &own)?;
        let theirs = ask(name, list, &others)?;
        let answer = |key: &str| mine.get(key).cloned().unwrap_or(Value::Null);
        let expected = json!({
            "role": answer("role"),
            "canViewList": answer("canView"),
            "canEditTasks": answer("canEditTasks"),
            "canEditOwnTask": answer("canEditTask"),
            "canEditOthersTask": theirs.get("canEditTask").cloned().unwrap_or(Value::Null),
            "hasExplicitListRole": answer("hasExplicitRole"),
            "canManageList": answer("canManage"),
            "canManageMembers": answer("canManageMembers"),
            "canDeleteList": answer("canDelete"),
            "canSetListDefaultView": answer("canSetDefaultView"),
        });
        let expect = case
            .get("expect")
            .ok_or_else(|| format!("{name}: no expect"))?;
        if expected != *expect {
            return Err(format!(
                "{name}: expected {expect} but the rule answered {expected}"
            ));
        }
        recorded.push(json!({ "name": name, "list": list, "expected": expected }));
    }

    let fixture = json!({
        "$comment": "GENERATED by astrid-core `cargo xtask gen-core-contracts` — do not edit. Source of truth: astrid-core (a core-first contract; contracts/README.md).",
        "generatedFrom": "crates/astrid-rules/src/permissions/mod.rs (listAccess), cases in crates/xtask/src/permissions_cases.json",
        "userId": user_id,
        "ownTaskCreatorId": own,
        "othersTaskCreatorId": others,
        "cases": recorded,
    });
    serde_json::to_string_pretty(&fixture)
        .map(|text| text + "\n")
        .map_err(|error| error.to_string())
}

/// `listSettings` for an editor on a regular list in a project with a board, on iOS (Filters is a
/// tab), with `over` replacing any of those.
fn settings(over: Value) -> Value {
    let mut request = json!({
        "kind": "listSettings",
        "listKind": "regular",
        "inProject": true,
        "hasBoard": true,
        "canEditSettings": true,
        "filtersAsTab": true,
    });
    if let (Value::Object(request), Value::Object(over)) = (&mut request, over) {
        request.extend(over);
    }
    request
}

fn tabs(ids: &[&str]) -> Value {
    ok(json!({ "tabs": ids.iter().map(|id| json!({ "id": id })).collect::<Vec<_>>() }))
}

fn sections(ids: &[&str]) -> Value {
    Value::Array(ids.iter().map(|id| json!({ "id": id })).collect())
}

/// The list-settings layout every client draws (ADEV-528).
fn list_settings_cases() -> Vec<Case> {
    let rule = "rows::list_settings";
    let parts_rule = "rows::list_settings::parts";
    let all_tabs = ["filters", "members", "insights", "admin", "projectAgents"];
    let admin = [
        "nameAndDescription",
        "appearance",
        "defaultTaskSettings",
        "externalSync",
        "recentlyCompleted",
        "listId",
        "dangerZone",
    ];
    vec![
        case(
            "tabs/ios-order-with-project-and-agents-last",
            rule,
            settings(json!({})),
            tabs(&all_tabs),
        ),
        case(
            "tabs/web-keeps-filters-in-its-toolbar",
            rule,
            settings(json!({ "filtersAsTab": false })),
            tabs(&["members", "insights", "admin", "projectAgents"]),
        ),
        case(
            "tabs/a-reader-who-cannot-edit-sees-members-and-insights",
            rule,
            settings(json!({ "canEditSettings": false })),
            tabs(&["filters", "members", "insights"]),
        ),
        case(
            "tabs/a-saved-filter-has-no-insights-and-no-project",
            rule,
            settings(json!({ "listKind": "savedFilter" })),
            tabs(&["filters", "members", "admin"]),
        ),
        case(
            "tabs/a-status-list-has-every-tab",
            rule,
            settings(json!({ "listKind": "status" })),
            tabs(&all_tabs),
        ),
        case(
            "admin/sections-in-order-description-beside-the-name",
            rule,
            settings(json!({})),
            ok(json!({ "tabs": [{}, {}, {}, {
                "id": "admin",
                "titleKey": "list_settings.tab.admin",
                "sections": [
                    { "id": "nameAndDescription", "rows": [
                        { "id": "name", "kind": "text", "titleKey": "list_settings.row.name" },
                        { "id": "description", "kind": "multilineText", "titleKey": "list_settings.row.description" },
                    ] },
                    { "id": "appearance" }, { "id": "defaultTaskSettings" }, { "id": "externalSync" },
                    { "id": "recentlyCompleted" }, { "id": "listId" },
                    { "id": "dangerZone", "rows": [{ "id": "deleteList", "kind": "destructiveAction" }] },
                ],
            }, {}] })),
        ),
        case(
            "admin/a-saved-filter-has-no-external-sync",
            rule,
            settings(json!({ "listKind": "savedFilter" })),
            ok(
                json!({ "tabs": [{}, {}, { "id": "admin", "sections": sections(&[
                "nameAndDescription", "appearance", "defaultTaskSettings",
                "recentlyCompleted", "listId", "dangerZone",
            ]) }] }),
            ),
        ),
        case(
            "project/board-columns-and-rows-are-edited-here",
            rule,
            settings(json!({})),
            ok(
                json!({ "tabs": [{}, {}, {}, { "sections": sections(&admin) }, {
                "id": "projectAgents",
                "titleKey": "list_settings.tab.project_agents",
                "sections": [
                    { "id": "project", "rows": [
                        { "id": "project", "kind": "picker" },
                        { "id": "board", "kind": "toggle" },
                        { "id": "projectKey", "kind": "text" },
                    ] },
                    { "id": "boardColumns", "rows": [{ "id": "boardColumns", "kind": "editor",
                        "operations": ["add", "rename", "reorder", "remove"] }] },
                    { "id": "boardRows", "rows": [{ "id": "boardRows", "kind": "editor",
                        "operations": ["add", "reorder", "remove"] }] },
                    { "id": "goals", "rows": [
                        { "id": "goals", "fields": ["description", "metricSource", "metricKey",
                            "direction", "target", "targetDate", "current"] },
                        { "id": "guardrails", "fields": ["statement", "enforcement", "metricLimit"] },
                    ] },
                    { "id": "connectedServices", "rows": [{ "operations": ["connect", "test", "remove"] }] },
                    { "id": "ideas" },
                    { "id": "aiAgent", "rows": [{ "id": "model" }, { "id": "repository" }] },
                    { "id": "agentPolicy" },
                ],
            }] }),
            ),
        ),
        case(
            "project/no-board-no-board-columns-or-rows",
            rule,
            settings(json!({ "hasBoard": false })),
            ok(json!({ "tabs": [{}, {}, {}, {}, { "sections": sections(&[
                "project", "goals", "connectedServices", "ideas", "aiAgent", "agentPolicy",
            ]) }] })),
        ),
        case(
            "project/no-project-offers-to-create-one-adev-476",
            rule,
            settings(json!({ "inProject": false, "hasBoard": false })),
            ok(json!({ "tabs": [{}, {}, {}, {}, { "sections": [
                { "id": "project", "rows": [{ "id": "createProject", "kind": "action" }] },
                { "id": "goals" }, { "id": "aiAgent" }, { "id": "agentPolicy" },
            ] }] })),
        ),
        // ── The same layout for a project (ADEV-1686) ───────────────────────────────────────
        case(
            "for-a-project/the-lists-tabs-without-filters-and-insights",
            rule,
            settings(json!({ "settingsFor": "project" })),
            ok(json!({ "tabs": [
                { "id": "members", "titleKey": "list_settings.tab.members" },
                { "id": "admin", "titleKey": "list_settings.tab.admin", "sections": [
                    { "id": "nameAndDescription", "rows": [{ "id": "name" }] },
                    { "id": "appearance", "rows": [{ "id": "color" }] },
                    { "id": "projectLists", "rows": [{ "id": "projectLists", "operations": ["add", "remove"] }] },
                    { "id": "dangerZone", "rows": [{ "id": "deleteProject", "kind": "destructiveAction" }] },
                ] },
                { "id": "projectAgents", "titleKey": "list_settings.tab.project_agents", "sections": [
                    { "id": "project", "rows": [{ "id": "projectKey" }] },
                    { "id": "boardColumns" }, { "id": "boardRows" },
                    { "id": "goals", "rows": [{ "id": "goals" }, { "id": "guardrails" }] },
                    { "id": "connectedServices" }, { "id": "ideas" },
                    { "id": "aiAgent", "rows": [{ "id": "model" }, { "id": "repository" }] },
                    { "id": "agentPolicy" },
                ] },
            ] })),
        ),
        case(
            "for-a-project/no-board-no-board-columns-or-rows",
            rule,
            settings(json!({ "settingsFor": "project", "hasBoard": false })),
            ok(json!({ "tabs": [{}, {}, { "sections": sections(&[
                "project", "goals", "connectedServices", "ideas", "aiAgent", "agentPolicy",
            ]) }] })),
        ),
        case(
            "for-a-project/somebody-who-cannot-edit-sees-members",
            rule,
            settings(json!({ "settingsFor": "project", "canEditSettings": false })),
            tabs(&["members"]),
        ),
        case(
            "for-a-project/it-is-in-itself-and-never-a-saved-filter",
            rule,
            settings(
                json!({ "settingsFor": "project", "inProject": false, "listKind": "savedFilter" }),
            ),
            tabs(&["members", "admin", "projectAgents"]),
        ),
        case(
            "for-a-list/saying-so-changes-nothing",
            rule,
            settings(json!({ "settingsFor": "list" })),
            tabs(&all_tabs),
        ),
        case(
            "parts/a-project-has-people-shared-agents-and-your-own",
            parts_rule,
            json!({ "kind": "settingsParts", "settingsFor": "project",
                "canEditSettings": true, "canEditTasks": true }),
            ok(json!([
                { "section": "members", "id": "people", "titleKey": "list_settings.tab.members" },
                { "section": "members", "id": "sharedAgents", "titleKey": "list_settings.part.shared_agents" },
                { "section": "members", "id": "ownAgents", "titleKey": "list_settings.part.own_agents" },
                { "section": "aiAgent", "id": "agentsAlive", "titleKey": "list_settings.part.agents_alive" },
            ])),
        ),
        case(
            "parts/a-list-has-the-same-and-privacy",
            parts_rule,
            json!({ "kind": "settingsParts", "settingsFor": "list",
                "canEditSettings": true, "canEditTasks": true }),
            ok(json!([
                { "id": "people" }, { "id": "sharedAgents" }, { "id": "ownAgents" },
                { "id": "privacy" }, { "id": "agentsAlive" },
            ])),
        ),
        case(
            "parts/a-member-of-a-project-brings-their-own-agents",
            parts_rule,
            json!({ "kind": "settingsParts", "settingsFor": "project", "canEditTasks": true }),
            ok(json!([{ "id": "people" }, { "id": "ownAgents" }])),
        ),
        case(
            "parts/a-saved-filter-takes-no-agents-of-your-own",
            parts_rule,
            json!({ "kind": "settingsParts", "listKind": "savedFilter",
                "canEditSettings": true, "canEditTasks": true }),
            ok(json!([{ "id": "people" }, { "id": "sharedAgents" }, { "id": "privacy" }])),
        ),
        case(
            "sources/builtin-estimator-is-never-offered-adev-475",
            "rows::list_settings::source_offering",
            json!({ "kind": "projectSourceOffering", "signals": {
                "metricSources": [{ "key": "posthog", "name": "PostHog" }],
                "estimators": [{ "key": "builtin", "name": "Built in" }, { "key": "linear", "name": "Linear" }],
                "customEndpoints": true,
            } }),
            ok(json!({
                "metric": [{ "key": "posthog", "name": "PostHog" }],
                "experiment": [],
                "estimator": [{ "key": "linear", "name": "Linear" }],
                "customEndpoints": true,
            })),
        ),
        case(
            "sources/no-signals-offer-nothing",
            "rows::list_settings::source_offering",
            json!({ "kind": "projectSourceOffering" }),
            ok(
                json!({ "metric": [], "experiment": [], "estimator": [], "customEndpoints": false }),
            ),
        ),
        case(
            "sources/a-custom-endpoint-asks-for-its-url",
            "rows::list_settings::connect_fields",
            json!({ "kind": "projectSourceConnectFields", "serviceKey": "custom" }),
            ok(json!({ "required": ["endpointUrl"], "optional": ["credential"] })),
        ),
        case(
            "sources/a-registry-service-asks-for-nothing",
            "rows::list_settings::connect_fields",
            json!({ "kind": "projectSourceConnectFields", "serviceKey": "posthog" }),
            ok(json!({ "required": [], "optional": [] })),
        ),
        case(
            "direction/target-below-the-reading-is-down-adev-595",
            "rows::list_settings::infer_goal_direction",
            json!({ "kind": "projectGoalDirection", "target": 0, "current": 3, "previous": "up" }),
            ok(json!("down")),
        ),
        case(
            "direction/target-above-the-reading-is-up-adev-595",
            "rows::list_settings::infer_goal_direction",
            json!({ "kind": "projectGoalDirection", "target": 99, "current": 3, "previous": "down" }),
            ok(json!("up")),
        ),
        case(
            "direction/no-reading-keeps-the-previous-adev-595",
            "rows::list_settings::infer_goal_direction",
            json!({ "kind": "projectGoalDirection", "target": 5, "previous": "down" }),
            ok(json!("down")),
        ),
        case(
            "direction/no-reading-and-no-previous-is-up-adev-595",
            "rows::list_settings::infer_goal_direction",
            json!({ "kind": "projectGoalDirection", "target": 5 }),
            ok(json!("up")),
        ),
        case(
            "direction/reading-equal-to-the-target-keeps-the-previous-adev-595",
            "rows::list_settings::infer_goal_direction",
            json!({ "kind": "projectGoalDirection", "target": 5, "current": 5, "previous": "down" }),
            ok(json!("down")),
        ),
    ]
}

/// The text of `list-settings.json` (ADEV-528).
pub fn list_settings_fixture() -> Result<String, String> {
    render(
        list_settings_cases(),
        "crates/astrid-rules/src/rows/list_settings.rs",
        json!({
            "canonicalSource": "astrid-core crates/astrid-rules/src/rows/list_settings.rs — core-first (ADEV-528). The tabs, sections and rows of a list's settings, in iOS's order, with keys and kinds rather than English; each client draws them natively. Web asks with filtersAsTab false (its toolbar popover). The source offering is astrid-web hooks/use-project-sources.ts (ADEV-475) as data. With settingsFor \"project\" the same table answers for a project (ADEV-1686); oneSided is every tab, section, row and part only one of the two has, with the reason.",
            "oneSided": astrid_rules::rows::list_settings::one_sided(),
        }),
    )
}

/// Every core-owned fixture, by file name, with its text.
pub fn generate_all() -> Result<Vec<(&'static str, String)>, String> {
    Ok(vec![
        ("waiting.json", waiting_fixture()?),
        ("results.json", results_fixture()?),
        ("list-default-picks.json", list_default_picks_fixture()?),
        (
            "recently-completed-picks.json",
            recently_completed_picks_fixture()?,
        ),
        ("view-options.json", view_options_fixture()?),
        ("list-filter-options.json", list_filter_options_fixture()?),
        ("mention-candidates.json", mention_candidates_fixture()?),
        ("palette.json", palette_fixture()?),
        ("callout-placement.json", callout_placement_fixture()?),
        ("empty-art.json", empty_art_fixture()?),
        ("board-column-symbol.json", board_column_symbol_fixture()?),
        ("board.json", board_and_controls::board_fixture()?),
        ("statuses.json", board_and_controls::statuses_fixture()?),
        (
            "leading-control.json",
            board_and_controls::leading_control_fixture()?,
        ),
        ("editing.json", board_and_controls::editing_fixture()?),
        ("shortcuts.json", board_and_controls::shortcuts_fixture()?),
        (
            "empathy-art.json",
            board_and_controls::empathy_art_fixture()?,
        ),
        ("board-rows.json", board_rows_fixture()?),
        ("task-attention.json", task_attention_fixture()?),
        ("board-view.json", board_view_fixture()?),
        ("project-view.json", project_view_fixture()?),
        ("task-working.json", task_working_fixture()?),
        ("list-project-moves.json", list_project_moves_fixture()?),
        ("sidebar-projects.json", sidebar_projects_fixture()?),
        ("orchestration.json", orchestration_fixture()?),
        ("tradeoff.json", tradeoff_fixture()?),
        ("questions.json", questions_fixture()?),
        ("hand-back.json", hand_back_fixture()?),
        ("comment-attach-menu.json", comment_attach_menu_fixture()?),
        ("comment-access.json", comment_access_fixture()?),
        ("composer.json", composer_fixture()?),
        ("empty-state.json", empty_state_fixture()?),
        ("filtered-line.json", filtered_line_fixture()?),
        ("surface-header.json", surface_header_fixture()?),
        ("agents-connections.json", agents_connections_fixture()?),
        ("search.json", search_fixture()?),
        ("smart.json", text_fixtures::smart_fixture()?),
        (
            "task-identifiers.json",
            text_fixtures::task_identifiers_fixture()?,
        ),
        ("markdown.json", text_fixtures::markdown_fixture()?),
        ("decisions.json", text_fixtures::decisions_fixture()?),
        (
            "decision-grid.json",
            text_fixtures::decision_grid_fixture()?,
        ),
        ("permissions.json", permissions_fixture()?),
        ("list-settings.json", list_settings_fixture()?),
        ("selection.json", selection_fixture()?),
        ("row-swipe.json", row_swipe_fixture()?),
        ("list-opening.json", list_opening_fixture()?),
        ("live-updates.json", live_updates_fixture()?),
        ("astrid-reply.json", astrid_reply_fixture()?),
        ("personal-agents.json", personal_agents_fixture()?),
        ("status-filter.json", status_filter_fixture()?),
        ("assigned-by-filter.json", assigned_by_filter_fixture()?),
        (
            "my-tasks-include-assigned.json",
            my_tasks_include_assigned_fixture()?,
        ),
        ("project-people.json", project_people_fixture()?),
        ("filters.json", filters_fixture()?),
        ("manual-order.json", manual_order_fixture()?),
        ("my-tasks.json", my_tasks_fixture()?),
        ("reminders.json", reminders_fixture()?),
        ("repeating.json", repeating_fixture()?),
    ])
}

pub fn write_all(root: &Path) -> std::process::ExitCode {
    match generate_all() {
        Ok(fixtures) => {
            for (name, text) in fixtures {
                let path = root.join("contracts/fixtures").join(name);
                if let Err(error) = std::fs::write(&path, text) {
                    eprintln!("could not write {}: {error}", path.display());
                    return std::process::ExitCode::FAILURE;
                }
                println!("wrote contracts/fixtures/{name}");
            }
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

pub fn check_all(root: &Path) -> std::process::ExitCode {
    match generate_all() {
        Ok(fixtures) => {
            let mut stale = 0;
            for (name, text) in fixtures {
                let path = root.join("contracts/fixtures").join(name);
                match std::fs::read(&path) {
                    Ok(held) if super::same_fixture(text.as_bytes(), &held) => {
                        println!("ok  contracts/fixtures/{name}");
                    }
                    _ => {
                        eprintln!("STALE  contracts/fixtures/{name} — run `cargo xtask gen-core-contracts`");
                        stale += 1;
                    }
                }
            }
            if stale == 0 {
                std::process::ExitCode::SUCCESS
            } else {
                std::process::ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every fixture generated in this repository is listed as core-owned, or `check-contracts`
    /// reports it as ORPHANED because astrid-web does not generate it (red on main since aea2d63).
    #[test]
    fn every_fixture_core_generates_is_core_owned() {
        for (name, _) in generate_all().expect("every case answers as expected") {
            assert!(
                CORE_OWNED.contains(&name),
                "{name} is generated here but not in CORE_OWNED"
            );
        }
        assert!(
            CORE_OWNED.contains(&"repeat-summary-l10n.json"),
            "repeat-summary-l10n.json is written by astrid-rules' repeat_summary_l10n test, not web"
        );
    }

    /// ADEV-1799: the board and control rules are Rust's, so their fixtures are generated here, not
    /// copied from astrid-web.
    #[test]
    fn the_board_and_control_fixtures_are_generated_here_adev_1799() {
        let generated: Vec<&str> = generate_all()
            .expect("every case answers as expected")
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        for name in [
            "board.json",
            "statuses.json",
            "leading-control.json",
            "editing.json",
            "shortcuts.json",
            "empathy-art.json",
        ] {
            assert!(generated.contains(&name), "{name} is not generated here");
            assert!(CORE_OWNED.contains(&name), "{name} is not core-owned");
        }
    }

    /// ADEV-1798: the list rules are owned here, so their fixtures are generated here and
    /// `check-contracts` no longer compares them with astrid-web's.
    #[test]
    fn adev_1798_the_list_rule_fixtures_are_generated_here() {
        let generated = generate_all().expect("every case answers as expected");
        for name in [
            "filters.json",
            "manual-order.json",
            "my-tasks.json",
            "reminders.json",
            "repeating.json",
        ] {
            assert!(
                generated.iter().any(|(held, _)| *held == name),
                "{name} is not generated here"
            );
            assert!(CORE_OWNED.contains(&name), "{name} is not core-owned");
        }
    }

    /// The committed core-first fixtures are what the rules answer today — so `cargo test` fails
    /// on a rule change that was not regenerated, without anyone remembering a second command.
    #[test]
    fn the_core_owned_fixtures_are_current() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (name, text) in generate_all().expect("every case answers as expected") {
            let held = std::fs::read(root.join("contracts/fixtures").join(name))
                .unwrap_or_else(|_| panic!("contracts/fixtures/{name} is missing"));
            assert!(
                super::super::same_fixture(text.as_bytes(), &held),
                "contracts/fixtures/{name} is stale — run `cargo xtask gen-core-contracts`"
            );
        }
    }
}
