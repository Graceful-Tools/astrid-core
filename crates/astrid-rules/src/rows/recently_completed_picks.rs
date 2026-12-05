//! What a list's *Recently completed window* picker offers (task de5ced93, ADEV-577).
//!
//! A list decides how long completed tasks stay in its default view and in a board's Done column
//! (`TaskList::recently_completed_window`). Web draws the choice from a table,
//! `lib/recently-completed-presets.ts` (`RECENTLY_COMPLETED_PRESETS`, `findPresetForWindow`), and
//! the Windows list settings were about to keep a second one. The shell may not hold a table of
//! its own (CLAUDE.md rules 4 and 8), so the table is here, in web's order, with web's matching
//! rule: [`picks`] says which row a stored window ticks.
//!
//! - **What is offered.** Web's nine rows. Seven carry the window choosing them stores; the
//!   default (24 hours) and "since a specific date" carry none — the first because the legacy
//!   default is the *absence* of a window, the second because the date comes from a picker of its
//!   own, and the shell builds `{ "kind": "since-date", "date": … }` from it.
//! - **What counts as selected.** No window is the default row. Any `since-date` window is the
//!   specific-date row, whatever its date (the date is shown separately). Any other window ticks
//!   the row that equals it, and a window no row equals — a 3-day duration written by an older
//!   client — ticks nothing, rather than quietly moving the list to the default on the next save,
//!   which is what [`findPresetForWindow`] does too.
//! - **What is not here.** The words. Each row carries a string-catalog key
//!   ([`PRESETS`]); the section's label and description are [`LABEL_KEY`] and
//!   [`DESCRIPTION_KEY`]. They were web's `listSettings.admin.recentlyCompleted*` strings.
//!
//! [`findPresetForWindow`]: https://github.com/Graceful-Tools/astrid-web/blob/main/lib/recently-completed-presets.ts

use serde::Serialize;

use crate::model::{DurationUnit, RecentlyCompletedWindow};

/// The picker's heading — web's `listSettings.admin.recentlyCompletedLabel`.
pub const LABEL_KEY: &str = "recently_completed.label";

/// What the setting does — web's `listSettings.admin.recentlyCompletedDescription`.
pub const DESCRIPTION_KEY: &str = "recently_completed.description";

/// Which row a window ticks, written as the window each preset stores.
#[derive(Clone, Copy)]
enum Preset {
    Default,
    Days(i64),
    SinceWeekday(i64),
    SinceDayOfMonth(i64),
    SpecificDate,
}

/// The nine rows, in web's order, each with its string-catalog key.
const PRESETS: [(&str, Preset); 9] = [
    ("recently_completed.preset.default_24h", Preset::Default),
    ("recently_completed.preset.last_7_days", Preset::Days(7)),
    ("recently_completed.preset.last_14_days", Preset::Days(14)),
    ("recently_completed.preset.last_28_days", Preset::Days(28)),
    ("recently_completed.preset.last_30_days", Preset::Days(30)),
    (
        "recently_completed.preset.since_last_sunday",
        Preset::SinceWeekday(0),
    ),
    (
        "recently_completed.preset.since_last_monday",
        Preset::SinceWeekday(1),
    ),
    (
        "recently_completed.preset.since_first_of_month",
        Preset::SinceDayOfMonth(1),
    ),
    (
        "recently_completed.preset.since_specific_date",
        Preset::SpecificDate,
    ),
];

/// Every key this picker asks a client to say: the heading, the description and a row each.
pub fn keys() -> Vec<&'static str> {
    [LABEL_KEY, DESCRIPTION_KEY]
        .into_iter()
        .chain(PRESETS.iter().map(|(key, _)| *key))
        .collect()
}

/// One row of the picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct RecentlyCompletedPick {
    /// The string-catalog key for its label.
    pub key: String,
    /// What choosing this row stores on the list. `None` for the default (store no window) and for
    /// the specific-date row (the shell collects the date and builds a `since-date` window).
    pub window: Option<RecentlyCompletedWindow>,
    pub is_selected: bool,
}

impl Preset {
    fn window(self) -> Option<RecentlyCompletedWindow> {
        match self {
            Preset::Default | Preset::SpecificDate => None,
            Preset::Days(amount) => Some(RecentlyCompletedWindow::Duration {
                amount,
                unit: DurationUnit::Day,
            }),
            Preset::SinceWeekday(weekday) => {
                Some(RecentlyCompletedWindow::SinceWeekday { weekday })
            }
            Preset::SinceDayOfMonth(day) => Some(RecentlyCompletedWindow::SinceDayOfMonth { day }),
        }
    }

    fn is_selected(self, chosen: Option<&RecentlyCompletedWindow>) -> bool {
        match (self, chosen) {
            (Preset::Default, None) => true,
            (Preset::SpecificDate, Some(RecentlyCompletedWindow::SinceDate { .. })) => true,
            (Preset::Default | Preset::SpecificDate, _) => false,
            (_, None) => false,
            (preset, Some(chosen)) => preset.window().as_ref() == Some(chosen),
        }
    }
}

/// The rows of the picker, with the list's current window ticked.
pub fn picks(window: Option<&RecentlyCompletedWindow>) -> Vec<RecentlyCompletedPick> {
    PRESETS
        .iter()
        .map(|(key, preset)| RecentlyCompletedPick {
            key: (*key).to_string(),
            window: preset.window(),
            is_selected: preset.is_selected(window),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selected(picks: &[RecentlyCompletedPick]) -> Vec<&str> {
        picks
            .iter()
            .filter(|pick| pick.is_selected)
            .map(|pick| pick.key.as_str())
            .collect()
    }

    /// Web's `RECENTLY_COMPLETED_PRESETS`, in its order — task de5ced93.
    #[test]
    fn the_rows_are_webs_presets_in_webs_order_task_de5ced93() {
        let picks = picks(None);
        let windows: Vec<_> = picks.iter().map(|pick| pick.window.clone()).collect();
        assert_eq!(
            windows,
            vec![
                None,
                Some(RecentlyCompletedWindow::Duration {
                    amount: 7,
                    unit: DurationUnit::Day
                }),
                Some(RecentlyCompletedWindow::Duration {
                    amount: 14,
                    unit: DurationUnit::Day
                }),
                Some(RecentlyCompletedWindow::Duration {
                    amount: 28,
                    unit: DurationUnit::Day
                }),
                Some(RecentlyCompletedWindow::Duration {
                    amount: 30,
                    unit: DurationUnit::Day
                }),
                Some(RecentlyCompletedWindow::SinceWeekday { weekday: 0 }),
                Some(RecentlyCompletedWindow::SinceWeekday { weekday: 1 }),
                Some(RecentlyCompletedWindow::SinceDayOfMonth { day: 1 }),
                None,
            ]
        );
    }

    #[test]
    fn no_window_ticks_the_default_row() {
        assert_eq!(
            selected(&picks(None)),
            vec!["recently_completed.preset.default_24h"]
        );
    }

    #[test]
    fn a_stored_window_ticks_the_row_that_equals_it() {
        let window = RecentlyCompletedWindow::SinceWeekday { weekday: 1 };
        assert_eq!(
            selected(&picks(Some(&window))),
            vec!["recently_completed.preset.since_last_monday"]
        );
    }

    /// Any date is the specific-date row; the date itself is shown by the shell.
    #[test]
    fn any_since_date_window_ticks_the_specific_date_row() {
        let window = RecentlyCompletedWindow::SinceDate {
            date: "2026-11-01".into(),
        };
        assert_eq!(
            selected(&picks(Some(&window))),
            vec!["recently_completed.preset.since_specific_date"]
        );
    }

    /// A window no row offers selects nothing, so a save does not rewrite it to the default.
    #[test]
    fn a_window_no_row_offers_ticks_nothing() {
        for window in [
            RecentlyCompletedWindow::Duration {
                amount: 3,
                unit: DurationUnit::Day,
            },
            RecentlyCompletedWindow::Duration {
                amount: 7,
                unit: DurationUnit::Week,
            },
            RecentlyCompletedWindow::SinceDayOfMonth { day: 15 },
        ] {
            assert!(selected(&picks(Some(&window))).is_empty(), "{window:?}");
        }
    }

    #[test]
    fn at_most_one_row_is_ever_ticked() {
        for pick in picks(None) {
            let chosen = pick.window.clone();
            assert!(selected(&super::picks(chosen.as_ref())).len() <= 1);
        }
    }
}
