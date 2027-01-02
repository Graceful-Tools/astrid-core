//! Personal agents (ADEV-1376): replays `contracts/fixtures/personal-agents.json`, generated here by
//! `cargo xtask gen-core-contracts`, through the stateless door. Not in the browser build
//! (ADEV-1794). What must hold for any list and any person is in `properties.rs`.

#![cfg(feature = "rules-shell")]

mod common;

use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../contracts/fixtures/personal-agents.json");

#[test]
fn every_personal_agent_case_answers_as_recorded_adev_1376() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 30, "the fixture lost its cases");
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
    common::no_failures("personal-agents.json", &failures);
}

/// A server that sends `null`, or leaves the setting out, has not opened the agent to anybody.
#[test]
fn a_missing_setting_is_only_me_adev_1376() {
    let list = json!({
        "ownerId": "dana",
        "listMembers": [{ "userId": "cathy", "role": "admin" }],
    });
    for agent in [
        json!({ "id": "a", "ownerId": "jon" }),
        json!({ "id": "a", "ownerId": "jon", "workFrom": null, "kind": null }),
        json!({ "id": "a", "ownerId": "jon", "workFrom": "EVERYONEONLIST" }),
    ] {
        let answer = common::ask(json!({
            "kind": "mayGiveWork", "actorId": "cathy", "agent": agent, "list": list,
        }));
        assert_eq!(answer["allowed"], json!(false), "{agent}");
        assert_eq!(answer["reason"]["code"], json!("ownerOnly"), "{agent}");
    }
}

/// Two agents that would both be "Jon's Claude" never read the same when the owners differ.
#[test]
fn two_owners_never_share_a_default_name_adev_1376() {
    let people = json!([
        { "id": "a", "name": "Jon Paris", "email": "a@example.com" },
        { "id": "b", "name": "Jon Paris", "email": "b@example.com" },
        { "id": "c", "name": "Jon", "email": "c@example.com" },
    ]);
    let mut names: Vec<String> = ["a", "b", "c"]
        .iter()
        .map(|owner| {
            common::ask(json!({
                "kind": "personalAgentName", "people": people,
                "agent": { "id": "x", "ownerId": owner, "kind": "claude" },
            }))
            .to_string()
        })
        .collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 3, "{names:?}");
}
