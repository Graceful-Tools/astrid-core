//! What a comment draws: its text, its files, or nothing at all.
//!
//! Ports `MacCommentBubble` from `astrid-ios/Astrid Mac/Views/MacCommentAttachments.swift`
//! (AITD-304), whose header explains the bug it was written for and why the rules are pure.
//!
//! ## Attachments reach a task through comments
//!
//! There is no "attach to task" endpoint: a file is uploaded and the id it comes back with is
//! carried by a comment. So a file somebody attached lives on the *comment*, and a screen that
//! draws only `comment.content` shows an empty row where a screenshot should be.
//!
//! That is how this was reported on the Mac — "attaching is broken (not attaching)". It was
//! attaching. "Never uploaded" and "uploaded, never drawn" are the same picture from the outside,
//! which is the reason the empty-bubble decision is a rule with a test rather than a line in a
//! view.
//!
//! The task-level Attachments section is no help either. It lists the files on the task, and one
//! that arrived on a comment hangs off the comment.

use serde::Serialize;

use crate::model::{Comment, SecureFile};

/// One comment, ready to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct CommentRow {
    pub id: String,
    pub content: String,
    pub created_at: Option<String>,
    /// Who wrote it, or `None` for one the server authored.
    pub author_name: Option<String>,
    /// The author's id, photo and initials, for the face beside the bubble (iOS's comment thread,
    /// AATD-53).
    pub author_id: Option<String>,
    pub author_image: Option<String>,
    pub author_initials: Option<String>,
    /// Whether an AI agent wrote it — a reply that also ends that agent's "is thinking..." (AATD-53).
    pub author_is_agent: bool,
    /// Still in the Outbox. Not an error — the same meaning it has in a chat transcript.
    pub is_pending: bool,
    /// Whether to draw a text bubble at all.
    pub shows_text: bool,
    /// The files this comment carries.
    pub files: Vec<FileRow>,
    /// Which side of the thread it sits on.
    ///
    /// A chat transcript is unreadable without it: every bubble on the same side is one voice, and
    /// a thread drawn all on one side says the other person never replied.
    pub is_mine: bool,
    /// Nobody wrote it — the server did. Drawn as a centred note rather than as either voice.
    pub is_system: bool,
    /// Whether the reader may edit it: the `commentAccess` answer (ADEV-1075). False from
    /// [`rows`], which is pure; filled in afterwards, as [`with_local_paths`] fills the paths.
    pub can_edit: bool,
    /// Whether the reader may delete it: the author, the task's creator and assignee, and anyone
    /// who manages a list the task is on. False from [`rows`] until filled in.
    pub can_delete: bool,
    /// The comment this one answers, when it answers one (task 97c817dd).
    pub parent_id: Option<String>,
    /// Drawn nested under its parent. False for a reply whose parent is not in the thread, which
    /// is then an ordinary comment rather than an indent under nothing.
    pub is_reply: bool,
    /// Which side a reply is set in from: the parent author's, as the web does it — replies to
    /// my comment step in from the right, replies to yours from the left.
    pub indent_right: bool,
    /// The text as the web draws it — through the same markdown a description gets, so a
    /// mention is a pill and `**bold**` is bold (task 3271a0c5). Empty when there is no text.
    ///
    /// Absent without the `markdown` feature, along with [`rows`], which is the only thing that
    /// fills it: the browser build has no renderer to fill it with (task 4d05306d). The
    /// predicates below stay — see the feature's comment in `Cargo.toml`.
    #[cfg(feature = "markdown")]
    pub blocks: Vec<crate::markdown::Block>,
}

/// One file on a comment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FileRow {
    pub id: String,
    pub name: String,
    pub size: i64,
    pub mime_type: String,
    /// Whether it is drawn in the comment or offered as a chip to open.
    pub renders_inline: bool,
    /// Where its bytes are on this machine, when they are already here.
    ///
    /// `None` is not an error — it means "not fetched yet", and the chip is what a screen draws
    /// until they are. Filled in by [`with_local_paths`] rather than by [`rows`], which stays a
    /// pure function of the comments.
    pub local_path: Option<String>,
}

/// The files a comment carries.
pub fn files_of(comment: &Comment) -> Vec<&SecureFile> {
    comment.secure_files.iter().flatten().collect()
}

/// A run of repeated completions folded into one line, as iOS's CompletionStreak (AATD-53):
/// three or more consecutive server notes that the task was marked complete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Streak {
    /// The comments it stands for, in order; the first is where it is drawn.
    pub ids: Vec<String>,
    pub count: usize,
    /// Days from the first to the last, in the reader's calendar, at least 1; `None` without dates.
    pub span_days: Option<i64>,
    pub dates: Vec<String>,
}

/// iOS's `CompletionStreak.marker`: what a server-written completion note says.
const COMPLETION_MARKER: &str = "marked this as complete";
const MINIMUM_RUN: usize = 3;

/// Runs of completion notes among the rows, in the order the rows are drawn.
pub fn streaks(rows: &[CommentRow], offset: jiff::tz::Offset) -> Vec<Streak> {
    let is_completion =
        |row: &CommentRow| row.is_system && row.content.to_lowercase().contains(COMPLETION_MARKER);
    let mut out = Vec::new();
    let mut run: Vec<&CommentRow> = Vec::new();
    let mut flush = |run: &mut Vec<&CommentRow>| {
        if run.len() >= MINIMUM_RUN {
            let days: Vec<jiff::civil::Date> = run
                .iter()
                .filter_map(|row| row.created_at.as_deref())
                .filter_map(crate::model::date::parse)
                .map(|at| offset.to_datetime(at).date())
                .collect();
            let span_days = match (days.iter().min(), days.iter().max()) {
                (Some(first), Some(last)) => Some(i64::from((*last - *first).get_days()).max(1)),
                _ => None,
            };
            out.push(Streak {
                ids: run.iter().map(|row| row.id.clone()).collect(),
                count: run.len(),
                span_days,
                dates: run
                    .iter()
                    .filter_map(|row| row.created_at.clone())
                    .collect(),
            });
        }
        run.clear();
    };
    for row in rows {
        if is_completion(row) {
            run.push(row);
        } else {
            flush(&mut run);
        }
    }
    flush(&mut run);
    out
}

/// Whether there is a caption to draw.
///
/// A caption-less attachment comment gets **no** text bubble. An empty bubble beside a photo reads
/// as a failed post, and an empty bubble on its own is exactly what the bug looked like.
pub fn shows_text(content: &str) -> bool {
    !content.trim().is_empty()
}

/// Nothing to draw at all — neither text nor a file.
pub fn is_empty(comment: &Comment) -> bool {
    !shows_text(&comment.content) && files_of(comment).is_empty()
}

/// Whether a file is drawn where it sits, or offered as something to open.
///
/// Images are shown; documents, video and audio are a chip. Guessing wider would trade a chip that
/// says what it is for a grey box that does not.
pub fn renders_inline(mime_type: &str) -> bool {
    mime_type.to_ascii_lowercase().starts_with("image/")
}

/// Project a task's comments.
///
/// A comment with neither text nor files is dropped rather than drawn as an empty row — see
/// [`is_empty`]. That is the one this module exists for.
///
/// Replies are nested (task 97c817dd). The server answers a flat list in which a reply is a
/// comment with `parentCommentId`, and the web nests them itself; so does this, putting each
/// reply right after its parent, in the order the replies were written. A reply whose parent is
/// not in the thread — deleted, or beyond the page — is drawn as an ordinary comment rather than
/// as an indent under nothing.
///
/// Needs the `markdown` feature: it renders each comment's text. The browser build has neither
/// (task 4d05306d) — it draws its own transcript and asks this module only the predicates.
#[cfg(feature = "markdown")]
pub fn rows(
    comments: &[Comment],
    me: Option<&str>,
    identifiers: &crate::identifier::LinkContext,
) -> Vec<CommentRow> {
    let drawable: Vec<&Comment> = comments
        .iter()
        .filter(|comment| !is_empty(comment))
        .collect();
    let has = |id: &str| drawable.iter().any(|comment| comment.id == id);
    let is_top_level = |comment: &Comment| {
        comment
            .parent_comment_id
            .as_deref()
            .map(|parent| !has(parent))
            .unwrap_or(true)
    };

    let mut rows = Vec::with_capacity(drawable.len());
    for parent in drawable.iter().filter(|comment| is_top_level(comment)) {
        rows.push(row(parent, me, None, identifiers));
        let parent_is_mine = me.is_some() && parent.author_id.as_deref() == me;
        for reply in drawable
            .iter()
            .filter(|comment| comment.parent_comment_id.as_deref() == Some(parent.id.as_str()))
        {
            rows.push(row(
                reply,
                me,
                Some((&parent.id, parent_is_mine)),
                identifiers,
            ));
        }
    }
    rows
}

/// One row. `under` is the parent it nests beneath, and whether that parent is mine.
#[cfg(feature = "markdown")]
fn row(
    comment: &Comment,
    me: Option<&str>,
    under: Option<(&String, bool)>,
    identifiers: &crate::identifier::LinkContext,
) -> CommentRow {
    CommentRow {
        id: comment.id.clone(),
        content: comment.content.clone(),
        created_at: comment.created_at.map(crate::model::date::format),
        // A GitHub commenter with no Astrid account is named by login (AITD-517).
        author_name: comment
            .author
            .as_ref()
            .map(|author| author.display_name().to_string())
            .or_else(|| remote_name(comment)),
        author_id: comment.author_id.clone(),
        author_image: comment
            .author
            .as_ref()
            .and_then(|author| author.image.clone()),
        author_initials: comment
            .author
            .as_ref()
            .map(|author| author.initials())
            .or_else(|| {
                comment
                    .remote_author_login
                    .as_deref()
                    .and_then(|login| login.chars().next())
                    .map(|first| first.to_uppercase().collect())
            }),
        author_is_agent: comment
            .author
            .as_ref()
            .is_some_and(|author| author.is_agent()),
        is_pending: crate::model::is_temp_id(&comment.id),
        shows_text: shows_text(&comment.content),
        // Signed out, nothing is mine. Comparing `None == None` would otherwise put every
        // system comment on the reader's own side.
        is_mine: me.is_some() && comment.author_id.as_deref() == me,
        is_system: comment.is_system(),
        can_edit: false,
        can_delete: false,
        parent_id: under.map(|(parent, _)| parent.clone()),
        is_reply: under.is_some(),
        indent_right: under
            .map(|(_, parent_is_mine)| parent_is_mine)
            .unwrap_or(false),
        blocks: if shows_text(&comment.content) {
            // A task id in a comment is a link (task 5f3453e2). What `identifiers` holds decides
            // whether any of them are: the reader's own board keys, and the board this task is on.
            crate::markdown::render_with_identifiers(&comment.content, identifiers)
        } else {
            Vec::new()
        },
        files: files_of(comment)
            .into_iter()
            .map(|file| FileRow {
                id: file.id.clone(),
                name: file.name.clone(),
                size: file.size,
                mime_type: file.mime_type.clone(),
                renders_inline: renders_inline(&file.mime_type),
                // Filled in afterwards: where the bytes are is a question about this machine,
                // and this function is a question about the comments.
                local_path: None,
            })
            .collect(),
    }
}

/// `@login` for a GitHub commenter with no Astrid account (AITD-517).
#[cfg(feature = "markdown")]
fn remote_name(comment: &Comment) -> Option<String> {
    comment
        .remote_author_login
        .as_deref()
        .map(|login| format!("@{login}"))
}

/// Say what `me` may do with each comment (ADEV-1075), from the rule in
/// [`crate::comment_permissions`]. Signed out (`None`), nothing is allowed.
///
/// Split from [`rows`] for the same reason as [`with_local_paths`]: the projection stays a pure
/// function of the comments, and the browser build, which lacks `markdown`, never sees it.
pub fn with_access(
    rows: &mut [CommentRow],
    me: Option<&str>,
    task: &crate::comment_permissions::CommentTask,
) {
    for row in rows.iter_mut() {
        let access =
            me.map(|me| crate::comment_permissions::access(me, row.author_id.as_deref(), task));
        row.can_edit = access.is_some_and(|access| access.can_edit);
        row.can_delete = access.is_some_and(|access| access.can_delete);
    }
}

/// Say where each file's bytes already are, for the ones that are here.
///
/// Split from [`rows`] so the projection stays pure: which comments draw, and how, is a rule with
/// tests; where a file landed on this disk is not. `resolve` is given a file id and answers with a
/// path when the bytes are in hand — see `AttachmentService::local_path`.
///
/// Only the files that would be drawn are asked about. A resolver call for a PDF that renders as a
/// chip either way is work done to change nothing.
pub fn with_local_paths(rows: &mut [CommentRow], resolve: impl Fn(&str) -> Option<String>) {
    for row in rows.iter_mut() {
        for file in row.files.iter_mut().filter(|file| file.renders_inline) {
            file.local_path = resolve(&file.id);
        }
    }
}

// Every test here goes through [`rows`], including the ones about `shows_text` and `is_empty`:
// what this module is for is which comments draw and how, and that is a question about a
// projection. So they go where [`rows`] goes (task 4d05306d). The browser build's side of the
// feature is covered by `tests/browser_build.rs`, through the door, which is the only way it is
// reached there anyway.
#[cfg(all(test, feature = "markdown"))]
mod tests {

    /// AATD-53: three or more completions in a row fold into one streak, as iOS draws them.
    #[test]
    fn aatd_53_repeated_completions_fold_into_a_streak() {
        let note = |id: &str, at: &str| -> Comment {
            serde_json::from_value(serde_json::json!({
                "id": id, "content": "Jon marked this as complete", "type": "TEXT", "taskId": "t1",
                "createdAt": at
            }))
            .expect("decodes")
        };
        let said: Comment = serde_json::from_value(serde_json::json!({
            "id": "c9", "content": "Nice", "type": "TEXT", "taskId": "t1", "authorId": "me"
        }))
        .expect("decodes");
        let comments = vec![
            note("a", "2026-10-01T09:00:00Z"),
            note("b", "2026-10-03T09:00:00Z"),
            note("c", "2026-10-08T09:00:00Z"),
            said,
            note("d", "2026-10-09T09:00:00Z"),
        ];
        let rows = rows(&comments, Some("me"));
        let streaks = streaks(&rows, jiff::tz::Offset::UTC);
        assert_eq!(streaks.len(), 1, "a lone completion stays a note");
        assert_eq!(streaks[0].ids, vec!["a", "b", "c"]);
        assert_eq!(streaks[0].count, 3);
        assert_eq!(streaks[0].span_days, Some(7));
    }

    /// AITD-517: a comment someone made on github.com, by a login with no Astrid account, arrives
    /// with no author but a `remoteAuthorLogin`. It is a person talking, not the server: drawn as
    /// a bubble named `@login`, and never folded into a completion streak.
    #[test]
    fn aitd_517_a_github_commenter_without_an_account_is_a_person_not_the_system() {
        let remote = |id: &str| -> Comment {
            serde_json::from_value(serde_json::json!({
                "id": id, "content": "octocat marked this as complete", "type": "TEXT",
                "taskId": "t1", "authorId": null, "author": null,
                "remoteAuthorLogin": "octocat", "remoteNodeId": "IC_kwDO123"
            }))
            .expect("decodes")
        };
        let comments = vec![remote("a"), remote("b"), remote("c")];
        assert_eq!(comments[0].remote_author_login.as_deref(), Some("octocat"));
        let round_trip: Comment =
            serde_json::from_value(serde_json::to_value(&comments[0]).expect("encodes"))
                .expect("decodes");
        assert_eq!(round_trip, comments[0], "the cache keeps the login");
        let rows = rows(&comments, Some("me"));
        assert!(!rows[0].is_system);
        assert!(!rows[0].is_mine);
        assert_eq!(rows[0].author_name.as_deref(), Some("@octocat"));
        assert_eq!(rows[0].author_initials.as_deref(), Some("O"));
        let utc = jiff::tz::Offset::UTC;
        assert!(
            streaks(&rows, utc).is_empty(),
            "a person's words never fold"
        );
    }

    /// AATD-53: a comment row carries its author's face — id, photo, initials — for the avatar
    /// iOS draws beside each bubble.
    #[test]
    fn aatd_53_a_row_carries_its_authors_face() {
        let comment: Comment = serde_json::from_value(serde_json::json!({
            "id": "c1", "content": "Done", "type": "TEXT", "taskId": "t1", "authorId": "u2",
            "author": { "id": "u2", "name": "Ada Lovelace", "image": "https://example.com/ada.png" }
        }))
        .expect("decodes");
        let rows = rows(&[comment], Some("me"));
        assert_eq!(rows[0].author_id.as_deref(), Some("u2"));
        assert_eq!(
            rows[0].author_image.as_deref(),
            Some("https://example.com/ada.png")
        );
        assert_eq!(rows[0].author_initials.as_deref(), Some("AL"));
    }

    use super::*;
    use serde_json::json;

    fn comment(value: serde_json::Value) -> Comment {
        serde_json::from_value(value).expect("a comment")
    }

    /// Nearly every test here is about WHICH comments draw and how they nest, not about task ids
    /// in their text, so they project with no visible project keys — the context in which nothing
    /// autolinks. The tests that are about ids call [`super::rows`] with a real one.
    fn rows(comments: &[Comment], me: Option<&str>) -> Vec<CommentRow> {
        super::rows(comments, me, &crate::identifier::LinkContext::default())
    }

    fn a_file(mime: &str) -> serde_json::Value {
        json!({ "id": "f1", "originalName": "shot.png", "fileSize": 1024, "mimeType": mime })
    }

    /// A reply draws under the comment it answers, set in from the parent author's side, in the
    /// order it was written — and never as a top-level comment with no sign of what it answers
    /// (task 97c817dd).
    #[test]
    fn replies_nest_under_their_parent_on_the_parent_author_s_side_task_97c817dd() {
        let rows = rows(
            &[
                comment(json!({ "id": "c1", "content": "first", "authorId": "me" })),
                comment(
                    json!({ "id": "r2", "content": "later reply to c1", "authorId": "dana", "parentCommentId": "c1", "createdAt": "2026-09-07T12:05:00Z" }),
                ),
                comment(json!({ "id": "c3", "content": "second", "authorId": "dana" })),
                comment(
                    json!({ "id": "r1", "content": "first reply to c1", "authorId": "me", "parentCommentId": "c1", "createdAt": "2026-09-07T12:01:00Z" }),
                ),
                comment(
                    json!({ "id": "r3", "content": "reply to c3", "authorId": "me", "parentCommentId": "c3" }),
                ),
            ],
            Some("me"),
        );

        let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["c1", "r2", "r1", "c3", "r3"],
            "each reply follows its parent, in the order given"
        );
        assert!(!rows[0].is_reply);
        assert!(rows[1].is_reply);
        assert_eq!(rows[1].parent_id.as_deref(), Some("c1"));
        assert!(
            rows[1].indent_right,
            "c1 is mine, so its replies step in from the right"
        );
        assert!(
            !rows[4].indent_right,
            "c3 is Dana's, so its replies step in from the left"
        );
        assert!(
            !rows[1].is_mine && rows[2].is_mine,
            "a reply keeps its own author's side"
        );
    }

    /// A mention typed on any client draws as a pill here, because a comment's text goes through
    /// the same markdown a description does (task 3271a0c5).
    #[test]
    fn a_comment_s_text_is_rendered_as_blocks_with_its_pills() {
        let rows = rows(
            &[comment(
                json!({ "id": "c1", "content": "ask @[Astrid](ai-agent-astrid) about #[Health](l1)" }),
            )],
            None,
        );
        assert_eq!(rows[0].blocks.len(), 1);
        let crate::markdown::Block::Paragraph { inlines } = &rows[0].blocks[0] else {
            panic!("a paragraph");
        };
        assert!(inlines.iter().any(|inline| matches!(
            inline,
            crate::markdown::Inline::Reference { reference: crate::markdown::ReferenceKind::User, id, .. } if id == "ai-agent-astrid"
        )));
        assert!(inlines.iter().any(|inline| matches!(
            inline,
            crate::markdown::Inline::Reference { reference: crate::markdown::ReferenceKind::List, id, .. } if id == "l1"
        )));
    }

    /// A reply whose parent is not in the thread is an ordinary comment, not an indent under
    /// nothing.
    #[test]
    fn a_reply_without_its_parent_is_drawn_as_a_comment() {
        let rows = rows(
            &[comment(
                json!({ "id": "r1", "content": "orphan", "parentCommentId": "gone" }),
            )],
            None,
        );
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].is_reply);
        assert!(rows[0].parent_id.is_none());
    }

    /// An empty reply is dropped like an empty comment, and takes no place under its parent.
    #[test]
    fn an_empty_reply_is_not_drawn() {
        let rows = rows(
            &[
                comment(json!({ "id": "c1", "content": "first" })),
                comment(json!({ "id": "r1", "content": "  ", "parentCommentId": "c1" })),
            ],
            None,
        );
        assert_eq!(rows.len(), 1);
    }

    /// The bug in one test: a file posted with no caption was an empty row, and an empty row is
    /// what "it did not attach" looks like.
    #[test]
    fn a_file_posted_without_a_caption_draws_the_file_and_no_text() {
        let rows = rows(
            &[comment(json!({
                "id": "c1",
                "content": "",
                "secureFiles": [a_file("image/png")],
            }))],
            None,
        );

        assert_eq!(rows.len(), 1);
        assert!(!rows[0].shows_text, "no empty bubble beside the picture");
        assert_eq!(rows[0].files.len(), 1);
        assert_eq!(rows[0].files[0].name, "shot.png");
    }

    #[test]
    fn a_caption_and_a_file_draw_both() {
        let rows = rows(
            &[comment(json!({
                "id": "c1",
                "content": "here it is",
                "secureFiles": [a_file("image/png")],
            }))],
            None,
        );

        assert!(rows[0].shows_text);
        assert_eq!(rows[0].files.len(), 1);
    }

    /// Whitespace is not a caption. A comment carrying a file and a stray newline would otherwise
    /// draw a bubble with nothing in it.
    #[test]
    fn whitespace_is_not_a_caption() {
        assert!(!shows_text("   \n "));
        assert!(shows_text("x"));
    }

    /// Neither text nor a file is nothing to say. Drawing it puts an empty row in the thread for
    /// something the server sent that this build has no way to show.
    #[test]
    fn a_comment_with_nothing_in_it_is_not_drawn() {
        let rows = rows(
            &[
                comment(json!({ "id": "c1", "content": "" })),
                comment(json!({ "id": "c2", "content": "said something" })),
            ],
            None,
        );

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "c2");
    }

    /// A picture is worth showing; a spreadsheet is worth naming. Guessing wider trades a chip
    /// that says what it is for a grey box that does not.
    #[test]
    fn images_are_drawn_and_everything_else_is_offered() {
        assert!(renders_inline("image/png"));
        assert!(
            renders_inline("IMAGE/JPEG"),
            "the header's case is not ours"
        );
        assert!(!renders_inline("video/quicktime"));
        assert!(!renders_inline("application/pdf"));
        assert!(!renders_inline(""));
    }

    /// A thread drawn all on one side says the other person never replied.
    #[test]
    fn a_comment_sits_on_the_side_of_whoever_wrote_it() {
        let rows = rows(
            &[
                comment(json!({ "id": "c1", "content": "mine", "authorId": "u1" })),
                comment(json!({ "id": "c2", "content": "theirs", "authorId": "u2" })),
                comment(json!({ "id": "c3", "content": "the server's" })),
            ],
            Some("u1"),
        );

        assert!(rows[0].is_mine);
        assert!(!rows[1].is_mine);
        assert!(!rows[2].is_mine, "nobody's is not mine");
        assert!(rows[2].is_system);
        assert!(!rows[0].is_system);
    }

    /// Signed out, nothing is mine. `None == None` would otherwise claim every system comment.
    #[test]
    fn signed_out_nothing_is_mine() {
        let rows = rows(&[comment(json!({ "id": "c1", "content": "x" }))], None);
        assert!(!rows[0].is_mine);
    }

    /// The bug AITD-308 names on the Mac: a screenshot posted from this machine, drawn from bytes
    /// this process wrote itself rather than fetched back.
    #[test]
    fn a_file_whose_bytes_are_in_hand_says_where_they_are() {
        let mut rows = rows(
            &[comment(
                json!({ "id": "c1", "content": "", "secureFiles": [a_file("image/png")] }),
            )],
            None,
        );

        with_local_paths(&mut rows, |id| {
            (id == "f1").then(|| "C:/cache/pending/f1".to_string())
        });

        assert_eq!(
            rows[0].files[0].local_path.as_deref(),
            Some("C:/cache/pending/f1")
        );
    }

    /// Not fetched yet is not an error. The chip is what a screen draws until the bytes arrive.
    #[test]
    fn a_file_that_is_not_here_yet_simply_has_no_path() {
        let mut rows = rows(
            &[comment(
                json!({ "id": "c1", "content": "", "secureFiles": [a_file("image/png")] }),
            )],
            None,
        );

        with_local_paths(&mut rows, |_| None);

        assert!(rows[0].files[0].local_path.is_none());
    }

    /// A chip looks the same whether or not its bytes are here, so asking is work done to change
    /// nothing.
    #[test]
    fn only_the_files_that_would_be_drawn_are_asked_about() {
        let mut rows = rows(
            &[comment(json!({
                "id": "c1",
                "content": "",
                "secureFiles": [a_file("image/png"), a_file("application/pdf")],
            }))],
            None,
        );

        let asked = std::cell::RefCell::new(Vec::new());
        with_local_paths(&mut rows, |id| {
            asked.borrow_mut().push(id.to_string());
            Some("somewhere".to_string())
        });

        assert_eq!(asked.borrow().len(), 1, "the picture, not the document");
        assert!(rows[0].files[0].local_path.is_some());
        assert!(rows[0].files[1].local_path.is_none());
    }

    /// The same meaning it has in a chat transcript: queued, not failed.
    #[test]
    fn a_comment_still_in_the_outbox_says_so() {
        let rows = rows(
            &[comment(json!({ "id": "temp_abc", "content": "just said" }))],
            None,
        );
        assert!(rows[0].is_pending);
    }

    /// A task id in a comment is drawn as a link, so it can be followed rather than retyped
    /// (task 5f3453e2). The rule and the resolving route are the core's; the shell draws the run.
    #[test]
    fn a_task_id_in_a_comment_is_a_link_task_5f3453e2() {
        let projected = super::rows(
            &[comment(
                json!({ "id": "c1", "content": "dup of AWTD-1007" }),
            )],
            None,
            &crate::identifier::LinkContext {
                project_key: None,
                keys: vec!["AWTD".to_string()],
                hidden: Vec::new(),
                origin: "https://astrid.cc".to_string(),
            },
        );
        let Some(crate::markdown::Block::Paragraph { inlines }) = projected[0].blocks.first()
        else {
            panic!("a paragraph: {:?}", projected[0].blocks);
        };
        assert!(
            inlines.iter().any(|inline| matches!(
                inline,
                crate::markdown::Inline::Text { text, link: Some(href), .. }
                    if text == "AWTD-1007" && href == "https://astrid.cc/t/AWTD-1007"
            )),
            "the id should carry its address: {inlines:?}"
        );
    }

    /// And a key the reader has no board for is prose, in a comment as anywhere else — the reason
    /// the context is threaded here rather than assumed.
    #[test]
    fn an_unknown_key_in_a_comment_stays_text_task_5f3453e2() {
        let projected = rows(
            &[comment(json!({ "id": "c1", "content": "encode as UTF-8" }))],
            None,
        );
        let Some(crate::markdown::Block::Paragraph { inlines }) = projected[0].blocks.first()
        else {
            panic!("a paragraph");
        };
        assert!(!inlines
            .iter()
            .any(|inline| matches!(inline, crate::markdown::Inline::Text { link: Some(_), .. })));
    }
}
