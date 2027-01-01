//! Which view a chosen list opens in (ADEV-1240): replays `contracts/fixtures/list-opening.json`,
//! generated here by `cargo xtask gen-core-contracts`, through the stateless door. In every build,
//! the browser's included: web asks it each time a list is chosen.

mod common;

use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../contracts/fixtures/list-opening.json");

fn view(request: Value) -> Value {
    common::ask(request)["view"].clone()
}

#[test]
fn every_list_opening_case_answers_as_recorded_adev_1240() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 7, "the fixture lost its cases");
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
    common::no_failures("list-opening.json", &failures);
}

/// ADEV-1690: what a project is said to open in is what `projectView` draws, whatever is saved.
#[test]
fn a_project_opens_in_the_view_project_view_draws_adev_1690() {
    for wide in [false, true] {
        for saved in [Value::Null, json!("list"), json!("board")] {
            let drawn = common::ask(json!({
                "kind": "projectView", "projectId": "p1", "wide": wide, "viewMode": saved,
                "lists": [{ "id": "l1", "name": "Web", "projectId": "p1" }], "tasks": [],
                "view": { "id": "v", "name": "v" },
                "now": "2026-12-08T12:00:00.000Z", "utcOffsetSeconds": 0,
            }))["viewMode"]
                .clone();
            let opens = view(json!({
                "kind": "listOpening", "openingFor": "project", "wide": wide, "savedView": saved,
            }));
            assert_eq!(opens, drawn, "wide {wide}, saved {saved}");
        }
    }
}

#[test]
fn a_tablet_on_its_side_opens_the_board_as_it_does_upright_adev_1240() {
    for wide in [false, true] {
        let answer = view(json!({
            "kind": "listOpening", "hasBoard": true, "wide": wide, "touch": true,
        }));
        assert_eq!(answer, json!("board"), "wide: {wide}");
    }
}

#[test]
fn a_wide_window_with_a_mouse_keeps_the_view_last_used_adev_1240() {
    let answer = view(json!({
        "kind": "listOpening", "hasBoard": true, "wide": true, "touch": false,
    }));
    assert_eq!(answer, json!("keep"));
}
