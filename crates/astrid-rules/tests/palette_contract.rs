//! What the command palette finds besides commands (ADEV-1690): replays
//! `contracts/fixtures/palette.json`, generated here by `cargo xtask gen-core-contracts`, through
//! the stateless door. Not in the browser build (ADEV-1794).

#![cfg(feature = "rules-shell")]

mod common;

use serde_json::Value;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/palette.json");

#[test]
fn every_palette_case_answers_as_recorded_adev_1690() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 5, "the fixture lost its cases");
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
    common::no_failures("palette.json", &failures);
}
