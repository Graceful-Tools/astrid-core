//! Staying connected to the live stream.
//!
//! Ported from the connection loop in `astrid-ios/Astrid App/Core/RealTime/SSEClient.swift`.
//!
//! The loop is small because the two hard parts are elsewhere and pure: [`super::reconnect`]
//! decides whether and when to try again, and [`super::parse`] reads a frame. What is left is
//! connecting, reading, and knowing when to stop — and one rule that is easy to get wrong:
//!
//! **A connection that succeeded resets the count.** A stream that stayed up for an hour and then
//! dropped is not on its fifth consecutive failure; treating it as one gives up on a healthy
//! connection after a bad afternoon.
//!
//! It also lets go when nobody is using the app (ADEV-1673). [`super::presence`] says when, and
//! [`super::catch_up`] makes the return complete.

use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;

use super::{reconnect::ReconnectPolicy, RealtimeSink, SSE_PATH};
use crate::api::{ApiClient, ApiError};

/// Why the loop stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stopped {
    /// The session is gone. Reconnecting cannot help; sign-in has to happen first.
    Unauthorized,
    /// It failed enough times in a row to give up. A wake or a network change should start it
    /// again with a fresh count — see [`super::reconnect`].
    OutOfAttempts,
    /// Somebody asked it to stop.
    Cancelled,
}

/// How often a paused stream looks whether it has been asked to stop. Nothing is sent.
const PAUSED_CHECK: Duration = Duration::from_secs(60);

/// Hold no connection until somebody uses the app again. `false` when asked to stop instead.
async fn wait_for_use(
    sink: &RealtimeSink,
    should_continue: &mut (impl FnMut() -> bool + Send),
) -> bool {
    loop {
        let back = sink.back_in_use();
        tokio::pin!(back);
        // Listening before looking, so a return between the two is not missed.
        back.as_mut().enable();
        if sink.wants_stream() {
            if sink.is_paused() {
                // Down, and no longer on purpose: a shell may poll until this connects.
                sink.set_live(false);
            }
            return true;
        }
        if !should_continue() {
            return false;
        }
        sink.set_paused();
        tokio::select! {
            _ = back => {}
            // The network coming back, or a sign-out, is no reason to connect for nobody.
            _ = sink.woken() => {}
            _ = tokio::time::sleep(PAUSED_CHECK) => {}
        }
    }
}

/// Connect, read, and keep reconnecting until told not to.
///
/// `should_continue` is checked between attempts, so a caller can stop the loop without needing a
/// channel: the shell owns the lifetime of this task and stopping it must not depend on the server
/// sending anything.
pub async fn run(
    client: Arc<ApiClient>,
    sink: Arc<RealtimeSink>,
    mut should_continue: impl FnMut() -> bool + Send,
) -> Stopped {
    let mut policy = ReconnectPolicy::new();

    loop {
        if !should_continue() {
            return Stopped::Cancelled;
        }
        if !wait_for_use(&sink, &mut should_continue).await {
            return Stopped::Cancelled;
        }

        let mut woken = false;
        // Named, so the server can skip this device's own echo and send it everyone else's
        // edits, the actor's other devices included (AITD-574).
        let mut request = client
            .get(SSE_PATH)
            .query("clientId", client.client_id().to_string());
        if let Some(since) = sink.missed_since() {
            request = request.query("since", since.to_string());
        }
        match client.open_stream(request).await {
            Ok(mut frames) => {
                // It connected: whatever failed before describes a world that is gone.
                policy.connected();
                sink.set_live(true);
                // A frame read after a sign-out belongs to the departing account.
                let epoch = sink.session_epoch();
                loop {
                    let frame = tokio::select! {
                        frame = frames.next() => frame,
                        // Asked to start over — a machine waking holds a connection that looks
                        // open and delivers nothing.
                        _ = sink.woken() => {
                            woken = true;
                            break;
                        }
                        // Nobody is using the app. `wait_for_use` takes it from here.
                        _ = sink.unused() => {
                            sink.set_paused();
                            woken = true;
                            break;
                        }
                    };
                    let Some(frame) = frame else { break };
                    if sink.session_epoch() != epoch {
                        woken = true;
                        break;
                    }
                    if !should_continue() {
                        sink.set_live(false);
                        return Stopped::Cancelled;
                    }
                    match frame {
                        Ok(frame) => {
                            if !sink.is_news(&frame) {
                                continue;
                            }
                            // An event that names a row rather than carrying it is fetched first
                            // (`resolve`) — and not applied if the session moved on meanwhile.
                            if let Some(event) = super::parse::parse(&frame) {
                                for event in super::resolve::resolve(&client, event).await {
                                    if sink.session_epoch() != epoch {
                                        break;
                                    }
                                    sink.apply_event(&event);
                                }
                            }
                        }
                        Err(error) => {
                            tracing::debug!(%error, "the live stream dropped; reconnecting");
                            break;
                        }
                    }
                }
            }
            Err(ApiError::Unauthorized) => {
                sink.set_live(false);
                return Stopped::Unauthorized;
            }
            Err(error) => {
                tracing::debug!(%error, "the live stream could not be opened");
            }
        }
        if !sink.is_paused() {
            sink.set_live(false);
        }

        if woken {
            policy = ReconnectPolicy::new();
            continue;
        }
        match policy.failed() {
            Some(wait) => {
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    // The backoff was chosen for a world that has changed: try now, from a clean
                    // count.
                    _ = sink.woken() => policy = ReconnectPolicy::new(),
                    _ = sink.back_in_use() => policy = ReconnectPolicy::new(),
                }
            }
            None => return Stopped::OutOfAttempts,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::transport::{
        FrameStream, HttpRequest, HttpResponse, HttpTransport, TransportError,
    };
    use crate::platform::MemorySecureStore;
    use crate::store::Store;
    use async_trait::async_trait;
    use std::sync::Mutex;

    /// A transport that hands out scripted stream attempts.
    struct StreamingStub {
        attempts: Mutex<Vec<Result<Vec<String>, TransportError>>>,
        opened: Mutex<usize>,
        urls: Mutex<Vec<String>>,
    }

    impl StreamingStub {
        fn new(attempts: Vec<Result<Vec<String>, TransportError>>) -> Self {
            StreamingStub {
                attempts: Mutex::new(attempts),
                opened: Mutex::new(0),
                urls: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl HttpTransport for StreamingStub {
        async fn send(&self, _request: HttpRequest) -> Result<HttpResponse, TransportError> {
            Err(TransportError::Invalid("this stub only streams".into()))
        }

        async fn open_stream(&self, request: HttpRequest) -> Result<FrameStream, TransportError> {
            *self.opened.lock().expect("lock") += 1;
            self.urls.lock().expect("lock").push(request.url.clone());
            let mut attempts = self.attempts.lock().expect("lock");
            if attempts.is_empty() {
                return Err(TransportError::Unreachable("nothing left".into()));
            }
            match attempts.remove(0) {
                Ok(frames) => Ok(Box::pin(futures_util::stream::iter(
                    frames.into_iter().map(Ok),
                ))),
                Err(error) => Err(error),
            }
        }
    }

    fn client(stub: Arc<StreamingStub>) -> Arc<ApiClient> {
        Arc::new(ApiClient::new(
            "https://astrid.cc",
            stub,
            Arc::new(MemorySecureStore::new()),
        ))
    }

    #[tokio::test(start_paused = true)]
    async fn frames_from_the_stream_reach_the_cache() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let sink = Arc::new(RealtimeSink::new(store.clone()));
        let stub = Arc::new(StreamingStub::new(vec![Ok(vec![
            "data: {\"type\":\"task_created\",\"data\":{\"id\":\"t1\",\"title\":\"Buy milk\"}}\n\n"
                .to_string(),
        ])]));

        let mut passes = 0;
        let stopped = run(client(stub), sink, move || {
            passes += 1;
            // One connection, then stop: the loop would otherwise reconnect forever, which is
            // what it is supposed to do.
            passes <= 2
        })
        .await;

        assert_eq!(stopped, Stopped::Cancelled);
        assert_eq!(
            store.task("t1").expect("reads").expect("present").title,
            "Buy milk"
        );
    }

    /// AITD-574: the server drops an event tagged with the client that made the write only on
    /// the connection that names the same client (astrid-web AWTD-1497). Without `clientId` the
    /// stream is anonymous, so the server cannot tell this device's echo from another's, and
    /// the actor's edits never reached their other devices live.
    #[tokio::test(start_paused = true)]
    async fn aitd_574_the_stream_names_the_client_its_writes_do() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let sink = Arc::new(RealtimeSink::new(store));
        let stub = Arc::new(StreamingStub::new(vec![Err(TransportError::Refused(401))]));
        let client = client(stub.clone());

        run(client.clone(), sink, || true).await;

        let urls = stub.urls.lock().expect("lock");
        assert_eq!(
            urls[0],
            format!(
                "https://astrid.cc/api/v1/sse?clientId={}",
                client.client_id()
            )
        );
    }

    /// Reconnecting cannot fix a session that is gone, and trying gets the client rate-limited on
    /// top of being signed out.
    #[tokio::test(start_paused = true)]
    async fn an_expired_session_stops_the_loop_rather_than_reconnecting() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let sink = Arc::new(RealtimeSink::new(store));
        let stub = Arc::new(StreamingStub::new(vec![Err(TransportError::Refused(401))]));

        let stopped = run(client(stub.clone()), sink, || true).await;
        assert_eq!(stopped, Stopped::Unauthorized);
        assert_eq!(
            *stub.opened.lock().expect("lock"),
            1,
            "one attempt, then stop — a signed-out client must not hammer the endpoint"
        );
    }

    /// Five failures in a row and it stops, rather than reconnecting into a network that is not
    /// there for the rest of the afternoon.
    #[tokio::test(start_paused = true)]
    async fn it_gives_up_after_its_attempts_are_gone() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let sink = Arc::new(RealtimeSink::new(store));
        let stub = Arc::new(StreamingStub::new(vec![]));

        let stopped = run(client(stub.clone()), sink, || true).await;
        assert_eq!(stopped, Stopped::OutOfAttempts);
        assert_eq!(*stub.opened.lock().expect("lock"), 5);
    }

    /// A stream that stayed up and then dropped is not on its fifth consecutive failure. Counting
    /// it as one gives up on a healthy connection after a bad afternoon.
    #[tokio::test(start_paused = true)]
    async fn a_connection_that_worked_resets_the_failure_count() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let sink = Arc::new(RealtimeSink::new(store));
        let stub = Arc::new(StreamingStub::new(vec![
            Err(TransportError::Unreachable("no".into())),
            Err(TransportError::Unreachable("no".into())),
            Err(TransportError::Unreachable("no".into())),
            Err(TransportError::Unreachable("no".into())),
            // The fifth attempt connects, which resets the count...
            Ok(vec!["data: {\"type\":\"ping\"}\n\n".to_string()]),
        ]));

        let stopped = run(client(stub.clone()), sink, || true).await;
        assert_eq!(stopped, Stopped::OutOfAttempts);
        // ...so it gets a full five attempts after that one, rather than stopping at five in
        // total. Nine opens: four failures, the connection, then five more.
        assert_eq!(*stub.opened.lock().expect("lock"), 9);
    }

    /// A chat panel polls only while the stream is down, so it has to hear both edges — once
    /// each, not once per frame (Apple `ChatPollingPolicy`).
    #[tokio::test(start_paused = true)]
    async fn the_stream_says_when_it_goes_up_and_down() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let sink = Arc::new(RealtimeSink::new(store));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let log = heard.clone();
        sink.on_change(move |change| {
            if let crate::realtime::Change::Stream { live, .. } = change {
                log.lock().expect("lock").push(*live);
            }
        });
        let stub = Arc::new(StreamingStub::new(vec![Ok(vec![
            "data: {\"type\":\"ping\"}\n\n".to_string(),
            "data: {\"type\":\"ping\"}\n\n".to_string(),
        ])]));

        run(client(stub), sink.clone(), || true).await;
        assert_eq!(*heard.lock().expect("lock"), vec![true, false]);
        assert!(!sink.is_live());
    }

    /// Task 5751fcb8: the sync tick stretches to ten minutes while the stream is healthy, so it
    /// needs to tell a connection that never dropped from one that dropped and came back between
    /// two ticks. `is_live` cannot — both read `true`. The count can.
    #[test]
    fn task_5751fcb8_the_sink_counts_the_connections_the_stream_made() {
        let sink = RealtimeSink::new(Arc::new(Store::in_memory().expect("opens")));
        assert_eq!(sink.connections(), 0, "nothing has connected yet");

        sink.set_live(true);
        sink.set_live(true);
        assert_eq!(
            sink.connections(),
            1,
            "one connection saying so twice is one connection"
        );

        sink.set_live(false);
        sink.set_live(true);
        assert_eq!(sink.connections(), 2, "a reconnect is a second connection");
    }

    // ── Nobody is using the app (ADEV-1673) ─────────────────────────────────────────────────

    /// A server that behaves as astrid-web's does: `connected` first, then what was missed since
    /// the moment asked for and not older than 15 minutes, then a ping every 15 seconds and each
    /// change as it happens. It tells its own time, which moves with the test's clock.
    struct LiveServer {
        started: tokio::time::Instant,
        state: Mutex<LiveState>,
    }

    #[derive(Default)]
    struct LiveState {
        events: Vec<(i64, String)>,
        open: Vec<tokio::sync::mpsc::UnboundedSender<String>>,
        asked_since: Vec<Option<i64>>,
    }

    impl LiveServer {
        fn new() -> Arc<Self> {
            let server = Arc::new(LiveServer {
                started: tokio::time::Instant::now(),
                state: Mutex::default(),
            });
            let pinging = server.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(15)).await;
                    let ping = pinging.frame("ping", serde_json::Value::Null);
                    pinging.send(&ping);
                }
            });
            server
        }

        fn now_ms(&self) -> i64 {
            1_798_804_800_000 + self.started.elapsed().as_millis() as i64
        }

        fn frame(&self, kind: &str, data: serde_json::Value) -> String {
            let at = jiff::Timestamp::from_millisecond(self.now_ms()).expect("a time");
            let body = serde_json::json!({
                "type": kind, "timestamp": at.to_string(), "data": data
            });
            format!("data: {body}\n\n")
        }

        fn send(&self, frame: &str) {
            let mut state = self.state.lock().expect("lock");
            state
                .open
                .retain(|client| client.send(frame.into()).is_ok());
        }

        /// Somebody else makes a task.
        fn task_made(&self, id: &str) {
            let frame = self.frame(
                "task_created",
                serde_json::json!({ "id": id, "title": format!("Task {id}") }),
            );
            let now = self.now_ms();
            self.state
                .lock()
                .expect("lock")
                .events
                .push((now, frame.clone()));
            self.send(&frame);
        }

        /// How many connections this server is holding for the client.
        fn held(&self) -> usize {
            let mut state = self.state.lock().expect("lock");
            state.open.retain(|client| !client.is_closed());
            state.open.len()
        }

        fn asked_since(&self) -> Vec<Option<i64>> {
            self.state.lock().expect("lock").asked_since.clone()
        }
    }

    #[async_trait]
    impl HttpTransport for LiveServer {
        async fn send(&self, _request: HttpRequest) -> Result<HttpResponse, TransportError> {
            Err(TransportError::Invalid("this stub only streams".into()))
        }

        async fn open_stream(&self, request: HttpRequest) -> Result<FrameStream, TransportError> {
            let since = request
                .url
                .split_once("since=")
                .map(|(_, rest)| rest.split('&').next().unwrap_or(rest))
                .and_then(|since| since.parse::<i64>().ok());
            let (send, receive) = tokio::sync::mpsc::unbounded_channel();
            let _ = send.send(self.frame("connected", serde_json::Value::Null));
            let kept_from = self.now_ms() - 15 * 60 * 1000;
            let mut state = self.state.lock().expect("lock");
            if let Some(since) = since {
                for (at, frame) in &state.events {
                    if *at > since && *at > kept_from {
                        let _ = send.send(frame.clone());
                    }
                }
            }
            state.asked_since.push(since);
            state.open.push(send);
            Ok(Box::pin(futures_util::stream::unfold(
                receive,
                |mut receive| async move { receive.recv().await.map(|frame| (Ok(frame), receive)) },
            )))
        }
    }

    struct Session {
        server: Arc<LiveServer>,
        store: Arc<Store>,
        sink: Arc<RealtimeSink>,
        heard: Arc<Mutex<Vec<String>>>,
    }

    impl Session {
        fn start() -> Self {
            let server = LiveServer::new();
            let store = Arc::new(Store::in_memory().expect("opens"));
            let sink = Arc::new(RealtimeSink::new(store.clone()));
            let heard = Arc::new(Mutex::new(Vec::new()));
            let log = heard.clone();
            sink.on_change(move |change| log.lock().expect("lock").push(change.to_json()));
            let client = Arc::new(ApiClient::new(
                "https://astrid.cc",
                server.clone(),
                Arc::new(MemorySecureStore::new()),
            ));
            tokio::spawn(run(client, sink.clone(), || true));
            Session {
                server,
                store,
                sink,
                heard,
            }
        }

        fn says(&self, activity: crate::realtime::Activity) {
            self.sink.report_activity(activity);
        }

        fn has(&self, id: &str) -> bool {
            self.store.task(id).expect("reads").is_some()
        }

        /// What the shell has been told since it last asked.
        fn heard(&self) -> Vec<String> {
            std::mem::take(&mut *self.heard.lock().expect("lock"))
        }
    }

    async fn seconds(count: u64) {
        tokio::time::sleep(Duration::from_secs(count)).await;
    }

    /// Long enough for everything ready to run, and no time at all to the person.
    async fn at_once() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }

    const PAUSED: &str = r#"{"change":"stream","live":false,"paused":true}"#;
    const CAUGHT_UP: &str = r#"{"change":"streamResumed","readEverything":false}"#;
    const READ_EVERYTHING: &str = r#"{"change":"streamResumed","readEverything":true}"#;

    use crate::realtime::Activity::{Active, Hidden};

    #[tokio::test(start_paused = true)]
    async fn a_change_made_while_away_for_ten_minutes_is_there_on_return_adev_1673() {
        let app = Session::start();
        app.says(Active);
        seconds(60).await;
        app.says(Hidden);
        seconds(299).await;
        assert_eq!(app.server.held(), 1, "hidden for less than five minutes");
        seconds(2).await;
        assert_eq!(app.server.held(), 0, "and then it lets go");
        assert!(app.heard().contains(&PAUSED.to_string()));

        seconds(120).await;
        app.server.task_made("missed");
        seconds(180).await;
        assert_eq!(app.server.held(), 0, "nothing in the background reconnects");
        assert!(!app.has("missed"));

        app.says(Active);
        at_once().await;
        assert_eq!(app.server.held(), 1);
        assert!(app.has("missed"));
        assert!(app.heard().contains(&CAUGHT_UP.to_string()));
    }

    #[tokio::test(start_paused = true)]
    async fn away_for_longer_than_the_server_keeps_says_to_read_everything_adev_1673() {
        let app = Session::start();
        app.says(Active);
        seconds(60).await;
        app.says(Hidden);
        seconds(360).await;
        app.server.task_made("lost");
        seconds(20 * 60).await;
        app.server.task_made("kept");
        seconds(60).await;
        app.heard();

        app.says(Active);
        at_once().await;
        assert!(app.has("kept"));
        assert!(!app.has("lost"), "the server no longer has it to send");
        assert!(app.heard().contains(&READ_EVERYTHING.to_string()));
    }

    #[tokio::test(start_paused = true)]
    async fn untouched_for_half_an_hour_closes_and_a_touch_reopens_adev_1673() {
        let app = Session::start();
        app.says(Active);
        seconds(20 * 60).await;
        app.says(Active);
        seconds(29 * 60).await;
        assert_eq!(app.server.held(), 1, "touched 29 minutes ago");
        seconds(61).await;
        assert_eq!(app.server.held(), 0);

        app.says(Active);
        at_once().await;
        assert_eq!(app.server.held(), 1);
        app.server.task_made("live");
        at_once().await;
        assert!(app.has("live"), "as fast as before");
    }

    /// Every shell before this existed, and any that has not adopted it.
    #[tokio::test(start_paused = true)]
    async fn a_shell_that_never_reports_keeps_its_connection_adev_1673() {
        let app = Session::start();
        seconds(3 * 60 * 60).await;
        assert_eq!(app.server.held(), 1);
        assert_eq!(app.server.asked_since(), [None]);
    }

    /// The network coming back wakes the stream. Hidden, it must stay closed, and the wake must
    /// not be kept to drop the connection made on return.
    #[tokio::test(start_paused = true)]
    async fn the_network_coming_back_does_not_reconnect_a_hidden_app_adev_1673() {
        let app = Session::start();
        app.says(Active);
        app.says(Hidden);
        seconds(400).await;
        app.sink.reconnect_now();
        at_once().await;
        assert_eq!(app.server.held(), 0);

        app.says(Active);
        seconds(1).await;
        assert_eq!(app.server.held(), 1);
        assert_eq!(app.server.asked_since().len(), 2, "one connection, not two");
    }

    /// The overlap asks again for the last half minute. What was already heard is not news.
    #[tokio::test(start_paused = true)]
    async fn a_reconnect_asks_from_behind_the_last_ping_and_drops_repeats_adev_1673() {
        let app = Session::start();
        seconds(50).await;
        app.server.task_made("heard");
        seconds(11).await;
        let last_ping = app.server.now_ms() - 1_000;
        assert!(app.has("heard"));
        app.heard();

        app.sink.reconnect_now();
        at_once().await;
        let since = app.server.asked_since()[1].expect("asked from a moment");
        assert!(
            (since - (last_ping - 30_000)).abs() < 50,
            "30 seconds behind the last ping"
        );
        assert!(
            !app.heard()
                .iter()
                .any(|change| change.contains(r#""id":"heard""#)),
            "the replay repeated it and nobody was told"
        );
    }

    /// Waking from sleep, or the network coming back, should not wait out a backoff chosen while
    /// the world was different (Apple `reconnectNow`, which the Mac calls on wake).
    #[tokio::test]
    async fn a_reconnect_now_cuts_the_backoff_short() {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let sink = Arc::new(RealtimeSink::new(store));
        let stub = Arc::new(StreamingStub::new(vec![]));
        let keep = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let running = {
            let (stub, sink, keep) = (stub.clone(), sink.clone(), keep.clone());
            tokio::spawn(async move {
                run(client(stub), sink, move || {
                    keep.load(std::sync::atomic::Ordering::SeqCst)
                })
                .await
            })
        };

        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert_eq!(
            *stub.opened.lock().expect("lock"),
            1,
            "waiting out its backoff"
        );
        sink.reconnect_now();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert_eq!(*stub.opened.lock().expect("lock"), 2, "tried again at once");

        keep.store(false, std::sync::atomic::Ordering::SeqCst);
        sink.reconnect_now();
        let stopped = tokio::time::timeout(std::time::Duration::from_secs(1), running)
            .await
            .expect("stops")
            .expect("joins");
        assert_eq!(stopped, Stopped::Cancelled);
    }
}
