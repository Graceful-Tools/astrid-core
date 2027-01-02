//! Replays `contracts/fixtures/task-attention.json` through the rules door (ADEV-514).
//!
//! A **core-first** fixture: generated here (`cargo xtask gen-core-contracts`), with the
//! expectations written from astrid-web's `lib/task-attention.ts` (`taskAttention`,
//! `floatAttentionFirst`), so web can replay the same file against its TypeScript and the native
//! clients against the same door.

#![cfg(feature = "rules-shell")]

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/task-attention.json");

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
fn every_task_attention_case_answers_as_recorded_adev_514() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 10, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}

/// Both halves are locked: who needs a person, and where that card sits. A file that dropped
/// either would pass the replay above while leaving that half to the clients' own copies.
#[test]
fn the_fixture_covers_the_row_and_the_float_adev_514() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let names: Vec<&str> = fixture["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter_map(|case| case["name"].as_str())
        .collect();
    assert!(names.iter().any(|name| name.starts_with("attention/")));
    assert!(names.iter().any(|name| name.starts_with("float/")));
    for needle in ["completed", "status", "unknown", "missing-time", "ties"] {
        assert!(names.iter().any(|name| name.contains(needle)), "{needle}");
    }
}
