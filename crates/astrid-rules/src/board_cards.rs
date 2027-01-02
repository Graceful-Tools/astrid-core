//! A board as iOS draws it: which cards sit in a column and in what order, what a column is
//! called, and where a dropped card lands (AITD-461).
//!
//! [`crate::board`] holds the rules the web's fixtures lock — the columns a project has, which
//! one a card is in, what a move writes. iOS draws more than that, and the Apple apps carried it
//! in Swift (`ProjectStatus.swift`: `getProjectBoardColumns`, `boardColumnTasksSorted`,
//! `resolveBoardReorder`). On disagreement the core follows iOS (Jon, 2026-10-03), so this is
//! that Swift, ported, and `docs/CONTRACTS.md` D43–D45 record where it differs from what this
//! crate answered before:
//!
//! - a column's cards are in the order the board list's **list view** draws them
//!   ([`crate::filters::sort_by_setting`]): in a manual order, cards it does not name come last,
//!   newest first (ADEV-1810);
//! - **Done shows recent work only**: the board list's completion filter and recently-completed
//!   window, read the way iOS's board reads them ([`done_shows`]) — newest first by completion,
//!   not in the manual order;
//! - **subtasks are not cards** — they draw inside their parent;
//! - a default column takes its **name and description from a cached status row** when no
//!   rename overrides it ([`columns_with_rows`]);
//! - a **drop** writes the move and the card's new place in the manual order ([`reorder`]).

use jiff::tz::Offset;
use jiff::Timestamp;

use crate::board::{self, BoardColumn, ColumnKind, ColumnMove};
use crate::model::{RecentlyCompletedWindow, Task, TaskList};

/// The board's columns as iOS names them: a rename stored on the board first, then a status row
/// this client still has cached for that role, then the default.
///
/// The rows are gone server-side, but a renamed default was once a PUT on its row, so a cached
/// row still answers for the clients that have one. Only the name and description: the column id
/// is the role whatever is cached, so the board's shape never depends on the cache.
pub fn columns_with_rows(
    custom_states: Option<&serde_json::Value>,
    lists: &[TaskList],
) -> Vec<BoardColumn> {
    let renamed: Vec<String> = board::parse_custom_states(custom_states)
        .into_iter()
        .filter(|state| board::is_default_role(&state.role))
        .map(|state| state.role)
        .collect();
    let rows = status_rows(lists);
    board::columns(custom_states)
        .into_iter()
        .map(|mut column| {
            if column.kind != ColumnKind::Status || !board::is_default_role(&column.id) {
                return column;
            }
            let Some(row) = rows
                .iter()
                .rev()
                .find(|row| row.status_role.as_deref() == Some(column.id.as_str()))
            else {
                return column;
            };
            if !renamed.contains(&column.id) {
                column.name = row.name.clone();
            }
            if let Some(description) = row.status_description.clone().or(row.description.clone()) {
                column.description = description;
            }
            column
        })
        .collect()
}

/// The status rows still cached, in iOS's order (`getProjectStatusLists`): by `statusOrder`, then
/// by name; legacy Inbox and Done rows left out, since the board draws virtual columns for those.
/// When two rows claim a role the last one wins, as iOS's dictionary did — hence the caller's
/// `rev().find`.
fn status_rows(lists: &[TaskList]) -> Vec<&TaskList> {
    let mut rows: Vec<&TaskList> = lists
        .iter()
        .filter(|list| list.is_status_list())
        .filter(|list| {
            let role = list.status_role.as_deref();
            role != Some("done") && role != Some("inbox") && list.status_completed != Some(true)
        })
        .collect();
    rows.sort_by(|a, b| {
        a.status_order
            .unwrap_or(i64::MAX)
            .cmp(&b.status_order.unwrap_or(i64::MAX))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    rows
}

/// Whether a finished card shows in Done, as iOS's board decides it.
///
/// Not the list view's rule ([`crate::filters::recently_completed::should_show_completed`]): the
/// board reads the board list's filter with "no filter" meaning the window, `show` and `all`
/// meaning everything, `hide` meaning nothing, and anything else everything. And it times a card
/// by when it was last touched, never by `completedAt` — iOS hands its window no completion time.
pub fn done_shows(
    filter: Option<&str>,
    updated_at: Option<Timestamp>,
    window: Option<&RecentlyCompletedWindow>,
    now: Timestamp,
    offset: Offset,
) -> bool {
    match filter.unwrap_or("default") {
        "hide" => false,
        "default" => crate::filters::recently_completed::is_recently_completed(
            None, updated_at, window, now, offset,
        ),
        _ => true,
    }
}

/// What the board needs to know about the list it was opened from: the manual order and the Done
/// window. `None` for a board drawn with no list (a project whose list this cache lacks).
#[derive(Debug, Clone, Copy)]
pub struct BoardList<'a> {
    pub manual_order: Option<&'a [String]>,
    pub filter: Option<&'a str>,
    pub window: Option<&'a RecentlyCompletedWindow>,
    /// The period the board's Done header names, when it names one (ADEV-140). It decides Done
    /// in place of `filter` and `window`.
    pub done_since: Option<DoneSince>,
    /// The opened list's own view: its filters and sort (ADEV-695). `None` draws the board as
    /// before, from the manual order alone.
    pub view: Option<BoardView<'a>>,
}

/// The opened list's view as the board reads it (ADEV-695): the list whose priority, assignee, due
/// date, repeating, assigned-by and in-lists filters keep a card, and whose sort orders a column,
/// plus who is looking (the assignee filters are relative to them). Completion is not read from
/// it: Done and its window decide which finished cards show.
#[derive(Debug, Clone, Copy)]
pub struct BoardView<'a> {
    pub list: &'a TaskList,
    pub current_user_id: Option<&'a str>,
}

/// How far back Done reaches when the board's header names a period — "15 ✓ This week" (ADEV-131,
/// ADEV-140). The shell works out when the period starts (its calendar, its first weekday) and
/// the core holds every card finished since then, timed as Done is sorted: `completedAt`, else
/// `updatedAt`. The list's recently-completed window does not apply — it defaults to a day, and
/// capped every period at it, so a week's count read as the last day's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoneSince {
    /// All time: every finished card.
    All,
    /// Every card finished at or after this instant.
    Since(Timestamp),
}

impl DoneSince {
    /// `"all"`, or an RFC 3339 instant; `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        if value == "all" {
            return Some(DoneSince::All);
        }
        value.parse::<Timestamp>().ok().map(DoneSince::Since)
    }

    /// Whether a finished card falls in the period.
    pub fn holds(self, card: &Task) -> bool {
        match self {
            DoneSince::All => true,
            DoneSince::Since(start) => card
                .completed_at
                .or(card.updated_at)
                .is_some_and(|finished| finished >= start),
        }
    }
}

impl<'a> BoardList<'a> {
    pub fn of(list: Option<&'a TaskList>) -> Self {
        BoardList {
            manual_order: list.and_then(|list| list.manual_sort_order.as_deref()),
            filter: list.and_then(|list| list.filter_completion.as_deref()),
            window: list.and_then(|list| list.recently_completed_window.as_ref()),
            done_since: None,
            view: None,
        }
    }

    /// The same arrangement following `list`'s view as `current_user_id` sees it (ADEV-695): a
    /// card shows only if the list view would keep it (completion aside), in the list's sort.
    pub fn with_view(self, list: Option<&'a TaskList>, current_user_id: Option<&'a str>) -> Self {
        BoardList {
            view: list.map(|list| BoardView {
                list,
                current_user_id,
            }),
            ..self
        }
    }

    /// The same arrangement with Done reaching back to `since` (ADEV-140).
    pub fn with_done_since(self, since: Option<DoneSince>) -> Self {
        BoardList {
            done_since: since,
            ..self
        }
    }
}

/// The cards a project's board draws: its domain tasks, top-level only, in iOS's store order.
pub fn cards<'a>(tasks: &'a [Task], lists: &[TaskList], project_id: &str) -> Vec<&'a Task> {
    let mut cards: Vec<&Task> = board::domain_tasks(tasks, lists, project_id)
        .into_iter()
        .filter(|task| task.parent_task_id.is_none())
        .collect();
    cards.sort_by(|a, b| crate::filters::display_order(a, b));
    cards
}

/// The columns whose attention cards float to the top: the Inbox, and Ready, where an agent hands
/// a person a card (ADEV-648; web floats `column.kind === "inbox" || column.id === "ready"`).
fn floats_attention(column: &BoardColumn) -> bool {
    column.kind == ColumnKind::Inbox || column.id == "ready"
}

/// One column's cards, in the order the board shows them (`boardColumnTasksSorted`).
///
/// `cards` is [`cards`]' answer. Done keeps what [`done_shows`] lets through, newest first by when
/// each card was finished (`completedAt`, else `updatedAt`). Every other column is in the order the
/// list view draws ([`crate::filters::sort_by_setting`]); a lane is in its list's manual order. A
/// card the manual order does not name goes after every card it does, newest first (ADEV-1810).
pub fn column_cards<'a>(
    cards: &[&'a Task],
    column: &BoardColumn,
    columns: &[BoardColumn],
    list: BoardList<'_>,
    now: Timestamp,
    offset: Offset,
) -> Vec<&'a Task> {
    let mut held: Vec<&Task> = cards
        .iter()
        .copied()
        .filter(|card| board::column_for(card, columns) == column.id)
        .filter(|card| match list.view {
            Some(view) => crate::filters::keeps_except_completion(
                card,
                view.list,
                view.current_user_id,
                now,
                offset,
            ),
            None => true,
        })
        .filter(|card| {
            column.kind != ColumnKind::Done
                || match list.done_since {
                    Some(since) => since.holds(card),
                    None => done_shows(list.filter, card.updated_at, list.window, now, offset),
                }
        })
        .collect();
    if column.kind == ColumnKind::Done {
        // Done is the board's history, newest first by when each card was finished, whatever the
        // manual order says (Jon, 2026-11-19). Stable, so a tie keeps its store order.
        held.sort_by_key(|card| std::cmp::Reverse(card.completed_at.or(card.updated_at)));
        return held;
    }
    match list.view.map(|view| view.list.sort_by.as_deref()) {
        // The list's own sort by the rule its list view asks (`rows`), no saved sort included, so
        // a list and its board are in one order (ADEV-695, ADEV-1810). Stable over the store order.
        Some(sort) if sort != Some(crate::project_view::LIST_SORT) => {
            crate::filters::sort_by_setting(&mut held, sort, list.manual_order);
        }
        // A lane: a board with no view, or a project grouped by list. Its list's manual order
        // applies; with nothing arranged the cards keep their store order.
        _ => {
            if let Some(order) = list.manual_order.filter(|order| !order.is_empty()) {
                crate::filters::sort_by_setting(&mut held, Some("manual"), Some(order));
            }
        }
    }
    if floats_attention(column) {
        // Cards that need a person come first, before any window cuts the column (ADEV-513).
        return crate::attention::float_attention_first(held);
    }
    held
}

/// What a drop writes (`resolveBoardReorder`): the move itself, and the board list's new manual
/// order with the card at the slot it was dropped on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reorder {
    pub column_move: ColumnMove,
    pub manual_order: Vec<String>,
}

/// Place `task` at `index` among `target`'s cards — the slot the board showed, 0 the top and the
/// column's length the bottom.
///
/// The whole list's order changes as little as it can: the card is taken out, then put back just
/// above the card it was dropped on, or just below the column's last card when dropped at the
/// end. A card the order has never named is appended. `cards` is [`cards`]' answer.
#[allow(clippy::too_many_arguments)]
pub fn reorder(
    task: &Task,
    target: &BoardColumn,
    index: usize,
    columns: &[BoardColumn],
    cards: &[&Task],
    lists: &[TaskList],
    list: BoardList<'_>,
    now: Timestamp,
    offset: Offset,
) -> Reorder {
    let column_move = board::resolve_move(task, target, lists);
    let others: Vec<&Task> = cards
        .iter()
        .copied()
        .filter(|card| card.id != task.id)
        .collect();
    let shown = column_cards(&others, target, columns, list, now, offset);
    // The cards floated to the top of the Inbox are not where the manual order has them, so a drop
    // is placed among the rest: the float is never written into the order as if a person had
    // arranged it (ADEV-514). A drop onto a floated slot lands above the first of the rest.
    let floated = if floats_attention(target) {
        shown
            .iter()
            .take_while(|card| crate::attention::task_attention(card).is_some())
            .count()
    } else {
        0
    };
    let in_target = &shown[floated..];
    let index = index.saturating_sub(floated);

    let mut order: Vec<String> = list
        .manual_order
        .unwrap_or_default()
        .iter()
        .filter(|id| **id != task.id)
        .cloned()
        .collect();
    let slot = index.min(in_target.len());
    let at = if slot < in_target.len() {
        order.iter().position(|id| *id == in_target[slot].id)
    } else {
        in_target
            .last()
            .and_then(|last| order.iter().position(|id| *id == last.id))
            .map(|at| at + 1)
    };
    match at {
        Some(at) => order.insert(at, task.id.clone()),
        None => order.push(task.id.clone()),
    }
    Reorder {
        column_move,
        manual_order: order,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn now() -> Timestamp {
        Timestamp::from_second(1_700_000_000).expect("an instant")
    }

    fn utc() -> Offset {
        Offset::UTC
    }

    fn list(value: serde_json::Value) -> TaskList {
        serde_json::from_value(value).expect("a list")
    }

    fn domain() -> TaskList {
        list(json!({ "id": "p1-list", "name": "List", "projectId": "p1", "listType": "regular" }))
    }

    fn task(value: serde_json::Value) -> Task {
        let mut base = json!({ "listIds": ["p1-list"] });
        for (key, field) in value.as_object().expect("an object") {
            base[key] = field.clone();
        }
        serde_json::from_value(base).expect("a task")
    }

    fn ids(tasks: &[&Task]) -> Vec<String> {
        tasks.iter().map(|task| task.id.clone()).collect()
    }

    fn column(columns: &[BoardColumn], id: &str) -> BoardColumn {
        columns
            .iter()
            .find(|column| column.id == id)
            .cloned()
            .expect("a column")
    }

    /// AITD-461 (iOS `BoardDoneWindowTests`): Done keeps a card finished inside the window and
    /// drops one finished before it.
    #[test]
    fn aitd461_done_honours_the_window() {
        let lists = vec![domain()];
        let tasks = vec![
            task(
                json!({ "id": "recent", "title": "recent", "completed": true,
                         "updatedAt": "2023-11-14T21:13:20Z" }),
            ),
            task(json!({ "id": "old", "title": "old", "completed": true,
                         "updatedAt": "2023-11-12T22:13:20Z" })),
        ];
        let window: RecentlyCompletedWindow =
            serde_json::from_value(json!({ "kind": "duration", "amount": 1, "unit": "day" }))
                .expect("a window");
        let columns = columns_with_rows(None, &lists);
        let done = column(&columns, board::VIRTUAL_DONE_COLUMN_ID);
        let all = cards(&tasks, &lists, "p1");
        let windowed = |filter: Option<&str>| {
            ids(&column_cards(
                &all,
                &done,
                &columns,
                BoardList {
                    manual_order: None,
                    filter,
                    window: Some(&window),
                    done_since: None,
                    view: None,
                },
                now(),
                utc(),
            ))
        };
        assert_eq!(windowed(Some("default")), ["recent"]);
        assert_eq!(windowed(None), ["recent"], "no filter is the window");
        let mut shown = windowed(Some("show"));
        shown.sort();
        assert_eq!(shown, ["old", "recent"]);
        assert!(windowed(Some("hide")).is_empty());
    }

    /// ADEV-513: attention cards lead the Inbox, even one the manual order puts last, and the
    /// other columns are untouched.
    #[test]
    fn adev513_the_inbox_floats_attention_cards_first() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "a", "title": "a" })),
            task(
                json!({ "id": "b", "title": "b", "attentionReason": "agent_stalled",
                         "attentionAt": "2026-11-30T12:00:00Z" }),
            ),
            task(json!({ "id": "c", "title": "c", "statusRole": "ready",
                         "attentionReason": "agent_stalled" })),
        ];
        let columns = columns_with_rows(None, &lists);
        let arrange = |id: &str| {
            let order = vec!["a".to_string(), "b".to_string()];
            ids(&column_cards(
                &cards(&tasks, &lists, "p1"),
                &column(&columns, id),
                &columns,
                BoardList {
                    manual_order: Some(&order),
                    filter: None,
                    window: None,
                    done_since: None,
                    view: None,
                },
                now(),
                utc(),
            ))
        };
        assert_eq!(arrange(board::VIRTUAL_INBOX_COLUMN_ID), ["b", "a"]);
        assert_eq!(arrange("ready"), ["c"]);
    }

    /// AITD-461: the manual order arranges a column; a card it does not name comes last.
    #[test]
    fn aitd461_a_column_is_in_the_manual_order() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "a", "title": "a" })),
            task(json!({ "id": "b", "title": "b" })),
            task(json!({ "id": "c", "title": "c" })),
        ];
        let columns = columns_with_rows(None, &lists);
        let inbox = column(&columns, board::VIRTUAL_INBOX_COLUMN_ID);
        let order = vec!["c".to_string(), "a".to_string()];
        let drawn = column_cards(
            &cards(&tasks, &lists, "p1"),
            &inbox,
            &columns,
            BoardList {
                manual_order: Some(&order),
                filter: None,
                window: None,
                done_since: None,
                view: None,
            },
            now(),
            utc(),
        );
        assert_eq!(ids(&drawn), ["c", "a", "b"]);
    }

    /// Done is newest first by when each card was finished — `completedAt`, else `updatedAt` —
    /// whatever the manual order says: the board's history reads from the top (Jon, 2026-11-19).
    #[test]
    fn done_is_newest_first_by_completion_whatever_the_manual_order() {
        let lists = vec![domain()];
        let tasks = vec![
            task(
                json!({ "id": "oldest", "title": "oldest", "completed": true,
                         "completedAt": "2023-11-10T09:00:00Z", "updatedAt": "2023-11-14T09:00:00Z" }),
            ),
            task(
                json!({ "id": "newest", "title": "newest", "completed": true,
                         "completedAt": "2023-11-14T08:00:00Z" }),
            ),
            // No completion stamp: timed by when it was last touched.
            task(
                json!({ "id": "legacy", "title": "legacy", "completed": true,
                         "updatedAt": "2023-11-12T09:00:00Z" }),
            ),
            task(json!({ "id": "open", "title": "open" })),
        ];
        let columns = columns_with_rows(None, &lists);
        let done = column(&columns, board::VIRTUAL_DONE_COLUMN_ID);
        let order = vec![
            "oldest".to_string(),
            "legacy".to_string(),
            "newest".to_string(),
        ];
        let drawn = column_cards(
            &cards(&tasks, &lists, "p1"),
            &done,
            &columns,
            BoardList {
                manual_order: Some(&order),
                filter: Some("show"),
                window: None,
                done_since: None,
                view: None,
            },
            now(),
            utc(),
        );
        assert_eq!(ids(&drawn), ["newest", "legacy", "oldest"]);
    }

    fn escalated_inbox() -> Vec<Task> {
        vec![
            task(json!({ "id": "plain1", "title": "plain1" })),
            task(
                json!({ "id": "old", "title": "old", "attentionReason": "agent_stalled",
                         "attentionAt": "2026-11-29T09:00:00Z" }),
            ),
            task(json!({ "id": "plain2", "title": "plain2" })),
            task(
                json!({ "id": "new", "title": "new", "attentionReason": "agent_wake_capped",
                         "attentionAt": "2026-11-30T09:00:00Z" }),
            ),
            task(
                json!({ "id": "untimed", "title": "untimed", "attentionReason": "agent_stalled" }),
            ),
            task(
                json!({ "id": "tie", "title": "tie", "attentionReason": "agent_stalled",
                         "attentionAt": "2026-11-30T09:00:00Z" }),
            ),
            // Not attention: an unknown reason, and a card with a status.
            task(
                json!({ "id": "unknown", "title": "unknown", "attentionReason": "something_newer" }),
            ),
            task(
                json!({ "id": "moved", "title": "moved", "statusRole": "ready",
                         "attentionReason": "agent_stalled" }),
            ),
        ]
    }

    /// ADEV-514 (web `floatAttentionFirst`): escalated Inbox cards come first, newest first, a
    /// missing time last among them and a tie in the order it had; the rest keep the manual order.
    #[test]
    fn adev_514_the_inbox_floats_attention_cards_first() {
        let lists = vec![domain()];
        let tasks = escalated_inbox();
        let columns = columns_with_rows(None, &lists);
        let inbox = column(&columns, board::VIRTUAL_INBOX_COLUMN_ID);
        let order = vec!["plain2".to_string(), "plain1".to_string()];
        let drawn = |manual_order: Option<&[String]>| {
            ids(&column_cards(
                &cards(&tasks, &lists, "p1"),
                &inbox,
                &columns,
                BoardList {
                    manual_order,
                    filter: None,
                    window: None,
                    done_since: None,
                    view: None,
                },
                now(),
                utc(),
            ))
        };
        let floated = drawn(Some(&order));
        assert_eq!(
            floated,
            ["new", "tie", "old", "untimed", "plain2", "plain1", "unknown"]
        );
        // The ready card is in Ready, not here; and with no manual order the rest keep store order.
        assert!(!drawn(None).contains(&"moved".to_string()));
        assert_eq!(&drawn(None)[..4], ["new", "tie", "old", "untimed"]);
    }

    /// ADEV-514: only the Inbox and Ready float (ADEV-648); the same cards in Doing keep their order.
    #[test]
    fn adev_514_other_columns_do_not_float() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "a", "title": "a", "statusRole": "doing" })),
            task(json!({ "id": "b", "title": "b", "statusRole": "doing",
                         "attentionReason": "agent_stalled", "attentionAt": "2026-11-30T09:00:00Z" })),
        ];
        let columns = columns_with_rows(None, &lists);
        let doing = column(&columns, "doing");
        let drawn = column_cards(
            &cards(&tasks, &lists, "p1"),
            &doing,
            &columns,
            BoardList::of(None),
            now(),
            utc(),
        );
        assert_eq!(ids(&drawn), ["a", "b"]);
    }

    /// ADEV-648: a Ready card an agent handed to a person floats above the rest of Ready.
    #[test]
    fn adev_648_ready_floats_a_handover_first() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "a", "title": "a", "statusRole": "ready" })),
            task(json!({ "id": "b", "title": "b", "statusRole": "ready",
                         "attentionReason": "agent_question", "attentionAt": "2026-11-30T09:00:00Z" })),
        ];
        let columns = columns_with_rows(None, &lists);
        let ready = column(&columns, "ready");
        let drawn = column_cards(
            &cards(&tasks, &lists, "p1"),
            &ready,
            &columns,
            BoardList::of(None),
            now(),
            utc(),
        );
        assert_eq!(ids(&drawn), ["b", "a"]);
    }

    /// ADEV-514: a drop into the Inbox writes the card's place among the cards the manual order
    /// arranges, never relative to a floated card — the float is not a person's arrangement.
    #[test]
    fn adev_514_a_drop_into_the_inbox_does_not_write_the_float_into_the_manual_order() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "p", "title": "p" })),
            task(json!({ "id": "q", "title": "q" })),
            task(
                json!({ "id": "esc", "title": "esc", "attentionReason": "agent_stalled",
                         "attentionAt": "2026-11-30T09:00:00Z" }),
            ),
            task(json!({ "id": "x", "title": "x", "statusRole": "doing" })),
        ];
        let columns = columns_with_rows(None, &lists);
        let inbox = column(&columns, board::VIRTUAL_INBOX_COLUMN_ID);
        let all = cards(&tasks, &lists, "p1");
        let order: Vec<String> = ["p", "q", "esc", "x"]
            .iter()
            .map(|id| id.to_string())
            .collect();
        let board_list = BoardList {
            manual_order: Some(&order),
            filter: None,
            window: None,
            done_since: None,
            view: None,
        };
        let drop = |index: usize| {
            let dragged = tasks.iter().find(|task| task.id == "x").expect("a task");
            reorder(
                dragged,
                &inbox,
                index,
                &columns,
                &all,
                &lists,
                board_list,
                now(),
                utc(),
            )
            .manual_order
        };
        // Shown: esc, p, q. Slot 0 is the floated card's; the drop lands above the first of the rest.
        assert_eq!(drop(0), ["x", "p", "q", "esc"]);
        // Slot 1 is above p, slot 2 above q, the end below the last card of the order's own.
        assert_eq!(drop(1), ["x", "p", "q", "esc"]);
        assert_eq!(drop(2), ["p", "x", "q", "esc"]);
        assert_eq!(drop(3), ["p", "q", "x", "esc"]);
    }

    /// AITD-461: subtasks draw inside their parent, never as cards.
    #[test]
    fn aitd461_a_subtask_is_not_a_card() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "parent", "title": "parent" })),
            task(json!({ "id": "child", "title": "child", "parentTaskId": "parent" })),
        ];
        assert_eq!(ids(&cards(&tasks, &lists, "p1")), ["parent"]);
    }

    /// AITD-461 (iOS `testARenamedDefaultKeepsItsListName`, `testARenameOverrideBeatsAStaleRowsName`):
    /// a cached status row names its default column, below a rename stored on the board.
    #[test]
    fn aitd461_a_cached_status_row_names_its_default_column() {
        let lists = vec![
            domain(),
            list(
                json!({ "id": "row-doing", "name": "In flight", "listType": "status",
                         "statusRole": "doing", "statusDescription": "Moving" }),
            ),
            list(
                json!({ "id": "row-ready", "name": "Queued", "listType": "status",
                         "statusRole": "ready" }),
            ),
        ];
        let renamed = json!([{ "role": "ready", "name": "Up next", "order": 0 }]);
        let columns = columns_with_rows(Some(&renamed), &lists);
        assert_eq!(column(&columns, "doing").name, "In flight");
        assert_eq!(column(&columns, "doing").description, "Moving");
        assert_eq!(column(&columns, "ready").name, "Up next", "the rename wins");
        assert_eq!(column(&columns, "waiting").name, "Waiting");
    }

    /// AITD-461 (iOS `test_resolveBoardReorder_*`): a drop lands at the slot it was dropped on.
    #[test]
    fn aitd461_a_drop_lands_where_it_was_dropped() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "a", "title": "a", "statusRole": "doing" })),
            task(json!({ "id": "b", "title": "b", "statusRole": "doing" })),
            task(json!({ "id": "c", "title": "c", "statusRole": "doing" })),
            task(json!({ "id": "x", "title": "x" })),
        ];
        let columns = columns_with_rows(None, &lists);
        let doing = column(&columns, "doing");
        let all = cards(&tasks, &lists, "p1");
        let order: Vec<String> = ["a", "b", "c", "x"]
            .iter()
            .map(|id| id.to_string())
            .collect();
        let board_list = BoardList {
            manual_order: Some(&order),
            filter: None,
            window: None,
            done_since: None,
            view: None,
        };
        let drop = |id: &str, index: usize| {
            let dragged = tasks.iter().find(|task| task.id == id).expect("a task");
            reorder(
                dragged,
                &doing,
                index,
                &columns,
                &all,
                &lists,
                board_list,
                now(),
                utc(),
            )
        };

        // Within the column, into the middle.
        assert_eq!(drop("c", 1).manual_order, ["a", "c", "b", "x"]);
        // From another column, to the top.
        let moved = drop("x", 0);
        assert_eq!(moved.manual_order, ["x", "a", "b", "c"]);
        assert_eq!(moved.column_move.status_role.as_deref(), Some("doing"));
        // To the end: just after the column's last card.
        assert_eq!(drop("x", 3).manual_order, ["a", "b", "c", "x"]);
        assert_eq!(drop("a", 9).manual_order, ["b", "c", "a", "x"]);
    }

    /// The Inbox's cards under `opened`'s view, as `me` sees them.
    fn inbox_under(tasks: &[Task], lists: &[TaskList], opened: &TaskList, me: &str) -> Vec<String> {
        let columns = columns_with_rows(None, lists);
        let arrangement = BoardList::of(Some(opened)).with_view(Some(opened), Some(me));
        ids(&column_cards(
            &cards(tasks, lists, "p1"),
            &column(&columns, board::VIRTUAL_INBOX_COLUMN_ID),
            &columns,
            arrangement,
            now(),
            utc(),
        ))
    }

    /// ADEV-695: priority, assignee and in-lists filters on the opened list keep the board's cards
    /// to the ones the list view keeps.
    #[test]
    fn adev695_the_board_keeps_the_cards_the_list_view_keeps() {
        let tasks = vec![
            task(json!({ "id": "p1", "priority": 1, "assigneeId": "me" })),
            task(json!({ "id": "p3", "priority": 3, "assigneeId": "me" })),
            task(json!({ "id": "p3-other", "priority": 3, "assigneeId": "you" })),
            task(json!({ "id": "p3-label", "priority": 3, "assigneeId": "me",
                          "listIds": ["p1-list", "bug"] })),
        ];
        let bug = list(json!({ "id": "bug", "name": "Bug", "listType": "label" }));
        let lists = vec![domain(), bug];
        let with = |filters: serde_json::Value| {
            let mut opened = json!({ "id": "p1-list", "name": "List", "projectId": "p1" });
            for (key, value) in filters.as_object().expect("an object") {
                opened[key] = value.clone();
            }
            let opened = list(opened);
            inbox_under(&tasks, &lists, &opened, "me")
        };
        let mut everything = with(json!({}));
        everything.sort();
        assert_eq!(everything, ["p1", "p3", "p3-label", "p3-other"]);
        let mut high = with(json!({ "filterPriority": "3" }));
        high.sort();
        assert_eq!(high, ["p3", "p3-label", "p3-other"]);
        let mut mine = with(json!({ "filterPriority": "3", "filterAssignee": "current_user" }));
        mine.sort();
        assert_eq!(mine, ["p3", "p3-label"]);
        assert_eq!(
            with(json!({ "filterInLists": "list:bug" })),
            ["p3-label"],
            "also in a label list"
        );
        assert_eq!(
            with(json!({ "filterInLists": "list:gone" })),
            Vec::<String>::new()
        );
    }

    /// ADEV-695: completion is the board's. A list set to hide completed tasks still has its Done
    /// column, and the window decides which finished cards show.
    #[test]
    fn adev695_completion_is_the_boards_not_the_lists() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "open" })),
            task(json!({ "id": "done", "completed": true,
                          "updatedAt": "2023-11-14T21:13:20Z" })),
        ];
        let opened = list(json!({ "id": "p1-list", "name": "List", "projectId": "p1",
                                   "filterCompletion": "default" }));
        let columns = columns_with_rows(None, &lists);
        let arrangement = BoardList::of(Some(&opened)).with_view(Some(&opened), None);
        let done = column(&columns, board::VIRTUAL_DONE_COLUMN_ID);
        assert_eq!(
            ids(&column_cards(
                &cards(&tasks, &lists, "p1"),
                &done,
                &columns,
                arrangement,
                now(),
                utc()
            )),
            ["done"]
        );
        // The other filters still apply to a finished card.
        let high = list(json!({ "id": "p1-list", "name": "List", "projectId": "p1",
                                 "filterPriority": "3" }));
        let arrangement = BoardList::of(Some(&high)).with_view(Some(&high), None);
        assert!(column_cards(
            &cards(&tasks, &lists, "p1"),
            &done,
            &columns,
            arrangement,
            now(),
            utc()
        )
        .is_empty());
    }

    /// ADEV-695: a non-manual sort orders a column, attention cards still float above it, and a
    /// manual sort keeps the manual order.
    #[test]
    fn adev695_the_list_sort_orders_a_column_and_attention_still_floats() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "low", "priority": 1 })),
            task(json!({ "id": "high", "priority": 3 })),
            task(
                json!({ "id": "asked", "priority": 0, "attentionReason": "agent_question",
                          "attentionAt": "2026-11-30T12:00:00Z" }),
            ),
        ];
        let order: Vec<String> = ["low", "high", "asked"].map(String::from).to_vec();
        let columns = columns_with_rows(None, &lists);
        let inbox = column(&columns, board::VIRTUAL_INBOX_COLUMN_ID);
        let shown = |sort: &str| {
            let opened = list(json!({ "id": "p1-list", "name": "List", "projectId": "p1",
                                       "sortBy": sort }));
            let mut arrangement = BoardList::of(Some(&opened)).with_view(Some(&opened), None);
            arrangement.manual_order = Some(&order);
            ids(&column_cards(
                &cards(&tasks, &lists, "p1"),
                &inbox,
                &columns,
                arrangement,
                now(),
                utc(),
            ))
        };
        assert_eq!(shown("priority"), ["asked", "high", "low"]);
        assert_eq!(shown("manual"), ["asked", "low", "high"]);
    }

    /// ADEV-695: a drop is placed among the cards shown; a card the filter hides keeps its place.
    #[test]
    fn adev695_a_drop_leaves_hidden_cards_where_they_were() {
        let lists = vec![domain()];
        let tasks = vec![
            task(json!({ "id": "a", "priority": 3 })),
            task(json!({ "id": "hidden", "priority": 1 })),
            task(json!({ "id": "b", "priority": 3 })),
            task(json!({ "id": "x", "priority": 3, "statusRole": "doing" })),
        ];
        let opened = list(json!({ "id": "p1-list", "name": "List", "projectId": "p1",
                                   "filterPriority": "3" }));
        let columns = columns_with_rows(None, &lists);
        let inbox = column(&columns, board::VIRTUAL_INBOX_COLUMN_ID);
        let order: Vec<String> = ["a", "hidden", "b", "x"].map(String::from).to_vec();
        let mut arrangement = BoardList::of(Some(&opened)).with_view(Some(&opened), None);
        arrangement.manual_order = Some(&order);
        let all = cards(&tasks, &lists, "p1");
        let dragged = tasks.iter().find(|task| task.id == "x").expect("a task");
        let placed = reorder(
            dragged,
            &inbox,
            1,
            &columns,
            &all,
            &lists,
            arrangement,
            now(),
            utc(),
        );
        assert_eq!(placed.manual_order, ["a", "hidden", "x", "b"]);
    }

    /// Cards every sort orders differently, only some of which a manual order places.
    fn sortable() -> Vec<Task> {
        vec![
            task(
                json!({ "id": "due", "priority": 1, "createdAt": "2023-11-02T09:00:00Z",
                         "dueDateTime": "2023-11-20T09:00:00Z" }),
            ),
            task(json!({ "id": "urgent", "priority": 3, "createdAt": "2023-11-03T09:00:00Z" })),
            task(json!({ "id": "newest", "createdAt": "2023-11-09T09:00:00Z" })),
            task(json!({ "id": "placed", "createdAt": "2023-11-01T09:00:00Z" })),
            task(json!({ "id": "first", "priority": 2, "createdAt": "2023-11-05T09:00:00Z" })),
        ]
    }

    /// ADEV-1810: whatever the list's sort, or with none saved, its board's column is in the order
    /// its list view (`rows`) draws the same tasks.
    #[test]
    fn adev1810_a_column_is_in_the_order_the_list_view_draws() {
        let lists = vec![domain()];
        let tasks = sortable();
        for sort in [
            None,
            Some("auto"),
            Some("manual"),
            Some("priority"),
            Some("when"),
            Some("createdAt"),
            Some("completedAt"),
            Some("policy"),
            Some("from_a_newer_build"),
        ] {
            for order in [json!([]), json!(["first", "placed"])] {
                let opened = json!({ "id": "p1-list", "name": "List", "projectId": "p1",
                                     "sortBy": sort, "manualSortOrder": order });
                let request = json!({ "kind": "rows", "idsOnly": true, "list": opened,
                                      "tasks": tasks, "now": now().to_string() });
                let answer: serde_json::Value =
                    serde_json::from_str(&crate::rules::run_json(&request.to_string()))
                        .expect("the door answers JSON");
                let rows: Vec<String> =
                    serde_json::from_value(answer["value"]["ids"].clone()).expect("ids");
                assert_eq!(rows.len(), tasks.len());
                assert_eq!(
                    inbox_under(&tasks, &lists, &list(opened), "me"),
                    rows,
                    "{sort:?} with {order}"
                );
            }
        }
    }

    /// ADEV-1810: a lane, which has no view of its own, keeps its list's manual order; the cards
    /// nobody has placed come after it newest first, as the grouped list view draws them.
    #[test]
    fn adev1810_a_lane_puts_unplaced_cards_newest_first() {
        let lists = vec![domain()];
        let tasks = sortable();
        let row = list(json!({ "id": "p1-list", "name": "List", "projectId": "p1",
                                "manualSortOrder": ["placed"] }));
        let columns = columns_with_rows(None, &lists);
        let drawn = column_cards(
            &cards(&tasks, &lists, "p1"),
            &column(&columns, board::VIRTUAL_INBOX_COLUMN_ID),
            &columns,
            BoardList::of(Some(&row)),
            now(),
            utc(),
        );
        assert_eq!(ids(&drawn), ["placed", "newest", "first", "urgent", "due"]);
    }
}
