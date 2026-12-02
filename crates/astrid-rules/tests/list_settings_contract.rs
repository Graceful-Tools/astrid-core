//! Replays `contracts/fixtures/list-settings.json` through the rules door (ADEV-528).
//!
//! A **core-first** fixture: generated from this crate by `cargo xtask gen-core-contracts`, because
//! the layout is canonical here and the clients draw it. The xtask's own test fails when the file
//! is stale; this one fails when the door answers a recorded case differently.

#![cfg(feature = "rules-shell")]

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/list-settings.json");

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
fn adev_528_every_list_settings_case_answers_as_recorded() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 10, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}
