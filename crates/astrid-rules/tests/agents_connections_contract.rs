//! Replays `contracts/fixtures/agents-connections.json` through the rules door (ADEV-441).
//!
//! A **core-first** fixture: generated here (`cargo xtask gen-core-contracts`) from
//! `astrid_rules::agent_connections`. astrid-web replays the same file, and the native apps ask
//! the same rules through UniFFI.
//!
//! In every build, the browser's included: web's settings page asks it client-side. Only
//! `agentNotConnected` is web's server's question, so the browser build leaves it out (ADEV-1794).

mod common;

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/agents-connections.json");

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

#[test]
fn every_agents_connections_case_answers_as_recorded_adev_441() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 20, "the fixture lost its cases");
    for case in fixture.cases {
        if !common::in_this_build(&case.request) {
            continue;
        }
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}
