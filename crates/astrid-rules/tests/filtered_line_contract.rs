//! Replays `contracts/fixtures/filtered-line.json` through the rules door (ADEV-1706).
//!
//! A **core-first** fixture, generated here (`cargo xtask gen-core-contracts`): the line under a
//! header that says which filters are on, and what its Clear does. In every build, the browser's
//! included.

use serde::Deserialize;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/filtered-line.json");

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

fn ask(request: &serde_json::Value) -> serde_json::Value {
    serde_json::from_str(&astrid_rules::rules::run_json(&request.to_string()))
        .expect("the door answers JSON")
}

#[test]
fn every_filtered_line_case_answers_as_recorded_adev_1706() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    assert!(fixture.cases.len() >= 50, "the fixture lost its cases");
    for case in fixture.cases {
        assert_eq!(ask(&case.request), case.answer, "{}", case.name);
    }
}

/// ADEV-1751: what a tap on Hide is told to remember, handed back, hides the same view, whichever
/// filters are on and whether it is drawn as a list or a board.
#[test]
fn what_hide_remembers_hides_the_line_adev_1751() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let mut asked = 0;
    for case in fixture.cases {
        let Some(hide) = ask(&case.request)["value"].get("hide").cloned() else {
            continue;
        };
        let mut request = case.request.clone();
        request["kind"] = "filteredLineHidden".into();
        request["hidden"] = hide["remember"].clone();
        assert_eq!(
            ask(&request)["value"],
            serde_json::json!({ "hidden": true, "remember": hide["remember"] }),
            "{}",
            case.name
        );
        asked += 1;
    }
    assert!(asked >= 20, "the fixture's lines lost their Hide");
}

/// ADEV-1751: a filter taken off and added again is an added filter, so it brings the line back.
#[test]
fn a_filter_taken_off_is_forgotten_adev_1751() {
    let both = serde_json::json!({
        "id": "l1", "name": "Work", "filterDueDate": "today", "filterPriority": "2",
    });
    let one = serde_json::json!({ "id": "l1", "name": "Work", "filterPriority": "2" });
    let mut remembered = serde_json::json!(["filterDueDate=today", "filterPriority=2"]);
    for (list, hidden) in [(&both, true), (&one, true), (&both, false)] {
        let answer = ask(&serde_json::json!({
            "kind": "filteredLineHidden", "list": list, "hidden": remembered,
        }));
        assert_eq!(answer["value"]["hidden"], hidden, "{list}: {answer}");
        remembered = answer["value"]["remember"].clone();
    }
}
