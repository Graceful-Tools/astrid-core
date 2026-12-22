//! A task row's swipe actions (ADEV-1100): replays `contracts/fixtures/row-swipe.json`, generated
//! here by `cargo xtask gen-core-contracts`, through the stateless door. In every build, the
//! browser's included: web's phone and tablet rows ask it (ADEV-1089).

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

#[test]
fn a_list_row_has_one_trailing_delete_and_no_leading_action_adev_1100() {
    let answer = common::ask(json!({ "kind": "rowSwipe", "row": { "id": "t1" } }));
    assert_eq!(
        answer,
        json!({
            "leading": [],
            "trailing": [{
                "action": "delete",
                "tone": "destructive",
                "fullSwipePerforms": true,
                "labelKey": "actions.delete",
            }],
        })
    );
}

#[test]
fn the_delete_is_offered_only_where_plan_applies_it_adev_1100() {
    for row in [
        json!({ "id": "t1", "canEdit": false }),
        json!({ "id": "t1", "found": false }),
    ] {
        let answer = common::ask(json!({ "kind": "rowSwipe", "row": row }));
        assert_eq!(answer, json!({ "leading": [], "trailing": [] }), "{row}");
    }
}

#[test]
fn a_board_card_has_no_swipe_adev_1100() {
    let answer = common::ask(json!({
        "kind": "rowSwipe", "surface": "board", "row": { "id": "t1" },
    }));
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
