//! Who answers a chat message as Astrid (ADEV-1292): replays `contracts/fixtures/astrid-reply.json`,
//! generated here by `cargo xtask gen-core-contracts`, through the stateless door. In every build,
//! the browser's included: web asks it after each message it sends.

mod common;

use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../contracts/fixtures/astrid-reply.json");

fn responder(request: Value) -> Value {
    common::ask(request)["responder"].clone()
}

#[test]
fn every_astrid_reply_case_answers_as_recorded_adev_1292() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 15, "the fixture lost its cases");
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
    common::no_failures("astrid-reply.json", &failures);
}

/// Answering people who are talking to each other is worse than staying quiet.
#[test]
fn a_list_message_without_a_mention_asks_nobody_adev_1292() {
    for available in [false, true] {
        let answer = responder(json!({
            "kind": "astridReply", "content": "morning all", "listId": "list-1",
            "onDeviceChosen": available, "onDeviceAvailable": available,
        }));
        assert_eq!(answer, json!("nobody"), "on-device model: {available}");
    }
}

/// Every id a client has for My Tasks is the same conversation.
#[test]
fn my_tasks_is_hers_under_every_id_a_client_uses_for_it_adev_1292() {
    for list_id in [json!(null), json!("my-tasks"), json!("virtual:my-tasks")] {
        let answer = responder(json!({
            "kind": "astridReply", "content": "what is due today?", "listId": list_id,
        }));
        assert_eq!(answer, json!("server"), "listId {list_id}");
    }
}
