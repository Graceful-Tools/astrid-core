//! A task row's swipe actions (ADEV-1100, ADEV-1262): replays `contracts/fixtures/row-swipe.json`,
//! generated here by `cargo xtask gen-core-contracts`, through the stateless door. Not in the
//! browser build: web has no caller (ADEV-1264, ADEV-1794).

#![cfg(feature = "rules-shell")]

mod common;

use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../contracts/fixtures/row-swipe.json");

#[test]
fn every_row_swipe_case_answers_as_recorded_adev_1100() {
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
    common::no_failures("row-swipe.json", &failures);
}

/// A swipe that deletes was confused with the swipe that opens the sidebar, and tasks were lost.
#[test]
fn no_row_is_deleted_by_a_swipe_adev_1262() {
    for row in [
        json!({ "id": "t1" }),
        json!({ "id": "t1", "canEdit": true }),
        json!({ "id": "t1", "canEdit": false }),
        json!({ "id": "t1", "found": false }),
    ] {
        for surface in ["list", "board"] {
            let answer = common::ask(json!({
                "kind": "rowSwipe", "surface": surface, "row": row,
            }));
            assert_eq!(
                answer,
                json!({ "leading": [], "trailing": [] }),
                "{surface}: {row}"
            );
        }
    }
}

#[test]
fn a_surface_left_out_offers_nothing_either_adev_1262() {
    let answer = common::ask(json!({ "kind": "rowSwipe", "row": { "id": "t1" } }));
    assert_eq!(answer, json!({ "leading": [], "trailing": [] }));
}

#[test]
fn the_fixture_names_the_gesture_tokens_adev_1100() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert_eq!(
        fixture["thresholds"],
        json!({
            "minDistance": "gesture.swipe-min-distance",
            "commitDistance": "gesture.swipe-commit-distance",
            "commitPredicted": "gesture.swipe-commit-predicted",
        })
    );
}
