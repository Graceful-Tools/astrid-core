//! Replays `contracts/fixtures/assigned-by-filter.json` through the rules door (ADEV-1742): the
//! "Assigned by" filter reads who gave a task to its assignee, not who created it.

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/assigned-by-filter.json");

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
fn every_case_answers_as_recorded_adev_1742() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 7, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}
