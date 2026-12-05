//! Windows' own strings, carried by the catalog (ADEV-554).
//!
//! astrid-windows' `Strings/en-US/Resources.resw` has ~900 names, most of them `x:Uid` property
//! forms (`account_2.Text`, `foo.[using:Microsoft.UI.Xaml.Automation]AutomationProperties.Name`).
//! The generated Windows resw carried only what the core emits plus the shared section, so a
//! language Windows wanted to ship was hundreds of names short. `hoist-windows-strings` writes the
//! third section, `strings/windows/`: every Windows name the other two sections do not already
//! generate, under Windows' OWN spelling, generated into the Windows resw only.
//!
//! Where each language's words come from, in order:
//!
//! 1. German: Windows' own reviewed `de-DE` resw;
//! 2. a core or shared catalog entry with the same English;
//! 3. an astrid-web locale entry with the same English;
//! 4. `strings/windows/agent-translations/<tag>.json`, written by an agent for this catalog (Jon,
//!    2026-12-05) and listed in `strings/windows/review.json` so a native speaker can spot-check
//!    every one. They are a committed input, so a correction survives a re-run.
//!
//! A name with no words in some language is listed in `strings/windows/todo.json`, which is how an
//! agent knows what is left to translate; it is deleted when nothing is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::strings::SOURCE;

fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read {}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("{} is not JSON: {err}", path.display()))
}

fn unxml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else { break };
        let entity = &rest[1..end];
        let replacement = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|n| n.parse().ok()))
                .and_then(char::from_u32),
        };
        match replacement {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A `.resw` as name → value. Entries with a `type` or `mimetype` are not strings.
fn read_resw(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut source = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read {}: {err}", path.display()))?;
    while let Some(open) = source.find("<!--") {
        let Some(close) = source[open..].find("-->") else {
            break;
        };
        source.replace_range(open..open + close + 3, "");
    }
    let mut table = BTreeMap::new();
    let mut rest = source.as_str();
    while let Some(at) = rest.find("<data ") {
        rest = &rest[at + 6..];
        let Some(tag_end) = rest.find('>') else { break };
        let attributes = &rest[..tag_end];
        rest = &rest[tag_end + 1..];
        let (Some(value_open), Some(value_close)) = (rest.find("<value>"), rest.find("</value>"))
        else {
            break;
        };
        // A `<data>` with no `<value>` of its own would make the next one's value ours.
        if rest.find("<data ").is_some_and(|next| next < value_open) {
            continue;
        }
        let value = &rest[value_open + 7..value_close];
        rest = &rest[value_close + 8..];
        if attributes.contains("type=") || attributes.contains("mimetype=") {
            continue;
        }
        let Some(name_at) = attributes.find("name=\"") else {
            continue;
        };
        let name = &attributes[name_at + 6..];
        let Some(name_end) = name.find('"') else {
            continue;
        };
        table.insert(unxml(&name[..name_end]), unxml(value));
    }
    Ok(table)
}

/// The form two strings are compared in when asking "is this the same words": case, surrounding
/// space, a trailing ellipsis and the placeholder syntax all differ between the catalogs for
/// reasons that are not about meaning (`Custom…` and `{0}` against `Custom...` and `{count}`).
fn same_words(text: &str) -> String {
    let mut stripped = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '{' => {
                depth += 1;
                stripped.push(' ');
            }
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 => stripped.push(c),
            _ => {}
        }
    }
    stripped
        .trim_end_matches(['.', '…'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The `{name}`s of a message, in order of first appearance. `None` for ICU plural/select syntax,
/// which cannot be moved between formats by renaming.
fn names_in(text: &str) -> Option<Vec<String>> {
    let mut found: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let close = rest.find('}')?;
        let name = &rest[..close];
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        if !found.iter().any(|seen| seen == name) {
            found.push(name.to_string());
        }
        rest = &rest[close + 1..];
    }
    Some(found)
}

/// The distinct `{0}`-style positions Windows uses, in order.
fn positions(text: &str) -> Vec<usize> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else { break };
        if let Ok(n) = rest[..close].parse::<usize>() {
            found.insert(n);
        }
        rest = &rest[close + 1..];
    }
    found.into_iter().collect()
}

/// Whether a generated English string is not Windows' own: different `{0}` positions, or different
/// words once case, a trailing ellipsis and the placeholder syntax are set aside.
fn means_something_else(windows: &str, generated: &str) -> bool {
    positions(windows) != positions(generated) || same_words(windows) != same_words(generated)
}

/// `{0}` → `{arg0}`: the catalog is ICU with named arguments, and Windows' positions are named.
fn named(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else {
            out.push('{');
            break;
        };
        match rest[..close].parse::<usize>() {
            Ok(n) => out.push_str(&format!("{{arg{n}}}")),
            Err(_) => out.push_str(&format!("{{{}}}", &rest[..close])),
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// A translation from another catalog (named arguments), rewritten into this section's `{argN}`:
/// the source English's i-th distinct argument is Windows' i-th distinct position. A shape that
/// does not line up is refused rather than guessed at.
fn rewrite(translation: &str, source_english: &str, windows_english: &str) -> Option<String> {
    let from = names_in(source_english)?;
    let to = positions(windows_english);
    if from.len() != to.len() {
        return None;
    }
    let used = names_in(translation)?;
    if used.iter().any(|name| !from.contains(name)) || from.iter().any(|name| !used.contains(name))
    {
        return None;
    }
    let mut out = String::new();
    let mut rest = translation;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open + 1..];
        let close = rest.find('}')?;
        let index = from.iter().position(|name| name == &rest[..close])?;
        out.push_str(&format!("{{arg{}}}", to[index]));
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn flatten_into(prefix: &str, value: &Value, out: &mut BTreeMap<String, String>) {
    match value {
        Value::String(text) => {
            out.insert(prefix.to_string(), text.clone());
        }
        Value::Object(map) => {
            for (key, inner) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_into(&path, inner, out);
            }
        }
        _ => {}
    }
}

fn strings_of(path: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Ok(Value::Object(map)) = read_json(path) {
        for (key, value) in map {
            if let Value::String(text) = value {
                out.insert(key, text);
            }
        }
    }
    out
}

/// One source of translations: its English, by words, and its words per language.
struct Source {
    english: BTreeMap<String, String>,
    by_words: BTreeMap<String, String>,
    per_language: BTreeMap<String, BTreeMap<String, String>>,
}

impl Source {
    fn new(
        english: BTreeMap<String, String>,
        per_language: BTreeMap<String, BTreeMap<String, String>>,
    ) -> Self {
        let mut by_words = BTreeMap::new();
        for (key, text) in &english {
            let words = same_words(text);
            if !words.is_empty() {
                by_words.entry(words).or_insert_with(|| key.clone());
            }
        }
        Source {
            english,
            by_words,
            per_language,
        }
    }

    fn translate(&self, tag: &str, windows_english: &str) -> Option<String> {
        let key = self.by_words.get(&same_words(windows_english))?;
        let value = self.per_language.get(tag)?.get(key)?;
        rewrite(value, self.english.get(key)?, windows_english)
    }
}

fn object(rows: impl IntoIterator<Item = (String, Value)>) -> Value {
    Value::Object(rows.into_iter().collect::<Map<String, Value>>())
}

fn write(dir: &Path, name: &str, value: &Value) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    std::fs::write(dir.join(name), text).map_err(|err| format!("cannot write {name}: {err}"))
}

fn strs(items: impl IntoIterator<Item = String>) -> Value {
    Value::Array(items.into_iter().map(Value::String).collect())
}

/// `cargo xtask hoist-windows-strings [--windows <astrid-windows>] [--web <astrid-web>]`
pub fn hoist(root: &Path, args: &[String]) -> ExitCode {
    let after = |flag: &str, default: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("..").join(default))
    };
    match run(
        root,
        &after("--windows", "astrid-windows"),
        &after("--web", "astrid-web"),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn run(root: &Path, windows_repo: &Path, web_repo: &Path) -> Result<(), String> {
    let strings = root.join(SOURCE);
    let dir = strings.join("windows");
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("cannot create {}: {err}", dir.display()))?;

    let locales_json = read_json(&strings.join("locales.json"))?;
    let locales: Vec<(String, String)> = locales_json["locales"]
        .as_array()
        .ok_or("strings/locales.json has no `locales`")?
        .iter()
        .map(|row| {
            let at = |field: &str| row[field].as_str().unwrap_or_default().to_string();
            (at("tag"), at("web"))
        })
        .collect();

    let resw = |tag: &str| {
        windows_repo
            .join("app/Astrid.App/Strings")
            .join(tag)
            .join("Resources.resw")
    };
    let english = read_resw(&resw("en-US"))?;
    let german = read_resw(&resw("de-DE"))?;

    // What the other two sections already generate, read from the generated English file so a
    // plural's `_other` is counted as the name it is. On a re-run that file also holds the names
    // this section wrote, which are this section's to keep.
    let generated = read_resw(&strings.join("generated/windows/en-US/Resources.resw"))?;
    let previous: BTreeSet<String> = read_json(&dir.join("catalog.json"))
        .ok()
        .and_then(|catalog| {
            catalog["keys"]
                .as_object()
                .map(|keys| keys.keys().cloned().collect())
        })
        .unwrap_or_default();
    // A name the other sections generate is still Windows' own when Windows' English means
    // something else (ADEV-564): `{0} finished` under a shared `Completed` lost the count in every
    // language. Windows' word then shadows the shared one in the Windows resw.
    let mine: Vec<&String> = english
        .keys()
        .filter(|name| {
            previous.contains(*name)
                || generated
                    .get(*name)
                    .is_none_or(|theirs| means_something_else(&english[*name], theirs))
        })
        .collect();

    let mut core_english = strings_of(&strings.join("en.json"));
    core_english.extend(strings_of(&strings.join("shared/en.json")));
    let mut core_words = BTreeMap::new();
    let mut web_words = BTreeMap::new();
    for (tag, web) in &locales {
        let mut words = strings_of(&strings.join(format!("{tag}.json")));
        words.extend(strings_of(
            &strings.join("shared").join(format!("{tag}.json")),
        ));
        core_words.insert(tag.clone(), words);
        let mut flat = BTreeMap::new();
        if let Ok(nested) = read_json(
            &web_repo
                .join("lib/i18n/locales")
                .join(format!("{web}.json")),
        ) {
            flatten_into("", &nested, &mut flat);
        }
        web_words.insert(tag.clone(), flat);
    }
    let web_english = web_words.get("en").cloned().unwrap_or_default();
    let core = Source::new(core_english, core_words);
    let web = Source::new(web_english, web_words);

    // One file per language, `agent-translations/<tag>.json`: name → words. Agent-written, and so
    // every entry in them is what a native speaker is asked to spot-check.
    let mut agent = Map::new();
    let agent_dir = dir.join("agent-translations");
    for (tag, _) in &locales {
        let path = agent_dir.join(format!("{tag}.json"));
        if path.is_file() {
            agent.insert(tag.clone(), read_json(&path)?);
        }
    }
    let agent = Value::Object(agent);

    let mut catalog: BTreeMap<String, Value> = BTreeMap::new();
    let mut tables: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
    let mut agent_used: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut todo: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    let mut by_source = [0usize; 4];

    for name in mine {
        let text = &english[name];
        let spots = positions(text);
        catalog.insert(
            name.clone(),
            if spots.is_empty() {
                object([])
            } else {
                object([(
                    "args".to_string(),
                    strs(spots.iter().map(|n| format!("arg{n}"))),
                )])
            },
        );
        let named_english = named(text);
        tables
            .entry("en".to_string())
            .or_default()
            .insert(name.clone(), Value::String(named_english.clone()));

        for (tag, _) in &locales {
            if tag == "en" {
                continue;
            }
            let mut words: Option<String> = None;
            if tag == "de" {
                if let Some(reviewed) = german.get(name).filter(|value| !value.is_empty()) {
                    if positions(reviewed) == spots {
                        words = Some(named(reviewed));
                        by_source[0] += 1;
                    }
                }
            }
            if words.is_none() {
                words = core.translate(tag, text);
                by_source[1] += usize::from(words.is_some());
            }
            if words.is_none() {
                words = web.translate(tag, text);
                by_source[2] += usize::from(words.is_some());
            }
            if words.is_none() {
                if let Some(written) = agent[tag][name].as_str() {
                    words = Some(written.to_string());
                    agent_used
                        .entry(tag.clone())
                        .or_default()
                        .insert(name.clone());
                    by_source[3] += 1;
                }
            }
            let words = words.unwrap_or_else(|| {
                todo.entry(name.clone())
                    .or_insert_with(|| (text.clone(), Vec::new()))
                    .1
                    .push(tag.clone());
                named_english.clone()
            });
            tables
                .entry(tag.clone())
                .or_default()
                .insert(name.clone(), Value::String(words));
        }
    }

    write(
        &dir,
        "catalog.json",
        &object([
            (
                "$comment".to_string(),
                Value::String(
                    "Windows' own resw names (ADEV-554), generated into the Windows resw only and \
                     spelled exactly as Windows spells them. See strings/README.md."
                        .to_string(),
                ),
            ),
            ("keys".to_string(), object(catalog.clone())),
        ]),
    )?;
    for (tag, _) in &locales {
        let table = tables.remove(tag).unwrap_or_default();
        write(&dir, &format!("{tag}.json"), &object(table))?;
    }
    let agent_keys: BTreeSet<&String> = agent_used.values().flatten().collect();
    let list = |wanted: bool| {
        strs(
            catalog
                .keys()
                .filter(|name| agent_keys.contains(name) == wanted)
                .cloned(),
        )
    };
    write(
        &dir,
        "provenance.json",
        &object([
            ("harvested".to_string(), list(false)),
            ("authored".to_string(), list(true)),
            ("englishOnly".to_string(), Value::Array(Vec::new())),
        ]),
    )?;
    let mut review = vec![(
        "$comment".to_string(),
        Value::String(
            "Every translation an agent wrote for the Windows section (Jon, 2026-12-05), by \
             language, for a native-speaker spot-check. The words are in agent-translations/<tag>.json."
                .to_string(),
        ),
    )];
    for (tag, names) in &agent_used {
        review.push((tag.clone(), strs(names.iter().cloned())));
    }
    write(&dir, "review.json", &object(review))?;
    write(
        &dir,
        "resw-keys.json",
        &object([
            (
                "$comment".to_string(),
                Value::String(format!(
                    "The names of astrid-windows' Strings/en-US/Resources.resw, {} of them: what \
                     every generated Windows language has to carry (check-strings).",
                    english.len()
                )),
            ),
            ("keys".to_string(), strs(english.keys().cloned())),
            (
                "positions".to_string(),
                object(english.iter().filter_map(|(name, text)| {
                    let spots = positions(text);
                    (!spots.is_empty()).then(|| {
                        (
                            name.clone(),
                            Value::Array(
                                spots.into_iter().map(|n| Value::from(n as u64)).collect(),
                            ),
                        )
                    })
                })),
            ),
        ]),
    )?;

    let todo_path = dir.join("todo.json");
    if todo.is_empty() {
        let _ = std::fs::remove_file(&todo_path);
    } else {
        write(
            &dir,
            "todo.json",
            &object(todo.iter().map(|(name, (text, missing))| {
                (
                    name.clone(),
                    object([
                        ("english".to_string(), Value::String(text.clone())),
                        ("missing".to_string(), strs(missing.iter().cloned())),
                    ]),
                )
            })),
        )?;
    }

    println!(
        "{} Windows names; {} already generated by the other sections; {} hoisted.",
        english.len(),
        english.len() - catalog.len(),
        catalog.len()
    );
    println!(
        "words from: Windows de-DE {}, core/shared {}, astrid-web {}, agent {}",
        by_source[0], by_source[1], by_source[2], by_source[3]
    );
    if todo.is_empty() {
        println!("every language is complete.");
    } else {
        println!(
            "{} name(s) still have no words in some language: strings/windows/todo.json",
            todo.len()
        );
    }
    Ok(())
}
