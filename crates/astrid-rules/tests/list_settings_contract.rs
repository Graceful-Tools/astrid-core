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

fn ask(request: serde_json::Value) -> serde_json::Value {
    let answer: serde_json::Value =
        serde_json::from_str(&astrid_rules::rules::run_json(&request.to_string()))
            .expect("the door answers JSON");
    assert_eq!(answer["ok"], true, "{request} is refused: {answer}");
    answer["value"].clone()
}

/// ADEV-1686: an editor of a project sees the list's tabs, with what only a list has left out.
#[test]
fn adev_1686_the_door_answers_for_a_project() {
    let layout = ask(serde_json::json!({
        "kind": "listSettings", "settingsFor": "project",
        "hasBoard": true, "canEditSettings": true, "filtersAsTab": true,
    }));
    let tabs: Vec<&str> = layout["tabs"]
        .as_array()
        .expect("tabs")
        .iter()
        .filter_map(|tab| tab["id"].as_str())
        .collect();
    assert_eq!(tabs, ["members", "admin", "projectAgents"]);
}

/// ADEV-1686: a request that does not say what it is for is a list's, as every client sends today.
#[test]
fn adev_1686_a_request_that_does_not_say_is_for_a_list() {
    for can_edit in [true, false] {
        let old = serde_json::json!({ "kind": "listSettings", "canEditSettings": can_edit });
        let mut named = old.clone();
        named["settingsFor"] = "list".into();
        assert_eq!(ask(old), ask(named));
    }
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
