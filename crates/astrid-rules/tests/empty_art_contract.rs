//! How wide Astrid is drawn beside an empty state's speech bubble (ADEV-1356): replays
//! `contracts/fixtures/empty-art.json`, generated here by `cargo xtask gen-core-contracts`,
//! through the stateless door. A `rules-shell` rule: web lays the same answer out in CSS from the
//! tokens.
#![cfg(feature = "rules-shell")]

mod common;

use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../contracts/fixtures/empty-art.json");

/// The side margins an empty state keeps on a phone, both together.
const MARGINS: f64 = 48.0;
/// Between the art and the bubble.
const GAP: f64 = 12.0;
/// The bubble's own, both sides together.
const PADDING: f64 = 32.0;

fn art(row_width: f64) -> f64 {
    common::ask(json!({ "kind": "emptyArt", "rowWidth": row_width }))["art"]
        .as_f64()
        .expect("art is a number")
}

#[test]
fn every_empty_art_case_answers_as_recorded_adev_1356() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 8, "the fixture lost its cases");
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
    common::no_failures("empty-art.json", &failures);
}

/// The report: at 375 the words had 123, and "zusammenzuarbeiten" is 178 wide at 17 semibold.
#[test]
fn the_longest_word_fits_the_bubble_on_every_phone_from_375_adev_1356() {
    const LONGEST_WORD: f64 = 178.0;
    for phone in [375.0, 390.0, 402.0, 430.0, 440.0] {
        let row = phone - MARGINS;
        let words = row - art(row) - GAP - PADDING;
        assert!(words >= LONGEST_WORD, "{phone}: {words}");
    }
}

#[test]
fn the_art_stays_between_its_two_sizes_and_never_shrinks_as_the_row_grows_adev_1356() {
    let mut last = 0.0;
    for row in 0..=1400 {
        let art = art(f64::from(row));
        assert!((96.0..=160.0).contains(&art), "{row}: {art}");
        assert!(art >= last, "{row}: {art} after {last}");
        last = art;
    }
    assert_eq!(last, 160.0);
}
