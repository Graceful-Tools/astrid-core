//! Replays `contracts/fixtures/status-filter.json` through the rules door (ADEV-993).
//!
//! A **core-first** fixture, generated here (`cargo xtask gen-core-contracts`) from web's own
//! test cases for `lib/status-filter.ts` (ADEV-397): a list's `filterHiddenStatuses` hides the
//! board columns it names, in the list view and on the board alike. Web replays the same file.

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/status-filter.json");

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
fn every_status_filter_case_answers_as_recorded_adev_993() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 9, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}

/// Each of web's rules is pinned, on both surfaces: a file that dropped one would pass the replay.
#[test]
fn the_fixture_covers_each_rule_and_the_board_adev_993() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let names: Vec<&str> = fixture["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter_map(|case| case["name"].as_str())
        .collect();
    for needle in [
        "nothing-hidden",
        "waiting-and-done",
        "inbox",
        "custom-state",
        "completed-task-is-done",
        "tolerantly",
        "junk",
        "completion",
        "board/",
    ] {
        assert!(names.iter().any(|name| name.contains(needle)), "{needle}");
    }
}
