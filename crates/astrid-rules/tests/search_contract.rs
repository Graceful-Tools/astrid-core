//! The search-query parser answers what `search.json` records.
//!
//! `contracts/fixtures/search.json` is generated here (ADEV-305; it was generated from web's
//! `lib/search-query-parser.ts`, now deleted) over a set of queries — every alias, the quoting
//! rule, the identifier shape, the unknown-key fallback. Each is parsed here and compared as
//! JSON, field for field, so a grammar change that was not regenerated fails.

use astrid_rules::parse::search;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/search.json");

#[derive(serde::Deserialize)]
struct Fixture {
    priority_numbers: std::collections::BTreeMap<String, i64>,
    queries: Vec<Case>,
}

#[derive(serde::Deserialize)]
struct Case {
    query: String,
    parsed: serde_json::Value,
    is_empty: bool,
}

#[test]
fn every_query_parses_as_web_parses_it() {
    let fixture: Fixture = serde_json::from_str(
        &FIXTURE
            .replace("\"priorityNumbers\"", "\"priority_numbers\"")
            .replace("\"isEmpty\"", "\"is_empty\""),
    )
    .expect("the fixture parses");
    assert!(fixture.queries.len() >= 30);

    for case in &fixture.queries {
        let parsed = search::parse(&case.query);
        let ours = serde_json::to_value(&parsed).expect("serialises");
        assert_eq!(ours, case.parsed, "query {:?}", case.query);
        assert_eq!(
            parsed.is_empty(),
            case.is_empty,
            "query {:?}: is_empty",
            case.query
        );
    }

    for (word, number) in &fixture.priority_numbers {
        assert_eq!(search::priority_to_number(word), *number, "priority {word}");
    }
}

/// The rules door (`searchParse`) — what astrid-web's server calls through WebAssembly — answers
/// every fixture query exactly as web does: the parse field for field, and `isEmpty` beside it.
#[test]
#[cfg(feature = "rules-shell")]
fn the_rules_door_answers_every_query_as_web_does() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("the fixture parses");
    let queries = fixture["queries"].as_array().expect("queries");
    assert!(queries.len() >= 30);

    for case in queries {
        let request = serde_json::json!({ "kind": "searchParse", "query": case["query"] });
        let reply: serde_json::Value =
            serde_json::from_str(&astrid_rules::rules::run_json(&request.to_string()))
                .expect("the door answers JSON");
        assert_eq!(reply["ok"], true, "query {}", case["query"]);
        let mut expected = case["parsed"].clone();
        expected["isEmpty"] = case["isEmpty"].clone();
        assert_eq!(reply["value"], expected, "query {}", case["query"]);
    }
}
