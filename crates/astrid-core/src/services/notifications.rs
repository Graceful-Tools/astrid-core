//! The inbox (web task ab0572cb): assigned, mentioned, replied, commented, status changed,
//! completed.
//!
//! Read from the cache and refreshed from the server — on every sync pass, and when the live event
//! `notifications_updated` says it moved (ADEV-1698). Marking read goes straight to the server, and the cache is updated at
//! once, so the badge clears on the click.
//!
//! With no connection it is remembered beside the inbox and sent by the next refresh (ADEV-1571).
//! It is not journalled, because the Outbox would replay the request as it was made: "all", sent
//! days later, would mark what arrived since and was never seen. What is remembered is which rows
//! the person had marked, and the refresh sends those.

use std::collections::BTreeSet;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Context, Result, ServiceError};
use crate::api::endpoints;
use crate::model::{Inbox, Notification};

const INBOX_KEY: &str = "account.notifications";
/// What was marked read and the server has not confirmed. Goes with the inbox when the store is
/// cleared, so it never reaches another account.
const PENDING_KEY: &str = "account.notifications.markedRead";

const PAGE: &str = "50";
/// The most the route gives in one answer.
const FULL_PAGE: &str = "100";

/// Rows marked read that the server has not confirmed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Pending {
    #[serde(default)]
    ids: BTreeSet<String>,
    /// "All" was tapped when this was the newest row: it and everything older is read, cached
    /// here or not.
    #[serde(default, with = "crate::model::date::optional")]
    through: Option<Timestamp>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.ids.is_empty() && self.through.is_none()
    }

    fn covers(&self, row: &Notification) -> bool {
        self.ids.contains(&row.id)
            || matches!((row.created_at, self.through), (Some(at), Some(through)) if at <= through)
    }

    /// The server's inbox as this person left it.
    fn applied_to(&self, mut inbox: Inbox, now: Timestamp) -> Inbox {
        let mut marked = 0;
        for row in &mut inbox.notifications {
            if !row.is_read() && self.covers(row) {
                row.read_at = Some(now);
                marked += 1;
            }
        }
        inbox.unread_count = if self.through.is_some() {
            // Unread rows past the page are older than the page, so "all" covers them.
            unread_rows(&inbox).count()
        } else {
            inbox.unread_count.saturating_sub(marked)
        };
        inbox
    }
}

fn unread_rows(inbox: &Inbox) -> impl Iterator<Item = &Notification> {
    inbox.notifications.iter().filter(|row| !row.is_read())
}

fn parsed<T: serde::de::DeserializeOwned + Default>(json: Option<String>) -> T {
    json.and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

pub struct NotificationService {
    context: Context,
}

impl NotificationService {
    pub fn new(context: Context) -> Self {
        NotificationService { context }
    }

    /// The inbox as last fetched. Empty before the first refresh.
    pub fn inbox(&self) -> Result<Inbox> {
        Ok(parsed(self.context.store.metadata(INBOX_KEY)?))
    }

    /// Fetch the inbox and keep it, and send what was marked read while the server was out of
    /// reach. Those rows stay read here whether or not the sending works.
    pub async fn refresh(&self) -> Result<Inbox> {
        let server = self.fetch(PAGE, false).await?;
        // Read after the fetch, and kept before the send: a tap during either wait still counts.
        let pending = self.pending()?;
        let inbox = pending.applied_to(server.clone(), self.context.clock.now());
        self.remember(&inbox)?;
        if pending.is_empty() {
            return Ok(inbox);
        }
        match self.send_pending(&pending, &server).await {
            Ok(settled) => {
                if settled {
                    self.forget_if_unchanged(&pending)?;
                }
                Ok(inbox)
            }
            Err(ServiceError::Api(error)) if error.is_retryable() => Ok(inbox),
            Err(ServiceError::Api(_)) => {
                // Refused: the server's word stands, badge and all.
                self.forget_if_unchanged(&pending)?;
                self.remember(&server)?;
                Ok(server)
            }
            Err(error) => Err(error),
        }
    }

    /// Tell the server what was marked read, given the inbox it just answered. True when nothing
    /// is left to tell it.
    async fn send_pending(&self, pending: &Pending, server: &Inbox) -> Result<bool> {
        let already_read: BTreeSet<&str> = server
            .notifications
            .iter()
            .filter(|row| row.is_read())
            .map(|row| row.id.as_str())
            .collect();
        let mut ids: BTreeSet<String> = pending
            .ids
            .iter()
            .filter(|id| !already_read.contains(id.as_str()))
            .cloned()
            .collect();
        let covered = |row: &&Notification| pending.covers(row);
        ids.extend(
            unread_rows(server)
                .filter(covered)
                .map(|row| row.id.clone()),
        );

        let mut settled = true;
        if pending.through.is_some() && server.unread_count > unread_rows(server).count() {
            if unread_rows(server).all(|row| pending.covers(row)) {
                self.put(json!({ "all": true })).await?;
                return Ok(true);
            }
            // Something newer arrived, so "all" would mark it too. Name the rest, a page a pass.
            let unread = self.fetch(FULL_PAGE, true).await?;
            settled = unread.unread_count <= unread.notifications.len();
            ids.extend(
                unread_rows(&unread)
                    .filter(covered)
                    .map(|row| row.id.clone()),
            );
        }
        if !ids.is_empty() {
            self.put(json!({ "ids": ids })).await?;
        }
        Ok(settled)
    }

    async fn fetch(&self, limit: &str, unread_only: bool) -> Result<Inbox> {
        let request = self
            .context
            .client
            .get(endpoints::NOTIFICATIONS)
            .query("limit", Some(limit.to_string()))
            .query("unread", unread_only.then(|| "1".to_string()));
        let answer = self.context.client.send(request).await?;
        let notifications = crate::model::lenient::<Notification>(
            answer
                .get("notifications")
                .cloned()
                .unwrap_or(serde_json::Value::Array(Vec::new())),
        )
        .into_items();
        let unread_count = answer
            .get("unreadCount")
            .and_then(serde_json::Value::as_u64)
            .map(|count| count as usize)
            .unwrap_or_else(|| notifications.iter().filter(|n| !n.is_read()).count());
        Ok(Inbox {
            notifications,
            unread_count,
        })
    }

    /// Mark some rows read: in the cache now, on the server now or when it can next be reached.
    pub async fn mark_read(&self, ids: &[String]) -> Result<Inbox> {
        if ids.is_empty() {
            return self.inbox();
        }
        let marked = Pending {
            ids: ids.iter().cloned().collect(),
            through: None,
        };
        self.mark(marked, json!({ "ids": ids })).await
    }

    /// Mark everything about these tasks read (ADEV-1698). The cached rows are named beside the
    /// tasks: a server older than `taskIds` reads those, and they are what is kept when offline.
    pub async fn mark_tasks_read(&self, task_ids: &[String]) -> Result<Inbox> {
        self.mark_about("taskIds", task_ids, |row| row.task_id.as_ref())
            .await
    }

    /// Mark every mention in these chats read (ADEV-1703), by channel. As `mark_tasks_read` does
    /// for a task.
    pub async fn mark_chats_read(&self, channel_ids: &[String]) -> Result<Inbox> {
        self.mark_about("channelIds", channel_ids, |row| {
            row.chat.as_ref().map(|chat| &chat.channel_id)
        })
        .await
    }

    /// Mark the rows whose `about` is one of `subjects`, which the server knows as `field`.
    async fn mark_about(
        &self,
        field: &str,
        subjects: &[String],
        about: impl Fn(&Notification) -> Option<&String>,
    ) -> Result<Inbox> {
        let inbox = self.inbox()?;
        if subjects.is_empty() {
            return Ok(inbox);
        }
        let marked = Pending {
            ids: unread_rows(&inbox)
                .filter(|row| about(row).is_some_and(|id| subjects.contains(id)))
                .map(|row| row.id.clone())
                .collect(),
            through: None,
        };
        let body = json!({ "ids": marked.ids, field: subjects });
        self.mark(marked, body).await
    }

    /// Mark everything read.
    pub async fn mark_all_read(&self) -> Result<Inbox> {
        let inbox = self.inbox()?;
        let marked = Pending {
            // By name too, for a row the server sent without a date.
            ids: unread_rows(&inbox).map(|row| row.id.clone()).collect(),
            through: inbox
                .notifications
                .iter()
                .filter_map(|row| row.created_at)
                .max(),
        };
        self.mark(marked, json!({ "all": true })).await
    }

    /// Kept as pending before it is sent, so an app closed in between still sends it later.
    async fn mark(&self, marked: Pending, body: serde_json::Value) -> Result<Inbox> {
        let now = self.context.clock.now();
        let everything = body.get("all").is_some();
        let mut before = Pending::default();
        let mut inbox = Inbox::default();
        self.context.store.update_metadata(
            &[INBOX_KEY.to_string(), PENDING_KEY.to_string()],
            |values| {
                before = parsed(values.get(PENDING_KEY).cloned().flatten());
                let mut pending = before.clone();
                pending.ids.extend(marked.ids.iter().cloned());
                pending.through = pending.through.max(marked.through);
                inbox = pending.applied_to(parsed(values.get(INBOX_KEY).cloned().flatten()), now);
                values.insert(INBOX_KEY.into(), serde_json::to_string(&inbox).ok());
                values.insert(PENDING_KEY.into(), serde_json::to_string(&pending).ok());
            },
        )?;
        match self.put(body).await {
            Ok(()) => self.update_pending(|pending| {
                if everything {
                    *pending = Pending::default();
                } else {
                    pending.ids.retain(|id| !marked.ids.contains(id));
                }
            })?,
            Err(ServiceError::Api(error)) if error.is_retryable() => {}
            Err(error) => {
                self.update_pending(|pending| *pending = before)?;
                return Err(error);
            }
        }
        Ok(inbox)
    }

    async fn put(&self, body: serde_json::Value) -> Result<()> {
        let request = self
            .context
            .client
            .put(endpoints::NOTIFICATIONS)
            .value(body);
        self.context.client.send(request).await?;
        Ok(())
    }

    fn pending(&self) -> Result<Pending> {
        Ok(parsed(self.context.store.metadata(PENDING_KEY)?))
    }

    fn update_pending(&self, change: impl FnOnce(&mut Pending)) -> Result<()> {
        self.context
            .store
            .update_metadata(&[PENDING_KEY.to_string()], |values| {
                let mut pending: Pending = parsed(values.get(PENDING_KEY).cloned().flatten());
                change(&mut pending);
                let kept = (!pending.is_empty())
                    .then(|| serde_json::to_string(&pending).ok())
                    .flatten();
                values.insert(PENDING_KEY.into(), kept);
            })?;
        Ok(())
    }

    /// Something marked while `sent` was on its way is still to be sent.
    fn forget_if_unchanged(&self, sent: &Pending) -> Result<()> {
        self.update_pending(|pending| {
            if pending == sent {
                *pending = Pending::default();
            }
        })
    }

    fn remember(&self, inbox: &Inbox) -> Result<()> {
        self.context
            .store
            .set_metadata(INBOX_KEY, &serde_json::to_string(inbox).unwrap_or_default())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ApiClient, StubTransport, TransportError};
    use crate::platform::{FixedClock, MemorySecureStore, SESSION_COOKIE_KEY};
    use crate::store::Store;
    use std::sync::Arc;

    fn service(transport: StubTransport) -> (NotificationService, Arc<StubTransport>) {
        let transport = Arc::new(transport);
        let store = Arc::new(Store::in_memory().expect("opens"));
        let context = Context::new(
            Arc::new(ApiClient::new(
                "https://astrid.cc",
                transport.clone(),
                Arc::new(MemorySecureStore::with(
                    SESSION_COOKIE_KEY,
                    "next-auth.session-token=abc",
                )),
            )),
            store,
            Arc::new(FixedClock::parsed("2026-09-07T12:00:00Z")),
        );
        (NotificationService::new(context), transport)
    }

    fn inbox_json() -> serde_json::Value {
        json!({
            "notifications": [
                { "id": "n1", "kind": "assigned", "taskId": "t1", "readAt": null,
                  "createdAt": "2026-09-07T11:00:00Z",
                  "task": { "id": "t1", "identifier": "AST-142", "title": "Book flights", "completed": false } },
                { "id": "n2", "kind": "mentioned", "taskId": "t2", "readAt": "2026-09-06T09:00:00Z",
                  "createdAt": "2026-09-06T08:00:00Z",
                  "task": { "id": "t2", "title": "Write it up", "completed": true } },
                { "id": "n3", "kind": "something_newer", "taskId": null, "readAt": null }
            ],
            "unreadCount": 2
        })
    }

    #[tokio::test]
    async fn the_inbox_is_kept_and_read_back_from_the_cache() {
        let (service, _) =
            service(StubTransport::new().push_json("/api/v1/notifications", 200, inbox_json()));
        assert_eq!(service.inbox().expect("reads"), Inbox::default());

        let fetched = service.refresh().await.expect("refreshes");
        assert_eq!(fetched.notifications.len(), 3);
        assert_eq!(fetched.unread_count, 2);
        assert_eq!(
            fetched.notifications[0]
                .task
                .as_ref()
                .map(|t| t.identifier.as_deref()),
            Some(Some("AST-142"))
        );
        assert_eq!(
            fetched.notifications[2].kind, "something_newer",
            "a kind this build has not heard of still arrives"
        );
        assert_eq!(service.inbox().expect("reads"), fetched);
    }

    /// An inbox saved before the name was kept still reads: its rows are drawn without one.
    #[test]
    fn adev_1407_an_inbox_saved_without_names_still_reads() {
        let (service, _) = service(StubTransport::new());
        let saved = json!({ "notifications": [
            { "id": "n1", "kind": "commented", "actorId": "u2", "createdAt": "2026-09-07T11:00:00Z" }
        ], "unreadCount": 1 });
        service
            .context
            .store
            .set_metadata(INBOX_KEY, &saved.to_string())
            .expect("saves");

        let inbox = service.inbox().expect("reads");
        assert_eq!(inbox.notifications.len(), 1);
        assert_eq!(inbox.unread_count, 1);
    }

    /// The badge clears on the click, and the server hears which rows.
    #[tokio::test]
    async fn marking_read_clears_the_badge_at_once_and_tells_the_server() {
        let (service, transport) = service(
            StubTransport::new()
                .push_json("/api/v1/notifications", 200, inbox_json())
                .push_json("/api/v1/notifications", 200, json!({ "updated": 1 })),
        );
        service.refresh().await.expect("refreshes");

        let after = service.mark_read(&["n1".to_string()]).await.expect("marks");
        assert_eq!(after.unread_count, 1);
        assert!(after.notifications[0].is_read());
        assert!(!after.notifications[2].is_read());

        let put = transport
            .requests()
            .into_iter()
            .find(|r| r.method.as_str() == "PUT")
            .expect("a PUT");
        let body: serde_json::Value =
            serde_json::from_slice(put.body.as_deref().unwrap_or(b"{}")).expect("json");
        assert_eq!(body, json!({ "ids": ["n1"] }));
    }

    /// Two rows about one task and one about another: opening the task clears its two, names them
    /// for a server that does not know `taskIds`, and offline the next refresh still sends them.
    #[tokio::test]
    async fn adev_1698_marking_a_task_read_clears_every_row_about_it() {
        let mut inbox = inbox_json();
        inbox["notifications"][2]["taskId"] = json!("t1");
        inbox["notifications"][1]["readAt"] = json!(null);
        inbox["unreadCount"] = json!(3);
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, inbox.clone())
                .push(ROUTE, Err(TransportError::Timeout))
                .push_json(ROUTE, 200, inbox)
                .push_json(ROUTE, 200, json!({ "updated": 2 })),
        );
        service.refresh().await.expect("refreshes");

        let after = service.mark_tasks_read(&["t1".into()]).await.expect("kept");
        assert_eq!(after.unread_count, 1);
        let unread: Vec<_> = unread_rows(&after).map(|row| row.id.as_str()).collect();
        assert_eq!(unread, ["n2"]);

        assert_eq!(service.refresh().await.expect("refreshes").unread_count, 1);
        assert_eq!(
            puts(&transport),
            [
                json!({ "ids": ["n1", "n3"], "taskIds": ["t1"] }),
                json!({ "ids": ["n1", "n3"] })
            ]
        );
    }

    /// Two mentions in one chat, one in another and a task's row: opening the chat clears its two
    /// and nothing else, and offline the next refresh still sends them.
    #[tokio::test]
    async fn adev_1703_marking_a_chat_read_clears_every_mention_in_it() {
        let mention = |id: &str, channel: &str| {
            json!({ "id": id, "kind": "mentioned", "readAt": null,
                    "chat": { "channelId": channel, "messageId": format!("m-{id}"), "listId": "l1" } })
        };
        let inbox = json!({
            "notifications": [
                mention("n1", "c1"), mention("n2", "c2"), mention("n3", "c1"),
                { "id": "n4", "kind": "commented", "taskId": "c1", "readAt": null }
            ],
            "unreadCount": 4
        });
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, inbox.clone())
                .push(ROUTE, Err(TransportError::Timeout))
                .push_json(ROUTE, 200, inbox)
                .push_json(ROUTE, 200, json!({ "updated": 2 })),
        );
        service.refresh().await.expect("refreshes");

        let after = service.mark_chats_read(&["c1".into()]).await.expect("kept");
        assert_eq!(after.unread_count, 2);
        let unread: Vec<_> = unread_rows(&after).map(|row| row.id.as_str()).collect();
        assert_eq!(unread, ["n2", "n4"]);

        assert_eq!(service.refresh().await.expect("refreshes").unread_count, 2);
        assert_eq!(
            puts(&transport),
            [
                json!({ "ids": ["n1", "n3"], "channelIds": ["c1"] }),
                json!({ "ids": ["n1", "n3"] })
            ]
        );
    }

    #[tokio::test]
    async fn marking_everything_read_says_all() {
        let (service, transport) = service(
            StubTransport::new()
                .push_json("/api/v1/notifications", 200, inbox_json())
                .push_json("/api/v1/notifications", 200, json!({ "updated": 2 })),
        );
        service.refresh().await.expect("refreshes");

        let after = service.mark_all_read().await.expect("marks");
        assert_eq!(after.unread_count, 0);
        let put = transport
            .requests()
            .into_iter()
            .find(|r| r.method.as_str() == "PUT")
            .expect("a PUT");
        let body: serde_json::Value =
            serde_json::from_slice(put.body.as_deref().unwrap_or(b"{}")).expect("json");
        assert_eq!(body, json!({ "all": true }));
    }

    // ── ADEV-1571: marking read with no connection ──────────────────────────────────────────────

    const ROUTE: &str = "/api/v1/notifications";

    /// `inbox_json`, with one more row that the server created at `created_at`.
    fn inbox_with_arrival(created_at: &str, unread_count: usize) -> serde_json::Value {
        let mut inbox = inbox_json();
        inbox["unreadCount"] = json!(unread_count);
        inbox["notifications"].as_array_mut().expect("rows").insert(
            0,
            json!({ "id": "n4", "kind": "commented", "readAt": null, "createdAt": created_at }),
        );
        inbox
    }

    /// What each PUT said, in order.
    fn puts(transport: &StubTransport) -> Vec<serde_json::Value> {
        transport
            .requests()
            .iter()
            .filter(|r| r.method.as_str() == "PUT")
            .map(|r| serde_json::from_slice(r.body.as_deref().unwrap_or(b"{}")).expect("json"))
            .collect()
    }

    /// Airplane mode: the badge clears and stays clear, and the server hears once it is back.
    #[tokio::test]
    async fn adev_1571_mark_all_read_offline_is_kept_and_sent_on_the_next_refresh() {
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, inbox_json())
                .push(ROUTE, Err(TransportError::Unreachable("offline".into())))
                .push_json(ROUTE, 200, inbox_json())
                .push_json(ROUTE, 200, json!({ "updated": 2 }))
                .push_json(ROUTE, 200, inbox_json()),
        );
        service.refresh().await.expect("refreshes");

        let after = service.mark_all_read().await.expect("works offline");
        assert_eq!(after.unread_count, 0);
        assert_eq!(service.inbox().expect("reads").unread_count, 0);

        let back = service.refresh().await.expect("refreshes");
        assert_eq!(back.unread_count, 0, "the server had not heard yet");
        assert!(back.notifications.iter().all(Notification::is_read));
        assert_eq!(service.inbox().expect("reads"), back);
        assert_eq!(
            puts(&transport),
            vec![json!({ "all": true }), json!({ "ids": ["n1", "n3"] })],
            "n3 has no createdAt and is still sent"
        );

        // Heard once is enough: after that the server's word stands.
        assert_eq!(service.refresh().await.expect("refreshes").unread_count, 2);
        assert_eq!(puts(&transport).len(), 2);
    }

    /// The reason this is not replayed as "all": what arrived after the tap was never read.
    #[tokio::test]
    async fn adev_1571_what_arrives_after_an_offline_tap_stays_unread() {
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, inbox_json())
                .push(ROUTE, Err(TransportError::Timeout))
                .push_json(ROUTE, 200, inbox_with_arrival("2026-09-07T13:00:00Z", 3))
                .push_json(ROUTE, 200, json!({ "updated": 2 })),
        );
        service.refresh().await.expect("refreshes");
        service.mark_all_read().await.expect("works offline");

        let back = service.refresh().await.expect("refreshes");
        assert_eq!(back.unread_count, 1);
        assert!(!back.notifications[0].is_read());
        assert_eq!(puts(&transport)[1], json!({ "ids": ["n1", "n3"] }));
    }

    /// The inbox holds more unread rows than a refresh fetches, and nothing newer than the tap.
    #[tokio::test]
    async fn adev_1571_unread_rows_past_the_page_are_marked_too() {
        let mut inbox = inbox_json();
        inbox["unreadCount"] = json!(80);
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, inbox.clone())
                .push(ROUTE, Err(TransportError::Timeout))
                .push_json(ROUTE, 200, inbox)
                .push_json(ROUTE, 200, json!({ "updated": 80 })),
        );
        service.refresh().await.expect("refreshes");
        let after = service.mark_all_read().await.expect("works offline");
        assert_eq!(after.unread_count, 0);

        assert_eq!(service.refresh().await.expect("refreshes").unread_count, 0);
        assert_eq!(puts(&transport)[1], json!({ "all": true }));
    }

    /// More unread rows than a refresh fetches, and one that arrived after the tap: "all" would
    /// take that one too, so the rest are named, a page a pass, until none are left.
    #[tokio::test]
    async fn adev_1571_rows_past_the_page_are_named_when_something_newer_arrived() {
        let unread_page = |ids: &[&str], unread: usize| {
            let mut rows = vec![json!({ "id": "n4", "createdAt": "2026-09-07T13:00:00Z" })];
            rows.extend(
                ids.iter()
                    .map(|id| json!({ "id": id, "createdAt": "2026-08-01T00:00:00Z" })),
            );
            json!({ "notifications": rows, "unreadCount": unread })
        };
        let mut first = inbox_json();
        first["unreadCount"] = json!(5);
        let mut second = inbox_with_arrival("2026-09-07T13:00:00Z", 2);
        second["notifications"][1]["readAt"] = json!("2026-09-07T14:00:00Z");
        second["notifications"][3]["readAt"] = json!("2026-09-07T14:00:00Z");
        let mut third = second.clone();
        third["unreadCount"] = json!(1);
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, first)
                .push(ROUTE, Err(TransportError::Timeout))
                // Back online: six unread, of which the unread page shows all but one.
                .push_json(ROUTE, 200, inbox_with_arrival("2026-09-07T13:00:00Z", 6))
                .push_json(ROUTE, 200, unread_page(&["n1", "old1", "old2"], 6))
                .push_json(ROUTE, 200, json!({ "updated": 4 }))
                .push_json(ROUTE, 200, second)
                .push_json(ROUTE, 200, unread_page(&["old3"], 2))
                .push_json(ROUTE, 200, json!({ "updated": 1 }))
                .push_json(ROUTE, 200, third),
        );
        service.refresh().await.expect("refreshes");
        service.mark_all_read().await.expect("works offline");

        for _ in 0..3 {
            let back = service.refresh().await.expect("refreshes");
            assert_eq!(back.unread_count, 1, "only the new one");
        }
        assert_eq!(
            puts(&transport)[1..],
            [
                json!({ "ids": ["n1", "n3", "old1", "old2"] }),
                json!({ "ids": ["old3"] })
            ]
        );
    }

    /// Two taps offline are both sent, and a refresh that cannot send them keeps them.
    #[tokio::test]
    async fn adev_1571_offline_taps_add_up_and_survive_a_failed_resend() {
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, inbox_json())
                .push(ROUTE, Err(TransportError::Timeout))
                .push_json(ROUTE, 503, json!({ "error": "down" }))
                .push_json(ROUTE, 200, inbox_json())
                .push(ROUTE, Err(TransportError::Timeout))
                .push_json(ROUTE, 200, inbox_json())
                .push_json(ROUTE, 200, json!({ "updated": 2 })),
        );
        service.refresh().await.expect("refreshes");
        let one = service.mark_read(&["n1".into()]).await.expect("offline");
        assert_eq!(one.unread_count, 1);
        let two = service.mark_read(&["n3".into()]).await.expect("offline");
        assert_eq!(two.unread_count, 0);

        for _ in 0..2 {
            assert_eq!(service.refresh().await.expect("refreshes").unread_count, 0);
        }
        let both = json!({ "ids": ["n1", "n3"] });
        assert_eq!(puts(&transport)[2..], [both.clone(), both]);
    }

    /// A refusal is an answer: it is reported, and nothing is left to send again.
    #[tokio::test]
    async fn adev_1571_a_refusal_is_reported_and_not_kept() {
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, inbox_json())
                .push_json(ROUTE, 403, json!({ "error": "no" }))
                .push_json(ROUTE, 200, inbox_json())
                .push(ROUTE, Err(TransportError::Timeout))
                .push_json(ROUTE, 200, inbox_json())
                .push_json(ROUTE, 403, json!({ "error": "no" }))
                .push_json(ROUTE, 200, inbox_json()),
        );
        service.refresh().await.expect("refreshes");
        service.mark_all_read().await.expect_err("refused");
        assert_eq!(service.refresh().await.expect("refreshes").unread_count, 2);
        assert_eq!(puts(&transport).len(), 1, "nothing was kept");

        // Kept offline, then refused when sent: the badge is the server's again.
        service.mark_all_read().await.expect("works offline");
        assert_eq!(service.refresh().await.expect("refreshes").unread_count, 2);
        assert_eq!(service.refresh().await.expect("refreshes").unread_count, 2);
        assert_eq!(puts(&transport).len(), 3);
    }

    /// Signing out clears the store; the next person's inbox is not marked by the last one's tap.
    #[tokio::test]
    async fn adev_1571_signing_out_forgets_what_was_not_sent() {
        let (service, transport) = service(
            StubTransport::new()
                .push_json(ROUTE, 200, inbox_json())
                .push(ROUTE, Err(TransportError::Timeout))
                .push_json(ROUTE, 200, inbox_json()),
        );
        service.refresh().await.expect("refreshes");
        service.mark_all_read().await.expect("works offline");
        service.context.store.clear().expect("clears");

        assert_eq!(service.refresh().await.expect("refreshes").unread_count, 2);
        assert_eq!(puts(&transport).len(), 1);
    }
}
