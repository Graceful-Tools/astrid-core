//! Live updates: the server-sent-events stream, and what arrives on it.
//!
//! Ported from `astrid-ios/Astrid App/Core/RealTime/SSEClient.swift` and `SSEReconnectPolicy.swift`.
//!
//! The stream is an optimisation, never a source of truth. Everything it delivers also arrives on
//! the next sync pass, which is what lets it be dropped, reconnected, or missing entirely on a
//! network that blocks long-lived connections without the app being wrong — only slower. Anything
//! that depended on the stream having been connected would be broken on exactly the networks where
//! it matters most.
//!
//! Two things here are pure, and both were bugs before they were rules: [`reconnect`] decides when
//! to try again, and [`parse`] turns a wire frame into an [`Event`]. Neither needs a socket to test.

mod catch_up;
pub mod parse;
mod presence;
pub mod reconnect;
pub mod resolve;
pub mod stream;

pub use parse::{Event, EventKind, Frame, Typing};
pub use presence::Activity;
pub use reconnect::ReconnectPolicy;
pub use stream::{run, Stopped};

use std::sync::Arc;

use crate::model::{ChatMessage, Comment, Task, TaskList};
use crate::store::Store;

/// Where the stream lives. `/api/v1/sse`, matching `Constants.API.sseEndpoint` on Apple.
pub const SSE_PATH: &str = "/api/v1/sse";

/// Fold an event into the cache.
///
/// Returns what changed, so the shell can refresh exactly that rather than redrawing everything —
/// a stream that arrives every few seconds and triggers a full reload is worse than no stream.
///
/// A delivery that cannot be applied is dropped rather than escalated: the next sync pass carries
/// the same change, so the cost of ignoring a malformed frame is a few seconds of staleness, and
/// the cost of failing loudly on one is a reconnect loop.
pub fn apply(store: &Store, event: &Event) -> Option<Change> {
    match &event.kind {
        EventKind::TaskCreated(task) | EventKind::TaskUpdated(task) => {
            // Deleted here and the delete is on its way: a late event must not bring it back.
            let deleting = crate::outbox::journal::ids_named(
                store,
                Some(&[crate::outbox::kind::DELETE_TASK]),
                "taskId",
                true,
            )
            .ok()?;
            if deleting.contains(&task.id) {
                return None;
            }
            let cached = store.task(&task.id).ok()?;
            // Where the task was before this event moves it. A row that leaves a list makes that
            // list stale too, and the cache is the only thing that remembers which one it was.
            let was_in = cached
                .as_ref()
                .map(Task::effective_list_ids)
                .unwrap_or_default();
            let stored = match &cached {
                // Older than what is here — the echo of an edit a newer one has overtaken. Keep
                // the newer; its own event, or the next pass, brings the server's word on it.
                Some(cached) if is_older(task.updated_at, cached.updated_at) => return None,
                // Both may have moved: the same field-by-field rule the sync pass applies.
                Some(cached) => crate::sync::conflict::resolve(cached, task),
                None => task.clone(),
            };
            store.upsert_task(&stored).ok()?;
            Some(Change::task(
                &stored.id,
                also(stored.effective_list_ids(), was_in),
            ))
        }
        EventKind::TaskDeleted(id) => {
            // Read where it was before it goes: a delete event carries an id and nothing else, so
            // without this every delete is "could not say" and nothing is ever skipped for one.
            let was_in = store
                .task(id)
                .ok()
                .flatten()
                .map(|task| task.effective_list_ids())
                .unwrap_or_default();
            store.delete_task(id).ok()?;
            Some(Change::task(id, was_in))
        }
        EventKind::ListCreated(list) | EventKind::ListUpdated(list) => {
            // Deleted here, or changed here and not yet sent — its settings, who is on it: the
            // event does not know about that, and applying it would bring the list back or undo
            // the change on screen until it lands. The sync after delivery settles it.
            let touched_here =
                crate::outbox::journal::ids_named(store, None, "listId", false).ok()?;
            let deleting = crate::outbox::journal::ids_named(
                store,
                Some(&[crate::outbox::kind::DELETE_LIST]),
                "listId",
                true,
            )
            .ok()?;
            if touched_here.contains(&list.id) || deleting.contains(&list.id) {
                return None;
            }
            if let Some(cached) = store.list(&list.id).ok()? {
                if is_older(list.updated_at, cached.updated_at) {
                    return None;
                }
            }
            store.upsert_list(list).ok()?;
            Some(Change::List(list.id.clone()))
        }
        EventKind::ListDeleted(id) => {
            store.delete_list(id).ok()?;
            Some(Change::List(id.clone()))
        }
        // Said as `Synced`: every shell already re-reads what is on screen on it, a project's
        // people included, and it names the lists whose rosters moved.
        EventKind::ProjectPeople {
            project_id,
            list_ids,
            projects,
            whole,
            people,
        } => {
            crate::services::board::keep_projects(store, projects, *whole).ok()?;
            if let Some(project) = projects.iter().find(|project| project.id == *project_id) {
                crate::services::project_members::keep_people(store, project, people.as_ref())
                    .ok()?;
            }
            Some(Change::Synced {
                task_ids: Vec::new(),
                list_ids: list_ids.clone(),
            })
        }
        EventKind::ListPeople { list_id, answer } => {
            crate::services::list::keep_roster(store, list_id, answer).ok()?;
            Some(Change::List(list_id.clone()))
        }
        EventKind::CommentAdded(comment) => {
            store.upsert_comments(std::slice::from_ref(comment)).ok()?;
            Some(Change::Comments(comment.task_id.clone()))
        }
        // An edit says what the comment says now, not who wrote it or what it carries — those
        // stay as this device has them (Apple AITD-331).
        EventKind::CommentUpdated(edit) => {
            let merged = match store.comment(&edit.id).ok().flatten() {
                Some(mut cached) => {
                    cached.content = edit.content.clone();
                    cached.r#type = edit.r#type;
                    if edit.updated_at.is_some() {
                        cached.updated_at = edit.updated_at;
                    }
                    cached
                }
                None => edit.clone(),
            };
            store.upsert_comments(std::slice::from_ref(&merged)).ok()?;
            Some(Change::Comments(merged.task_id.clone()))
        }
        EventKind::CommentDeleted { id, task_id } => {
            store.delete_comment(id).ok()?;
            Some(Change::Comments(task_id.clone()))
        }
        EventKind::ChatMessageCreated(message) | EventKind::ChatMessageUpdated(message) => {
            store.upsert_messages(std::slice::from_ref(message)).ok()?;
            Some(Change::Chat(message.channel_id.clone()))
        }
        EventKind::ChatMessageDeleted { id, channel_id } => {
            store.delete_message(id).ok()?;
            Some(Change::Chat(channel_id.clone()))
        }
        EventKind::AgentTyping(typing) => Some(Change::AgentTyping(typing.clone())),
        EventKind::ChatComputer(channel_id) => Some(Change::ChatComputer(channel_id.clone())),
        EventKind::SettingsUpdated => Some(Change::Settings),
        EventKind::ExternalSyncRefresh => Some(Change::NeedsSync),
        // A heartbeat means the connection is alive, which is worth nothing to a reader.
        // Resolved by the stream (it has the client) into the event they stand for; nothing
        // to apply as they are.
        EventKind::TaskTouched(_)
        | EventKind::ListTouched(_)
        | EventKind::ProjectPeopleTouched { .. }
        | EventKind::ListPeopleTouched(_)
        | EventKind::CommentsTouched(_) => None,
        // Fetched by whoever waits on `RealtimeSink::inbox_touched`, which announces it if it moved.
        EventKind::NotificationsTouched => None,
        EventKind::Connected | EventKind::Ping => None,
        // An event from a newer server. Not an error: the next sync pass will carry whatever it
        // was about.
        EventKind::Unknown(_) => None,
    }
}

/// Whether `incoming` is strictly older than `cached`. Equal is not older: the server's copy of the
/// same moment is the one to keep.
fn is_older(incoming: Option<jiff::Timestamp>, cached: Option<jiff::Timestamp>) -> bool {
    matches!((incoming, cached), (Some(incoming), Some(cached)) if incoming < cached)
}

/// `now`, then whatever in `before` is not already in it — the lists a task is in and the ones it
/// has just left, in that order, without repeating one that is both.
fn also(mut now: Vec<String>, before: Vec<String>) -> Vec<String> {
    for id in before {
        if !now.contains(&id) {
            now.push(id);
        }
    }
    now
}

/// What an applied event changed, for the shell to refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A task changed, and where it is — so a client drawing some other list can skip the read
    /// entirely (task 05c95986).
    ///
    /// `list_ids` is the lists the task is in *and* any it has just left, because a move makes
    /// both stale. Empty means **"could not say"**, which every shell reads as "refresh anyway",
    /// never as "no list is affected" — the same rule an empty [`Change::Synced`] carries.
    Task {
        id: String,
        list_ids: Vec<String>,
    },
    List(String),
    Comments(String),
    Chat(String),
    AgentTyping(Typing),
    /// What this person's own computer is doing with their messages in a channel moved
    /// (ADEV-1286). Ask `chatComputer`.
    ChatComputer(String),
    Settings,
    /// A project's goals and guardrails moved in the cache (ADEV-187). Ask `getProjectGoals`.
    ProjectGoals(String),
    /// A task's goal links, estimate or experiment results moved in the cache (ADEV-285). Ask
    /// `getTaskGoalLinks`, `getTaskEstimate` or `getTaskExperiment`.
    TaskGoalSignals(String),
    /// A reminder has come due while the app was running.
    ///
    /// Carries nothing: the shell asks `remindersDue` for the list, so there is one answer to
    /// "which reminders are outstanding" rather than one here and a different one there.
    RemindersDue,
    /// Something the stream cannot describe changed — ask for a sync pass.
    NeedsSync,
    /// A pass nobody asked for — the sixty-second timer, or the external mirroring — brought
    /// something into the cache.
    ///
    /// This is what makes the timer a floor for the *screen* and not only for the cache: without
    /// it, a change that arrived while the stream was down sat in SQLite until the next click.
    /// Carries what moved so the open task is reloaded only when it is one of them; empty lists
    /// mean the pass could not say, and the shell refreshes what is on screen regardless.
    Synced {
        task_ids: Vec<String>,
        list_ids: Vec<String>,
    },
    /// The Outbox settled some writes — delivered, or refused for good — and these are what they
    /// touched (AITD-454).
    ///
    /// Separate from [`Change::Synced`] because a delivery knows exactly what it wrote and a shell
    /// should re-read that and nothing else: announced as an empty `Synced`, every write made the
    /// Apple shell read every task, every open comment thread and every open chat channel. The
    /// journal's counts ride along, so a "not synced yet" badge needs no second question.
    Delivered {
        touched: crate::outbox::Delivery,
        outbox: crate::outbox::Stats,
    },
    /// The inbox moved — a sync pass or the live event had it fetched, and it differs from what was
    /// cached. Read it back with `notifications`: no network.
    Notifications,
    /// The live stream connected (`true`) or dropped (`false`). Said once per edge. What a chat
    /// panel polls on: the stream delivers messages, and polling on top of it is duplication.
    ///
    /// `paused` means it is down because nobody is using the app (ADEV-1673), not because it
    /// failed: poll nothing. It connects by itself when [`Activity::Active`] is reported.
    Stream {
        live: bool,
        paused: bool,
    },
    /// The stream is connected again and has asked for what it missed (ADEV-1673). Said once per
    /// reconnection. `read_everything` means it was away for longer than the server keeps changes,
    /// so some are gone for good: sync, and read again whatever thread or chat is open.
    StreamResumed {
        read_everything: bool,
    },
    /// The server refused this session on a pass nobody asked for, or on the live stream
    /// (ADEV-1336). Not proof that it is over — one endpoint can refuse — so a shell asks the
    /// server about the session, and only its answer signs anybody out. At most once a
    /// [`SESSION_REFUSED_INTERVAL`]. A `sync` the shell asked for says it in its own `failure`.
    SessionRefused,
}

/// How long [`RealtimeSink::session_refused`] stays quiet after saying so. The stream tries a
/// refused session again every two seconds, and each announcement costs the shell a request.
pub const SESSION_REFUSED_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60);

impl Change {
    /// A [`Change::Task`] naming the lists it touches. Pass an empty iterator for "could not say".
    pub fn task<I, S>(id: impl Into<String>, list_ids: I) -> Change
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Change::Task {
            id: id.into(),
            list_ids: list_ids.into_iter().map(Into::into).collect(),
        }
    }

    /// The change as a shell reads it: `{"change":"task","id":…}` and so on — the vocabulary the
    /// Windows FFI has always sent, now answered here so every shell hears the same words.
    pub fn to_json(&self) -> String {
        let value = match self {
            Change::Task { id, list_ids } => serde_json::json!({
                "change": "task", "id": id, "listIds": list_ids
            }),
            Change::List(id) => serde_json::json!({ "change": "list", "id": id }),
            Change::Comments(id) => serde_json::json!({ "change": "comments", "taskId": id }),
            Change::Chat(id) => serde_json::json!({ "change": "chat", "channelId": id }),
            Change::AgentTyping(typing) => serde_json::json!({
                "change": "agentTyping", "channelId": typing.channel_id, "taskId": typing.task_id,
                "agentName": typing.agent_name, "active": typing.active
            }),
            Change::ChatComputer(id) => {
                serde_json::json!({ "change": "chatComputer", "channelId": id })
            }
            Change::Settings => serde_json::json!({ "change": "settings" }),
            Change::ProjectGoals(id) => serde_json::json!({ "change": "projectGoals", "id": id }),
            Change::TaskGoalSignals(id) => {
                serde_json::json!({ "change": "taskGoalSignals", "id": id })
            }
            Change::RemindersDue => serde_json::json!({ "change": "remindersDue" }),
            Change::NeedsSync => serde_json::json!({ "change": "needsSync" }),
            Change::Synced { task_ids, list_ids } => serde_json::json!({
                "change": "synced", "taskIds": task_ids, "listIds": list_ids
            }),
            Change::Delivered { touched, outbox } => serde_json::json!({
                "change": "delivered",
                "taskIds": touched.task_ids,
                "listIds": touched.list_ids,
                "commentTaskIds": touched.comment_task_ids,
                "channelIds": touched.channel_ids,
                "undescribed": touched.undescribed,
                "pending": outbox.pending,
                "running": outbox.running,
                "failed": outbox.failed,
            }),
            Change::Notifications => serde_json::json!({ "change": "notifications" }),
            Change::Stream { live, paused } => {
                serde_json::json!({ "change": "stream", "live": live, "paused": paused })
            }
            Change::StreamResumed { read_everything } => serde_json::json!({
                "change": "streamResumed", "readEverything": read_everything
            }),
            Change::SessionRefused => serde_json::json!({ "change": "sessionRefused" }),
        };
        value.to_string()
    }
}

/// Something told when the cache moves. The shell registers one and refreshes what it names.
pub type ChangeListener = Arc<dyn Fn(&Change) + Send + Sync>;

/// Everything a listener needs to hold, so the shell subscribes once rather than per screen.
pub struct RealtimeSink {
    store: Arc<Store>,
    listeners: std::sync::Mutex<Vec<ChangeListener>>,
    live: std::sync::atomic::AtomicBool,
    /// Closed because nobody is using the app — see [`RealtimeSink::is_paused`].
    paused: std::sync::atomic::AtomicBool,
    presence: presence::Watch,
    /// Rung when the app is shown or touched again. Never remembered: a stream that is not waiting
    /// has nothing to hurry, and a ring kept for later would drop the connection just made.
    back: tokio::sync::Notify,
    catch_up: std::sync::Mutex<catch_up::CatchUp>,
    /// How many times the stream has connected — see [`RealtimeSink::connections`].
    connections: std::sync::atomic::AtomicU64,
    wake: tokio::sync::Notify,
    /// Rung by `notifications_updated`. A burst of them is one ring, and one is kept while the
    /// inbox is being fetched.
    inbox: tokio::sync::Notify,
    /// When [`Change::SessionRefused`] last went out.
    refused_at: std::sync::Mutex<Option<tokio::time::Instant>>,
}

impl RealtimeSink {
    pub fn new(store: Arc<Store>) -> Self {
        RealtimeSink {
            store,
            listeners: std::sync::Mutex::new(Vec::new()),
            live: std::sync::atomic::AtomicBool::new(false),
            paused: std::sync::atomic::AtomicBool::new(false),
            presence: presence::Watch::default(),
            back: tokio::sync::Notify::new(),
            catch_up: std::sync::Mutex::new(catch_up::CatchUp::default()),
            connections: std::sync::atomic::AtomicU64::new(0),
            wake: tokio::sync::Notify::new(),
            inbox: tokio::sync::Notify::new(),
            refused_at: std::sync::Mutex::new(None),
        }
    }

    /// The server refused the session where no command is waiting for the answer (ADEV-1336).
    pub(crate) fn session_refused(&self) {
        {
            let mut last = self.refused_at.lock().expect("refused lock");
            if last.is_some_and(|at| at.elapsed() < SESSION_REFUSED_INTERVAL) {
                return;
            }
            *last = Some(tokio::time::Instant::now());
        }
        self.publish(Change::SessionRefused);
    }

    /// Drop the stream and connect again now, from a clean failure count — the machine woke, or
    /// the network came back, and neither the open connection nor the backoff describes the world
    /// any more. Remembered if nothing is listening yet, so a call made while the loop is between
    /// steps is not lost.
    pub fn reconnect_now(&self) {
        self.wake.notify_one();
    }

    pub(crate) async fn woken(&self) {
        self.wake.notified().await;
    }

    /// Returns when the server says the inbox moved (ADEV-1698).
    pub(crate) async fn inbox_touched(&self) {
        self.inbox.notified().await;
    }

    /// The session a frame is read under — see [`crate::store::session`].
    pub(crate) fn session_epoch(&self) -> u64 {
        self.store.session().epoch()
    }

    /// Whether the live stream is connected right now.
    pub fn is_live(&self) -> bool {
        self.live.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// How many times the stream has connected since the app started.
    ///
    /// The background sync pass stretches to ten minutes while the stream is healthy (task
    /// 5751fcb8, [`crate::sync::policy::tick_fetches`]), and [`RealtimeSink::is_live`] alone is not
    /// safe to decide that on: a stream that dropped and reconnected *between* two ticks reads
    /// `true` at both of them and delivered nothing in between. A number that moved is the only
    /// evidence of the gap, so a pass runs after every reconnect however healthy the connection
    /// looks by the time anybody asks.
    pub fn connections(&self) -> u64 {
        self.connections.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Whether the stream is down on purpose, because nobody is using the app (ADEV-1673).
    pub fn is_paused(&self) -> bool {
        self.paused.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Record the stream connecting or dropping, announcing only a change.
    pub(crate) fn set_live(&self, live: bool) {
        self.set_stream(live, false);
    }

    /// Record the stream closing because nobody is using the app.
    pub(crate) fn set_paused(&self) {
        self.set_stream(false, true);
    }

    fn set_stream(&self, live: bool, paused: bool) {
        use std::sync::atomic::Ordering::SeqCst;
        // Before `live`, so a reader that sees the stream down also sees why.
        let was_paused = self.paused.swap(paused, SeqCst);
        let was_live = self.live.swap(live, SeqCst);
        if live && !was_live {
            self.connections.fetch_add(1, SeqCst);
        }
        if (was_live, was_paused) != (live, paused) {
            self.publish(Change::Stream { live, paused });
        }
    }

    /// The shell says whether anybody is using the app (ADEV-1673). The stream closes after
    /// [`astrid_rules::live_updates`]'s waits and connects again at once on the way back. A shell
    /// that never calls this keeps its connection.
    pub fn report_activity(&self, activity: Activity) {
        if self.presence.report(activity) {
            self.back.notify_waiters();
        }
    }

    /// Whether anybody has used the app recently enough to hold the connection.
    pub(crate) fn wants_stream(&self) -> bool {
        self.presence.wants_stream()
    }

    /// Returns once nobody has used the app for long enough that the stream should close.
    pub(crate) async fn unused(&self) {
        self.presence.unused().await;
    }

    /// Returns when the app is shown or touched again. Counts from when it is called.
    pub(crate) fn back_in_use(&self) -> tokio::sync::futures::Notified<'_> {
        self.back.notified()
    }

    /// The stream is about to connect: what moment to ask the server from, if any.
    pub(crate) fn missed_since(&self) -> Option<i64> {
        let epoch = self.session_epoch();
        self.catch_up
            .lock()
            .expect("catch-up lock")
            .connecting(epoch)
    }

    /// Whether a frame is worth acting on: not one the server is repeating. Announces
    /// [`Change::StreamResumed`] when this frame is what says how long the stream was away.
    pub(crate) fn is_news(&self, frame: &str) -> bool {
        let Some(stamp) = parse::stamp(frame) else {
            return true;
        };
        let heard = self.catch_up.lock().expect("catch-up lock").hear(&stamp);
        match heard {
            catch_up::Heard::New => true,
            catch_up::Heard::Repeat => false,
            catch_up::Heard::Resumed { read_everything } => {
                self.publish(Change::StreamResumed { read_everything });
                true
            }
        }
    }

    pub fn on_change(&self, listener: impl Fn(&Change) + Send + Sync + 'static) {
        self.listeners
            .lock()
            .expect("listener lock")
            .push(Arc::new(listener));
    }

    /// Tell everyone about something that did not come from the stream.
    ///
    /// A reminder coming due is a change in what the app should be showing, and it reaches the
    /// shell the same way a colleague's edit does — one subscription, not two.
    pub fn publish(&self, change: Change) {
        self.tell(&change);
    }

    /// Call each listener with the lock released: a listener that subscribes, or one that is
    /// slow, must neither deadlock the sink nor hold up every other caller behind it.
    fn tell(&self, change: &Change) {
        let listeners: Vec<ChangeListener> = self.listeners.lock().expect("listener lock").clone();
        for listener in listeners {
            listener(change);
        }
    }

    /// Apply one frame and tell everyone what moved.
    pub fn receive(&self, frame: &str) -> Option<Change> {
        let event = parse::parse(frame)?;
        self.apply_event(&event)
    }

    /// Apply one event and tell everyone what moved.
    pub fn apply_event(&self, event: &Event) -> Option<Change> {
        if event.kind == EventKind::NotificationsTouched {
            self.inbox.notify_one();
        }
        let change = apply(&self.store, event)?;
        self.tell(&change);
        Some(change)
    }
}

/// The types the events carry, re-exported so a caller does not have to reach into `model`.
pub type StreamTask = Task;
pub type StreamList = TaskList;
pub type StreamComment = Comment;
pub type StreamMessage = ChatMessage;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frame(body: serde_json::Value) -> String {
        format!("data: {body}\n\n")
    }

    #[test]
    fn a_task_event_lands_in_the_cache_and_names_what_changed() {
        let store = Store::in_memory().expect("opens");
        let event = parse::parse(&frame(json!({
            "type": "task_created",
            "data": { "id": "t1", "title": "Buy milk", "listIds": ["l1"] }
        })))
        .expect("parses");

        assert_eq!(apply(&store, &event), Some(Change::task("t1", ["l1"])));
        assert_eq!(store.tasks_in_list("l1").expect("reads").len(), 1);
    }

    #[test]
    fn a_delete_event_removes_it() {
        let store = Store::in_memory().expect("opens");
        store
            .upsert_task(&Task::new("t1", "Buy milk"))
            .expect("stores");

        let event = parse::parse(&frame(json!({
            "type": "task_deleted",
            "data": { "id": "t1" }
        })))
        .expect("parses");
        assert_eq!(
            apply(&store, &event),
            Some(Change::task("t1", [] as [&str; 0]))
        );
        assert!(store.task("t1").expect("reads").is_none());
    }

    fn task_event(kind: &str, data: serde_json::Value) -> Event {
        parse::parse(&frame(json!({ "type": kind, "data": data }))).expect("parses")
    }

    /// The echo of an earlier edit — this machine's own, or a colleague's that crossed a newer one
    /// made here — arrives after the newer edit. It must not put the older title back (Apple
    /// `LiveUpdatePolicy`, which this crate had no equivalent of).
    #[test]
    fn an_older_event_does_not_overwrite_a_newer_edit_made_here() {
        let store = Store::in_memory().expect("opens");
        let mine: Task = serde_json::from_value(json!({
            "id": "t1", "title": "Newer, mine", "updatedAt": "2026-09-07T12:05:00Z"
        }))
        .expect("a task");
        store.upsert_task(&mine).expect("stores");

        let stale = task_event(
            "task_updated",
            json!({ "id": "t1", "title": "Older", "updatedAt": "2026-09-07T12:00:00Z" }),
        );
        assert_eq!(apply(&store, &stale), None, "nothing moved");
        assert_eq!(
            store.task("t1").expect("reads").expect("kept").title,
            "Newer, mine"
        );

        // An equal timestamp is the server's word on the same moment: take it.
        let same = task_event(
            "task_updated",
            json!({ "id": "t1", "title": "Server's", "updatedAt": "2026-09-07T12:05:00Z" }),
        );
        assert_eq!(
            apply(&store, &same),
            Some(Change::task("t1", [] as [&str; 0]))
        );
        assert_eq!(
            store.task("t1").expect("reads").expect("kept").title,
            "Server's"
        );
    }

    /// Deleted here, delete on its way: a late event about the task must not bring it back.
    #[test]
    fn a_late_event_does_not_bring_back_a_task_deleted_here() {
        let store = Store::in_memory().expect("opens");
        crate::outbox::journal::enqueue(
            &store,
            &crate::outbox::Entry::new(
                "e1",
                crate::outbox::kind::DELETE_TASK,
                json!({ "taskId": "t1" }),
                "k1",
                crate::model::date::parse("2026-09-07T12:00:00Z").expect("an instant"),
            ),
        )
        .expect("enqueues");

        let late = task_event(
            "task_updated",
            json!({ "id": "t1", "title": "Deleted here" }),
        );
        assert_eq!(apply(&store, &late), None);
        assert!(store.task("t1").expect("reads").is_none());
    }

    /// A heartbeat is not news.
    #[test]
    fn a_ping_changes_nothing() {
        let store = Store::in_memory().expect("opens");
        let event = parse::parse(&frame(json!({ "type": "ping" }))).expect("parses");
        assert_eq!(apply(&store, &event), None);
    }

    /// An event from a newer server is not an error. Whatever it was about arrives on the next
    /// sync pass anyway, which is the reason the stream is allowed to be incomplete.
    #[test]
    fn an_event_this_build_has_never_heard_of_is_ignored_quietly() {
        let store = Store::in_memory().expect("opens");
        let event = parse::parse(&frame(json!({
            "type": "somethingLater",
            "data": { "id": "x" }
        })))
        .expect("parses");
        assert_eq!(apply(&store, &event), None);
    }

    #[test]
    fn listeners_hear_about_what_moved() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let sink = RealtimeSink::new(store);
        let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorder = heard.clone();
        sink.on_change(move |change| recorder.lock().expect("lock").push(change.clone()));

        sink.receive(&frame(json!({
            "type": "task_updated",
            "data": { "id": "t1", "title": "Buy oat milk" }
        })));

        assert_eq!(
            heard.lock().expect("lock").as_slice(),
            &[Change::task("t1", [] as [&str; 0])]
        );
    }

    /// The stream can say "something changed that I cannot describe" — an external provider pushed
    /// a batch. The answer is a sync pass, not a guess.
    #[test]
    fn an_external_refresh_asks_for_a_sync_rather_than_inventing_one() {
        let store = Store::in_memory().expect("opens");
        let event =
            parse::parse(&frame(json!({ "type": "external_sync_refresh" }))).expect("parses");
        assert_eq!(apply(&store, &event), Some(Change::NeedsSync));
    }

    // ── Comments and chat, in the shapes the web sends ─────────────────────────────────────
    //
    // `services/comment.service.ts` and the chat routes wrap the row (`data.comment`,
    // `data.message`) beside the ids, and name deletions `commentId` / `messageId`. Read as the
    // row itself, every one of these was dropped: no live comment or chat message ever reached
    // this cache (the Apple apps' own client read them this way).

    #[test]
    fn a_comment_from_the_stream_lands_in_its_task() {
        let store = Store::in_memory().expect("opens");
        let event = task_event(
            "comment_created",
            json!({
                "taskId": "t1", "taskTitle": "Plan", "commentId": "c1",
                "commentContent": "Looks good", "commenterName": "Dana", "userId": "u2",
                "comment": {
                    "id": "c1", "content": "Looks good", "authorName": "Dana", "authorId": "u2",
                    "isAgent": false, "createdAt": "2026-09-07T12:00:00.000Z", "type": "TEXT",
                    "author": { "id": "u2", "name": "Dana" }, "parentCommentId": null,
                    "secureFiles": []
                }
            }),
        );
        assert_eq!(apply(&store, &event), Some(Change::Comments("t1".into())));
        let comments = store.comments_for_task("t1").expect("reads");
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0].content, "Looks good");
    }

    /// An edit event carries the text, not the author or the files this device already has —
    /// it changes what it says and nothing else (Apple AITD-331).
    #[test]
    fn a_comment_edit_from_the_stream_keeps_what_it_did_not_say() {
        let store = Store::in_memory().expect("opens");
        let cached: Comment = serde_json::from_value(json!({
            "id": "c1", "taskId": "t1", "content": "before", "authorId": "u2",
            "secureFiles": [{ "id": "f1", "name": "a.png", "size": 1, "mimeType": "image/png" }]
        }))
        .expect("a comment");
        store.upsert_comments(&[cached]).expect("stores");

        let event = task_event(
            "comment_updated",
            json!({
                "taskId": "t1", "commentId": "c1", "commentContent": "after",
                "comment": { "id": "c1", "content": "after", "type": "TEXT",
                             "updatedAt": "2026-09-07T12:05:00.000Z", "parentCommentId": null }
            }),
        );
        assert_eq!(apply(&store, &event), Some(Change::Comments("t1".into())));
        let comment = &store.comments_for_task("t1").expect("reads")[0];
        assert_eq!(comment.content, "after");
        assert_eq!(comment.author_id.as_deref(), Some("u2"));
        assert_eq!(comment.secure_files.as_ref().map(Vec::len), Some(1));
    }

    #[test]
    fn a_comment_deleted_elsewhere_goes() {
        let store = Store::in_memory().expect("opens");
        let cached: Comment =
            serde_json::from_value(json!({ "id": "c1", "taskId": "t1", "content": "x" }))
                .expect("a comment");
        store.upsert_comments(&[cached]).expect("stores");
        let event = task_event(
            "comment_deleted",
            json!({ "taskId": "t1", "taskTitle": "Plan", "commentId": "c1", "deletedByName": "Dana" }),
        );
        assert_eq!(apply(&store, &event), Some(Change::Comments("t1".into())));
        assert!(store.comments_for_task("t1").expect("reads").is_empty());
    }

    #[test]
    fn a_chat_message_from_the_stream_lands_in_its_channel() {
        let store = Store::in_memory().expect("opens");
        let event = task_event(
            "chat_message_created",
            json!({ "channelId": "ch1", "message": {
                "id": "m1", "content": "hi", "authorId": "u2", "createdAt": "2026-09-07T12:00:00.000Z"
            } }),
        );
        assert_eq!(apply(&store, &event), Some(Change::Chat("ch1".into())));
        assert_eq!(
            store.messages_in_channel("ch1").expect("reads")[0].content,
            "hi"
        );

        let deleted = task_event(
            "chat_message_deleted",
            json!({ "channelId": "ch1", "messageId": "m1" }),
        );
        assert_eq!(apply(&store, &deleted), Some(Change::Chat("ch1".into())));
        assert!(store.messages_in_channel("ch1").expect("reads").is_empty());
    }

    // ── Lists get the guards tasks have ─────────────────────────────────────────────────────

    fn list_event(list: serde_json::Value) -> Event {
        Event {
            kind: EventKind::ListUpdated(serde_json::from_value(list).expect("a list")),
        }
    }

    /// A list deleted here whose delete is on its way, or changed here and not yet sent, is left
    /// as this machine has it; an event older than the cached list is ignored.
    #[test]
    fn a_list_event_does_not_undo_what_this_machine_did() {
        let store = Store::in_memory().expect("opens");
        store
            .upsert_list(
                &serde_json::from_value(json!({
                    "id": "l1", "name": "Renamed here", "updatedAt": "2026-09-07T12:05:00Z"
                }))
                .expect("a list"),
            )
            .expect("stores");

        let older =
            list_event(json!({ "id": "l1", "name": "Old", "updatedAt": "2026-09-07T12:00:00Z" }));
        assert_eq!(apply(&store, &older), None);

        let entry = crate::outbox::build(
            crate::outbox::kind::UPDATE_LIST,
            json!({ "listId": "l1", "body": { "name": "Renamed here" } }),
            "temp_edit",
            jiff::Timestamp::now(),
        );
        crate::outbox::journal::enqueue(&store, &entry).expect("journals");
        let newer = list_event(
            json!({ "id": "l1", "name": "Server", "updatedAt": "2026-09-07T12:10:00Z" }),
        );
        assert_eq!(
            apply(&store, &newer),
            None,
            "an edit on its way is not undone"
        );
        assert_eq!(
            store.list("l1").expect("reads").expect("kept").name,
            "Renamed here"
        );

        let gone = crate::outbox::build(
            crate::outbox::kind::DELETE_LIST,
            json!({ "listId": "l2" }),
            "temp_delete",
            jiff::Timestamp::now(),
        );
        crate::outbox::journal::enqueue(&store, &gone).expect("journals");
        let late = list_event(json!({ "id": "l2", "name": "Deleted here" }));
        assert_eq!(apply(&store, &late), None);
        assert!(
            store.list("l2").expect("reads").is_none(),
            "not brought back"
        );
    }

    // ── A task change names its lists ───────────────────────────────────────────────────────
    //
    // Task 05c95986: without them, a colleague working in a list nobody has open still costs
    // every client a full read of the list they do have open, once per dispatcher turn.

    /// The ordinary case: the event carries the task, so the change carries its lists.
    #[test]
    fn a_task_change_names_the_lists_the_task_is_in_05c95986() {
        let store = Store::in_memory().expect("opens");
        let event = task_event(
            "task_updated",
            json!({ "id": "t1", "title": "Buy milk", "listIds": ["l1", "l2"] }),
        );

        let change = apply(&store, &event).expect("something moved");
        assert_eq!(change, Change::task("t1", ["l1", "l2"]));
        assert_eq!(
            change.to_json(),
            r#"{"change":"task","id":"t1","listIds":["l1","l2"]}"#
        );
    }

    /// A task that moved out of one list into another changed *both*. Naming only the lists it is
    /// in now leaves the row behind on a screen drawing the list it left (task 05c95986).
    #[test]
    fn a_task_moved_between_lists_names_the_list_it_left_too_05c95986() {
        let store = Store::in_memory().expect("opens");
        let before: Task = serde_json::from_value(json!({
            "id": "t1", "title": "Buy milk", "listIds": ["l1"],
            "updatedAt": "2026-11-14T12:00:00Z"
        }))
        .expect("a task");
        store.upsert_task(&before).expect("stores");

        let moved = task_event(
            "task_updated",
            json!({ "id": "t1", "title": "Buy milk", "listIds": ["l2"],
                    "updatedAt": "2026-11-14T12:05:00Z" }),
        );
        assert_eq!(
            apply(&store, &moved),
            Some(Change::task("t1", ["l2", "l1"]))
        );
    }

    /// A delete event carries an id and nothing else, but the cache still knows where the task
    /// was — read before it goes, or every delete is "could not say" (task 05c95986).
    #[test]
    fn a_delete_names_the_lists_the_task_was_in_05c95986() {
        let store = Store::in_memory().expect("opens");
        let cached: Task =
            serde_json::from_value(json!({ "id": "t1", "title": "Gone", "listIds": ["l1"] }))
                .expect("a task");
        store.upsert_task(&cached).expect("stores");

        let event = task_event("task_deleted", json!({ "id": "t1" }));
        assert_eq!(apply(&store, &event), Some(Change::task("t1", ["l1"])));
    }

    /// Nothing known either way. Absent has to keep meaning "could not say", which every shell
    /// reads as "refresh anyway" — exactly as an empty [`Change::Synced`] already is.
    #[test]
    fn a_task_change_that_cannot_say_which_list_names_none_05c95986() {
        let store = Store::in_memory().expect("opens");
        let event = task_event("task_updated", json!({ "id": "t1", "title": "Homeless" }));

        let change = apply(&store, &event).expect("something moved");
        assert_eq!(change, Change::task("t1", [] as [&str; 0]));
        assert_eq!(
            change.to_json(),
            r#"{"change":"task","id":"t1","listIds":[]}"#
        );
    }

    /// A listener that subscribes from inside its callback — a screen opening in response to a
    /// change — must not deadlock the sink.
    #[test]
    fn a_listener_may_subscribe_from_its_own_callback() {
        let sink = Arc::new(RealtimeSink::new(Arc::new(
            Store::in_memory().expect("opens"),
        )));
        let inner = sink.clone();
        sink.on_change(move |_| inner.on_change(|_| {}));
        sink.publish(Change::Settings);
        sink.publish(Change::Settings);
    }
}
