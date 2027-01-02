//! Replays `contracts/fixtures/project-view.json` through the rules door (ADEV-709).
//!
//! A **core-first** fixture, generated here (`cargo xtask gen-core-contracts`): a project opens like
//! a list whose tasks are the tasks of its lists. Every platform replays the same file.

mod common;

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/project-view.json");

#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    request: serde_json::Value,
    answer: serde_json::Value,
}

#[test]
fn every_project_view_case_answers_as_recorded_adev_709() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 10, "the fixture lost its cases");
    for case in fixture.cases {
        if !common::in_this_build(&case.request) {
            continue;
        }
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}

#[test]
fn the_fixture_covers_groups_chips_one_list_new_tasks_and_drops_adev_709() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let names: Vec<&str> = fixture["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter_map(|case| case["name"].as_str())
        .collect();
    for needle in [
        "sorted-by-list",
        "phone",
        "cannot-see",
        "in-lists",
        "one-list",
        "new-task/in-a-group",
        "new-task/filtered",
        "new-task/otherwise",
        "no-longer-among",
        "drop/in-a-group",
        "drop/flat-board-another",
        "drop/flat-board-within",
    ] {
        assert!(names.iter().any(|name| name.contains(needle)), "{needle}");
    }
}
