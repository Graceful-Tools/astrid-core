//! The comment bar's attach menu: which entries sit under the paperclip, and in what order
//! (ADEV-755, from ADEV-747).
//!
//! Every client hardcoded the menu — iOS in three views (Ask for a decision, From Camera, From
//! Documents, From Photos), web in `RichTextInput.tsx` (Ask for a decision, Attach file), Windows
//! with a string of its own — so the order could drift, and did. The clients now ask the core and
//! draw what comes back; they keep only the actions the ids name.
//!
//! - **Ids are stable**: `decision`, `camera`, `documents`, `photos`, `file`. A client maps each to
//!   its own action and icon.
//! - **Ask for a decision comes first, and only on a task's comments.** A decision is a question
//!   about a task, so list chat has none.
//! - **A platform with a photo library splits its attachments** into `documents` then `photos`
//!   (iOS); one without has the single `file` entry (web, desktop). Never both.
//! - **`camera` comes before them, and only where the device has one.**
//!
//! The words are string-catalog keys ([`keys`]); the clients say them.

use serde::{Deserialize, Serialize};

/// Where the comment bar is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// The comments under a task.
    TaskComment,
    /// A list's chat.
    ListChat,
}

/// What the platform can do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    /// The device has a camera the app may open.
    #[serde(default)]
    pub camera: bool,
    /// The platform has a photo library apart from its files (iOS).
    #[serde(default)]
    pub photo_library: bool,
}

/// One entry of the menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: &'static str,
    pub label_key: &'static str,
}

const DECISION: Entry = Entry {
    id: "decision",
    label_key: "comment_attach.decision",
};
const CAMERA: Entry = Entry {
    id: "camera",
    label_key: "comment_attach.camera",
};
const DOCUMENTS: Entry = Entry {
    id: "documents",
    label_key: "comment_attach.documents",
};
const PHOTOS: Entry = Entry {
    id: "photos",
    label_key: "comment_attach.photos",
};
const FILE: Entry = Entry {
    id: "file",
    label_key: "comment_attach.file",
};

/// Every key the menu asks a client to say.
pub fn keys() -> Vec<&'static str> {
    [DECISION, CAMERA, DOCUMENTS, PHOTOS, FILE]
        .iter()
        .map(|entry| entry.label_key)
        .collect()
}

/// The entries under the paperclip, in order.
pub fn menu(surface: Surface, capabilities: Capabilities) -> Vec<Entry> {
    let mut entries = Vec::new();
    if surface == Surface::TaskComment {
        entries.push(DECISION);
    }
    if capabilities.camera {
        entries.push(CAMERA);
    }
    if capabilities.photo_library {
        entries.push(DOCUMENTS);
        entries.push(PHOTOS);
    } else {
        entries.push(FILE);
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(surface: Surface, camera: bool, photo_library: bool) -> Vec<&'static str> {
        menu(
            surface,
            Capabilities {
                camera,
                photo_library,
            },
        )
        .iter()
        .map(|entry| entry.id)
        .collect()
    }

    #[test]
    fn ios_task_comment_is_decision_camera_documents_photos_adev_755() {
        assert_eq!(
            ids(Surface::TaskComment, true, true),
            ["decision", "camera", "documents", "photos"]
        );
    }

    #[test]
    fn web_task_comment_is_decision_then_file_adev_755() {
        assert_eq!(
            ids(Surface::TaskComment, false, false),
            ["decision", "file"]
        );
    }

    #[test]
    fn list_chat_has_no_decision_adev_755() {
        assert_eq!(
            ids(Surface::ListChat, true, true),
            ["camera", "documents", "photos"]
        );
        assert_eq!(ids(Surface::ListChat, false, false), ["file"]);
    }

    #[test]
    fn a_device_without_a_camera_has_none_adev_755() {
        assert_eq!(
            ids(Surface::TaskComment, false, true),
            ["decision", "documents", "photos"]
        );
    }

    #[test]
    fn every_entry_has_a_catalog_key_adev_755() {
        assert_eq!(keys().len(), 5);
        assert!(keys().iter().all(|key| key.starts_with("comment_attach.")));
    }
}
