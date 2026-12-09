//! Replays `contracts/fixtures/comment-attach-menu.json` through the rules door (ADEV-755).
//!
//! A **core-first** fixture, generated here (`cargo xtask gen-core-contracts`): the entries under
//! the comment bar's paperclip, and their order. In every build, the browser's included.

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/comment-attach-menu.json");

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
fn every_comment_attach_menu_case_answers_as_recorded_adev_755() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 6, "the fixture lost its cases");
    for case in fixture.cases {
        let answer: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case.request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case.answer, "{}", case.name);
    }
}
