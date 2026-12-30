//! Who answers a chat message as Astrid (ADEV-1292).
//!
//! The message POST does not start her reply: the client that sent the message asks for it. When to
//! ask was decided in Swift on iOS and the Mac and again in TypeScript on web, and not at all on
//! Android and Windows. It began as iOS's rule (`OnDeviceAstrid.swift`, `isAddressed` and
//! `responder`), which was the first two of these; Jon asked for the next two (ADEV-1557):
//!
//! - **She is mentioned** — `@[Astrid]` or `@[astrid]`: the message is hers, in any conversation.
//! - **My Tasks**: everything said there is said to her, whoever else it mentions.
//! - **A list with one person in it**: there is nobody else to be talking to. Agents are not people.
//! - **Straight after a question of hers**, in any list: it is the answer.
//! - **Anywhere else** it is not hers.
//!
//! The third and fourth do not hold for a message that mentions somebody else. It is said to them,
//! and a mentioned agent answers for itself, so she would be a second answer.
//!
//! A message that is hers is answered on this device when the on-device model is the chosen
//! assistant and can run, and by the server otherwise: the server is the fallback, never the first
//! choice. A message that is nothing but mentions leaves nothing to answer, so nobody is asked.
//!
//! `nobody` and `server` are separate answers on purpose. When they shared one "no", a person with
//! a server-side assistant got silence (task 9dce4c73).

use serde::{Deserialize, Serialize};

/// A message that was just sent, and what this device can do about it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// The message as sent, its `@[Name](id)` mentions included.
    pub content: String,
    /// The list whose conversation it is. My Tasks is absent, `my-tasks` or `virtual:my-tasks`.
    #[serde(default)]
    pub list_id: Option<String>,
    /// That list, for who is in its conversation. Absent when the client does not hold it, which
    /// is never taken for a list of one.
    #[serde(default)]
    pub list: Option<Audience>,
    /// The message this one replies to, or else the one just before it in the conversation.
    #[serde(default)]
    pub previous: Option<Said>,
    /// The person chose the on-device model as their assistant. Absent (or unknown, when the
    /// settings could not be read) is no: the server knows, so it is asked.
    #[serde(default)]
    pub on_device_chosen: bool,
    /// The on-device model can run here.
    #[serde(default)]
    pub on_device_available: bool,
}

/// Who can read a list's conversation: the part of the list's wire shape that says so. The people of
/// its project are not in it, because the server lets only the list's own members read its messages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Audience {
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub privacy: Option<String>,
    #[serde(default)]
    pub public_list_type: Option<String>,
    #[serde(default)]
    pub list_members: Option<Vec<AudienceMember>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AudienceMember {
    pub user_id: String,
    /// Absent, the member is taken for a person: staying quiet is the safe mistake.
    #[serde(default)]
    pub user: Option<Speaker>,
}

/// An account, as far as telling a person from an agent, and Astrid from the others.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Speaker {
    #[serde(default, rename = "isAIAgent")]
    pub is_ai_agent: Option<bool>,
    #[serde(default, rename = "aiAgentType")]
    pub ai_agent_type: Option<String>,
}

/// A message already in the conversation, in its wire shape.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Said {
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub client_request_id: Option<String>,
    #[serde(default)]
    pub author: Option<Speaker>,
}

/// What the server puts before the message's id in the `clientRequestId` of the reply to it. A reply
/// a person's own computer wrote is signed by the program that ran, so this is what says it is hers.
const REPLY_REQUEST_PREFIX: &str = "astrid-reply:";

/// Who answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Responder {
    /// The model on this device; the client posts what it says.
    OnDevice,
    /// The server, asked with `requestAstridResponse`.
    Server,
    /// Not hers to answer.
    Nobody,
}

/// Who answers, and what they are asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub responder: Responder,
    /// The message with its mentions taken out, as a person would read it. Empty for `nobody`.
    pub prompt: String,
}

/// Who answers `message`, and with what question.
pub fn reply(message: &Message) -> Reply {
    let prompt = if is_hers(message) {
        without_mentions(&message.content)
    } else {
        String::new()
    };
    let responder = if prompt.is_empty() {
        Responder::Nobody
    } else if message.on_device_chosen && message.on_device_available {
        Responder::OnDevice
    } else {
        Responder::Server
    };
    Reply { responder, prompt }
}

fn is_hers(message: &Message) -> bool {
    let mentioned = ["@[Astrid]", "@[astrid]"]
        .iter()
        .any(|mention| message.content.contains(mention));
    let in_my_tasks = match message.list_id.as_deref() {
        None | Some("my-tasks") => true,
        Some(id) => id == crate::filters::my_tasks::VIRTUAL_ID,
    };
    if mentioned || in_my_tasks {
        return true;
    }
    let only_person = message.list.as_ref().and_then(only_person);
    let for_somebody_else = mentioned_ids(&message.content).any(|id| Some(id) != only_person);
    !for_somebody_else
        && (only_person.is_some() || message.previous.as_ref().is_some_and(is_her_question))
}

/// The one person in the list's conversation, when there is exactly one.
fn only_person(list: &Audience) -> Option<&str> {
    // Anyone may write in a public collaborative list, whoever its members are.
    if list.privacy.as_deref() == Some("PUBLIC")
        && list.public_list_type.as_deref() == Some("collaborative")
    {
        return None;
    }
    let owner = list.owner_id.as_deref().filter(|id| !id.is_empty())?;
    let agent = |member: &AudienceMember| {
        let user = member.user.as_ref();
        user.and_then(|user| user.is_ai_agent) == Some(true)
    };
    let somebody_else = list
        .list_members
        .iter()
        .flatten()
        .any(|member| member.user_id != owner && !agent(member));
    (!somebody_else).then_some(owner)
}

fn is_her_question(said: &Said) -> bool {
    let by_her = said.author.as_ref().is_some_and(|author| {
        author.is_ai_agent == Some(true)
            && matches!(
                author.ai_agent_type.as_deref(),
                Some("astrid" | "astrid_agent")
            )
    });
    let for_her = said
        .client_request_id
        .as_deref()
        .is_some_and(|id| id.starts_with(REPLY_REQUEST_PREFIX));
    (by_her || for_her) && asks(&said.content)
}

/// Whether `text` asks something: a question mark that ends a sentence, so not one inside a link.
/// She often says how to answer after asking, so it need not be the last sentence.
fn asks(text: &str) -> bool {
    text.char_indices().any(|(at, mark)| match mark {
        '？' | '؟' => true,
        '?' => text[at + 1..]
            .trim_start_matches(['?', '!', '*', '_', '`', '"', '\'', '”', '’', '»', ')', ']'])
            .chars()
            .next()
            .is_none_or(char::is_whitespace),
        _ => false,
    })
}

/// The ids `content` mentions, in order.
fn mentioned_ids(content: &str) -> impl Iterator<Item = &str> {
    content.match_indices("@[").filter_map(|(at, _)| {
        let mention = &content[at..];
        let mention = &mention[..mention_length(mention)?];
        let (_, id) = mention.split_once("](")?;
        id.strip_suffix(')')
    })
}

/// `content` without its `@[Name](id)` mentions, trimmed: iOS's `plainMessage`, whose pattern is
/// `@\[[^\]]+\]\([^)]+\)`. List and task references stay, because they are part of the question.
fn without_mentions(content: &str) -> String {
    let mut plain = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(at) = rest.find("@[") {
        plain.push_str(&rest[..at]);
        let from_mention = &rest[at..];
        match mention_length(from_mention) {
            Some(length) => rest = &from_mention[length..],
            None => {
                plain.push('@');
                rest = &from_mention[1..];
            }
        }
    }
    plain.push_str(rest);
    plain.trim().to_string()
}

/// The byte length of the whole mention `text` starts with, or none when it only looks like one.
fn mention_length(text: &str) -> Option<usize> {
    let after_open = text.strip_prefix("@[")?;
    let (name, after_name) = after_open.split_once(']')?;
    let (id, after_id) = after_name.strip_prefix('(')?.split_once(')')?;
    (!name.is_empty() && !id.is_empty()).then_some(text.len() - after_id.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_mark_asks_only_at_the_end_of_a_sentence_adev_1557() {
        for (text, question) in [
            ("Add it?", true),
            ("**Add it?**", true),
            ("Add it? Say yes and I will.", true),
            ("Really?!", true),
            ("Add it?\n\n- Plank", true),
            ("追加しますか？はい、と返信", true),
            ("هل أضيفها؟", true),
            ("Done.", false),
            ("https://example.com/?q=1", false),
            ("", false),
        ] {
            assert_eq!(asks(text), question, "{text:?}");
        }
    }

    #[test]
    fn mentions_are_taken_out_and_the_rest_is_kept_adev_1292() {
        for (content, plain) in [
            ("@[Astrid](user-123) what is due?", "what is due?"),
            ("  @[Astrid](u1) ping @[Bob](u2)  ", "ping"),
            ("@[Astrid](u1)", ""),
            ("@[Astrid](u1) sort #[Home](l1)", "sort #[Home](l1)"),
            // Not mentions, so they are the person's own words.
            ("@[Astrid] hi", "@[Astrid] hi"),
            ("@[](u1) hi", "@[](u1) hi"),
            ("@[Ann]() hi", "@[Ann]() hi"),
            ("@[@[Zoë](u1) hi", "hi"),
            ("@[é @[", "@[é @["),
        ] {
            assert_eq!(without_mentions(content), plain, "{content:?}");
        }
    }
}
