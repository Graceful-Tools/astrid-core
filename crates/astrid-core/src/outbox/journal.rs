//! The journal on disk: entries, in order, that survive a crash.
//!
//! Ported from `astrid-ios/Astrid App/Core/Outbox/OutboxStore.swift`, with one deliberate
//! difference: the Apple journal is a file rewritten as a whole, this one is a table. A file has
//! to be read, mutated and written back for every status change, which is where its "a concurrent
//! enqueue can persist the journal mid-handler" hazard comes from — the one
//! [`super::scheduler::recovered_on_load`] exists to clean up after. A table updates the row it
//! means to, and that hazard shrinks to the genuine one: a process that dies while a request is
//! in flight.
//!
//! Ordering is by `sequence`, assigned by the database on insert, with `created_at` as the
//! human-meaningful field. Two entries enqueued in the same millisecond still have the order the
//! person performed them in.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension};

use super::entry::{Entry, Status};
use crate::model::date;
use crate::store::{Result, Store, StoreError};

/// Read every entry, oldest first, with anything left `running` by a dead process reset to
/// pending. This is the only way the runner loads the journal.
pub fn load(store: &Store) -> Result<Vec<Entry>> {
    let entries = store.transaction(|connection| {
        let entries = read_all(connection)?;
        let recovered = super::scheduler::recovered_on_load(&entries);
        // Write the recovery back, so a crash loop cannot resurrect the same wedge each launch.
        for entry in &recovered {
            connection.execute(
                "UPDATE outbox SET status = ?1 WHERE id = ?2 AND status = 'running'",
                rusqlite::params![entry.status.as_str(), entry.id],
            )?;
        }
        Ok(recovered)
    })?;
    Ok(entries)
}

/// Read the journal as it stands, without the recovery pass. For stats and tests.
pub fn all(store: &Store) -> Result<Vec<Entry>> {
    store.transaction(read_all)
}

/// Whether the journal already holds an entry of `kind` for `client_request_id`.
///
/// `EXISTS` on the read connection. The import that asks this (`ImportJournalEntry`) asks it once
/// per entry of a migrating client's whole journal, and it used to ask by reading and decoding
/// every entry in the Outbox to scan for one pair (task `71ddacb8`).
pub fn holds(store: &Store, kind: &str, client_request_id: &str) -> Result<bool> {
    store.reading(|connection| {
        Ok(connection.query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM outbox WHERE kind = ?1 AND client_request_id = ?2
             )",
            rusqlite::params![kind, client_request_id],
            |row| row.get::<_, i64>(0),
        )? != 0)
    })
}

pub fn enqueue(store: &Store, entry: &Entry) -> Result<Entry> {
    store.transaction(|connection| insert(connection, entry))
}

/// Enqueue several entries, in order, or none of them: a crash cannot keep one and lose another.
pub fn enqueue_all(store: &Store, entries: &[Entry]) -> Result<()> {
    store.transaction(|connection| {
        for entry in entries {
            insert(connection, entry)?;
        }
        Ok(())
    })
}

fn insert(connection: &Connection, entry: &Entry) -> Result<Entry> {
    connection.execute(
        "INSERT INTO outbox (
            id, kind, payload, client_request_id, depends_on, temp_id, status, attempts,
            next_attempt_at, last_error, result, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        rusqlite::params![
            entry.id,
            entry.kind,
            entry.payload.to_string(),
            entry.client_request_id,
            serde_json::to_string(&entry.depends_on).unwrap_or_else(|_| "[]".into()),
            entry.temp_id,
            entry.status.as_str(),
            entry.attempts,
            date::format(entry.next_attempt_at),
            entry.last_error,
            entry
                .result
                .as_ref()
                .map(|result| serde_json::to_string(result).unwrap_or_default()),
            date::format(entry.created_at),
            date::format(entry.updated_at),
        ],
    )?;
    let mut stored = entry.clone();
    stored.sequence = connection.last_insert_rowid();
    Ok(stored)
}

/// Claim an entry for a handler, refusing if something else got there first.
///
/// The compare-and-set on `status = 'pending'` is what makes two runners safe: the loser sees
/// `false` and moves on rather than sending the same write twice.
pub fn mark_running(store: &Store, id: &str, now: Timestamp) -> Result<bool> {
    store.transaction(|connection| {
        let changed = connection.execute(
            "UPDATE outbox SET status = 'running', updated_at = ?2
             WHERE id = ?1 AND status = 'pending'",
            rusqlite::params![id, date::format(now)],
        )?;
        Ok(changed == 1)
    })
}

/// Record success, along with whatever the handler produced for its dependents.
pub fn mark_completed(
    store: &Store,
    id: &str,
    result: Option<&std::collections::BTreeMap<String, String>>,
    now: Timestamp,
) -> Result<()> {
    store.transaction(|connection| {
        connection.execute(
            "UPDATE outbox SET status = 'completed', last_error = NULL, result = ?2,
                               updated_at = ?3
             WHERE id = ?1",
            rusqlite::params![
                id,
                result.map(|result| serde_json::to_string(result).unwrap_or_default()),
                date::format(now),
            ],
        )?;
        Ok(())
    })
}

/// Record a failure that is worth trying again, and when to try.
pub fn mark_retry(
    store: &Store,
    id: &str,
    attempts: i64,
    next_attempt_at: Timestamp,
    error: &str,
    now: Timestamp,
) -> Result<()> {
    store.transaction(|connection| {
        connection.execute(
            "UPDATE outbox SET status = 'pending', attempts = ?2, next_attempt_at = ?3,
                               last_error = ?4, updated_at = ?5
             WHERE id = ?1",
            rusqlite::params![
                id,
                attempts,
                date::format(next_attempt_at),
                error,
                date::format(now)
            ],
        )?;
        Ok(())
    })
}

/// Dead-letter an entry. It stays in the journal: a write that was refused is evidence the user
/// may need, and deleting it is how "it just disappeared" happens.
pub fn mark_dead(store: &Store, id: &str, error: &str, now: Timestamp) -> Result<()> {
    store.transaction(|connection| {
        connection.execute(
            "UPDATE outbox SET status = 'failedPermanent', last_error = ?2, updated_at = ?3
             WHERE id = ?1",
            rusqlite::params![id, error, date::format(now)],
        )?;
        Ok(())
    })
}

/// What an entry waiting for the network has as its `last_error`, so the network coming back can
/// find it.
pub const OFFLINE_PREFIX: &str = "offline: ";

/// The network is back: every write that was waiting for it may go now rather than at the end of
/// its wait. Answers how many.
pub fn wake_offline(store: &Store, now: Timestamp) -> Result<usize> {
    store.transaction(|connection| {
        let woken = connection.execute(
            "UPDATE outbox SET next_attempt_at = ?1
             WHERE status = 'pending' AND last_error LIKE ?2",
            rusqlite::params![date::format(now), format!("{OFFLINE_PREFIX}%")],
        )?;
        Ok(woken)
    })
}

/// Give every dead-lettered entry another go, from scratch: pending, no attempts, due now. What a
/// "retry failed writes" button does — the person has fixed whatever refused them (signed back in,
/// been re-added to the list). Answers how many.
///
/// An entry refused for a reason that has not changed is refused again and dead-lettered again,
/// with the same evidence; nothing is lost by trying.
pub fn revive_dead(store: &Store, now: Timestamp) -> Result<usize> {
    store.transaction(|connection| {
        let revived = connection.execute(
            &format!(
                "UPDATE outbox SET status = 'pending', attempts = 0, next_attempt_at = ?2,
                                   updated_at = ?2
                 WHERE {REVIVABLE}"
            ),
            rusqlite::params![date::format(revive_cutoff(now)), date::format(now)],
        )?;
        Ok(revived)
    })
}

/// Which dead letters a retry reaches: not a deletion, and not an old one. Replayed after days, a
/// delete removes what somebody has since gone back to, and a full-field edit overwrites what
/// changed elsewhere since.
///
/// One predicate, shared by the retry and by [`retryable_dead_count`] — the count a shell draws
/// beside its "Try again" link and the set that link revives must be the same set, or the row says
/// "1 refused" about a write the button cannot touch and never clears (task 22e9bc7b). `?1` is the
/// oldest `updated_at` still in reach.
const REVIVABLE: &str = "status = 'failedPermanent'
               AND kind NOT IN ('deleteTask', 'deleteList', 'deleteComment')
               AND updated_at >= ?1";

/// How far back a "retry failed writes" reaches.
pub const REVIVE_WINDOW_DAYS: i64 = 7;

fn revive_cutoff(now: Timestamp) -> Timestamp {
    date::minus(
        now,
        jiff::SignedDuration::from_hours(24 * REVIVE_WINDOW_DAYS),
    )
}

/// How many refused writes [`revive_dead`] would give another go — what a shell offers a retry
/// for, as opposed to [`Stats::failed`], which is every write that was refused at all.
///
/// A read, on the read connection: the shell asks after every sync pass.
pub fn retryable_dead_count(store: &Store, now: Timestamp) -> Result<usize> {
    store.reading(|connection| {
        let count: i64 = connection.query_row(
            &format!("SELECT COUNT(*) FROM outbox WHERE {REVIVABLE}"),
            [date::format(revive_cutoff(now))],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(0))
    })
}

/// Rewrite an entry's payload — used when a temporary id it names is resolved to a real one.
pub fn update_payload(
    store: &Store,
    id: &str,
    payload: &serde_json::Value,
    now: Timestamp,
) -> Result<()> {
    store.transaction(|connection| {
        connection.execute(
            "UPDATE outbox SET payload = ?2, updated_at = ?3 WHERE id = ?1",
            rusqlite::params![id, payload.to_string(), date::format(now)],
        )?;
        Ok(())
    })
}

/// Drop the completed entries nothing needs any more.
pub fn prune(store: &Store, now: Timestamp) -> Result<usize> {
    store.transaction(|connection| {
        let entries = read_all(connection)?;
        let keep: std::collections::HashSet<String> = super::scheduler::pruned(&entries, now)
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        let mut removed = 0;
        for entry in entries {
            if !keep.contains(&entry.id) {
                connection.execute("DELETE FROM outbox WHERE id = ?1", [&entry.id])?;
                removed += 1;
            }
        }
        Ok(removed)
    })
}

pub fn entry(store: &Store, id: &str) -> Result<Option<Entry>> {
    store.transaction(|connection| {
        let mut statement =
            connection.prepare(&format!("SELECT {COLUMNS} FROM outbox WHERE id = ?1"))?;
        let found = statement.query_row([id], read_entry).optional()?;
        found.transpose()
    })
}

/// The newest `limit` refused writes — for the "why did this not land" readout, without reading
/// the whole journal every time the count is drawn.
pub fn dead_letters(store: &Store, limit: usize) -> Result<Vec<Entry>> {
    store.transaction(|connection| {
        let mut statement = connection.prepare(&format!(
            "SELECT {COLUMNS} FROM outbox WHERE status = 'failedPermanent'
             ORDER BY updated_at DESC LIMIT ?1"
        ))?;
        let rows = statement.query_map([limit as i64], read_entry)?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row??);
        }
        Ok(entries)
    })
}

/// Remove an entry only if nothing has claimed it yet. Answers whether it was removed — `false`
/// when it is already being sent.
pub fn remove_if_pending(store: &Store, id: &str) -> Result<bool> {
    store.transaction(|connection| {
        let removed = connection.execute(
            "DELETE FROM outbox WHERE id = ?1 AND status = 'pending'",
            [id],
        )?;
        Ok(removed == 1)
    })
}

/// Remove an entry outright. Sign-out, withdrawing a chat message that was never sent, and the
/// tests do this; ordinary life dead-letters.
pub fn remove(store: &Store, id: &str) -> Result<()> {
    store.transaction(|connection| {
        connection.execute("DELETE FROM outbox WHERE id = ?1", [id])?;
        Ok(())
    })
}

/// How the queue is doing, for the status the shell shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub pending: usize,
    pub running: usize,
    pub completed: usize,
    pub failed: usize,
}

impl Stats {
    /// Whether there is unsent work. What "not synced yet" means in the UI.
    pub fn has_unsent_work(&self) -> bool {
        self.pending > 0 || self.running > 0
    }
}

/// The real ids that journaled writes name in `field` — `taskId`, `listId` — for the kinds given
/// (every kind when `kinds` is `None`), among entries still to be sent and, with
/// `include_completed`, those sent recently.
///
/// What the sync pass asks before it lets a pulled row overwrite, resurrect or forget one this
/// machine has touched: a pull must not bring back a task deleted here whose delete is on its way,
/// nor forget one whose edit is.
pub fn ids_named(
    store: &Store,
    kinds: Option<&[&str]>,
    field: &str,
    include_completed: bool,
) -> Result<std::collections::HashSet<String>> {
    let entries = all(store)?;
    // Gather first, resolve once. Resolving inside the loop took the read lock per journalled
    // entry, and a sync pass asks this two to four times (task `f7d45608`).
    let named: Vec<&str> = entries
        .iter()
        .filter(|entry| {
            let live = match entry.status {
                Status::Pending | Status::Running => true,
                Status::Completed => include_completed,
                Status::FailedPermanent => false,
            };
            live && !kinds.is_some_and(|kinds| !kinds.contains(&entry.kind.as_str()))
        })
        .filter_map(|entry| entry.payload.get(field).and_then(serde_json::Value::as_str))
        .collect();
    let resolved = store.resolve_ids(named.iter().copied())?;

    let mut ids = std::collections::HashSet::with_capacity(named.len() * 2);
    for id in named {
        if let Some(real) = resolved.get(id) {
            ids.insert(real.clone());
        }
        ids.insert(id.to_string());
    }
    Ok(ids)
}

/// Whether anything is waiting to go. One indexed lookup on the READ connection, for the caller
/// that asks after every command: through [`Store::transaction`] it took the writer's lock and
/// opened a transaction to answer a one-row question (task `f7d45608`).
pub fn has_pending(store: &Store) -> Result<bool> {
    store.reading(|connection| {
        let pending: i64 = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM outbox WHERE status = 'pending')",
            [],
            |row| row.get(0),
        )?;
        Ok(pending != 0)
    })
}

/// The journal's counts by status. Counted in SQL off `outbox_by_status`: the Apple shells ask
/// after every reload, and reading and parsing every row's payload just to count them was the
/// cost of each ask.
pub fn stats(store: &Store) -> Result<Stats> {
    store.transaction(|connection| {
        let mut statement =
            connection.prepare_cached("SELECT status, COUNT(*) FROM outbox GROUP BY status")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut stats = Stats::default();
        for row in rows {
            let (status, count) = row?;
            let count = usize::try_from(count).unwrap_or(0);
            // `from_wire`, so a status a newer build wrote counts the way `all` would read it.
            match Status::from_wire(&status) {
                Status::Pending => stats.pending += count,
                Status::Running => stats.running += count,
                Status::Completed => stats.completed += count,
                Status::FailedPermanent => stats.failed += count,
            }
        }
        Ok(stats)
    })
}

const COLUMNS: &str = "id, kind, payload, client_request_id, depends_on, temp_id, status, \
     attempts, next_attempt_at, last_error, result, created_at, updated_at, sequence";

/// [`all`], on a connection a caller already holds — a sync pass inside its transaction.
pub(crate) fn all_in(connection: &Connection) -> Result<Vec<Entry>> {
    read_all(connection)
}

fn read_all(connection: &Connection) -> Result<Vec<Entry>> {
    let mut statement = connection.prepare(&format!(
        "SELECT {COLUMNS} FROM outbox ORDER BY sequence ASC"
    ))?;
    let rows = statement.query_map([], read_entry)?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row??);
    }
    Ok(entries)
}

/// Reading a row is fallible twice over: the database can fail, and so can the JSON inside it.
/// The two are kept apart so a single unreadable payload is reported as corruption rather than as
/// a database error nobody can act on.
fn read_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<Entry>> {
    let payload: String = row.get(2)?;
    let depends_on: String = row.get(4)?;
    let status: String = row.get(6)?;
    let next_attempt_at: String = row.get(8)?;
    let result: Option<String> = row.get(10)?;
    let created_at: String = row.get(11)?;
    let updated_at: String = row.get(12)?;

    let parsed = (|| -> Result<Entry> {
        Ok(Entry {
            id: row_text(row, 0)?,
            kind: row_text(row, 1)?,
            payload: serde_json::from_str(&payload)
                .map_err(|error| StoreError::Corrupt(error.to_string()))?,
            client_request_id: row_text(row, 3)?,
            depends_on: serde_json::from_str(&depends_on).unwrap_or_default(),
            temp_id: row_optional_text(row, 5)?,
            status: Status::from_wire(&status),
            attempts: row_int(row, 7)?,
            next_attempt_at: date::parse(&next_attempt_at).ok_or_else(|| {
                StoreError::Corrupt(format!("unreadable next_attempt_at: {next_attempt_at}"))
            })?,
            last_error: row_optional_text(row, 9)?,
            result: result.and_then(|result| serde_json::from_str(&result).ok()),
            created_at: date::parse(&created_at).ok_or_else(|| {
                StoreError::Corrupt(format!("unreadable created_at: {created_at}"))
            })?,
            updated_at: date::parse(&updated_at).unwrap_or_else(Timestamp::now),
            sequence: row_int(row, 13)?,
        })
    })();
    Ok(parsed)
}

fn row_text(row: &rusqlite::Row<'_>, index: usize) -> Result<String> {
    Ok(row.get(index)?)
}

fn row_optional_text(row: &rusqlite::Row<'_>, index: usize) -> Result<Option<String>> {
    Ok(row.get(index)?)
}

fn row_int(row: &rusqlite::Row<'_>, index: usize) -> Result<i64> {
    Ok(row.get(index)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outbox::entry::kind;
    use jiff::SignedDuration;

    fn t0() -> Timestamp {
        date::parse("2026-09-07T12:00:00Z").expect("an instant")
    }

    fn new_entry(id: &str) -> Entry {
        Entry::new(
            id,
            kind::CREATE_TASK,
            serde_json::json!({ "title": "Buy milk" }),
            format!("temp_{id}"),
            t0(),
        )
    }

    /// Task `f7d45608`: `App::run` asks this after every single command, and it took the writer's
    /// lock and opened a transaction to answer one `SELECT EXISTS`.
    #[test]
    fn f7d45608_has_pending_opens_no_transaction() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("e1")).expect("enqueues");

        crate::store::opened::reset();
        assert!(has_pending(&store).expect("reads"));
        assert_eq!(
            crate::store::opened::transactions(),
            0,
            "a one-row question must not take the writer's lock"
        );
        assert_eq!(crate::store::opened::reads(), 1);
    }

    /// Task `f7d45608`: a sync pass asks `ids_named` two to four times, and it resolved each
    /// journalled id in a read of its own — the read lock once per entry.
    #[test]
    fn f7d45608_ids_named_resolves_every_id_in_one_read() {
        let store = Store::in_memory().expect("opens");
        for index in 0..20 {
            let mut entry = new_entry(&format!("e{index}"));
            entry.payload = serde_json::json!({ "taskId": format!("t{index}") });
            enqueue(&store, &entry).expect("enqueues");
        }

        crate::store::opened::reset();
        let named = ids_named(&store, None, "taskId", false).expect("reads");
        assert_eq!(named.len(), 20);
        assert_eq!(
            crate::store::opened::reads(),
            1,
            "twenty entries must cost one read, not twenty"
        );
    }

    /// And the answer is unchanged: both the temporary id a write names and whatever it has since
    /// resolved to, so a pull cannot overwrite either.
    #[test]
    fn ids_named_answers_the_temporary_id_and_the_real_one() {
        let store = Store::in_memory().expect("opens");
        let mut entry = new_entry("e1");
        entry.payload = serde_json::json!({ "taskId": "temp_1" });
        enqueue(&store, &entry).expect("enqueues");
        store
            .record_id_mapping("temp_1", "cm3real", t0())
            .expect("records");

        let named = ids_named(&store, None, "taskId", false).expect("reads");
        assert!(
            named.contains("temp_1") && named.contains("cm3real"),
            "{named:?}"
        );
    }

    #[test]
    fn an_entry_round_trips_through_the_journal() {
        let store = Store::in_memory().expect("opens");
        let stored = enqueue(&store, &new_entry("e1")).expect("enqueues");
        assert!(stored.sequence > 0);

        let read = entry(&store, "e1").expect("reads").expect("present");
        assert_eq!(read.kind, kind::CREATE_TASK);
        assert_eq!(read.payload["title"], "Buy milk");
        assert_eq!(read.client_request_id, "temp_e1");
        assert_eq!(read.status, Status::Pending);
        assert_eq!(read.next_attempt_at, t0());
    }

    /// The order the person performed the writes in, even inside one millisecond.
    #[test]
    fn entries_come_back_in_the_order_they_were_enqueued() {
        let store = Store::in_memory().expect("opens");
        for id in ["a", "b", "c"] {
            enqueue(&store, &new_entry(id)).expect("enqueues");
        }
        let ids: Vec<String> = all(&store)
            .expect("reads")
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        assert_eq!(ids, vec!["a", "b", "c"]);
    }

    /// Two runners, one entry. The loser has to see that it lost, or the write is sent twice.
    #[test]
    fn only_one_claim_on_an_entry_succeeds() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("e1")).expect("enqueues");
        assert!(mark_running(&store, "e1", t0()).expect("claims"));
        assert!(!mark_running(&store, "e1", t0()).expect("claims"));
    }

    #[test]
    fn a_retry_records_when_and_why() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("e1")).expect("enqueues");
        mark_running(&store, "e1", t0()).expect("claims");
        mark_retry(
            &store,
            "e1",
            1,
            t0() + SignedDuration::from_secs(2),
            "500 the server fell over",
            t0(),
        )
        .expect("records");

        let read = entry(&store, "e1").expect("reads").expect("present");
        assert_eq!(read.status, Status::Pending);
        assert_eq!(read.attempts, 1);
        assert_eq!(read.next_attempt_at, t0() + SignedDuration::from_secs(2));
        assert!(read.last_error.expect("an error").contains("500"));
    }

    /// A refused write is evidence. Deleting it is how "it just disappeared" happens.
    #[test]
    fn a_dead_letter_stays_in_the_journal_with_its_reason() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("e1")).expect("enqueues");
        mark_dead(&store, "e1", "403 not yours", t0()).expect("records");

        let read = entry(&store, "e1").expect("reads").expect("present");
        assert_eq!(read.status, Status::FailedPermanent);
        assert_eq!(read.last_error.as_deref(), Some("403 not yours"));
    }

    #[test]
    fn a_dead_letter_can_be_given_another_go() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("e1")).expect("enqueues");
        enqueue(&store, &new_entry("e2")).expect("enqueues");
        mark_retry(
            &store,
            "e1",
            9,
            t0() + SignedDuration::from_hours(1),
            "500",
            t0(),
        )
        .expect("records");
        mark_dead(&store, "e1", "403 not yours", t0()).expect("records");

        let later = t0() + SignedDuration::from_mins(5);
        assert_eq!(revive_dead(&store, later).expect("revives"), 1);
        let read = entry(&store, "e1").expect("reads").expect("present");
        assert_eq!(read.status, Status::Pending);
        assert_eq!(read.attempts, 0);
        assert_eq!(read.next_attempt_at, later);
    }

    /// Retrying refused writes does not replay a delete, nor anything refused more than a week
    /// ago: either would overwrite or remove what has happened since.
    #[test]
    fn a_retry_leaves_old_writes_and_deletes_alone() {
        let store = Store::in_memory().expect("opens");
        let mut delete = new_entry("delete");
        delete.kind = kind::DELETE_TASK.to_string();
        enqueue(&store, &delete).expect("enqueues");
        enqueue(&store, &new_entry("old")).expect("enqueues");
        enqueue(&store, &new_entry("recent")).expect("enqueues");
        mark_dead(&store, "delete", "403", t0()).expect("records");
        mark_dead(&store, "old", "403", t0()).expect("records");
        mark_dead(
            &store,
            "recent",
            "403",
            t0() + SignedDuration::from_hours(24 * 9),
        )
        .expect("records");

        let now = t0() + SignedDuration::from_hours(24 * 10);
        assert_eq!(revive_dead(&store, now).expect("revives"), 1);
        assert_eq!(
            entry(&store, "recent")
                .expect("reads")
                .expect("present")
                .status,
            Status::Pending
        );
        assert_eq!(
            entry(&store, "old")
                .expect("reads")
                .expect("present")
                .status,
            Status::FailedPermanent
        );
        assert_eq!(
            entry(&store, "delete")
                .expect("reads")
                .expect("present")
                .status,
            Status::FailedPermanent
        );
    }

    /// The number drawn beside "Try again" has to be a number pressing it can act on.
    ///
    /// `failed` counts every write the Outbox gave up on, including the two kinds
    /// [`revive_dead`] deliberately never touches — a refused delete, and anything refused more
    /// than [`REVIVE_WINDOW_DAYS`] ago. A shell drawing `failed` beside the retry link therefore
    /// showed "1 refused", answered "nothing to retry" when pressed, and never cleared
    /// (task 22e9bc7b).
    #[test]
    fn only_dead_letters_a_retry_would_revive_count_as_retryable_task_22e9bc7b() {
        let store = Store::in_memory().expect("opens");
        let mut delete = new_entry("delete");
        delete.kind = kind::DELETE_TASK.to_string();
        enqueue(&store, &delete).expect("enqueues");
        enqueue(&store, &new_entry("old")).expect("enqueues");
        enqueue(&store, &new_entry("recent")).expect("enqueues");
        mark_dead(
            &store,
            "delete",
            "403",
            t0() + SignedDuration::from_hours(24 * 9),
        )
        .expect("records");
        mark_dead(&store, "old", "403", t0()).expect("records");
        mark_dead(
            &store,
            "recent",
            "403",
            t0() + SignedDuration::from_hours(24 * 9),
        )
        .expect("records");

        let now = t0() + SignedDuration::from_hours(24 * 10);
        assert_eq!(
            stats(&store).expect("reads").failed,
            3,
            "all three are writes the server refused"
        );
        let retryable = retryable_dead_count(&store, now).expect("counts");
        assert_eq!(retryable, 1, "only `recent` is within reach of a retry");
        // The count and the button are the same predicate, so this cannot drift.
        assert_eq!(revive_dead(&store, now).expect("revives"), retryable);
    }

    /// Nothing refused, nothing to offer: the row is absent rather than reading "0 refused".
    #[test]
    fn an_empty_journal_has_nothing_to_retry_task_22e9bc7b() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("waiting")).expect("enqueues");
        assert_eq!(
            retryable_dead_count(&store, t0()).expect("counts"),
            0,
            "a write still waiting to go is not a refused one"
        );
    }

    #[test]
    fn a_completion_carries_what_dependents_need() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("e1")).expect("enqueues");
        let result =
            std::collections::BTreeMap::from([("taskId".to_string(), "cm3real".to_string())]);
        mark_completed(&store, "e1", Some(&result), t0()).expect("records");

        let read = entry(&store, "e1").expect("reads").expect("present");
        assert_eq!(read.status, Status::Completed);
        assert_eq!(read.result.expect("a result")["taskId"], "cm3real");
    }

    /// The crash case: a process that died mid-request left an entry claimed. On the next launch
    /// it has to become runnable again, and the fix has to be written back so a crash loop cannot
    /// rebuild the same wedge every time.
    #[test]
    fn loading_the_journal_frees_whatever_was_in_flight() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("e1")).expect("enqueues");
        mark_running(&store, "e1", t0()).expect("claims");

        let loaded = load(&store).expect("loads");
        assert_eq!(loaded[0].status, Status::Pending);
        assert_eq!(
            all(&store).expect("reads")[0].status,
            Status::Pending,
            "the recovery has to be persisted, not just returned"
        );
    }

    #[test]
    fn pruning_keeps_what_is_still_referenced_and_drops_what_is_not() {
        let store = Store::in_memory().expect("opens");
        enqueue(&store, &new_entry("old")).expect("enqueues");
        enqueue(&store, &new_entry("referenced")).expect("enqueues");
        let mut waiting = new_entry("waiting");
        waiting.depends_on = vec!["referenced".to_string()];
        enqueue(&store, &waiting).expect("enqueues");

        mark_completed(&store, "old", None, t0()).expect("records");
        mark_completed(&store, "referenced", None, t0()).expect("records");

        let later =
            t0() + SignedDuration::from_secs(super::super::scheduler::COMPLETED_RETENTION_SECS * 2);
        assert_eq!(prune(&store, later).expect("prunes"), 1);
        assert!(entry(&store, "old").expect("reads").is_none());
        assert!(entry(&store, "referenced").expect("reads").is_some());
    }

    #[test]
    fn the_stats_say_whether_anything_is_still_unsent() {
        let store = Store::in_memory().expect("opens");
        assert!(!stats(&store).expect("reads").has_unsent_work());

        enqueue(&store, &new_entry("e1")).expect("enqueues");
        enqueue(&store, &new_entry("e2")).expect("enqueues");
        mark_dead(&store, "e2", "403", t0()).expect("records");

        let stats = stats(&store).expect("reads");
        assert_eq!(stats.pending, 1);
        assert_eq!(stats.failed, 1);
        assert!(stats.has_unsent_work());
    }

    #[test]
    fn the_stats_count_every_status_and_read_an_unknown_one_as_pending() {
        let store = Store::in_memory().expect("opens");
        for id in ["p1", "p2", "done", "dead", "future"] {
            enqueue(&store, &new_entry(id)).expect("enqueues");
        }
        mark_completed(&store, "done", None, t0()).expect("records");
        mark_dead(&store, "dead", "403", t0()).expect("records");
        store
            .transaction(|connection| {
                connection.execute(
                    "UPDATE outbox SET status = 'paused' WHERE id = 'future'",
                    [],
                )?;
                Ok(())
            })
            .expect("writes");

        let stats = stats(&store).expect("reads");
        assert_eq!(
            (stats.pending, stats.running, stats.completed, stats.failed),
            (3, 0, 1, 1)
        );
        // The same answer the row-by-row read gives.
        let by_rows = all(&store).expect("reads");
        assert_eq!(
            by_rows
                .iter()
                .filter(|e| e.status == Status::Pending)
                .count(),
            3
        );
    }
}
