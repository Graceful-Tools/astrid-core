//! A decision's trade-off grid as something to edit, and the decision around it (ADEV-1800).
//!
//! A decision is a task whose description holds a Decision and a trade-off grid in markdown
//! ([`crate::decisions`] recognises both). This module reads the grid and writes it back losslessly
//! ([`parse_grid`], [`serialize_grid`]), puts an edited one back without touching the prose around
//! it ([`replace_grid`]), starts a decision from a project's goals and guardrails
//! ([`new_decision`]), and records what was chosen ([`chosen_option`], [`record_decided`]).
//!
//! Ported from `astrid-web/lib/decision-grid.ts` (ADEV-180), canonical here since ADEV-1800, and
//! locked by `contracts/fixtures/decision-grid.json`. The grid never gets a score or total column
//! (ADEV-178): the person decides.

use serde::{Deserialize, Serialize};

use crate::decisions::{
    chosen_number, column_letter, fence_run, is_tradeoff_grid, parse, parse_rating, row_name,
};

/// One cell: its rating token as written, and the reason after it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridCell {
    /// `None` for an empty cell.
    pub rating: Option<String>,
    pub text: String,
}

/// One row: the option's name without its `1.` marker, and a cell per criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridOption {
    pub name: String,
    pub cells: Vec<GridCell>,
}

/// A trade-off grid, ready to edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionGrid {
    /// The top-left header, `Option` by default.
    pub option_label: String,
    pub criteria: Vec<String>,
    pub options: Vec<GridOption>,
}

/// A grid and the markdown lines before and after it, exactly as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridInMarkdown {
    pub grid: DecisionGrid,
    pub before: String,
    pub after: String,
}

fn escape_cell(text: &str) -> String {
    text.replace("\r\n", " ")
        .replace('\n', " ")
        .replace('\\', "\\\\")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

/// A table row's cells, split on the pipes that are not escaped.
fn split_row(line: &str) -> Vec<String> {
    let body = line.trim();
    let body = body.strip_prefix('|').unwrap_or(body);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut ended = false;
    let mut chars = body.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if matches!(chars.peek(), Some('|' | '\\')) => cell.extend(chars.next()),
            '|' => {
                cells.push(cell.trim().to_string());
                cell.clear();
                ended = chars.peek().is_none();
            }
            _ => cell.push(ch),
        }
    }
    if !ended {
        cells.push(cell.trim().to_string());
    }
    cells
}

fn is_table_line(line: &str) -> bool {
    line.trim().starts_with('|')
}

/// `^:?-{3,}:?$`.
fn is_separator_cell(cell: &str) -> bool {
    let dashes = cell.strip_prefix(':').unwrap_or(cell);
    let dashes = dashes.strip_suffix(':').unwrap_or(dashes);
    dashes.len() >= 3 && dashes.chars().all(|c| c == '-')
}

fn table_line<'a>(cells: impl Iterator<Item = &'a str>) -> String {
    format!(
        "| {} |",
        cells.map(escape_cell).collect::<Vec<_>>().join(" | ")
    )
}

/// The grid as markdown: a header, a separator, then one numbered row per option.
pub fn serialize_grid(grid: &DecisionGrid) -> String {
    let label = match grid.option_label.as_str() {
        "" => "Option",
        label => label,
    };
    let mut lines = vec![
        table_line(std::iter::once(label).chain(grid.criteria.iter().map(String::as_str))),
        format!("|{}", "---|".repeat(grid.criteria.len() + 1)),
    ];
    for (index, option) in grid.options.iter().enumerate() {
        let mut row = vec![format!("{}. {}", index + 1, option.name)];
        row.extend((0..grid.criteria.len()).map(|column| {
            let Some(cell) = option.cells.get(column) else {
                return String::new();
            };
            let parts = [cell.rating.as_deref().unwrap_or_default(), &cell.text];
            parts
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        }));
        lines.push(table_line(row.iter().map(String::as_str)));
    }
    lines.join("\n")
}

/// A cell from its markdown, or `None` when its text carries no rating.
fn read_cell(raw: &str) -> Option<GridCell> {
    if raw.trim().is_empty() {
        return Some(GridCell::default());
    }
    parse_rating(raw).map(|read| GridCell {
        rating: Some(read.rating),
        text: read.rest,
    })
}

/// The first table in the markdown, outside code, read as a trade-off grid. `None` when there is no
/// table, or when the first one is not a grid.
pub fn parse_grid(markdown: &str) -> Option<GridInMarkdown> {
    let lines: Vec<&str> = markdown.split('\n').collect();
    let mut fence: Option<String> = None;
    for start in 0..lines.len().saturating_sub(1) {
        let line = lines[start];
        let run = fence_run(line.trim_start());
        if let Some(open) = &fence {
            let closes = run.is_some_and(|run| {
                line.trim() == run && run.len() >= open.len() && run[..1] == open[..1]
            });
            if closes {
                fence = None;
            }
            continue;
        }
        if run.is_some() {
            fence = run;
            continue;
        }
        if !is_table_line(line) || !is_table_line(lines[start + 1]) {
            continue;
        }
        if !split_row(lines[start + 1])
            .iter()
            .all(|cell| is_separator_cell(cell))
        {
            continue;
        }

        let body = start + 2;
        let end = lines[body..]
            .iter()
            .position(|line| !is_table_line(line))
            .map_or(lines.len(), |rows| body + rows);
        let mut header = split_row(line);
        let rows: Vec<Vec<String>> = lines[body..end].iter().map(|row| split_row(row)).collect();
        if header.len() < 2 || rows.is_empty() || !is_tradeoff_grid(&rows) {
            return None;
        }
        let criteria = header.split_off(1);
        let options = rows
            .iter()
            .map(|row| {
                let cells = (1..=criteria.len())
                    .map(|column| read_cell(row.get(column).map_or("", String::as_str)))
                    .collect::<Option<Vec<_>>>()?;
                let name = row_name(row.first().map_or("", String::as_str));
                Some(GridOption { name, cells })
            })
            .collect::<Option<Vec<_>>>()?;
        return Some(GridInMarkdown {
            grid: DecisionGrid {
                option_label: header.remove(0),
                criteria,
                options,
            },
            before: lines[..start].join("\n"),
            after: lines[end..].join("\n"),
        });
    }
    None
}

/// The markdown with its grid replaced by this one; `None` when it has no grid.
pub fn replace_grid(markdown: &str, grid: &DecisionGrid) -> Option<String> {
    let found = parse_grid(markdown)?;
    let parts = [found.before, serialize_grid(grid), found.after];
    Some(
        parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

// ─── Starting a decision from a project's goals ──────────────────────────────────────────────

/// A project goal, in the fields a new decision reads.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Goal {
    pub id: String,
    pub statement: String,
    pub measure: Option<String>,
    pub target: Option<String>,
    pub current: Option<String>,
    pub target_date: Option<String>,
}

/// A project guardrail, in the field a new decision reads.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Guardrail {
    pub statement: String,
}

/// What a project is trying to achieve, and what it must not do.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GoalsAndGuardrails {
    pub goals: Vec<Goal>,
    pub guardrails: Vec<Guardrail>,
}

/// The words a new decision is written in. A client may pass the reader's language.
#[derive(Debug, Clone)]
pub struct NewDecisionLabels {
    pub title: String,
    pub recommendation: String,
    pub option_label: String,
    pub outcome_criterion: String,
    /// The two options to fill in, above "Do nothing".
    pub options: [String; 2],
    pub do_nothing: String,
    pub guardrails_heading: String,
    pub guardrail_rule: String,
}

impl Default for NewDecisionLabels {
    fn default() -> Self {
        Self {
            title: "Decision".into(),
            recommendation: "We recommend #1, accepting [the trade-off].".into(),
            option_label: "Option".into(),
            outcome_criterion: "Outcome".into(),
            options: ["Option 1".into(), "Option 2".into()],
            do_nothing: "Do nothing".into(),
            guardrails_heading: "Guardrails".into(),
            guardrail_rule: "An option that breaks one is rated -- (Disqualifying).".into(),
        }
    }
}

/// One criterion column of a new decision, and the goal it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Criterion {
    pub letter: String,
    pub name: String,
    pub goal_id: Option<String>,
}

/// What a new decision is filed with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewDecision {
    pub title: String,
    pub description: String,
    pub criteria: Vec<Criterion>,
}

/// The longest criterion heading, in the UTF-16 units web counts.
const CRITERION_NAME_MAX: usize = 60;

/// A goal's statement as a short column heading.
fn criterion_name(statement: &str) -> String {
    let one_line = statement.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.encode_utf16().count() <= CRITERION_NAME_MAX {
        return one_line;
    }
    let mut units = 0;
    let kept: String = one_line
        .chars()
        .take_while(|ch| {
            units += ch.len_utf16();
            units < CRITERION_NAME_MAX
        })
        .collect();
    format!("{}…", kept.trim_end())
}

/// A goal's measure, target, current value and date as one phrase; empty when it has none.
fn measure_phrase(goal: &Goal) -> String {
    [
        ("measure", &goal.measure),
        ("target", &goal.target),
        ("current", &goal.current),
        ("by", &goal.target_date),
    ]
    .into_iter()
    .filter_map(|(word, value)| {
        let value = value.as_deref().filter(|value| !value.is_empty())?;
        Some(format!("{word}: {value}"))
    })
    .collect::<Vec<_>>()
    .join("; ")
}

/// A decision ready to fill in: the recommendation placeholder, the Decision with two options and
/// "Do nothing", the grid with the project's goals as criteria and every cell rated `~`, a line per
/// criterion naming its goal, and the guardrails. With no goals there is one "Outcome" column.
pub fn new_decision(
    title: &str,
    project: &GoalsAndGuardrails,
    labels: &NewDecisionLabels,
) -> NewDecision {
    let title = match title.trim() {
        "" => labels.title.clone(),
        title => title.to_string(),
    };
    // Each criterion's name, what its line under the grid says, and its goal.
    let columns: Vec<(String, String, Option<String>)> = if project.goals.is_empty() {
        let outcome = &labels.outcome_criterion;
        vec![(outcome.clone(), outcome.clone(), None)]
    } else {
        let column = |goal: &Goal| {
            let about = match measure_phrase(goal).as_str() {
                "" => goal.statement.clone(),
                measure => format!("{} ({measure})", goal.statement),
            };
            (
                criterion_name(&goal.statement),
                about,
                Some(goal.id.clone()),
            )
        };
        project.goals.iter().map(column).collect()
    };

    let [first, second] = &labels.options;
    let names = [first, second, &labels.do_nothing];
    let unrated = GridCell {
        rating: Some("~".into()),
        text: String::new(),
    };
    let grid = DecisionGrid {
        option_label: labels.option_label.clone(),
        criteria: columns.iter().map(|(name, ..)| name.clone()).collect(),
        options: names
            .iter()
            .map(|name| GridOption {
                name: (*name).clone(),
                cells: vec![unrated.clone(); columns.len()],
            })
            .collect(),
    };

    let key: Vec<String> = columns
        .iter()
        .map(|(name, about, _)| format!("- **{name}:** {about}"))
        .collect();
    let mut blocks = vec![
        labels.recommendation.clone(),
        format!("**Decision:** {title}"),
        format!(
            "- **1.** {first} (recommended)\n- **2.** {second}\n- **3.** {}",
            labels.do_nothing
        ),
        serialize_grid(&grid),
        key.join("\n"),
    ];
    if !project.guardrails.is_empty() {
        let mut lines = vec![format!(
            "**{}:** {}",
            labels.guardrails_heading, labels.guardrail_rule
        )];
        lines.extend(
            project
                .guardrails
                .iter()
                .map(|rail| format!("- {}", rail.statement)),
        );
        blocks.push(lines.join("\n"));
    }

    NewDecision {
        title,
        description: blocks.join("\n\n"),
        criteria: (0u32..)
            .zip(columns)
            .map(|(index, (name, _, goal_id))| Criterion {
                letter: column_letter(index),
                name,
                goal_id,
            })
            .collect(),
    }
}

// ─── The decided record ──────────────────────────────────────────────────────────────────────

/// The option a decision settled on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChosenOption {
    pub number: u32,
    pub text: String,
}

/// The `**Decided:** 2 — Wait` record: where it sits in the description, and the number it holds.
///
/// Web's `^\*\*Decided:\*\*\s*(\d{1,2})(?:\s+[—-]\s+(.*))?$`, multiline.
fn decided_line(description: &str) -> Option<(std::ops::Range<usize>, u32)> {
    const LABEL: &str = "**Decided:**";
    let line_end = |from: usize| {
        description[from..]
            .find(['\n', '\r'])
            .map_or(description.len(), |at| from + at)
    };
    description.match_indices(LABEL).find_map(|(start, _)| {
        if !(start == 0 || description[..start].ends_with(['\n', '\r'])) {
            return None;
        }
        let rest = description[start + LABEL.len()..].trim_start();
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if !(1..=2).contains(&digits) {
            return None;
        }
        let number = rest[..digits].parse().ok()?;
        let after_number = description.len() - rest.len() + digits;
        let tail = &description[after_number..];
        // ` — text`: space, a dash, space, then the rest of that line.
        let dashed = tail.trim_start();
        let text = (dashed.len() < tail.len())
            .then(|| dashed.strip_prefix(['—', '-']))
            .flatten()
            .filter(|text| text.starts_with(char::is_whitespace));
        let end = match text {
            Some(text) => line_end(description.len() - text.trim_start().len()),
            None if line_end(after_number) == after_number => after_number,
            None => return None,
        };
        Some((start..end, number))
    })
}

/// Which option was chosen: the one recorded on the description, else the latest reply (oldest
/// first) that picks one the way a tap on a card does. `None` while the decision is open, or when
/// the description holds no Decision.
pub fn chosen_option(description: &str, replies: &[String]) -> Option<ChosenOption> {
    let options = parse(description)?.options;
    let number = match decided_line(description) {
        Some((_, number)) => number,
        None => replies
            .iter()
            .rev()
            .find_map(|reply| chosen_number(reply, &options))?,
    };
    options
        .into_iter()
        .find(|option| option.number == number)
        .map(|option| ChosenOption {
            number,
            text: option.text,
        })
}

/// The description with the choice recorded, replacing an earlier record; `None` when it offers no
/// such option.
pub fn record_decided(description: &str, number: u32) -> Option<String> {
    let options = parse(description)?.options;
    let option = options.iter().find(|option| option.number == number)?;
    let line = format!("**Decided:** {}", crate::decisions::reply(option));
    Some(match decided_line(description) {
        Some((at, _)) => format!(
            "{}{line}{}",
            &description[..at.start],
            &description[at.end..]
        ),
        None => format!("{}\n\n{line}", description.trim_end()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASKED: &str = "**Decision:** Pick\n\n- **1.** Costs $1,400\n- **2.** Wait";

    #[test]
    fn adev_1800_a_second_choice_replaces_the_first_record() {
        let first = record_decided(ASKED, 2).expect("2 is offered");
        assert_eq!(first, format!("{ASKED}\n\n**Decided:** 2 — Wait"));
        let second = record_decided(&first, 1).expect("1 is offered");
        assert_eq!(second, format!("{ASKED}\n\n**Decided:** 1 — Costs $1,400"));
        assert_eq!(chosen_option(&second, &[]).map(|c| c.number), Some(1));
        assert_eq!(record_decided(ASKED, 3), None);
        assert_eq!(record_decided("no question", 1), None);
    }

    #[test]
    fn adev_1800_only_a_whole_line_is_a_record() {
        for (text, number) in [
            ("**Decided:** 2", Some(2)),
            ("a\n**Decided:**12 - b\nc", Some(12)),
            ("so **Decided:** 2", None),
            ("**Decided:** 123", None),
            ("**Decided:** 2nd", None),
            ("**Decided:** 2 —Wait", None),
            ("**Decided:** soon", None),
        ] {
            assert_eq!(decided_line(text).map(|(_, n)| n), number, "{text:?}");
        }
    }

    #[test]
    fn adev_1800_a_long_goal_is_a_short_heading() {
        assert_eq!(criterion_name("  Keep\n risk  low "), "Keep risk low");
        assert_eq!(criterion_name(&"a".repeat(60)), "a".repeat(60));
        assert_eq!(
            criterion_name(&"a".repeat(61)),
            format!("{}…", "a".repeat(59))
        );
    }

    #[test]
    fn adev_1800_an_escaped_grid_reads_back_as_it_was_written() {
        let grid = DecisionGrid {
            option_label: String::new(),
            criteria: vec!["a | b".into(), "c \\ d".into()],
            options: vec![GridOption {
                name: "one".into(),
                cells: vec![GridCell {
                    rating: Some("+".into()),
                    text: "x \\| y".into(),
                }],
            }],
        };
        let written = serialize_grid(&grid);
        let read = parse_grid(&written).expect("a grid").grid;
        assert_eq!(read.option_label, "Option");
        assert_eq!(read.criteria, grid.criteria);
        assert_eq!(read.options[0].cells[0], grid.options[0].cells[0]);
        assert_eq!(read.options[0].cells[1], GridCell::default());
    }
}
