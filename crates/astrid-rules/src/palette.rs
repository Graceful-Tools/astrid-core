//! Everything one box can find: commands, lists, projects, tasks.
//!
//! Ports `astrid-ios/Astrid Mac/Commands/FuzzyMatch.swift` and what
//! `CommandPaletteView` searches with it.
//!
//! ## Fuzzy, and the same fuzzy
//!
//! The matcher is a subsequence match with three bonuses — a run of consecutive characters, a
//! character at the start of a word, a character at the start of the text. It is ported exactly
//! rather than improved, because the *ranking* is what a palette is: typing `tdy` and getting
//! "Today" first is the difference between a palette and a list of everything. Somebody moving
//! between the Mac and this app types the same three letters and expects the same first row.
//!
//! ## Four kinds of answer, in one order
//!
//! Commands first, then lists, then projects (ADEV-1690), then tasks. A palette that ranked a task above the command that
//! creates one would make the keyboard shortcut for "new task" unreachable by the very box that
//! exists to reach it.

use serde::Serialize;

use crate::keyboard;
use crate::model::{Project, Task, TaskList};

/// How well `query` matches `text`, or `None` when it does not match at all.
///
/// Every character of the query must appear in the text, in order. The score is higher for a
/// closer match; the numbers are the Mac's and are not worth re-tuning here, because a different
/// ranking is a different product on two platforms.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let query: Vec<char> = query.to_lowercase().chars().collect();
    let text: Vec<char> = text.to_lowercase().chars().collect();
    if query.is_empty() {
        return Some(0);
    }
    if query.len() > text.len() {
        return None;
    }

    let mut index = 0;
    let mut score = 0;
    let mut streak = 0;
    // Deliberately below any real index, so the first match cannot be counted as consecutive.
    let mut previous: i64 = -2;

    for (position, character) in text.iter().enumerate() {
        if index >= query.len() || *character != query[index] {
            continue;
        }
        score += 1;
        if position as i64 == previous + 1 {
            streak += 1;
            score += streak * 2;
        } else {
            streak = 0;
        }
        if position == 0 {
            score += 8;
        } else if !text[position - 1].is_alphanumeric() {
            score += 4;
        }
        previous = position as i64;
        index += 1;
    }

    (index == query.len()).then_some(score)
}

/// The indices of the `titles` that match `query`, best first (AITD-667).
///
/// What the Mac's own palette sorts with (`MacPaletteSearch`, `CommandRegistry`): a higher
/// [`score`] first, a tie to the shorter title — the closer fit for the same letters — and then
/// to the order given. Characters are counted, not bytes, as the Mac counts them. The caller
/// trims the query and decides what an empty one shows.
pub fn rank<T: AsRef<str>>(query: &str, titles: &[T]) -> Vec<usize> {
    let mut matched: Vec<(i32, usize, usize)> = titles
        .iter()
        .enumerate()
        .filter_map(|(index, title)| {
            let title = title.as_ref();
            score(query, title).map(|score| (score, title.chars().count(), index))
        })
        .collect();
    matched.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    matched.into_iter().map(|(_, _, index)| index).collect()
}

/// What kind of thing a row is, so the shell knows what pressing it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RowKind {
    /// A keyboard action, from the shared scheme.
    Command,
    List,
    /// Choosing it opens the project, in the view [`crate::list_opening`] answers.
    Project,
    Task,
}

/// One row of the palette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteRow {
    pub kind: RowKind,
    /// The list id, the project id, the task id, or — for a command — the action name from the shared keyboard
    /// table, which is exactly what the shell's shortcut dispatcher already carries out.
    pub id: String,
    /// What to show. For a command it is the title the shared keyboard table carries, which is
    /// the same wording web's shortcut sheet uses.
    pub title: String,
    /// The keys that would do this, for a command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keys: Option<String>,
    /// Which list a task is in, so two tasks with one name are told apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
}

/// [`rank`]'s order, applied to rows that carry their own title: a higher score first, then the
/// shorter title — the closer fit for the same letters — as the Mac's `MacPaletteSearch` sorts.
///
/// One function rather than three copies, so [`Rule::Palette`](crate::rules::Rule::Palette) and
/// [`Rule::PaletteRank`](crate::rules::Rule::PaletteRank) cannot drift apart again: until task
/// `75a27f7f` each kind here sorted on the score alone and kept found order for a tie, while
/// `rank` broke it by length, so one rule had two answers.
///
/// The sort is stable, so an equal score *and* an equal length still keep the order they were
/// found in.
fn best_first(rows: &mut [(i32, PaletteRow)]) {
    rows.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.title.chars().count().cmp(&b.1.title.chars().count()))
    });
}

/// How many of each kind to answer with.
///
/// A palette is read from the top; a hundred rows is a list, and a list is what the search box is
/// for.
const PER_KIND: usize = 8;

/// Search everything.
///
/// An empty query answers with the first few of each kind rather than with nothing: an empty
/// palette teaches nobody what it can do.
///
/// `projects` are the ones the reader can see, and none when they do not have Project Mode. Given
/// none, the answer holds no project rows.
pub fn search(
    query: &str,
    lists: &[TaskList],
    projects: &[Project],
    tasks: &[Task],
) -> Vec<PaletteRow> {
    let mut rows = Vec::new();

    let mut commands: Vec<(i32, PaletteRow)> = keyboard::ALL
        .iter()
        .filter_map(|shortcut| {
            // Matched on the title the shared table carries — the same words web shows in its
            // shortcut sheet, so the palette and that sheet cannot describe one action two ways.
            score(query, shortcut.title).map(|score| {
                (
                    score,
                    PaletteRow {
                        kind: RowKind::Command,
                        id: keyboard::action_name(shortcut.action).to_string(),
                        title: shortcut.title.to_string(),
                        keys: shortcut.keys.first().map(|key| key.to_string()),
                        subtitle: None,
                    },
                )
            })
        })
        .collect();
    best_first(&mut commands);
    rows.extend(commands.into_iter().take(PER_KIND).map(|(_, row)| row));

    let mut matched_lists: Vec<(i32, PaletteRow)> = lists
        .iter()
        .filter(|list| list.is_domain_list())
        .filter_map(|list| {
            score(query, &list.name).map(|score| {
                (
                    score,
                    PaletteRow {
                        kind: RowKind::List,
                        id: list.id.clone(),
                        title: list.name.clone(),
                        keys: None,
                        subtitle: None,
                    },
                )
            })
        })
        .collect();
    best_first(&mut matched_lists);
    rows.extend(matched_lists.into_iter().take(PER_KIND).map(|(_, row)| row));

    let mut matched_projects: Vec<(i32, PaletteRow)> = projects
        .iter()
        // One with neither a name nor a key has nothing to show or to match.
        .filter(|project| !project.display_name().is_empty())
        .filter_map(|project| {
            score(query, project.display_name()).map(|score| {
                (
                    score,
                    PaletteRow {
                        kind: RowKind::Project,
                        id: project.id.clone(),
                        title: project.display_name().to_string(),
                        keys: None,
                        subtitle: None,
                    },
                )
            })
        })
        .collect();
    best_first(&mut matched_projects);
    rows.extend(
        matched_projects
            .into_iter()
            .take(PER_KIND)
            .map(|(_, row)| row),
    );

    let row_for = |task: &Task| {
        let list = task
            .effective_list_ids()
            .first()
            .and_then(|id| lists.iter().find(|list| &list.id == id))
            .map(|list| list.name.clone());
        PaletteRow {
            kind: RowKind::Task,
            id: task.id.clone(),
            title: task.title.clone(),
            keys: None,
            subtitle: list,
        }
    };

    // A query that IS an identifier is a lookup, not a search: `awtd-1405` is the task, and no
    // ranking of titles should come between somebody and the thing they named exactly. The search
    // box has always read a bare identifier this way (`services::search::search_tasks`); the
    // palette used to match titles only, so a task id typed here found nothing (task 56bf4598).
    //
    // Compared the way that box compares it — the typed id against `task.identifier`, ASCII-case
    // insensitively — rather than against the canonical form `format_identifier` would build. The
    // two differ only for a padded sequence (`AWTD-01405`), and resolving one here that the search
    // box does not would be two answers to one question.
    let exact = crate::identifier::parse_identifier(query).and_then(|_| {
        let typed = query.trim();
        tasks
            .iter()
            .filter(|task| !task.completed)
            .find(|task| {
                task.identifier
                    .as_deref()
                    .is_some_and(|own| own.eq_ignore_ascii_case(typed))
            })
            .map(row_for)
    });

    let mut matched_tasks: Vec<(i32, PaletteRow)> = tasks
        .iter()
        // Finished tasks are not what somebody is looking for in a palette; search is where those
        // live.
        .filter(|task| !task.completed)
        // The exact hit is already the first row; a title that also carries the id is one task,
        // not two rows.
        .filter(|task| exact.as_ref().is_none_or(|row| row.id != task.id))
        .filter_map(|task| score(query, &task.title).map(|score| (score, row_for(task))))
        .collect();
    best_first(&mut matched_tasks);

    // The exact hit takes one of the task kind's places rather than being extra, so the palette
    // stays the same length however the query was read.
    let titles = PER_KIND - usize::from(exact.is_some());
    rows.extend(exact);
    rows.extend(matched_tasks.into_iter().take(titles).map(|(_, row)| row));

    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(id: &str, name: &str) -> TaskList {
        TaskList::new(id, name)
    }

    fn task(id: &str, title: &str) -> Task {
        Task::new(id, title)
    }

    fn project(id: &str, name: &str) -> Project {
        serde_json::from_value(serde_json::json!({ "id": id, "name": name })).expect("decodes")
    }

    /// The palette of somebody with no projects, which is what most of these ask about.
    fn search(query: &str, lists: &[TaskList], tasks: &[Task]) -> Vec<PaletteRow> {
        super::search(query, lists, &[], tasks)
    }

    /// ADEV-1690: a project is found by its name, after the lists and before the tasks.
    #[test]
    fn adev_1690_a_project_is_found_by_its_name() {
        let rows = super::search(
            "launch",
            &[list("l1", "Launch list")],
            &[project("p1", "Launch"), project("p2", "Garden")],
            &[task("t1", "Launch party")],
        );
        let found: Vec<(RowKind, &str)> = rows
            .iter()
            .filter(|row| row.kind != RowKind::Command)
            .map(|row| (row.kind, row.id.as_str()))
            .collect();
        assert_eq!(
            found,
            vec![
                (RowKind::List, "l1"),
                (RowKind::Project, "p1"),
                (RowKind::Task, "t1"),
            ]
        );
    }

    /// ADEV-1690: a project with no name goes by its key, as in the sidebar; one with neither has
    /// nothing to show.
    #[test]
    fn adev_1690_a_project_without_a_name_goes_by_its_key() {
        let mut keyed = project("p1", "");
        keyed.key = Some("ADEV".into());
        let rows = super::search("", &[], &[keyed, project("p2", "")], &[]);
        let projects: Vec<&str> = rows
            .iter()
            .filter(|row| row.kind == RowKind::Project)
            .map(|row| row.title.as_str())
            .collect();
        assert_eq!(projects, vec!["ADEV"]);
    }

    /// The Mac breaks an equal score by the shorter title — the closer fit for the same letters —
    /// and [`rank`] has done that since AITD-667. [`search`] kept the order it happened to find
    /// things in, so one rule answered two ways depending on which door a shell came through
    /// (task `75a27f7f`).
    #[test]
    fn task_75a27f7f_an_equal_score_goes_to_the_shorter_name() {
        // Both names match "buy" as a prefix, so they score identically — what follows the match
        // does not count. The longer one is offered first, so found order and the Mac's order
        // disagree about them.
        let lists = vec![list("l-long", "Buy milk and eggs"), list("l-short", "Buy")];
        let tasks = vec![task("t-long", "Buy milk and eggs"), task("t-short", "Buy")];

        let rows = search("buy", &lists, &tasks);
        let ids = |kind: RowKind| -> Vec<&str> {
            rows.iter()
                .filter(|row| row.kind == kind)
                .map(|row| row.id.as_str())
                .collect()
        };

        assert_eq!(ids(RowKind::List), vec!["l-short", "l-long"]);
        assert_eq!(ids(RowKind::Task), vec!["t-short", "t-long"]);
    }

    /// The commands obey the same tie rule. They come from the shared keyboard table rather than
    /// from the caller, so this asserts the ordering itself rather than naming rows that would
    /// change whenever a shortcut is added (task `75a27f7f`).
    #[test]
    fn task_75a27f7f_the_commands_are_ordered_the_same_way() {
        let rows = search("t", &[], &[]);
        let order: Vec<(i32, usize)> = rows
            .iter()
            .filter(|row| row.kind == RowKind::Command)
            .map(|row| {
                let matched = score("t", &row.title).expect("a returned row matched the query");
                (-matched, row.title.chars().count())
            })
            .collect();

        assert!(order.len() > 1, "the query should match several commands");
        let mut best_first = order.clone();
        best_first.sort();
        assert_eq!(order, best_first, "best first, then the shorter title");
    }

    /// Every character, in order, or nothing.
    #[test]
    fn a_query_must_appear_in_order() {
        assert!(score("tdy", "Today").is_some());
        assert!(score("ydt", "Today").is_none());
        assert!(score("todayx", "Today").is_none());
    }

    /// An empty query matches everything, which is what fills an unopened palette.
    #[test]
    fn an_empty_query_matches() {
        assert_eq!(score("", "anything"), Some(0));
    }

    /// The ranking is the product. A prefix beats a match in the middle, and consecutive
    /// characters beat scattered ones.
    #[test]
    fn a_closer_match_scores_higher() {
        let prefix = score("tod", "Today").expect("matches");
        let middle = score("tod", "Not odd").expect("matches");
        assert!(
            prefix > middle,
            "prefix {prefix} should beat middle {middle}"
        );

        // Within one word, consecutive beats scattered.
        let together = score("abc", "abcdef").expect("matches");
        let apart = score("abc", "axbxcx").expect("matches");
        assert!(
            together > apart,
            "together {together} should beat apart {apart}"
        );

        // Across words it is the other way round, and that is deliberate rather than a bug in the
        // port: "bm" finding "buy milk" by its initials is what makes a palette usable, so a
        // word-start bonus outweighs a run. The Mac scores it this way and so does this.
        let initials = score("abc", "a b c").expect("matches");
        assert!(
            initials > apart,
            "initials {initials} should beat scattered {apart}"
        );
    }

    /// A character starting a word counts for more than one inside one.
    #[test]
    fn a_word_start_counts_for_more() {
        let word_start = score("bm", "buy milk").expect("matches");
        let inside = score("bm", "bumble").expect("matches");
        assert!(word_start > inside);
    }

    /// Case is not part of the question.
    #[test]
    fn case_does_not_matter() {
        assert!(score("BUY", "buy milk").is_some());
        assert!(score("buy", "BUY MILK").is_some());
    }

    /// Commands first: a palette that ranked a task above "new task" would make the shortcut
    /// unreachable by the box that exists to reach it.
    #[test]
    fn commands_come_before_lists_and_tasks() {
        let rows = search(
            "task",
            &[list("l1", "Task list")],
            &[task("t1", "A task about tasks")],
        );
        let kinds: Vec<RowKind> = rows.iter().map(|row| row.kind).collect();
        let first_list = kinds.iter().position(|kind| *kind == RowKind::List);
        let first_task = kinds.iter().position(|kind| *kind == RowKind::Task);
        assert_eq!(kinds[0], RowKind::Command);
        assert!(first_list < first_task);
    }

    /// A task is shown with the list it is in, so two called "Call back" are told apart.
    #[test]
    fn a_task_says_which_list_it_is_in() {
        let mut in_home = task("t1", "Call back");
        in_home.list_ids = Some(vec!["l1".into()]);
        let rows = search("call", &[list("l1", "Home")], &[in_home]);
        let task_row = rows
            .iter()
            .find(|row| row.kind == RowKind::Task)
            .expect("a task row");
        assert_eq!(task_row.subtitle.as_deref(), Some("Home"));
    }

    /// A finished task is not what somebody is reaching for; search is where those live.
    #[test]
    fn finished_tasks_are_not_offered() {
        let mut done = task("t1", "Buy milk");
        done.completed = true;
        let rows = search("milk", &[], &[done]);
        assert!(!rows.iter().any(|row| row.kind == RowKind::Task));
    }

    /// A status list is not somewhere to go.
    #[test]
    fn status_lists_are_not_offered() {
        let status: TaskList = serde_json::from_value(serde_json::json!({
            "id": "s1", "name": "Doing", "listType": "status"
        }))
        .expect("decodes");
        let rows = search("doing", &[status], &[]);
        assert!(!rows.iter().any(|row| row.kind == RowKind::List));
    }

    /// Task `56bf4598`: typing a task's own id finds that task, as the search box already does.
    /// `awtd-1405` shares no letters with the title, so fuzzy matching alone finds nothing.
    #[test]
    fn task_56bf4598_an_identifier_finds_its_task() {
        let mut numbered = task("t1", "Reply routing");
        numbered.identifier = Some("AWTD-1405".into());

        let rows = search("awtd-1405", &[], &[numbered]);
        let found = rows
            .iter()
            .find(|row| row.kind == RowKind::Task)
            .expect("the task with that identifier");
        assert_eq!(found.id, "t1");
    }

    /// Task `56bf4598`: the exact id is the answer, so it outranks a title that merely happens to
    /// contain those characters — `AWTD-14050` fuzzy-matches `awtd-1405` as a subsequence.
    #[test]
    fn task_56bf4598_an_identifier_outranks_a_title_that_looks_like_one() {
        let lookalike = task("t1", "AWTD-14050 follow-up");
        let mut numbered = task("t2", "Reply routing");
        numbered.identifier = Some("AWTD-1405".into());

        let rows = search("awtd-1405", &[], &[lookalike, numbered]);
        let tasks: Vec<&str> = rows
            .iter()
            .filter(|row| row.kind == RowKind::Task)
            .map(|row| row.id.as_str())
            .collect();
        assert_eq!(tasks.first(), Some(&"t2"), "the exact id comes first");
        assert!(tasks.contains(&"t1"), "the title match is still offered");
    }

    /// Task `56bf4598`: a task whose title also carries its id is one task, not two rows.
    #[test]
    fn task_56bf4598_an_identifier_hit_is_not_listed_twice() {
        let mut numbered = task("t1", "AWTD-1405 reply routing");
        numbered.identifier = Some("AWTD-1405".into());

        let rows = search("awtd-1405", &[], &[numbered]);
        let hits = rows
            .iter()
            .filter(|row| row.kind == RowKind::Task && row.id == "t1")
            .count();
        assert_eq!(hits, 1);
    }

    /// Task `56bf4598`: a finished task stays out, whichever way it was found. The palette is for
    /// reaching live work; search is where completed work lives.
    #[test]
    fn task_56bf4598_a_finished_task_is_not_found_by_its_identifier_either() {
        let mut done = task("t1", "Reply routing");
        done.identifier = Some("AWTD-1405".into());
        done.completed = true;

        let rows = search("awtd-1405", &[], &[done]);
        assert!(!rows.iter().any(|row| row.kind == RowKind::Task));
    }

    /// An empty query fills the palette rather than emptying it: a blank box teaches nobody what
    /// it can do.
    #[test]
    fn an_empty_query_still_offers_something() {
        let rows = search("", &[list("l1", "Home")], &[task("t1", "Buy milk")]);
        assert!(rows.iter().any(|row| row.kind == RowKind::Command));
        assert!(rows.iter().any(|row| row.kind == RowKind::List));
        assert!(rows.iter().any(|row| row.kind == RowKind::Task));
    }
}
