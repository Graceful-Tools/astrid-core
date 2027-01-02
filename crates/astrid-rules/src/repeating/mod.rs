//! Next-occurrence math for repeating tasks — the single source of truth on this client.
//!
//! Ported from `astrid-ios/Astrid App/Utilities/RepeatingTaskHandler.swift`
//! (`RepeatingTaskCalculator`), which mirrors `astrid-web/types/repeating.ts` and
//! `astrid-web/lib/repeating-task-handler.ts`. All three must stay behaviour-compatible.
//!
//! **Do not add pattern math anywhere else.** `TaskService::complete` is the only production
//! entry point and delegates here. An inline copy in the iOS `TaskService` once ignored `weekdays`,
//! `month_repeat_type`, `month_weekday` and the yearly `month`/`day`, so a weekly Mon/Wed/Fri task
//! added seven days instead of picking the next selected weekday. Collapsing the logic into one
//! place is what fixed it.
//!
//! ## Calendar arithmetic happens in a zone
//!
//! Every step — a day, a month, "the third Tuesday", "until the 15th" — is taken on the wall
//! clock of a zone the caller names, then turned back into an instant. For an **all-day** task
//! that zone is UTC, because an all-day date is stored as UTC midnight and names a calendar day,
//! not a moment. For a **timed** task it is the person's own zone: "monthly at 2pm" is 2pm on both
//! sides of a daylight-saving change, and the third Tuesday is a Tuesday where they live.
//!
//! Every answer here is exactly the web's, in any zone: since AWTD-1063 web's `types/repeating.ts`
//! steps in the zone its request names, as this does, and its server asks this crate first. The
//! contract fixture, generated here since ADEV-1798, holds the zoned cases. The zone rule itself is the
//! Apple apps', which always calculated in the device's calendar — see `docs/CONTRACTS.md` D1, D3.
//!
//! ## Adding a field to `CustomRepeatingPattern`
//!
//! 1. Teach this calculator to honour it.
//! 2. Add a test here that walks the pattern through several completions — single-step tests
//!    routinely miss what multi-step ones catch.
//! 3. Add a matching test at the `TaskService::complete` level, so the production path is
//!    covered and not just the calculator in isolation.
//! 4. Mirror the change in astrid-web and astrid-ios.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

mod completion;
pub use completion::{completion, next_occurrence, Completion};

/// How often a task repeats. `Custom` defers to [`CustomRepeatingPattern`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeating {
    Never,
    Daily,
    Weekly,
    Monthly,
    Yearly,
    Custom,
}

/// Which date the next occurrence is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatFrom {
    #[serde(rename = "DUE_DATE")]
    DueDate,
    #[serde(rename = "COMPLETION_DATE")]
    CompletionDate,
}

/// When a repeating series stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndCondition {
    Never,
    AfterOccurrences,
    UntilDate,
}

/// A day of the week, named the way the wire names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weekday {
    Sunday,
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
}

/// How a monthly pattern picks its day: the same date each month, or the same weekday-of-week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonthRepeatType {
    SameDate,
    SameWeekday,
}

/// `week_of_month` for "the last <weekday> of the month", after iCalendar's BYDAY=-1MO (AWTD-1295).
/// `5` is NOT the same thing: a month with four Mondays has no 5th, and `5` walks into the next one.
pub const LAST_WEEK_OF_MONTH: i32 = -1;

/// "The third Tuesday", as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthWeekday {
    pub weekday: Weekday,
    /// 1-5 (first through fifth week of the month), or [`LAST_WEEK_OF_MONTH`].
    pub week_of_month: i32,
}

/// The stored custom pattern.
///
/// Every field is optional because the server's column is free-form JSON and older clients wrote
/// subsets of it. A pattern missing what its unit needs yields no next occurrence rather than a
/// guess — see [`calculate_custom_next_occurrence`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomRepeatingPattern {
    /// Always `"custom"` on the wire; carried so a round-trip is lossless.
    pub r#type: Option<String>,
    /// `"days"`, `"weeks"`, `"months"`, `"years"`.
    pub unit: Option<String>,
    /// Every X units.
    pub interval: Option<i32>,
    pub end_condition: Option<EndCondition>,
    pub end_after_occurrences: Option<i32>,
    #[serde(default, with = "crate::model::date::exact_optional")]
    pub end_until_date: Option<Timestamp>,
    /// Weekly patterns: which days are selected.
    pub weekdays: Option<Vec<Weekday>>,
    pub month_repeat_type: Option<MonthRepeatType>,
    /// 1-31, for `SameDate`.
    pub month_day: Option<u32>,
    pub month_weekday: Option<MonthWeekday>,
    /// Yearly patterns: 1-12.
    pub month: Option<u32>,
    /// Yearly patterns: 1-31.
    pub day: Option<u32>,
}

/// End-condition data a simple (non-custom) pattern can also carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimplePatternEndCondition {
    pub end_condition: EndCondition,
    pub end_after_occurrences: Option<i32>,
    #[serde(default, with = "crate::model::date::exact_optional")]
    pub end_until_date: Option<Timestamp>,
}

/// The answer to "this task was just completed — when is it next due?".
///
/// `next_due_date` is `None` exactly when `should_terminate` is true: the series is over and the
/// task stays completed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NextOccurrence {
    #[serde(with = "crate::model::date::optional")]
    pub next_due_date: Option<Timestamp>,
    pub should_terminate: bool,
    pub new_occurrence_count: i32,
}

/// Next occurrence for a simple pattern (daily, weekly, monthly, yearly).
///
/// `Never` and `Custom` are not simple patterns; they yield the anchor unchanged, matching the
/// Swift `default` arm, because the caller routes custom patterns to
/// [`calculate_custom_next_occurrence`] and never asks about `Never`.
pub fn calculate_simple_next_occurrence(
    repeating_type: Repeating,
    current_due_date: Option<Timestamp>,
    completion_date: Timestamp,
    repeat_from: RepeatFrom,
    current_occurrence_count: i32,
    end_data: Option<&SimplePatternEndCondition>,
    zone: &TimeZone,
) -> NextOccurrence {
    let anchor = anchor_date(current_due_date, completion_date, repeat_from, zone);

    let next = match repeating_type {
        Repeating::Daily => adding_days(anchor, 1, zone),
        Repeating::Weekly => adding_days(anchor, 7, zone),
        Repeating::Monthly => adding_months(anchor, 1, zone),
        Repeating::Yearly => adding_years(anchor, 1, zone),
        // Neither is a simple pattern: custom patterns route to
        // `calculate_custom_next_occurrence`, and a task that never repeats is not completed
        // through this path at all. Returning the anchor mirrors the Swift default arm.
        Repeating::Never | Repeating::Custom => anchor,
    };

    let new_occurrence_count = current_occurrence_count + 1;

    let Some(end_data) = end_data else {
        return NextOccurrence {
            next_due_date: Some(next),
            should_terminate: false,
            new_occurrence_count,
        };
    };

    let (should_terminate, new_occurrence_count) =
        check_simple_pattern_end_condition(next, new_occurrence_count, end_data, zone);
    NextOccurrence {
        next_due_date: (!should_terminate).then_some(next),
        should_terminate,
        new_occurrence_count,
    }
}

/// Whether a simple pattern's end condition has been reached.
pub fn check_simple_pattern_end_condition(
    next_due_date: Timestamp,
    new_occurrence_count: i32,
    end_data: &SimplePatternEndCondition,
    zone: &TimeZone,
) -> (bool, i32) {
    let should_terminate = match end_data.end_condition {
        // "Never" outranks the other fields even when they carry values: a series the user said
        // never ends must not be stopped by a stale limit left behind by an earlier edit.
        EndCondition::Never => false,
        EndCondition::AfterOccurrences => end_data
            .end_after_occurrences
            .is_some_and(|max| new_occurrence_count >= max),
        EndCondition::UntilDate => end_data
            .end_until_date
            .is_some_and(|end| is_after_date(next_due_date, end, zone)),
    };
    (should_terminate, new_occurrence_count)
}

/// Next occurrence for a custom pattern.
pub fn calculate_custom_next_occurrence(
    pattern: &CustomRepeatingPattern,
    current_due_date: Option<Timestamp>,
    completion_date: Timestamp,
    repeat_from: RepeatFrom,
    current_occurrence_count: i32,
    zone: &TimeZone,
) -> NextOccurrence {
    let new_occurrence_count = current_occurrence_count + 1;
    let terminated = NextOccurrence {
        next_due_date: None,
        should_terminate: true,
        new_occurrence_count,
    };

    if pattern.end_condition == Some(EndCondition::AfterOccurrences)
        && pattern
            .end_after_occurrences
            .is_some_and(|max| new_occurrence_count >= max)
    {
        return terminated;
    }

    let anchor = anchor_date(current_due_date, completion_date, repeat_from, zone);

    let (Some(unit), Some(interval)) = (pattern.unit.as_deref(), pattern.interval) else {
        return terminated;
    };

    // A stored interval below 1 steps as 1 (AWTD-1080). Without this a 0 or negative interval
    // re-opens the task on the same date forever, or — for months — ends the series. An ABSENT
    // interval still terminates: that is the `Some(interval)` bind above, a different case.
    let interval = interval.max(1);

    let next = match unit {
        "days" => Some(adding_days(anchor, i64::from(interval), zone)),
        "weeks" => pattern
            .weekdays
            .as_deref()
            .and_then(|weekdays| next_weekday_occurrence(anchor, weekdays, interval, zone)),
        "months" => next_month_occurrence(anchor, pattern, interval, zone),
        "years" => Some(next_year_occurrence(anchor, pattern, interval, zone)),
        _ => None,
    };

    let Some(next) = next else {
        return terminated;
    };

    if pattern.end_condition == Some(EndCondition::UntilDate)
        && pattern
            .end_until_date
            .is_some_and(|end| is_after_date(next, end, zone))
    {
        return terminated;
    }

    NextOccurrence {
        next_due_date: Some(next),
        should_terminate: false,
        new_occurrence_count,
    }
}

// Helpers. Each takes its step on the wall clock of `zone` — see the module docs.

/// `date` as a wall-clock reading in `zone`.
fn local(date: Timestamp, zone: &TimeZone) -> DateTime {
    zone.to_datetime(date)
}

/// A wall-clock reading in `zone` as an instant.
///
/// A reading the clock skips (the hour a spring-forward removes) lands an hour later, which is
/// where the person's clock is by then; one it shows twice (the hour a fall-back repeats) takes
/// the first, which is when it first reads that time.
fn instant(reading: DateTime, zone: &TimeZone) -> Timestamp {
    let utc = |reading: DateTime| Offset::UTC.to_timestamp(reading).ok();
    match zone.to_ambiguous_timestamp(reading).offset() {
        AmbiguousOffset::Unambiguous { offset } => offset.to_timestamp(reading).ok(),
        // The first time the clock read it: the offset in force before the clock went back.
        AmbiguousOffset::Fold { before, .. } => before.to_timestamp(reading).ok(),
        AmbiguousOffset::Gap { .. } => reading
            .checked_add(jiff::SignedDuration::from_hours(1))
            .ok()
            .and_then(|later| zone.to_timestamp(later).ok()),
    }
    .or_else(|| utc(reading))
    .unwrap_or(Timestamp::MIN)
}

/// Add whole calendar days. In UTC that is elapsed time, so an all-day task stored at UTC midnight
/// lands on UTC midnight again; in a zone with daylight saving, 9am stays 9am.
fn adding_days(date: Timestamp, days: i64, zone: &TimeZone) -> Timestamp {
    crate::model::date::span_days(days)
        .and_then(|span| local(date, zone).checked_add(span).ok())
        .map(|reading| instant(reading, zone))
        .unwrap_or(date)
}

/// Add months, clamping the day to what the target month has: January 31st plus a month is the
/// 28th or 29th of February, never the 2nd or 3rd of March.
fn adding_months(date: Timestamp, months: u32, zone: &TimeZone) -> Timestamp {
    crate::model::date::span_months(i64::from(months))
        .and_then(|span| local(date, zone).checked_add(span).ok())
        .map(|reading| instant(reading, zone))
        .unwrap_or(date)
}

/// Add months the way `Date.setMonth` does: the day of the month is kept, and a day the target
/// month does not have spills forward. January 31st plus a month is **March 2nd**, not February
/// 29th — February is skipped entirely.
///
/// That is not a typo, and it is not this crate's choice. `adding_months` above clamps because
/// web's SIMPLE monthly step clamps, with an explicit `setUTCDate(0)`; web's CUSTOM monthly step a
/// few files away does not, and the two are reachable from the same product question. See D5.
fn adding_months_overflowing(date: Timestamp, months: u32, zone: &TimeZone) -> Timestamp {
    let reading = local(date, zone);
    let zero_based = i64::from(reading.month()) - 1 + i64::from(months);
    let year = i64::from(reading.year()) + zero_based / 12;
    let month = zero_based % 12 + 1;
    let overflowed = i32::try_from(year).ok().and_then(|year| {
        from_ymd_overflowing(
            year,
            u32::try_from(month).ok()?,
            reading.day().unsigned_abs().into(),
        )
    });
    overflowed
        .map(|day| instant(day.to_datetime(reading.time()), zone))
        .unwrap_or(date)
}

/// Add years the way `Date.setUTCFullYear` does: the day of the month is kept, and February 29th in
/// a year that has no February 29th spills over into March.
///
/// Deliberately NOT the month clamp above, even though clamping to February 28th is the friendlier
/// answer and is what both Apple apps do. Web is the contract, and a yearly task must roll over to
/// the same date whichever client the user completes it on. Recorded as D5 in docs/CONTRACTS.md,
/// with web's own clamp/overflow inconsistency, because it is worth fixing everywhere at once.
fn adding_years(date: Timestamp, years: i32, zone: &TimeZone) -> Timestamp {
    let reading = local(date, zone);
    from_ymd_overflowing(
        i32::from(reading.year()) + years,
        reading.month().unsigned_abs().into(),
        reading.day().unsigned_abs().into(),
    )
    .map(|day| instant(day.to_datetime(reading.time()), zone))
    .unwrap_or(date)
}

/// Build a date the way JavaScript's date setters do: a day number past the end of the month rolls
/// forward into the next one rather than failing. `from_ymd_opt` would return `None` there, and
/// falling back to "leave the date alone" would silently stop a series.
fn from_ymd_overflowing(year: i32, month: u32, day: u32) -> Option<Date> {
    let first = Date::new(i16::try_from(year).ok()?, i8::try_from(month).ok()?, 1).ok()?;
    crate::model::date::days_after(first, i64::from(day).saturating_sub(1))
}

/// The date the next occurrence is measured from: the chosen base date, wearing the time of day the
/// task was due. Both modes preserve the due time — completing a 9am task at 11pm must not move it
/// to 11pm forever.
fn anchor_date(
    current_due_date: Option<Timestamp>,
    completion_date: Timestamp,
    repeat_from: RepeatFrom,
    zone: &TimeZone,
) -> Timestamp {
    let Some(due) = current_due_date else {
        return completion_date;
    };
    let base = match repeat_from {
        RepeatFrom::DueDate => due,
        RepeatFrom::CompletionDate => completion_date,
    };
    instant(
        local(base, zone)
            .date()
            .to_datetime(local(due, zone).time()),
        zone,
    )
}

/// Date-only comparison, on the zone's calendar. "Repeat until Dec 15" means an occurrence ON Dec
/// 15 still runs, so the times of day must not decide it.
fn is_after_date(candidate: Timestamp, end: Timestamp, zone: &TimeZone) -> bool {
    local(candidate, zone).date() > local(end, zone).date()
}

/// The next occurrence of a weekly pattern, by the zone's calendar (AITD-547, closing D2).
///
/// A later selected weekday in the same week comes next. Past the last one, the series jumps
/// `interval` weeks and takes the first selected weekday of that week. Weeks start on Sunday, as
/// web's `WEEKDAYS` does. With an interval of 1 this is "the next selected weekday", the answer
/// every client gave before the interval was read. Recorded in `docs/CONTRACTS.md`.
fn next_weekday_occurrence(
    date: Timestamp,
    weekdays: &[Weekday],
    interval: i32,
    zone: &TimeZone,
) -> Option<Timestamp> {
    let selected = |offset: i64| {
        let candidate = adding_days(date, offset, zone);
        weekdays
            .iter()
            .any(|w| w.matches(local(candidate, zone).weekday()))
            .then_some(candidate)
    };
    let today = i64::from(local(date, zone).weekday().to_sunday_zero_offset());
    // The rest of this week, then the week `interval` weeks on, from its Sunday.
    let next_cycle = i64::from(interval) * 7 - today;
    (1..7 - today)
        .find_map(selected)
        .or_else(|| (next_cycle..next_cycle + 7).find_map(selected))
}

fn next_month_occurrence(
    date: Timestamp,
    pattern: &CustomRepeatingPattern,
    interval: i32,
    zone: &TimeZone,
) -> Option<Timestamp> {
    let months = u32::try_from(interval).ok()?;
    // A missing type is read as `same_date` rather than ending the series (AWTD-1077). Writes
    // always store one since AWTD-1074, which also backfilled the ten production patterns that
    // lacked it, so this only catches a row an offline client wrote without going through the API.
    match pattern
        .month_repeat_type
        .unwrap_or(MonthRepeatType::SameDate)
    {
        // Overflowing, not clamping: see `adding_months_overflowing`. A task set to the 31st skips
        // February on every client, which is a shared bug rather than one to fix here alone.
        MonthRepeatType::SameDate => Some(adding_months_overflowing(date, months, zone)),
        MonthRepeatType::SameWeekday => {
            let month_weekday = pattern.month_weekday?;
            if month_weekday.week_of_month == LAST_WEEK_OF_MONTH {
                return last_weekday_of_month(date, month_weekday.weekday, months, zone);
            }
            // Any other negative names no week, which ends the series — the same answer web's reader
            // gives, enforced here too because serde can hand this struct a value the wire read
            // would have dropped.
            if month_weekday.week_of_month < 0 {
                return None;
            }
            // The intermediate step decides only WHICH month to search, but it overflows too — so
            // a fifth weekday sitting on the 31st searches the month after next. Matching web
            // matters more than being right on its own here.
            let target_month = local(adding_months_overflowing(date, months, zone), zone);
            let first_of_month = Date::new(target_month.year(), target_month.month(), 1).ok()?;
            let offset = (i64::from(month_weekday.weekday.number())
                - i64::from(first_of_month.weekday().to_sunday_zero_offset())
                + 7)
                % 7
                + i64::from((month_weekday.week_of_month - 1).max(0)) * 7;
            // The time of day is lost here rather than carried, matching web and Swift: both build
            // this date from the first of the month, which is midnight — the zone's midnight, so
            // the day is the one the person sees (D3).
            Some(instant(
                crate::model::date::days_after(first_of_month, offset)?
                    .to_datetime(Time::midnight()),
                zone,
            ))
        }
    }
}

/// The last `weekday` of the month `months` on from `date` (AWTD-1295).
///
/// Plain calendar months, not the overflowing step the numbered weeks use: last-weekday dates sit
/// on the 22nd-31st, so "the 31st, a month on" would routinely roll past the month it means, and
/// "the last Wednesday" from January 31 would land in March. Counts back from the month's last
/// day, so it never leaves the month. Midnight in the zone, like the numbered weeks (D3).
fn last_weekday_of_month(
    date: Timestamp,
    weekday: Weekday,
    months: u32,
    zone: &TimeZone,
) -> Option<Timestamp> {
    let reading = local(date, zone);
    let month_index = i64::from(reading.month()) - 1 + i64::from(months);
    let year = i16::try_from(i64::from(reading.year()) + month_index / 12).ok()?;
    let month = i8::try_from(month_index % 12).ok()? + 1;
    let last_day = Date::new(year, month, 1).ok()?.last_of_month();
    let back =
        (i64::from(last_day.weekday().to_sunday_zero_offset()) - i64::from(weekday.number()) + 7)
            % 7;
    Some(instant(
        crate::model::date::days_after(last_day, -back)?.to_datetime(Time::midnight()),
        zone,
    ))
}

fn next_year_occurrence(
    date: Timestamp,
    pattern: &CustomRepeatingPattern,
    interval: i32,
    zone: &TimeZone,
) -> Timestamp {
    let reading = local(date, zone);
    let year = i32::from(reading.year()) + interval;
    let month = pattern
        .month
        .unwrap_or_else(|| reading.month().unsigned_abs().into());
    let day = pattern
        .day
        .unwrap_or_else(|| reading.day().unsigned_abs().into());
    // Overflowing rather than failing, for the same reason as `adding_years`: web's date setters
    // roll a day past the month's end forward, and a pattern saying "February 30th" passes web's
    // own validity check, so it has to land somewhere rather than stalling the series.
    from_ymd_overflowing(year, month, day)
        .map(|d| instant(d.to_datetime(reading.time()), zone))
        .unwrap_or(date)
}

/// The zone's offset from UTC at `at` — for the all-day "today" a completion anchors on.
pub(crate) fn offset_at(zone: &TimeZone, at: Timestamp) -> Offset {
    zone.to_offset(at)
}

impl Weekday {
    /// Sunday is 0, matching the numbering web and the Swift port both index with.
    fn number(self) -> u32 {
        match self {
            Weekday::Sunday => 0,
            Weekday::Monday => 1,
            Weekday::Tuesday => 2,
            Weekday::Wednesday => 3,
            Weekday::Thursday => 4,
            Weekday::Friday => 5,
            Weekday::Saturday => 6,
        }
    }

    fn matches(self, weekday: jiff::civil::Weekday) -> bool {
        self.number() == u32::from(weekday.to_sunday_zero_offset().unsigned_abs())
    }
}

/// Read a pattern as it arrived on the wire.
///
/// The model's [`crate::model::CustomRepeatingPattern`] holds the server's free-form strings; the
/// type here holds what this module can act on. The conversion between them is where leniency
/// lives, and it goes one way on purpose: a value nobody here recognises becomes `None` rather
/// than failing, and a pattern missing what its unit needs yields no next occurrence rather than a
/// guess.
///
/// Two types rather than one because the two jobs disagree. The wire shape must decode anything
/// the server sends — a `unit` this build has never heard of must not fail the task it arrived on
/// — while the calculator must never have to ask what `"munday"` means halfway through a month
/// rollover. Collapsing them would mean either a strict decode that loses tasks or a calculator
/// full of string comparisons.
pub fn pattern_from_wire(wire: &crate::model::CustomRepeatingPattern) -> CustomRepeatingPattern {
    /// Read one of this module's string enums, or nothing if the server sent a value this build
    /// does not know.
    fn known<T: serde::de::DeserializeOwned>(value: &Option<String>) -> Option<T> {
        let text = value.as_deref()?;
        serde_json::from_value(serde_json::Value::String(text.to_string())).ok()
    }

    CustomRepeatingPattern {
        r#type: wire.r#type.clone(),
        unit: wire.unit.clone(),
        interval: wire.interval.map(|value| value as i32),
        end_condition: known(&wire.end_condition),
        end_after_occurrences: wire.end_after_occurrences.map(|value| value as i32),
        end_until_date: wire.end_until_date,
        weekdays: wire.weekdays.as_ref().map(|days| {
            days.iter()
                .filter_map(|day| known(&Some(day.clone())))
                .collect()
        }),
        month_repeat_type: known(&wire.month_repeat_type),
        month_day: wire.month_day.and_then(|value| u32::try_from(value).ok()),
        month_weekday: wire.month_weekday.as_ref().and_then(|value| {
            let weekday = known(&Some(value.weekday.clone()))?;
            Some(MonthWeekday {
                weekday,
                // -1 is "last" (AWTD-1295). Any other negative names no week, which ends the
                // series, as it always has.
                week_of_month: if value.week_of_month == i64::from(LAST_WEEK_OF_MONTH) {
                    LAST_WEEK_OF_MONTH
                } else {
                    i32::try_from(u32::try_from(value.week_of_month).ok()?).ok()?
                },
            })
        }),
        month: wire.month.and_then(|value| u32::try_from(value).ok()),
        day: wire.day.and_then(|value| u32::try_from(value).ok()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::Weekday as CivilWeekday;

    /// The UTC calendar reading of an instant, spelled the way the assertions below were written.
    trait Parts {
        fn year(&self) -> i32;
        fn month(&self) -> u32;
        fn day(&self) -> u32;
        fn hour(&self) -> u32;
        fn minute(&self) -> u32;
        fn weekday(&self) -> CivilWeekday;
    }

    impl Parts for Timestamp {
        fn year(&self) -> i32 {
            i32::from(Offset::UTC.to_datetime(*self).year())
        }
        fn month(&self) -> u32 {
            Offset::UTC.to_datetime(*self).month().unsigned_abs().into()
        }
        fn day(&self) -> u32 {
            Offset::UTC.to_datetime(*self).day().unsigned_abs().into()
        }
        fn hour(&self) -> u32 {
            Offset::UTC.to_datetime(*self).hour().unsigned_abs().into()
        }
        fn minute(&self) -> u32 {
            Offset::UTC
                .to_datetime(*self)
                .minute()
                .unsigned_abs()
                .into()
        }
        fn weekday(&self) -> CivilWeekday {
            Offset::UTC.to_datetime(*self).weekday()
        }
    }

    fn utc(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> Timestamp {
        Offset::UTC
            .to_timestamp(Date::new(year, month, day).unwrap().at(hour, minute, 0, 0))
            .expect("test date is an instant")
    }

    fn weekly_pattern(weekdays: &[Weekday], interval: i32) -> CustomRepeatingPattern {
        CustomRepeatingPattern {
            r#type: Some("custom".into()),
            unit: Some("weeks".into()),
            interval: Some(interval),
            end_condition: Some(EndCondition::Never),
            weekdays: Some(weekdays.to_vec()),
            ..Default::default()
        }
    }

    /// Walk a pattern through `count` completions, completing each one exactly on its due date —
    /// the shape that surfaces bugs single-step tests miss.
    fn progression(
        pattern: &CustomRepeatingPattern,
        start: Timestamp,
        repeat_from: RepeatFrom,
        count: usize,
    ) -> Vec<Timestamp> {
        let mut dates = Vec::new();
        let mut current = start;
        let mut occurrences = 0;
        for _ in 0..count {
            let result = calculate_custom_next_occurrence(
                pattern,
                Some(current),
                current,
                repeat_from,
                occurrences,
                &TimeZone::UTC,
            );
            let Some(next) = result.next_due_date else {
                break;
            };
            dates.push(next);
            current = next;
            occurrences = result.new_occurrence_count;
            if result.should_terminate {
                break;
            }
        }
        dates
    }

    // Simple patterns.

    #[test]
    fn daily_from_the_due_date_keeps_the_due_time() {
        let result = calculate_simple_next_occurrence(
            Repeating::Daily,
            Some(utc(2024, 1, 15, 10, 30)),
            utc(2024, 1, 15, 14, 0),
            RepeatFrom::DueDate,
            0,
            None,
            &TimeZone::UTC,
        );
        let next = result
            .next_due_date
            .expect("a daily task always has a next occurrence");
        assert_eq!((next.day(), next.hour(), next.minute()), (16, 10, 30));
        assert!(!result.should_terminate);
        assert_eq!(result.new_occurrence_count, 1);
    }

    /// Completed two days late: the next occurrence is one day after the COMPLETION, still at the
    /// time the task was due.
    #[test]
    fn daily_from_the_completion_date_measures_from_the_completion() {
        let result = calculate_simple_next_occurrence(
            Repeating::Daily,
            Some(utc(2024, 1, 15, 10, 30)),
            utc(2024, 1, 17, 14, 0),
            RepeatFrom::CompletionDate,
            0,
            None,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!((next.day(), next.hour(), next.minute()), (18, 10, 30));
    }

    #[test]
    fn weekly_adds_seven_days_and_counts_the_occurrence() {
        let result = calculate_simple_next_occurrence(
            Repeating::Weekly,
            Some(utc(2024, 1, 15, 9, 0)),
            utc(2024, 1, 15, 10, 0),
            RepeatFrom::DueDate,
            2,
            None,
            &TimeZone::UTC,
        );
        assert_eq!(result.next_due_date.unwrap().day(), 22);
        assert_eq!(result.new_occurrence_count, 3);
    }

    #[test]
    fn monthly_lands_on_the_same_date_next_month() {
        let result = calculate_simple_next_occurrence(
            Repeating::Monthly,
            Some(utc(2024, 1, 15, 14, 0)),
            utc(2024, 1, 15, 16, 0),
            RepeatFrom::DueDate,
            0,
            None,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!((next.month(), next.day()), (2, 15));
    }

    /// January 31st has no February counterpart, so the rollover clamps to the last day February
    /// has — the 29th in a leap year.
    #[test]
    fn monthly_clamps_at_the_end_of_a_short_month() {
        let result = calculate_simple_next_occurrence(
            Repeating::Monthly,
            Some(utc(2024, 1, 31, 9, 0)),
            utc(2024, 1, 31, 10, 0),
            RepeatFrom::DueDate,
            0,
            None,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!(next.month(), 2);
        assert_eq!(next.day(), 29, "2024 is a leap year");
    }

    #[test]
    fn yearly_advances_the_year_and_keeps_the_date() {
        let result = calculate_simple_next_occurrence(
            Repeating::Yearly,
            Some(utc(2024, 6, 15, 12, 0)),
            utc(2024, 6, 15, 14, 0),
            RepeatFrom::DueDate,
            0,
            None,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!((next.year(), next.month(), next.day()), (2025, 6, 15));
    }

    /// February 29th plus a year has no February 29th to land on, and web spills it into March
    /// rather than clamping to the 28th — the opposite of what web does for a monthly rollover, and
    /// the opposite of what both Apple apps do here. Matching web is the contract; see D5 in
    /// docs/CONTRACTS.md for why this is a cross-repo fix rather than a local one.
    #[test]
    fn a_leap_day_task_rolls_into_march_the_way_web_does() {
        let result = calculate_simple_next_occurrence(
            Repeating::Yearly,
            Some(utc(2024, 2, 29, 9, 0)),
            utc(2024, 2, 29, 9, 0),
            RepeatFrom::DueDate,
            0,
            None,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!((next.year(), next.month(), next.day()), (2025, 3, 1));
        assert_eq!(next.hour(), 9, "the time of day still survives");
    }

    #[test]
    fn with_no_due_date_the_completion_is_the_anchor() {
        let result = calculate_simple_next_occurrence(
            Repeating::Daily,
            None,
            utc(2024, 3, 10, 8, 0),
            RepeatFrom::DueDate,
            0,
            None,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!((next.month(), next.day(), next.hour()), (3, 11, 8));
    }

    // End conditions on simple patterns.

    #[test]
    fn a_simple_pattern_terminates_at_its_occurrence_limit() {
        let end = SimplePatternEndCondition {
            end_condition: EndCondition::AfterOccurrences,
            end_after_occurrences: Some(3),
            end_until_date: None,
        };
        let below = calculate_simple_next_occurrence(
            Repeating::Daily,
            Some(utc(2024, 1, 15, 9, 0)),
            utc(2024, 1, 15, 9, 0),
            RepeatFrom::DueDate,
            1,
            Some(&end),
            &TimeZone::UTC,
        );
        assert!(!below.should_terminate, "the second of three still repeats");
        assert!(below.next_due_date.is_some());

        let at_limit = calculate_simple_next_occurrence(
            Repeating::Daily,
            Some(utc(2024, 1, 15, 9, 0)),
            utc(2024, 1, 15, 9, 0),
            RepeatFrom::DueDate,
            2,
            Some(&end),
            &TimeZone::UTC,
        );
        assert!(
            at_limit.should_terminate,
            "the third completion ends the series"
        );
        assert_eq!(at_limit.next_due_date, None);
        assert_eq!(at_limit.new_occurrence_count, 3);
    }

    /// "Repeat until Jan 16" means an occurrence ON Jan 16 still runs — the comparison is by date,
    /// not by instant, so a later time of day on the final date does not cut the series short.
    #[test]
    fn until_date_includes_the_end_date_itself() {
        let end = SimplePatternEndCondition {
            end_condition: EndCondition::UntilDate,
            end_after_occurrences: None,
            end_until_date: Some(utc(2024, 1, 16, 0, 0)),
        };
        let on_the_date = calculate_simple_next_occurrence(
            Repeating::Daily,
            Some(utc(2024, 1, 15, 23, 0)),
            utc(2024, 1, 15, 23, 0),
            RepeatFrom::DueDate,
            0,
            Some(&end),
            &TimeZone::UTC,
        );
        assert!(
            !on_the_date.should_terminate,
            "an occurrence on the end date still runs"
        );

        let past_the_date = calculate_simple_next_occurrence(
            Repeating::Daily,
            Some(utc(2024, 1, 16, 9, 0)),
            utc(2024, 1, 16, 9, 0),
            RepeatFrom::DueDate,
            0,
            Some(&end),
            &TimeZone::UTC,
        );
        assert!(past_the_date.should_terminate);
        assert_eq!(past_the_date.next_due_date, None);
    }

    #[test]
    fn an_end_condition_of_never_never_terminates() {
        let end = SimplePatternEndCondition {
            end_condition: EndCondition::Never,
            end_after_occurrences: Some(2),
            end_until_date: Some(utc(2020, 1, 1, 0, 0)),
        };
        let result = calculate_simple_next_occurrence(
            Repeating::Daily,
            Some(utc(2024, 1, 15, 9, 0)),
            utc(2024, 1, 15, 9, 0),
            RepeatFrom::DueDate,
            99,
            Some(&end),
            &TimeZone::UTC,
        );
        assert!(
            !result.should_terminate,
            "'never' outranks the other fields being set"
        );
        assert!(result.next_due_date.is_some());
    }

    // Custom patterns.

    #[test]
    fn a_custom_day_interval_adds_that_many_days() {
        let pattern = CustomRepeatingPattern {
            r#type: Some("custom".into()),
            unit: Some("days".into()),
            interval: Some(3),
            end_condition: Some(EndCondition::Never),
            ..Default::default()
        };
        let result = calculate_custom_next_occurrence(
            &pattern,
            Some(utc(2024, 1, 15, 9, 0)),
            utc(2024, 1, 15, 9, 0),
            RepeatFrom::DueDate,
            0,
            &TimeZone::UTC,
        );
        assert_eq!(result.next_due_date.unwrap().day(), 18);
    }

    /// The reported bug this module exists to prevent: "every week on Mon, Wed, Fri" must walk the
    /// selected days, not add seven days each time.
    #[test]
    fn weekly_mon_wed_fri_walks_the_selected_days() {
        let pattern = weekly_pattern(&[Weekday::Monday, Weekday::Wednesday, Weekday::Friday], 1);
        let dates = progression(&pattern, utc(2024, 1, 15, 9, 0), RepeatFrom::DueDate, 6);

        assert_eq!(dates.len(), 6);
        // Starting Monday Jan 15: Wed 17, Fri 19, Mon 22, Wed 24, Fri 26, Mon 29.
        let expected_days = [17, 19, 22, 24, 26, 29];
        let expected_weekdays = [
            CivilWeekday::Wednesday,
            CivilWeekday::Friday,
            CivilWeekday::Monday,
            CivilWeekday::Wednesday,
            CivilWeekday::Friday,
            CivilWeekday::Monday,
        ];
        for (i, date) in dates.iter().enumerate() {
            assert_eq!(date.day(), expected_days[i], "step {}", i + 1);
            assert_eq!(date.weekday(), expected_weekdays[i], "step {}", i + 1);
            assert_eq!(
                date.hour(),
                9,
                "step {}: the time of day is preserved",
                i + 1
            );
        }
    }

    /// Completing on the due date each time, the completion-anchored variant walks the same days.
    #[test]
    fn weekly_mon_wed_fri_walks_the_same_days_from_the_completion() {
        let pattern = weekly_pattern(&[Weekday::Monday, Weekday::Wednesday, Weekday::Friday], 1);
        let dates = progression(
            &pattern,
            utc(2024, 1, 15, 9, 0),
            RepeatFrom::CompletionDate,
            6,
        );
        let days: Vec<u32> = dates.iter().map(|d| d.day()).collect();
        assert_eq!(days, vec![17, 19, 22, 24, 26, 29]);
    }

    /// One selected day means wrapping a whole week rather than finding a nearer match.
    #[test]
    fn a_single_selected_weekday_wraps_to_the_next_week() {
        let pattern = weekly_pattern(&[Weekday::Monday], 1);
        let result = calculate_custom_next_occurrence(
            &pattern,
            Some(utc(2024, 1, 15, 9, 0)),
            utc(2024, 1, 15, 9, 0),
            RepeatFrom::DueDate,
            0,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!(next.day(), 22);
        assert_eq!(next.weekday(), CivilWeekday::Monday);
    }

    /// AITD-547: "every 4 weeks on Friday, from the due date" rolled forward one week, because
    /// the weekly step never read its interval (D2). It now skips to the cycle's Friday.
    #[test]
    fn aitd_547_every_four_weeks_on_friday_steps_four_weeks() {
        let pattern = weekly_pattern(&[Weekday::Friday], 4);
        let dates = progression(&pattern, utc(2026, 10, 23, 9, 0), RepeatFrom::DueDate, 3);
        assert_eq!(
            dates,
            vec![
                utc(2026, 11, 20, 9, 0),
                utc(2026, 12, 18, 9, 0),
                utc(2027, 1, 15, 9, 0)
            ]
        );
    }

    /// AITD-547: a later selected day in the same week comes first; past the last one, the series
    /// skips `interval - 1` whole weeks. Sunday starts the week.
    #[test]
    fn aitd_547_every_two_weeks_on_sun_and_wed_walks_alternate_weeks() {
        let pattern = weekly_pattern(&[Weekday::Sunday, Weekday::Wednesday], 2);
        let dates = progression(&pattern, utc(2026, 10, 18, 9, 0), RepeatFrom::DueDate, 4);
        // Sun 18 Oct: Wed 21, Sun 1 Nov, Wed 4 Nov, Sun 15 Nov.
        assert_eq!(
            dates,
            vec![
                utc(2026, 10, 21, 9, 0),
                utc(2026, 11, 1, 9, 0),
                utc(2026, 11, 4, 9, 0),
                utc(2026, 11, 15, 9, 0)
            ]
        );
    }

    #[test]
    fn monthly_same_date_holds_the_day_through_a_year() {
        let pattern = CustomRepeatingPattern {
            r#type: Some("custom".into()),
            unit: Some("months".into()),
            interval: Some(1),
            end_condition: Some(EndCondition::Never),
            month_repeat_type: Some(MonthRepeatType::SameDate),
            month_day: Some(15),
            ..Default::default()
        };
        let dates = progression(&pattern, utc(2024, 1, 15, 14, 0), RepeatFrom::DueDate, 12);

        assert_eq!(dates.len(), 12);
        for (i, date) in dates.iter().enumerate() {
            assert_eq!(date.day(), 15, "step {}", i + 1);
            assert_eq!(date.month(), ((1 + i as u32) % 12) + 1, "step {}", i + 1);
            assert_eq!(
                date.hour(),
                14,
                "step {}: the time of day is preserved",
                i + 1
            );
        }
    }

    /// "The last Wednesday" from January 31 is in February, not March (AWTD-1295). The numbered
    /// weeks pick their month with the overflowing step; `-1` uses plain calendar months, because
    /// last-weekday dates sit at the end of the month where the overflow bites.
    #[test]
    fn the_last_weekday_stays_in_the_next_calendar_month() {
        let pattern = CustomRepeatingPattern {
            r#type: Some("custom".into()),
            unit: Some("months".into()),
            interval: Some(1),
            end_condition: Some(EndCondition::Never),
            month_repeat_type: Some(MonthRepeatType::SameWeekday),
            month_weekday: Some(MonthWeekday {
                weekday: Weekday::Wednesday,
                week_of_month: LAST_WEEK_OF_MONTH,
            }),
            ..Default::default()
        };
        let next = calculate_custom_next_occurrence(
            &pattern,
            Some(utc(2024, 1, 31, 9, 0)),
            utc(2024, 1, 31, 9, 0),
            RepeatFrom::DueDate,
            0,
            &TimeZone::UTC,
        )
        .next_due_date
        .unwrap();
        assert_eq!(
            (next.month(), next.day()),
            (2, 28),
            "2024-02-28 is February's last Wednesday"
        );
    }

    /// A custom monthly pattern on the 31st **skips February**, because web overflows here rather
    /// than clamping the way its own simple monthly step does. Matching that is deliberate; the
    /// reasoning, and why it is a cross-repo fix, is D5 in docs/CONTRACTS.md.
    #[test]
    fn a_custom_monthly_on_the_31st_overflows_the_way_web_does() {
        let pattern = CustomRepeatingPattern {
            r#type: Some("custom".into()),
            unit: Some("months".into()),
            interval: Some(1),
            end_condition: Some(EndCondition::Never),
            month_repeat_type: Some(MonthRepeatType::SameDate),
            month_day: Some(31),
            ..Default::default()
        };
        let result = calculate_custom_next_occurrence(
            &pattern,
            Some(utc(2024, 1, 31, 9, 0)),
            utc(2024, 1, 31, 9, 0),
            RepeatFrom::DueDate,
            0,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!(
            (next.month(), next.day()),
            (3, 2),
            "web rolls the overflow forward into March; February gets no occurrence at all"
        );
    }

    /// "The third Tuesday of every month" — the date moves, the weekday and week-of-month do not.
    #[test]
    fn monthly_same_weekday_finds_the_third_tuesday() {
        let pattern = CustomRepeatingPattern {
            r#type: Some("custom".into()),
            unit: Some("months".into()),
            interval: Some(1),
            end_condition: Some(EndCondition::Never),
            month_repeat_type: Some(MonthRepeatType::SameWeekday),
            month_weekday: Some(MonthWeekday {
                weekday: Weekday::Tuesday,
                week_of_month: 3,
            }),
            ..Default::default()
        };
        // Jan 16 2024 is the third Tuesday of January.
        let dates = progression(&pattern, utc(2024, 1, 16, 10, 0), RepeatFrom::DueDate, 6);

        assert_eq!(dates.len(), 6);
        let expected = [(2, 20), (3, 19), (4, 16), (5, 21), (6, 18), (7, 16)];
        for (i, date) in dates.iter().enumerate() {
            assert_eq!(
                (date.month(), date.day()),
                expected[i],
                "step {}: expected the third Tuesday",
                i + 1
            );
            assert_eq!(date.weekday(), CivilWeekday::Tuesday, "step {}", i + 1);
        }
    }

    #[test]
    fn a_custom_year_interval_sets_the_month_and_day() {
        let pattern = CustomRepeatingPattern {
            r#type: Some("custom".into()),
            unit: Some("years".into()),
            interval: Some(2),
            end_condition: Some(EndCondition::Never),
            month: Some(3),
            day: Some(10),
            ..Default::default()
        };
        let result = calculate_custom_next_occurrence(
            &pattern,
            Some(utc(2024, 6, 15, 12, 0)),
            utc(2024, 6, 15, 12, 0),
            RepeatFrom::DueDate,
            0,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!((next.year(), next.month(), next.day()), (2026, 3, 10));
    }

    #[test]
    fn a_custom_pattern_terminates_at_its_occurrence_limit() {
        let mut pattern = weekly_pattern(&[Weekday::Monday, Weekday::Wednesday], 1);
        pattern.end_condition = Some(EndCondition::AfterOccurrences);
        pattern.end_after_occurrences = Some(4);

        let dates = progression(&pattern, utc(2024, 1, 15, 9, 0), RepeatFrom::DueDate, 10);
        assert_eq!(
            dates.len(),
            3,
            "the fourth completion ends the series, producing no date"
        );
    }

    /// A pattern with no unit cannot be computed. Terminating is the honest answer; inventing a
    /// fallback interval would silently reschedule the task to the wrong day.
    #[test]
    fn an_incomplete_pattern_terminates_rather_than_guessing() {
        let pattern = CustomRepeatingPattern {
            r#type: Some("custom".into()),
            end_condition: Some(EndCondition::Never),
            ..Default::default()
        };
        let result = calculate_custom_next_occurrence(
            &pattern,
            Some(utc(2024, 1, 15, 9, 0)),
            utc(2024, 1, 15, 9, 0),
            RepeatFrom::DueDate,
            0,
            &TimeZone::UTC,
        );
        assert_eq!(result.next_due_date, None);
        assert!(result.should_terminate);
    }

    /// A weekly pattern with no days selected has nothing to advance to.
    #[test]
    fn a_weekly_pattern_with_no_selected_days_terminates() {
        let pattern = CustomRepeatingPattern {
            r#type: Some("custom".into()),
            unit: Some("weeks".into()),
            interval: Some(1),
            end_condition: Some(EndCondition::Never),
            weekdays: Some(vec![]),
            ..Default::default()
        };
        let result = calculate_custom_next_occurrence(
            &pattern,
            Some(utc(2024, 1, 15, 9, 0)),
            utc(2024, 1, 15, 9, 0),
            RepeatFrom::DueDate,
            0,
            &TimeZone::UTC,
        );
        assert_eq!(result.next_due_date, None);
        assert!(result.should_terminate);
    }

    /// All-day tasks are stored as UTC midnight; the rollover must keep them there rather than
    /// drifting into the previous or next day.
    #[test]
    fn an_all_day_task_stays_at_utc_midnight() {
        let result = calculate_simple_next_occurrence(
            Repeating::Daily,
            Some(utc(2024, 1, 15, 0, 0)),
            utc(2024, 1, 15, 19, 30),
            RepeatFrom::CompletionDate,
            0,
            None,
            &TimeZone::UTC,
        );
        let next = result.next_due_date.unwrap();
        assert_eq!(
            (next.month(), next.day(), next.hour(), next.minute()),
            (1, 16, 0, 0)
        );
    }

    /// ADEV-80: the zone arithmetic moved from chrono-tz to jiff and these two edges are where the
    /// libraries could have differed. A reading the clock skips lands where the clock is by then
    /// (02:30 on a spring-forward night is 03:30), and one it shows twice is its first (01:30 PDT).
    #[test]
    fn adev_80_a_skipped_hour_moves_on_and_a_repeated_hour_takes_its_first_reading() {
        let la = TimeZone::get("America/Los_Angeles").expect("a bundled zone");
        let weekly = |from: Timestamp| {
            calculate_simple_next_occurrence(
                Repeating::Weekly,
                Some(from),
                from,
                RepeatFrom::DueDate,
                0,
                None,
                &la,
            )
            .next_due_date
            .expect("a weekly task repeats")
        };
        // 02:30 PST on Sunday 1 March 2026; the 8th is the night the clocks skip 02:00-03:00.
        assert_eq!(
            crate::model::date::format(weekly(utc(2026, 3, 1, 10, 30))),
            "2026-03-08T10:30:00Z",
            "03:30 PDT"
        );
        // 01:30 PDT on Sunday 25 October 2026; the next Sunday shows 01:00-02:00 twice.
        assert_eq!(
            crate::model::date::format(weekly(utc(2026, 10, 25, 8, 30))),
            "2026-11-01T08:30:00Z",
            "01:30 PDT, the first of the two"
        );
    }
}
