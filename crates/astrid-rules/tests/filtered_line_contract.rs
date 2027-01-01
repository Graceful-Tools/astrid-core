//! Replays `contracts/fixtures/filtered-line.json` through the rules door (ADEV-1706).
//!
//! A **core-first** fixture, generated here (`cargo xtask gen-core-contracts`): the line under a
//! header that says which filters are on, and what its Clear does. In every build, the browser's
//! included.

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/filtered-line.json");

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
fn every_filtered_line_case_answers_as_recorded_adev_1706() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 30, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}
