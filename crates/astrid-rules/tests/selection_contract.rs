//! Bulk edit by extending the selection (ADEV-696): replays `contracts/fixtures/selection.json`,
//! generated here by `cargo xtask gen-core-contracts`, through the stateless door.

mod common;

use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../contracts/fixtures/selection.json");

#[test]
fn every_case_answers_as_the_fixture_recorded() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 30, "{} cases", cases.len());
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
    common::no_failures("selection.json", &failures);
}

#[test]
fn the_fixture_names_the_gestures_a_shell_binds() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let names: Vec<&str> = fixture["gestures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|gesture| gesture["gesture"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["click", "extend", "toggle", "clear"]);
}

#[test]
fn the_skip_notice_groups_by_reason() {
    let answer = common::ask(json!({
        "kind": "selectionPlan",
        "action": { "kind": "setPriority" },
        "targets": [
            { "id": "a", "canEdit": false },
            { "id": "b", "canEdit": false },
            { "id": "c", "found": false },
            { "id": "d" },
        ],
    }));
    assert_eq!(answer["applied"], json!(["d"]));
    assert_eq!(answer["notice"]["skipped"], json!(3));
    assert_eq!(
        answer["notice"]["reasons"],
        json!([
            { "reason": "cannotEdit", "count": 2 },
            { "reason": "notFound", "count": 1 },
        ])
    );
}

#[test]
fn nothing_skipped_means_no_notice() {
    let answer = common::ask(json!({
        "kind": "selectionPlan",
        "action": { "kind": "complete" },
        "targets": [{ "id": "a" }],
    }));
    assert!(answer["notice"].is_null());
}
