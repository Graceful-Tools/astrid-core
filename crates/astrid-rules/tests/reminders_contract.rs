//! A snooze comes back when `contracts/fixtures/reminders.json` says.
//!
//! The fixture is core-first since ADEV-1798: `cargo xtask gen-core-contracts` writes it from
//! `crates/xtask/src/reminders_cases.json`, whose cases and answers are astrid-web's last export. A
//! snooze comes back now plus the minutes, `reminders::snooze_until`. The bounds are web's v1
//! route's. There is no limit on how often: web refused a sixth snooze (D37) until AWTD-1583, so
//! the sixth step is an ordinary case now.

#![cfg(feature = "rules-shell")]

mod common;

use astrid_rules::model::date;
use astrid_rules::reminders::{NOTIFICATION_SNOOZE_MINUTES, SNOOZE_CHOICES};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../contracts/fixtures/reminders.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("the fixture parses")
}

#[test]
fn every_snooze_comes_back_when_webs_does() {
    let fixture = fixture();
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 9);
    let mut failures = Vec::new();
    for case in cases {
        assert_eq!(
            case["ok"], true,
            "{}: an undisputed snooze is accepted",
            case["id"]
        );
        let now = date::parse(case["now"].as_str().unwrap()).expect("now");
        let web = date::parse(case["scheduledFor"].as_str().unwrap()).expect("scheduledFor");
        // Through the door, not through `reminders::snooze_until`: a snooze is rescheduled by
        // the VS Code extension and by web, neither of which links this crate (task c2109ff8).
        let answered = common::ask(serde_json::json!({
            "kind": "reminderSnooze",
            "now": date::format(now),
            "minutes": case["minutes"],
        }));
        let ours = date::parse(answered.as_str().expect("an instant")).expect("snoozed until");
        if ours != web {
            failures.push(format!("{}: web {web}, core {ours}", case["id"]));
        }
    }
    common::no_failures("reminders.json", &failures);
}

/// Every snooze this crate offers is one the server accepts. A choice outside the v1 route's
/// range would be refused on the wire the moment a client sent it there.
#[test]
fn every_snooze_choice_is_within_the_servers_range() {
    let fixture = fixture();
    let min = fixture["minutes"]["min"].as_i64().unwrap();
    let max = fixture["minutes"]["max"].as_i64().unwrap();
    for minutes in SNOOZE_CHOICES
        .iter()
        .copied()
        .chain([NOTIFICATION_SNOOZE_MINUTES])
    {
        assert!(
            (min..=max).contains(&minutes),
            "{minutes} minutes is outside {min}..={max}"
        );
    }
}
