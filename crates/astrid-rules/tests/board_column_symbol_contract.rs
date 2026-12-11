//! Which symbol leads a board column's header (ADEV-512, register row DS41).
//!
//! `contracts/fixtures/board-column-symbol.json` is generated here by `cargo xtask
//! gen-core-contracts`: each case sends a column's id and kind through the rules door and records
//! the answer. Web (`lib/board-column-symbol.ts`) and iOS (`BoardColumnSymbol.forColumn`) read the
//! same rule instead of keeping a table each.

use astrid_rules::board::{board_column_symbol, BoardColumnSymbol, ColumnKind};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/board-column-symbol.json");

fn cases() -> Vec<Value> {
    let raw: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    raw["cases"].as_array().expect("cases").clone()
}

#[test]
fn the_fixture_covers_every_symbol_and_a_custom_column() {
    let answers: Vec<Value> = cases()
        .iter()
        .map(|case| case["answer"]["value"].clone())
        .collect();
    for symbol in [
        "ideas", "ready", "doing", "waiting", "testing", "results", "done",
    ] {
        assert!(
            answers.contains(&Value::from(symbol)),
            "no case for {symbol}"
        );
    }
    assert!(answers.contains(&Value::Null), "no custom-column case");
}

#[test]
fn the_rule_answers_every_fixture_case_adev_512() {
    for case in cases() {
        let request = &case["request"];
        let kind: ColumnKind =
            serde_json::from_value(request["columnKind"].clone()).expect("a column kind");
        let got = board_column_symbol(
            request["id"].as_str().expect("id"),
            kind,
            request["name"].as_str(),
        );
        let want = match case["answer"]["value"].as_str() {
            None => None,
            Some("ideas") => Some(BoardColumnSymbol::Ideas),
            Some("ready") => Some(BoardColumnSymbol::Ready),
            Some("doing") => Some(BoardColumnSymbol::Doing),
            Some("waiting") => Some(BoardColumnSymbol::Waiting),
            Some("testing") => Some(BoardColumnSymbol::Testing),
            Some("results") => Some(BoardColumnSymbol::Results),
            Some("done") => Some(BoardColumnSymbol::Done),
            Some(other) => panic!("unknown symbol {other}"),
        };
        assert_eq!(got, want, "{}", case["name"]);
    }
}

#[test]
fn the_door_answers_every_fixture_case_adev_512() {
    for case in cases() {
        let answer: Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&case["request"].to_string()))
                .expect("the door answers JSON");
        assert_eq!(answer, case["answer"], "{}", case["name"]);
    }
}
