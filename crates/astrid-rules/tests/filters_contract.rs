//! A list filters and sorts as `contracts/fixtures/filters.json` says.
//!
//! The fixture is core-first since ADEV-1798: `cargo xtask gen-core-contracts` writes it from
//! `crates/xtask/src/filters_cases.json`, whose cases and answers are astrid-web's last export —
//! the due-date filter, the completion filter and the sort, at a pinned clock in UTC. Each case
//! here runs through the core at the same instant with a zero offset.
//!
//! Nothing is disputed: D7 and D33–D36 were, until astrid-web adopted iOS's answers (AWTD-1583),
//! and those cases are ordinary ones now.

mod common;

use std::collections::BTreeMap;

use astrid_rules::model::{date, RecentlyCompletedWindow, Task};
use jiff::Timestamp;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/filters.json");

struct Fixture {
    raw: Value,
    now: Timestamp,
    due_tasks: BTreeMap<String, Task>,
    completion_tasks: BTreeMap<String, Task>,
    sort_tasks: Vec<Task>,
}

fn table(value: &Value) -> BTreeMap<String, Task> {
    value
        .as_array()
        .expect("a task table")
        .iter()
        .map(|t| {
            let task: Task = serde_json::from_value(t.clone()).expect("a task decodes");
            (task.id.clone(), task)
        })
        .collect()
}

fn load() -> Fixture {
    let raw: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    // The windows travel to the door as the fixture's own JSON, so nothing here decodes them —
    // but they must still BE decodable, or every completion case would quietly fall back to the
    // default window and agree with web for the wrong reason.
    for (name, window) in raw["windows"].as_object().expect("windows") {
        serde_json::from_value::<Option<RecentlyCompletedWindow>>(window.clone())
            .unwrap_or_else(|error| panic!("the window {name} does not decode: {error}"));
    }
    Fixture {
        now: date::parse(raw["now"].as_str().unwrap()).expect("now"),
        due_tasks: table(&raw["dueTasks"]),
        completion_tasks: table(&raw["completionTasks"]),
        sort_tasks: serde_json::from_value(raw["sortTasks"].clone()).expect("sort tasks"),
        raw,
    }
}

/// The core's answer to one case, in the fixture's terms.
///
/// Through the stateless door (task `c2109ff8`), as one `rows` request per case, rather than by
/// calling `matches_due_date` / `should_show_completed` / `sort_by_setting` directly. The door is
/// what web and the VS Code extension can reach, and a fixture that only ever exercised the Rust
/// functions could stay green while the door answered differently — or, as it did until this
/// task, while the door could not answer at all.
///
/// Each case becomes a one-list request whose saved filters are the case's own, with the filters
/// it does not vary neutralised: a `due/` case sets `filterCompletion: "all"` so a completed task
/// in the due table is not hidden before its due date is ever consulted, and a `completion/` case
/// leaves the due filter unset, which is "all".
fn answer(f: &Fixture, case: &Value) -> Value {
    let id = case["id"].as_str().unwrap();
    if id.starts_with("due/") {
        let task = &f.due_tasks[case["task"].as_str().unwrap()];
        let shown = ids(
            &f.now,
            serde_json::json!({
                "id": "l",
                "filterDueDate": case["filter"],
                "filterCompletion": "all",
            }),
            &[task],
        );
        Value::Bool(shown.iter().any(|kept| kept == &task.id))
    } else if id.starts_with("completion/") {
        let task = &f.completion_tasks[case["task"].as_str().unwrap()];
        let now = date::parse(case["now"].as_str().unwrap()).expect("now");
        let shown = ids(
            &now,
            serde_json::json!({
                "id": "l",
                "filterCompletion": case["mode"],
                "recentlyCompletedWindow": f.raw["windows"][case["window"].as_str().unwrap()],
            }),
            &[task],
        );
        Value::Bool(shown.iter().any(|kept| kept == &task.id))
    } else if id.starts_with("sort/") {
        let tasks: Vec<&Task> = f.sort_tasks.iter().collect();
        Value::from(ids(
            &f.now,
            serde_json::json!({
                "id": "l",
                "sortBy": case["sortBy"],
                "manualSortOrder": case["manualOrder"],
                "filterCompletion": "all",
            }),
            &tasks,
        ))
    } else {
        panic!("unknown case kind {id}")
    }
}

/// One `rows` request: the list shape, the tasks, ids back. Zero offset throughout — the fixture
/// is generated in UTC.
fn ids(now: &Timestamp, list: Value, tasks: &[&Task]) -> Vec<String> {
    let answered = common::ask(serde_json::json!({
        "kind": "rows",
        "now": date::format(*now),
        "list": list,
        "tasks": tasks.iter().map(|task| serde_json::to_value(task).expect("a task")).collect::<Vec<_>>(),
        "idsOnly": true,
    }));
    serde_json::from_value(answered["ids"].clone()).expect("ids")
}

#[test]
fn every_case_answers_as_the_fixture_says() {
    let f = load();
    let cases = f.raw["cases"].as_array().unwrap();
    assert!(cases.len() >= 500);
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let ours = answer(&f, case);
            (ours != case["shown"])
                .then(|| format!("{}: fixture {}, core {ours}", case["id"], case["shown"]))
        })
        .collect();
    common::no_failures("filters.json", &failures);
}
