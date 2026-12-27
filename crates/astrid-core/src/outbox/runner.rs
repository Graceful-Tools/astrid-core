//! Draining the journal.
//!
//! Ported from `astrid-ios/Astrid App/Core/Outbox/OutboxRunner.swift`.
//!
//! One pass does four things, in this order, and the order matters:
//!
//! 1. **Load and recover.** Anything a dead process left claimed becomes pending again.
//! 2. **Strand.** Entries whose dependency can never complete are dead-lettered *before* the batch
//!    is chosen, so they never occupy a lane a runnable entry needs.
//! 3. **Dispatch.** At most one entry per lane, up to the concurrency limit, oldest first.
//! 4. **Prune.** Completed entries nothing still refers to are dropped.
//!
//! The pass repeats until nothing is runnable, so a create that completes unblocks the edits
//! behind it within the same drain rather than on the next tick — which is what makes "type a
//! task, edit it, watch it sync" feel like one operation instead of three.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use futures_util::StreamExt;
use jiff::Timestamp;

use crate::api::ApiClient;
use crate::platform::Clock;
use crate::store::{Result, Store};

use super::entry::{kind, Entry};
use super::handlers::{self, Outcome};
use super::{journal, scheduler};

/// How many entries may be in flight at once.
///
/// Small on purpose. The lanes already stop two writes to one entity racing; the remaining
/// argument for concurrency is latency across unrelated entities, and past four the server's
/// rate limiting starts costing more than the parallelism wins.
pub const CONCURRENCY_LIMIT: usize = 4;

/// A cap on how many times one drain re-runs before giving the caller its turn back.
///
/// Not a correctness bound — the loop terminates on its own when nothing is runnable — but a
/// liveness one: a pathological journal must not hold the runner forever.
const MAX_PASSES: usize = 64;

/// What a drain did, for logging and for the tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrainReport {
    pub completed: usize,
    pub retried: usize,
    pub dead_lettered: usize,
    pub pruned: usize,
    /// What the entries whose fate was settled — delivered or dead-lettered — touched.
    pub delivered: Delivery,
}

/// What a drain's settled entries touched, so a shell re-reads those rows and nothing else
/// (AITD-454).
///
/// Before this the delivery loop announced every delivery as "something moved, cannot say what",
/// and the Apple shell answered that by reading every task in the cache — up to three times — and
/// every open comment thread and chat channel, on every write. A delivery knows exactly what it
/// wrote: the entry names it.
///
/// Ids are in the order first touched, without repeats. A create names both its temporary id and
/// the server's, so a shell that drew the optimistic row can swap it for the real one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delivery {
    pub task_ids: Vec<String>,
    pub list_ids: Vec<String>,
    /// Tasks whose comment threads moved.
    pub comment_task_ids: Vec<String>,
    pub channel_ids: Vec<String>,
    /// Projects whose goals and guardrails moved (ADEV-187).
    pub project_ids: Vec<String>,
    /// Channels where Astrid was asked and will not be the one to answer (ADEV-1286): nobody took
    /// the question, another agent or the person's own computer did, or it was refused for good.
    pub not_answering_channel_ids: Vec<String>,
    /// An entry settled whose kind this build cannot describe — one a newer build journalled.
    /// The shell refreshes everything it shows, as it did for every delivery before.
    pub undescribed: bool,
}

impl Delivery {
    /// Whether anything settled that a shell should hear about.
    pub fn is_empty(&self) -> bool {
        self.task_ids.is_empty()
            && self.list_ids.is_empty()
            && self.comment_task_ids.is_empty()
            && self.channel_ids.is_empty()
            && self.project_ids.is_empty()
            && self.not_answering_channel_ids.is_empty()
            && !self.undescribed
    }

    /// Fold another delivery into this one.
    pub fn absorb(&mut self, other: Delivery) {
        for id in other.task_ids {
            push_unique(&mut self.task_ids, id);
        }
        for id in other.list_ids {
            push_unique(&mut self.list_ids, id);
        }
        for id in other.comment_task_ids {
            push_unique(&mut self.comment_task_ids, id);
        }
        for id in other.channel_ids {
            push_unique(&mut self.channel_ids, id);
        }
        for id in other.project_ids {
            push_unique(&mut self.project_ids, id);
        }
        for id in other.not_answering_channel_ids {
            push_unique(&mut self.not_answering_channel_ids, id);
        }
        self.undescribed |= other.undescribed;
    }

    /// Record what one settled entry touched. `result` is what its handler produced — the server
    /// id a create was given — and `store` answers what the entry does not carry itself (the
    /// thread an edited comment is in).
    fn note(&mut self, store: &Store, entry: &Entry, result: Option<&BTreeMap<String, String>>) {
        let field = |name: &str| {
            entry
                .payload
                .get(name)
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        };
        let produced = |name: &str| result.and_then(|result| result.get(name)).cloned();
        let temp = entry.temp_id.clone();
        match entry.kind.as_str() {
            kind::CREATE_TASK
            | kind::UPDATE_TASK
            | kind::COMPLETE_TASK
            | kind::DELETE_TASK
            | kind::ADD_TASK_BLOCKER
            | kind::REMOVE_TASK_BLOCKER
            | kind::SET_TASK_FIELD => {
                for id in [temp, field("taskId"), produced("taskId")]
                    .into_iter()
                    .flatten()
                {
                    push_unique(&mut self.task_ids, id);
                }
            }
            kind::CREATE_LIST
            | kind::UPDATE_LIST
            | kind::DELETE_LIST
            | kind::SET_MANUAL_ORDER
            | kind::INVITE_TO_LIST
            | kind::SET_MEMBER_ROLE
            | kind::REMOVE_MEMBER
            | kind::CANCEL_INVITATION
            | kind::SET_INVITATION_ROLE => {
                // An invitation's temporary id names the invitation, not the list.
                let temp = match entry.kind.as_str() {
                    kind::CREATE_LIST => temp,
                    _ => None,
                };
                for id in [temp, field("listId"), produced("listId")]
                    .into_iter()
                    .flatten()
                {
                    push_unique(&mut self.list_ids, id);
                }
            }
            kind::CREATE_COMMENT | kind::UPDATE_COMMENT | kind::DELETE_COMMENT => {
                // A create names its task. An edit or delete journalled before the payload carried
                // one is found through the cached comment; a deleted one is already gone from the
                // thread on screen, so naming nothing there loses nothing.
                let task_id = field("taskId").or_else(|| {
                    field("commentId")
                        .and_then(|id| store.comment(&id).ok().flatten())
                        .map(|comment| comment.task_id)
                });
                if let Some(task_id) = task_id {
                    let task_id = store.resolve_id(&task_id).unwrap_or(task_id);
                    push_unique(&mut self.comment_task_ids, task_id);
                }
            }
            kind::SET_LIST_GOALS => {
                if let Some(project_id) = produced("projectId") {
                    push_unique(&mut self.project_ids, project_id);
                }
            }
            kind::SET_PROJECT_GOALS => {
                if let Some(project_id) = field("projectId") {
                    push_unique(&mut self.project_ids, project_id);
                }
            }
            kind::SEND_CHAT_MESSAGE => {
                if let Some(channel_id) = field("channelId") {
                    push_unique(&mut self.channel_ids, channel_id);
                }
            }
            // Astrid's reply arrives as a message of its own. That none is coming has no message,
            // so it is said here; a refused question produces nothing.
            kind::REQUEST_ASTRID_RESPONSE => {
                if produced("dispatched").as_deref() != Some("astrid") {
                    if let Some(channel_id) = field("channelId") {
                        push_unique(&mut self.not_answering_channel_ids, channel_id);
                    }
                }
            }
            // Nothing on screen reads these back from the cache: the settings were merged when
            // they were made, and an upload is announced by the comment or message carrying it.
            kind::UPDATE_SETTINGS | kind::UPDATE_SMART_TASKS | kind::UPLOAD_ATTACHMENT => {}
            _ => self.undescribed = true,
        }
    }
}

fn push_unique(ids: &mut Vec<String>, id: String) {
    if !ids.contains(&id) {
        ids.push(id);
    }
}

impl DrainReport {
    pub fn did_anything(&self) -> bool {
        self.completed + self.retried + self.dead_lettered > 0
    }

    /// Fold one entry's outcome into the pass's report.
    ///
    /// The batch is dispatched concurrently, so each entry produces a report of its own rather
    /// than writing into a shared one; this is how they are put back together, in batch order so
    /// that the ids a drain announces do not depend on which request answered first.
    fn absorb(&mut self, other: DrainReport) {
        self.completed += other.completed;
        self.retried += other.retried;
        self.dead_lettered += other.dead_lettered;
        self.pruned += other.pruned;
        self.delivered.absorb(other.delivered);
    }
}

pub struct Runner {
    client: Arc<ApiClient>,
    store: Arc<Store>,
    clock: Arc<dyn Clock>,
    /// One drain at a time. Three callers drain — the delivery loop, the sync pass, a retry — and
    /// each starts by returning entries left running by a crash to pending; unserialised, one
    /// drain did that to an entry another was sending, and it went twice.
    draining: tokio::sync::Mutex<()>,
}

impl Runner {
    pub fn new(client: Arc<ApiClient>, store: Arc<Store>, clock: Arc<dyn Clock>) -> Self {
        Runner {
            client,
            store,
            clock,
            draining: tokio::sync::Mutex::new(()),
        }
    }

    /// Run everything that can run, and keep running while completing one thing unblocks another.
    pub async fn drain(&self) -> Result<DrainReport> {
        let mut report = DrainReport::default();
        // Signing out: the journal is the departing account's, about to be wiped.
        let Some(_pass) = self.store.session().enter() else {
            return Ok(report);
        };
        let _one_at_a_time = self.draining.lock().await;
        for _ in 0..MAX_PASSES {
            let now = self.clock.now();
            // ONE read of the journal per pass. The dead-lettering below is the only thing that
            // changes it between here and the batch, and it says what it changed, so a second
            // full read to see its own writes is a read the pass can do without.
            let mut entries = journal::load(&self.store)?;
            let doomed = self.dead_letter_stranded(&entries, now, &mut report)?;
            for entry in entries
                .iter_mut()
                .filter(|entry| doomed.contains(&entry.id))
            {
                entry.status = super::entry::Status::FailedPermanent;
            }

            let ready = scheduler::runnable(&entries, now, &HashSet::new());
            let batch = scheduler::concurrent_batch(&ready, CONCURRENCY_LIMIT);
            if batch.is_empty() {
                break;
            }

            // All at once. A batch is at most one entry per lane, and an entry whose dependency
            // has not completed is not runnable, so everything in one batch is independent of
            // everything else in it by construction — which is what makes this safe, and what
            // made running them one at a time pay four round-trips of latency for four unrelated
            // writes (task `f7d45608`). `buffered`, not `buffer_unordered`: they run together but
            // are folded in batch order, so the ids a drain announces stay deterministic.
            let outcomes: Vec<Result<DrainReport>> = futures_util::stream::iter(batch)
                .map(|entry| self.run_one(entry, now))
                .buffered(CONCURRENCY_LIMIT)
                .collect()
                .await;
            for outcome in outcomes {
                report.absorb(outcome?);
            }
        }

        report.pruned = journal::prune(&self.store, self.clock.now())?;
        Ok(report)
    }

    /// When the runner should wake itself next, if nothing is runnable now.
    pub fn next_wakeup(&self) -> Result<Option<Timestamp>> {
        let entries = journal::all(&self.store)?;
        Ok(scheduler::next_wakeup(
            &entries,
            self.clock.now(),
            &HashSet::new(),
        ))
    }

    /// Send one entry and record what became of it. Answers its own report, which the pass folds
    /// in — the batch runs concurrently, so there is no shared one to write into.
    async fn run_one(&self, entry: Entry, now: Timestamp) -> Result<DrainReport> {
        let mut report = DrainReport::default();
        // Claim it. Losing the race means another runner has it; there is nothing to do and
        // nothing to report.
        if !journal::mark_running(&self.store, &entry.id, now)? {
            return Ok(report);
        }

        // Whatever temporary ids this entry names may have been resolved since it was written.
        let entry = self.resolve_temp_ids(entry, now)?;

        match handlers::perform(&self.client, &self.store, &entry).await {
            Outcome::Done(result) => {
                journal::mark_completed(&self.store, &entry.id, result.as_ref(), now)?;
                report.completed += 1;
                report.delivered.note(&self.store, &entry, result.as_ref());
            }
            Outcome::Retry(reason) => {
                let attempts = entry.attempts + 1;
                if scheduler::should_dead_letter(attempts) {
                    journal::mark_dead(
                        &self.store,
                        &entry.id,
                        &format!("out of attempts after {attempts}: {reason}"),
                        now,
                    )?;
                    report.dead_lettered += 1;
                    report.delivered.note(&self.store, &entry, None);
                } else {
                    journal::mark_retry(
                        &self.store,
                        &entry.id,
                        attempts,
                        scheduler::next_attempt_at(now, attempts, &entry.id),
                        &reason,
                        now,
                    )?;
                    report.retried += 1;
                }
            }
            Outcome::Offline(reason) => {
                journal::mark_retry(
                    &self.store,
                    &entry.id,
                    entry.attempts,
                    now + scheduler::offline_wait(),
                    &reason,
                    now,
                )?;
                report.retried += 1;
            }
            Outcome::Dead(reason) => {
                journal::mark_dead(&self.store, &entry.id, &reason, now)?;
                report.dead_lettered += 1;
                report.delivered.note(&self.store, &entry, None);
            }
        }
        Ok(report)
    }

    /// Dead-letter everything that can never run, so it stops occupying a lane and stops looking
    /// to the user like a write still on its way.
    ///
    /// Answers which ids it killed, so the pass can apply them to the journal it already holds
    /// rather than reading the whole thing again to see this function's own writes.
    fn dead_letter_stranded(
        &self,
        entries: &[Entry],
        now: Timestamp,
        report: &mut DrainReport,
    ) -> Result<HashSet<String>> {
        let mut doomed = scheduler::stranded(entries);
        doomed.extend(scheduler::temp_stranded(entries));
        for id in &doomed {
            journal::mark_dead(
                &self.store,
                id,
                "a write it depended on failed permanently",
                now,
            )?;
            report.dead_lettered += 1;
            if let Some(entry) = entries.iter().find(|entry| &entry.id == id) {
                report.delivered.note(&self.store, entry, None);
            }
        }
        Ok(doomed)
    }

    /// Rewrite every `temp_` id in the payload that the server has since given a real one.
    ///
    /// Done generically, over the whole payload, rather than field by field: an entry enqueued
    /// against a task that had not been created yet can name it in `taskId`, in a `listIds` array,
    /// or in a `parentTaskId`, and a per-field list is a list that will be missing the next field
    /// somebody adds. The rewrite is persisted, so a later attempt does not have to redo it — and
    /// so an entry whose ids resolved is legible in the journal.
    fn resolve_temp_ids(&self, mut entry: Entry, now: Timestamp) -> Result<Entry> {
        let mut changed = false;
        rewrite_ids(
            &mut entry.payload,
            &mut |id| match self.store.resolve_id(id) {
                Ok(resolved) if resolved != id => {
                    changed = true;
                    Some(resolved)
                }
                _ => None,
            },
        );
        if changed {
            journal::update_payload(&self.store, &entry.id, &entry.payload, now)?;
        }
        Ok(entry)
    }
}

/// Walk a JSON value, offering every `temp_`-prefixed string to `resolve`.
fn rewrite_ids(value: &mut serde_json::Value, resolve: &mut impl FnMut(&str) -> Option<String>) {
    match value {
        serde_json::Value::String(text) => {
            if crate::model::is_temp_id(text) {
                if let Some(resolved) = resolve(text) {
                    *text = resolved;
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                rewrite_ids(item, resolve);
            }
        }
        serde_json::Value::Object(fields) => {
            for (_, field) in fields.iter_mut() {
                rewrite_ids(field, resolve);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::transport::{HttpRequest, HttpResponse, HttpTransport};
    use crate::api::{StubTransport, TransportError};
    use crate::model::date;
    use crate::outbox::entry::kind;
    use crate::platform::{FixedClock, MemorySecureStore};
    use async_trait::async_trait;
    use jiff::SignedDuration;

    fn t0() -> Timestamp {
        date::parse("2026-09-07T12:00:00Z").expect("an instant")
    }

    /// How long a request on [`BarrierTransport`] waits for the others before giving up.
    ///
    /// Long enough that four requests dispatched together always meet; short enough that a drain
    /// which sends them one at a time *fails* this test in under two seconds rather than hanging
    /// the suite, which is the whole reason the barrier has a timeout at all.
    const PATIENCE: std::time::Duration = std::time::Duration::from_millis(400);

    /// A transport that answers nothing until `width` requests are in flight together.
    ///
    /// Dispatched one at a time, each request waits alone, times out, and is reported unreachable.
    /// Dispatched concurrently, the barrier releases all of them at once — so "did these overlap"
    /// becomes an assertion about the report rather than about the wall clock.
    struct BarrierTransport {
        barrier: tokio::sync::Barrier,
        body: serde_json::Value,
    }

    impl BarrierTransport {
        fn new(width: usize, body: serde_json::Value) -> Self {
            BarrierTransport {
                barrier: tokio::sync::Barrier::new(width),
                body,
            }
        }
    }

    #[async_trait]
    impl HttpTransport for BarrierTransport {
        async fn send(
            &self,
            _request: HttpRequest,
        ) -> std::result::Result<HttpResponse, TransportError> {
            match tokio::time::timeout(PATIENCE, self.barrier.wait()).await {
                Ok(_) => Ok(HttpResponse {
                    status: 200,
                    headers: vec![("content-type".into(), "application/json".into())],
                    body: self.body.to_string().into_bytes(),
                }),
                Err(_) => Err(TransportError::Unreachable(
                    "waited alone at the barrier".into(),
                )),
            }
        }
    }

    struct Fixture {
        runner: Runner,
        store: Arc<Store>,
        clock: Arc<FixedClock>,
        transport: Arc<StubTransport>,
    }

    fn fixture(transport: StubTransport) -> Fixture {
        let transport = Arc::new(transport);
        let store = Arc::new(Store::in_memory().expect("opens"));
        let clock = Arc::new(FixedClock::at(t0()));
        Fixture {
            runner: runner_over(transport.clone(), store.clone(), clock.clone()),
            store,
            clock,
            transport,
        }
    }

    /// A runner over any transport, for the tests that need one the stub cannot be.
    fn runner_over(
        transport: Arc<dyn HttpTransport>,
        store: Arc<Store>,
        clock: Arc<FixedClock>,
    ) -> Runner {
        let client = Arc::new(ApiClient::new(
            "https://astrid.cc",
            transport,
            Arc::new(MemorySecureStore::new()),
        ));
        Runner::new(client, store, clock)
    }

    fn enqueue(store: &Store, entry: Entry) -> Entry {
        journal::enqueue(store, &entry).expect("enqueues")
    }

    fn create_task(id: &str, temp_id: &str) -> Entry {
        Entry::new(
            id,
            kind::CREATE_TASK,
            serde_json::json!({ "body": { "title": "Buy milk" } }),
            temp_id,
            t0(),
        )
        .for_temp_id(temp_id)
    }

    #[tokio::test]
    async fn a_drain_sends_what_is_ready_and_marks_it_done() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/tasks",
            200,
            serde_json::json!({ "task": { "id": "cm3real", "title": "Buy milk" } }),
        ));
        enqueue(&fixture.store, create_task("e1", "temp_1"));

        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.completed, 1);
        assert_eq!(fixture.transport.requests().len(), 1);
    }

    /// The whole point of one drain rather than one entry per tick: creating the task unblocks the
    /// edit behind it in the same pass, so it reads as one operation instead of three ticks.
    #[tokio::test]
    async fn completing_a_dependency_unblocks_its_dependent_within_the_same_drain() {
        let fixture = fixture(
            StubTransport::new()
                .push_json(
                    "/api/v1/tasks",
                    200,
                    serde_json::json!({ "task": { "id": "cm3real", "title": "Buy milk" } }),
                )
                .push_json(
                    "/api/v1/tasks/cm3real",
                    200,
                    serde_json::json!({ "task": { "id": "cm3real", "title": "Buy oat milk" } }),
                ),
        );
        enqueue(&fixture.store, create_task("create", "temp_1"));
        enqueue(
            &fixture.store,
            Entry::new(
                "update",
                kind::UPDATE_TASK,
                serde_json::json!({ "taskId": "temp_1", "body": { "title": "Buy oat milk" } }),
                "crid-update",
                t0(),
            )
            .depending_on(["create".to_string()])
            .for_temp_id("temp_1"),
        );

        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.completed, 2);
        // And the edit went to the id the server gave, not to the temporary one.
        let urls: Vec<String> = fixture
            .transport
            .requests()
            .into_iter()
            .map(|request| request.url)
            .collect();
        assert!(urls[1].ends_with("/api/v1/tasks/cm3real"), "{urls:?}");
    }

    /// The temporary id can be anywhere in the payload, so the rewrite walks the whole thing.
    #[tokio::test]
    async fn a_temporary_id_is_resolved_wherever_it_appears_in_the_payload() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/tasks/cm3parent",
            200,
            serde_json::json!({ "task": { "id": "cm3parent" } }),
        ));
        fixture
            .store
            .record_id_mapping("temp_parent", "cm3parent", t0())
            .expect("records");
        enqueue(
            &fixture.store,
            Entry::new(
                "e1",
                kind::UPDATE_TASK,
                serde_json::json!({
                    "taskId": "temp_parent",
                    "body": { "listIds": ["l1", "temp_parent"] }
                }),
                "crid",
                t0(),
            ),
        );

        fixture.runner.drain().await.expect("drains");
        let body: serde_json::Value = serde_json::from_slice(
            fixture.transport.requests()[0]
                .body
                .as_ref()
                .expect("a body"),
        )
        .expect("valid JSON");
        assert_eq!(body["listIds"][1], "cm3parent");
        // And it is written back, so a later attempt does not have to work it out again.
        let stored = journal::entry(&fixture.store, "e1")
            .expect("reads")
            .expect("present");
        assert_eq!(stored.payload["taskId"], "cm3parent");
    }

    /// Being offline is not a failure of the write. It waits for the network without using up
    /// its attempts: counted as failures, eight of them — about four minutes offline — refused
    /// every queued write for good. (The Apple apps' Outbox treated offline as "blocked" and
    /// never counted it.)
    #[tokio::test]
    async fn being_offline_waits_without_using_up_attempts() {
        let fixture =
            fixture(StubTransport::new().fallback(Err(TransportError::Unreachable("dns".into()))));
        enqueue(&fixture.store, create_task("e1", "temp_1"));

        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.retried, 1);

        let entry = journal::entry(&fixture.store, "e1")
            .expect("reads")
            .expect("present");
        assert_eq!(entry.attempts, 0, "offline is not an attempt");
        assert_eq!(entry.next_attempt_at, t0() + scheduler::offline_wait());
        assert_eq!(
            fixture.runner.next_wakeup().expect("reads"),
            Some(entry.next_attempt_at)
        );
    }

    /// A day on a plane: every try fails to reach the server, and the write is still there,
    /// still pending, when the network comes back.
    #[tokio::test]
    async fn a_long_outage_never_dead_letters_a_write() {
        let fixture =
            fixture(StubTransport::new().fallback(Err(TransportError::Unreachable("dns".into()))));
        enqueue(&fixture.store, create_task("e1", "temp_1"));
        for _ in 0..50 {
            fixture.runner.drain().await.expect("drains");
            fixture.clock.advance(SignedDuration::from_mins(30));
        }
        let entry = journal::entry(&fixture.store, "e1")
            .expect("reads")
            .expect("present");
        assert_eq!(entry.status, crate::outbox::Status::Pending);
    }

    /// A backoff that is not yet up means the drain does nothing at all, rather than hammering.
    #[tokio::test]
    async fn an_entry_in_backoff_is_left_alone_until_its_time() {
        let fixture =
            fixture(StubTransport::new().fallback(Err(TransportError::Unreachable("dns".into()))));
        enqueue(&fixture.store, create_task("e1", "temp_1"));

        fixture.runner.drain().await.expect("drains");
        let sent_after_first = fixture.transport.requests().len();
        fixture.runner.drain().await.expect("drains");
        assert_eq!(
            fixture.transport.requests().len(),
            sent_after_first,
            "a second drain inside the backoff must send nothing"
        );

        fixture.clock.advance(SignedDuration::from_secs(60));
        fixture.runner.drain().await.expect("drains");
        assert!(fixture.transport.requests().len() > sent_after_first);
    }

    #[tokio::test]
    async fn a_write_the_server_refuses_is_dead_lettered_with_its_reason() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/tasks",
            403,
            serde_json::json!({ "error": "not yours" }),
        ));
        enqueue(&fixture.store, create_task("e1", "temp_1"));

        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.dead_lettered, 1);
        let entry = journal::entry(&fixture.store, "e1")
            .expect("reads")
            .expect("present");
        assert_eq!(entry.status, super::super::entry::Status::FailedPermanent);
        assert!(entry.last_error.expect("a reason").contains("403"));
    }

    /// An edit to a task whose create was refused would otherwise sit pending forever, looking
    /// like a write still on its way.
    #[tokio::test]
    async fn edits_to_a_task_whose_create_was_refused_are_dead_lettered_too() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/tasks",
            403,
            serde_json::json!({ "error": "not yours" }),
        ));
        enqueue(&fixture.store, create_task("create", "temp_1"));
        enqueue(
            &fixture.store,
            Entry::new(
                "update",
                kind::UPDATE_TASK,
                serde_json::json!({ "taskId": "temp_1", "body": { "title": "x" } }),
                "crid-update",
                t0(),
            )
            .for_temp_id("temp_1"),
        );

        fixture.runner.drain().await.expect("drains");
        let update = journal::entry(&fixture.store, "update")
            .expect("reads")
            .expect("present");
        assert_eq!(update.status, super::super::entry::Status::FailedPermanent);
    }

    /// Eight failures the server answered and it stops. A queue that retries a failing server
    /// forever is a queue that never drains. (An unreachable network is not one of them.)
    #[tokio::test]
    async fn an_entry_gives_up_after_its_attempts_are_gone() {
        let fixture = fixture(StubTransport::new().fallback(Ok(crate::api::HttpResponse {
            status: 503,
            headers: vec![("content-type".into(), "application/json".into())],
            body: b"{\"error\":\"unavailable\"}".to_vec(),
        })));
        enqueue(&fixture.store, create_task("e1", "temp_1"));

        for _ in 0..scheduler::MAX_ATTEMPTS {
            fixture.runner.drain().await.expect("drains");
            fixture.clock.advance(SignedDuration::from_secs(600));
        }

        let entry = journal::entry(&fixture.store, "e1")
            .expect("reads")
            .expect("present");
        assert_eq!(entry.status, super::super::entry::Status::FailedPermanent);
        assert!(entry
            .last_error
            .expect("a reason")
            .contains("out of attempts"));
    }

    /// Two writes to one task never go together — that race is how a rename comes back.
    #[tokio::test]
    async fn two_writes_to_one_task_are_sent_one_after_the_other() {
        let fixture = fixture(
            StubTransport::new()
                .push_json(
                    "/api/v1/tasks/t1",
                    200,
                    serde_json::json!({ "task": { "id": "t1", "title": "first" } }),
                )
                .push_json(
                    "/api/v1/tasks/t1",
                    200,
                    serde_json::json!({ "task": { "id": "t1", "title": "second" } }),
                ),
        );
        for (id, title) in [("a", "first"), ("b", "second")] {
            enqueue(
                &fixture.store,
                Entry::new(
                    id,
                    kind::UPDATE_TASK,
                    serde_json::json!({ "taskId": "t1", "body": { "title": title } }),
                    format!("crid-{id}"),
                    t0(),
                ),
            );
        }

        fixture.runner.drain().await.expect("drains");
        let bodies: Vec<String> = fixture
            .transport
            .requests()
            .into_iter()
            .map(|request| String::from_utf8_lossy(&request.body.unwrap_or_default()).into_owned())
            .collect();
        assert_eq!(bodies.len(), 2);
        assert!(bodies[0].contains("first"), "{bodies:?}");
        assert!(bodies[1].contains("second"), "{bodies:?}");
    }

    #[tokio::test]
    async fn a_drain_with_nothing_to_do_does_nothing() {
        let fixture = fixture(StubTransport::new());
        let report = fixture.runner.drain().await.expect("drains");
        assert!(!report.did_anything());
        assert!(fixture.transport.requests().is_empty());
    }

    /// The recovery path end to end: an entry left claimed by a process that died runs on the next
    /// drain rather than wedging its lane forever.
    #[tokio::test]
    async fn an_entry_left_in_flight_by_a_crash_runs_again() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/tasks",
            200,
            serde_json::json!({ "task": { "id": "cm3real" } }),
        ));
        enqueue(&fixture.store, create_task("e1", "temp_1"));
        journal::mark_running(&fixture.store, "e1", t0()).expect("claims");

        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.completed, 1);
    }

    /// The network coming back sends what was waiting for it at once, rather than at the end of
    /// its wait.
    #[tokio::test]
    async fn the_network_coming_back_wakes_what_waited_for_it() {
        let fixture =
            fixture(StubTransport::new().fallback(Err(TransportError::Unreachable("dns".into()))));
        enqueue(&fixture.store, create_task("e1", "temp_1"));
        fixture.runner.drain().await.expect("drains");
        assert!(
            journal::entry(&fixture.store, "e1")
                .expect("reads")
                .expect("present")
                .next_attempt_at
                > t0()
        );

        assert_eq!(
            journal::wake_offline(&fixture.store, t0()).expect("wakes"),
            1
        );
        let entry = journal::entry(&fixture.store, "e1")
            .expect("reads")
            .expect("present");
        assert_eq!(entry.next_attempt_at, t0());
    }

    /// A 401 means the session is gone — expired, or nobody signed in yet — not that the write is
    /// wrong. It waits, costing no attempt, for a session; dead-lettered, every write queued while
    /// signed out, or across an expiry, was lost.
    #[tokio::test]
    async fn a_write_refused_for_want_of_a_session_waits_for_one() {
        let fixture = fixture(StubTransport::new().fallback(Ok(crate::api::HttpResponse {
            status: 401,
            headers: vec![("content-type".into(), "application/json".into())],
            body: b"{\"error\":\"unauthorized\"}".to_vec(),
        })));
        enqueue(&fixture.store, create_task("e1", "temp_1"));
        for _ in 0..20 {
            fixture.runner.drain().await.expect("drains");
            fixture.clock.advance(SignedDuration::from_mins(10));
        }
        let entry = journal::entry(&fixture.store, "e1")
            .expect("reads")
            .expect("present");
        assert_eq!(entry.status, crate::outbox::Status::Pending);
        assert_eq!(entry.attempts, 0);
    }

    /// Task `f7d45608`: `CONCURRENCY_LIMIT` is four and the batch was dispatched with a plain
    /// `for` loop, so four writes to four unrelated tasks cost four round-trips of latency
    /// instead of one. The barrier only releases when all four are in flight together.
    #[tokio::test]
    async fn f7d45608_a_batch_of_independent_entries_goes_out_together() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let runner = runner_over(
            Arc::new(BarrierTransport::new(
                CONCURRENCY_LIMIT,
                serde_json::json!({ "task": { "id": "t1" } }),
            )),
            store.clone(),
            Arc::new(FixedClock::at(t0())),
        );
        for index in 0..CONCURRENCY_LIMIT {
            enqueue(
                &store,
                Entry::new(
                    format!("e{index}"),
                    kind::UPDATE_TASK,
                    serde_json::json!({ "taskId": format!("t{index}"), "body": { "title": "x" } }),
                    format!("crid-{index}"),
                    t0(),
                ),
            );
        }

        let report = runner.drain().await.expect("drains");
        assert_eq!(
            report.completed, CONCURRENCY_LIMIT,
            "the batch has to overlap for any of these to answer: {report:?}"
        );
    }

    /// Task `f7d45608`: concurrency must not reach inside a lane or past a dependency. An entry
    /// whose dependency has not completed is not runnable, so it cannot share a batch with it —
    /// which is the property that makes dispatching a whole batch at once safe, and it holds
    /// while unrelated entries go out alongside.
    #[tokio::test]
    async fn f7d45608_a_dependent_entry_still_waits_while_unrelated_writes_go_out_beside_it() {
        let fixture = fixture(
            StubTransport::new()
                .push_json(
                    "/api/v1/tasks",
                    200,
                    serde_json::json!({ "task": { "id": "cm3real" } }),
                )
                .fallback(Ok(crate::api::HttpResponse {
                    status: 200,
                    headers: vec![("content-type".into(), "application/json".into())],
                    body: br#"{"task":{"id":"other"}}"#.to_vec(),
                })),
        );
        enqueue(&fixture.store, create_task("create", "temp_1"));
        enqueue(
            &fixture.store,
            Entry::new(
                "update",
                kind::UPDATE_TASK,
                serde_json::json!({ "taskId": "temp_1", "body": { "title": "after" } }),
                "crid-update",
                t0(),
            )
            .depending_on(["create".to_string()])
            .for_temp_id("temp_1"),
        );
        for index in 0..2 {
            enqueue(
                &fixture.store,
                Entry::new(
                    format!("unrelated{index}"),
                    kind::UPDATE_TASK,
                    serde_json::json!({ "taskId": format!("u{index}"), "body": { "title": "x" } }),
                    format!("crid-u{index}"),
                    t0(),
                ),
            );
        }

        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.completed, 4, "{report:?}");
        let urls: Vec<String> = fixture
            .transport
            .requests()
            .into_iter()
            .map(|request| request.url)
            .collect();
        let created = urls
            .iter()
            .position(|url| url.ends_with("/api/v1/tasks"))
            .expect("the create went");
        let edited = urls
            .iter()
            .position(|url| url.ends_with("/api/v1/tasks/cm3real"))
            .expect("the edit went, to the real id");
        assert!(created < edited, "the edit overtook its create: {urls:?}");
    }

    /// Task `f7d45608`: a pass read the whole journal twice — `journal::load`, then
    /// `journal::all` to see `load`'s own recovery and the dead-lettering — and a drain repeats
    /// its pass until nothing is runnable, so the second read was paid for again every time.
    ///
    /// Five write transactions for one entry: the journal read in each of the two passes (the
    /// one that sends it, and the one that finds nothing left), the claim, the completion, and
    /// the prune. It was eight.
    #[tokio::test]
    async fn f7d45608_a_drain_pass_reads_the_journal_once() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/tasks",
            200,
            serde_json::json!({ "task": { "id": "cm3real" } }),
        ));
        enqueue(&fixture.store, create_task("e1", "temp_1"));

        crate::store::opened::reset();
        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.completed, 1);
        assert_eq!(
            crate::store::opened::transactions(),
            5,
            "a drain of one entry must not read the journal twice a pass"
        );
    }

    /// AITD-454: each kind names what it touched, so the shell re-reads those rows alone.
    #[tokio::test]
    async fn aitd_454_a_drain_names_what_each_settled_entry_touched() {
        let fixture = fixture(
            StubTransport::new()
                .push_json(
                    "/api/v1/lists/l1",
                    200,
                    serde_json::json!({ "list": { "id": "l1", "name": "Home" } }),
                )
                .push_json(
                    "/api/v1/tasks/t1/comments",
                    200,
                    serde_json::json!({ "comment": { "id": "c-real", "taskId": "t1", "content": "hi" } }),
                )
                .push_json(
                    "/api/v1/chat/channels/ch1/messages",
                    200,
                    serde_json::json!({ "message": { "id": "m-real", "channelId": "ch1", "content": "hi" } }),
                )
                .push_json("/api/v1/users/me/settings", 200, serde_json::json!({})),
        );
        enqueue(
            &fixture.store,
            Entry::new(
                "list",
                kind::UPDATE_LIST,
                serde_json::json!({ "listId": "l1", "body": { "name": "Home" } }),
                "crid-list",
                t0(),
            ),
        );
        enqueue(
            &fixture.store,
            Entry::new(
                "comment",
                kind::CREATE_COMMENT,
                serde_json::json!({ "taskId": "t1", "body": { "content": "hi" } }),
                "temp_c",
                t0(),
            )
            .for_temp_id("temp_c"),
        );
        enqueue(
            &fixture.store,
            Entry::new(
                "chat",
                kind::SEND_CHAT_MESSAGE,
                serde_json::json!({ "channelId": "ch1", "body": { "content": "hi" } }),
                "temp_m",
                t0(),
            )
            .for_temp_id("temp_m"),
        );
        enqueue(
            &fixture.store,
            Entry::new(
                "settings",
                kind::UPDATE_SETTINGS,
                serde_json::json!({ "body": { "reminders": true } }),
                "crid-settings",
                t0(),
            ),
        );

        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.completed, 4, "{report:?}");
        assert_eq!(
            report.delivered,
            Delivery {
                list_ids: vec!["l1".into()],
                comment_task_ids: vec!["t1".into()],
                channel_ids: vec!["ch1".into()],
                ..Default::default()
            },
            "no task named, nothing undescribed"
        );
    }

    /// AITD-454: a write refused for good is settled too — its optimistic row has to be drawn
    /// again — and an entry from a newer build cannot say what it touched, so it asks for
    /// everything rather than nothing.
    #[tokio::test]
    async fn aitd_454_refused_and_unknown_entries_are_still_announced() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/tasks",
            400,
            serde_json::json!({ "error": "no" }),
        ));
        enqueue(&fixture.store, create_task("e1", "temp_1"));
        enqueue(
            &fixture.store,
            Entry::new(
                "future",
                "somethingNewer",
                serde_json::json!({}),
                "crid-future",
                t0(),
            ),
        );

        let report = fixture.runner.drain().await.expect("drains");
        assert_eq!(report.dead_lettered, 2, "{report:?}");
        assert_eq!(report.delivered.task_ids, vec!["temp_1".to_string()]);
        assert!(report.delivered.undescribed);
    }
}
