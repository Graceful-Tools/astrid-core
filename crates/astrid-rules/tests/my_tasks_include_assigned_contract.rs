//! Replays `contracts/fixtures/my-tasks-include-assigned.json` through the rules door (ADEV-1731):
//! My Tasks' "Assigned to me by others", which gets past the date filter and nothing else.

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/my-tasks-include-assigned.json");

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
fn every_case_answers_as_recorded_adev_1731() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 8, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}
