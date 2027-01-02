//! List chat.
//!
//! Ported from `astrid-ios/Astrid App/Core/Services/ChatService.swift`.
//!
//! A message typed offline takes its place in the transcript immediately and stays where it was
//! typed. That ordering is the whole reason the optimistic message keeps a `created_at` from the
//! moment it was written rather than from when it was delivered: a message that jumps to the
//! bottom of a conversation when the network comes back reads as a different message.

use astrid_rules::astrid_reply::{self, Responder};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Context, Result};
use crate::api::endpoints;
use crate::model::{
    date, ChatChannel, ChatMessage, CommentType, Privacy, SecureFile, TaskList, User,
};
use crate::outbox::{self, journal, kind};

/// How many messages a page asks for — the Apple apps' size, and the web's.
pub const PAGE_SIZE: u32 = 50;

/// A message to send, beyond its words.
#[derive(Debug, Default, Clone)]
pub struct Outgoing<'a> {
    pub content: &'a str,
    pub message_type: CommentType,
    /// The file it carries, already queued — see [`crate::services::AttachmentService::queue_as`].
    pub file: Option<&'a SecureFile>,
    pub reply_to_id: Option<&'a str>,
    pub author_id: Option<&'a str>,
    /// The id a shell already drew the message under. A temporary one becomes the message's id
    /// until the server answers; anything else is ignored and one is minted.
    pub id: Option<&'a str>,
    /// Have the delivery ask for Astrid's reply, if the server is the one to answer. None leaves
    /// asking to the shell.
    pub ask_astrid: Option<AskAstrid>,
}

/// What this device can do about answering as Astrid itself: `astridReply`'s inputs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AskAstrid {
    /// The person chose the on-device model as their assistant. Absent is no.
    #[serde(default)]
    pub on_device_chosen: bool,
    /// The on-device model can run here. Absent is no.
    #[serde(default)]
    pub on_device_available: bool,
}

/// A message just sent and, when it was sent with [`Outgoing::ask_astrid`], who answers it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    #[serde(flatten)]
    pub message: ChatMessage,
    /// `astridReply`'s answer, the one the question was queued by. A shell acts on this and does
    /// not ask the rule again: it may not hold the accounts the answer was made from, and two
    /// answers that differ are two replies, or none (ADEV-1562).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub astrid_reply: Option<astrid_reply::Reply>,
}

pub struct ChatService {
    context: Context,
}

impl ChatService {
    pub fn new(context: Context) -> Self {
        ChatService { context }
    }

    pub fn channels(&self) -> Result<Vec<ChatChannel>> {
        Ok(self.context.store.channels()?)
    }

    /// The channel for a list, if one has been fetched.
    pub fn channel_for_list(&self, list_id: &str) -> Result<Option<ChatChannel>> {
        Ok(self
            .context
            .store
            .channels()?
            .into_iter()
            .find(|channel| channel.list_id.as_deref() == Some(list_id)))
    }

    /// The cached channel for a virtual list (My Tasks), by its key.
    pub fn channel_for_virtual_key(&self, key: &str) -> Result<Option<ChatChannel>> {
        Ok(self
            .context
            .store
            .channels()?
            .into_iter()
            .find(|channel| channel.virtual_key.as_deref() == Some(key)))
    }

    pub fn messages(&self, channel_id: &str) -> Result<Vec<ChatMessage>> {
        Ok(self.context.store.messages_in_channel(channel_id)?)
    }

    /// Send a message. It is in the transcript before this returns, at the moment it was typed.
    pub fn send(
        &self,
        channel_id: &str,
        content: &str,
        author_id: Option<&str>,
        reply_to_id: Option<&str>,
    ) -> Result<ChatMessage> {
        let sent = self.send_as(
            channel_id,
            Outgoing {
                content,
                author_id,
                reply_to_id,
                ..Outgoing::default()
            },
        )?;
        Ok(sent.message)
    }

    /// [`Self::send`], with everything a message can carry: a type, a file, the id a shell drew it
    /// under.
    pub fn send_as(&self, channel_id: &str, message: Outgoing<'_>) -> Result<Sent> {
        let now = self.context.clock.now();
        let temp_id = message
            .id
            .filter(|id| crate::model::is_temp_id(id))
            .map(str::to_string)
            .unwrap_or_else(outbox::new_temp_id);

        let optimistic: ChatMessage = serde_json::from_value(json!({
            "id": temp_id,
            "channelId": channel_id,
            "content": message.content,
            "type": message.message_type,
            "authorId": message.author_id,
            "replyToId": message.reply_to_id,
            "clientRequestId": temp_id,
            "createdAt": date::format(now),
            // On the optimistic message so the picture is in the transcript the moment it is sent.
            "secureFiles": message.file.map(std::slice::from_ref),
        }))
        .expect("a message built from known fields always decodes");
        self.context
            .store
            .upsert_messages(std::slice::from_ref(&optimistic))?;

        let entry = outbox::build(
            kind::SEND_CHAT_MESSAGE,
            json!({
                "channelId": channel_id,
                "body": {
                    "content": message.content,
                    "type": message.message_type,
                    "fileId": message.file.map(|file| file.id.clone()),
                    "replyToId": message.reply_to_id,
                }
            }),
            &temp_id,
            now,
        )
        .for_temp_id(&temp_id);
        let mut entries = vec![entry];
        let astrid_reply = message
            .ask_astrid
            .map(|device| self.who_answers(channel_id, &message, device, &temp_id))
            .transpose()?;
        // The request for her reply follows the message out, when the server is the one to answer
        // (ADEV-1301). Asking needs the id the server gives the message, so it cannot be done until
        // the message is delivered — which may be on another launch. Journaled with the message, it
        // is not lost with the app. Naming the message by its temporary id is what makes it wait
        // (`outbox::scheduler`); an explicit dependency would strand a retry once the delivered
        // message's own entry is pruned.
        if let Some(reply) = &astrid_reply {
            if reply.responder == Responder::Server {
                entries.push(question_entry(channel_id, &temp_id, &reply.prompt, now));
            }
        }
        journal::enqueue_all(&self.context.store, &entries)?;

        Ok(Sent {
            message: optimistic,
            astrid_reply,
        })
    }

    /// Who answers `message`, from what this device holds of the conversation.
    fn who_answers(
        &self,
        channel_id: &str,
        message: &Outgoing<'_>,
        device: AskAstrid,
        temp_id: &str,
    ) -> Result<astrid_reply::Reply> {
        let channel = self
            .channels()?
            .into_iter()
            .find(|channel| channel.id == channel_id);
        let is_my_tasks = channel
            .as_ref()
            .and_then(|channel| channel.virtual_key.as_deref())
            .is_some_and(|key| key.ends_with(":my-tasks"));
        // The rule reads "no list" as My Tasks, where everything is hers. A conversation this
        // device cannot place is not that, so it is named by its channel: she is asked there only
        // when she is mentioned or is answered.
        let list = match channel
            .as_ref()
            .and_then(|channel| channel.list_id.as_deref())
        {
            Some(id) => self.context.store.list(id)?,
            None => None,
        };
        let list_id = (!is_my_tasks).then(|| {
            channel
                .and_then(|channel| channel.list_id)
                .unwrap_or_else(|| channel_id.to_string())
        });
        Ok(astrid_reply::reply(&astrid_reply::Message {
            content: message.content.to_string(),
            list_id,
            list: list.map(|list| self.audience(list)).transpose()?,
            previous: self.said_before(channel_id, message.reply_to_id, temp_id)?,
            on_device_chosen: device.on_device_chosen,
            on_device_available: device.on_device_available,
        }))
    }

    /// Who is in a list's conversation. A cached member may carry no account, so whether it is an
    /// agent is looked up.
    fn audience(&self, list: TaskList) -> Result<astrid_reply::Audience> {
        let members = list
            .list_members
            .into_iter()
            .flatten()
            .map(|member| {
                Ok(astrid_reply::AudienceMember {
                    user: self.speaker(member.user, Some(&member.user_id))?,
                    user_id: member.user_id,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(astrid_reply::Audience {
            owner_id: list.owner_id.or_else(|| list.owner.map(|owner| owner.id)),
            privacy: list.privacy.map(|privacy| {
                match privacy {
                    Privacy::Private => "PRIVATE",
                    Privacy::Shared => "SHARED",
                    Privacy::Public => "PUBLIC",
                }
                .to_string()
            }),
            public_list_type: list.public_list_type,
            list_members: Some(members),
        })
    }

    /// What a message answers: the one it replies to, or else the newest before it.
    fn said_before(
        &self,
        channel_id: &str,
        reply_to_id: Option<&str>,
        temp_id: &str,
    ) -> Result<Option<astrid_reply::Said>> {
        let said = self
            .messages(channel_id)?
            .into_iter()
            .rfind(|message| match reply_to_id {
                Some(id) => message.id == id,
                None => message.id != temp_id,
            });
        let Some(said) = said else {
            return Ok(None);
        };
        Ok(Some(astrid_reply::Said {
            author: self.speaker(said.author, said.author_id.as_deref())?,
            content: said.content,
            client_request_id: said.client_request_id,
        }))
    }

    /// An account as `astridReply` reads it: the one the record carries when that says what kind it
    /// is, or else the one this device holds under `id`.
    fn speaker(
        &self,
        carried: Option<User>,
        id: Option<&str>,
    ) -> Result<Option<astrid_reply::Speaker>> {
        let user = match (carried, id) {
            (Some(user), _) if user.is_ai_agent.is_some() => Some(user),
            (_, Some(id)) => self.context.store.user(id)?,
            _ => None,
        };
        Ok(user.map(|user| astrid_reply::Speaker {
            is_ai_agent: user.is_ai_agent,
            ai_agent_type: user.ai_agent_type,
        }))
    }

    /// The channel for a list — or, with `virtual_key`, for a virtual list such as My Tasks —
    /// from the cache, else asked of the server, which creates it on first use.
    pub async fn resolve_channel(
        &self,
        list_id: Option<&str>,
        virtual_key: Option<&str>,
    ) -> Result<ChatChannel> {
        let cached = self.context.store.channels()?.into_iter().find(|channel| {
            match (list_id, virtual_key) {
                (_, Some(key)) => channel.virtual_key.as_deref() == Some(key),
                (Some(list_id), None) => channel.list_id.as_deref() == Some(list_id),
                (None, None) => false,
            }
        });
        if let Some(channel) = cached {
            return Ok(channel);
        }
        let body = match virtual_key {
            Some(key) => json!({ "virtualKey": key }),
            None => json!({ "listId": list_id }),
        };
        let request = self
            .context
            .client
            .post(endpoints::CHAT_CHANNELS)
            .value(body);
        let value = self.context.client.send(request).await?;
        let channel: ChatChannel =
            serde_json::from_value(value.get("channel").cloned().unwrap_or(value))
                .map_err(|error| crate::api::ApiError::Decode(error.to_string()))?;
        self.context
            .store
            .upsert_channels(std::slice::from_ref(&channel))?;
        Ok(channel)
    }

    /// Fetch a page of a channel's history — the newest, or the one before `before` — into the
    /// cache. Answers whether there is more before it.
    ///
    /// The page is authoritative only for the stretch of time it covers, so only there does a
    /// cached message it did not return count as deleted: see [`stale_ids`].
    pub async fn load_messages(
        &self,
        channel_id: &str,
        before: Option<Timestamp>,
        limit: Option<u32>,
    ) -> Result<bool> {
        // Only what was held before asking can be missing from the answer because it was deleted.
        let held_before = self.context.store.messages_in_channel(channel_id)?;
        let request = self
            .context
            .client
            .get(endpoints::channel_messages(channel_id))
            .query("limit", Some(limit.unwrap_or(PAGE_SIZE).to_string()))
            .query("before", before.map(date::format));
        let value = self.context.client.send(request).await?;
        let has_more = value
            .get("hasMore")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let page: Vec<ChatMessage> = crate::model::lenient(
            value
                .get(endpoints::envelope::MESSAGES)
                .cloned()
                .unwrap_or_default(),
        )
        .into_items();
        let window = Window {
            covers_whole_channel: before.is_none() && !has_more,
            ..Window::of(&page)
        };
        let stale = stale_ids(&window, &held_before);
        self.context.store.upsert_messages(&page)?;
        for id in stale {
            self.context.store.delete_message(&id)?;
        }
        Ok(has_more)
    }

    /// Take a message out of this device's transcript. Chat has no delete on the server; this is
    /// the Apple apps' local hide. A message still waiting to be sent is not sent.
    pub fn forget(&self, message_id: &str) -> Result<()> {
        if crate::model::is_temp_id(message_id) {
            let entries = journal::all(&self.context.store)?;
            for entry in &entries {
                if entry.kind == kind::SEND_CHAT_MESSAGE
                    && entry.temp_id.as_deref() == Some(message_id)
                    // Claimed between the look and the delete — already on its way: it lands, and
                    // taking it out of the transcript now would only make it reappear.
                    && !journal::remove_if_pending(&self.context.store, &entry.id)?
                {
                    return Ok(());
                }
            }
            // And what was going to be asked about it.
            for entry in entries.iter().filter(|entry| {
                entry.kind == kind::REQUEST_ASTRID_RESPONSE
                    && entry.payload["body"]["message_id"] == message_id
            }) {
                journal::remove_if_pending(&self.context.store, &entry.id)?;
            }
        }
        self.context.store.delete_message(message_id)?;
        Ok(())
    }

    /// Post, as the agent, an answer this device produced itself — the on-device model's. Online:
    /// an answer that arrives an hour late answers a conversation that has moved on.
    pub async fn post_agent_response(&self, channel_id: &str, content: &str) -> Result<()> {
        let request = self
            .context
            .client
            .post(endpoints::channel_agent_response(channel_id))
            .value(json!({ "content": content }));
        self.context.client.send(request).await?;
        Ok(())
    }

    /// Ask the server to answer as Astrid, when this device cannot (task 9dce4c73). `message_id`
    /// is what the server dedupes on, so a retry does not produce two replies.
    ///
    /// A temporary id is all a shell has straight after a send, and the server knows no message by
    /// it (ADEV-1303). That question is queued, once, and goes out with the server's id.
    pub async fn request_astrid_response(
        &self,
        channel_id: &str,
        message_id: Option<&str>,
        content: &str,
    ) -> Result<()> {
        if let Some(temp_id) = message_id.filter(|id| crate::model::is_temp_id(id)) {
            let entry = question_entry(channel_id, temp_id, content, self.context.clock.now());
            let store = &self.context.store;
            if !journal::holds(store, &entry.kind, &entry.client_request_id)? {
                journal::enqueue(store, &entry)?;
            }
            return Ok(());
        }
        let request = self
            .context
            .client
            .post(endpoints::channel_astrid_response(channel_id))
            .value(json!({ "message_id": message_id, "content": content }));
        self.context.client.send(request).await?;
        Ok(())
    }

    /// What this person's own computer is doing with their messages (web ADEV-1284).
    pub async fn computer(&self, channel_id: Option<&str>) -> Result<ComputerStatus> {
        let request = self
            .context
            .client
            .get(endpoints::CHAT_COMPUTER)
            .query("channelId", channel_id.map(str::to_string));
        let value = match self.context.client.send(request).await {
            // A server from before the choice: nobody's computer answers there.
            Err(error) if error.status() == Some(404) => return Ok(ComputerStatus::default()),
            answer => answer?,
        };
        let answer: ComputerAnswer = serde_json::from_value(value)
            .map_err(|error| crate::api::ApiError::Decode(error.to_string()))?;
        Ok(answer.into())
    }

    /// Whether anything in this channel is still waiting to be delivered. What the "sending…"
    /// state in the transcript is drawn from.
    pub fn has_pending(&self, channel_id: &str) -> Result<bool> {
        Ok(self
            .messages(channel_id)?
            .iter()
            .any(ChatMessage::is_pending))
    }
}

/// "I run it" for Messages, as a conversation and the settings row draw it (ADEV-1286).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputerStatus {
    /// The person chose "I run it".
    pub enabled: bool,
    /// `service` when this server's organization runs the assistant for everyone, so there is no
    /// choice to make (ADEV-1388). Absent on every other server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered_by: Option<String>,
    pub computer: Computer,
    /// The one line to draw, or none when nothing is open.
    pub status: Option<OpenMessage>,
}

/// The person's computer. `last_seen_at` is null until one has checked in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Computer {
    pub online: bool,
    pub last_seen_at: Option<String>,
    pub name: Option<String>,
    /// The agent it answers with: `claude`, `copilot` or `codex`. Null until it has said one, and
    /// on a server from before the field (ADEV-1762).
    pub harness: Option<String>,
}

/// Where a message is while the sender's own computer answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenMessage {
    /// `waiting`, `working` or `offline`.
    pub state: String,
    /// Who is answering, as "{name} is working…" says it.
    #[serde(default)]
    pub agent_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComputerAnswer {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    answered_by: Option<String>,
    #[serde(default)]
    computer: Computer,
    #[serde(default)]
    requests: Vec<OpenMessage>,
}

impl From<ComputerAnswer> for ComputerStatus {
    /// One state for the conversation, as on web (`useChatComputer`): working if any message is
    /// being worked on, else the oldest open one's.
    fn from(answer: ComputerAnswer) -> Self {
        let mut open = answer.requests;
        let shown = open
            .iter()
            .position(|message| message.state == "working")
            .unwrap_or(0);
        ComputerStatus {
            enabled: answer.enabled,
            answered_by: answer.answered_by,
            computer: answer.computer,
            status: (shown < open.len()).then(|| open.swap_remove(shown)),
        }
    }
}

/// The journal's request for Astrid's reply to the message this device still knows as `temp_id`.
fn question_entry(channel_id: &str, temp_id: &str, prompt: &str, now: Timestamp) -> outbox::Entry {
    outbox::build(
        kind::REQUEST_ASTRID_RESPONSE,
        json!({
            "channelId": channel_id,
            "body": { "message_id": temp_id, "content": prompt },
        }),
        &format!("astrid-reply:{temp_id}"),
        now,
    )
}

/// The stretch of a channel's history one fetched page can speak for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    pub ids: std::collections::HashSet<String>,
    pub oldest: Option<Timestamp>,
    /// Both bounds matter: an older page sits entirely below what is cached, and a lower bound
    /// alone would let it prune everything above it — including a message the stream delivered
    /// mid-fetch.
    pub newest: Option<Timestamp>,
    /// The first page with nothing behind it: the whole channel, where absence anywhere is
    /// evidence of deletion.
    pub covers_whole_channel: bool,
}

impl Window {
    pub fn of(page: &[ChatMessage]) -> Window {
        Window {
            ids: page.iter().map(|message| message.id.clone()).collect(),
            oldest: page.iter().filter_map(|message| message.created_at).min(),
            newest: page.iter().filter_map(|message| message.created_at).max(),
            covers_whole_channel: false,
        }
    }
}

/// Cached messages a fetched page shows the server no longer has (Apple AITD-354).
///
/// Chat is paged, so the comment rule — absent means deleted — would wipe every cached message
/// older than the newest fifty on each refresh. A message goes only when it has been delivered
/// (never an unsent one), the page did not return it, and it falls inside the page's window —
/// or the page is the whole channel. One with no timestamp cannot be placed, so it goes only then.
pub fn stale_ids(window: &Window, cached: &[ChatMessage]) -> Vec<String> {
    if !window.covers_whole_channel && window.oldest.is_none() {
        // An empty page past the beginning says nothing about what came before it.
        return Vec::new();
    }
    cached
        .iter()
        .filter(|message| !message.is_pending() && !window.ids.contains(&message.id))
        .filter(|message| {
            window.covers_whole_channel
                || matches!(
                    (window.oldest, window.newest, message.created_at),
                    (Some(oldest), Some(newest), Some(created)) if created >= oldest && created <= newest
                )
        })
        .map(|message| message.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ApiClient, StubTransport};
    use crate::platform::{FixedClock, MemorySecureStore};
    use crate::store::Store;
    use std::sync::Arc;

    struct Fixture {
        service: ChatService,
        store: Arc<Store>,
        clock: Arc<FixedClock>,
        sent: Arc<std::sync::Mutex<Vec<crate::api::HttpRequest>>>,
    }

    impl Fixture {
        /// Every request made, as `METHOD url body`.
        fn requests(&self) -> Vec<String> {
            self.sent
                .lock()
                .expect("not poisoned")
                .iter()
                .map(|request| {
                    let body = request
                        .body
                        .as_ref()
                        .map(|body| String::from_utf8_lossy(body).to_string())
                        .unwrap_or_default();
                    format!("{:?} {} {}", request.method, request.url, body)
                })
                .collect()
        }

        fn ids(&self, channel_id: &str) -> Vec<String> {
            self.service
                .messages(channel_id)
                .expect("reads")
                .into_iter()
                .map(|message| message.id)
                .collect()
        }

        fn cache(&self, messages: serde_json::Value) {
            let messages: Vec<ChatMessage> = serde_json::from_value(messages).expect("decodes");
            self.store.upsert_messages(&messages).expect("stores");
        }
    }

    fn fixture(transport: StubTransport) -> Fixture {
        let sent = transport.recorded.clone();
        let store = Arc::new(Store::in_memory().expect("opens"));
        let clock = Arc::new(FixedClock::parsed("2026-09-07T12:00:00Z"));
        let context = Context::new(
            Arc::new(ApiClient::new(
                "https://astrid.cc",
                Arc::new(transport),
                Arc::new(MemorySecureStore::new()),
            )),
            store.clone(),
            clock.clone(),
        );
        Fixture {
            service: context.chat(),
            store,
            clock,
            sent,
        }
    }

    #[test]
    fn a_message_appears_in_the_transcript_before_it_is_sent() {
        let fixture = fixture(StubTransport::new());
        let sent = fixture
            .service
            .send("c1", "on my way", Some("u1"), None)
            .expect("sends");

        assert!(sent.is_pending());
        assert_eq!(fixture.service.messages("c1").expect("reads").len(), 1);
        assert!(fixture.service.has_pending("c1").expect("reads"));

        let entries = journal::all(&fixture.store).expect("reads");
        assert_eq!(entries[0].kind, kind::SEND_CHAT_MESSAGE);
        assert_eq!(entries[0].payload["channelId"], "c1");
    }

    /// A message that jumps to the bottom when the network returns reads as a different message.
    /// It is timestamped when it was typed, not when it was delivered.
    #[test]
    fn an_offline_message_keeps_the_place_it_was_typed_in() {
        let fixture = fixture(StubTransport::new());
        let queued = fixture
            .service
            .send("c1", "typed first", Some("u1"), None)
            .expect("sends");
        assert_eq!(
            queued.created_at,
            Some(date::parse("2026-09-07T12:00:00Z").expect("an instant"))
        );

        // A message that arrives from the server later, timestamped later, sorts after it.
        fixture.clock.advance(jiff::SignedDuration::from_mins(5));
        let arrived: ChatMessage = serde_json::from_value(json!({
            "id": "m2", "channelId": "c1", "content": "arrived second",
            "createdAt": "2026-09-07T12:05:00Z"
        }))
        .expect("decodes");
        fixture
            .store
            .upsert_messages(std::slice::from_ref(&arrived))
            .expect("stores");

        let contents: Vec<String> = fixture
            .service
            .messages("c1")
            .expect("reads")
            .into_iter()
            .map(|message| message.content)
            .collect();
        assert_eq!(contents, vec!["typed first", "arrived second"]);
    }

    #[test]
    fn the_servers_copy_replaces_the_message_it_echoes() {
        let fixture = fixture(StubTransport::new());
        let sent = fixture
            .service
            .send("c1", "on my way", Some("u1"), None)
            .expect("sends");
        let echoed: ChatMessage = serde_json::from_value(json!({
            "id": "m1", "channelId": "c1", "content": "on my way",
            "clientRequestId": sent.client_request_id, "createdAt": "2026-09-07T12:00:01Z"
        }))
        .expect("decodes");
        fixture
            .store
            .upsert_messages(std::slice::from_ref(&echoed))
            .expect("stores");

        let ids: Vec<String> = fixture
            .service
            .messages("c1")
            .expect("reads")
            .into_iter()
            .map(|message| message.id)
            .collect();
        assert_eq!(ids, vec!["m1"]);
        // And whatever still names the optimistic id — a reply to it — finds the real one.
        assert_eq!(fixture.store.resolve_id(&sent.id).expect("resolves"), "m1");
    }

    // ── What the Apple apps' chat needed ────────────────────────────────────────────────────

    #[tokio::test]
    async fn a_channel_is_resolved_from_the_cache_before_the_server() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/chat/channels",
            200,
            json!({ "channel": { "id": "c9", "listId": "l1" } }),
        ));
        let first = fixture
            .service
            .resolve_channel(Some("l1"), None)
            .await
            .expect("resolves");
        let again = fixture
            .service
            .resolve_channel(Some("l1"), None)
            .await
            .expect("resolves from the cache");
        assert_eq!((first.id.as_str(), again.id.as_str()), ("c9", "c9"));
        let requests = fixture.requests();
        assert_eq!(requests.len(), 1, "{requests:?}");
        assert!(requests[0].contains(r#""listId":"l1""#), "{requests:?}");
    }

    /// My Tasks has no list row: its channel is named by a virtual key.
    #[tokio::test]
    async fn a_virtual_lists_channel_is_resolved_by_its_key() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/chat/channels",
            200,
            json!({ "channel": { "id": "c7", "virtualKey": "virtual-chat:u1:my-tasks" } }),
        ));
        let channel = fixture
            .service
            .resolve_channel(None, Some("virtual-chat:u1:my-tasks"))
            .await
            .expect("resolves");
        assert_eq!(channel.id, "c7");
        assert!(fixture.requests()[0].contains(r#""virtualKey":"virtual-chat:u1:my-tasks""#));
    }

    #[tokio::test]
    async fn the_newest_page_is_fetched_and_says_whether_there_is_more() {
        let fixture = fixture(StubTransport::new().push_json(
            "/messages",
            200,
            json!({ "messages": [
                { "id": "m1", "channelId": "c1", "content": "hi", "createdAt": "2026-09-07T11:00:00Z" }
            ], "hasMore": true, "nextCursor": "2026-09-07T11:00:00Z" }),
        ));
        let more = fixture
            .service
            .load_messages("c1", None, None)
            .await
            .expect("loads");
        assert!(more);
        assert_eq!(fixture.ids("c1"), vec!["m1"]);
        assert!(fixture.requests()[0].contains("limit=50"));
    }

    /// Paging back names the oldest message the device holds, in the wire's date format.
    #[tokio::test]
    async fn an_older_page_is_asked_for_by_its_cursor() {
        let fixture = fixture(StubTransport::new().push_json(
            "/messages",
            200,
            json!({ "messages": [], "hasMore": false }),
        ));
        let before = date::parse("2026-09-07T11:00:00Z").expect("an instant");
        fixture
            .service
            .load_messages("c1", Some(before), Some(20))
            .await
            .expect("loads");
        let request = &fixture.requests()[0];
        assert!(request.contains("limit=20"), "{request}");
        assert!(
            request.contains("before=2026-09-07T11%3A00%3A00"),
            "{request}"
        );
    }

    /// Inside the page's window the server is right; outside it, nothing is known. An unsent
    /// message is never taken (AITD-354).
    #[tokio::test]
    async fn a_page_prunes_only_what_it_can_speak_for() {
        let fixture = fixture(StubTransport::new().push_json(
            "/messages",
            200,
            json!({ "messages": [
                { "id": "m2", "channelId": "c1", "createdAt": "2026-09-07T10:00:00Z" },
                { "id": "m4", "channelId": "c1", "createdAt": "2026-09-07T12:00:00Z" }
            ], "hasMore": true }),
        ));
        fixture.cache(json!([
            { "id": "m1", "channelId": "c1", "createdAt": "2026-09-07T09:00:00Z" },
            { "id": "m3", "channelId": "c1", "createdAt": "2026-09-07T11:00:00Z" },
            { "id": "m5", "channelId": "c1", "createdAt": "2026-09-07T13:00:00Z" },
            { "id": "temp_x", "channelId": "c1", "createdAt": "2026-09-07T11:30:00Z" }
        ]));
        fixture
            .service
            .load_messages("c1", None, None)
            .await
            .expect("loads");
        // m3 was deleted on the server; m1 is older history, m5 arrived mid-fetch.
        assert_eq!(fixture.ids("c1"), vec!["m1", "m2", "temp_x", "m4", "m5"]);
    }

    #[tokio::test]
    async fn the_whole_channel_prunes_everything_it_does_not_hold() {
        let fixture = fixture(StubTransport::new().push_json(
            "/messages",
            200,
            json!({ "messages": [], "hasMore": false }),
        ));
        fixture.cache(json!([
            { "id": "m1", "channelId": "c1", "createdAt": "2026-09-07T09:00:00Z" },
            { "id": "m2", "channelId": "c1" }
        ]));
        fixture
            .service
            .load_messages("c1", None, None)
            .await
            .expect("loads");
        assert!(fixture.ids("c1").is_empty());
    }

    /// A picture sent in chat is in the transcript at once, under the id its thumbnail was drawn
    /// with, and its send names the file so the journal can swap in the real id.
    #[test]
    fn a_message_carries_its_file_type_and_row_id() {
        let fixture = fixture(StubTransport::new());
        let file = SecureFile {
            id: "temp_file".into(),
            name: "photo.jpg".into(),
            size: 3,
            mime_type: "image/jpeg".into(),
        };
        let sent = fixture
            .service
            .send_as(
                "c1",
                Outgoing {
                    content: "",
                    message_type: CommentType::Attachment,
                    file: Some(&file),
                    id: Some("temp_row"),
                    ..Outgoing::default()
                },
            )
            .expect("sends")
            .message;
        assert_eq!(sent.id, "temp_row");
        assert_eq!(
            sent.secure_files.as_deref(),
            Some(std::slice::from_ref(&file))
        );
        let entry = &journal::all(&fixture.store).expect("reads")[0];
        assert_eq!(entry.payload["body"]["fileId"], "temp_file");
        assert_eq!(entry.payload["body"]["type"], "ATTACHMENT");
        assert_eq!(entry.client_request_id, "temp_row");
    }

    /// Chat has no server delete: forgetting is local. A message not yet sent is not sent.
    #[test]
    fn forgetting_an_unsent_message_withdraws_it() {
        let fixture = fixture(StubTransport::new());
        let sent = fixture
            .service
            .send("c1", "oops", None, None)
            .expect("sends");
        fixture.service.forget(&sent.id).expect("forgets");
        assert!(fixture.ids("c1").is_empty());
        assert!(journal::all(&fixture.store).expect("reads").is_empty());
    }

    #[tokio::test]
    async fn astrid_is_asked_to_answer_with_the_message_it_answers() {
        let fixture = fixture(StubTransport::new().push_json(
            "/astrid-response",
            200,
            json!({ "message": {} }),
        ));
        fixture
            .service
            .request_astrid_response("c1", Some("m1"), "@astrid hi")
            .await
            .expect("asks");
        let request = &fixture.requests()[0];
        assert!(request.contains("/api/v1/chat/channels/c1/astrid-response"));
        assert!(request.contains(r#""message_id":"m1""#), "{request}");
    }
}
