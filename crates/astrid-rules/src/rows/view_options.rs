//! The view options a picker offers that no list stores: the board's *Done since* periods and the
//! week they count in (ADEV-1043, from ADEV-1023's rows W17 and AP5).
//!
//! Web (`lib/board-done-since.ts`) and iOS (`Core/Board/DoneSince.swift`) each wrote down which
//! periods the Done header offers and where the week starts, and a client may not hold a table of
//! its own (CLAUDE.md rules 7 and 8). The sort and filter choice sets are the other half of W17;
//! they are already [`super::filter_picks`] (`filterOptions`), in iOS's order.
//!
//! - **What is offered.** Today, This week, This month, This year, Pick a date… and All time, in
//!   that order. Pick a date carries the kind `date`: the shell collects the day itself.
//! - **Where the week starts.** [`WEEK_START`], Monday, whatever the locale (web's
//!   `doneSinceCutoff`; iOS agrees). It is a number a shell reads, not a calendar setting.
//! - **When a period starts.** Given the person's local `today`, each preset answers the local day
//!   it reaches back to, so the calendar arithmetic is done once. The shell's own clock and zone
//!   decide what `today` is; nothing here reads a clock.
//! - **What is not here.** The words — each row carries a string-catalog key — and where the choice
//!   is saved. Web keeps it in the browser per list; whether iOS syncs it is for ADEV-1023's
//!   persistence finding.

use jiff::civil::Date;
use jiff::ToSpan;
use serde::Serialize;

/// The first day of the week the Done periods count in, as `0` Sunday … `6` Saturday (the numbering
/// [`crate::model::RecentlyCompletedWindow::SinceWeekday`] uses). Monday.
pub const WEEK_START: i64 = 1;

/// The period the Done header names until a person picks another.
pub const DEFAULT_KIND: &str = "this_week";

/// The menu's title — web's `board.doneSince.menuTitle`.
pub const MENU_TITLE_KEY: &str = "done_since.menu_title";

/// The kinds, in menu order, each with its string-catalog key.
const PERIODS: [(&str, &str); 6] = [
    ("today", "done_since.today"),
    ("this_week", "done_since.this_week"),
    ("this_month", "done_since.this_month"),
    ("this_year", "done_since.this_year"),
    ("date", "done_since.pick_date"),
    ("all_time", "done_since.all_time"),
];

/// Every key the Done-since menu asks a client to say.
pub fn keys() -> Vec<&'static str> {
    std::iter::once(MENU_TITLE_KEY)
        .chain(PERIODS.iter().map(|(_, key)| *key))
        .collect()
}

/// One row of the Done-since menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DoneSincePick {
    /// What the shell saves: `today`, `this_week`, `this_month`, `this_year`, `date` or `all_time`.
    pub kind: &'static str,
    pub title_key: &'static str,
    pub is_selected: bool,
    /// The local day the period reaches back to, `YYYY-MM-DD`, when `today` was given and the
    /// period is a preset. Absent for `date` (the person's own day) and `all_time` (no start).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
}

/// What the view-options rule answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ViewOptions {
    pub week_start: i64,
    pub menu_title_key: &'static str,
    pub done_since: Vec<DoneSincePick>,
}

/// The local day a preset reaches back to, or `None` for `date` and `all_time`.
fn start_of(kind: &str, today: Date) -> Option<Date> {
    match kind {
        "today" => Some(today),
        "this_week" => {
            let since_start =
                (i64::from(today.weekday().to_sunday_zero_offset()) - WEEK_START).rem_euclid(7);
            today.checked_sub(since_start.days()).ok()
        }
        "this_month" => today.first_of_month().into(),
        "this_year" => today.first_of_year().into(),
        _ => None,
    }
}

/// The menu with the saved kind ticked (`None` is the default, This week) and, when `today` is a
/// `YYYY-MM-DD` day, each preset's start. An unreadable `today` gives no starts; a saved kind no
/// row offers ticks nothing.
pub fn options(done_since: Option<&str>, today: Option<&str>) -> ViewOptions {
    let chosen = done_since.unwrap_or(DEFAULT_KIND);
    let today = today.and_then(|day| day.parse::<Date>().ok());
    ViewOptions {
        week_start: WEEK_START,
        menu_title_key: MENU_TITLE_KEY,
        done_since: PERIODS
            .iter()
            .map(|(kind, title_key)| DoneSincePick {
                kind,
                title_key,
                is_selected: *kind == chosen,
                start: today
                    .and_then(|today| start_of(kind, today))
                    .map(|day| day.to_string()),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(kind: &str, today: &str) -> Option<String> {
        options(None, Some(today))
            .done_since
            .into_iter()
            .find(|pick| pick.kind == kind)
            .and_then(|pick| pick.start)
    }

    /// ADEV-1043: web's `DONE_SINCE_PRESETS`, then Pick a date… and All time.
    #[test]
    fn the_rows_are_the_six_periods_in_menu_order_adev_1043() {
        let kinds: Vec<_> = options(None, None)
            .done_since
            .iter()
            .map(|pick| pick.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                "today",
                "this_week",
                "this_month",
                "this_year",
                "date",
                "all_time"
            ]
        );
    }

    #[test]
    fn no_saved_kind_ticks_this_week_and_an_unknown_one_ticks_nothing() {
        let ticked = |saved| {
            options(saved, None)
                .done_since
                .into_iter()
                .filter(|pick| pick.is_selected)
                .map(|pick| pick.kind)
                .collect::<Vec<_>>()
        };
        assert_eq!(ticked(None), ["this_week"]);
        assert_eq!(ticked(Some("all_time")), ["all_time"]);
        assert!(ticked(Some("last_decade")).is_empty());
    }

    /// The week is Monday to Sunday: a Sunday reaches back six days, a Monday none.
    #[test]
    fn the_week_starts_on_monday_adev_1043() {
        assert_eq!(WEEK_START, 1);
        assert_eq!(
            start("this_week", "2026-12-21").as_deref(),
            Some("2026-12-21")
        ); // Monday
        assert_eq!(
            start("this_week", "2026-12-20").as_deref(),
            Some("2026-12-14")
        ); // Sunday
        assert_eq!(
            start("this_week", "2026-12-23").as_deref(),
            Some("2026-12-21")
        ); // Wednesday
    }

    #[test]
    fn month_and_year_start_on_the_first() {
        assert_eq!(start("today", "2026-03-31").as_deref(), Some("2026-03-31"));
        assert_eq!(
            start("this_month", "2026-03-31").as_deref(),
            Some("2026-03-01")
        );
        assert_eq!(
            start("this_year", "2026-03-31").as_deref(),
            Some("2026-01-01")
        );
        // Across a year boundary.
        assert_eq!(
            start("this_week", "2027-01-01").as_deref(),
            Some("2026-12-28")
        );
    }

    #[test]
    fn a_date_and_all_time_have_no_start_and_a_bad_today_gives_none() {
        assert_eq!(start("date", "2026-12-21"), None);
        assert_eq!(start("all_time", "2026-12-21"), None);
        assert!(options(None, Some("not a day"))
            .done_since
            .iter()
            .all(|pick| pick.start.is_none()));
    }
}
