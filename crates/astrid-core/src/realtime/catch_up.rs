//! Hearing what was said while the stream was closed (ADEV-1673).
//!
//! On connecting again the stream asks the server for everything `since` a moment, and the server
//! replays it. Three things make that complete, and each loses or repeats changes if it is wrong:
//!
//! - **The moment is the last ping, less an overlap** ([`live_updates::since`]). Not the last
//!   `connected` frame, which is sent before the replay: a connection that dropped between the two
//!   would move the moment past events that never arrived.
//! - **The overlap repeats events**, so each one is remembered until it can no longer be replayed.
//! - **The server keeps 15 minutes.** Away for longer, the shell is told to read everything again.
//!
//! Every time here is the server's, read off its frames. A phone's clock can be wrong, and the one
//! the loops sleep on stops while the phone does.

use std::collections::HashMap;

use astrid_rules::live_updates::{self, Absence};

use super::parse::Stamp;

#[derive(Default)]
pub(crate) struct CatchUp {
    /// Whose stream this is: another account's moments mean nothing.
    epoch: u64,
    last_ping_ms: Option<i64>,
    /// Events heard since [`live_updates::since`], by what they said, with when.
    seen: HashMap<u64, i64>,
    /// The time away is measured once per connection, on its first frame that tells the time.
    measured: bool,
}

/// What a frame means for catching up.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// Act on it.
    New,
    /// Already acted on.
    Repeat,
    /// The server told the time for the first time since connecting *again*.
    Resumed { read_everything: bool },
}

impl CatchUp {
    /// A connection is about to open: what to ask from, or `None` when nothing was missed.
    pub(crate) fn connecting(&mut self, epoch: u64) -> Option<i64> {
        if self.epoch != epoch {
            *self = CatchUp {
                epoch,
                ..Default::default()
            };
        }
        self.measured = false;
        self.last_ping_ms.map(live_updates::since)
    }

    pub(crate) fn hear(&mut self, stamp: &Stamp) -> Heard {
        match stamp.kind.as_str() {
            "connected" | "ping" => self.hear_time(stamp),
            _ => {
                // The same change is the same bytes, the millisecond it was made included.
                match self.seen.insert(stamp.says, stamp.at_ms) {
                    Some(_) => Heard::Repeat,
                    None => Heard::New,
                }
            }
        }
    }

    fn hear_time(&mut self, stamp: &Stamp) -> Heard {
        let before = self.last_ping_ms;
        if stamp.kind == "ping" || before.is_none() {
            self.last_ping_ms = Some(stamp.at_ms);
            let since = live_updates::since(stamp.at_ms);
            self.seen.retain(|_, at| *at > since);
        }
        if std::mem::replace(&mut self.measured, true) || before.is_none() {
            return Heard::New;
        }
        Heard::Resumed {
            read_everything: live_updates::resume(&Absence {
                last_ping_ms: before,
                now_ms: stamp.at_ms,
            })
            .read_everything,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    fn stamp(kind: &str, at_ms: i64, says: u64) -> Stamp {
        Stamp {
            kind: kind.into(),
            at_ms,
            says,
        }
    }

    /// `connected` is sent before the replay. Moving on at it would skip the replay for good if
    /// the connection dropped between the two.
    #[test]
    fn a_connection_that_dropped_before_its_replay_asks_again_adev_1673() {
        let mut catch_up = CatchUp::default();
        assert_eq!(catch_up.connecting(0), None);
        catch_up.hear(&stamp("connected", 0, 0));
        catch_up.hear(&stamp("ping", MINUTE, 0));

        let since = catch_up.connecting(0);
        assert_eq!(since, Some(MINUTE - 30_000));
        catch_up.hear(&stamp("connected", 5 * MINUTE, 0));
        assert_eq!(catch_up.connecting(0), since);
    }

    /// Another instance's change, sent before the last ping and delivered after it, is inside the
    /// overlap: asked for again if it was missed, dropped if it was not.
    #[test]
    fn what_the_overlap_repeats_is_dropped_adev_1673() {
        let mut catch_up = CatchUp::default();
        catch_up.connecting(0);
        catch_up.hear(&stamp("connected", 0, 0));
        assert_eq!(
            catch_up.hear(&stamp("task_updated", MINUTE - 10_000, 7)),
            Heard::New
        );
        catch_up.hear(&stamp("ping", MINUTE, 0));

        assert!(catch_up.connecting(0).unwrap() < MINUTE - 15_000);
        assert_eq!(
            catch_up.hear(&stamp("task_updated", MINUTE - 10_000, 7)),
            Heard::Repeat
        );
        assert_eq!(
            catch_up.hear(&stamp("task_updated", MINUTE - 15_000, 8)),
            Heard::New
        );
    }

    #[test]
    fn what_can_no_longer_be_replayed_is_forgotten_adev_1673() {
        let mut catch_up = CatchUp::default();
        catch_up.connecting(0);
        catch_up.hear(&stamp("connected", 0, 0));
        for event in 0..100 {
            catch_up.hear(&stamp("task_updated", event, event as u64));
        }
        catch_up.hear(&stamp("ping", MINUTE, 0));
        assert!(catch_up.seen.is_empty());
    }

    #[test]
    fn the_next_account_starts_from_nothing_adev_1673() {
        let mut catch_up = CatchUp::default();
        catch_up.connecting(0);
        catch_up.hear(&stamp("ping", MINUTE, 0));
        assert_eq!(catch_up.connecting(1), None);
        assert_eq!(
            catch_up.hear(&stamp("connected", 99 * MINUTE, 0)),
            Heard::New
        );
    }
}
