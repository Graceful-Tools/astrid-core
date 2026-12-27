//! One string catalog, generated into every platform's format (task 1bdf84d7).
//!
//! `strings/` is the source: `catalog.json` says what each key interpolates, `locales.json` says
//! what the twelve languages are called on each platform, and `<locale>.json` holds the words.
//! `gen-strings` writes `strings/generated/`, and `check-strings` is the gate — exactly the shape
//! `gen-design` and `check-design` already have, for the same reason: a generated file that is
//! committed can be reviewed in a diff, and a check that regenerates and compares cannot be fooled
//! by a hand edit.
//!
//! ## Why the keys are respelled, and not the same way everywhere
//!
//! The core's keys are dotted, and they are dotted in a way that **cannot be nested**:
//! `filter.due` is a filter's own title AND the parent of `filter.due.today`. A JSON tree cannot
//! hold a string and an object at one path, next-intl resolves `t('filter.due.today')` by walking
//! the tree, and the Windows PRI compiler refuses a flat resource whose name is also a scope. So:
//!
//! | Platform | Key | Why |
//! |---|---|---|
//! | web | `filter_due_today` | next-intl walks `.` as a path, so a dotted key cannot be flat |
//! | Android | `filter_due_today` | a resource id is `[A-Za-z0-9_]` |
//! | Windows | `filter_due_today` | the PRI compiler refuses a name that is also a scope — and the shipped `Strings.Get` already does this exact swap |
//! | Apple | `filter.due.today` | `.strings` keys are opaque, so the core's own spelling survives |
//!
//! ## Why the arguments are positional everywhere but web
//!
//! The catalog is ICU with NAMED arguments — `Every {count} days`, `on the {ordinal} {weekday}`.
//! Three of the four formats have no names: `.resw` is `String.Format`'s `{0}`, Android is
//! `%1$s`, Apple is `%1$@`. So the catalog declares each key's arguments **in order**
//! (`catalog.json`), and that order is the contract. It is astrid-windows' `Converters.cs`, which
//! is the only shell assembling a repeat summary today — `repeat.on_month_and_day` is the month
//! and *then* the day, and swapping them would silently reword a shipped build.
//!
//! A language that reorders the words is exactly why the positional forms are *numbered*
//! (`%2$s` before `%1$s` is legal and correct); nothing here has to reorder anything.
//!
//! ## Plurals
//!
//! A locale's value may be an object of CLDR categories (`one`, `other`, …) instead of a string,
//! and `catalog.json` marks that key `"plural": true`. Every format below renders it natively —
//! ICU inline for web, `<plurals>` for Android, a `.stringsdict` for Apple, and one flat resource
//! per category for Windows, which has no plural resource at all.
//!
//! Five keys declare one (task 3564db06): the four `repeat.every_n_*` cadences and
//! `format.ordinal`. **Which** category a number selects is not this generator's business and is
//! not in `strings/` — it is `astrid_rules::plurals::category`, which is also what
//! [`problems`] checks a key's forms against.
//!
//! ## Ordinals
//!
//! `"ordinal": true` says those categories are CLDR's ordinal ones rather than its cardinal ones.
//! "3rd" is `few` in English and "3 weeks" is `other`, so a format that applied the wrong set
//! would write "3th" — which reads as a typo rather than as the wrong rule.
//!
//! Only web can select one natively (ICU `selectordinal`). The other three formats have no ordinal
//! resource at all, so an ordinal key reaches them as one flat resource per category and the client
//! picks. See [`KeySpec::ordinal`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::Value;

use crate::design::sha256;

/// Where the catalog lives, for the messages that tell somebody what to edit.
pub const SOURCE: &str = "strings";

/// One of the twelve languages, and what each platform calls it.
struct Locale {
    tag: String,
    name: String,
    web: String,
    apple: String,
    android: String,
    windows: String,
}

/// Which half of the catalog a key is in (AITD-662).
///
/// `strings/` holds the keys this core emits; `strings/shared/` holds the strings the clients
/// carry in common that no core function returns ("Close", "Delete list"). Both are generated into
/// the same files and held to the same checks, with one exception: only a CORE key has to be
/// emitted, since that is what makes it a key of this core rather than a client's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Section {
    #[default]
    Core,
    Shared,
    /// Windows' own resw names (ADEV-554): spelled the way Windows spells them (`account_2.Text`),
    /// generated into the Windows resw and nowhere else.
    Windows,
}

/// Where the shared section lives, inside `SOURCE`.
const SHARED: &str = "shared";

/// Where the Windows section lives, inside `SOURCE`.
const WINDOWS: &str = "windows";

/// What `catalog.json` says about one key.
#[derive(Debug, Default)]
struct KeySpec {
    /// The arguments it interpolates, in the order every positional format numbers them.
    args: Vec<String>,
    /// Whether its value is an object of CLDR plural categories rather than a string.
    plural: bool,
    /// Whether those categories are the **ordinal** ones rather than the cardinal ones
    /// (task 3564db06). "3rd" is `few` in English and "3 weeks" is `other`; a format that applied
    /// the wrong set would write "3th" and look like a typo rather than a bug.
    ///
    /// Only web can select an ordinal natively (ICU `selectordinal`). Android's `<plurals>`, a
    /// `.stringsdict` and a `.resw` are all cardinal-only or flat, so an ordinal key goes to those
    /// three as one resource per category and the client asks
    /// `astrid_rules::plurals::category(locale, Ordinal, n)` which to use. That is not a
    /// shortcoming of this generator: those platforms have no ordinal plural at all.
    ordinal: bool,
    /// Which half of the catalog declared it.
    section: Section,
}

/// One key's words in one language.
enum Message {
    Simple(String),
    /// CLDR category (`one`, `other`, …) to words. Kept sorted so output is stable.
    Plural(BTreeMap<String, String>),
}

impl Message {
    /// The form to use where a format cannot express a plural at all. `other` is the only category
    /// every language has.
    fn representative(&self) -> &str {
        match self {
            Message::Simple(text) => text,
            Message::Plural(forms) => forms
                .get("other")
                .or_else(|| forms.values().next())
                .map(String::as_str)
                .unwrap_or_default(),
        }
    }
}

/// The whole of `strings/`, read and checked for internal agreement.
struct Catalog {
    locales: Vec<Locale>,
    keys: BTreeMap<String, KeySpec>,
    /// Locale tag → key → words.
    messages: BTreeMap<String, BTreeMap<String, Message>>,
    /// The names of astrid-windows' `Strings/en-US/Resources.resw`, which every generated Windows
    /// language has to carry (`strings/windows/resw-keys.json`). Empty when there is no Windows
    /// section.
    resw_keys: Vec<String>,
    /// The `{0}`-style positions Windows' own English uses, by name, for the names that have any
    /// (`strings/windows/resw-keys.json`'s `positions`). `check-strings` holds each generated
    /// language to them (ADEV-564).
    resw_positions: BTreeMap<String, Vec<usize>>,
}

// ── Reading the source ──────────────────────────────────────────────────────────────────────────

fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read {}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("{} is not JSON: {err}", path.display()))
}

fn string_field(object: &Value, field: &str, where_: &str) -> Result<String, String> {
    object
        .get(field)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("{where_} has no string `{field}`"))
}

fn read_catalog(root: &Path) -> Result<Catalog, String> {
    let dir = root.join(SOURCE);

    let locales_json = read_json(&dir.join("locales.json"))?;
    let rows = locales_json
        .get("locales")
        .and_then(Value::as_array)
        .ok_or("strings/locales.json has no `locales` array")?;
    let mut locales = Vec::new();
    for row in rows {
        let tag = string_field(row, "tag", "a row of strings/locales.json")?;
        let at = |field: &str| string_field(row, field, &format!("locale {tag}"));
        locales.push(Locale {
            name: at("name")?,
            web: at("web")?,
            apple: at("apple")?,
            android: at("android")?,
            windows: at("windows")?,
            tag,
        });
    }
    if locales.is_empty() {
        return Err("strings/locales.json names no locales".to_string());
    }

    let core = read_keys(&dir.join("catalog.json"), Section::Core)?;
    let shared_dir = dir.join(SHARED);
    let shared = if shared_dir.join("catalog.json").is_file() {
        read_keys(&shared_dir.join("catalog.json"), Section::Shared)?
    } else {
        BTreeMap::new()
    };
    let mut keys = merge_sections(core, shared).map_err(|found| found.join("\n"))?;

    let windows_dir = dir.join(WINDOWS);
    let has_windows = windows_dir.join("catalog.json").is_file();
    let mut resw_keys = Vec::new();
    let mut resw_positions = BTreeMap::new();
    if has_windows {
        for (key, spec) in read_keys(&windows_dir.join("catalog.json"), Section::Windows)? {
            if keys.contains_key(&key) {
                return Err(format!(
                    "{key} is in strings/{WINDOWS}/catalog.json and in another section; a key \
                     belongs to one section"
                ));
            }
            keys.insert(key, spec);
        }
        let listed = read_json(&windows_dir.join("resw-keys.json"))?;
        resw_keys = listed
            .get("keys")
            .and_then(Value::as_array)
            .ok_or("strings/windows/resw-keys.json has no `keys` array")?
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        if let Some(Value::Object(positions)) = listed.get("positions") {
            for (name, spots) in positions {
                let spots = spots
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_u64)
                    .map(|n| n as usize)
                    .collect();
                resw_positions.insert(name.clone(), spots);
            }
        }
    }

    let mut messages = BTreeMap::new();
    for locale in &locales {
        let mut table = read_messages(&dir.join(format!("{}.json", locale.tag)), &locale.tag)?;
        if has_windows {
            let path = windows_dir.join(format!("{}.json", locale.tag));
            for (key, message) in read_messages(&path, &locale.tag)? {
                if keys.get(&key).map(|spec| spec.section) != Some(Section::Windows) {
                    return Err(format!(
                        "{} has words for {key}, which strings/{WINDOWS}/catalog.json does not declare",
                        path.display()
                    ));
                }
                table.insert(key, message);
            }
        }
        if shared_dir.join("catalog.json").is_file() {
            let path = shared_dir.join(format!("{}.json", locale.tag));
            for (key, message) in read_messages(&path, &locale.tag)? {
                // Words for a key the shared catalog does not declare would be generated under
                // nobody's contract — or, for a core key, silently replace the core's own words.
                if keys.get(&key).map(|spec| spec.section) != Some(Section::Shared) {
                    return Err(format!(
                        "{} has words for {key}, which strings/{SHARED}/catalog.json does not declare",
                        path.display()
                    ));
                }
                table.insert(key, message);
            }
        }
        messages.insert(locale.tag.clone(), table);
    }

    Ok(Catalog {
        locales,
        keys,
        messages,
        resw_keys,
        resw_positions,
    })
}

/// One section's `catalog.json`: each key and what it interpolates.
fn read_keys(path: &Path, section: Section) -> Result<BTreeMap<String, KeySpec>, String> {
    let catalog_json = read_json(path)?;
    let entries = catalog_json
        .get("keys")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{} has no `keys` object", path.display()))?;
    let mut keys: BTreeMap<String, KeySpec> = BTreeMap::new();
    for (key, spec) in entries {
        let args = match spec.get("args") {
            None => Vec::new(),
            Some(Value::Array(names)) => names
                .iter()
                .map(|name| {
                    name.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| format!("{key}'s args must be strings"))
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err(format!("{key}'s `args` is not an array")),
        };
        keys.insert(
            key.clone(),
            KeySpec {
                args,
                plural: spec.get("plural").and_then(Value::as_bool).unwrap_or(false),
                ordinal: spec
                    .get("ordinal")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                section,
            },
        );
    }
    Ok(keys)
}

/// One section's words in one language.
fn read_messages(path: &Path, tag: &str) -> Result<BTreeMap<String, Message>, String> {
    let words = read_json(path)?;
    let words = words
        .as_object()
        .ok_or_else(|| format!("{} is not an object of keys", path.display()))?;
    let mut table = BTreeMap::new();
    for (key, value) in words {
        let message = match value {
            Value::String(text) => Message::Simple(text.clone()),
            Value::Object(forms) => Message::Plural(
                forms
                    .iter()
                    .map(|(category, text)| {
                        text.as_str()
                            .map(|text| (category.clone(), text.to_string()))
                            .ok_or_else(|| format!("{key} in {tag} has a non-string form"))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            _ => return Err(format!("{key} in {tag} is neither words nor forms")),
        };
        table.insert(key.clone(), message);
    }
    Ok(table)
}

/// The two sections as one table of keys, or every key both of them declare (AITD-662).
///
/// One key, one section: read into one map, the second would silently replace the first, and which
/// words a client got would depend on reading order.
fn merge_sections(
    mut core: BTreeMap<String, KeySpec>,
    shared: BTreeMap<String, KeySpec>,
) -> Result<BTreeMap<String, KeySpec>, Vec<String>> {
    let both: Vec<String> = shared
        .keys()
        .filter(|key| core.contains_key(*key))
        .map(|key| {
            format!(
                "{key} is in both strings/catalog.json and strings/{SHARED}/catalog.json; a key \
                 belongs to one section"
            )
        })
        .collect();
    if !both.is_empty() {
        return Err(both);
    }
    core.extend(shared);
    Ok(core)
}

// ── What the catalog has to say about itself ────────────────────────────────────────────────────

/// Everything wrong with the catalog, as sentences somebody can act on.
///
/// All of it at once rather than the first failure: a run that reports one missing key, is fixed,
/// and then reports the next is a translator's afternoon.
fn problems(catalog: &Catalog) -> Vec<String> {
    let mut problems = Vec::new();

    // 1. THE ACCEPTANCE: every key the core emits is in the catalog. This is the half that makes
    //    the catalog a contract rather than a file — a key added to `astrid-rules` and not here is
    //    a word no client can say, and it reaches the screen as the key itself.
    let emitted = astrid_rules::copy::keys();
    for key in &emitted {
        match catalog.keys.get(key).map(|spec| spec.section) {
            Some(Section::Core) => {}
            None => problems.push(format!(
                "{key} is emitted by this core and is not in strings/catalog.json"
            )),
            // Left in the shared section, a key the core emits would escape the very check above
            // the day it left the shared catalog too (AITD-662).
            Some(Section::Shared) => problems.push(format!(
                "{key} is emitted by this core, so it belongs in strings/catalog.json, not in \
                 strings/{SHARED}/catalog.json"
            )),
            Some(Section::Windows) => problems.push(format!(
                "{key} is emitted by this core, so it belongs in strings/catalog.json, not in \
                 strings/{WINDOWS}/catalog.json"
            )),
        }
    }
    // And nothing more: a key nobody emits is twelve translations that will never be read, and it
    // would sit there for ever because nothing would ever ask for it. The SHARED section is the
    // one exemption (AITD-662): its keys are the clients' own words, which no core function
    // returns, and the clients asking for them is what keeps them read.
    for (key, spec) in &catalog.keys {
        if spec.section == Section::Core && !emitted.contains(key) {
            problems.push(format!(
                "{key} is in strings/catalog.json but no longer emitted by this core"
            ));
        }
    }

    // Three of the four formats spell a key with underscores for its dots, so `a.b_c` and `a_b.c`
    // are ONE resource on web, Android and Windows, and whichever was written last would win
    // (AITD-662). Only Apple would tell them apart.
    let mut flat: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (key, spec) in &catalog.keys {
        // A Windows-section name is already a resource name, and exists nowhere else. It may
        // share one with a portable key: that is the override (ADEV-564), and the Windows resw
        // carries the Windows word.
        if spec.section == Section::Windows {
            continue;
        }
        flat.entry(underscored(key)).or_default().push(key);
    }
    for (name, keys) in flat {
        if keys.len() > 1 {
            problems.push(format!(
                "{} are all `{name}` on web, Android and Windows; rename all but one",
                keys.join(" and ")
            ));
        }
    }

    // 1b. Windows takes the generated resw by copying folders, so every language it ships has to
    //     carry every name its own English resw has (ADEV-554). A name missing from one language is
    //     a string that language's users read in the fallback, or as the name itself.
    for locale in &catalog.locales {
        let carried = windows_names(catalog, locale);
        for name in &catalog.resw_keys {
            if !carried.contains(name) {
                problems.push(format!(
                    "{name} is in astrid-windows' Strings/en-US/Resources.resw \
                     (strings/{WINDOWS}/resw-keys.json) but strings/generated/windows/{}/Resources.resw \
                     would not carry it",
                    locale.windows
                ));
            }
        }
    }

    // 1c. A name Windows' English gives `{0}`s is generated with the same ones, in every language
    //     (ADEV-564). A shared "Completed" under Windows' `{0} finished` dropped the count in all
    //     twelve, and nothing said so.
    for locale in &catalog.locales {
        let rows: BTreeMap<String, String> = windows_rows(catalog, locale).into_iter().collect();
        for (name, want) in &catalog.resw_positions {
            if let Some(text) = rows.get(name) {
                let got = numbered(text);
                if &got != want {
                    problems.push(format!(
                        "{name} in strings/generated/windows/{}/Resources.resw uses positions \
                         {got:?}, but astrid-windows' Strings/en-US/Resources.resw uses {want:?}; \
                         give Windows its own word in strings/{WINDOWS}/ (ADEV-564)",
                        locale.windows
                    ));
                }
            }
        }
    }

    for locale in &catalog.locales {
        let table = &catalog.messages[&locale.tag];
        for (key, spec) in &catalog.keys {
            let Some(message) = table.get(key) else {
                problems.push(format!("{key} has no words in {}", locale.tag));
                continue;
            };

            // 2. A plural key is plural in every language or in none of them: the categories differ
            //    per language, but whether a key HAS categories is the key's own business.
            match (spec.plural, message) {
                (true, Message::Simple(_)) => problems.push(format!(
                    "{key} is marked plural but {} holds one string",
                    locale.tag
                )),
                (false, Message::Plural(_)) => problems.push(format!(
                    "{key} holds plural forms in {} but is not marked plural in catalog.json",
                    locale.tag
                )),
                _ => {}
            }
            if let Message::Plural(forms) = message {
                if !forms.contains_key("other") {
                    problems.push(format!(
                        "{key} in {} has no `other` form, which every language needs",
                        locale.tag
                    ));
                }
                // And every other form is a category something can ask for. A row spelled `One`
                // or `plural` is unreachable: `astrid_rules::plurals::category` never returns it,
                // so the lookup falls back to `other` and the language silently loses its rule.
                // A language is free to carry FEWER categories than its rule can return — the
                // Romance millions form spells the same words as `other` — but not other ones.
                for category in forms.keys() {
                    if !astrid_rules::plurals::CATEGORIES.contains(&category.as_str()) {
                        problems.push(format!(
                            "{key} in {} has a form called `{category}`, which is not a CLDR \
                             category — nothing will ever look it up",
                            locale.tag
                        ));
                    }
                }
            }

            // 3. Every language interpolates the same arguments. A translation that dropped
            //    `{count}` would render "Every days", and one that invented `{name}` would render
            //    the brace. Both are silent in every format.
            //
            //    An argument it invented is checked PER FORM, because any form carrying one is
            //    wrong. An argument it never uses is checked across the forms TOGETHER, because a
            //    plural's singular arm leaving the count out is not an omission, it is the point:
            //    English says "Every day", not "Every 1 day".
            let mut used: Vec<&str> = Vec::new();
            for form in forms_of(message) {
                for name in placeholders(form) {
                    if !spec.args.iter().any(|arg| arg == name) {
                        problems.push(format!(
                            "{key} in {} interpolates {{{name}}}, which catalog.json does not declare",
                            locale.tag
                        ));
                    }
                    if !used.contains(&name) {
                        used.push(name);
                    }
                }
            }
            for arg in &spec.args {
                if !used.iter().any(|name| name == arg) {
                    problems.push(format!(
                        "{key} in {} never uses {{{arg}}}, which catalog.json declares",
                        locale.tag
                    ));
                }
            }
        }
    }

    problems
}

/// Whether `provenance.json` still accounts for every key, and only for keys.
///
/// Its three lists have to partition the catalog. A key added by hand and not recorded there is a
/// translation whose evidence nobody can tell apart from a harvested one — which is the difference
/// between "a shipped translation" and "written by whoever added the key, wanting review".
fn provenance_problems(root: &Path, catalog: &Catalog) -> Vec<String> {
    let mut problems = Vec::new();
    for (section, relative) in [
        (Section::Core, format!("{SOURCE}/provenance.json")),
        (
            Section::Shared,
            format!("{SOURCE}/{SHARED}/provenance.json"),
        ),
        (
            Section::Windows,
            format!("{SOURCE}/{WINDOWS}/provenance.json"),
        ),
    ] {
        let keys: Vec<String> = catalog
            .keys
            .iter()
            .filter(|(_, spec)| spec.section == section)
            .map(|(key, _)| key.clone())
            .collect();
        // No shared section at all is a legal catalog; an empty core section is not, but that is
        // the emitted-keys check's business.
        if section != Section::Core && keys.is_empty() {
            continue;
        }
        match read_json(&root.join(&relative)) {
            Ok(value) => problems.extend(partition_problems(&relative, &value, &keys)),
            Err(_) => problems.push(format!("{relative} is missing or is not JSON")),
        }
    }
    problems
}

/// Whether one section's provenance file partitions exactly that section's keys.
fn partition_problems(relative: &str, value: &Value, keys: &[String]) -> Vec<String> {
    let mut recorded: Vec<String> = Vec::new();
    for list in ["harvested", "authored", "englishOnly"] {
        let Some(entries) = value.get(list).and_then(Value::as_array) else {
            return vec![format!("{relative} has no `{list}` array")];
        };
        recorded.extend(entries.iter().filter_map(Value::as_str).map(str::to_string));
    }

    let mut problems = Vec::new();
    for key in keys {
        if !recorded.contains(key) {
            problems.push(format!(
                "{key} is in the catalog but {relative} does not say where its translations came \
                 from"
            ));
        }
    }
    for key in &recorded {
        if !keys.contains(key) {
            problems.push(format!(
                "{relative} records {key}, which is not in that section of the catalog"
            ));
        }
    }
    problems
}

fn forms_of(message: &Message) -> Vec<&str> {
    match message {
        Message::Simple(text) => vec![text.as_str()],
        Message::Plural(forms) => forms.values().map(String::as_str).collect(),
    }
}

/// The `{name}`s in a message, in the order they appear.
fn placeholders(message: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = message;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else { break };
        let name = &rest[..close];
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            found.push(name);
        }
        rest = &rest[close + 1..];
    }
    found
}

/// The distinct `{0}`-style positions in a message, in order.
fn numbered(message: &str) -> Vec<usize> {
    let mut found = BTreeSet::new();
    let mut rest = message;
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

// ── Respelling a key and a message for one platform ─────────────────────────────────────────────

/// A dotted key as a flat resource name. The swap astrid-windows' `Strings.Get` already makes.
fn underscored(key: &str) -> String {
    key.replace('.', "_")
}

/// A message with its named arguments replaced by `render(index)`, numbering them by the order
/// `catalog.json` declares rather than the order this language happens to use them in.
fn positional(message: &str, args: &[String], render: impl Fn(usize) -> String) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else {
            out.push('{');
            break;
        };
        let name = &rest[..close];
        match args.iter().position(|arg| arg == name) {
            Some(index) => out.push_str(&render(index)),
            // An unknown brace is left exactly as it was. `problems` has already reported it, and
            // mangling it here would make the report harder to act on.
            None => {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The keys every platform carries: all of them but the Windows section's, whose names are
/// Windows' own resource names and mean nothing anywhere else (ADEV-554).
fn portable_keys(catalog: &Catalog) -> impl Iterator<Item = (&String, &KeySpec)> {
    catalog
        .keys
        .iter()
        .filter(|(_, spec)| spec.section != Section::Windows)
}

/// A key's name in a `.resw`: flattened, unless it is already Windows' own spelling.
fn resw_name(key: &str, spec: &KeySpec) -> String {
    if spec.section == Section::Windows {
        key.to_string()
    } else {
        underscored(key)
    }
}

/// A plural's forms as a `.resw` carries them: **every category any language uses**, so the name
/// set is the same in all twelve folders (ADEV-554). Windows copies the folders and its own English
/// resw has `_one`, `_two`, `_few` and `_other` for each; a language whose rule never selects a
/// category (Japanese has no `one`) gets that name spelled as its `other`, which nothing reads.
fn resw_forms(
    catalog: &Catalog,
    key: &str,
    forms: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let other = forms
        .get("other")
        .or_else(|| forms.values().next())
        .cloned()
        .unwrap_or_default();
    let mut every: BTreeMap<String, String> = BTreeMap::new();
    for table in catalog.messages.values() {
        if let Some(Message::Plural(theirs)) = table.get(key) {
            for category in theirs.keys() {
                every.insert(category.clone(), other.clone());
            }
        }
    }
    every.extend(forms.clone());
    every
}

/// The names the Windows section spells for itself.
fn windows_owned(catalog: &Catalog) -> BTreeSet<&str> {
    catalog
        .keys
        .iter()
        .filter(|(_, spec)| spec.section == Section::Windows)
        .map(|(key, _)| key.as_str())
        .collect()
}

/// Whether Windows' own word replaces this portable key's in the resw: the Windows section has a
/// name that is the same resource (`stats_completed` for `stats.completed`, ADEV-564).
fn shadowed(key: &str, spec: &KeySpec, owned: &BTreeSet<&str>) -> bool {
    spec.section != Section::Windows && owned.contains(resw_name(key, spec).as_str())
}

/// Every resource name `windows()` writes for a language — plural keys as one name per category.
fn windows_names(catalog: &Catalog, locale: &Locale) -> Vec<String> {
    let table = &catalog.messages[&locale.tag];
    let owned = windows_owned(catalog);
    let mut names = Vec::new();
    for (key, spec) in &catalog.keys {
        if shadowed(key, spec, &owned) {
            continue;
        }
        let name = resw_name(key, spec);
        match table.get(key) {
            None => {}
            Some(Message::Simple(_)) => names.push(name),
            Some(Message::Plural(forms)) => names.extend(
                resw_forms(catalog, key, forms)
                    .into_keys()
                    .map(|category| format!("{name}_{category}")),
            ),
        }
    }
    names
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Android's own escaping on top of XML's: an apostrophe or a quote in the text ends the resource
/// unless it is backslashed, and a leading `@` or `?` is read as a reference.
fn escape_android(text: &str) -> String {
    let escaped = escape_xml(text).replace('\'', "\\'").replace('"', "\\\"");
    match escaped.chars().next() {
        Some('@') | Some('?') => format!("\\{escaped}"),
        _ => escaped,
    }
}

fn escape_strings_file(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

// ── The four formats ────────────────────────────────────────────────────────────────────────────

fn stamped(open: &str, close: &str, body: &str) -> String {
    format!(
        "{open} GENERATED by `cargo xtask gen-strings` from astrid-core strings/. Do not edit.{close}\n\
         {open} body-sha256: {}{close}\n{body}",
        sha256(body)
    )
}

/// next-intl messages: flat, underscored, ICU left exactly as the catalog wrote it.
fn web(catalog: &Catalog, locale: &Locale) -> String {
    let table = &catalog.messages[&locale.tag];
    let mut body = String::from("{\n");
    body.push_str(
        "  \"$generated\": \"by `cargo xtask gen-strings` from astrid-core strings/. Do not edit.\",\n",
    );
    let mut rows: Vec<String> = Vec::new();
    for (key, spec) in portable_keys(catalog) {
        let Some(message) = table.get(key) else {
            continue;
        };
        let value = match message {
            Message::Simple(text) => text.clone(),
            // ICU's own plural syntax, which next-intl parses natively. The argument it switches
            // on is the first one declared, since that is the one a count can be.
            Message::Plural(forms) => {
                let on = spec.args.first().map(String::as_str).unwrap_or("count");
                let arms: Vec<String> = forms
                    .iter()
                    .map(|(category, text)| format!("{category} {{{text}}}"))
                    .collect();
                // `selectordinal` is a different rule set, not a different spelling: ICU's
                // `plural` would answer `other` for English's 3 and write "3th".
                let select = if spec.ordinal {
                    "selectordinal"
                } else {
                    "plural"
                };
                format!("{{{on}, {select}, {}}}", arms.join(" "))
            }
        };
        rows.push(format!(
            "  {}: {}",
            serde_json::to_string(&underscored(key)).unwrap_or_default(),
            serde_json::to_string(&value).unwrap_or_default()
        ));
    }
    body.push_str(&rows.join(",\n"));
    body.push_str("\n}\n");
    body
}

/// Apple's `Localizable.strings`: the core's dotted keys, positional `%n$@`.
fn apple_strings(catalog: &Catalog, locale: &Locale) -> String {
    let table = &catalog.messages[&locale.tag];
    let mut body = String::new();
    for (key, spec) in portable_keys(catalog) {
        let Some(message) = table.get(key) else {
            continue;
        };
        let render = |index: usize| format!("%{}$@", index + 1);
        // An ORDINAL key has no home in the .stringsdict — Apple's only rule type is cardinal — so
        // its categories go here flat, `<key>.one` … `<key>.other`, and the client picks with
        // `astrid_rules::plurals::category`. The same shape Windows gets, for the same reason.
        if spec.ordinal {
            if let Message::Plural(forms) = message {
                for (category, text) in forms {
                    body.push_str(&format!(
                        "\"{}.{}\" = \"{}\";\n",
                        escape_strings_file(key),
                        escape_strings_file(category),
                        escape_strings_file(&positional(text, &spec.args, render))
                    ));
                }
                continue;
            }
        }
        // A cardinal plural lives in the .stringsdict beside this file; what goes here is the
        // fallback a build with no dictionary falls through to, which is the `other` form.
        let text = positional(message.representative(), &spec.args, render);
        body.push_str(&format!(
            "\"{}\" = \"{}\";\n",
            escape_strings_file(key),
            escape_strings_file(&text)
        ));
    }
    body
}

/// The `.stringsdict` beside it, written only when something is plural — an empty one is a file
/// for Xcode to ask questions about.
fn apple_stringsdict(catalog: &Catalog, locale: &Locale) -> Option<String> {
    let table = &catalog.messages[&locale.tag];
    let mut entries = String::new();
    for (key, spec) in portable_keys(catalog) {
        let Some(Message::Plural(forms)) = table.get(key) else {
            continue;
        };
        // `NSStringPluralRuleType` is Apple's only rule type, and it is cardinal. An ordinal key
        // therefore cannot live here at all; `apple_strings` writes its categories flat instead.
        if spec.ordinal {
            continue;
        }
        let on = spec.args.first().map(String::as_str).unwrap_or("count");
        let index = spec.args.iter().position(|arg| arg == on).unwrap_or(0) + 1;
        entries.push_str(&format!(
            "\t<key>{}</key>\n\t<dict>\n\t\t<key>NSStringLocalizedFormatKey</key>\n\t\t<string>%#@{on}@</string>\n\t\t<key>{on}</key>\n\t\t<dict>\n\t\t\t<key>NSStringFormatSpecTypeKey</key>\n\t\t\t<string>NSStringPluralRuleType</string>\n\t\t\t<key>NSStringFormatValueTypeKey</key>\n\t\t\t<string>{index}$@</string>\n",
            escape_xml(key)
        ));
        for (category, text) in forms {
            let text = positional(text, &spec.args, |at| format!("%{}$@", at + 1));
            entries.push_str(&format!(
                "\t\t\t<key>{}</key>\n\t\t\t<string>{}</string>\n",
                escape_xml(category),
                escape_xml(&text)
            ));
        }
        entries.push_str("\t\t</dict>\n\t</dict>\n");
    }
    if entries.is_empty() {
        return None;
    }
    Some(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<!-- GENERATED by `cargo xtask gen-strings` from astrid-core strings/ ({}). Do not edit. -->\n<plist version=\"1.0\">\n<dict>\n{entries}</dict>\n</plist>\n",
        locale.tag
    ))
}

/// Android's `strings.xml`: underscored ids, `%n$s`, and real `<plurals>`.
fn android(catalog: &Catalog, locale: &Locale) -> String {
    let table = &catalog.messages[&locale.tag];
    let mut body = String::from("<resources>\n");
    for (key, spec) in portable_keys(catalog) {
        let Some(message) = table.get(key) else {
            continue;
        };
        let name = underscored(key);
        let render = |index: usize| format!("%{}$s", index + 1);
        match message {
            Message::Simple(text) => body.push_str(&format!(
                "    <string name=\"{name}\">{}</string>\n",
                escape_android(&positional(text, &spec.args, render))
            )),
            // `<plurals>`' `quantity` is cardinal — Android has no ordinal resource — so an
            // ordinal key becomes one `<string>` per category and the client picks.
            Message::Plural(forms) if spec.ordinal => {
                for (category, text) in forms {
                    body.push_str(&format!(
                        "    <string name=\"{name}_{}\">{}</string>\n",
                        escape_xml(category),
                        escape_android(&positional(text, &spec.args, render))
                    ));
                }
            }
            Message::Plural(forms) => {
                body.push_str(&format!("    <plurals name=\"{name}\">\n"));
                for (category, text) in forms {
                    body.push_str(&format!(
                        "        <item quantity=\"{}\">{}</item>\n",
                        escape_xml(category),
                        escape_android(&positional(text, &spec.args, render))
                    ));
                }
                body.push_str("    </plurals>\n");
            }
        }
    }
    body.push_str("</resources>\n");
    body
}

/// A WinUI `.resw`: underscored names, `String.Format`'s `{0}`.
///
/// Windows has no plural resource, so a plural key becomes one resource per category — named
/// `<key>_one`, `<key>_other` — and the shell picks. That is what astrid-windows already does by
/// hand with its separate `repeat.every_day` and `repeat.every_n_days`.
fn windows_rows(catalog: &Catalog, locale: &Locale) -> Vec<(String, String)> {
    let table = &catalog.messages[&locale.tag];
    let owned = windows_owned(catalog);
    let render = |index: usize| format!("{{{index}}}");
    let mut rows = Vec::new();
    for (key, spec) in &catalog.keys {
        let Some(message) = table.get(key) else {
            continue;
        };
        if shadowed(key, spec, &owned) {
            continue;
        }
        let name = resw_name(key, spec);
        match message {
            Message::Simple(text) => rows.push((name, positional(text, &spec.args, render))),
            Message::Plural(forms) => {
                for (category, text) in resw_forms(catalog, key, forms) {
                    rows.push((
                        format!("{name}_{category}"),
                        positional(&text, &spec.args, render),
                    ));
                }
            }
        }
    }
    rows
}

fn windows(catalog: &Catalog, locale: &Locale) -> String {
    let mut body = String::new();
    for (name, text) in windows_rows(catalog, locale) {
        body.push_str(&format!(
            "  <data name=\"{}\" xml:space=\"preserve\">\n    <value>{}</value>\n  </data>\n",
            escape_xml(&name),
            escape_xml(&text)
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<root>\n  <!--\n    GENERATED by `cargo xtask gen-strings` from astrid-core strings/ ({}, {}). Do not edit.\n\n    A resource name cannot contain a dot and a slash makes a scope, so the core's dotted keys\n    are stored flat with underscores — the swap Strings.Get already makes.\n  -->\n  <resheader name=\"resmimetype\"><value>text/microsoft-resx</value></resheader>\n  <resheader name=\"version\"><value>2.0</value></resheader>\n  <resheader name=\"reader\"><value>System.Resources.ResXResourceReader, System.Windows.Forms, Version=4.0.0.0, Culture=neutral, PublicKeyToken=b77a2c561934e089</value></resheader>\n  <resheader name=\"writer\"><value>System.Resources.ResXResourceWriter, System.Windows.Forms, Version=4.0.0.0, Culture=neutral, PublicKeyToken=b77a2c561934e089</value></resheader>\n{body}</root>\n",
        locale.tag, locale.name
    )
}

// ── Every file, and the two commands ────────────────────────────────────────────────────────────

/// Every generated file, with how many languages produced them — a count that is not
/// `files / per locale`, because the `.stringsdict` is written only where something is plural.
fn all_outputs(root: &Path) -> Result<(Vec<(String, String)>, usize), String> {
    let catalog = read_catalog(root)?;
    let mut found = problems(&catalog);
    found.extend(provenance_problems(root, &catalog));
    if !found.is_empty() {
        return Err(found.join("\n"));
    }

    let mut files = Vec::new();
    for locale in &catalog.locales {
        files.push((
            format!("{SOURCE}/generated/web/{}.json", locale.web),
            web(&catalog, locale),
        ));
        files.push((
            format!(
                "{SOURCE}/generated/apple/{}.lproj/Localizable.strings",
                locale.apple
            ),
            stamped("//", "", &apple_strings(&catalog, locale)),
        ));
        if let Some(dict) = apple_stringsdict(&catalog, locale) {
            files.push((
                format!(
                    "{SOURCE}/generated/apple/{}.lproj/Localizable.stringsdict",
                    locale.apple
                ),
                dict,
            ));
        }
        files.push((
            format!("{SOURCE}/generated/android/{}/strings.xml", locale.android),
            format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- GENERATED by `cargo xtask gen-strings` from astrid-core strings/ ({}). Do not edit. -->\n{}",
                locale.tag,
                android(&catalog, locale)
            ),
        ));
        files.push((
            format!(
                "{SOURCE}/generated/windows/{}/Resources.resw",
                locale.windows
            ),
            windows(&catalog, locale),
        ));
    }
    files.sort();
    Ok((files, catalog.locales.len()))
}

pub fn generate(root: &Path) -> ExitCode {
    let (files, _) = match all_outputs(root) {
        Ok(answer) => answer,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    for (relative, contents) in &files {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            if let Err(err) = std::fs::create_dir_all(parent) {
                eprintln!("cannot create {}: {err}", parent.display());
                return ExitCode::FAILURE;
            }
        }
        if let Err(err) = std::fs::write(&path, contents) {
            eprintln!("cannot write {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
        println!("wrote  {relative}");
    }
    // Anything left behind from a locale or a format that has since gone is drift of the quietest
    // kind: it is committed, it looks generated, and nothing regenerates it.
    match orphans(root, &files) {
        Ok(orphans) if orphans.is_empty() => {}
        Ok(orphans) => {
            for relative in &orphans {
                let path = root.join(relative);
                if std::fs::remove_file(&path).is_ok() {
                    println!("removed {relative} (nothing generates it any more)");
                }
            }
        }
        Err(why) => println!("could not look for orphaned output: {why}"),
    }
    println!("\n{} file(s) from {SOURCE}/.", files.len());
    ExitCode::SUCCESS
}

pub fn check(root: &Path) -> ExitCode {
    let (files, languages) = match all_outputs(root) {
        Ok(answer) => answer,
        Err(why) => {
            eprintln!("{why}\n");
            eprintln!(
                "The catalog in {SOURCE}/ does not agree with this core. See strings/README.md."
            );
            return ExitCode::FAILURE;
        }
    };

    let twins = ios_twins(root);
    if !twins.is_empty() {
        eprintln!("{}", twins.join("\n"));
        return ExitCode::FAILURE;
    }

    let mut stale = 0usize;
    for (relative, expected) in &files {
        match std::fs::read_to_string(root.join(relative)) {
            Ok(actual) if lf(&actual) == lf(expected) => println!("ok       {relative}"),
            Ok(_) => {
                println!("STALE    {relative}");
                stale += 1;
            }
            Err(_) => {
                println!("MISSING  {relative}");
                stale += 1;
            }
        }
    }
    match orphans(root, files.as_slice()) {
        Ok(orphans) => {
            for relative in &orphans {
                println!("ORPHANED {relative}");
                stale += 1;
            }
        }
        Err(why) => println!("could not look for orphaned output: {why}"),
    }

    if stale > 0 {
        eprintln!("\n{stale} generated file(s) are not what {SOURCE}/ says. Run `cargo xtask gen-strings`.");
        return ExitCode::FAILURE;
    }
    let shared = match read_catalog(root) {
        Ok(catalog) => catalog
            .keys
            .values()
            .filter(|spec| spec.section == Section::Shared)
            .count(),
        Err(_) => 0,
    };
    println!(
        "\n{} core key(s) and {shared} shared key(s) in {languages} language(s), generated into 4 formats.",
        astrid_rules::copy::keys().len(),
    );
    ExitCode::SUCCESS
}

// ── Authored words that iOS already translates (ADEV-776) ───────────────────────────────────────

/// The form two strings are compared in when asking "is this the same English": case, spacing, a
/// trailing ellipsis and any placeholder (`{list}`, `%@`, `%1$@`) do not change what is said.
/// The same rule as `sameWords` in scripts/catalogs.mjs.
fn same_words(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                for next in chars.by_ref() {
                    if next == '}' {
                        break;
                    }
                }
                plain.push(' ');
            }
            '%' => {
                while let Some(&next) = chars.peek() {
                    chars.next();
                    if next.is_ascii_alphabetic() || next == '@' || next == '%' {
                        break;
                    }
                }
                plain.push(' ');
            }
            _ => plain.push(c),
        }
    }
    plain
        .trim_end_matches(['.', '\u{2026}'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// An iOS `Localizable.strings` as key → value. Comments are skipped first, since a quote inside
/// one would otherwise start a phantom entry.
fn parse_apple_strings(source: &str) -> BTreeMap<String, String> {
    let mut table = BTreeMap::new();
    let mut quoted: Vec<String> = Vec::new();
    let mut chars = source.chars().peekable();
    let mut current: Option<String> = None;
    while let Some(c) = chars.next() {
        match (&mut current, c) {
            (Some(text), '\\') => match chars.next() {
                Some('n') => text.push('\n'),
                Some(other) => text.push(other),
                None => {}
            },
            (Some(_), '"') => quoted.extend(current.take()),
            (Some(text), other) => text.push(other),
            (None, '"') => current = Some(String::new()),
            (None, '/') if chars.peek() == Some(&'*') => {
                let mut last = ' ';
                for next in chars.by_ref() {
                    if last == '*' && next == '/' {
                        break;
                    }
                    last = next;
                }
            }
            (None, '/') if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            (None, ';') => {
                if let [key, value] = quoted.as_slice() {
                    table.insert(key.clone(), value.clone());
                }
                quoted.clear();
            }
            _ => {}
        }
    }
    table
}

/// `scripts/seed-exceptions.json`: the matches `scripts/seed-strings.mjs` refuses, so this check
/// does not ask for a harvest the seeder will not do (ADEV-1339).
const SEED_EXCEPTIONS: &str = include_str!("../../../scripts/seed-exceptions.json");

/// The names under one heading of `scripts/seed-exceptions.json`.
fn seed_exceptions(heading: &str) -> Vec<String> {
    let file: serde_json::Value =
        serde_json::from_str(SEED_EXCEPTIONS).expect("scripts/seed-exceptions.json is valid JSON");
    file[heading]
        .as_object()
        .unwrap_or_else(|| panic!("scripts/seed-exceptions.json has no {heading}"))
        .keys()
        .cloned()
        .collect()
}

/// How many arguments a value takes: `{name}` in the catalog, a printf conversion in iOS.
fn argument_count(text: &str) -> usize {
    let mut count = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '{' => count += 1,
            '%' => {
                let conversion = chars.find(|c| c.is_ascii_alphabetic() || matches!(c, '@' | '%'));
                count += usize::from(conversion.is_some_and(|c| c != '%'));
            }
            _ => {}
        }
    }
    count
}

/// Every key `provenance.json` records as `authored` whose English is also an iOS string.
///
/// iOS translates that English in eleven languages, so the key should have been harvested. It is
/// authored only because the seeder ran without astrid-ios beside it and fell back to
/// `authored-translations.json` without saying so (ADEV-755 shipped hand-written
/// "From Camera"/"From Documents"/"From Photos" that way).
fn ios_twin_problems(
    authored: &[String],
    catalog: &Catalog,
    ios_english: &BTreeMap<String, String>,
) -> Vec<String> {
    let refused_prefixes = seed_exceptions("iosKeyPrefixes");
    let on_purpose = seed_exceptions("authoredOnPurpose");
    // With the argument count: "Until" is not a translation of "until {date}" (ADEV-1339).
    let mut by_words: BTreeMap<(String, usize), &str> = BTreeMap::new();
    for (ios_key, text) in ios_english {
        if refused_prefixes.iter().any(|p| ios_key.starts_with(p)) {
            continue;
        }
        by_words
            .entry((same_words(text), argument_count(text)))
            .or_insert(ios_key);
    }
    let mut problems = Vec::new();
    for key in authored {
        if on_purpose.contains(key) {
            continue;
        }
        let Some(Message::Simple(text)) = catalog.messages.get("en").and_then(|t| t.get(key))
        else {
            continue;
        };
        let words = same_words(text);
        if words.is_empty() {
            continue;
        }
        if let Some(ios_key) = by_words.get(&(words, argument_count(text))) {
            problems.push(format!(
                "{key} (\"{text}\") is recorded as authored in strings/provenance.json, but \
                 astrid-ios already translates the same English as {ios_key}. Run \
                 `node scripts/seed-strings.mjs --only {key}` with astrid-ios beside this checkout \
                 so it is harvested (ADEV-776)."
            ));
        }
    }
    problems
}

/// iOS's English strings, if astrid-ios is beside this checkout (or named by `ASTRID_IOS_DIR`).
fn ios_english(root: &Path) -> Option<BTreeMap<String, String>> {
    let ios = std::env::var_os("ASTRID_IOS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("..").join("astrid-ios"));
    let file = ios.join("Astrid App/Resources/Localizations/en.lproj/Localizable.strings");
    std::fs::read_to_string(file)
        .ok()
        .map(|source| parse_apple_strings(&source))
}

/// The iOS-twin check, where astrid-ios is present. CI's `consumer pins` job and a developer's full
/// checkout have it; a fork does not, and is told so rather than failed.
fn ios_twins(root: &Path) -> Vec<String> {
    let Some(ios) = ios_english(root) else {
        println!("skipped  authored-vs-iOS check: astrid-ios is not beside this checkout");
        return Vec::new();
    };
    let Ok(catalog) = read_catalog(root) else {
        return Vec::new();
    };
    let authored: Vec<String> = read_json(&root.join(SOURCE).join("provenance.json"))
        .ok()
        .and_then(|value| value.get("authored").cloned())
        .and_then(|list| list.as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|key| key.as_str().map(str::to_string))
        .collect();
    ios_twin_problems(&authored, &catalog, &ios)
}

/// Generated files on disk that `all_outputs` no longer names.
fn orphans(root: &Path, files: &[(String, String)]) -> Result<Vec<String>, String> {
    let generated = root.join(SOURCE).join("generated");
    if !generated.is_dir() {
        return Ok(Vec::new());
    }
    let expected: Vec<&str> = files
        .iter()
        .map(|(relative, _)| relative.as_str())
        .collect();
    let mut found = Vec::new();
    let mut stack = vec![generated.clone()];
    while let Some(directory) = stack.pop() {
        let entries = std::fs::read_dir(&directory)
            .map_err(|err| format!("cannot read {}: {err}", directory.display()))?;
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Some(relative) = relative_to(root, &path) else {
                continue;
            };
            if !expected.contains(&relative.as_str()) {
                found.push(relative);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn relative_to(root: &Path, path: &Path) -> Option<String> {
    let relative: PathBuf = path.strip_prefix(root).ok()?.to_path_buf();
    Some(relative.to_string_lossy().replace('\\', "/"))
}

/// CRLF collapsed to LF. The same question `check-contracts` asks, for the same reason: a checkout
/// with `core.autocrlf=true` holds every generated file with CRLF while the committed bytes are
/// identical, and comparing those raw reports drift that is a `git config` setting (f1c7b53f).
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(args: &[&str]) -> KeySpec {
        KeySpec {
            args: args.iter().map(|arg| arg.to_string()).collect(),
            plural: false,
            ordinal: false,
            section: Section::Core,
        }
    }

    /// `astrid_rules::plurals::PLURAL_KEYS` is what a client reads; `catalog.json` is the source.
    ///
    /// The list is published because a shell checking its own coverage has to know that
    /// `format.ordinal` is held as four entries rather than one (task `b656efce`). A hand list
    /// against a generated source is exactly the copy this directory exists to remove, so it is
    /// held to the catalog here: a sixth plural key, or a cardinal one changed to ordinal, fails
    /// this rather than reaching a client as a key with no word.
    #[test]
    fn b656efce_the_published_plural_keys_are_the_catalogs() {
        let catalog = read_catalog(&super::super::repo_root()).expect("the catalog reads");
        let mut from_catalog: Vec<(String, bool)> = catalog
            .keys
            .iter()
            // The Windows section is that client's own words, plural or not: PLURAL_KEYS publishes
            // the keys the core emits (ADEV-696 put the first plural in that section).
            .filter(|(_, spec)| spec.plural && spec.section != Section::Windows)
            .map(|(key, spec)| (key.clone(), spec.ordinal))
            .collect();
        from_catalog.sort();

        let mut published: Vec<(String, bool)> = astrid_rules::plurals::PLURAL_KEYS
            .iter()
            .map(|(key, form)| {
                (
                    (*key).to_string(),
                    *form == astrid_rules::plurals::CountForm::Ordinal,
                )
            })
            .collect();
        published.sort();

        assert_eq!(
            published, from_catalog,
            "plurals::PLURAL_KEYS and strings/catalog.json disagree about which keys pluralise"
        );
    }

    /// Task 1bdf84d7. The named arguments the catalog carries are numbered by the order
    /// `catalog.json` declares, NOT by the order this language happens to use them — a language
    /// that puts the weekday before the ordinal still has to mark which is which, and every
    /// positional format numbers them for exactly that reason.
    #[test]
    fn arguments_are_numbered_by_the_declared_order_1bdf84d7() {
        let args = spec(&["ordinal", "weekday"]).args;
        let render = |index: usize| format!("%{}$s", index + 1);

        assert_eq!(
            positional("on the {ordinal} {weekday}", &args, render),
            "on the %1$s %2$s"
        );
        // Reordered by the translation, same numbers.
        assert_eq!(
            positional("{weekday} de la {ordinal} semana", &args, render),
            "%2$s de la %1$s semana"
        );
        assert_eq!(
            positional("on the {ordinal} {weekday}", &args, |index| format!(
                "{{{index}}}"
            )),
            "on the {0} {1}"
        );
    }

    /// An argument nothing declares is left exactly as written. `problems` has already said so by
    /// name, and a generator that silently ate the brace would make that report impossible to act
    /// on — the text on screen would look fine and the argument would simply never appear.
    #[test]
    fn an_undeclared_argument_is_left_alone_1bdf84d7() {
        assert_eq!(
            positional("Hello {nobody}", &spec(&["count"]).args, |index| format!(
                "{{{index}}}"
            )),
            "Hello {nobody}"
        );
    }

    /// The respelling, which is three different answers to one question. A key that is both a
    /// value and a namespace is the whole reason: `filter.due` and `filter.due.today` cannot both
    /// exist in a nested format, so three of the four flatten and Apple, which has no nesting,
    /// keeps the core's own spelling.
    #[test]
    fn a_dotted_key_flattens_for_the_formats_that_need_it_1bdf84d7() {
        assert_eq!(underscored("filter.due.today"), "filter_due_today");
        assert_eq!(underscored("sort"), "sort");
        assert_eq!(
            underscored("tasks.tradeoffRatings.veryGood"),
            "tasks_tradeoffRatings_veryGood"
        );
    }

    /// Android reads an unescaped apostrophe as the end of the resource and a leading `@` as a
    /// reference to another one. Both are silent: the build succeeds and the string is wrong.
    #[test]
    fn android_escapes_what_android_eats_1bdf84d7() {
        assert_eq!(escape_android("Won't do"), "Won\\'t do");
        assert_eq!(escape_android("@home"), "\\@home");
        assert_eq!(escape_android("a & b"), "a &amp; b");
    }

    #[test]
    fn the_placeholders_are_read_in_order_1bdf84d7() {
        assert_eq!(
            placeholders("on {month} the {ordinal}"),
            ["month", "ordinal"]
        );
        assert_eq!(placeholders("nothing here"), Vec::<&str>::new());
        // A brace that is not a placeholder is not one.
        assert_eq!(placeholders("{} {a b}"), Vec::<&str>::new());
    }

    /// A one-locale, one-key catalog, so the four writers can be asked about a single message.
    fn one_key(key: &str, spec: KeySpec, message: Message) -> Catalog {
        Catalog {
            locales: vec![Locale {
                tag: "en".into(),
                name: "English".into(),
                web: "en".into(),
                apple: "en".into(),
                android: "values".into(),
                windows: "en-US".into(),
            }],
            keys: BTreeMap::from([(key.to_string(), spec)]),
            messages: BTreeMap::from([(
                "en".to_string(),
                BTreeMap::from([(key.to_string(), message)]),
            )]),
            resw_keys: Vec::new(),
            resw_positions: BTreeMap::new(),
        }
    }

    fn windows_spec(args: &[&str]) -> KeySpec {
        KeySpec {
            section: Section::Windows,
            ..spec(args)
        }
    }

    /// ADEV-554: a Windows-section name is Windows' own spelling, written to the resw only. Web,
    /// Apple and Android never see it, and its dots are not flattened.
    #[test]
    fn a_windows_name_is_generated_into_the_resw_only_adev554() {
        let catalog = catalog_of(&[
            ("filter.any", spec(&[]), "Any"),
            (
                "account_2.Text",
                windows_spec(&["arg0"]),
                "Signed in as {arg0}",
            ),
        ]);
        let locale = &catalog.locales[0];
        let resw = windows(&catalog, locale);
        assert!(resw.contains("name=\"account_2.Text\""), "{resw}");
        assert!(resw.contains("<value>Signed in as {0}</value>"), "{resw}");
        assert!(resw.contains("name=\"filter_any\""), "{resw}");
        for other in [
            web(&catalog, locale),
            apple_strings(&catalog, locale),
            android(&catalog, locale),
        ] {
            assert!(!other.contains("account_2"), "{other}");
        }
    }

    /// ADEV-554: Windows takes the generated folders as they are, so a language that lacks a name
    /// Windows' own English resw has fails the gate.
    #[test]
    fn a_language_missing_a_windows_name_fails_adev554() {
        let mut catalog = catalog_of(&[("account_2.Text", windows_spec(&[]), "Account")]);
        catalog.resw_keys = vec!["account_2.Text".into(), "account_3.Text".into()];
        let found = problems(&catalog);
        assert!(
            found
                .iter()
                .any(|p| p.contains("account_3.Text") && p.contains("en-US")),
            "{found:?}"
        );
        assert!(
            !found
                .iter()
                .any(|p| p.contains("account_2.Text is in astrid-windows")),
            "{found:?}"
        );
    }

    /// ADEV-564: a shared `stats.completed` ("Completed") and Windows' own `stats_completed`
    /// ("{0} finished") are one resource name. The Windows word wins in the resw, the portable word
    /// stays on every other platform, and the collision is not a problem.
    #[test]
    fn a_windows_name_shadows_a_shared_key_of_the_same_resource_adev564() {
        let catalog = catalog_of(&[
            ("stats.completed", shared(&[]), "Completed"),
            (
                "stats_completed",
                windows_spec(&["arg0"]),
                "{arg0} finished",
            ),
        ]);
        let locale = &catalog.locales[0];
        let resw = windows(&catalog, locale);
        assert!(resw.contains("<value>{0} finished</value>"), "{resw}");
        assert!(!resw.contains("<value>Completed</value>"), "{resw}");
        assert_eq!(
            resw.matches("name=\"stats_completed\"").count(),
            1,
            "{resw}"
        );
        assert!(web(&catalog, locale).contains("Completed"));
        assert!(windows_names(&catalog, locale).contains(&"stats_completed".to_string()));
        let found = problems(&catalog);
        assert!(
            about(&found, "are all `stats_completed`").is_empty(),
            "{found:?}"
        );
    }

    /// ADEV-564: a generated value whose `{0}`s are not Windows' own fails the gate, so a shared
    /// word cannot silently drop a count again.
    #[test]
    fn a_placeholder_mismatch_with_windows_english_fails_adev564() {
        let mut catalog = catalog_of(&[("stats.completed", shared(&[]), "Completed")]);
        catalog
            .resw_positions
            .insert("stats_completed".into(), vec![0]);
        let found = problems(&catalog);
        assert!(
            found
                .iter()
                .any(|p| p.contains("stats_completed") && p.contains("positions")),
            "{found:?}"
        );
    }

    /// An ORDINAL key is a different rule set, and only one of the four formats can select it
    /// (task 3564db06).
    ///
    /// Web gets ICU's `selectordinal` — `plural` there would answer `other` for English's 3 and
    /// write "3th", which reads as a typo rather than as the wrong rule. The other three have no
    /// ordinal resource at all (`<plurals>`' `quantity` is cardinal, `NSStringPluralRuleType` is
    /// Apple's only rule type, and a `.resw` has nothing), so each gets one flat resource per
    /// category and the client asks `astrid_rules::plurals::category` which to read.
    #[test]
    fn an_ordinal_selects_by_the_ordinal_rules_3564db06() {
        let forms = BTreeMap::from([
            ("one".to_string(), "{count}st".to_string()),
            ("two".to_string(), "{count}nd".to_string()),
            ("few".to_string(), "{count}rd".to_string()),
            ("other".to_string(), "{count}th".to_string()),
        ]);
        let catalog = one_key(
            "format.ordinal",
            KeySpec {
                args: vec!["count".to_string()],
                plural: true,
                ordinal: true,
                section: Section::Core,
            },
            Message::Plural(forms),
        );
        let locale = &catalog.locales[0];

        let web = web(&catalog, locale);
        assert!(web.contains("selectordinal"), "{web}");
        assert!(!web.contains("count, plural"), "{web}");

        // Flat, one per category, on the three that cannot select an ordinal themselves.
        let android = android(&catalog, locale);
        assert!(android.contains("<string name=\"format_ordinal_few\">%1$srd</string>"));
        assert!(!android.contains("<plurals"), "{android}");
        assert!(apple_strings(&catalog, locale).contains("\"format.ordinal.few\" = \"%1$@rd\";"));
        assert!(
            apple_stringsdict(&catalog, locale).is_none(),
            "an ordinal has no home in a .stringsdict"
        );
        assert!(windows(&catalog, locale).contains("name=\"format_ordinal_few\""));

        // And it is still a legal catalog: the agreement checks have nothing to say about it.
        assert!(!problems(&catalog)
            .iter()
            .any(|problem| problem.contains("format.ordinal in en")));
    }

    /// A plural renders natively in every format rather than being flattened to its `other` arm.
    #[test]
    fn a_plural_renders_in_every_format_1bdf84d7() {
        let mut forms = BTreeMap::new();
        forms.insert("one".to_string(), "Every day".to_string());
        forms.insert("other".to_string(), "Every {count} days".to_string());
        let message = Message::Plural(forms);
        assert_eq!(message.representative(), "Every {count} days");

        let catalog = one_key(
            "repeat.every_n_days",
            KeySpec {
                args: vec!["count".to_string()],
                plural: true,
                ordinal: false,
                section: Section::Core,
            },
            message,
        );
        let locale = &catalog.locales[0];

        assert!(web(&catalog, locale)
            .contains("{count, plural, one {Every day} other {Every {count} days}}"));
        assert!(android(&catalog, locale).contains("<plurals name=\"repeat_every_n_days\">"));
        assert!(android(&catalog, locale).contains("<item quantity=\"one\">Every day</item>"));
        assert!(windows(&catalog, locale).contains("name=\"repeat_every_n_days_other\""));
        assert!(windows(&catalog, locale).contains("<value>Every {0} days</value>"));
        assert!(apple_strings(&catalog, locale)
            .contains("\"repeat.every_n_days\" = \"Every %1$@ days\";"));
        let dict = apple_stringsdict(&catalog, locale).expect("a plural needs a stringsdict");
        assert!(dict.contains("NSStringPluralRuleType"));
        assert!(dict.contains("<key>one</key>"));

        // And the agreement checks have nothing to say about the plural itself, which is what makes
        // the fixture a legal catalog rather than one this generator merely tolerates. (It is a
        // one-key catalog, so it is of course missing the other 105 keys this core emits; those
        // problems are the whole point of `problems` and are not what is being asserted here.)
        let about_the_key: Vec<String> = problems(&catalog)
            .into_iter()
            .filter(|problem| problem.starts_with("repeat.every_n_days"))
            .collect();
        assert!(
            about_the_key.is_empty(),
            "a plural whose singular arm omits the count is correct English, not a problem: \
             {about_the_key:?}"
        );
    }

    // ── The shared section (AITD-662) ─────────────────────────────────────────────────────────

    fn shared(args: &[&str]) -> KeySpec {
        KeySpec {
            section: Section::Shared,
            ..spec(args)
        }
    }

    fn english(key: &str, text: &str) -> (String, Message) {
        (key.to_string(), Message::Simple(text.to_string()))
    }

    /// A catalog of several keys in English only, each with its section.
    fn catalog_of(keys: &[(&str, KeySpec, &str)]) -> Catalog {
        let mut catalog = one_key("unused", spec(&[]), Message::Simple(String::new()));
        catalog.keys.clear();
        catalog.messages.get_mut("en").unwrap().clear();
        for (key, key_spec, text) in keys {
            let spec = KeySpec {
                args: key_spec.args.clone(),
                plural: key_spec.plural,
                ordinal: key_spec.ordinal,
                section: key_spec.section,
            };
            catalog.keys.insert(key.to_string(), spec);
            let (key, message) = english(key, text);
            catalog.messages.get_mut("en").unwrap().insert(key, message);
        }
        catalog
    }

    fn about<'a>(problems: &'a [String], key: &str) -> Vec<&'a String> {
        problems.iter().filter(|p| p.contains(key)).collect()
    }

    /// ADEV-776: a key recorded as authored whose English iOS already translates fails, because
    /// the seeder was run without astrid-ios and fell back to hand-written words.
    #[test]
    fn adev776_an_authored_key_ios_already_translates_fails() {
        let catalog = catalog_of(&[
            ("comment_attach.camera", spec(&[]), "From Camera"),
            ("repeat.daily", spec(&[]), "Daily"),
            (
                "tasks.addTaskToList",
                spec(&["list"]),
                "Add a task to {list}",
            ),
        ]);
        let ios = parse_apple_strings(
            "/* a \"comment\" */\n\"photo.camera\" = \"From Camera\";\n\"x\" = \"Add a task to %@\";\n",
        );
        let authored: Vec<String> = [
            "comment_attach.camera",
            "repeat.daily",
            "tasks.addTaskToList",
        ]
        .map(String::from)
        .to_vec();
        let found = ios_twin_problems(&authored, &catalog, &ios);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].contains("comment_attach.camera") && found[0].contains("photo.camera"));
        assert!(found[1].contains("tasks.addTaskToList"));
    }

    /// ADEV-1339: the seeder never harvests from iOS's snooze durations ("1주일 후", a week LATER,
    /// is not the length "1 week"), so the check must not ask for that. An ordinary iOS key with
    /// the same English still counts, whichever of the two sorts first.
    #[test]
    fn adev1339_a_snooze_duration_is_not_a_twin() {
        let catalog = catalog_of(&[("smart.offset.1_week", spec(&[]), "1 week")]);
        let authored = ["smart.offset.1_week".to_string()];
        let snooze = "\"reminders.snooze_1_week\" = \"1 week\";\n";
        let found = ios_twin_problems(&authored, &catalog, &parse_apple_strings(snooze));
        assert!(found.is_empty(), "{found:?}");

        let both = format!("{snooze}\"time.one_week\" = \"1 week\";\n");
        let found = ios_twin_problems(&authored, &catalog, &parse_apple_strings(&both));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("time.one_week"), "{found:?}");
    }

    /// ADEV-1339: iOS's bare "Until" label has no date in it, so it cannot supply "until {date}".
    #[test]
    fn adev1339_a_twin_takes_the_same_arguments() {
        let catalog = catalog_of(&[("repeat.ends_on", spec(&["date"]), "until {date}")]);
        let authored = ["repeat.ends_on".to_string()];
        let twins = |ios: &str| ios_twin_problems(&authored, &catalog, &parse_apple_strings(ios));
        assert!(twins("\"mac.until\" = \"Until\";").is_empty());
        assert_eq!(twins("\"until\" = \"until %1$@\";").len(), 1);
    }

    /// ADEV-1339: a key whose words are written here on purpose is not asked for again.
    #[test]
    fn adev1339_a_key_authored_on_purpose_is_left_alone() {
        let key = "list_settings.section.appearance";
        let catalog = catalog_of(&[(key, spec(&[]), "Appearance")]);
        let ios = parse_apple_strings("\"Appearance\" = \"Appearance\";");
        assert!(ios_twin_problems(&[key.to_string()], &catalog, &ios).is_empty());
    }

    /// Jon chose option 1: the strings iOS and web share go into the catalog in a section of their
    /// own, which is exempt from "must be emitted by this core" and from nothing else.
    #[test]
    fn a_shared_key_need_not_be_emitted_by_the_core_aitd662() {
        let catalog = catalog_of(&[("actions.close", shared(&[]), "Close")]);
        let problems = problems(&catalog);
        assert!(
            about(&problems, "actions.close").is_empty(),
            "a shared key is not the core's to emit: {problems:?}"
        );
    }

    /// The core section's own rule is unchanged: a key there that nothing emits is still stale.
    #[test]
    fn a_core_key_still_has_to_be_emitted_aitd662() {
        let catalog = catalog_of(&[("actions.close", spec(&[]), "Close")]);
        assert!(!about(&problems(&catalog), "actions.close").is_empty());
    }

    /// A key the core emits is the core's, whatever section it was put in. Left in the shared
    /// section it would escape the check that the core's own keys are catalogued.
    #[test]
    fn a_shared_key_the_core_emits_belongs_in_the_core_section_aitd662() {
        let catalog = catalog_of(&[("lists.all", shared(&[]), "All")]);
        let problems = problems(&catalog);
        let found = about(&problems, "lists.all");
        assert!(
            found
                .iter()
                .any(|p| p.contains("strings/catalog.json") && p.contains("shared")),
            "{problems:?}"
        );
    }

    /// The shared section is under every check but the one: its arguments still have to agree.
    #[test]
    fn a_shared_key_is_still_held_to_its_arguments_aitd662() {
        let catalog = catalog_of(&[("tasks.due_on", shared(&["date"]), "Due")]);
        let problems = problems(&catalog);
        assert!(
            about(&problems, "tasks.due_on")
                .iter()
                .any(|p| p.contains("never uses {date}")),
            "{problems:?}"
        );
    }

    /// One key, one section. Reading both into one table would let the second silently replace
    /// the first.
    #[test]
    fn a_key_cannot_be_in_both_sections_aitd662() {
        let core = BTreeMap::from([("tasks.title".to_string(), spec(&[]))]);
        let shared_keys = BTreeMap::from([
            ("tasks.title".to_string(), shared(&[])),
            ("actions.close".to_string(), shared(&[])),
        ]);
        let err = merge_sections(core, shared_keys).unwrap_err();
        assert_eq!(err.len(), 1, "{err:?}");
        assert!(err[0].contains("tasks.title"), "{err:?}");

        let core = BTreeMap::from([("tasks.title".to_string(), spec(&[]))]);
        let shared_keys = BTreeMap::from([("actions.close".to_string(), shared(&[]))]);
        let merged = merge_sections(core, shared_keys).unwrap();
        assert_eq!(merged["actions.close"].section, Section::Shared);
        assert_eq!(merged["tasks.title"].section, Section::Core);
    }

    /// Three of the four formats underscore the dots, so `a.b_c` and `a_b.c` are one resource on
    /// web, Android and Windows. Four hundred hoisted names make that a real possibility.
    #[test]
    fn two_keys_that_flatten_alike_are_refused_aitd662() {
        let catalog = catalog_of(&[
            ("lists.sort_by", shared(&[]), "Sort by"),
            ("lists_sort.by", shared(&[]), "Sort by"),
        ]);
        let problems = problems(&catalog);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("lists.sort_by") && p.contains("lists_sort.by")),
            "{problems:?}"
        );
    }

    /// Each section's provenance accounts for exactly that section's keys.
    #[test]
    fn provenance_partitions_each_section_aitd662() {
        let value: Value = serde_json::from_str(
            r#"{"harvested": ["actions.close", "filter.any"], "authored": [], "englishOnly": []}"#,
        )
        .unwrap();
        let keys = vec!["actions.close".to_string(), "actions.open".to_string()];
        let problems = partition_problems("strings/shared/provenance.json", &value, &keys);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("actions.open")));
        assert!(problems.iter().any(|p| p.contains("filter.any")));
    }

    /// Both sections go into the same generated file per platform and language, so a client reads
    /// one file whichever section a key came from.
    #[test]
    fn shared_keys_are_generated_beside_the_core_ones_aitd662() {
        let catalog = catalog_of(&[
            ("filter.any", spec(&[]), "Any"),
            ("tasks.add_to", shared(&["list"]), "Add to {list}"),
        ]);
        let locale = &catalog.locales[0];
        let web = web(&catalog, locale);
        assert!(web.contains("\"filter_any\": \"Any\""), "{web}");
        assert!(web.contains("\"tasks_add_to\": \"Add to {list}\""), "{web}");
        assert!(apple_strings(&catalog, locale).contains("\"tasks.add_to\" = \"Add to %1$@\";"));
        assert!(android(&catalog, locale)
            .contains("<string name=\"tasks_add_to\">Add to %1$s</string>"));
        assert!(windows(&catalog, locale).contains("<value>Add to {0}</value>"));
    }
}
