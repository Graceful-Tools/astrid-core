//! ADEV-1189: the time, repeat and list pickers' rows, asked through the rules door.
//!
//! Web cannot reach the App door's `dueDateOptions`, `repeatOptions` and `listPicks` (they need an
//! `App`), so the same answers come through `rules::run_json` — the function the WebAssembly build
//! exports as `runJson` — computed from the request alone. Each answer here is the one the App door
//! gives for the same task (`dispatch/tests/tasks.rs`, `pickers_as_ios_tests.rs`).

use serde_json::{json, Value};

fn ask(request: Value) -> Value {
    serde_json::from_str(&astrid_rules::rules::run_json(&request.to_string()))
        .expect("the door answers JSON")
}

fn data(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["value"]
}

#[test]
fn adev_1189_the_door_lists_the_three_picker_rules() {
    let kinds = astrid_rules::rules::kinds();
    for kind in ["dueDateOptions", "repeatOptions", "listPicks"] {
        assert!(kinds.iter().any(|k| k == kind), "{kind} is not a rule");
    }
}

/// A person in California (UTC-7) at 22:00 on the 7th, with nothing due: four dates and four times.
#[test]
fn adev_1189_due_date_options_offer_iosss_four_dates_and_four_times() {
    let answer = ask(json!({
        "kind": "dueDateOptions",
        "now": "2026-09-08T05:00:00Z",
        "utcOffsetMinutes": -420,
    }));
    let options = data(&answer);
    assert_eq!(options["isAllDay"], json!(false));
    assert_eq!(options["dueDateTime"], Value::Null);

    let dates = options["dates"].as_array().expect("dates");
    let keys: Vec<(&str, i64, &str)> = dates
        .iter()
        .map(|d| {
            (
                d["titleKey"].as_str().unwrap(),
                d["daysFromToday"].as_i64().unwrap(),
                d["dueDateTime"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        keys,
        vec![
            ("picker.today", 0, "2026-09-07T00:00:00Z"),
            ("picker.tomorrow", 1, "2026-09-08T00:00:00Z"),
            ("picker.in_3_days", 3, "2026-09-10T00:00:00Z"),
            ("picker.next_week", 7, "2026-09-14T00:00:00Z"),
        ]
    );
    assert!(dates.iter().all(|d| d["isAllDay"] == json!(true)));

    let times = options["times"].as_array().expect("times");
    let hours: Vec<(&str, i64)> = times
        .iter()
        .map(|t| (t["titleKey"].as_str().unwrap(), t["hour"].as_i64().unwrap()))
        .collect();
    assert_eq!(
        hours,
        vec![
            ("picker.morning", 9),
            ("picker.afternoon", 14),
            ("picker.evening", 18),
            ("picker.night", 21),
        ]
    );
    // No date yet, so the hour goes on today (the 7th, where the person is): 09:00 at -07:00.
    assert_eq!(times[0]["dueDateTime"], json!("2026-09-07T16:00:00Z"));
    assert!(times.iter().all(|t| t["isSelected"] == json!(false)));
}

/// A timed task due tomorrow 14:00 local ticks Tomorrow and Afternoon, and a time keeps its day.
#[test]
fn adev_1189_due_date_options_tick_the_tasks_own_date_and_hour() {
    let answer = ask(json!({
        "kind": "dueDateOptions",
        "dueDateTime": "2026-09-08T21:00:00Z",
        "isAllDay": false,
        "now": "2026-09-08T05:00:00Z",
        "utcOffsetMinutes": -420,
    }));
    let options = data(&answer);
    let ticked: Vec<&str> = options["dates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["isSelected"] == json!(true))
        .map(|d| d["titleKey"].as_str().unwrap())
        .collect();
    assert_eq!(ticked, vec!["picker.tomorrow"]);
    let times = options["times"].as_array().unwrap();
    let ticked: Vec<&str> = times
        .iter()
        .filter(|t| t["isSelected"] == json!(true))
        .map(|t| t["titleKey"].as_str().unwrap())
        .collect();
    assert_eq!(ticked, vec!["picker.afternoon"]);
    // Morning goes on the task's own day (the 8th): 09:00 local is 16:00Z.
    assert_eq!(times[0]["dueDateTime"], json!("2026-09-08T16:00:00Z"));
}

/// An all-day task has no time to tick, and its times go on its calendar date, not the local
/// reading of its UTC midnight (which is the day before west of UTC).
#[test]
fn adev_1189_an_all_day_task_ticks_no_time_and_keeps_its_calendar_day() {
    let answer = ask(json!({
        "kind": "dueDateOptions",
        "dueDateTime": "2026-12-25T00:00:00Z",
        "isAllDay": true,
        "now": "2026-12-01T18:00:00Z",
        "utcOffsetMinutes": -420,
    }));
    let options = data(&answer);
    assert_eq!(options["isAllDay"], json!(true));
    let times = options["times"].as_array().unwrap();
    assert!(times.iter().all(|t| t["isSelected"] == json!(false)));
    // 14:00 on the 25th at -07:00.
    assert_eq!(times[1]["dueDateTime"], json!("2026-12-25T21:00:00Z"));
}

#[test]
fn adev_1189_due_date_options_refuse_an_impossible_offset() {
    let answer = ask(json!({
        "kind": "dueDateOptions",
        "now": "2026-09-08T05:00:00Z",
        "utcOffsetMinutes": 99999,
    }));
    assert_eq!(answer["ok"], json!(false), "{answer}");
}

#[test]
fn adev_1189_repeat_options_name_the_presets_and_describe_the_repeat() {
    let answer = ask(json!({ "kind": "repeatOptions" }));
    let options = data(&answer);
    let presets: Vec<(&str, &str, bool)> = options["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["value"].as_str().unwrap(),
                p["titleKey"].as_str().unwrap(),
                p["isSelected"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        presets,
        vec![
            ("never", "repeating.one_time_only", true),
            ("daily", "repeating.daily", false),
            ("weekly", "repeating.weekly", false),
            ("monthly", "repeating.monthly", false),
            ("yearly", "repeating.yearly", false),
            ("custom", "repeating.custom", false),
        ]
    );
    assert_eq!(options["summary"], json!([]));

    let weekly = ask(json!({ "kind": "repeatOptions", "repeating": "weekly" }));
    let weekly = data(&weekly);
    assert_eq!(weekly["repeating"], json!("weekly"));
    let ticked: Vec<&str> = weekly["presets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["isSelected"] == json!(true))
        .map(|p| p["value"].as_str().unwrap())
        .collect();
    assert_eq!(ticked, vec!["weekly"]);
    assert_eq!(weekly["summary"][0]["key"], json!("repeating.weekly"));
}

fn lists() -> Value {
    json!([
        { "id": "l-b", "name": "Garden", "color": "#111111" },
        { "id": "l-a", "name": "Errands", "color": "#222222", "isFavorite": true },
        { "id": "l-c", "name": "Zoo", "color": "#333333", "isVirtual": true },
        { "id": "l-d", "name": "Home", "color": "#444444" },
    ])
}

/// The Apple/web checklist: every destination is a row, the task's own marked, favourites first.
#[test]
fn adev_1189_list_picks_as_toggles_are_a_checklist_in_the_sidebars_order() {
    let answer = ask(json!({
        "kind": "listPicks",
        "listIds": ["l-d"],
        "lists": lists(),
        "asToggles": true,
    }));
    let picks = data(&answer);
    let names: Vec<(&str, bool)> = picks["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["name"].as_str().unwrap(),
                l["isSelected"].as_bool().unwrap(),
            )
        })
        .collect();
    // A virtual list is no destination; the favourite leads.
    assert_eq!(
        names,
        vec![("Errands", false), ("Garden", false), ("Home", true)]
    );
    assert_eq!(picks["selected"].as_array().unwrap().len(), 1);
    assert_eq!(picks["selected"][0]["id"], json!("l-d"));

    let searched = ask(json!({
        "kind": "listPicks",
        "listIds": [],
        "lists": lists(),
        "asToggles": true,
        "query": "GAR",
    }));
    let searched = data(&searched);
    assert_eq!(searched["options"].as_array().unwrap().len(), 1);
    assert_eq!(searched["options"][0]["name"], json!("Garden"));
}

/// Without `asToggles` it is the web editor's chips and suggestions, with a name to create.
#[test]
fn adev_1189_list_picks_without_toggles_offer_suggestions_and_a_name_to_create() {
    let answer = ask(json!({
        "kind": "listPicks",
        "listIds": ["l-d"],
        "lists": lists(),
        "query": "Gar",
    }));
    let picks = data(&answer);
    assert_eq!(picks["selected"][0]["name"], json!("Home"));
    assert_eq!(picks["options"][0]["name"], json!("Garden"));
    assert_eq!(picks["createName"], json!("Gar"));
}
