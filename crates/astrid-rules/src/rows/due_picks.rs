//! The quick date and time choices.
//!
//! Ported from `astrid-ios/Astrid App/Core/Layout/DueDateQuickPicks.swift` (task ea4f5124).
//!
//! iOS kept these as private arrays inside its date and time pickers. That was fine while iOS was
//! the only place they existed — but the Mac detail offered a bare picker with no quick choices at
//! all, and the obvious way to fix that is to retype the lists over there, which is how two
//! platforms come to disagree about what "Next week" means. So they live in one place, with the
//! arithmetic beside them, and this crate is the third client to read the same list.
//!
//! **The set and order are iOS's** (`DueDateQuickPicks.dateOptions`): Today, Tomorrow, In 3 days,
//! Next week — and no "No due date", which iOS does not offer among the quick picks
//! (`docs/CONTRACTS.md` D26, resolved toward iOS 2026-10-03). Clearing a date is still a write the
//! shell can make (`dueDateTime: null`); it is just not one of these rows.
//!
//! Storage is unchanged by that decision: iOS's `setQuickDate` writes the reader's calendar day at
//! UTC midnight, exactly as [`all_day_pick`] does.
//!
//! Titles are keys, never words. The shell resolves them, the same way it resolves
//! [`super::DueLabel`].

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::{Offset, TimeZone};
use jiff::Timestamp;
use serde::Serialize;

/// `day` moved by whole calendar days, held at the edge of the calendar rather than failing.
fn plus_days(day: Date, days: i64) -> Date {
    crate::model::date::days_after_or_same(day, days)
}

/// A quick date choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateOption {
    /// A resource key. Never a literal: these reach the screen on three platforms.
    pub title_key: &'static str,
    /// Whole days from today. 0 is today.
    pub days_from_today: i64,
}

/// The choices, in iOS's order — see the module note.
pub const DATE_OPTIONS: [DateOption; 4] = [
    DateOption {
        title_key: "picker.today",
        days_from_today: 0,
    },
    DateOption {
        title_key: "picker.tomorrow",
        days_from_today: 1,
    },
    DateOption {
        title_key: "picker.in_3_days",
        days_from_today: 3,
    },
    DateOption {
        title_key: "picker.next_week",
        days_from_today: 7,
    },
];

/// A quick time choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeOption {
    pub title_key: &'static str,
    /// On a 24-hour clock.
    pub hour: u32,
}

pub const TIME_OPTIONS: [TimeOption; 4] = [
    TimeOption {
        title_key: "picker.morning",
        hour: 9,
    },
    TimeOption {
        title_key: "picker.afternoon",
        hour: 14,
    },
    TimeOption {
        title_key: "picker.evening",
        hour: 18,
    },
    TimeOption {
        title_key: "picker.night",
        hour: 21,
    },
];

/// One quick date row as a picker draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DatePick {
    pub title_key: &'static str,
    pub days_from_today: i64,
    /// What picking it writes: the reader's day, as an all-day date at UTC midnight.
    pub due_date_time: String,
    pub is_all_day: bool,
    pub is_selected: bool,
}

/// One quick time row as a picker draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct TimePick {
    pub title_key: &'static str,
    pub hour: u32,
    /// What picking it writes: that hour on the task's own day.
    pub due_date_time: String,
    pub is_selected: bool,
}

/// What the time and date pickers offer for one due date: the App door's `dueDateOptions` answer,
/// computed from the date alone (ADEV-1189).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DueOptions {
    pub is_all_day: bool,
    pub due_date_time: Option<String>,
    pub dates: Vec<DatePick>,
    pub times: Vec<TimePick>,
}

/// The quick date and time picks for a due date held by an editor (or a task).
///
/// A date pick is iOS's (D48): the reader's calendar day, `n` days on, as an all-day date at UTC
/// midnight. A time pick is that hour on the date's own day — an all-day date's calendar day (never
/// the local reading of its UTC midnight), a timed date's local day, or today when there is none.
/// An all-day date has no time, so no time is ticked until one is chosen.
///
/// `zone` resolves each hour with its day's offset (AITD-561); `offset` is the reader's offset now,
/// for the day count the dates are ticked by.
pub fn options(
    due: Option<Timestamp>,
    is_all_day: bool,
    now: Timestamp,
    zone: &TimeZone,
    offset: Offset,
) -> DueOptions {
    let dates = DATE_OPTIONS
        .iter()
        .map(|option| {
            let days = option.days_from_today;
            DatePick {
                title_key: option.title_key,
                days_from_today: days,
                due_date_time: crate::model::date::format(all_day_pick(days, now, zone)),
                is_all_day: true,
                is_selected: due
                    .is_some_and(|due| super::day_offset(due, is_all_day, now, offset) == days),
            }
        })
        .collect();

    let day_anchor = time_anchor(due, is_all_day, now, zone);
    let times = TIME_OPTIONS
        .iter()
        .map(|option| TimePick {
            title_key: option.title_key,
            hour: option.hour,
            due_date_time: crate::model::date::format(with_hour(option.hour, day_anchor, zone)),
            is_selected: !is_all_day
                && due.is_some_and(|due| {
                    i64::from(zone.to_datetime(due).hour()) == i64::from(option.hour)
                }),
        })
        .collect();

    DueOptions {
        is_all_day,
        due_date_time: due.map(crate::model::date::format),
        dates,
        times,
    }
}

/// The instant a quick date pick means, for an **all-day** task.
///
/// The reader's calendar day, `days` on, stored the way all-day dates are stored: midnight UTC.
/// Adding days to the day rather than seconds to the instant is what keeps "Tomorrow" on the right
/// date across a daylight-saving boundary, where a day is 23 or 25 hours.
pub fn all_day_pick(days: i64, now: Timestamp, zone: &TimeZone) -> Timestamp {
    let day = plus_days(zone.to_datetime(now).date(), days);
    crate::model::date::all_day_instant(day)
}

/// The instant a quick date pick means for a **timed** task, keeping the time of day it already
/// had.
///
/// Picking a date must not silently discard a time the person already set — which is what
/// replacing the whole instant would do.
pub fn timed_pick(days: i64, current: Timestamp, zone: &TimeZone) -> Timestamp {
    let local = zone.to_datetime(current);
    let day = plus_days(local.date(), days);
    to_utc(day, local.time(), zone)
}

/// Set the hour on a due date, zeroing minutes: "Morning" means 09:00, not 09:37.
///
/// In the reader's zone, because that is where "morning" means anything. A task set to the morning
/// in Auckland is not due at 09:00 UTC.
/// The instant a chosen calendar day means for this task.
///
/// A calendar hands back a DAY. What that day means depends on the task, and getting it wrong is
/// the bug this exists to prevent twice over:
///
/// - An **all-day** task stores a calendar date, so the day is written as one. Reading it back
///   anywhere west of UTC must give the same date, which is what [`crate::model::date`] is for.
/// - A **timed** task keeps its time of day. Picking "the 14th" on a task due at 17:00 means
///   the 14th at 17:00, not the 14th at midnight — silently discarding a time somebody set is
///   the same mistake the quick picks already avoid.
///
/// A timed task with no date yet has no time to keep, so it falls back to the day itself.
pub fn on_day(
    day: Date,
    current: Option<Timestamp>,
    is_all_day: bool,
    zone: &TimeZone,
) -> Timestamp {
    if is_all_day {
        return crate::model::date::all_day_instant(day);
    }
    let Some(current) = current else {
        return crate::model::date::all_day_instant(day);
    };
    let time = zone.to_datetime(current).time();
    to_utc(day, time, zone)
}

pub fn with_hour(hour: u32, current: Timestamp, zone: &TimeZone) -> Timestamp {
    with_time(hour, 0, current, zone)
}

/// Taking the time off a timed due date, keeping the day the reader sees it on (task 0616f2d1).
///
/// The task's **local** day, re-expressed as UTC midnight — the way an all-day date is stored.
/// Neither of the two obvious shortcuts works:
///
/// - Keeping the instant and flipping `isAllDay` moves the date. Nothing normalises the pair —
///   not `TaskChanges::apply`, not web's PATCH route — and every all-day consumer reads the
///   **UTC** day through [`crate::model::date::all_day_date`]. A task due 20:00 in California is
///   `03:00Z` the next day, so it would read back as tomorrow; one due 07:00 in Tokyo, as
///   yesterday.
/// - Local midnight is the mistake web makes today (`setHours(0,0,0,0)`), and the one the Apple
///   apps made before `docs/CONTRACTS.md` D12.
///
/// This is `push_due`'s timed branch (`external::decisions`), which has pushed the same day to
/// Google all along.
///
/// **Takes a timed instant.** An instant that is already an all-day date would go backwards west
/// of UTC, where UTC midnight reads as the previous afternoon; [`time_anchor`] is what turns an
/// all-day task into a valid input, and the caller that has an `is_all_day` flag should simply
/// leave such a task alone.
pub fn to_all_day(due: Timestamp, zone: &TimeZone) -> Timestamp {
    crate::model::date::all_day_instant(zone.to_datetime(due).date())
}

/// As [`with_hour`], keeping a minute too — what a time picker hands back (AATD-25).
pub fn with_time(hour: u32, minute: u32, current: Timestamp, zone: &TimeZone) -> Timestamp {
    let local = zone.to_datetime(current);
    let time = clock(hour.min(23), minute.min(59));
    to_utc(local.date(), time, zone)
}

/// A time of day, already within range: the callers clamp the hour and minute first.
fn clock(hour: u32, minute: u32) -> Time {
    let part = |value: u32| i8::try_from(value).unwrap_or(0);
    Time::new(part(hour), part(minute), 0, 0).unwrap_or(Time::midnight())
}

/// The instant whose local day a chosen time goes on: an all-day task's calendar date (noon of
/// it, so the local reading of its UTC midnight — the day before, west of UTC — never wins), a
/// timed task's own instant, or now when there is no date.
pub fn time_anchor(
    due: Option<Timestamp>,
    is_all_day: bool,
    now: Timestamp,
    zone: &TimeZone,
) -> Timestamp {
    match due {
        Some(due) if is_all_day => {
            let noon = clock(12, 0);
            to_utc(crate::model::date::all_day_date(due), noon, zone)
        }
        Some(due) => due,
        None => now,
    }
}

/// A local time on a calendar day, as an instant — with that day's offset in `zone` (AITD-561).
/// For callers outside the picks that set a time on a day, such as a list's default due time.
pub fn local_time_on(day: Date, time: Time, zone: &TimeZone) -> Timestamp {
    to_utc(day, time, zone)
}

fn to_utc(day: Date, time: Time, zone: &TimeZone) -> Timestamp {
    let local = day.to_datetime(time);
    resolve(local, zone)
        // Every zone the database knows has a reading within a few hours of any local time, so
        // this is unreachable except at the very edge of the calendar; it keeps the function
        // total rather than panicking.
        .or_else(|| Offset::UTC.to_timestamp(local).ok())
        .unwrap_or(Timestamp::MIN)
}

/// A local time on its own day, in a named zone (AITD-561).
///
/// With **that day's** offset rather than today's: "09:00 on Sunday" read on the Tuesday before
/// US clocks go back is 09:00 PST, and today's PDT would put it at 08:00. A zone, not a
/// fixed offset, is what knows the difference; a fixed offset has no changes and reads as before.
///
/// The hour a change repeats takes its first reading — the one the clock shows first. The hour
/// it skips does not exist, so the time is read with the offset in force just before the gap,
/// which moves it on by the gap's length (02:30 on a spring-forward night is 03:30), as
/// Foundation and JavaScript's `Date` do, rather than the choice being dropped. That is jiff's
/// "compatible" resolution, so it is what `to_timestamp` does.
fn resolve(local: DateTime, zone: &TimeZone) -> Option<Timestamp> {
    zone.to_timestamp(local).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::date;
    fn fixed(hours: i32) -> TimeZone {
        TimeZone::fixed(Offset::from_seconds(hours * 3600).expect("an offset"))
    }

    fn named(name: &str) -> TimeZone {
        TimeZone::get(name).expect("a zone the bundled database knows")
    }

    fn california() -> TimeZone {
        fixed(-7)
    }

    fn day(year: i16, month: i8, d: i8) -> Date {
        Date::new(year, month, d).expect("a real day")
    }

    /// `at` as the reader's `format` ("2026-09-14 17:00") reads it in `zone`.
    fn reading(at: Timestamp, zone: &TimeZone, format: &str) -> String {
        at.to_zoned_datetime(zone.clone())
            .strftime(format)
            .to_string()
    }

    /// AATD-25. A time picker hands back an hour AND a minute; both are kept.
    #[test]
    fn aatd_25_a_chosen_time_keeps_its_minutes_on_the_tasks_day() {
        // A timed task on the 14th at 17:00 California, moved to 08:45 — still the 14th.
        let current = date::parse("2026-12-15T01:00:00Z").expect("a date");
        let picked = with_time(8, 45, current, &california());
        assert_eq!(date::format(picked), "2026-12-14T15:45:00Z");
    }

    /// The day a time goes on: an all-day task's calendar date (not the local reading of its UTC
    /// midnight, which is the day before west of UTC), a timed task's own day, or today.
    #[test]
    fn aatd_25_the_time_goes_on_the_tasks_own_day() {
        let now = date::parse("2026-12-01T18:00:00Z").expect("a date");
        let christmas = date::all_day_instant(day(2026, 12, 25));
        let anchor = time_anchor(Some(christmas), true, now, &california());
        assert_eq!(
            date::format(with_time(14, 30, anchor, &california())),
            "2026-12-25T21:30:00Z"
        );
        let anchor = time_anchor(None, false, now, &california());
        assert_eq!(
            date::format(with_time(14, 30, anchor, &california())),
            "2026-12-01T21:30:00Z"
        );
    }

    /// An all-day task stores a calendar date, and it has to read back as the same date west of
    /// UTC — which is the whole reason `date::all_day_instant` exists.
    #[test]
    fn an_all_day_task_takes_the_day_itself() {
        let picked = on_day(day(2026, 12, 25), None, true, &california());
        assert_eq!(date::all_day_date(picked), day(2026, 12, 25));
        assert_eq!(date::format(picked), "2026-12-25T00:00:00Z");
    }

    /// Picking "the 14th" on a task due at 17:00 means the 14th at 17:00. Discarding the time
    /// silently is the mistake the quick picks already avoid.
    #[test]
    fn a_timed_task_keeps_its_time_of_day() {
        // 17:00 in California on the 7th.
        let current = date::parse("2026-09-08T00:00:00Z").expect("an instant");
        let picked = on_day(day(2026, 9, 14), Some(current), false, &california());

        assert_eq!(
            reading(picked, &california(), "%Y-%m-%d %H:%M"),
            "2026-09-14 17:00",
        );
    }

    /// A timed task with no date has no time to keep, so the day itself is the honest answer
    /// rather than midnight-in-some-zone.
    #[test]
    fn a_timed_task_with_no_date_takes_the_day() {
        let picked = on_day(day(2026, 9, 14), None, false, &california());
        assert_eq!(date::all_day_date(picked), day(2026, 9, 14));
    }

    /// Task 0616f2d1. Taking the time off a task keeps the day the reader sees it on — which is
    /// their LOCAL day re-expressed as UTC midnight, not the raw instant with a flag flipped.
    /// A task due 20:00 in California is 03:00Z the next day; written back unchanged it reads as
    /// tomorrow, because every all-day consumer goes through `date::all_day_date`, which reads UTC.
    #[test]
    fn task_0616f2d1_clearing_a_time_west_of_utc_keeps_the_readers_day() {
        // 20:00 on the 14th in California is 03:00 on the 15th in UTC.
        let evening = at("2026-12-15T03:00:00Z");
        assert_eq!(
            date::format(to_all_day(evening, &california())),
            "2026-12-14T00:00:00Z"
        );
        assert_eq!(
            date::all_day_date(to_all_day(evening, &california())),
            day(2026, 12, 14),
            "and it reads back as the same day it was shown on"
        );
    }

    /// The mirror image, east of UTC: a task due 07:00 in Tokyo is the previous day in UTC, and
    /// keeping the raw instant would move it back a day.
    #[test]
    fn task_0616f2d1_clearing_a_time_east_of_utc_keeps_the_readers_day() {
        let tokyo = fixed(9);
        // 07:00 on the 15th in Tokyo is 22:00 on the 14th in UTC.
        let morning = at("2026-12-14T22:00:00Z");
        assert_eq!(
            date::format(to_all_day(morning, &tokyo)),
            "2026-12-15T00:00:00Z"
        );
    }

    /// The hazard the doc comment names, pinned so nobody "simplifies" the caller's guard away:
    /// handed an instant that is ALREADY an all-day date, this walks the date backwards west of
    /// UTC, because UTC midnight reads as the previous afternoon there. Only a timed instant goes
    /// in — [`time_anchor`] is what turns an all-day task into one.
    #[test]
    fn task_0616f2d1_an_all_day_instant_is_not_a_valid_input() {
        let christmas = date::all_day_instant(day(2026, 12, 25));
        assert_eq!(
            date::all_day_date(to_all_day(christmas, &california())),
            day(2026, 12, 24),
            "which is why the caller must not pass one"
        );
        // Through the anchor, which is how the command reaches it, the day is kept.
        let anchor = time_anchor(
            Some(christmas),
            true,
            at("2026-12-01T18:00:00Z"),
            &california(),
        );
        assert_eq!(
            date::format(to_all_day(anchor, &california())),
            "2026-12-25T00:00:00Z"
        );
    }

    /// The reader's zone decides, not the server's.
    #[test]
    fn the_time_is_kept_in_the_readers_zone() {
        let current = date::parse("2026-09-08T09:30:00Z").expect("an instant");
        let picked = on_day(day(2026, 9, 20), Some(current), false, &utc());
        assert_eq!(reading(picked, &utc(), "%H:%M"), "09:30");
    }

    fn at(instant: &str) -> Timestamp {
        date::parse(instant).expect("an instant")
    }

    fn utc() -> TimeZone {
        TimeZone::UTC
    }

    /// D26, resolved toward iOS (`DueDateQuickPicks.dateOptions`): four dates and no clearing
    /// choice. Storage is unchanged — iOS's `setQuickDate` also writes the reader's day at UTC
    /// midnight.
    #[test]
    fn d26_due_date_quick_picks_are_ios_four() {
        let picks: Vec<(&str, i64)> = DATE_OPTIONS
            .iter()
            .map(|option| (option.title_key, option.days_from_today))
            .collect();
        assert_eq!(
            picks,
            vec![
                ("picker.today", 0),
                ("picker.tomorrow", 1),
                ("picker.in_3_days", 3),
                ("picker.next_week", 7),
            ]
        );
    }

    #[test]
    fn the_times_are_the_four_the_other_clients_offer() {
        let hours: Vec<u32> = TIME_OPTIONS.iter().map(|option| option.hour).collect();
        assert_eq!(hours, vec![9, 14, 18, 21]);
    }

    #[test]
    fn an_all_day_pick_lands_on_the_readers_day_at_midnight_utc() {
        let california = fixed(-7);
        // 22:00 on the 7th in California is 05:00 on the 8th in UTC.
        let evening = at("2026-09-08T05:00:00Z");

        assert_eq!(
            date::format(all_day_pick(0, evening, &california)),
            "2026-09-07T00:00:00Z",
            "today is the 7th where the person is"
        );
        assert_eq!(
            date::format(all_day_pick(1, evening, &california)),
            "2026-09-08T00:00:00Z"
        );
        assert_eq!(
            date::format(all_day_pick(7, evening, &california)),
            "2026-09-14T00:00:00Z"
        );
    }

    /// Picking a date must not silently discard a time the person already set.
    #[test]
    fn a_timed_pick_keeps_the_time_of_day() {
        let current = at("2026-09-07T14:30:00Z");
        assert_eq!(
            date::format(timed_pick(1, current, &utc())),
            "2026-09-08T14:30:00Z"
        );
    }

    /// Morning means 09:00 where the reader is. A task set to the morning in Auckland is not due
    /// at 09:00 UTC.
    #[test]
    fn a_time_pick_is_in_the_readers_zone_and_zeroes_the_minutes() {
        let auckland = fixed(12);
        let current = at("2026-09-07T02:37:00Z"); // 14:37 on the 7th in Auckland

        assert_eq!(
            date::format(with_hour(9, current, &auckland)),
            "2026-09-06T21:00:00Z",
            "09:00 on the 7th in Auckland is 21:00 on the 6th in UTC"
        );
    }

    /// Day arithmetic goes through the calendar rather than adding seconds: across a
    /// daylight-saving boundary a day is 23 or 25 hours, and "Tomorrow" lands on the wrong date
    /// twice a year.
    #[test]
    fn adding_a_day_moves_the_calendar_day_not_a_fixed_number_of_seconds() {
        // The Sunday US clocks go forward in 2026.
        let california = fixed(-8);
        let before = at("2026-03-08T06:00:00Z"); // 22:00 on the 7th in California
        assert_eq!(
            date::all_day_date(all_day_pick(1, before, &california)),
            day(2026, 3, 8)
        );
    }

    /// AITD-561. A time goes on its day with THAT day's offset, not today's. Read in PDT on
    /// 2026-10-27, "Morning" on Sunday 2026-11-01 — the day US clocks go back — is 09:00 PST,
    /// 17:00Z. With today's −07:00 it was 16:00Z, 08:00 on the phone.
    #[test]
    fn aitd_561_morning_across_a_dst_change_is_nine_local() {
        let la = named("America/Los_Angeles");
        let current = at("2026-11-01T10:37:00Z"); // 03:37 PST on the 1st
        assert_eq!(
            date::format(with_hour(9, current, &la)),
            "2026-11-01T17:00:00Z"
        );
        assert_eq!(
            date::format(with_time(18, 0, current, &la)),
            "2026-11-02T02:00:00Z"
        );
    }

    /// AITD-561. "Tomorrow" on a timed task keeps the local time of day across the change.
    #[test]
    fn aitd_561_a_timed_pick_keeps_the_local_time_across_a_dst_change() {
        let la = named("America/Los_Angeles");
        let saturday_5pm_pdt = at("2026-11-01T00:00:00Z");
        assert_eq!(
            date::format(timed_pick(1, saturday_5pm_pdt, &la)),
            "2026-11-02T01:00:00Z",
            "17:00 PST on Sunday"
        );
        // And a calendar day chosen across it.
        assert_eq!(
            date::format(on_day(day(2026, 11, 2), Some(saturday_5pm_pdt), false, &la)),
            "2026-11-03T01:00:00Z"
        );
    }

    /// AITD-561. The hour a change repeats takes its first reading; the hour it skips moves on to
    /// the first time that exists, rather than dropping the time.
    #[test]
    fn aitd_561_repeated_and_skipped_hours_still_give_a_time() {
        let la = named("America/Los_Angeles");
        let fall_back = at("2026-11-01T17:00:00Z");
        assert_eq!(
            date::format(with_time(1, 30, fall_back, &la)),
            "2026-11-01T08:30:00Z",
            "01:30 PDT, the first of the two"
        );
        let spring_forward = at("2026-03-08T17:00:00Z");
        assert_eq!(
            date::format(with_time(2, 30, spring_forward, &la)),
            "2026-03-08T10:30:00Z",
            "02:30 does not exist; 03:30 PDT"
        );
    }
}
