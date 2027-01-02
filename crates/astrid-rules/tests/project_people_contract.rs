//! The people in a project (ADEV-1579): replays `contracts/fixtures/project-people.json`, generated
//! here by `cargo xtask gen-core-contracts`, through the stateless door. The browser build answers
//! all but `projectPeople` (ADEV-1794). What must hold for any project and any person is in
//! `properties.rs`.

mod common;

use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../contracts/fixtures/project-people.json");

fn cases() -> Vec<Value> {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    fixture["cases"].as_array().expect("cases").clone()
}

#[test]
fn every_project_people_case_answers_as_recorded_adev_1579() {
    let failures: Vec<String> = cases()
        .iter()
        .filter(|case| common::in_this_build(&case["request"]))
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
    common::no_failures("project-people.json", &failures);
}

/// Every row of the spec's matrix that a pure rule decides is still in the fixture. The rest are the
/// server's (S) and the apps' (E) to test; M4 to M7 are in `list-project-moves.json`.
#[test]
fn the_fixture_covers_the_matrix_adev_1579() {
    let names: Vec<String> = cases()
        .iter()
        .map(|case| case["name"].as_str().expect("a name").to_string())
        .collect();
    for row in [
        "A1", "A2", "A6", "A7", "A8", "A9", "A10", "A11", "A13", "A14", "A15", "B1", "B2", "B3",
        "B6", "B7", "R1", "R2", "R3", "R4", "R6", "R8", "L1", "L2", "L3", "L5", "L6", "L8", "L10",
        "M1", "M2", "M3", "M8", "H1", "H2",
    ] {
        assert!(
            names
                .iter()
                .any(|name| name.starts_with(&format!("{row}/"))),
            "the fixture lost row {row}"
        );
    }
}

/// A role this build does not know is refused rather than read as one it does, and nobody can be
/// made a second owner.
#[test]
fn only_member_and_admin_can_be_given_adev_1579() {
    for role in ["owner", "viewer", "ADMIN", ""] {
        let request = json!({
            "kind": "projectPeopleChange", "userId": "po",
            "project": { "ownerId": "po", "members": [{ "userId": "pm", "role": "member" }] },
            "change": { "action": "setRole", "personId": "pm", "role": role },
        });
        let reply: Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(reply["ok"], json!(false), "{role}: {reply}");
    }
}
