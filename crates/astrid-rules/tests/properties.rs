//! Property tests for the rules every client runs (ADEV-1252).
//!
//! The fixture and example tests say what the rules answer for the inputs somebody thought of. These
//! say what must hold for *any* input: that a repeat moves forward, that a series which never ends
//! never ends (ADEV-667), that a viewer never edits, that nothing sits in Waiting with nothing to
//! wait on.
//!
//! **Case count.** `cargo test` runs [`DEFAULT_CASES`] per property, so the everyday loop stays fast.
//! The heavy run is `cargo xtask verify-rules`, which sets `PROPTEST_CASES` and a seed and prints each
//! property with its case count. `PROPTEST_RNG_SEED=<n>` replays a failure exactly.
//!
//! **A failing property is a finding.** Keep the case as a regression test beside the rule and file
//! the fix; do not loosen the property to get green.
//!
//! The crate under test reads no clock, so every instant here is an argument. The seed is the one
//! thing taken from the clock, and only to vary the everyday run.
//!
//! Not built for wasm32: proptest needs `getrandom`, which the browser build must not carry.
#![cfg(not(target_arch = "wasm32"))]

use std::cell::Cell;
use std::sync::OnceLock;

use astrid_rules::list_project_moves::ProjectRole;
use astrid_rules::model::{ListMember, Privacy, Project, ProjectMember, Task, TaskList, User};
use astrid_rules::permissions::{
    access_in, access_of, can_delete_list, can_edit_task, can_edit_tasks, can_manage_list,
    can_manage_members, can_set_list_default_view, can_view_list, has_explicit_list_role,
    role_in_list, Access, ListAccess, ListMembership, ListRole, ProjectAccess, ProjectAgent,
    ProjectList, ProjectListMember, ProjectMembership, UserRef,
};
use astrid_rules::personal_agents::{may_add, may_give_work, picker, PersonalAgent, WorkFrom};
use astrid_rules::project_people::{
    access_change, departure, may, role_in_project, roster, Change, GivenRole, NamedList,
    ProjectKind, Roster, RosterPerson,
};
use astrid_rules::repeating::{
    calculate_custom_next_occurrence, calculate_simple_next_occurrence, CustomRepeatingPattern,
    EndCondition, MonthRepeatType, MonthWeekday, RepeatFrom, Repeating, SimplePatternEndCondition,
    Weekday, LAST_WEEK_OF_MONTH,
};
use astrid_rules::waiting::{
    blockers_after, has_wait_condition, resolve_status_write, resolve_status_write_returning,
    settle, settle_returning, AssigneeWrite, Blocker, StatusChange,
};
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{SignedDuration, Timestamp};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestCaseError, TestRunner};

/// What `cargo test` runs per property. `cargo xtask verify-rules` raises it through `PROPTEST_CASES`.
const DEFAULT_CASES: u32 = 32;

fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(DEFAULT_CASES)
}

fn seed() -> u64 {
    static SEED: OnceLock<u64> = OnceLock::new();
    *SEED.get_or_init(|| {
        std::env::var("PROPTEST_RNG_SEED")
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|elapsed| elapsed.as_nanos() as u64)
                    .unwrap_or(1)
            })
    })
}

/// Run one property, and say so: `PROPERTY <name>: ok, <n> cases, seed <s>` on success, and a panic
/// that names the property, the seed and the shrunk input on failure. `cargo xtask verify-rules`
/// reads these lines.
fn check<S: Strategy>(
    name: &str,
    strategy: S,
    test: impl Fn(S::Value) -> Result<(), TestCaseError>,
) {
    let seed = seed();
    let mut runner = TestRunner::new(Config {
        cases: cases(),
        rng_seed: RngSeed::Fixed(seed),
        failure_persistence: None,
        max_global_rejects: 100_000,
        ..Config::default()
    });
    let ran = Cell::new(0u32);
    let outcome = runner.run(&strategy, |value| {
        ran.set(ran.get() + 1);
        test(value)
    });
    match outcome {
        Ok(()) => println!("PROPERTY {name}: ok, {} cases, seed {seed}", ran.get()),
        Err(failure) => {
            println!(
                "PROPERTY {name}: FAILED after {} cases, seed {seed}",
                ran.get()
            );
            panic!("property {name} failed (replay with PROPTEST_RNG_SEED={seed}): {failure}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Repeats
// ---------------------------------------------------------------------------------------------

/// Zones that between them have a daylight-saving change in each hemisphere, a half-hour one
/// (Lord Howe), a fixed offset with no change, and UTC (what an all-day task steps in).
const ZONES: [&str; 7] = [
    "UTC",
    "America/Los_Angeles",
    "Europe/London",
    "Australia/Lord_Howe",
    "Pacific/Auckland",
    "Asia/Kolkata",
    "America/Sao_Paulo",
];

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Sunday,
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
];

/// 2010-01-01 and 2100-01-01: the dates people have tasks on.
const FIRST_DUE: i64 = 1_262_304_000;
const LAST_DUE: i64 = 4_102_444_800;

fn zone_of(index: usize) -> TimeZone {
    TimeZone::get(ZONES[index]).expect("a bundled zone")
}

fn instant(second: i64) -> Timestamp {
    Timestamp::from_second(second).expect("an instant")
}

fn repeat_from() -> impl Strategy<Value = RepeatFrom> {
    prop_oneof![Just(RepeatFrom::DueDate), Just(RepeatFrom::CompletionDate)]
}

fn simple_kind() -> impl Strategy<Value = Repeating> {
    prop_oneof![
        Just(Repeating::Daily),
        Just(Repeating::Weekly),
        Just(Repeating::Monthly),
        Just(Repeating::Yearly),
    ]
}

/// A custom pattern that is complete: everything its unit needs is present, so the series has a next
/// occurrence. A pattern missing what its unit needs ends the series by design.
fn complete_pattern(end: EndCondition) -> impl Strategy<Value = CustomRepeatingPattern> {
    (
        0..4usize,
        1..=12i32,
        prop::collection::vec(0..7usize, 1..=7),
        any::<bool>(),
        0..7usize,
        prop_oneof![1..=5i32, Just(LAST_WEEK_OF_MONTH)],
        (1..=12u32, 1..=31u32, any::<bool>()),
    )
        .prop_map(
            move |(unit, interval, days, same_weekday, weekday, week, (month, day, yearly_set))| {
                let unit = ["days", "weeks", "months", "years"][unit];
                CustomRepeatingPattern {
                    r#type: Some("custom".into()),
                    unit: Some(unit.into()),
                    interval: Some(interval),
                    end_condition: Some(end),
                    // Red herrings. "Never" must outrank a stale limit, which is how ADEV-667 ended
                    // a series that was meant to go on.
                    end_after_occurrences: Some(1),
                    end_until_date: Some(instant(FIRST_DUE)),
                    weekdays: Some(days.into_iter().map(|day| WEEKDAYS[day]).collect()),
                    month_repeat_type: Some(if same_weekday {
                        MonthRepeatType::SameWeekday
                    } else {
                        MonthRepeatType::SameDate
                    }),
                    month_day: Some(day),
                    month_weekday: Some(MonthWeekday {
                        weekday: WEEKDAYS[weekday],
                        week_of_month: week,
                    }),
                    month: yearly_set.then_some(month),
                    day: yearly_set.then_some(day),
                }
            },
        )
}

/// The weekday names a pattern selects, as civil weekdays.
fn selected(pattern: &CustomRepeatingPattern) -> Vec<jiff::civil::Weekday> {
    use jiff::civil::Weekday as Civil;
    pattern
        .weekdays
        .iter()
        .flatten()
        .map(|day| match day {
            Weekday::Sunday => Civil::Sunday,
            Weekday::Monday => Civil::Monday,
            Weekday::Tuesday => Civil::Tuesday,
            Weekday::Wednesday => Civil::Wednesday,
            Weekday::Thursday => Civil::Thursday,
            Weekday::Friday => Civil::Friday,
            Weekday::Saturday => Civil::Saturday,
        })
        .collect()
}

#[test]
fn repeats_the_next_occurrence_is_strictly_later_for_a_simple_pattern() {
    check(
        "repeating/simple: next occurrence is strictly later than the one it follows",
        (
            0..ZONES.len(),
            FIRST_DUE..LAST_DUE,
            0..(60 * 86_400i64),
            repeat_from(),
            simple_kind(),
            0..1_000i32,
        ),
        |(zone, due, wait, from, kind, count)| {
            let zone = zone_of(zone);
            let due = instant(due);
            let completed = instant(due.as_second() + wait);
            let next = calculate_simple_next_occurrence(
                kind,
                Some(due),
                completed,
                from,
                count,
                None,
                &zone,
            );
            let at = next.next_due_date.expect("a series with no end has a next");
            prop_assert!(at > due, "{kind:?} from {due} gave {at}");
            prop_assert!(!next.should_terminate);
            prop_assert_eq!(next.new_occurrence_count, count + 1);
            Ok(())
        },
    );
}

#[test]
fn repeats_the_next_occurrence_is_strictly_later_for_a_custom_pattern() {
    check(
        "repeating/custom: next occurrence is strictly later than the one it follows",
        (
            0..ZONES.len(),
            FIRST_DUE..LAST_DUE,
            0..(60 * 86_400i64),
            repeat_from(),
            complete_pattern(EndCondition::Never),
        ),
        |(zone, due, wait, from, pattern)| {
            let zone = zone_of(zone);
            let due = instant(due);
            let completed = instant(due.as_second() + wait);
            let next =
                calculate_custom_next_occurrence(&pattern, Some(due), completed, from, 0, &zone);
            let at = next.next_due_date.expect("a complete pattern has a next");
            prop_assert!(at > due, "{pattern:?} from {due} gave {at}");
            Ok(())
        },
    );
}

#[test]
fn repeats_a_series_that_never_ends_never_ends() {
    // ADEV-667: a "never" series was ended by a limit left behind on it. Walk many completions,
    // each exactly on its due date, from any starting count.
    check(
        "repeating/custom: a never-ending series never ends, however many completions",
        (
            0..ZONES.len(),
            FIRST_DUE..LAST_DUE,
            repeat_from(),
            complete_pattern(EndCondition::Never),
            0..1_000_000_000i32,
        ),
        |(zone, start, from, pattern, first_count)| {
            let zone = zone_of(zone);
            let mut current = instant(start);
            let mut count = first_count;
            for step in 0..40 {
                let next = calculate_custom_next_occurrence(
                    &pattern,
                    Some(current),
                    current,
                    from,
                    count,
                    &zone,
                );
                prop_assert!(
                    !next.should_terminate,
                    "ended at step {step}, count {count}: {pattern:?}"
                );
                let at = next.next_due_date.expect("not terminated means a date");
                prop_assert!(at > current, "step {step} did not move forward");
                prop_assert_eq!(next.new_occurrence_count, count + 1);
                current = at;
                count = next.new_occurrence_count;
            }
            Ok(())
        },
    );
    check(
        "repeating/simple: a never-ending series never ends, however many completions",
        (
            0..ZONES.len(),
            FIRST_DUE..LAST_DUE,
            repeat_from(),
            simple_kind(),
            0..1_000_000_000i32,
        ),
        |(zone, start, from, kind, first_count)| {
            let zone = zone_of(zone);
            // "Never" with a limit and an end date both left on it.
            let end = SimplePatternEndCondition {
                end_condition: EndCondition::Never,
                end_after_occurrences: Some(1),
                end_until_date: Some(instant(FIRST_DUE)),
            };
            let mut current = instant(start);
            let mut count = first_count;
            for step in 0..40 {
                let next = calculate_simple_next_occurrence(
                    kind,
                    Some(current),
                    current,
                    from,
                    count,
                    Some(&end),
                    &zone,
                );
                prop_assert!(
                    !next.should_terminate,
                    "ended at step {step}, count {count}"
                );
                let at = next.next_due_date.expect("not terminated means a date");
                prop_assert!(at > current);
                current = at;
                count = next.new_occurrence_count;
            }
            Ok(())
        },
    );
}

#[test]
fn repeats_a_weekly_pattern_lands_only_on_its_weekdays() {
    check(
        "repeating/weekly: lands only on its selected weekdays, in the person's zone",
        (
            0..ZONES.len(),
            FIRST_DUE..LAST_DUE,
            0..(60 * 86_400i64),
            repeat_from(),
            prop::collection::vec(0..7usize, 1..=7),
            1..=6i32,
        ),
        |(zone_index, due, wait, from, days, interval)| {
            let zone = zone_of(zone_index);
            let pattern = CustomRepeatingPattern {
                r#type: Some("custom".into()),
                unit: Some("weeks".into()),
                interval: Some(interval),
                end_condition: Some(EndCondition::Never),
                weekdays: Some(days.into_iter().map(|day| WEEKDAYS[day]).collect()),
                ..Default::default()
            };
            let due = instant(due);
            let completed = instant(due.as_second() + wait);
            let next =
                calculate_custom_next_occurrence(&pattern, Some(due), completed, from, 0, &zone);
            let at = next.next_due_date.expect("weekdays are selected");
            let lands = zone.to_datetime(at).weekday();
            prop_assert!(
                selected(&pattern).contains(&lands),
                "{lands:?} is not among {:?}",
                pattern.weekdays
            );
            Ok(())
        },
    );
}

/// Whether the wall clock never shows `reading` that day (the hour a spring-forward removes).
fn is_skipped(reading: jiff::civil::DateTime, zone: &TimeZone) -> bool {
    matches!(
        zone.to_ambiguous_timestamp(reading).offset(),
        AmbiguousOffset::Gap { .. }
    )
}

#[test]
fn repeats_the_local_time_of_day_survives_a_daylight_saving_change() {
    // "Monthly at 2pm" is 2pm on both sides of the change. Unless that reading does not exist that
    // day, in which case the rule lands an hour later, where the clock is by then.
    check(
        "repeating: the local time of day survives a daylight-saving change",
        (
            0..ZONES.len(),
            FIRST_DUE..LAST_DUE,
            0..(40 * 86_400i64),
            repeat_from(),
            0..5usize,
            complete_pattern(EndCondition::Never),
        ),
        |(zone_index, due, wait, from, which, pattern)| {
            let zone = zone_of(zone_index);
            let due = instant(due);
            let completed = instant(due.as_second() + wait);
            let time = zone.to_datetime(due).time();

            // The anchor wears the due time on the base date; if the clock skips that reading on
            // that date, the anchor itself shifts and there is no fixed time to compare with.
            let base = match from {
                RepeatFrom::DueDate => due,
                RepeatFrom::CompletionDate => completed,
            };
            let anchor_reading = zone.to_datetime(base).date().to_datetime(time);
            prop_assume!(!is_skipped(anchor_reading, &zone));

            // Every pattern that keeps the time of day. A numbered "third Tuesday" keeps midnight
            // instead, by design (D3), so it is left out.
            let pattern = CustomRepeatingPattern {
                unit: Some(["days", "weeks", "months", "years"][which.min(3)].into()),
                month_repeat_type: Some(MonthRepeatType::SameDate),
                ..pattern
            };
            let at = if which == 4 {
                calculate_simple_next_occurrence(
                    Repeating::Monthly,
                    Some(due),
                    completed,
                    from,
                    0,
                    None,
                    &zone,
                )
                .next_due_date
            } else {
                calculate_custom_next_occurrence(&pattern, Some(due), completed, from, 0, &zone)
                    .next_due_date
            }
            .expect("a next occurrence");

            let landed = zone.to_datetime(at);
            if landed.time() != time {
                let wanted = landed.date().to_datetime(time);
                prop_assert!(
                    is_skipped(wanted, &zone),
                    "wanted {wanted}, got {landed}, in {zone:?}"
                );
                let shifted = wanted
                    .checked_add(SignedDuration::from_hours(1))
                    .expect("an hour later");
                prop_assert_eq!(landed, shifted);
            }
            Ok(())
        },
    );
}

// ---------------------------------------------------------------------------------------------
// Permissions
// ---------------------------------------------------------------------------------------------

/// The person asking, and a name no generated list ever mentions.
const ME: &str = "me";
const STRANGER: &str = "stranger";
const PEOPLE: [&str; 3] = ["me", "ann", "bob"];

fn person() -> impl Strategy<Value = String> {
    (0..PEOPLE.len()).prop_map(|index| PEOPLE[index].to_string())
}

fn user_ref() -> impl Strategy<Value = UserRef> {
    person().prop_map(|id| UserRef { id })
}

fn role_text() -> impl Strategy<Value = Option<String>> {
    prop::sample::select(vec![
        None,
        Some("admin"),
        Some("ADMIN"),
        Some("member"),
        Some("Member"),
        Some("viewer"),
        Some("VIEWER"),
        Some("collaborator"),
        Some(""),
    ])
    .prop_map(|role| role.map(str::to_string))
}

fn membership() -> impl Strategy<Value = ListMembership> {
    (person(), role_text(), prop::option::of(user_ref())).prop_map(|(user_id, role, user)| {
        ListMembership {
            user_id,
            role,
            user,
        }
    })
}

fn project() -> impl Strategy<Value = ProjectAccess> {
    (
        prop::option::of(person()),
        prop::option::of(prop::collection::vec(
            (person(), role_text()).prop_map(|(user_id, role)| ProjectMembership {
                user_id,
                role,
                agent: None,
            }),
            0..3,
        )),
        prop::option::of(prop::collection::vec(
            prop::option::of(prop::collection::vec(
                person().prop_map(|user_id| ProjectListMember { user_id }),
                0..3,
            ))
            .prop_map(|list_members| ProjectList { list_members }),
            0..3,
        )),
    )
        .prop_map(|(owner_id, members, lists)| ProjectAccess {
            owner_id,
            members,
            lists,
        })
}

/// Any list, with the legacy arrays and the project cascade as well as the plain memberships.
fn list_access() -> impl Strategy<Value = ListAccess> {
    (
        (
            prop::sample::select(vec!["me", "ann", "bob", ""]),
            prop::option::of(user_ref()),
            prop::sample::select(vec!["PRIVATE", "SHARED", "PUBLIC", "public"]),
            prop::sample::select(vec![
                None,
                Some("collaborative"),
                Some("copy_only"),
                Some("colaborative"),
            ]),
            prop::collection::vec(membership(), 0..4),
        ),
        (
            prop::sample::select(vec![None, Some("status"), Some("other")]),
            prop::option::of(prop::collection::vec(user_ref(), 0..3)),
            prop::option::of(prop::collection::vec(user_ref(), 0..3)),
            prop::option::of(project()),
        ),
    )
        .prop_map(
            |(
                (owner_id, owner, privacy, public_type, list_members),
                (list_type, admins, members, project),
            )| {
                ListAccess {
                    owner_id: owner_id.to_string(),
                    owner,
                    privacy: privacy.to_string(),
                    public_list_type: public_type.map(str::to_string),
                    list_members,
                    list_type: list_type.map(str::to_string),
                    admins,
                    members,
                    project,
                }
            },
        )
}

fn creator() -> impl Strategy<Value = Option<String>> {
    prop::option::of(person())
}

/// Everything a person can be offered, in one comparable row.
fn abilities(user: &str, creator: Option<&str>, list: &ListAccess) -> [bool; 9] {
    [
        can_view_list(user, list),
        can_edit_tasks(user, list),
        has_explicit_list_role(user, list),
        can_manage_list(user, list),
        can_manage_members(user, list),
        can_delete_list(user, list),
        can_edit_task(user, creator, list),
        can_set_list_default_view(user, list),
        // The role itself exists: it is what "can view" asks.
        role_in_list(user, list).is_some(),
    ]
}

fn is_collaborative(list: &ListAccess) -> bool {
    list.privacy == "PUBLIC" && list.public_list_type.as_deref() == Some("collaborative")
}

#[test]
fn permissions_no_role_means_no_view_and_no_edit() {
    check(
        "permissions: no role means no view, no edit, no management",
        (list_access(), creator()),
        |(list, creator)| {
            if role_in_list(ME, &list).is_none() {
                prop_assert_eq!(Access::of(ME, creator.as_deref(), &list), Access::NONE);
            }
            Ok(())
        },
    );
    check(
        "permissions: a stranger on a list that is not public has no access at all",
        (list_access(), creator()),
        |(mut list, creator)| {
            // `STRANGER` is named nowhere, so only the public fallback could give them a role.
            if list.privacy == "PUBLIC" {
                list.privacy = "PRIVATE".into();
            }
            prop_assert_eq!(
                Access::of(STRANGER, creator.as_deref(), &list),
                Access::NONE
            );
            Ok(())
        },
    );
}

#[test]
fn permissions_managing_implies_viewing() {
    check(
        "permissions: managing implies viewing, and each stronger power implies the weaker",
        (list_access(), creator()),
        |(list, creator)| {
            let access = Access::of(ME, creator.as_deref(), &list);
            prop_assert!(!access.can_manage || access.can_view);
            prop_assert!(!access.can_manage || access.can_edit_tasks);
            prop_assert!(!access.can_manage_members || access.can_manage);
            prop_assert!(!access.can_delete || access.can_manage);
            prop_assert!(!access.can_set_default_view || access.can_manage);
            prop_assert!(!access.has_explicit_role || access.can_edit_tasks);
            prop_assert!(!access.can_edit_task || access.can_edit_tasks);
            prop_assert!(!access.can_edit_tasks || access.can_view);
            Ok(())
        },
    );
}

#[test]
fn permissions_a_viewer_never_edits() {
    check(
        "permissions: a viewer never edits (but may add to a collaborative list, their own tasks only)",
        (list_access(), creator()),
        |(list, creator)| {
            if role_in_list(ME, &list) == Some(ListRole::Viewer) {
                let access = Access::of(ME, creator.as_deref(), &list);
                prop_assert!(!access.can_manage && !access.can_delete && !access.can_manage_members);
                prop_assert!(!access.has_explicit_role);
                if is_collaborative(&list) {
                    // The one write a viewer has: what they wrote themselves.
                    prop_assert!(!access.can_edit_task || creator.as_deref() == Some(ME));
                } else {
                    prop_assert!(!access.can_edit_tasks && !access.can_edit_task);
                }
            }
            Ok(())
        },
    );
}

/// `me` as the list's viewer, member, admin or owner, everything else about the list the same.
fn as_role(list: &ListAccess, role: Option<&str>, owner: bool) -> ListAccess {
    let mut list = list.clone();
    list.list_members.retain(|row| {
        row.user_id != ME && row.user.as_ref().map(|user| user.id.as_str()) != Some(ME)
    });
    if list.owner_id == ME {
        list.owner_id = "ann".into();
    }
    if list.owner.as_ref().map(|owner| owner.id.as_str()) == Some(ME) {
        list.owner = None;
    }
    if let Some(role) = role {
        list.list_members.insert(
            0,
            ListMembership {
                user_id: ME.into(),
                role: Some(role.into()),
                user: None,
            },
        );
    }
    if owner {
        list.owner_id = ME.into();
    }
    list
}

#[test]
fn permissions_raising_a_role_never_removes_an_ability() {
    check(
        "permissions: raising a role (viewer, member, admin, owner) never removes an ability",
        (list_access(), creator(), any::<bool>()),
        |(list, creator, shout)| {
            let spell = |role: &str| {
                if shout {
                    role.to_uppercase()
                } else {
                    role.to_string()
                }
            };
            let ladder = [
                ("viewer", as_role(&list, Some(&spell("viewer")), false)),
                ("member", as_role(&list, Some(&spell("member")), false)),
                ("admin", as_role(&list, Some(&spell("admin")), false)),
                ("owner", as_role(&list, None, true)),
            ];
            for pair in ladder.windows(2) {
                let lower = abilities(ME, creator.as_deref(), &pair[0].1);
                let higher = abilities(ME, creator.as_deref(), &pair[1].1);
                for (index, (low, high)) in lower.iter().zip(higher.iter()).enumerate() {
                    prop_assert!(
                        !low || *high,
                        "raising {} to {} removed ability #{index} ({lower:?} -> {higher:?})",
                        pair[0].0,
                        pair[1].0
                    );
                }
            }
            Ok(())
        },
    );
}

// ---------------------------------------------------------------------------------------------
// Joining a list's project (ADEV-1738): `access_in`, from the records a client holds
// ---------------------------------------------------------------------------------------------

const PROJECTS: [&str; 3] = ["p1", "p2", "p3"];

fn user() -> impl Strategy<Value = User> {
    (person(), prop::option::of(any::<bool>())).prop_map(|(id, is_ai_agent)| User {
        is_ai_agent,
        ..User::new(id)
    })
}

/// An owner id as a client holds one: somebody's, empty, or not sent.
fn owner_id() -> impl Strategy<Value = Option<String>> {
    prop::sample::select(vec![None, Some("me"), Some("ann"), Some("bob"), Some("")])
        .prop_map(|id| id.map(str::to_string))
}

fn list_member() -> impl Strategy<Value = ListMember> {
    (person(), role_text(), prop::option::of(user())).prop_map(|(user_id, role, user)| ListMember {
        id: None,
        list_id: None,
        user_id,
        role: role.unwrap_or_default(),
        created_at: None,
        updated_at: None,
        user,
    })
}

/// Any list as a client holds it, in one of [`PROJECTS`] or in none.
fn task_list() -> impl Strategy<Value = TaskList> {
    (
        (
            owner_id(),
            prop::option::of(user()),
            prop::sample::select(vec![
                None,
                Some(Privacy::Private),
                Some(Privacy::Shared),
                Some(Privacy::Public),
            ]),
            prop::sample::select(vec![None, Some("collaborative"), Some("copy_only")]),
            prop::option::of(prop::collection::vec(list_member(), 0..4)),
        ),
        (
            prop::option::of(prop::collection::vec(user(), 0..3)),
            prop::option::of(prop::collection::vec(user(), 0..3)),
            prop::sample::select(vec![None, Some("regular"), Some("status")]),
            prop::option::of(prop::sample::select(PROJECTS.to_vec())),
        ),
    )
        .prop_map(
            |(
                (owner_id, owner, privacy, public_type, list_members),
                (admins, members, list_type, project_id),
            )| TaskList {
                owner_id,
                owner,
                privacy,
                public_list_type: public_type.map(str::to_string),
                list_members,
                admins,
                members,
                list_type: list_type.map(str::to_string),
                project_id: project_id.map(str::to_string),
                ..TaskList::new("l", "L")
            },
        )
}

/// The project `id`, with people of its own and lists that have people of theirs.
fn project_record(id: String) -> impl Strategy<Value = Project> {
    (
        owner_id(),
        prop::option::of(user()),
        prop::option::of(prop::collection::vec(
            (person(), role_text(), prop::option::of(user())).prop_map(|(user_id, role, user)| {
                ProjectMember {
                    id: None,
                    project_id: None,
                    user_id,
                    role: role.unwrap_or_default(),
                    created_at: None,
                    updated_at: None,
                    user,
                }
            }),
            0..3,
        )),
        prop::option::of(prop::collection::vec(task_list(), 0..3)),
    )
        .prop_map(move |(owner_id, owner, members, lists)| Project {
            id: id.clone(),
            name: "P".into(),
            description: None,
            color: None,
            image_url: None,
            key: None,
            owner_id,
            owner,
            members,
            lists: lists.map(|lists| {
                lists
                    .into_iter()
                    .enumerate()
                    .map(|(index, list)| TaskList {
                        id: format!("sibling-{index}"),
                        project_id: Some(id.clone()),
                        ..list
                    })
                    .collect()
            }),
            custom_states: None,
            created_at: None,
            updated_at: None,
        })
}

/// The projects a client holds: any of [`PROJECTS`], each at most once, in any order.
fn project_records() -> impl Strategy<Value = Vec<Project>> {
    prop::sample::subsequence(PROJECTS.to_vec(), 0..=PROJECTS.len())
        .prop_shuffle()
        .prop_flat_map(|ids| {
            ids.into_iter()
                .map(|id| project_record(id.to_string()))
                .collect::<Vec<_>>()
        })
}

/// A list with its own project, and the other projects held beside it.
fn list_in_its_project() -> impl Strategy<Value = (TaskList, Project, Vec<Project>)> {
    (
        task_list(),
        prop::sample::select(PROJECTS.to_vec()),
        project_records(),
    )
        .prop_flat_map(|(mut list, id, mut others)| {
            list.project_id = Some(id.to_string());
            others.retain(|project| project.id != id);
            (Just(list), project_record(id.to_string()), Just(others))
        })
}

fn everybody() -> impl Iterator<Item = &'static str> {
    PEOPLE.into_iter().chain([STRANGER])
}

#[test]
fn permissions_a_project_not_held_leaves_the_lists_own_answer() {
    check(
        "permissions: access_in without the list's project answers as the list alone does",
        (task_list(), project_records(), creator()),
        |(list, mut projects, creator)| {
            projects.retain(|project| Some(&project.id) != list.project_id.as_ref());
            let creator = creator.as_deref();
            for person in everybody() {
                prop_assert_eq!(
                    Access::of(person, creator, &access_in(&list, &projects)),
                    Access::of(person, creator, &access_of(&list)),
                    "{}",
                    person
                );
            }
            Ok(())
        },
    );
}

#[test]
fn permissions_other_projects_change_nothing() {
    check(
        "permissions: access_in gives nobody anything from a project the list is not in",
        (list_in_its_project(), any::<prop::sample::Index>()),
        |((list, own, others), at)| {
            let alone = access_in(&list, std::slice::from_ref(&own));
            // Wherever the list's own project sits among them.
            let mut projects = others;
            projects.insert(at.index(projects.len() + 1), own);
            let among = access_in(&list, &projects);
            for person in everybody() {
                for creator in everybody().map(Some).chain([None]) {
                    prop_assert_eq!(
                        Access::of(person, creator, &among),
                        Access::of(person, creator, &alone),
                        "{}",
                        person
                    );
                }
            }
            Ok(())
        },
    );
}

#[test]
fn permissions_joining_the_lists_project_never_removes_an_ability() {
    check(
        "permissions: access_in with the list's own project never removes an ability",
        (list_in_its_project(), creator()),
        |((list, own, _), creator)| {
            let creator = creator.as_deref();
            let joined = access_in(&list, &[own]);
            for person in everybody() {
                let before = abilities(person, creator, &access_of(&list));
                let after = abilities(person, creator, &joined);
                for (index, (had, has)) in before.iter().zip(after.iter()).enumerate() {
                    prop_assert!(!had || *has, "{person} lost ability #{index}");
                }
            }
            Ok(())
        },
    );
}

#[test]
fn permissions_a_seat_on_a_sibling_list_gives_nothing_through_the_join() {
    check(
        "permissions: access_in gives nothing to somebody seated only on a sibling list, column or not",
        (
            list_in_its_project(),
            task_list(),
            list_member(),
            creator(),
        ),
        |((list, mut own, mut projects), mut sibling, seat, creator)| {
            // `STRANGER` is named nowhere else, so this seat is all they have.
            sibling.id = "sibling-seated".into();
            sibling.project_id = list.project_id.clone();
            sibling
                .list_members
                .get_or_insert_default()
                .push(ListMember {
                    user_id: STRANGER.into(),
                    user: seat.user.map(|_| User::new(STRANGER)),
                    ..seat
                });
            own.lists.get_or_insert_default().push(sibling);
            projects.push(own);
            let creator = creator.as_deref();
            for list_type in ["regular", "status"] {
                let list = TaskList {
                    list_type: Some(list_type.into()),
                    ..list.clone()
                };
                prop_assert_eq!(
                    Access::of(STRANGER, creator, &access_in(&list, &projects)),
                    Access::of(STRANGER, creator, &access_of(&list)),
                    "{}",
                    list_type
                );
            }
            Ok(())
        },
    );
}

// ---------------------------------------------------------------------------------------------
// The people in a project (ADEV-1579; the properties of astrid-web docs/specs/PROJECT_MEMBERSHIP.md)
// ---------------------------------------------------------------------------------------------

/// A list that is not a board column, with each row naming one person: a row whose `userId` and
/// `user` disagree is `permissions`' business (D6), and nobody could say who it puts on the list.
fn ordinary_list() -> impl Strategy<Value = ListAccess> {
    list_access().prop_map(|mut list| {
        list.list_type = None;
        list.owner = None;
        for row in &mut list.list_members {
            row.user = None;
        }
        list
    })
}

fn project_kind() -> impl Strategy<Value = ProjectKind> {
    prop::sample::select(vec![
        ProjectKind::Ordinary,
        ProjectKind::GoalsOnly,
        ProjectKind::GithubBacked,
    ])
}

fn in_project(list: &ListAccess, project: Option<&ProjectAccess>) -> ListAccess {
    ListAccess {
        project: project.cloned(),
        ..list.clone()
    }
}

/// The access a list gives by itself, to somebody who cannot merely browse to it.
fn private(list: &ListAccess) -> ListAccess {
    ListAccess {
        privacy: "PRIVATE".into(),
        ..list.clone()
    }
}

fn without(project: &ProjectAccess, person: &str) -> ProjectAccess {
    let mut project = project.clone();
    project.owner_id = project.owner_id.filter(|owner| owner != person);
    if let Some(members) = &mut project.members {
        members.retain(|member| member.user_id != person);
    }
    project
}

fn with(project: &ProjectAccess, person: &str, role: Option<String>) -> ProjectAccess {
    let mut project = without(project, person);
    project
        .members
        .get_or_insert_default()
        .push(ProjectMembership {
            user_id: person.into(),
            role,
            agent: None,
        });
    project
}

/// An agent as the project describes it: a shared one, somebody's, or one nobody can account for.
fn project_agent() -> impl Strategy<Value = ProjectAgent> {
    (any::<bool>(), prop::option::of(person()))
        .prop_map(|(shared, owner_id)| ProjectAgent { shared, owner_id })
}

/// `project` with the agent `id` in it, as an ordinary member.
fn with_agent(project: &ProjectAccess, id: &str, agent: &ProjectAgent) -> ProjectAccess {
    let mut project = without(project, id);
    project
        .members
        .get_or_insert_default()
        .push(ProjectMembership {
            user_id: id.into(),
            role: Some("member".into()),
            agent: Some(agent.clone()),
        });
    project
}

fn named(lists: Vec<ListAccess>) -> Vec<NamedList> {
    lists
        .into_iter()
        .enumerate()
        .map(|(index, access)| NamedList {
            id: format!("L{index}"),
            access,
        })
        .collect()
}

#[test]
fn project_people_a_project_role_never_lowers_access() {
    check(
        "project people: a role in the project never takes an ability away",
        (list_access(), project(), role_text(), creator()),
        |(list, project, role, creator)| {
            let out = in_project(&list, Some(&without(&project, ME)));
            let joined = in_project(&list, Some(&with(&project, ME, role)));
            let before = abilities(ME, creator.as_deref(), &out);
            let after = abilities(ME, creator.as_deref(), &joined);
            for (index, (had, has)) in before.iter().zip(after.iter()).enumerate() {
                prop_assert!(!had || *has, "joining removed ability #{index}");
            }
            Ok(())
        },
    );
}

#[test]
fn project_people_a_seat_on_one_list_opens_no_other() {
    check(
        "project people: a seat on one list of a project changes nothing on its other lists",
        (ordinary_list(), project(), creator()),
        |(other, project, creator)| {
            // A seat reaches a sibling only through the project's lists, which is how a board's
            // columns open for one-list people.
            let mut seated = project.clone();
            seated.lists.get_or_insert_default().push(ProjectList {
                list_members: Some(vec![ProjectListMember {
                    user_id: STRANGER.into(),
                }]),
            });
            let creator = creator.as_deref();
            prop_assert_eq!(
                abilities(STRANGER, creator, &in_project(&other, Some(&project))),
                abilities(STRANGER, creator, &in_project(&other, Some(&seated)))
            );
            Ok(())
        },
    );
}

#[test]
fn project_people_adding_then_removing_restores_access() {
    // Only for somebody who was not in the project before, with nothing else changed in between and
    // without `alsoFromLists`: that one takes seats away as well, and has its own property below.
    check(
        "project people: adding a newcomer then removing them leaves the access they had",
        (
            prop::collection::vec(ordinary_list(), 0..4),
            project(),
            role_text(),
        ),
        |(lists, project, role)| {
            let before = without(&project, ME);
            let during = with(&before, ME, role);
            let lists = named(lists);
            let going = departure("ann", ME, &during, &lists);
            for list in &lists {
                let could = can_view_list(ME, &in_project(&list.access, Some(&before)));
                let can = can_view_list(ME, &in_project(&list.access, Some(&during)));
                prop_assert!(can, "a project role opens every list in it");
                // What removing them takes is exactly what adding them gave.
                prop_assert_eq!(going.loses.contains(&list.id), !could);
            }
            let gained = access_change(&lists, Some(&before), Some(&during));
            let lost = access_change(&lists, Some(&during), Some(&before));
            prop_assert_eq!(gained.gains, lost.loses);
            prop_assert_eq!(gained.role_changes, lost.role_changes);
            Ok(())
        },
    );
}

#[test]
fn project_people_also_from_lists_takes_only_what_the_remover_manages() {
    check(
        "project people: alsoFromLists covers only seats the remover may manage, and names the rest",
        (prop::collection::vec(ordinary_list(), 0..4), project()),
        |(lists, project)| {
            let project = with(&project, "bob", None);
            let lists = named(lists);
            let going = departure(ME, "bob", &project, &lists);
            for list in &lists {
                let access = in_project(&list.access, Some(&project));
                let also = going.also_removable.contains(&list.id);
                let kept = going.not_removable.contains(&list.id);
                prop_assert_eq!(also || kept, going.still_on_lists.contains(&list.id));
                prop_assert!(!(also && kept));
                if also {
                    prop_assert!(can_manage_members(ME, &access));
                    prop_assert!(!can_delete_list("bob", &access), "an owner was removable");
                    // Without the seat, and out of the project, they cannot open it.
                    let mut gone = private(&in_project(&list.access, None));
                    gone.list_members.retain(|row| row.user_id != "bob");
                    for people in [&mut gone.admins, &mut gone.members].into_iter().flatten() {
                        people.retain(|user| user.id != "bob");
                    }
                    prop_assert!(!can_view_list("bob", &gone));
                }
            }
            Ok(())
        },
    );
}

#[test]
fn project_people_the_preview_is_what_happens() {
    check(
        "project people: a move's preview is the difference between access before and after",
        (
            ordinary_list(),
            prop::option::of(project()),
            prop::option::of(project()),
        ),
        |(list, from, to)| {
            let lists = named(vec![list]);
            let said = access_change(&lists, from.as_ref(), to.as_ref());
            let before = in_project(&lists[0].access, from.as_ref());
            let after = in_project(&lists[0].access, to.as_ref());
            for person in PEOPLE.into_iter().chain([STRANGER]) {
                let could = can_view_list(person, &before);
                let can = can_view_list(person, &after);
                let is_in = |people: &[String]| people.iter().any(|id| id == person);
                prop_assert_eq!(is_in(&said.gains), !could && can, "{} gains", person);
                prop_assert_eq!(is_in(&said.loses), could && !can, "{} loses", person);
                prop_assert_eq!(
                    is_in(&said.role_changes),
                    could && can && role_in_list(person, &before) != role_in_list(person, &after),
                    "{} changes role",
                    person
                );
            }
            Ok(())
        },
    );
}

#[test]
fn project_people_the_roster_is_who_can_open_the_list() {
    check(
        "project people: the roster is everybody who can open the list other than by browsing, once",
        (ordinary_list(), project_kind()),
        |(list, kind)| {
            let said = roster(ME, &list, kind);
            if !has_explicit_list_role(ME, &list) {
                prop_assert_eq!(said, Roster::default());
                return Ok(());
            }
            let everybody: Vec<&RosterPerson> =
                said.from_project.iter().chain(&said.only_on_list).collect();
            for person in PEOPLE.into_iter().chain([STRANGER]) {
                let rows = everybody.iter().filter(|row| row.user_id == person).count();
                let opens = can_view_list(person, &private(&list));
                prop_assert_eq!(rows, usize::from(opens), "{}", person);
            }
            for row in everybody {
                prop_assert_eq!(row.role, role_in_list(&row.user_id, &list));
                let may_change = !row.list_role_choices.is_empty() || row.can_remove_seat;
                prop_assert!(!may_change || can_manage_members(ME, &list));
                // Being taken off the list is never offered for somebody the project keeps on it.
                prop_assert!(!row.can_remove || row.project_role.is_none());
                prop_assert!(!row.can_remove || row.role != Some(ListRole::Owner));
            }
            Ok(())
        },
    );
}

#[test]
fn project_people_only_the_lists_owner_deletes_it() {
    check(
        "project people: whatever somebody is in the project, only the list's owner deletes it",
        (list_access(), project(), role_text()),
        |(list, project, role)| {
            let list = in_project(&list, Some(&with(&project, ME, role)));
            let owns =
                list.owner_id == ME || list.owner.as_ref().is_some_and(|owner| owner.id == ME);
            prop_assert!(!can_delete_list(ME, &list) || owns);
            Ok(())
        },
    );
}

#[test]
fn project_people_the_owner_stays_and_only_managers_change_anybody() {
    check(
        "project people: nobody touches the owner, and only an owner or admin changes anybody else",
        (project(), project_kind()),
        |(project, kind)| {
            let mine = role_in_project(ME, &project);
            for person in PEOPLE.into_iter().chain([STRANGER]) {
                let theirs = role_in_project(person, &project);
                let person_id = person.to_string();
                let role = GivenRole::Member;
                for change in [
                    Change::Remove {
                        person_id: person_id.clone(),
                    },
                    Change::SetRole { person_id, role },
                ] {
                    if may(ME, &project, kind, &change).is_ok() {
                        prop_assert!(theirs.is_some() && theirs != Some(ProjectRole::Owner));
                        let leaving = person == ME && matches!(change, Change::Remove { .. });
                        prop_assert!(leaving || mine >= Some(ProjectRole::Admin));
                    }
                }
            }
            Ok(())
        },
    );
}

// ---------------------------------------------------------------------------------------------
// Agents in a project (ADEV-1682)
// ---------------------------------------------------------------------------------------------

#[test]
fn project_agents_only_the_owner_adds_one_and_never_as_an_admin() {
    check(
        "project agents: a personal agent is added by its owner, a shared one by a manager, as a member",
        (
            project(),
            project_kind(),
            project_agent(),
            prop::sample::select(vec![GivenRole::Member, GivenRole::Admin]),
        ),
        |(project, kind, agent, role)| {
            let mine = role_in_project(ME, &project);
            let change = Change::Add {
                role,
                is_agent: true,
                agent: Some(agent.clone()),
            };
            let may_bring = match agent.owner() {
                Some(owner) => owner == ME && mine.is_some(),
                None => agent.shared && mine >= Some(ProjectRole::Admin),
            };
            let expected =
                may_bring && role == GivenRole::Member && kind == ProjectKind::Ordinary;
            prop_assert_eq!(may(ME, &project, kind, &change).is_ok(), expected);

            let joined = with_agent(&project, "agent", &agent);
            let raise = Change::SetRole {
                person_id: "agent".into(),
                role: GivenRole::Admin,
            };
            prop_assert!(may(ME, &joined, kind, &raise).is_err(), "made an admin");
            let remove = Change::Remove {
                person_id: "agent".into(),
            };
            prop_assert_eq!(
                may(ME, &joined, kind, &remove).is_ok(),
                mine >= Some(ProjectRole::Admin) || (mine.is_some() && agent.owner() == Some(ME))
            );
            Ok(())
        },
    );
}

#[test]
fn project_agents_none_reaches_a_list_its_owner_cannot() {
    check(
        "project agents: no agent reaches a list its owner cannot, before or after anybody leaves",
        (
            prop::collection::vec(list_access(), 0..4),
            project(),
            prop::collection::vec(person(), 0..4),
            person(),
        ),
        |(lists, mut project, owners, leaver)| {
            // Agents get in only the way the rule lets them in: each is brought by its owner.
            let mut agents = Vec::new();
            for (index, owner) in owners.into_iter().enumerate() {
                let agent = ProjectAgent {
                    shared: false,
                    owner_id: Some(owner.clone()),
                };
                let change = Change::Add {
                    role: GivenRole::Member,
                    is_agent: true,
                    agent: Some(agent.clone()),
                };
                if may(&owner, &project, ProjectKind::Ordinary, &change).is_ok() {
                    let id = format!("agent-{index}");
                    project = with_agent(&project, &id, &agent);
                    agents.push((id, owner));
                }
            }
            let lists = named(lists);
            let going = departure(ME, &leaver, &project, &lists);
            let mut after = without(&project, &leaver);
            for agent in &going.agents {
                after = without(&after, agent);
            }
            for project in [&project, &after] {
                for list in &lists {
                    let list = in_project(&list.access, Some(project));
                    for (agent, owner) in &agents {
                        let reach = |who: &str| {
                            (
                                can_view_list(who, &list),
                                has_explicit_list_role(who, &list),
                                can_manage_list(who, &list),
                            )
                        };
                        let (agents, owners) = (reach(agent), reach(owner));
                        prop_assert!(!agents.0 || owners.0, "{} opens more than {}", agent, owner);
                        prop_assert!(!agents.1 || owners.1, "{} edits more than {}", agent, owner);
                        prop_assert!(!agents.2, "{} manages a list", agent);
                    }
                }
            }
            // Exactly the leaver's agents go, and nobody else's.
            for (agent, owner) in &agents {
                prop_assert_eq!(going.agents.contains(agent), *owner == leaver);
            }
            Ok(())
        },
    );
}

#[test]
fn project_agents_are_offered_no_more_on_a_list_than_their_owner_has() {
    check(
        "project agents: admin of a list is offered for an agent only where its owner has it by a seat",
        (ordinary_list(), project(), project_agent(), project_kind()),
        |(list, project, agent, kind)| {
            let project = with_agent(&project, "agent", &agent);
            let said = roster(ME, &in_project(&list, Some(&project)), kind);
            for row in said.from_project.iter().filter(|row| row.agent.is_some()) {
                prop_assert!(row.project_role_choices.is_empty());
                prop_assert!(!row.can_remove, "taken off one list");
                if let (Some(owner), false) = (agent.owner(), row.list_role_choices.is_empty()) {
                    prop_assert!(can_manage_list(owner, &private(&in_project(&list, None))));
                }
            }
            Ok(())
        },
    );
}

#[test]
fn project_agents_only_me_means_nobody_but_the_owner() {
    check(
        "project agents: under \"only me\" for the project nobody but the owner gives it work",
        (
            list_access(),
            project(),
            personal_agent(),
            any::<bool>(),
            role_text(),
        ),
        |(list, project, mut agent, unset, my_role)| {
            agent.project_work_from = (!unset).then_some(WorkFrom::OnlyMe);
            if agent.owner_id == ME {
                agent.owner_id = STRANGER.into();
            }
            let described = ProjectAgent {
                shared: false,
                owner_id: Some(agent.owner_id.clone()),
            };
            // With me in every role on the list, and in the project in any role, its owner included.
            let joined = with(&with_agent(&project, &agent.id, &described), ME, my_role);
            let mut owned = joined.clone();
            owned.owner_id = Some(ME.into());
            for project in [&joined, &owned] {
                for (role, owner) in [
                    (None, false),
                    (Some("viewer"), false),
                    (Some("member"), false),
                    (Some("admin"), false),
                    (None, true),
                ] {
                    let list = in_project(&as_role(&list, role, owner), Some(project));
                    prop_assert!(
                        !may_give_work(ME, &agent, &list, &[]).allowed,
                        "allowed as {role:?}"
                    );
                }
            }
            Ok(())
        },
    );
}

#[test]
fn project_agents_a_seat_of_its_own_decides_on_its_list() {
    check(
        "project agents: the project's choice counts unless the agent has its own seat on the list",
        (list_access(), project(), personal_agent(), any::<bool>()),
        |(mut list, project, agent, seated)| {
            let described = ProjectAgent {
                shared: false,
                owner_id: Some(agent.owner_id.clone()),
            };
            if seated {
                list.list_members.push(ListMembership {
                    user_id: agent.id.clone(),
                    role: Some("member".into()),
                    user: None,
                });
            }
            let list = in_project(&list, Some(&with_agent(&project, &agent.id, &described)));
            let counts = if seated {
                agent.work_from
            } else {
                agent.project_work_from
            };
            let agreed = agent.owner_id == ME || counts == Some(WorkFrom::EveryoneOnList);
            let allowed = may_give_work(ME, &agent, &list, &[]).allowed;
            prop_assert_eq!(allowed, has_explicit_list_role(ME, &list) && agreed);
            let rows = picker(ME, std::slice::from_ref(&agent), &list, &[]);
            prop_assert_eq!(rows.len(), 1);
            prop_assert_eq!(
                rows[0].can_pick,
                allowed && agent.is_connected != Some(false)
            );
            Ok(())
        },
    );
}

// ---------------------------------------------------------------------------------------------
// Personal agents (ADEV-1376)
// ---------------------------------------------------------------------------------------------

fn work_from() -> impl Strategy<Value = Option<WorkFrom>> {
    prop::sample::select(vec![
        None,
        Some(WorkFrom::OnlyMe),
        Some(WorkFrom::EveryoneOnList),
    ])
}

/// An agent of anybody's, the person asking included, or of somebody no list mentions.
fn personal_agent() -> impl Strategy<Value = PersonalAgent> {
    (
        prop::sample::select(vec!["me", "ann", "bob", "stranger", ""]),
        work_from(),
        work_from(),
        prop::sample::select(vec![None, Some(true), Some(false)]),
    )
        .prop_map(
            |(owner_id, work_from, project_work_from, is_connected)| PersonalAgent {
                id: "agent".into(),
                owner_id: owner_id.into(),
                work_from,
                project_work_from,
                is_connected,
                ..PersonalAgent::default()
            },
        )
}

#[test]
fn personal_agents_only_me_means_nobody_but_the_owner() {
    check(
        "personal agents: under \"only me\" nobody but the owner gives it work, whatever their role",
        (list_access(), personal_agent(), any::<bool>()),
        |(list, mut agent, unset)| {
            agent.work_from = (!unset).then_some(WorkFrom::OnlyMe);
            if agent.owner_id == ME {
                agent.owner_id = STRANGER.into();
            }
            // The list as it came, and then with me in every role on it, its owner included.
            for (role, list) in [
                ("as drawn", list.clone()),
                ("viewer", as_role(&list, Some("viewer"), false)),
                ("member", as_role(&list, Some("member"), false)),
                ("admin", as_role(&list, Some("admin"), false)),
                ("owner", as_role(&list, None, true)),
            ] {
                let verdict = may_give_work(ME, &agent, &list, &[]);
                prop_assert!(!verdict.allowed, "allowed as {role}");
                prop_assert!(verdict.reason.is_some(), "refused as {role} with no reason");
            }
            Ok(())
        },
    );
}

#[test]
fn personal_agents_giving_work_needs_a_seat_and_the_owners_yes() {
    check(
        "personal agents: giving work needs a seat on the list and the owner's yes, and no more",
        (list_access(), personal_agent()),
        |(list, agent)| {
            let agreed = agent.owner_id == ME || agent.work_from == Some(WorkFrom::EveryoneOnList);
            let allowed = may_give_work(ME, &agent, &list, &[]).allowed;
            prop_assert_eq!(allowed, has_explicit_list_role(ME, &list) && agreed);
            if role_in_list(ME, &list) == Some(ListRole::Viewer) {
                prop_assert!(!allowed, "a viewer gave it work");
            }
            prop_assert!(!may_give_work("", &agent, &list, &[]).allowed);
            Ok(())
        },
    );
}

#[test]
fn personal_agents_only_the_owner_adds_one() {
    check(
        "personal agents: only its owner adds one, and only to a list they can edit",
        (list_access(), personal_agent()),
        |(list, agent)| {
            let allowed = may_add(ME, &agent, &list).allowed;
            prop_assert_eq!(
                allowed,
                has_explicit_list_role(ME, &list) && agent.owner_id == ME
            );
            prop_assert!(!may_add("", &agent, &list).allowed);
            Ok(())
        },
    );
}

#[test]
fn personal_agents_the_picker_never_offers_what_would_be_refused() {
    check(
        "personal agents: the picker offers exactly what may be given work and is connected",
        (list_access(), personal_agent()),
        |(mut list, agent)| {
            list.list_members.push(ListMembership {
                user_id: agent.id.clone(),
                role: Some("member".into()),
                user: None,
            });
            let rows = picker(ME, std::slice::from_ref(&agent), &list, &[]);
            prop_assert_eq!(rows.len(), 1);
            let may = may_give_work(ME, &agent, &list, &[]).allowed;
            prop_assert_eq!(rows[0].can_pick, may && agent.is_connected != Some(false));
            prop_assert_eq!(rows[0].can_pick, rows[0].reason.is_none());
            Ok(())
        },
    );
}

// ---------------------------------------------------------------------------------------------
// Waiting and claims
// ---------------------------------------------------------------------------------------------

/// "Now" for the Waiting rules: an argument, never a clock.
const NOW: i64 = 1_800_000_000;

fn near_now() -> impl Strategy<Value = Timestamp> {
    // Exactly now, and a second either side of it, are the edges that matter.
    prop_oneof![Just(0i64), Just(-1i64), Just(1i64), -400_000..400_000i64]
        .prop_map(|offset| instant(NOW + offset))
}

fn blocker() -> impl Strategy<Value = Blocker> {
    (
        prop::sample::select(vec!["b1", "b2", "b3"]),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(id, completed, merged)| Blocker::new(id, completed).with_code_merged(merged))
}

/// Blockers as the server holds them: one row per id.
fn blockers() -> impl Strategy<Value = Vec<Blocker>> {
    prop::collection::vec(blocker(), 0..4).prop_map(|mut held| {
        let mut seen = Vec::new();
        held.retain(|blocker| {
            let fresh = !seen.contains(&blocker.id);
            seen.push(blocker.id.clone());
            fresh
        });
        held
    })
}

fn task() -> impl Strategy<Value = Task> {
    (
        prop::sample::select(vec![
            None,
            Some("ready"),
            Some("waiting"),
            Some("waiting"),
            Some("doing"),
            Some(""),
        ]),
        prop::option::of(near_now()),
        prop::sample::select(vec![None, Some("jon"), Some("agent"), Some("")]),
        prop_oneof![9 => Just(false), 1 => Just(true)],
    )
        .prop_map(|(role, due, assignee, completed)| Task {
            status_role: role.map(str::to_string),
            due_date_time: due,
            assignee_id: assignee.map(str::to_string),
            completed,
            ..Task::new("t", "t")
        })
}

fn change() -> impl Strategy<Value = StatusChange> {
    (
        prop::sample::select(vec![
            None,
            Some(None),
            Some(Some("waiting")),
            Some(Some("waiting")),
            Some(Some("ready")),
            Some(Some("doing")),
            Some(Some("")),
        ]),
        prop::option::of(prop::option::of(near_now())),
        blockers(),
        prop::collection::vec(prop::sample::select(vec!["b1", "b2", "b3"]), 0..3),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(role, due, add, remove, keep, on_board)| StatusChange {
            status_role: role.map(|role| role.map(str::to_string)),
            due_date_time: due,
            add_blockers: add,
            remove_blocker_ids: remove.into_iter().map(str::to_string).collect(),
            keep_assignee: keep,
            on_board,
        })
}

fn holder() -> impl Strategy<Value = Option<String>> {
    prop::sample::select(vec![None, Some("agent"), Some("")]).prop_map(|id| id.map(str::to_string))
}

/// A task's Waiting-relevant state, so a write can be applied and applied again.
#[derive(Debug, Clone, PartialEq)]
struct State {
    role: Option<String>,
    assignee: Option<String>,
    due: Option<Timestamp>,
    blockers: Vec<Blocker>,
}

impl State {
    fn of(task: &Task, blockers: &[Blocker]) -> State {
        State {
            role: task.status_role.clone(),
            assignee: task.assignee_id.clone(),
            due: task.due_date_time,
            blockers: sorted(blockers.to_vec()),
        }
    }

    fn task(&self, completed: bool) -> Task {
        Task {
            status_role: self.role.clone(),
            assignee_id: self.assignee.clone(),
            due_date_time: self.due,
            completed,
            ..Task::new("t", "t")
        }
    }
}

fn sorted(mut blockers: Vec<Blocker>) -> Vec<Blocker> {
    blockers.sort_by(|a, b| a.id.cmp(&b.id));
    blockers
}

fn assignee_after(
    before: &Option<String>,
    write: AssigneeWrite,
    returned: &Option<String>,
) -> Option<String> {
    match write {
        AssigneeWrite::Keep => before.clone(),
        AssigneeWrite::Clear => None,
        AssigneeWrite::Return => returned.clone(),
    }
}

#[test]
fn waiting_no_write_leaves_a_task_waiting_with_nothing_to_wait_on() {
    check(
        "waiting: no write leaves a task in Waiting with nothing to wait on",
        (task(), blockers(), change(), holder()),
        |(task, held, change, return_to)| {
            let now = instant(NOW);
            let after = blockers_after(&held, &change);
            let due = change.due_date_time.unwrap_or(task.due_date_time);
            for resolved in [
                resolve_status_write(&task, &held, &change, now),
                resolve_status_write_returning(&task, &held, &change, return_to.as_deref(), now),
            ]
            .into_iter()
            .flatten()
            {
                let waiting = resolved.status_role.as_deref() == Some("waiting") && !task.completed;
                prop_assert!(
                    !waiting || has_wait_condition(due, &after, now),
                    "left waiting with no condition: {resolved:?}"
                );
            }
            Ok(())
        },
    );
    check(
        "waiting: settling never leaves a task in Waiting with nothing to wait on",
        (task(), blockers(), holder()),
        |(task, held, return_to)| {
            let now = instant(NOW);
            for settled in [
                settle(&task, &held, now),
                settle_returning(&task, &held, return_to.as_deref(), now),
            ] {
                let waiting = settled.status_role.as_deref() == Some("waiting") && !task.completed;
                prop_assert!(
                    !waiting || has_wait_condition(task.due_date_time, &held, now),
                    "left waiting with no condition: {settled:?}"
                );
            }
            Ok(())
        },
    );
}

#[test]
fn waiting_applying_the_same_write_twice_changes_nothing_more() {
    check(
        "waiting: applying the same write twice changes nothing more",
        (task(), blockers(), change(), holder(), any::<bool>()),
        |(task, held, change, return_to, returning)| {
            let now = instant(NOW);
            let resolve = |task: &Task, held: &[Blocker]| {
                if returning {
                    resolve_status_write_returning(task, held, &change, return_to.as_deref(), now)
                } else {
                    resolve_status_write(task, held, &change, now)
                }
            };
            let Ok(first) = resolve(&task, &held) else {
                // Refused: nothing was written, so there is nothing to repeat.
                return Ok(());
            };
            let once = State {
                role: first.status_role.clone(),
                assignee: assignee_after(
                    &task.assignee_id,
                    first.assignee,
                    &first.return_assignee_id,
                ),
                due: change.due_date_time.unwrap_or(task.due_date_time),
                blockers: sorted(blockers_after(&held, &change)),
            };
            let twice = match resolve(&once.task(task.completed), &once.blockers) {
                // A replay that is refused writes nothing.
                Err(_) => once.clone(),
                Ok(second) => State {
                    role: second.status_role.clone(),
                    assignee: assignee_after(
                        &once.assignee,
                        second.assignee,
                        &second.return_assignee_id,
                    ),
                    due: change.due_date_time.unwrap_or(once.due),
                    blockers: sorted(blockers_after(&once.blockers, &change)),
                },
            };
            prop_assert_eq!(&once, &twice);
            let _ = State::of(&task, &held);
            Ok(())
        },
    );
    check(
        "waiting: settling twice changes nothing more",
        (task(), blockers(), holder(), any::<bool>()),
        |(task, held, return_to, returning)| {
            let now = instant(NOW);
            let settle_it = |task: &Task| {
                if returning {
                    settle_returning(task, &held, return_to.as_deref(), now)
                } else {
                    settle(task, &held, now)
                }
            };
            let first = settle_it(&task);
            let once = State {
                role: first.status_role.clone(),
                assignee: assignee_after(
                    &task.assignee_id,
                    first.assignee,
                    &first.return_assignee_id,
                ),
                due: task.due_date_time,
                blockers: sorted(held.clone()),
            };
            let second = settle_it(&once.task(task.completed));
            let twice = State {
                role: second.status_role.clone(),
                assignee: assignee_after(
                    &once.assignee,
                    second.assignee,
                    &second.return_assignee_id,
                ),
                ..once.clone()
            };
            prop_assert_eq!(&once, &twice);
            Ok(())
        },
    );
}
