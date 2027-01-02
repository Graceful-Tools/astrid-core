//! Decision cards and trade-off grids — the two markdown shapes a comment draws richly.
//!
//! A comment can ask a question as a *Decision*: a bold `**Decision:**` paragraph followed by a
//! list of marked options, which a shell draws as cards a reader taps instead of typing an answer.
//! A table whose body cells all lead with a rating (`++`, `~`, `🔴`) is a *trade-off grid*, which a
//! shell draws coloured. Anything that is not exactly one of these two shapes stays plain markdown.
//!
//! Ported from `astrid-web/lib/comment-formats.ts`, canonical here since ADEV-1800, with
//! `contracts/fixtures/decisions.json` generated from this module by `cargo xtask
//! gen-core-contracts`. Editing a grid and recording a choice is [`crate::decision_grid`].
//! The reference recogniser on Apple is `astrid-ios`
//! `Packages/AstridCore/Sources/AstridCore/Decision.swift`; the format itself is
//! `astrid-web/docs/PRODUCT_CONTRACT.md` §8, taught in `docs/DECISIONS.md`.
//!
//! The rule was implemented twice before this — Swift (280 LOC) and TypeScript (231) — and Android,
//! Windows and VS Code would each have written a third, fourth and fifth copy (task efae6297).
//! Not to be confused with [`crate`]'s unrelated namesake in `astrid_core::external::decisions`,
//! which is what an external-sync pass decides about a remote item.
//!
//! **No regex crate, on purpose.** This crate builds for `wasm32-unknown-unknown` and the browser
//! downloads it, so the patterns are hand-rolled against the TypeScript they mirror — alternative
//! by alternative, in the order it tries them, lookaheads included. Where that order matters it is
//! said so at the code.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------------------------
// Ratings
// ---------------------------------------------------------------------------------------------

/// What a rating token means: the word for it, and where it sits worst-to-best.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingStyle {
    /// The key a shell translates: `tasks.tradeoffRatings.<labelKey>` on web.
    pub label_key: &'static str,
    /// The English word, for a shell with no translation of it yet.
    pub label: &'static str,
    /// 0 (worst) to 4 (best). The key is drawn in this order, as Apple draws it; it is NOT the
    /// order of [`RATINGS`], which is the order the tokens are *parsed* in.
    pub rank: u8,
}

const fn style(label_key: &'static str, label: &'static str, rank: u8) -> RatingStyle {
    RatingStyle {
        label_key,
        label,
        rank,
    }
}

/// Every rating token, **in the order [`parse_rating`] tries them** — the TypeScript's
/// `--|-|~|\+\+|\+|🔴|🟡|🟢`. Longest first within a family, so `--` is never read as `-` and `++`
/// never as `+`. Sort by [`RatingStyle::rank`] to draw the key.
pub const RATINGS: &[(&str, RatingStyle)] = &[
    ("--", style("veryPoor", "Disqualifying", 0)),
    ("-", style("poor", "Poor", 1)),
    ("~", style("mixed", "Mixed", 2)),
    ("++", style("veryGood", "Decisive", 4)),
    ("+", style("good", "Good", 3)),
    ("🔴", style("poor", "Poor", 1)),
    ("🟡", style("mixed", "Mixed", 2)),
    ("🟢", style("good", "Good", 3)),
];

/// The five rating words, worst to best — web's `RATING_LABEL_KEYS`.
pub const RATING_LABEL_KEYS: [&str; 5] = ["veryPoor", "poor", "mixed", "good", "veryGood"];

/// What a [`RatingStyle::label_key`] is a leaf of, so the catalog can name the whole key.
///
/// A rating's key is a leaf and not a whole key — web looks up
/// `tasks.tradeoffRatings.veryPoor` — so the string catalog cannot be built from
/// [`RATING_LABEL_KEYS`] alone, and the prefix being written down in three clients' source is how
/// one of them comes to spell it differently (task 1bdf84d7).
pub const RATING_KEY_PREFIX: &str = "tasks.tradeoffRatings";

/// What one rating token means, or `None` for anything that is not one.
pub fn rating_style(token: &str) -> Option<RatingStyle> {
    RATINGS
        .iter()
        .find(|(candidate, _)| *candidate == token)
        .map(|(_, style)| *style)
}

/// One row of the key a shell draws beside a grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingEntry {
    pub token: &'static str,
    pub label_key: &'static str,
    pub label: &'static str,
    pub rank: u8,
}

/// Every token and what it means, for a shell drawing the key. Ordered by [`RatingStyle::rank`],
/// then by token, so the key reads worst to best however [`RATINGS`] is ordered for parsing.
pub fn rating_key() -> Vec<RatingEntry> {
    let mut entries: Vec<RatingEntry> = RATINGS
        .iter()
        .map(|(token, style)| RatingEntry {
            token,
            label_key: style.label_key,
            label: style.label,
            rank: style.rank,
        })
        .collect();
    entries.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.token.cmp(b.token)));
    entries
}

/// A cell's leading rating and the words after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rating {
    pub rating: String,
    pub rest: String,
}

/// Split a leading rating token off a cell's text.
///
/// The token must be followed by whitespace or end the cell — the TypeScript's `(?=\s|$)` — so
/// `++cheap` carries no rating at all. An alternation falls through to the next token when its
/// lookahead fails rather than giving up, which is why `+` is tried after `++`.
pub fn parse_rating(cell: &str) -> Option<Rating> {
    let text = cell.trim();
    for (token, _) in RATINGS {
        if let Some(rest) = text.strip_prefix(*token) {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                return Some(Rating {
                    rating: (*token).to_string(),
                    rest: rest.trim().to_string(),
                });
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Trade-off grids
// ---------------------------------------------------------------------------------------------

/// Is this table a trade-off grid?
///
/// Every non-empty body cell after the first column must carry a rating, at least one must exist,
/// and a table of bare `-` placeholders does not count — that is somebody's empty template, not a
/// judgement about anything.
pub fn is_tradeoff_grid(rows: &[Vec<String>]) -> bool {
    let mut rated = 0usize;
    let mut all_bare_dash = true;
    for row in rows {
        for cell in row.iter().skip(1) {
            if cell.trim().is_empty() {
                continue;
            }
            let Some(rating) = parse_rating(cell) else {
                return false;
            };
            rated += 1;
            if !(rating.rating == "-" && rating.rest.is_empty()) {
                all_bare_dash = false;
            }
        }
    }
    rated > 0 && !all_bare_dash
}

/// A table read as a grid, in one answer: whether it is one, what each body cell rates, and each
/// row's option name. Everything a shell needs to draw it, decided here rather than per shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grid {
    pub is_grid: bool,
    /// Per row, the cells after the first column; `None` for one that carries no rating, which
    /// includes an empty cell.
    pub cells: Vec<Vec<Option<Rating>>>,
    /// Per row, the first column without the marker its writer put in front.
    pub row_names: Vec<String>,
}

/// Read a table's body rows as a grid. `rows` is each body row's cell text, first column included.
pub fn read_grid(rows: &[Vec<String>]) -> Grid {
    Grid {
        is_grid: is_tradeoff_grid(rows),
        cells: rows
            .iter()
            .map(|row| {
                row.iter()
                    .skip(1)
                    .map(|cell| parse_rating(cell))
                    .collect::<Vec<_>>()
            })
            .collect(),
        row_names: rows
            .iter()
            .map(|row| row.first().map(|cell| row_name(cell)).unwrap_or_default())
            .collect(),
    }
}

/// A grid row's option name without the marker its writer put in front (`A. Lisbon` → `Lisbon`);
/// the grid numbers its rows itself, as the cards do.
pub fn row_name(text: &str) -> String {
    match row_marker_len(text) {
        Some(len) => text[len..].trim().to_string(),
        None => text.trim().to_string(),
    }
}

/// The byte length of a leading row marker — `A. `, `2) `, `C: `, or a marker standing alone
/// (`B`) — the TypeScript's `^\s*(?:[A-Za-z]|\d{1,2})(?:[.):](?:\s+|$)|\s*$)`.
///
/// `\d{1,2}` is greedy and then backtracks, so `12. Twelve` takes both digits while `1. Go` takes
/// the one there is. A marker with no space after it is not a marker: `A.Lisbon` is a name.
fn row_marker_len(text: &str) -> Option<usize> {
    let body = text.trim_start();
    let leading = text.len() - body.len();
    for &marker in marker_lengths(body)? {
        let rest = &body[marker..];
        // `[.):]` then whitespace or the end of the text.
        if let Some(after) = rest.strip_prefix(['.', ')', ':']) {
            if after.is_empty() {
                return Some(leading + marker + 1);
            }
            let tail = after.trim_start();
            if tail.len() < after.len() {
                return Some(leading + marker + 1 + (after.len() - tail.len()));
            }
        }
        // Or the marker alone, `\s*$`: the match runs to the end, so the name is empty.
        if rest.trim().is_empty() {
            return Some(text.len());
        }
    }
    None
}

/// The byte length of a leading marker followed by its punctuation and then space or the end —
/// the web's `PUNCTUATED_MARKER`, `^\s*(?:[A-Za-z]|\d{1,2})[.):](?:\s+|$)`, which
/// `markdown::render` uses to drop a grid row's marker from its runs (AWTD-1626) — its only
/// caller, so it leaves the browser build with the renderer (task 4d05306d).
#[cfg(feature = "markdown")]
pub(crate) fn punctuated_marker_len(text: &str) -> Option<usize> {
    let body = text.trim_start();
    let leading = text.len() - body.len();
    for &marker in marker_lengths(body)? {
        let Some(after) = body[marker..].strip_prefix(['.', ')', ':']) else {
            continue;
        };
        let tail = after.trim_start();
        if after.is_empty() || tail.len() < after.len() {
            return Some(leading + marker + 1 + (after.len() - tail.len()));
        }
    }
    None
}

/// Is this text a marker and nothing else — the web's `BARE_MARKER`,
/// `^\s*(?:[A-Za-z]|\d{1,2})[.):]?\s*$` (AWTD-1626)? Read only by `markdown::render`.
#[cfg(feature = "markdown")]
pub(crate) fn is_bare_marker(text: &str) -> bool {
    let body = text.trim();
    let Some(lengths) = marker_lengths(body) else {
        return false;
    };
    lengths.iter().any(|&marker| {
        let rest = &body[marker..];
        rest.is_empty() || matches!(rest, "." | ")" | ":")
    })
}

/// The marker lengths to try at the start of `body`, longest first: two digits then one, or the
/// single letter there is. `None` when it starts with neither.
fn marker_lengths(body: &str) -> Option<&'static [usize]> {
    /// `\d{1,2}` is greedy and then backtracks, so two digits are tried before one.
    const TWO_THEN_ONE: &[usize] = &[2, 1];
    const ONE: &[usize] = &[1];

    let digits = body.chars().take_while(char::is_ascii_digit).count();
    if digits >= 2 {
        return Some(TWO_THEN_ONE);
    }
    // One digit, or the single letter — either way there is only one length to try.
    (digits == 1 || body.chars().next().is_some_and(|c| c.is_ascii_alphabetic())).then_some(ONE)
}

/// The letter over a grid's criterion column, from 0: A … Z, then AA, AB, as a spreadsheet does.
pub fn column_letter(index: u32) -> String {
    let mut name = String::new();
    let mut i = i64::from(index);
    while i >= 0 {
        name.insert(0, char::from(b'A' + (i % 26) as u8));
        i = i / 26 - 1;
    }
    name
}

// ---------------------------------------------------------------------------------------------
// Decisions
// ---------------------------------------------------------------------------------------------

/// One option a Decision offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DecisionOption {
    /// The marker as the asker wrote it, upper case: `A`, or `1`. A reply leading with it still
    /// chooses this option, whatever number it ended up with.
    pub letter: String,
    /// Its place in the list, from 1 — what the card shows and what [`reply`] leads with.
    pub number: u32,
    pub text: String,
    pub recommended: bool,
}

/// A comment read as a Decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    /// The markdown before the `Decision:` paragraph.
    pub before: String,
    /// The paragraph after the bold `Decision:` label.
    pub prompt: String,
    pub options: Vec<DecisionOption>,
    /// The markdown after the option list.
    pub after: String,
}

/// Read a comment body as a Decision, or `None` when it is not exactly that shape.
///
/// Fewer than two options is not a question, an item without a bold marker means the list is prose,
/// and a Decision drawn as code is somebody *explaining* the format — all three stay plain markdown.
pub fn parse(content: &str) -> Option<Decision> {
    if content.is_empty() {
        return None;
    }
    let lines: Vec<&str> = content.split('\n').collect();
    let code = code_lines(&lines);
    let head_index =
        (0..lines.len()).find(|&i| !code[i] && decision_head(lines[i].trim()).is_some())?;

    let mut prompt_lines = vec![decision_head(lines[head_index].trim())?.to_string()];
    let mut i = head_index + 1;
    // The paragraph runs to the first blank line or list item.
    while i < lines.len() && !lines[i].trim().is_empty() && !is_list_line(lines[i]) {
        prompt_lines.push(lines[i].trim().to_string());
        i += 1;
    }
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }

    let mut options: Vec<DecisionOption> = Vec::new();
    // Options drawn as code are an example, not answers.
    while i < lines.len() && !code[i] && is_list_line(lines[i]) {
        // Every item must start with a bold letter or number, or this list is not the options.
        let (letter, text) = option_line(lines[i])?;
        let stripped = without_recommended(&text).map(|head| head.trim().to_string());
        let recommended = stripped.is_some();
        let text = stripped.unwrap_or(text);
        options.push(DecisionOption {
            letter,
            number: options.len() as u32 + 1,
            text,
            recommended,
        });
        i += 1;
    }
    if options.len() < 2 {
        return None;
    }

    Some(Decision {
        before: lines[..head_index].join("\n").trim().to_string(),
        prompt: prompt_lines.join(" ").trim().to_string(),
        options,
        after: lines[i..].join("\n").trim().to_string(),
    })
}

/// The comment a tap on a card posts. Options are numbered in order, whatever marker the asker
/// wrote, and the reply leads with the number.
pub fn reply(option: &DecisionOption) -> String {
    if option.text.is_empty() {
        option.number.to_string()
    } else {
        format!("{} — {}", option.number, option.text)
    }
}

/// The number of the option a reply picks: the number it starts with, or the marker the asker
/// wrote, alone or followed by a space or punctuation.
///
/// `2 — Wait`, `1. go`, `b` and `C — Something else` choose. `2nd thoughts` and `10 minutes` with
/// no tenth option do not, and neither does `Béatrice doit vérifier`: the lead has to end at
/// something that is not a letter or a number **in any script**, or every word beginning with a
/// Latin letter would answer the question.
pub fn chosen_number(reply: &str, options: &[DecisionOption]) -> Option<u32> {
    let body = reply.trim_start();
    let lead: String = body
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if lead.is_empty() {
        return None;
    }
    if body[lead.len()..]
        .chars()
        .next()
        .is_some_and(char::is_alphanumeric)
    {
        return None;
    }
    if lead.chars().all(|c| c.is_ascii_digit()) {
        let number: u32 = lead.parse().ok()?;
        return options
            .iter()
            .any(|option| option.number == number)
            .then_some(number);
    }
    let upper = lead.to_uppercase();
    options
        .iter()
        .find(|option| option.letter == upper)
        .map(|option| option.number)
}

// ---------------------------------------------------------------------------------------------
// The line shapes the parser reads
// ---------------------------------------------------------------------------------------------

/// `^\*\*Decision:\*\*\s*(.*)$` over an already-trimmed line: the prompt's first line.
fn decision_head(trimmed: &str) -> Option<&str> {
    Some(trimmed.strip_prefix("**Decision:**")?.trim_start())
}

/// `^\s*(?:[-*+]|\d+[.)])\s+` — what is left of a line after its list marker, or `None` when it
/// carries none.
fn strip_list_prefix(line: &str) -> Option<&str> {
    let body = line.trim_start();
    let rest = match body.strip_prefix(['-', '*', '+']) {
        Some(rest) => rest,
        None => {
            let digits = body.chars().take_while(char::is_ascii_digit).count();
            if digits == 0 {
                return None;
            }
            body[digits..].strip_prefix(['.', ')'])?
        }
    };
    // `\s+`: at least one, and the match takes the whole run.
    rest.starts_with(char::is_whitespace)
        .then(|| rest.trim_start())
}

fn is_list_line(line: &str) -> bool {
    strip_list_prefix(line).is_some()
}

/// An option item's marker and its text — the TypeScript's
/// `(?:\*\*([A-Za-z]|\d{1,2})(?:[.):])?\*\*[.):]?)\s*(.*)$` after the list marker.
///
/// The punctuation may sit inside the bold (`**A.**`), just after it (`**A**.`) or not be there at
/// all (`**A**`); the optional group is greedy, so the inside is tried first.
fn option_line(line: &str) -> Option<(String, String)> {
    let body = strip_list_prefix(line)?;
    let after_bold = body.strip_prefix("**")?;
    for &marker in marker_lengths(after_bold)? {
        let letter = &after_bold[..marker];
        let rest = &after_bold[marker..];
        let inside = rest.strip_prefix(['.', ')', ':']).unwrap_or(rest);
        for candidate in [inside, rest] {
            if let Some(tail) = candidate.strip_prefix("**") {
                let text = tail.strip_prefix(['.', ')', ':']).unwrap_or(tail);
                return Some((letter.to_uppercase(), text.trim().to_string()));
            }
        }
    }
    None
}

/// `\s*\(recommended\)\s*$`, case-insensitively: what is left of an option's text without it, or
/// `None` when it does not end that way.
fn without_recommended(text: &str) -> Option<&str> {
    const TOKEN: &str = "(recommended)";
    let end = text.trim_end();
    let cut = end.len().checked_sub(TOKEN.len())?;
    if !end.is_char_boundary(cut) {
        return None;
    }
    let (head, tail) = end.split_at(cut);
    tail.eq_ignore_ascii_case(TOKEN).then_some(head)
}

/// Leading whitespace in columns, a tab running to the next multiple of four.
fn indent_width(line: &str) -> usize {
    let mut width = 0;
    for ch in line.chars() {
        match ch {
            ' ' => width += 1,
            '\t' => width += 4 - (width % 4),
            _ => break,
        }
    }
    width
}

/// The fence a line opens, or `None`.
///
/// A fence may open inside a list item (`` - ```markdown ``), and a backtick fence's info string
/// cannot hold a backtick — which is what makes a one-line ```` ```span``` ```` not a fence.
fn fence_opener(line: &str) -> Option<String> {
    let (body, after_marker) = match strip_list_prefix(line) {
        Some(body) => (body, true),
        None => (line, false),
    };
    // Without a list marker in front, four columns of indent makes it code, not a fence.
    if !after_marker && indent_width(line) >= 4 {
        return None;
    }
    let trimmed = body.trim_start();
    let run = fence_run(trimmed)?;
    if run.starts_with('`') && trimmed[run.len()..].contains('`') {
        return None;
    }
    Some(run)
}

/// The fence a line closes, or `None`: `^(`{3,}|~{3,})\s*$` over the trimmed line, which is a
/// fence run with nothing after it.
fn fence_close(trimmed: &str) -> Option<String> {
    let run = fence_run(trimmed)?;
    trimmed[run.len()..].trim().is_empty().then_some(run)
}

/// The run of three or more backticks or tildes a string starts with.
pub(crate) fn fence_run(text: &str) -> Option<String> {
    let first = text.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let run: String = text.chars().take_while(|c| *c == first).collect();
    (run.len() >= 3).then_some(run)
}

/// Which lines markdown draws as code: inside a ``` or ~~~ fence, or indented four columns.
///
/// A Decision written there is an example of the format, not a question somebody is asking, and
/// answering it would post a comment nobody wanted.
fn code_lines(lines: &[&str]) -> Vec<bool> {
    let mut code = vec![false; lines.len()];
    let mut fence: Option<String> = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(open) = &fence {
            code[i] = true;
            // A fence closes on its own character, at its own length or longer.
            if let Some(close) = fence_close(line.trim()) {
                if close.starts_with(open.chars().next().unwrap_or('`'))
                    && close.len() >= open.len()
                {
                    fence = None;
                }
            }
            continue;
        }
        if let Some(open) = fence_opener(line) {
            fence = Some(open);
            code[i] = true;
            continue;
        }
        // Indented code cannot interrupt a paragraph, so it needs a blank line or more code above.
        let after_break = i == 0 || lines[i - 1].trim().is_empty() || code[i - 1];
        if !line.trim().is_empty() && indent_width(line) >= 4 && after_break {
            code[i] = true;
        }
    }
    code
}

#[cfg(test)]
mod tests {
    /// The only test here reads two of the renderer's helpers, so the import goes with it.
    #[cfg(feature = "markdown")]
    use super::*;

    /// Both functions are the renderer's, so this goes with it (task 4d05306d).
    #[cfg(feature = "markdown")]
    #[test]
    fn markers_for_a_grid_row_as_the_web_reads_them_awtd_1626() {
        assert_eq!(punctuated_marker_len("A. Lisbon"), Some(3));
        assert_eq!(punctuated_marker_len("12) x"), Some(4));
        assert_eq!(punctuated_marker_len("2)"), Some(2));
        assert_eq!(punctuated_marker_len("A.Lisbon"), None);
        assert_eq!(punctuated_marker_len("123. x"), None);
        assert_eq!(punctuated_marker_len("I am"), None);
        assert!(is_bare_marker(" B "));
        assert!(is_bare_marker("12:"));
        assert!(!is_bare_marker("Bo"));
        assert!(!is_bare_marker("123"));
    }
}
