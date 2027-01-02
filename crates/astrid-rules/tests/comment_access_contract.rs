//! Replays `contracts/fixtures/comment-access.json` through the rules door (ADEV-1022).
//!
//! A **core-first** fixture, generated here (`cargo xtask gen-core-contracts`): who may edit and
//! delete a comment. Not in the browser build (ADEV-1794).

#![cfg(feature = "rules-shell")]

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/comment-access.json");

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
fn every_comment_access_case_answers_as_recorded_adev_1022() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 8, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}
