//! When the live-updates connection closes, and what is asked on return (ADEV-1673): replays
//! `contracts/fixtures/live-updates.json`, generated here by `cargo xtask gen-core-contracts`,
//! through the stateless door. Not in the browser build (ADEV-1794).

#![cfg(feature = "rules-shell")]

mod common;

use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../contracts/fixtures/live-updates.json");

#[test]
fn every_live_updates_case_answers_as_recorded_adev_1673() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 18, "the fixture lost its cases");
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let ours = common::ask(case["request"].clone());
            (ours != case["answer"]["value"]).then(|| {
                format!(
                    "{}: fixture {}, core {ours}",
                    case["name"], case["answer"]["value"]
                )
            })
        })
        .collect();
    common::no_failures("live-updates.json", &failures);
}

/// The numbers Jon approved (ADEV-1426), and the server's own replay window.
#[test]
fn the_fixture_names_the_limits_adev_1673() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert_eq!(
        fixture["limits"],
        json!({
            "hiddenCloseSecs": 300,
            "untouchedCloseSecs": 1800,
            "replaySecs": 900,
            "overlapSecs": 30,
        })
    );
}
