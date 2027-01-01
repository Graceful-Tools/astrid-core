//! Whether anybody is using the app, kept so the live stream can close when nobody is (ADEV-1673).
//!
//! The shell reports one of three words and nothing else; this keeps the clock, and
//! [`astrid_rules::live_updates`] decides. A shell that never reports keeps its connection, as
//! every shell did before this existed.

use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use astrid_rules::live_updates::{self, Presence};
use serde::Deserialize;
use tokio::sync::Notify;

/// What a shell says about the person in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Activity {
    /// On screen, and just shown or touched.
    Active,
    /// On screen, and not touched. Never restarts the half hour; it says "shown" if it was hidden.
    Idle,
    /// Nothing of the app is on screen.
    Hidden,
}

/// A moment, on the clock the loops sleep on and on the wall. Neither is enough alone: the first
/// stops while a phone is asleep, so an hour in a pocket reads as a minute, and the second does not
/// move in a test and can be set by hand.
#[derive(Debug, Clone, Copy)]
struct Moment {
    steady: tokio::time::Instant,
    wall: SystemTime,
}

impl Moment {
    fn now() -> Self {
        Moment {
            steady: tokio::time::Instant::now(),
            wall: SystemTime::now(),
        }
    }

    fn secs_ago(&self, now: &Moment) -> u64 {
        let steady = now.steady.saturating_duration_since(self.steady);
        // A wall clock that went back says nothing.
        let wall = now.wall.duration_since(self.wall).unwrap_or_default();
        steady.max(wall).as_secs()
    }
}

#[derive(Debug, Clone, Copy)]
struct Reported {
    on_screen: bool,
    changed: Moment,
    used: Option<Moment>,
}

impl Reported {
    fn presence(&self, now: &Moment) -> Presence {
        Presence {
            on_screen: self.on_screen,
            changed_secs_ago: self.changed.secs_ago(now),
            used_secs_ago: self.used.map(|used| used.secs_ago(now)),
        }
    }
}

/// The last thing the shell reported, and a bell for the stream loop.
#[derive(Default)]
pub(crate) struct Watch {
    reported: Mutex<Option<Reported>>,
    changed: Notify,
}

impl Watch {
    /// Record a report. Answers whether the app has just come back: shown, or touched after the
    /// connection was given up. That is when a stream that is down should try at once.
    pub(crate) fn report(&self, activity: Activity) -> bool {
        self.report_at(activity, Moment::now())
    }

    fn report_at(&self, activity: Activity, now: Moment) -> bool {
        let on_screen = activity != Activity::Hidden;
        let was = {
            let mut held = self.reported.lock().expect("presence lock");
            let was = *held;
            *held = Some(Reported {
                on_screen,
                // Said again, not changed again: a repeated "hidden" must not restart the wait.
                changed: match was {
                    Some(was) if was.on_screen == on_screen => was.changed,
                    _ => now,
                },
                used: match activity {
                    Activity::Active => Some(now),
                    Activity::Idle | Activity::Hidden => was.and_then(|was| was.used),
                },
            });
            was
        };
        self.changed.notify_one();
        was.is_some_and(|was| {
            let given_up = !live_updates::connection(&was.presence(&now)).connect;
            on_screen && (!was.on_screen || (activity == Activity::Active && given_up))
        })
    }

    /// How long until the connection should close: `None` for never (nobody reports), zero for now.
    fn closes_in(&self) -> Option<Duration> {
        let held = (*self.reported.lock().expect("presence lock"))?;
        let answer = live_updates::connection(&held.presence(&Moment::now()));
        Some(Duration::from_secs(answer.closes_in_secs.unwrap_or(0)))
    }

    /// Whether the connection is worth holding now.
    pub(crate) fn wants_stream(&self) -> bool {
        self.closes_in() != Some(Duration::ZERO)
    }

    /// Returns once nobody has used the app for long enough that the connection should close.
    pub(crate) async fn unused(&self) {
        loop {
            match self.closes_in() {
                None => self.changed.notified().await,
                Some(Duration::ZERO) => return,
                Some(wait) => tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    _ = self.changed.notified() => {}
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A phone asleep in a pocket: the clock the loops sleep on stood still, the wall did not.
    /// Without the wall, the app would be taken for hidden a minute ago and connect again.
    #[test]
    fn time_asleep_counts_as_time_away_adev_1673() {
        let hidden = Moment::now_for_test();
        let woke = Moment {
            steady: hidden.steady + Duration::from_secs(60),
            wall: hidden.wall + Duration::from_secs(3600),
        };
        assert_eq!(hidden.secs_ago(&woke), 3600);

        let set_back = Moment {
            steady: hidden.steady + Duration::from_secs(60),
            wall: hidden.wall - Duration::from_secs(3600),
        };
        assert_eq!(hidden.secs_ago(&set_back), 60);
    }

    #[tokio::test(start_paused = true)]
    async fn hidden_said_twice_is_hidden_once_adev_1673() {
        let watch = Watch::default();
        watch.report(Activity::Hidden);
        tokio::time::advance(Duration::from_secs(200)).await;
        watch.report(Activity::Hidden);
        tokio::time::advance(Duration::from_secs(100)).await;
        assert!(!watch.wants_stream());
    }

    #[tokio::test(start_paused = true)]
    async fn idle_shows_the_app_but_is_not_a_use_adev_1673() {
        let watch = Watch::default();
        watch.report(Activity::Active);
        tokio::time::advance(Duration::from_secs(1700)).await;
        assert!(!watch.report(Activity::Idle));
        tokio::time::advance(Duration::from_secs(100)).await;
        assert!(!watch.wants_stream(), "idle did not restart the half hour");

        watch.report(Activity::Hidden);
        assert!(watch.report(Activity::Idle), "shown again");
        assert!(watch.wants_stream());
    }

    /// Touches come many a second. Only the one that brings the app back may restart a stream.
    #[tokio::test(start_paused = true)]
    async fn only_the_touch_that_brings_it_back_says_so_adev_1673() {
        let watch = Watch::default();
        assert!(!watch.report(Activity::Active), "it was never away");
        assert!(!watch.report(Activity::Active));
        tokio::time::advance(Duration::from_secs(1800)).await;
        assert!(watch.report(Activity::Active));
        assert!(!watch.report(Activity::Active));
    }

    impl Moment {
        fn now_for_test() -> Self {
            Moment {
                steady: tokio::time::Instant::from_std(std::time::Instant::now()),
                wall: SystemTime::now(),
            }
        }
    }
}
