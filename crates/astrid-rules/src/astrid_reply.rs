//! Who answers a chat message as Astrid (ADEV-1292).
//!
//! The message POST does not start her reply: the client that sent the message asks for it. When to
//! ask was decided in Swift on iOS and the Mac and again in TypeScript on web, and not at all on
//! Android and Windows. This is iOS's rule (`OnDeviceAstrid.swift`, `isAddressed` and `responder`):
//!
//! - **She is mentioned** — `@[Astrid]` or `@[astrid]`: the message is hers, in any conversation.
//! - **My Tasks**: everything said there is said to her, whoever else it mentions.
//! - **Anywhere else** it is not hers, a list only its owner is in included.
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
    /// The person chose the on-device model as their assistant. Absent (or unknown, when the
    /// settings could not be read) is no: the server knows, so it is asked.
    #[serde(default)]
    pub on_device_chosen: bool,
    /// The on-device model can run here.
    #[serde(default)]
    pub on_device_available: bool,
}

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
    mentioned || in_my_tasks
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
