//! Replays `contracts/fixtures/hand-back.json` through the rules door (ADEV-399).
//!
//! A **core-first** fixture: generated here (`cargo xtask gen-core-contracts`) from
//! `astrid_rules::reply_hand_back`. astrid-web replays the same file, and astrid-ios's
//! `ReplyHandBack` asks the same rule through UniFFI.
//!
//! In every build, the browser's included: web's comment composer asks it client-side.

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/hand-back.json");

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
fn every_hand_back_case_answers_as_recorded_adev_399() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 10, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}
