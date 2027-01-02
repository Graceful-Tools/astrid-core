//! Replays `contracts/fixtures/board-view.json` through the rules door (ADEV-695).
//!
//! A **core-first** fixture, generated here (`cargo xtask gen-core-contracts`): the board shows
//! the cards the opened list's view would show, in its order, keeping Done's window and the float
//! of cards that need a person. Web replays the same file against the WebAssembly build.

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/board-view.json");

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
fn every_board_view_case_answers_as_recorded_adev_695() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 10, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}

/// Each filter, in-lists against a second list and a label, the sort and the two things the board
/// keeps for itself are all pinned: a file that dropped one would pass the replay above.
#[test]
fn the_fixture_covers_every_filter_and_the_two_exceptions_adev_695() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let names: Vec<&str> = fixture["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter_map(|case| case["name"].as_str())
        .collect();
    for needle in [
        "priority",
        "assignee",
        "second-regular-list",
        "label-list",
        "unknown",
        "sort",
        "manual",
        "nobody-placed",
        "no-saved-sort",
        "float",
        "completion",
    ] {
        assert!(names.iter().any(|name| name.contains(needle)), "{needle}");
    }
}
