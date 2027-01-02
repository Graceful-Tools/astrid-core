//! The design tokens: one source, generated into each client's own format.
//!
//! `design/tokens.json` is to how Astrid LOOKS what `contracts/fixtures` is to how it behaves: one
//! file every client reads the same values from, instead of five palettes kept alike by comments
//! saying "matches iOS". Before it, Android copied `Theme.swift`, Windows copied the web's
//! stylesheets, the web had three different yellows for "medium priority", and nothing failed when
//! any of them moved.
//!
//! ## Generated at build time, never shipped at run time
//!
//! `astrid_rules::theme` says the core does not hand a shell hex values to paste into brushes, and
//! that still holds: nothing here is linked into the core. `cargo xtask gen-design` writes native
//! resources — CSS custom properties, a Swift file — that a client vendors and its own toolkit
//! themes with. The values are shared; the mechanism stays the platform's.
//!
//! ## A theme is data
//!
//! A theme is an entry under `themes`, naming its appearance and, usually, the theme it `extends`.
//! Every theme must resolve the same set of colour names, so a client can never ask a theme for a
//! token it does not have, and must keep its body text readable on its own page (the web's
//! AWTD-1496, enforced at the source so a fifth theme cannot reintroduce it).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::assets;

/// Where the source lives, relative to the repository root.
pub const SOURCE: &str = "design/tokens.json";

/// Where the generated files are written, relative to the repository root.
pub const GENERATED: &str = "design/generated";

/// What a consumer vendors, and where: (file under `GENERATED`, path in the consumer).
const WEB_VENDORED: &[(&str, &str)] = &[
    (
        "web/astrid-tokens.css",
        "packages/astrid-design/astrid-tokens.css",
    ),
    (
        "tokens.resolved.json",
        "packages/astrid-design/tokens.resolved.json",
    ),
    (
        "web/checkbox-art.json",
        "packages/astrid-design/checkbox-art.json",
    ),
];

/// Where the web vendors `design/assets`: the manifest and every file it lists.
const WEB_ASSETS: &str = "packages/astrid-design/assets";

/// The revision file beside a consumer's vendored copies.
const WEB_REVISION: &str = "packages/astrid-design/REVISION";

/// WCAG AA for body text.
const AA_BODY: f64 = 4.5;

/// The text colours that must stay readable, and the surfaces they are drawn straight onto.
const READABLE_TEXT: &[&str] = &["text-primary", "text-secondary", "text-muted"];
const READABLE_ON: &[&str] = &["bg-primary", "bg-secondary"];

/// A meaning drawn as text or an icon: the `<meaning>-ink` colours. The base colour (`accent`,
/// `error`, …) is one mid-tone that is right as a fill and too light as text on a light surface;
/// the ink is the same meaning dark enough (or, on a dark theme, light enough) to read.
/// `agent` is the colour that marks an agent's name or icon (astrid-web AWTD-1612).
const INK_MEANINGS: &[&str] = &["accent", "error", "success", "warning", "info", "agent"];

/// The categorical palette: a hue per category, for decorative and per-category icons (a
/// settings section's tile, a filter's icon), where the colour tells things apart and means
/// nothing else. Each hue is a theme colour pair, `category-<hue>` (the fill, one mid-tone in
/// every theme) and `category-<hue>-ink` (the icon or label, held to what a status ink is held
/// to). astrid-web AWTD-1612.
pub const CATEGORIES: &[&str] = &[
    "red", "orange", "amber", "green", "teal", "blue", "purple", "pink",
];

/// Every colour drawn as a glyph and checked as an ink: the meanings, then the categories.
fn ink_meanings() -> impl Iterator<Item = String> {
    INK_MEANINGS
        .iter()
        .map(|meaning| (*meaning).to_string())
        .chain(CATEGORIES.iter().map(|hue| format!("category-{hue}")))
}

/// An ink drawn inside a surface of its own, as well as on the card: an agent's name in its bubble.
const INK_ON_OWN_SURFACE: &[(&str, &str)] = &[("agent-ink", "agent-bubble")];

/// A surface that is dark in every theme by design: a media viewer, a code block, a landing
/// footer. What is drawn on it is the dark theme's (web scopes the panel to `.dark`), so each dark
/// theme's text is held to body text on it.
const SURFACE_INVERSE: &str = "surface-inverse";

/// A switch's thumb: white in every theme, on the accent track and on the off track alike, as
/// iOS's system switch draws it (ADEV-840). Not `surface`, which is the dark card in Dark.
const CONTROL_THUMB: &str = "control-thumb";

/// How strong a status wash is: the meaning's base colour at this opacity over the surface, behind
/// a notice or a badge whose label is the ink. The web's `--theme-wash-opacity`.
const INK_WASH: f64 = 0.12;

/// A pill (ADEV-153): the meaning's base colour at `pill.fill-opacity` over the card, with the
/// meaning's ink as the label. iOS's wash is 15%, not the general `INK_WASH`; a label is checked
/// on the pill's own wash, so the stronger tint cannot take it under 4.5:1.
const PILL_TEXT_INK: &str = "ink";

/// The radius a pill takes: half its height, so the ends are semicircles. Not a number, because
/// the height is the type step plus the padding and differs per platform.
const PILL_CAPSULE: &str = "capsule";

/// A capsule radius written as a length: far more than any pill is tall.
const CAPSULE_LENGTH: u32 = 9999;

/// The surfaces an ink is drawn on: `bg-secondary`, and the card (the `surface` token, DS9). Here
/// the card is written by the background it equals: `bg-hover` (the white) on a light theme,
/// `bg-secondary` on a dark one. The page (`bg-primary`) is not held to this, because a theme's
/// page may be a colour (Ocean's cyan), where a status colour is not drawn straight onto it.
fn ink_surfaces(appearance: &str) -> &'static [&'static str] {
    if appearance == "dark" {
        &["bg-secondary"]
    } else {
        &["bg-hover", "bg-secondary"]
    }
}

fn ink_card(appearance: &str) -> &'static str {
    ink_surfaces(appearance)[0]
}

/// A solid fill and the text a client draws on it: (fill, label). A button's label is body text, so
/// it is held to the same 4.5:1. No token names the text on an error fill; every client that
/// draws one (the web's `--destructive-foreground`, `text-danger-foreground`) uses `accent-text`.
/// `success`, `warning` and `info` are not held to this: they are washes and marks, and white on
/// the warning amber is 2.1:1 (the web's spec says to prefer a wash there).
const LABELLED_FILLS: &[(&str, &str)] = &[
    ("accent", "accent-text"),
    ("accent-hover", "accent-text"),
    ("error", "accent-text"),
    // A row's board-status pill is solid with a white label in every theme (ADEV-760).
    ("status-fill-inbox", "status-fill-text"),
    ("status-fill-waiting", "status-fill-text"),
    ("status-fill-ready", "status-fill-text"),
    ("status-fill-doing", "status-fill-text"),
    ("status-fill-done", "status-fill-text"),
    ("status-fill-custom", "status-fill-text"),
];

/// WCAG 1.4.11 for a line that carries meaning on its own: the focus ring.
const AA_LINE: f64 = 3.0;

/// A line that must be seen against the page it is drawn on.
const VISIBLE_LINES: &[&str] = &["border-focus"];

/// The priority colours: an outline, a mark or a glyph on a card, so each is seen against it.
const PRIORITIES: &[&str] = &[
    "priority-none",
    "priority-low",
    "priority-medium",
    "priority-high",
];

/// The priority colours under `AA_LINE` on the card today, by the theme's appearance. Recorded,
/// not fixed: the register's DS22 is where a text variant of the priority colours is decided. The
/// amber is 1.67:1 on a white card.
const FAINT_PRIORITIES: &[(&str, &str)] = &[("light", "priority-medium")];

/// Colours that are one value in every theme: the art's own colours, which a theme does not
/// restyle. The check mark is the checkbox art's green (`design/assets/checkbox`, AWTD-1605).
/// `surface-inverse` is the same dark in every theme: that is what it is for. `control-thumb` is
/// the switch's white, which iOS's system switch keeps in every theme.
pub const THEME_INVARIANT: &[&str] = &["checkbox-check", SURFACE_INVERSE, CONTROL_THUMB];

/// One colour: a literal, or the brand's, which a partner build replaces.
#[derive(Debug, Clone, PartialEq)]
pub enum Colour {
    Hex(u8, u8, u8),
    Brand(String),
}

impl Colour {
    pub fn parse(text: &str) -> Option<Colour> {
        if let Some(name) = text
            .strip_prefix("{brand.")
            .and_then(|t| t.strip_suffix('}'))
        {
            return Some(Colour::Brand(name.to_string()));
        }
        let hex = text.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        Some(Colour::Hex(byte(0)?, byte(2)?, byte(4)?))
    }

    pub fn source(&self) -> String {
        match self {
            Colour::Hex(r, g, b) => format!("#{r:02X}{g:02X}{b:02X}"),
            Colour::Brand(name) => format!("{{brand.{name}}}"),
        }
    }
}

/// A theme with its `extends` chain flattened.
#[derive(Debug, Clone)]
pub struct Theme {
    pub appearance: String,
    pub colours: BTreeMap<String, Colour>,
}

/// The tokens, checked and flattened.
#[derive(Debug, Clone)]
pub struct Tokens {
    pub brand: BTreeMap<String, (u8, u8, u8)>,
    /// In the order the source lists them.
    pub themes: Vec<(String, Theme)>,
    /// The source as read, for the sections that pass through unchanged.
    pub raw: Map<String, Value>,
}

/// Read and check the source text. Every problem is reported, not just the first.
pub fn parse(source: &str, theme_names: &[&str]) -> Result<Tokens, Vec<String>> {
    let value: Value = serde_json::from_str(source).map_err(|e| vec![format!("not JSON: {e}")])?;
    let Some(raw) = value.as_object().cloned() else {
        return Err(vec!["the top level must be an object".to_string()]);
    };
    let mut problems = Vec::new();

    if raw.get("version").and_then(Value::as_u64) != Some(1) {
        problems.push("version must be 1".to_string());
    }

    let mut brand = BTreeMap::new();
    for (name, value) in object(&raw, "brand") {
        match value.as_str().and_then(Colour::parse) {
            Some(Colour::Hex(r, g, b)) => {
                brand.insert(name.clone(), (r, g, b));
            }
            _ => problems.push(format!("brand.{name} must be a #RRGGBB literal")),
        }
    }

    let declared = object(&raw, "themes");
    let mut themes = Vec::new();
    for name in theme_order(source, &declared) {
        match flatten(&name, &declared, &brand) {
            Ok(theme) => themes.push((name, theme)),
            Err(mut errors) => problems.append(&mut errors),
        }
    }

    // Every theme answers for the same names, so no client asks a theme for a token it lacks.
    if let Some((first_name, first)) = themes.first() {
        for (name, theme) in &themes[1..] {
            for key in theme.colours.keys() {
                if !first.colours.contains_key(key) {
                    problems.push(format!(
                        "themes.{name}.colors.{key} is not defined in {first_name}; add it there \
                         so every theme has it"
                    ));
                }
            }
        }
    }

    for (name, theme) in &themes {
        for text in READABLE_TEXT {
            for surface in READABLE_ON {
                let (Some(Colour::Hex(tr, tg, tb)), Some(Colour::Hex(sr, sg, sb))) =
                    (theme.colours.get(*text), theme.colours.get(*surface))
                else {
                    continue;
                };
                let ratio = contrast((*tr, *tg, *tb), (*sr, *sg, *sb));
                if ratio < AA_BODY {
                    problems.push(format!(
                        "themes.{name}: {text} on {surface} is {ratio:.2}:1, under {AA_BODY}:1"
                    ));
                }
            }
        }
    }

    // A meaning as text reads on the theme's surfaces, and on its own wash over the card. A brand
    // colour is checked at Astrid's value; a partner's is the partner's to check.
    let literal = |theme: &Theme, key: &str| match theme.colours.get(key)? {
        Colour::Hex(r, g, b) => Some((*r, *g, *b)),
        Colour::Brand(reference) => brand.get(reference).copied(),
    };
    for (name, theme) in &themes {
        for meaning in ink_meanings() {
            let ink_name = format!("{meaning}-ink");
            let (Some(ink), Some(base)) = (literal(theme, &ink_name), literal(theme, &meaning))
            else {
                continue;
            };
            for surface in ink_surfaces(&theme.appearance) {
                let Some(on) = literal(theme, surface) else {
                    continue;
                };
                let ratio = contrast(ink, on);
                if ratio < AA_BODY {
                    problems.push(format!(
                        "themes.{name}: {ink_name} on {surface} is {ratio:.2}:1, under {AA_BODY}:1"
                    ));
                }
            }
            let card = ink_card(&theme.appearance);
            if let Some(on) = literal(theme, card) {
                let ratio = contrast(ink, over(base, on, INK_WASH));
                if ratio < AA_BODY {
                    problems.push(format!(
                        "themes.{name}: {ink_name} on the {meaning} wash over {card} is \
                         {ratio:.2}:1, under {AA_BODY}:1"
                    ));
                }
            }
        }
    }

    problems.extend(check_pill(&raw, &themes, &brand));

    for (name, theme) in &themes {
        for (ink_name, surface) in INK_ON_OWN_SURFACE {
            let (Some(ink), Some(on)) = (literal(theme, ink_name), literal(theme, surface)) else {
                continue;
            };
            let ratio = contrast(ink, on);
            if ratio < AA_BODY {
                problems.push(format!(
                    "themes.{name}: {ink_name} on {surface} is {ratio:.2}:1, under {AA_BODY}:1"
                ));
            }
        }
    }

    // What sits on the inverse surface is the dark theme's text (astrid-web AWTD-1612).
    for (name, theme) in themes.iter().filter(|(_, t)| t.appearance == "dark") {
        let Some(on) = literal(theme, SURFACE_INVERSE) else {
            continue;
        };
        for text in READABLE_TEXT {
            let Some(colour) = literal(theme, text) else {
                continue;
            };
            let ratio = contrast(colour, on);
            if ratio < AA_BODY {
                problems.push(format!(
                    "themes.{name}: {text} on {SURFACE_INVERSE} is {ratio:.2}:1, under {AA_BODY}:1"
                ));
            }
        }
    }

    // A label on a solid fill reads (astrid-web AWTD-1575: white on the old accent was 3.68:1 and
    // on the old error red 3.76:1), and the focus ring shows on the theme's own surfaces: a fill
    // dark enough for a white label is too dark to be a line on a dark theme.
    for (name, theme) in &themes {
        for (fill, label) in LABELLED_FILLS {
            let (Some(on), Some(text)) = (literal(theme, fill), literal(theme, label)) else {
                continue;
            };
            let ratio = contrast(text, on);
            if ratio < AA_BODY {
                problems.push(format!(
                    "themes.{name}: {label} on {fill} is {ratio:.2}:1, under {AA_BODY}:1"
                ));
            }
        }
        for line in VISIBLE_LINES {
            for surface in READABLE_ON {
                let (Some(colour), Some(on)) = (literal(theme, line), literal(theme, surface))
                else {
                    continue;
                };
                let ratio = contrast(colour, on);
                if ratio < AA_LINE {
                    problems.push(format!(
                        "themes.{name}: {line} on {surface} is {ratio:.2}:1, under {AA_LINE}:1"
                    ));
                }
            }
        }
    }

    // A priority colour shows on the card it is drawn on (astrid-web AWTD-1575: low priority
    // followed the darker accent to 2.84:1 on a dark card, and the repeat frame went dim).
    for (name, theme) in &themes {
        let card = ink_card(&theme.appearance);
        let Some(on) = literal(theme, card) else {
            continue;
        };
        for priority in PRIORITIES {
            if FAINT_PRIORITIES.contains(&(theme.appearance.as_str(), priority)) {
                continue;
            }
            let Some(colour) = literal(theme, priority) else {
                continue;
            };
            let ratio = contrast(colour, on);
            if ratio < AA_LINE {
                problems.push(format!(
                    "themes.{name}: {priority} on {card} is {ratio:.2}:1, under {AA_LINE}:1"
                ));
            }
        }
    }

    // The art's colours are the same in every theme: a literal, so no theme or brand restyles it.
    for key in THEME_INVARIANT {
        let mut values = themes
            .iter()
            .map(|(name, theme)| (name, theme.colours.get(*key)));
        let Some((first_name, first)) = values.next() else {
            continue;
        };
        // Absent is the art's problem (it refuses a check with no token), not the palette's.
        if first.is_some() && !matches!(first, Some(Colour::Hex(..))) {
            problems.push(format!(
                "themes.{first_name}.colors.{key} must be a #RRGGBB literal, the same in every theme"
            ));
            continue;
        }
        for (name, value) in values {
            if value != first {
                problems.push(format!(
                    "themes.{name}.colors.{key} differs from {first_name}'s; it is the same in every theme"
                ));
            }
        }
    }

    // The theme list and the core's theme modes are one list. A theme here that the core cannot
    // name is one nobody can choose; a mode there with no colours is one that cannot be drawn.
    let mut have: Vec<&str> = themes.iter().map(|(name, _)| name.as_str()).collect();
    let mut want: Vec<&str> = theme_names.to_vec();
    have.sort_unstable();
    want.sort_unstable();
    if have != want {
        problems.push(format!(
            "themes are {have:?} but astrid_rules::theme names {want:?}; add the theme to both"
        ));
    }

    for (name, list) in object(&raw, "palette") {
        for (index, entry) in list.as_array().into_iter().flatten().enumerate() {
            if !matches!(
                entry.as_str().and_then(Colour::parse),
                Some(Colour::Hex(..))
            ) {
                problems.push(format!("palette.{name}[{index}] must be a #RRGGBB literal"));
            }
        }
    }

    let space: Vec<f64> = raw
        .get("space")
        .and_then(Value::as_array)
        .map(|steps| steps.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    if space.is_empty() || space.windows(2).any(|pair| pair[0] >= pair[1]) {
        problems.push("space must be an ascending list of numbers".to_string());
    }

    if problems.is_empty() {
        Ok(Tokens { brand, themes, raw })
    } else {
        Err(problems)
    }
}

/// The pill group is well formed, names only meanings that have an ink, and its label (the ink)
/// reads on the pill's own wash over the card in every theme (ADEV-153).
fn check_pill(
    raw: &Map<String, Value>,
    themes: &[(String, Theme)],
    brand: &BTreeMap<String, (u8, u8, u8)>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let pill = object(raw, "pill");
    // Absent is the committed file's problem (`the_pill_is_ios_s_capsule_...` reads it), so a
    // test's small fixture need not carry a pill; the emitters read it from the committed source.
    if pill.is_empty() {
        return problems;
    }
    let fill = pill.get("fill-opacity").and_then(Value::as_f64);
    for key in ["fill-opacity", "stroke-opacity"] {
        match pill.get(key).and_then(Value::as_f64) {
            Some(opacity) if opacity > 0.0 && opacity <= 1.0 => {}
            _ => problems.push(format!("pill.{key} must be a number above 0 and at most 1")),
        }
    }
    for key in ["stroke-width", "padding-x", "padding-y"] {
        if !pill
            .get(key)
            .and_then(Value::as_f64)
            .is_some_and(|n| n >= 0.0)
        {
            problems.push(format!("pill.{key} must be a length, 0 or more"));
        }
    }
    if pill.get("radius").and_then(Value::as_str) != Some(PILL_CAPSULE) {
        problems.push(format!("pill.radius must be \"{PILL_CAPSULE}\""));
    }
    if pill.get("text").and_then(Value::as_str) != Some(PILL_TEXT_INK) {
        problems.push(format!(
            "pill.text must be \"{PILL_TEXT_INK}\": text on a surface is the ink (DS25)"
        ));
    }
    let step = pill.get("type").and_then(Value::as_str).unwrap_or_default();
    if !object(raw, "type")
        .get("comfortable")
        .is_some_and(|styles| styles.get(step).is_some())
    {
        problems.push(format!("pill.type {step:?} is not a type.comfortable step"));
    }
    let states = pill_states(&pill);
    if states.is_empty() {
        problems.push("pill.states must map each board state to a meaning".to_string());
    }
    for (state, meaning) in &states {
        if !INK_MEANINGS.contains(&meaning.as_str()) {
            problems.push(format!(
                "pill.states.{state} is {meaning:?}, which has no ink; use one of {INK_MEANINGS:?}"
            ));
            continue;
        }
        let Some(fill) = fill else { continue };
        for (name, theme) in themes {
            let literal = |key: &str| match theme.colours.get(key)? {
                Colour::Hex(r, g, b) => Some((*r, *g, *b)),
                Colour::Brand(reference) => brand.get(reference).copied(),
            };
            let (Some(base), Some(ink), Some(card)) = (
                literal(meaning),
                literal(&format!("{meaning}-ink")),
                literal(ink_card(&theme.appearance)),
            ) else {
                continue;
            };
            let ratio = contrast(ink, over(base, card, fill));
            if ratio < AA_BODY {
                problems.push(format!(
                    "themes.{name}: {meaning}-ink on the {state} pill's wash is {ratio:.2}:1, \
                     under {AA_BODY}:1"
                ));
            }
        }
    }
    problems
}

/// The board state to meaning pairs.
fn pill_states(pill: &Map<String, Value>) -> Vec<(String, String)> {
    pill.get("states")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(state, meaning)| {
            (
                state.clone(),
                meaning.as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

fn object(raw: &Map<String, Value>, key: &str) -> Map<String, Value> {
    raw.get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// The themes in the order the file lists them, which a JSON map does not keep.
fn theme_order(source: &str, declared: &Map<String, Value>) -> Vec<String> {
    let mut names: Vec<(usize, String)> = declared
        .keys()
        .map(|name| {
            (
                source
                    .find(&format!("\"{name}\": {{"))
                    .unwrap_or(usize::MAX),
                name.clone(),
            )
        })
        .collect();
    names.sort();
    names.into_iter().map(|(_, name)| name).collect()
}

fn flatten(
    name: &str,
    declared: &Map<String, Value>,
    brand: &BTreeMap<String, (u8, u8, u8)>,
) -> Result<Theme, Vec<String>> {
    let mut problems = Vec::new();
    let mut chain = vec![name.to_string()];
    loop {
        let current = chain.last().expect("the chain starts with one name");
        let Some(theme) = declared.get(current).and_then(Value::as_object) else {
            return Err(vec![format!(
                "themes.{name} extends {current}, which is not a theme"
            )]);
        };
        match theme.get("extends").and_then(Value::as_str) {
            Some(parent) if chain.iter().any(|seen| seen == parent) => {
                return Err(vec![format!(
                    "themes.{name} extends itself through {parent}"
                )]);
            }
            Some(parent) => chain.push(parent.to_string()),
            None => break,
        }
    }

    let own = declared[name]
        .as_object()
        .expect("checked in the loop above");
    let appearance = own
        .get("appearance")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if appearance != "light" && appearance != "dark" {
        problems.push(format!(
            "themes.{name}.appearance must be \"light\" or \"dark\""
        ));
    }

    let mut colours = BTreeMap::new();
    for ancestor in chain.iter().rev() {
        let layer = declared[ancestor]
            .as_object()
            .expect("checked in the loop above");
        for (key, value) in object(layer, "colors") {
            if !is_kebab(&key) {
                problems.push(format!("themes.{ancestor}.colors.{key} must be kebab-case"));
            }
            match value.as_str().and_then(Colour::parse) {
                Some(Colour::Brand(reference)) if !brand.contains_key(&reference) => problems
                    .push(format!("themes.{ancestor}.colors.{key} names brand.{reference}, which does not exist")),
                Some(colour) => {
                    colours.insert(key, colour);
                }
                None => problems.push(format!(
                    "themes.{ancestor}.colors.{key} must be #RRGGBB or {{brand.<name>}}"
                )),
            }
        }
    }

    if problems.is_empty() {
        Ok(Theme {
            appearance,
            colours,
        })
    } else {
        Err(problems)
    }
}

fn is_kebab(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !key.starts_with('-')
        && !key.ends_with('-')
}

// The contrast budget is one implementation, in `astrid_rules::brand_colors`, because the
// generator CHECKS Astrid's committed values against it and `gen-brand` DERIVES a partner's from
// it. Two copies would mean a partner's accent being judged by a slightly different rule than the
// one that approved Astrid's — which is the shape of bug this whole area keeps producing.
pub use astrid_rules::brand_colors::{contrast, over};

// ── Emitters ──────────────────────────────────────────────────────────────────────────────────

/// Every generated file: (path under `GENERATED`, contents).
pub fn outputs(tokens: &Tokens) -> Vec<(String, String)> {
    let mut files = vec![
        ("tokens.resolved.json".to_string(), resolved_json(tokens)),
        (
            "web/astrid-tokens.css".to_string(),
            stamped("/*", " */", &web_css(tokens)),
        ),
        (
            "apple/AstridTokens.swift".to_string(),
            stamped("//", "", &apple_swift(tokens)),
        ),
        (
            "android/AstridTokens.kt".to_string(),
            stamped("//", "", &compose_kotlin(tokens)),
        ),
        (
            "windows/AstridTokens.xaml".to_string(),
            stamped("<!--", " -->", &windows_xaml(tokens)),
        ),
    ];
    for (name, theme) in &tokens.themes {
        files.push((
            format!("vscode/astrid-{name}-color-theme.json"),
            stamped("//", "", &vscode_theme(tokens, name, theme)),
        ));
    }
    files
}

/// The header every generated source file carries: where it came from, and a hash of everything
/// below it, so a consumer can tell a vendored copy from a hand-edited one without this repository.
fn stamped(open: &str, close: &str, body: &str) -> String {
    format!(
        "{open} GENERATED by `cargo xtask gen-design` from astrid-core design/tokens.json. Do not edit.{close}\n\
         {open} body-sha256: {}{close}\n{body}",
        sha256(body)
    )
}

pub fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The source with every theme's `extends` flattened: what a client's own emitter or test reads.
fn resolved_json(tokens: &Tokens) -> String {
    let mut out = tokens.raw.clone();
    let mut themes = Map::new();
    for (name, theme) in &tokens.themes {
        let colours: Map<String, Value> = theme
            .colours
            .iter()
            .map(|(key, colour)| (key.clone(), Value::String(colour.source())))
            .collect();
        let mut entry = Map::new();
        entry.insert(
            "appearance".to_string(),
            Value::String(theme.appearance.clone()),
        );
        entry.insert("colors".to_string(), Value::Object(colours));
        themes.insert(name.clone(), Value::Object(entry));
    }
    out.insert("themes".to_string(), Value::Object(themes));
    out.insert(
        "themeOrder".to_string(),
        Value::Array(
            tokens
                .themes
                .iter()
                .map(|(name, _)| Value::String(name.clone()))
                .collect(),
        ),
    );
    let mut text = serde_json::to_string_pretty(&Value::Object(out)).expect("a JSON value prints");
    text.push('\n');
    text
}

fn number(value: &Value) -> String {
    match value.as_f64() {
        Some(n) if n.fract() == 0.0 => format!("{n:.0}"),
        Some(n) => format!("{n}"),
        None => value.as_str().unwrap_or_default().to_string(),
    }
}

/// CSS custom properties. Colours are `r, g, b` triplets, because the web composes them as
/// `rgb(var(--x))` and `rgba(var(--x), 0.5)`; a brand colour falls back to Astrid's own.
fn web_css(tokens: &Tokens) -> String {
    let mut css = String::from(":root {\n");
    for (name, (r, g, b)) in &tokens.brand {
        css.push_str(&format!("  --astrid-brand-{name}: {r}, {g}, {b};\n"));
    }
    for (name, list) in object(&tokens.raw, "palette") {
        for (index, entry) in list.as_array().into_iter().flatten().enumerate() {
            if let Some(Colour::Hex(r, g, b)) = entry.as_str().and_then(Colour::parse) {
                css.push_str(&format!(
                    "  --astrid-palette-{name}-{}: {r}, {g}, {b};\n",
                    index + 1
                ));
            }
        }
    }
    for step in tokens
        .raw
        .get("space")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        css.push_str(&format!("  --astrid-space-{0}: {0}px;\n", number(step)));
    }
    for (name, value) in object(&tokens.raw, "radius") {
        css.push_str(&format!(
            "  --astrid-radius-{name}: {}px;\n",
            number(&value)
        ));
    }
    for (name, shadow) in object(&tokens.raw, "shadow") {
        css.push_str(&format!(
            "  --astrid-shadow-{name}: {} {}px {}px rgba(0, 0, 0, {});\n",
            shadow_x_css(&shadow),
            number(&shadow["y"]),
            number(&shadow["blur"]),
            number(&shadow["alpha"])
        ));
    }
    for (density, styles) in object(&tokens.raw, "type") {
        for (name, style) in styles.as_object().into_iter().flatten() {
            css.push_str(&format!(
                "  --astrid-type-{density}-{name}-size: {}px;\n  --astrid-type-{density}-{name}-weight: {};\n",
                number(&style["size"]),
                number(&style["weight"])
            ));
        }
    }
    for (name, motion) in object(&tokens.raw, "motion") {
        css.push_str(&format!(
            "  --astrid-motion-{name}-duration: {}ms;\n",
            number(&motion["ms"])
        ));
        if let Some(ease) = motion.get("ease").and_then(Value::as_str) {
            css.push_str(&format!("  --astrid-motion-{name}-ease: {ease};\n"));
        }
        if let Some(damping) = motion.get("damping") {
            css.push_str(&format!(
                "  --astrid-motion-{name}-damping: {};\n",
                number(damping)
            ));
        }
    }
    // `size`, `layout` and `markdown` share a shape: lengths, per density or holding everywhere.
    // A length is in px; a ratio (`*-scale`) has no unit.
    for section in ["size", "layout", "markdown"] {
        for (name, value) in object(&tokens.raw, section) {
            match value.as_object() {
                Some(sizes) => {
                    for (key, size) in sizes {
                        css.push_str(&format!(
                            "  --astrid-{section}-{name}-{key}: {}{};\n",
                            number(size),
                            unit(key)
                        ));
                    }
                }
                None => css.push_str(&format!(
                    "  --astrid-{section}-{name}: {}{};\n",
                    number(&value),
                    unit(&name)
                )),
            }
        }
    }
    css.push_str(&web_pill(tokens));
    for section in ["state", "gesture", "timing"] {
        for (name, value) in object(&tokens.raw, section) {
            css.push_str(&format!(
                "  --astrid-{section}-{name}: {};\n",
                number(&value)
            ));
        }
    }
    css.push_str("}\n");

    for (name, theme) in &tokens.themes {
        css.push_str(&format!(
            "\n.{name} {{\n  color-scheme: {};\n",
            theme.appearance
        ));
        for (key, colour) in &theme.colours {
            let value = match colour {
                Colour::Hex(r, g, b) => format!("{r}, {g}, {b}"),
                Colour::Brand(reference) => {
                    let (r, g, b) = tokens.brand[reference];
                    format!("var(--brand-{reference}-rgb, {r}, {g}, {b})")
                }
            };
            css.push_str(&format!("  --astrid-{key}: {value};\n"));
        }
        css.push_str("}\n");
    }
    css
}

/// The pill's numbers, its type step resolved, and each board state's meaning as the two colours
/// it draws, so `rgb(var(--astrid-pill-ready-fill))` follows the theme.
fn web_pill(tokens: &Tokens) -> String {
    let pill = object(&tokens.raw, "pill");
    let mut css = String::new();
    if pill.is_empty() {
        return css;
    }
    for key in ["fill-opacity", "stroke-opacity"] {
        css.push_str(&format!("  --astrid-pill-{key}: {};\n", number(&pill[key])));
    }
    for key in ["stroke-width", "padding-x", "padding-y"] {
        css.push_str(&format!(
            "  --astrid-pill-{key}: {}px;\n",
            number(&pill[key])
        ));
    }
    css.push_str(&format!("  --astrid-pill-radius: {CAPSULE_LENGTH}px;\n"));
    let style = &tokens.raw["type"]["comfortable"][pill["type"].as_str().unwrap_or_default()];
    css.push_str(&format!(
        "  --astrid-pill-type-size: {}px;\n  --astrid-pill-type-weight: {};\n",
        number(&style["size"]),
        number(&style["weight"])
    ));
    for (state, meaning) in pill_states(&pill) {
        css.push_str(&format!(
            "  --astrid-pill-{state}-fill: var(--astrid-{meaning});\n  --astrid-pill-{state}-ink: var(--astrid-{meaning}-ink);\n"
        ));
    }
    css
}

/// The CSS unit a length token takes. A ratio is a bare number.
fn unit(key: &str) -> &'static str {
    if key.ends_with("-scale") {
        ""
    } else {
        "px"
    }
}

fn camel(key: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for character in key.chars() {
        if character == '-' {
            upper = true;
        } else if upper {
            out.extend(character.to_uppercase());
            upper = false;
        } else {
            out.push(character);
        }
    }
    out
}

/// SwiftUI. Brand colours stay `Brand.*`, which the Apple apps already read from Info.plist.
fn apple_swift(tokens: &Tokens) -> String {
    let brand_name = |reference: &str| match reference {
        "accent" => "Brand.accentColor".to_string(),
        "accent-hover" => "Brand.accentHoverColor".to_string(),
        "accent-text" => "Brand.accentTextColor".to_string(),
        "accent-ink" => "Brand.accentInkColor".to_string(),
        "accent-ink-dark" => "Brand.accentInkDarkColor".to_string(),
        other => format!("Brand.{}Color", camel(other)),
    };
    let mut swift = String::from("import SwiftUI\n\nenum AstridTokens {\n");
    swift.push_str("    enum Appearance { case light, dark }\n\n    struct Palette {\n        let appearance: Appearance\n");
    let keys: Vec<&String> = tokens
        .themes
        .first()
        .map(|(_, theme)| theme.colours.keys().collect())
        .unwrap_or_default();
    for key in &keys {
        swift.push_str(&format!("        let {}: Color\n", camel(key)));
    }
    swift.push_str("    }\n");
    for (name, theme) in &tokens.themes {
        swift.push_str(&format!(
            "\n    static let {} = Palette(\n        appearance: .{}",
            camel(name),
            theme.appearance
        ));
        for key in &keys {
            let value = match &theme.colours[*key] {
                Colour::Hex(r, g, b) => {
                    format!("Color(red: {r}/255, green: {g}/255, blue: {b}/255)")
                }
                Colour::Brand(reference) => brand_name(reference),
            };
            swift.push_str(&format!(",\n        {}: {value}", camel(key)));
        }
        swift.push_str("\n    )\n");
    }
    swift.push_str("\n    /// Every theme by the name the core's theme mode travels under.\n    static let themes: [String: Palette] = [");
    let entries: Vec<String> = tokens
        .themes
        .iter()
        .map(|(name, _)| format!("\"{name}\": {}", camel(name)))
        .collect();
    swift.push_str(&entries.join(", "));
    swift.push_str("]\n");

    swift.push_str("\n    enum Space {\n");
    for step in tokens
        .raw
        .get("space")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        swift.push_str(&format!(
            "        static let s{0}: CGFloat = {0}\n",
            number(step)
        ));
    }
    swift.push_str("    }\n\n    enum Radius {\n");
    for (name, value) in object(&tokens.raw, "radius") {
        swift.push_str(&format!(
            "        static let {}: CGFloat = {}\n",
            camel(&name),
            number(&value)
        ));
    }
    swift.push_str("    }\n\n    enum Shadow {\n");
    for (name, shadow) in object(&tokens.raw, "shadow") {
        swift.push_str(&format!(
            "        static let {}: (color: Color, radius: CGFloat, x: CGFloat, y: CGFloat) = (Color.black.opacity({}), {}, {}, {})\n",
            camel(&name),
            number(&shadow["alpha"]),
            number(&shadow["blur"]),
            shadow_x(&shadow),
            number(&shadow["y"])
        ));
    }
    swift.push_str("    }\n\n    enum TypeSize {\n");
    for (density, styles) in object(&tokens.raw, "type") {
        swift.push_str(&format!("        enum {} {{\n", capitalised(&density)));
        for (name, style) in styles.as_object().into_iter().flatten() {
            swift.push_str(&format!(
                "            static let {}: (size: CGFloat, weight: Int) = ({}, {})\n",
                camel(name),
                number(&style["size"]),
                number(&style["weight"])
            ));
        }
        swift.push_str("        }\n");
    }
    swift.push_str("    }\n\n    enum Motion {\n");
    for (name, motion) in object(&tokens.raw, "motion") {
        swift.push_str(&format!(
            "        static let {}Duration: Double = {}\n",
            camel(&name),
            motion["ms"].as_f64().unwrap_or_default() / 1000.0
        ));
        if let Some(damping) = motion.get("damping") {
            swift.push_str(&format!(
                "        static let {}Damping: Double = {}\n",
                camel(&name),
                number(damping)
            ));
        }
    }
    swift.push_str("    }\n");
    for section in ["size", "layout", "markdown"] {
        swift.push_str(&format!("\n    enum {} {{\n", capitalised(section)));
        for (name, value) in object(&tokens.raw, section) {
            match value.as_object() {
                Some(sizes) => {
                    swift.push_str(&format!("        enum {} {{\n", capitalised(&name)));
                    for (key, size) in sizes {
                        swift.push_str(&format!(
                            "            static let {}: CGFloat = {}\n",
                            camel(key),
                            number(size)
                        ));
                    }
                    swift.push_str("        }\n");
                }
                None => swift.push_str(&format!(
                    "        static let {}: CGFloat = {}\n",
                    camel(&name),
                    number(&value)
                )),
            }
        }
        swift.push_str("    }\n");
    }
    let pill = object(&tokens.raw, "pill");
    if !pill.is_empty() {
        let style = &tokens.raw["type"]["comfortable"][pill["type"].as_str().unwrap_or_default()];
        swift.push_str(&format!(
        "\n    /// A capsule: the meaning's colour at `fillOpacity` behind, `strokeOpacity` round it, the\n    /// meaning's ink as the label. `states` names the palette colour each board state draws.\n    enum Pill {{\n        static let fillOpacity: Double = {}\n        static let strokeOpacity: Double = {}\n        static let strokeWidth: CGFloat = {}\n        static let paddingX: CGFloat = {}\n        static let paddingY: CGFloat = {}\n        static let type: (size: CGFloat, weight: Int) = ({}, {})\n        static let states: [String: String] = [{}]\n    }}\n",
        number(&pill["fill-opacity"]),
        number(&pill["stroke-opacity"]),
        number(&pill["stroke-width"]),
        number(&pill["padding-x"]),
        number(&pill["padding-y"]),
        number(&style["size"]),
        number(&style["weight"]),
        pill_states(&pill)
            .iter()
            .map(|(state, meaning)| format!("\"{state}\": \"{meaning}\""))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    }
    for section in ["state", "gesture", "timing"] {
        let values = object(&tokens.raw, section);
        if section != "state" && values.is_empty() {
            continue;
        }
        swift.push_str(&format!("\n    enum {} {{\n", capitalised(section)));
        for (name, value) in values {
            swift.push_str(&format!(
                "        static let {}: Double = {}\n",
                camel(&name),
                number(&value)
            ));
        }
        swift.push_str("    }\n");
    }
    swift.push_str("}\n");
    swift
}

fn capitalised(name: &str) -> String {
    let camel = camel(name);
    let mut characters = camel.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => camel,
    }
}

/// The package the Compose tokens declare. A Kotlin file in the default package cannot be imported
/// at all, so the generated file has to name one; the Android app vendors it into a directory
/// matching this. It is changed here and re-vendored, never in the copy — editing the copy breaks
/// the `body-sha256` the app's own gate checks.
const ANDROID_PACKAGE: &str = "com.astrid.design";

/// Astrid's colour names on Material 3's slots: (slot, token). An app themes standard Compose
/// components from `colorScheme()` instead of keeping a second palette beside Astrid's. Material
/// has no slot for a priority, an overdue date or a status wash; those stay `AstridPalette`'s.
const MATERIAL_SLOTS: &[(&str, &str)] = &[
    ("primary", "accent"),
    ("onPrimary", "accent-text"),
    ("primaryContainer", "bg-selected"),
    ("onPrimaryContainer", "accent-ink"),
    ("secondary", "accent-hover"),
    ("onSecondary", "accent-text"),
    ("tertiary", "info"),
    ("onTertiary", "accent-text"),
    ("background", "bg-primary"),
    ("onBackground", "text-primary"),
    ("surface", "bg-primary"),
    ("onSurface", "text-primary"),
    ("surfaceVariant", "bg-secondary"),
    ("onSurfaceVariant", "text-secondary"),
    ("outline", "border"),
    ("outlineVariant", "border-hover"),
    ("error", "error"),
    ("onError", "accent-text"),
];

fn kotlin_colour(r: u8, g: u8, b: u8) -> String {
    format!("Color(0xFF{r:02X}{g:02X}{b:02X})")
}

/// A ratio is a `Float`; a length is `Dp`. The same `-scale` suffix the CSS unit reads.
fn kotlin_length(key: &str, value: &Value) -> String {
    if unit(key).is_empty() {
        format!("{}f", number(value))
    } else {
        format!("{}.dp", number(value))
    }
}

/// Jetpack Compose. Brand colours are a parameter with Astrid's own as the default, so a partner
/// build passes them from `BuildConfig` rather than regenerating this file — the Compose answer to
/// the `Brand.*` the Apple apps read from Info.plist. Android's hand copy of iOS's `Theme.swift`
/// (`ui/theme/AstridColors.kt`) is what this replaces.
fn compose_kotlin(tokens: &Tokens) -> String {
    let keys: Vec<&String> = tokens
        .themes
        .first()
        .map(|(_, theme)| theme.colours.keys().collect())
        .unwrap_or_default();

    let mut kt = format!("package {ANDROID_PACKAGE}\n\n");
    kt.push_str(
        "import androidx.compose.material3.ColorScheme\n\
         import androidx.compose.material3.darkColorScheme\n\
         import androidx.compose.material3.lightColorScheme\n\
         import androidx.compose.ui.graphics.Color\n\
         import androidx.compose.ui.text.font.FontWeight\n\
         import androidx.compose.ui.unit.Dp\n\
         import androidx.compose.ui.unit.TextUnit\n\
         import androidx.compose.ui.unit.dp\n\
         import androidx.compose.ui.unit.sp\n\n\
         enum class AstridAppearance { LIGHT, DARK }\n\n",
    );

    kt.push_str(
        "/** A partner's brand colours, or Astrid's own: what `gen-brand` writes into `BuildConfig`. */\n\
         data class AstridBrand(\n",
    );
    for (name, (r, g, b)) in &tokens.brand {
        kt.push_str(&format!(
            "    val {}: Color = {},\n",
            camel(name),
            kotlin_colour(*r, *g, *b)
        ));
    }
    kt.push_str(")\n\n/** Every colour name a theme resolves. */\ndata class AstridPalette(\n    val appearance: AstridAppearance,\n");
    for key in &keys {
        kt.push_str(&format!("    val {}: Color,\n", camel(key)));
    }
    kt.push_str(")\n\n");

    kt.push_str("/** A shadow as its parts: Compose draws one per component. `x` is signed; negative falls to the left. */\ndata class AstridShadow(val y: Dp, val blur: Dp, val alpha: Float, val x: Dp = 0.dp)\n\n");
    kt.push_str("/** A text style's measurements. The family stays the platform's. */\ndata class AstridTextStyle(val size: TextUnit, val weight: FontWeight)\n\n");

    // `palette.` rather than the bare property: Material's slot names and Astrid's token names
    // overlap (`error`), and a named argument beside a same-named property reads as a typo.
    kt.push_str("/** Astrid's names on Material 3's slots, for the standard components. */\nfun AstridPalette.colorScheme(): ColorScheme {\n    val palette = this\n    val base = if (palette.appearance == AstridAppearance.DARK) darkColorScheme() else lightColorScheme()\n    return base.copy(\n");
    for (slot, token) in MATERIAL_SLOTS {
        if keys.iter().any(|key| *key == token) {
            kt.push_str(&format!("        {slot} = palette.{},\n", camel(token)));
        }
    }
    kt.push_str("    )\n}\n\nobject AstridTokens {\n");

    for (name, theme) in &tokens.themes {
        kt.push_str(&format!(
            "    fun {}(brand: AstridBrand = AstridBrand()): AstridPalette = AstridPalette(\n        appearance = AstridAppearance.{},\n",
            camel(name),
            theme.appearance.to_uppercase()
        ));
        for key in &keys {
            let value = match &theme.colours[*key] {
                Colour::Hex(r, g, b) => kotlin_colour(*r, *g, *b),
                Colour::Brand(reference) => format!("brand.{}", camel(reference)),
            };
            kt.push_str(&format!("        {} = {value},\n", camel(key)));
        }
        kt.push_str("    )\n\n");
    }

    kt.push_str("    /** Every theme by the name the core's theme mode travels under. */\n    fun theme(name: String, brand: AstridBrand = AstridBrand()): AstridPalette? = when (name) {\n");
    for (name, _) in &tokens.themes {
        kt.push_str(&format!("        \"{name}\" -> {}(brand)\n", camel(name)));
    }
    kt.push_str("        else -> null\n    }\n\n    object Space {\n");
    for step in tokens
        .raw
        .get("space")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        kt.push_str(&format!("        val s{0}: Dp = {0}.dp\n", number(step)));
    }
    kt.push_str("    }\n\n    object Radius {\n");
    for (name, value) in object(&tokens.raw, "radius") {
        kt.push_str(&format!(
            "        val {}: Dp = {}.dp\n",
            camel(&name),
            number(&value)
        ));
    }
    kt.push_str("    }\n\n    object Shadow {\n");
    for (name, shadow) in object(&tokens.raw, "shadow") {
        kt.push_str(&format!(
            "        val {}: AstridShadow = AstridShadow({}y = {}.dp, blur = {}.dp, alpha = {}f)\n",
            camel(&name),
            shadow_x_kotlin(&shadow),
            number(&shadow["y"]),
            number(&shadow["blur"]),
            number(&shadow["alpha"])
        ));
    }
    kt.push_str("    }\n\n    object TypeScale {\n");
    for (density, styles) in object(&tokens.raw, "type") {
        kt.push_str(&format!("        object {} {{\n", capitalised(&density)));
        for (name, style) in styles.as_object().into_iter().flatten() {
            kt.push_str(&format!(
                "            val {}: AstridTextStyle = AstridTextStyle(size = {}.sp, weight = FontWeight({}))\n",
                camel(name),
                number(&style["size"]),
                number(&style["weight"])
            ));
        }
        kt.push_str("        }\n");
    }
    kt.push_str("    }\n\n    object Motion {\n");
    for (name, motion) in object(&tokens.raw, "motion") {
        kt.push_str(&format!(
            "        val {}DurationMillis: Int = {}\n",
            camel(&name),
            number(&motion["ms"])
        ));
        if let Some(damping) = motion.get("damping") {
            kt.push_str(&format!(
                "        val {}Damping: Float = {}f\n",
                camel(&name),
                number(damping)
            ));
        }
    }
    kt.push_str("    }\n");
    for section in ["size", "layout", "markdown"] {
        kt.push_str(&format!("\n    object {} {{\n", capitalised(section)));
        for (name, value) in object(&tokens.raw, section) {
            match value.as_object() {
                Some(sizes) => {
                    kt.push_str(&format!("        object {} {{\n", capitalised(&name)));
                    for (key, size) in sizes {
                        kt.push_str(&format!(
                            "            val {}: {} = {}\n",
                            camel(key),
                            kotlin_type(key),
                            kotlin_length(key, size)
                        ));
                    }
                    kt.push_str("        }\n");
                }
                None => kt.push_str(&format!(
                    "        val {}: {} = {}\n",
                    camel(&name),
                    kotlin_type(&name),
                    kotlin_length(&name, &value)
                )),
            }
        }
        kt.push_str("    }\n");
    }
    let pill = object(&tokens.raw, "pill");
    if !pill.is_empty() {
        let style = &tokens.raw["type"]["comfortable"][pill["type"].as_str().unwrap_or_default()];
        kt.push_str(&format!(
        "\n    /** A capsule: the meaning's colour at `fillOpacity` behind, `strokeOpacity` round it, the meaning's ink as the label. `states` names the palette colour each board state draws. */\n    object Pill {{\n        val fillOpacity: Float = {}f\n        val strokeOpacity: Float = {}f\n        val strokeWidth: Dp = {}.dp\n        val paddingX: Dp = {}.dp\n        val paddingY: Dp = {}.dp\n        val type: AstridTextStyle = AstridTextStyle(size = {}.sp, weight = FontWeight({}))\n        val states: Map<String, String> = mapOf({})\n    }}\n",
        number(&pill["fill-opacity"]),
        number(&pill["stroke-opacity"]),
        number(&pill["stroke-width"]),
        number(&pill["padding-x"]),
        number(&pill["padding-y"]),
        number(&style["size"]),
        number(&style["weight"]),
        pill_states(&pill)
            .iter()
            .map(|(state, meaning)| format!("\"{state}\" to \"{meaning}\""))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    }
    for section in ["state", "gesture", "timing"] {
        let values = object(&tokens.raw, section);
        if section != "state" && values.is_empty() {
            continue;
        }
        kt.push_str(&format!("\n    object {} {{\n", capitalised(section)));
        for (name, value) in values {
            kt.push_str(&format!(
                "        val {}: Float = {}f\n",
                camel(&name),
                number(&value)
            ));
        }
        kt.push_str("    }\n");
    }
    kt.push_str("}\n");
    kt
}

/// A shadow's horizontal offset, signed: absent is 0, so the vertical-only shadows stay as they were.
fn shadow_x(shadow: &Value) -> String {
    shadow.get("x").map_or_else(|| "0".to_string(), number)
}

fn shadow_x_css(shadow: &Value) -> String {
    match shadow_x(shadow).as_str() {
        "0" => "0".to_string(),
        x => format!("{x}px"),
    }
}

fn shadow_x_kotlin(shadow: &Value) -> String {
    match shadow_x(shadow).as_str() {
        "0" => String::new(),
        x => format!("x = {x}.dp, "),
    }
}

fn kotlin_type(key: &str) -> &'static str {
    if unit(key).is_empty() {
        "Float"
    } else {
        "Dp"
    }
}

/// WinUI's own brush keys, overridden because DS26 wants one accent fill in every theme where WinUI
/// would derive a pale one from `SystemAccentColor`: (WinUI key, token). Emitted in the Default,
/// Light and Dark dictionaries only; under High Contrast WinUI's own system-colour brushes win
/// (ADEV-1).
///
/// `SystemAccentColor` and its `Light1..3` / `Dark1..3` ramp are not here: the ramp's six steps are
/// shades this register does not hold, and the generator does not derive one colour from another
/// (AWTD2-159), so the shell keeps that block written out.
const XAML_WINUI_KEYS: &[(&str, &str)] = &[
    ("AccentFillColorDefaultBrush", "accent"),
    ("AccentFillColorSecondaryBrush", "accent-hover"),
    ("TextOnAccentFillColorPrimaryBrush", "accent-text"),
];

/// A token's XAML name: `bg-primary` is `AstridBgPrimary`.
fn xaml_name(key: &str) -> String {
    format!("Astrid{}", capitalised(&camel(key)))
}

/// What a token reads as under Windows High Contrast, where the user's own colours win: text and
/// edges take the window text colour, a fill the window colour, and the accent the highlight pair.
fn high_contrast_colour(key: &str) -> &'static str {
    if key == "accent"
        || (key.starts_with("accent-") && key != "accent-text" && key != "accent-ink")
    {
        "SystemColorHighlightColor"
    } else if key == "accent-text" {
        "SystemColorHighlightTextColor"
    } else if key.starts_with("bg-")
        || key.ends_with("-bg")
        || matches!(
            key,
            "surface" | "surface-hover" | "surface-inverse" | "bubble-mine" | "bubble-other"
        )
    {
        "SystemColorWindowColor"
    } else if key.contains("disabled") {
        "SystemColorGrayTextColor"
    } else {
        "SystemColorWindowTextColor"
    }
}

fn xaml_size(key: &str, value: &Value) -> String {
    format!(
        "    <x:Double x:Key=\"Astrid{}\">{}</x:Double>\n",
        capitalised(&camel(key)),
        number(value)
    )
}

/// WinUI: one `ResourceDictionary` with the Default, Light, Dark and HighContrast
/// `ThemeDictionaries` a `ThemeResource` resolves from, plus the scales that do not change with the
/// theme. WinUI resolves `Default` when the system states no preference, so it carries the light
/// values beside `Light` (ADEV-1). WinUI has no third light-or-dark mode, so a theme beyond `light`
/// and `dark` (`ocean`) is not emitted here; High Contrast takes the system colours, never Astrid's.
fn windows_xaml(tokens: &Tokens) -> String {
    let mut xaml = String::from(
        "<ResourceDictionary\n    xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"\n    xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\">\n\n    <ResourceDictionary.ThemeDictionaries>\n",
    );
    let keys: Vec<&String> = tokens
        .themes
        .first()
        .map(|(_, theme)| theme.colours.keys().collect())
        .unwrap_or_default();
    let brush = |name: &str, colour: &str| {
        format!("            <SolidColorBrush x:Key=\"{name}\" Color=\"{colour}\" />\n")
    };
    for (dictionary, theme_name) in [
        ("Default", Some("light")),
        ("Light", Some("light")),
        ("Dark", Some("dark")),
        ("HighContrast", None),
    ] {
        xaml.push_str(&format!(
            "        <ResourceDictionary x:Key=\"{dictionary}\">\n"
        ));
        let theme = theme_name.and_then(|n| tokens.themes.iter().find(|(t, _)| t == n));
        // A token's colour in this dictionary; `None` for a brand reference with no value.
        let colour = |key: &str| -> Option<String> {
            match theme {
                Some((_, theme)) => match theme.colours.get(key)? {
                    Colour::Hex(r, g, b) => Some(format!("#{r:02X}{g:02X}{b:02X}")),
                    Colour::Brand(reference) => tokens
                        .brand
                        .get(reference)
                        .map(|(r, g, b)| format!("#{r:02X}{g:02X}{b:02X}")),
                },
                None => Some(format!("{{ThemeResource {}}}", high_contrast_colour(key))),
            }
        };
        for key in &keys {
            if let Some(colour) = colour(key) {
                xaml.push_str(&brush(&xaml_name(key), &colour));
            }
        }
        if theme.is_some() {
            for (key, token) in XAML_WINUI_KEYS {
                if let Some(colour) = colour(token) {
                    xaml.push_str(&brush(key, &colour));
                }
            }
        }
        xaml.push_str("        </ResourceDictionary>\n");
    }
    xaml.push_str("    </ResourceDictionary.ThemeDictionaries>\n\n");

    for (name, value) in object(&tokens.raw, "radius") {
        let word = match name.as_str() {
            "sm" => "Small",
            "md" => "Medium",
            "lg" => "Large",
            "xl" => "XLarge",
            other => other,
        };
        xaml.push_str(&format!(
            "    <CornerRadius x:Key=\"AstridRadius{word}\">{}</CornerRadius>\n",
            number(&value)
        ));
    }
    for step in tokens
        .raw
        .get("space")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        xaml.push_str(&format!(
            "    <x:Double x:Key=\"AstridSpace{0}\">{0}</x:Double>\n",
            number(step)
        ));
    }
    for step in tokens
        .raw
        .get("space")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        xaml.push_str(&format!(
            "    <Thickness x:Key=\"AstridInset{0}\">{0}</Thickness>\n",
            number(step)
        ));
    }
    xaml.push_str(&windows_layout(&object(
        &object(&tokens.raw, "layout"),
        "compact",
    )));
    for (name, motion) in object(&tokens.raw, "motion") {
        let base = capitalised(&camel(&name));
        xaml.push_str(&format!(
            "    <x:Double x:Key=\"Astrid{base}Ms\">{}</x:Double>\n",
            number(&motion["ms"])
        ));
        if let Some(damping) = motion.get("damping") {
            xaml.push_str(&format!(
                "    <x:Double x:Key=\"Astrid{base}Damping\">{}</x:Double>\n",
                number(damping)
            ));
        }
    }
    // The type scale: a size and a weight per style (`AstridTypeCompactRowTitleSize`). A weight is
    // a double here; the shell's `FontWeight` takes the number through a converter.
    for (density, styles) in object(&tokens.raw, "type") {
        for (name, style) in styles.as_object().into_iter().flatten() {
            let base = format!(
                "AstridType{}{}",
                capitalised(&camel(&density)),
                capitalised(&camel(name))
            );
            for (suffix, key) in [("Size", "size"), ("Weight", "weight")] {
                xaml.push_str(&format!(
                    "    <x:Double x:Key=\"{base}{suffix}\">{}</x:Double>\n",
                    number(&style[key])
                ));
            }
        }
    }
    let pill = object(&tokens.raw, "pill");
    let style = &tokens.raw["type"]["comfortable"]
        [pill.get("type").and_then(Value::as_str).unwrap_or_default()];
    for (key, value) in pill_sizes(&pill, style) {
        xaml.push_str(&xaml_size(key, value));
    }
    // The brush a state draws is the meaning's own (`AstridSuccess`, `AstridSuccessInk`).
    for (state, meaning) in pill_states(&pill) {
        xaml.push_str(&format!(
            "    <x:String x:Key=\"AstridPill{}Meaning\">{meaning}</x:String>\n",
            capitalised(&state)
        ));
    }
    for (name, value) in object(&tokens.raw, "state") {
        xaml.push_str(&xaml_size(&name, &value));
    }
    // `gesture.*` and `timing.*` carry their section in the key (`AstridGestureSwipeCommitDistance`),
    // since a bare `AstridSwipeCommitDistance` could collide with a layout length (ADEV-1015).
    for section in ["gesture", "timing"] {
        for (name, value) in object(&tokens.raw, section) {
            xaml.push_str(&xaml_size(&format!("{section}-{name}"), &value));
        }
    }
    xaml.push_str("</ResourceDictionary>\n");
    xaml
}

/// The compact `layout.*` tokens (Windows is a pointer layout): a radius is a `CornerRadius`, a
/// padding (`x`/`y`, or `x`/`top`/`bottom`, or uniform) is a `Thickness` in WinUI's
/// left,top,right,bottom order, and any other length an `x:Double`.
fn windows_layout(compact: &Map<String, Value>) -> String {
    let mut out = String::new();
    let mut paddings: std::collections::BTreeMap<String, Map<String, Value>> = Default::default();
    for (key, value) in compact {
        if let Some((base, side)) = key.split_once("-padding") {
            let side = side.trim_start_matches('-');
            paddings
                .entry(format!("{base}-padding"))
                .or_default()
                .insert(side.to_string(), value.clone());
        } else if key.ends_with("-radius") {
            out.push_str(&format!(
                "    <CornerRadius x:Key=\"{}\">{}</CornerRadius>\n",
                xaml_name(key),
                number(value)
            ));
        } else {
            out.push_str(&xaml_size(key, value));
        }
    }
    for (name, sides) in paddings {
        let get = |side: &str, fallback: &str| {
            sides
                .get(side)
                .or_else(|| sides.get(fallback))
                .or_else(|| sides.get(""))
                .map(number)
                .unwrap_or_else(|| "0".to_string())
        };
        let (x, y) = (get("x", ""), get("y", ""));
        let (top, bottom) = (get("top", "y"), get("bottom", "y"));
        let thickness = if x == top && x == bottom {
            x
        } else if top == y && bottom == y {
            format!("{x},{y}")
        } else {
            format!("{x},{top},{x},{bottom}")
        };
        out.push_str(&format!(
            "    <Thickness x:Key=\"{}\">{thickness}</Thickness>\n",
            xaml_name(&name)
        ));
    }
    out
}

/// The pill's lengths and ratios as XAML names, none if the source has no pill.
fn pill_sizes<'a>(
    pill: &'a Map<String, Value>,
    style: &'a Value,
) -> Vec<(&'static str, &'a Value)> {
    if pill.is_empty() {
        return Vec::new();
    }
    vec![
        ("pill-fill-opacity", &pill["fill-opacity"]),
        ("pill-stroke-opacity", &pill["stroke-opacity"]),
        ("pill-stroke-width", &pill["stroke-width"]),
        ("pill-padding-x", &pill["padding-x"]),
        ("pill-padding-y", &pill["padding-y"]),
        ("pill-type-size", &style["size"]),
        ("pill-type-weight", &style["weight"]),
    ]
}

/// VS Code's workbench colours: (theme key, token). Without this the extension has no colour
/// theme at all, so a partner's accent never reaches the workbench. The extension's own webviews
/// are not here: they read `--vscode-*` for the window and `web/astrid-tokens.css` for product
/// meanings under these themes (DS10, ADEV-198). Nor is syntax colouring — `tokens.json` has no
/// code palette, so this emitter invents none; astrid-vscode puts VS Code's own Light+/Dark+ syntax
/// colours beside the included file instead.
const VSCODE_COLOURS: &[(&str, &str)] = &[
    ("foreground", "text-primary"),
    ("descriptionForeground", "text-secondary"),
    ("disabledForeground", "text-muted"),
    ("focusBorder", "border-focus"),
    ("errorForeground", "error-ink"),
    ("editor.background", "bg-primary"),
    ("editor.foreground", "text-primary"),
    ("editor.selectionBackground", "bg-selected"),
    ("editorError.foreground", "error-ink"),
    ("editorWarning.foreground", "warning-ink"),
    ("editorInfo.foreground", "info-ink"),
    ("editorGroupHeader.tabsBackground", "bg-secondary"),
    ("tab.activeBackground", "bg-primary"),
    ("tab.activeForeground", "text-primary"),
    ("tab.inactiveBackground", "bg-secondary"),
    ("tab.inactiveForeground", "text-muted"),
    ("tab.border", "border"),
    ("sideBar.background", "bg-secondary"),
    ("sideBar.foreground", "text-primary"),
    ("sideBar.border", "border"),
    ("sideBarSectionHeader.background", "bg-tertiary"),
    ("sideBarSectionHeader.foreground", "text-secondary"),
    ("activityBar.background", "bg-secondary"),
    ("activityBar.foreground", "text-primary"),
    ("activityBar.inactiveForeground", "text-muted"),
    ("activityBar.border", "border"),
    ("activityBarBadge.background", "accent"),
    ("activityBarBadge.foreground", "accent-text"),
    ("statusBar.background", "header-bg"),
    ("statusBar.foreground", "text-primary"),
    ("statusBar.border", "header-border"),
    ("titleBar.activeBackground", "header-bg"),
    ("titleBar.activeForeground", "text-primary"),
    ("titleBar.border", "header-border"),
    ("panel.background", "bg-secondary"),
    ("panel.border", "border"),
    ("button.background", "accent"),
    ("button.foreground", "accent-text"),
    ("button.hoverBackground", "accent-hover"),
    ("badge.background", "accent"),
    ("badge.foreground", "accent-text"),
    ("progressBar.background", "accent"),
    ("textLink.foreground", "accent-ink"),
    ("textLink.activeForeground", "accent"),
    ("input.background", "input-bg"),
    ("input.foreground", "text-primary"),
    ("input.border", "input-border"),
    ("input.placeholderForeground", "input-placeholder"),
    ("dropdown.background", "input-bg"),
    ("dropdown.foreground", "text-primary"),
    ("dropdown.border", "input-border"),
    ("list.hoverBackground", "bg-hover"),
    ("list.activeSelectionBackground", "bg-selected"),
    ("list.activeSelectionForeground", "text-selected"),
    ("list.inactiveSelectionBackground", "bg-active"),
    ("list.errorForeground", "error-ink"),
    ("list.warningForeground", "warning-ink"),
    ("quickInput.background", "bg-primary"),
    ("editorWidget.background", "bg-secondary"),
    ("widget.border", "border"),
    ("notifications.background", "bg-secondary"),
    ("notifications.foreground", "text-primary"),
    ("notifications.border", "border"),
];

/// One VS Code colour theme per Astrid theme. A theme file carries literals, so a partner's accent
/// reaches it by regenerating from the partner's `tokens.json` — unlike Compose, there is nothing
/// to pass in at run time.
fn vscode_theme(tokens: &Tokens, name: &str, theme: &Theme) -> String {
    let mut json = format!(
        "{{\n  \"name\": \"Astrid {}\",\n  \"type\": \"{}\",\n  \"semanticHighlighting\": true,\n  \"colors\": {{\n",
        capitalised(name),
        theme.appearance
    );
    let entries: Vec<String> = VSCODE_COLOURS
        .iter()
        .filter_map(|(slot, token)| {
            let colour = theme.colours.get(*token)?;
            let (r, g, b) = match colour {
                Colour::Hex(r, g, b) => (*r, *g, *b),
                Colour::Brand(reference) => tokens.brand[reference],
            };
            Some(format!("    \"{slot}\": \"#{r:02X}{g:02X}{b:02X}\""))
        })
        .collect();
    json.push_str(&entries.join(",\n"));
    json.push_str("\n  }\n}\n");
    json
}

// ── Commands ──────────────────────────────────────────────────────────────────────────────────

/// The theme names the core can store, without `auto`, which is a choice between two of them.
pub fn core_theme_names() -> Vec<&'static str> {
    astrid_rules::theme::Theme::all()
        .into_iter()
        .filter(|theme| theme.is_dark().is_some())
        .map(astrid_rules::theme::Theme::wire)
        .collect()
}

fn load(root: &Path) -> Result<Tokens, ExitCode> {
    let path = root.join(SOURCE);
    let source = std::fs::read_to_string(&path).map_err(|err| {
        eprintln!("cannot read {}: {err}", path.display());
        ExitCode::FAILURE
    })?;
    parse(&source, &core_theme_names()).map_err(|problems| {
        eprintln!("{SOURCE} is not valid:");
        for problem in problems {
            eprintln!("  {problem}");
        }
        ExitCode::FAILURE
    })
}

/// Everything `gen-design` writes, relative to the repository root: the tokens' outputs, then the
/// shared art's (`design/assets`, the manifest's hashes included).
fn all_outputs(root: &Path) -> Result<Vec<(String, String)>, ExitCode> {
    let tokens = load(root)?;
    let mut out: Vec<(String, String)> = outputs(&tokens)
        .into_iter()
        .map(|(relative, contents)| (format!("{GENERATED}/{relative}"), contents))
        .collect();
    let assets = assets::load(root).and_then(|sources| assets::outputs(&sources, &tokens));
    match assets {
        Ok(mut files) => out.append(&mut files),
        Err(problems) => {
            eprintln!("{} is not valid:", assets::ASSETS);
            for problem in problems {
                eprintln!("  {problem}");
            }
            return Err(ExitCode::FAILURE);
        }
    }
    Ok(out)
}

/// `cargo xtask gen-design`: write every generated file.
pub fn generate(root: &Path) -> ExitCode {
    let files = match all_outputs(root) {
        Ok(files) => files,
        Err(code) => return code,
    };
    for (relative, contents) in files {
        let path = root.join(&relative);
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
        println!("wrote {relative}");
    }
    ExitCode::SUCCESS
}

/// A client that vendors generated design output, and how to find what it took (ADEV-162).
struct Client {
    /// The checkout directory name, which is also what the command line is matched on.
    name: &'static str,
    /// Where the client records the revision it vendored at, relative to its checkout. A client
    /// with none is compared against this repository's history instead (see
    /// [`compare_anywhere_on_main`]).
    revision_file: Option<&'static str>,
    /// (file under `GENERATED`, path in the client). The files the client vendors.
    files: &'static [(&'static str, &'static str)],
    /// Where the client vendors `design/assets`, if it does.
    assets: Option<&'static str>,
}

/// Every client that vendors design output. A client is a row here and nothing else: the check
/// reads the rest from the client's checkout and this repository's history.
const CLIENTS: &[Client] = &[
    Client {
        name: "astrid-web",
        revision_file: Some(WEB_REVISION),
        files: WEB_VENDORED,
        assets: Some(WEB_ASSETS),
    },
    Client {
        name: "astrid-windows",
        revision_file: Some("design/REVISION"),
        files: &[("windows/AstridTokens.xaml", "design/AstridTokens.xaml")],
        assets: None,
    },
    Client {
        name: "astrid-ios",
        revision_file: None,
        files: &[(
            "apple/AstridTokens.swift",
            "Astrid App/Utilities/AstridTokens.swift",
        )],
        assets: None,
    },
    Client {
        name: "astrid-android",
        revision_file: None,
        files: &[(
            "android/AstridTokens.kt",
            "app/src/main/java/com/astrid/design/AstridTokens.kt",
        )],
        assets: None,
    },
    // ADEV-198: the workbench themes Astrid Code defaults to, and the tokens its webviews size
    // themselves by. Vendored by astrid-vscode's `scripts/vendor-design.mjs`.
    Client {
        name: "astrid-vscode",
        revision_file: Some("design/REVISION"),
        files: &[
            (
                "vscode/astrid-light-color-theme.json",
                "design/astrid-light-color-theme.json",
            ),
            (
                "vscode/astrid-dark-color-theme.json",
                "design/astrid-dark-color-theme.json",
            ),
            (
                "vscode/astrid-ocean-color-theme.json",
                "design/astrid-ocean-color-theme.json",
            ),
            ("web/astrid-tokens.css", "design/astrid-tokens.css"),
        ],
        assets: None,
    },
];

/// `cargo xtask check-design [client checkouts…]`: the generated files are what the source
/// produces, and every client's vendored copies are this repository's at the revision they name.
///
/// A client is matched to a path by the checkout's directory name, so `../astrid-web` serves
/// astrid-web whatever else is named. Named on the command line: a difference is real. Found
/// beside this repository: a working copy there is routinely behind its own remote, so a difference
/// is printed and not failed — the same rule `check-pins` follows. A client with no checkout is
/// reported unchecked, never failed.
pub fn check(root: &Path, named: Vec<PathBuf>) -> ExitCode {
    let files = match all_outputs(root) {
        Ok(files) => files,
        Err(code) => return code,
    };
    let mut stale = 0;
    for (relative, expected) in files {
        let path = root.join(&relative);
        match std::fs::read_to_string(&path) {
            Ok(actual) if lf(&actual) == lf(&expected) => {
                println!("ok       {relative}")
            }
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
    if stale > 0 {
        eprintln!(
            "\n{stale} generated file(s) do not match {SOURCE} and {}. Run `cargo xtask gen-design`.",
            assets::ASSETS
        );
        return ExitCode::FAILURE;
    }

    let mut failed = Vec::new();
    for client in CLIENTS {
        let given = named
            .iter()
            .find(|path| path.file_name().is_some_and(|dir| dir == client.name));
        let is_named = given.is_some();
        let checkout = given
            .cloned()
            .unwrap_or_else(|| root.join("..").join(client.name));
        match vendored_differences(root, client, &checkout) {
            Vendored::Unavailable(why) => println!("\n{}: {why}; unchecked", client.name),
            Vendored::Compared { at, differences } if differences.is_empty() => {
                println!("\n{}: vendored copies match {at}", client.name);
            }
            Vendored::Compared { at, differences } => {
                for difference in &differences {
                    println!("\n{}: {difference} ({at})", client.name);
                }
                if is_named {
                    failed.push(client.name);
                } else {
                    println!(
                        "(found beside this repository rather than named; it may just need a pull)"
                    );
                }
            }
        }
    }
    if !failed.is_empty() {
        eprintln!(
            "\n{}: vendored design output is not this repository's at the revision it names.",
            failed.join(", ")
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

enum Vendored {
    /// No checkout, no recorded revision file, or a revision this history does not hold.
    Unavailable(String),
    /// What the copies were compared with (a revision, or a commit found by content), and how
    /// they differ.
    Compared {
        at: String,
        differences: Vec<String>,
    },
}

fn git_output(root: &Path, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).to_string())
}

/// The revision a client's copy says it was generated from: its `REVISION` file, else an
/// `astrid-core-revision:` line in the first lines of a vendored file. A revision cannot be written
/// into this repository's own generated files — the file would have to name the commit that
/// contains it — so it is written where the copy is vendored, by whoever vendors it.
fn revision_of(client: &Client, checkout: &Path) -> Option<String> {
    if let Some(file) = client.revision_file {
        if let Ok(text) = std::fs::read_to_string(checkout.join(file)) {
            return Some(text.trim().to_string());
        }
    }
    client.files.iter().find_map(|(_, vendored)| {
        std::fs::read_to_string(checkout.join(vendored))
            .ok()?
            .lines()
            .take(5)
            .find_map(|line| {
                line.split_once("astrid-core-revision:")
                    .map(|(_, rest)| rest.trim().trim_end_matches("-->").trim().to_string())
            })
    })
}

fn vendored_differences(root: &Path, client: &Client, checkout: &Path) -> Vendored {
    if !checkout.is_dir() {
        return Vendored::Unavailable(format!("no checkout at {}", checkout.display()));
    }
    match (revision_of(client, checkout), client.revision_file) {
        (Some(revision), _) => compare_at(root, client, checkout, &revision),
        (None, Some(file)) => Vendored::Unavailable(format!("no {file} in {}", checkout.display())),
        (None, None) => compare_anywhere_on_main(root, client, checkout),
    }
}

/// The client's files against this repository's at `revision`.
fn compare_at(root: &Path, client: &Client, checkout: &Path, revision: &str) -> Vendored {
    let show = |path: &str| git_output(root, &["show", &format!("{revision}:{path}")]);
    if git_output(root, &["cat-file", "-e", &format!("{revision}^{{commit}}")]).is_none() {
        return Vendored::Unavailable(format!("{revision} is not in this checkout's history"));
    }

    // Each file the client vendors, and where. A file this revision does not have and the client
    // does not either is one the client has not adopted yet (the art arrived after the tokens).
    let mut pairs: Vec<(String, String)> = client
        .files
        .iter()
        .map(|(generated, vendored)| (format!("{GENERATED}/{generated}"), vendored.to_string()))
        .collect();
    if let Some(dir) = client.assets {
        let manifest = format!("{}/{}", assets::ASSETS, assets::MANIFEST);
        pairs.push((manifest.clone(), format!("{dir}/{}", assets::MANIFEST)));
        if let Some(entries) = show(&manifest).and_then(|text| assets::parse_manifest(&text).ok()) {
            for entry in entries {
                pairs.push((
                    format!("{}/{}", assets::ASSETS, entry.file),
                    format!("{dir}/{}", entry.file),
                ));
            }
        }
    }

    let mut differences = Vec::new();
    for (ours, vendored) in pairs {
        let spec = format!("{revision}:{ours}");
        match (
            show(&ours),
            std::fs::read_to_string(checkout.join(&vendored)),
        ) {
            (None, Err(_)) => {}
            (None, Ok(_)) => differences.push(format!("{vendored} is not in {spec}")),
            (Some(_), Err(_)) => differences.push(format!("{vendored} is missing")),
            (Some(ours), Ok(theirs)) if lf(&theirs) == lf(&ours) => {}
            (Some(_), Ok(_)) => differences.push(format!("{vendored} differs from {spec}")),
        }
    }
    Vendored::Compared {
        at: revision.to_string(),
        differences,
    }
}

/// A client that records no revision (astrid-ios, astrid-android today): each
/// vendored file must be byte-identical to this repository's at **some commit on `main`**. That
/// still catches a hand-edited copy and one generated on an unmerged branch, which is what the
/// client's own hash gate cannot say, and it names the commit a copy equals (ADEV-162).
fn compare_anywhere_on_main(root: &Path, client: &Client, checkout: &Path) -> Vendored {
    let mut differences = Vec::new();
    let mut matched: Vec<String> = Vec::new();
    for (generated, vendored) in client.files {
        let ours = format!("{GENERATED}/{generated}");
        let Ok(theirs) = std::fs::read_to_string(checkout.join(vendored)) else {
            differences.push(format!("{vendored} is missing"));
            continue;
        };
        let theirs = lf(&theirs);
        let commits = ["origin/main", "main", "HEAD"]
            .iter()
            .find_map(|branch| git_output(root, &["log", "--format=%H", branch, "--", &ours]))
            .unwrap_or_default();
        let found = commits.lines().find(|commit| {
            git_output(root, &["show", &format!("{commit}:{ours}")])
                .is_some_and(|text| lf(&text) == theirs)
        });
        match found {
            Some(commit) => matched.push(commit.to_string()),
            None => differences.push(format!(
                "{vendored} equals {ours} at no commit on main: edited by hand, or generated from an unmerged branch"
            )),
        }
    }
    let at = match matched.first() {
        Some(commit) => format!("{commit}, found by content: no revision is recorded"),
        None => "no revision is recorded".to_string(),
    };
    Vendored::Compared { at, differences }
}

fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: &[&str] = &["light", "dark"];

    fn source(dark_extra: &str, muted: &str) -> String {
        format!(
            r##"{{
  "version": 1,
  "brand": {{ "accent": "#3B82F6" }},
  "themes": {{
    "light": {{ "appearance": "light", "colors": {{
      "bg-primary": "#FFFFFF", "bg-secondary": "#F9FAFB",
      "text-primary": "#111827", "text-secondary": "#4B5563", "text-muted": "{muted}",
      "accent": "{{brand.accent}}" }} }},
    "dark": {{ "appearance": "dark", "extends": "light", "colors": {{
      "bg-primary": "#111827", "bg-secondary": "#1F2937",
      "text-primary": "#FFFFFF", "text-secondary": "#D1D5DB", "text-muted": "#9CA3AF"{dark_extra} }} }}
  }},
  "palette": {{ "list": ["#EF4444"] }},
  "space": [2, 4],
  "radius": {{ "sm": 6 }},
  "shadow": {{ "sm": {{ "y": 1, "blur": 2, "alpha": 0.05 }} }},
  "type": {{ "comfortable": {{ "body": {{ "size": 17, "weight": 400 }} }} }},
  "motion": {{ "fast": {{ "ms": 150, "ease": "ease-out" }} }},
  "size": {{ "comfortable": {{ "leading-control": 34 }}, "repeat-frame-scale": 1.25 }},
  "layout": {{ "compact": {{ "row-min-height": 52 }}, "three-column-breakpoint": 1100 }},
  "state": {{ "press-scale": 0.98 }}
}}"##
        )
    }

    /// A theme inherits what it does not restate, so a new theme is a handful of overrides.
    #[test]
    fn a_theme_inherits_what_it_extends() {
        let tokens = parse(&source("", "#6B7280"), THEMES).expect("valid");
        let (name, dark) = &tokens.themes[1];
        assert_eq!(name, "dark");
        assert_eq!(dark.appearance, "dark");
        assert_eq!(dark.colours["bg-primary"], Colour::Hex(0x11, 0x18, 0x27));
        assert_eq!(
            dark.colours["accent"],
            Colour::Brand("accent".to_string()),
            "inherited"
        );
    }

    /// Every theme answers for the same names. A token only one theme has is a token a client
    /// will ask another theme for and not get.
    #[test]
    fn a_token_only_one_theme_defines_is_refused() {
        let problems = parse(&source(r##", "glow": "#FFFFFF""##, "#6B7280"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("themes.dark.colors.glow")),
            "{problems:?}"
        );
    }

    /// The web's AWTD-1496, at the source: grey text chosen for white, on a page that is not.
    #[test]
    fn text_a_theme_cannot_read_is_refused() {
        let problems = parse(&source("", "#9CA3AF"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("themes.light: text-muted on bg-primary")),
            "{problems:?}"
        );
    }

    /// astrid-web AWTD-1575: one mid-tone per meaning is a fill, not text. `text-red-600` became the
    /// error red and fell from 4.83:1 to 3.76:1 on white. The ink is held to body text's 4.5:1 on
    /// the theme's surfaces and on its own wash.
    #[test]
    fn an_ink_a_theme_cannot_read_is_refused() {
        let with_ink = |ink: &str| {
            source("", "#6B7280").replace(
                r##""accent": "{brand.accent}""##,
                &format!(
                    r##""accent": "{{brand.accent}}", "bg-hover": "#FFFFFF", "error": "#EF4444", "error-ink": "{ink}""##
                ),
            )
        };
        // The fill itself, as text.
        let problems = parse(&with_ink("#EF4444"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("themes.light: error-ink on bg-hover")),
            "{problems:?}"
        );
        // Readable on white (4.83:1) and not on its own wash (4.14:1).
        let problems = parse(&with_ink("#DC2626"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("themes.light: error-ink on the error wash over bg-hover")),
            "{problems:?}"
        );
        // Dark inherits it, and a red that reads on white does not on a dark card.
        let problems = parse(&with_ink("#B91C1C"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .all(|p| p.starts_with("themes.dark: error-ink")),
            "{problems:?}"
        );
    }

    /// The accent's ink is the brand's, so a partner replaces it with the accent; the committed
    /// inks are the values the register records.
    #[test]
    fn the_committed_inks_are_readable_and_the_accents_is_the_brands() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        for (name, theme) in &tokens.themes {
            for meaning in INK_MEANINGS {
                assert!(
                    theme.colours.contains_key(&format!("{meaning}-ink")),
                    "{name} has no {meaning}-ink"
                );
            }
            let want = if theme.appearance == "dark" {
                "accent-ink-dark"
            } else {
                "accent-ink"
            };
            assert_eq!(
                theme.colours["accent-ink"],
                Colour::Brand(want.to_string()),
                "{name}"
            );
        }
        let css = web_css(&tokens);
        assert!(
            css.contains("  --astrid-accent-ink: var(--brand-accent-ink-rgb, 29, 78, 216);"),
            "{css}"
        );
        assert!(
            css.contains("  --astrid-accent-ink: var(--brand-accent-ink-dark-rgb, 96, 165, 250);"),
            "{css}"
        );
    }

    /// astrid-web AWTD-1575 (Jon, 2026-11-11): a button's label is read, so the fill under it is
    /// dark enough for it. White on the old accent `#3B82F6` was 3.68:1 and on the old error red
    /// `#EF4444` 3.76:1.
    #[test]
    fn a_fill_its_label_cannot_be_read_on_is_refused() {
        let with_fills = |accent: &str, hover: &str, error: &str| {
            source("", "#6B7280")
                .replace(
                    r##""brand": { "accent": "#3B82F6" }"##,
                    &format!(
                        r##""brand": {{ "accent": "{accent}", "accent-hover": "{hover}", "accent-text": "#FFFFFF" }}"##
                    ),
                )
                .replace(
                    r##""accent": "{brand.accent}""##,
                    &format!(
                        r##""accent": "{{brand.accent}}", "accent-hover": "{{brand.accent-hover}}", "accent-text": "{{brand.accent-text}}", "error": "{error}""##
                    ),
                )
        };
        let problems = parse(&with_fills("#3B82F6", "#2563EB", "#EF4444"), THEMES).unwrap_err();
        for theme in THEMES {
            for refused in [
                format!("themes.{theme}: accent-text on accent is 3.68:1"),
                format!("themes.{theme}: accent-text on error is 3.76:1"),
            ] {
                assert!(
                    problems.iter().any(|p| p.starts_with(&refused)),
                    "{refused}: {problems:?}"
                );
            }
        }
        assert_eq!(problems.len(), 4, "{problems:?}");
        // A hover lighter than the fill loses the label again.
        let problems = parse(&with_fills("#2563EB", "#3B82F6", "#DC2626"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .all(|p| p.contains("accent-text on accent-hover is 3.68:1")),
            "{problems:?}"
        );
        assert!(parse(&with_fills("#2563EB", "#1D4ED8", "#DC2626"), THEMES).is_ok());
    }

    /// The accent that carries a white label is 2.84:1 as a line on a dark card, so a dark theme's
    /// focus ring is the accent's lighter shade, and one that cannot be seen is refused.
    #[test]
    fn a_focus_ring_a_theme_cannot_show_is_refused() {
        let with_ring = |dark: &str| {
            source(dark, "#6B7280").replace(
                r##""accent": "{brand.accent}""##,
                r##""accent": "{brand.accent}", "border-focus": "#2563EB""##,
            )
        };
        let problems = parse(&with_ring(""), THEMES).unwrap_err();
        assert_eq!(
            problems,
            vec!["themes.dark: border-focus on bg-secondary is 2.84:1, under 3:1".to_string()]
        );
        assert!(parse(&with_ring(r##", "border-focus": "#60A5FA""##), THEMES).is_ok());
    }

    /// The committed fills carry their labels in every theme, and the values are the ones the
    /// register records (DS26).
    #[test]
    fn every_board_status_has_a_solid_fill_in_every_theme_adev_760() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        for (name, theme) in &tokens.themes {
            for kind in ["inbox", "waiting", "ready", "doing", "done", "custom"] {
                let fill = format!("status-fill-{kind}");
                assert!(theme.colours.contains_key(&fill), "{name}: {fill}");
                assert!(
                    LABELLED_FILLS.contains(&(fill.as_str(), "status-fill-text")),
                    "{fill} is not held to 4.5:1"
                );
            }
            assert!(theme.colours.contains_key("status-fill-text"), "{name}");
        }
    }

    #[test]
    fn the_committed_fills_carry_their_labels() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        assert_eq!(tokens.brand["accent"], (37, 99, 235));
        assert_eq!(tokens.brand["accent-hover"], (29, 78, 216));
        let white = (255, 255, 255);
        for (name, theme) in &tokens.themes {
            assert_eq!(theme.colours["error"], Colour::Hex(220, 38, 38), "{name}");
            assert_eq!(
                theme.colours["accent"],
                Colour::Brand("accent".to_string()),
                "{name}"
            );
            let ring = if theme.appearance == "dark" {
                "accent-ink-dark"
            } else {
                "accent"
            };
            assert_eq!(
                theme.colours["priority-low"],
                Colour::Brand(ring.to_string()),
                "{name}"
            );
            assert_eq!(
                theme.colours["border-focus"],
                Colour::Brand(ring.to_string()),
                "{name}"
            );
        }
        assert!(contrast(white, tokens.brand["accent"]) >= AA_BODY);
        assert!(contrast(white, tokens.brand["accent-hover"]) >= AA_BODY);
        assert!(contrast(white, (220, 38, 38)) >= AA_BODY);
    }

    /// astrid-web AWTD-1575: low priority is the accent, and the accent that carries a white label
    /// is 2.84:1 on a dark card, where the repeat frame went dim. A dark theme draws it in the
    /// accent's lighter shade, and a priority colour a card cannot show is refused.
    #[test]
    fn a_priority_a_card_cannot_show_is_refused() {
        let with_low = |dark: &str| {
            source(dark, "#6B7280").replace(
                r##""accent": "{brand.accent}""##,
                r##""accent": "{brand.accent}", "bg-hover": "#FFFFFF", "priority-low": "#2563EB""##,
            )
        };
        let problems = parse(&with_low(""), THEMES).unwrap_err();
        assert_eq!(
            problems,
            vec!["themes.dark: priority-low on bg-secondary is 2.84:1, under 3:1".to_string()]
        );
        assert!(parse(&with_low(r##", "priority-low": "#60A5FA""##), THEMES).is_ok());
    }

    /// The committed priority colours show on every theme's card, bar the ones the register
    /// records (DS22), and each of those is still under the line: an exception that no longer
    /// fails is one to delete.
    #[test]
    fn the_committed_priorities_show_on_the_card() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let value = |theme: &Theme, key: &str| match &theme.colours[key] {
            Colour::Hex(r, g, b) => (*r, *g, *b),
            Colour::Brand(reference) => tokens.brand[reference],
        };
        for (name, theme) in &tokens.themes {
            let card = value(theme, ink_card(&theme.appearance));
            for priority in PRIORITIES {
                let ratio = contrast(value(theme, priority), card);
                let recorded = FAINT_PRIORITIES.contains(&(theme.appearance.as_str(), priority));
                assert_eq!(
                    ratio < AA_LINE,
                    recorded,
                    "{name}: {priority} is {ratio:.2}:1 on the card"
                );
            }
            // The others are their own colours in every theme.
            assert_eq!(theme.colours["priority-none"], Colour::Hex(107, 114, 128));
            assert_eq!(theme.colours["priority-medium"], Colour::Hex(251, 191, 36));
            assert_eq!(theme.colours["priority-high"], Colour::Hex(239, 68, 68));
        }
    }

    /// AWTD-1605: the check mark's green is the art's, not a theme's, so a theme that restates it
    /// is refused, and the committed value is the one the art was drawn in.
    #[test]
    fn the_check_green_is_the_same_in_every_theme() {
        let with_check = |dark: &str| {
            source(dark, "#6B7280").replace(
                r##""accent": "{brand.accent}""##,
                r##""accent": "{brand.accent}", "checkbox-check": "#89A912""##,
            )
        };
        assert!(parse(&with_check(""), THEMES).is_ok());
        let problems =
            parse(&with_check(r##", "checkbox-check": "#A3C61A""##), THEMES).unwrap_err();
        assert_eq!(
            problems,
            vec!["themes.dark.colors.checkbox-check differs from light's; it is the same in every theme".to_string()]
        );

        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        for (name, theme) in &tokens.themes {
            assert_eq!(
                theme.colours["checkbox-check"],
                Colour::Hex(0x89, 0xA9, 0x12),
                "{name}"
            );
        }
    }

    /// ADEV-840 (task afdbc15b): a switch's thumb is white in every theme, as iOS's system switch
    /// draws it. The web drew it in `surface`, a dark circle in Dark. It is a token of its own, and
    /// one no theme restyles.
    #[test]
    fn the_switch_thumb_is_white_in_every_theme_adev_840() {
        assert!(THEME_INVARIANT.contains(&CONTROL_THUMB));
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        for (name, theme) in &tokens.themes {
            assert_eq!(
                theme.colours.get(CONTROL_THUMB),
                Some(&Colour::Hex(0xFF, 0xFF, 0xFF)),
                "{name}"
            );
        }
    }

    /// astrid-web AWTD-1612: the categorical palette is a fill and an ink per hue, and the ink is
    /// held to what a status ink is: 4.5:1 on the card, on `bg-secondary` and on its own wash.
    #[test]
    fn a_category_ink_a_theme_cannot_read_is_refused() {
        let with_ink = |ink: &str| {
            source("", "#6B7280").replace(
                r##""accent": "{brand.accent}""##,
                &format!(
                    r##""accent": "{{brand.accent}}", "bg-hover": "#FFFFFF", "category-blue": "#3B82F6", "category-blue-ink": "{ink}""##
                ),
            )
        };
        // The fill as text: 3.68:1 on white.
        let problems = parse(&with_ink("#3B82F6"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("themes.light: category-blue-ink on bg-hover")),
            "{problems:?}"
        );
        // A blue that reads on white is too dark on Dark's card, which inherits it.
        let problems = parse(&with_ink("#1D4ED8"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .all(|p| p.starts_with("themes.dark: category-blue-ink")),
            "{problems:?}"
        );
    }

    /// An agent's name or icon is drawn on the card and inside its own bubble, so its ink reads on
    /// both (astrid-web AWTD-1612).
    #[test]
    fn an_agent_ink_its_bubble_hides_is_refused() {
        let with_agent = |ink: &str| {
            source("", "#6B7280").replace(
                r##""accent": "{brand.accent}""##,
                &format!(
                    r##""accent": "{{brand.accent}}", "bg-hover": "#FFFFFF", "agent": "#A855F7", "agent-ink": "{ink}", "agent-bubble": "#C4B5FD""##
                ),
            )
        };
        let problems = parse(&with_agent("#9333EA"), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("themes.light: agent-ink on agent-bubble")),
            "{problems:?}"
        );
    }

    /// A surface that is dark in every theme (a media viewer, a code block, a landing footer) is
    /// one colour everywhere, and the dark theme's text reads on it, because that is what a client
    /// draws there (astrid-web AWTD-1612).
    #[test]
    fn the_inverse_surface_is_one_dark_colour() {
        let with_inverse = |light: &str, dark: &str| {
            source(dark, "#6B7280").replace(
                r##""accent": "{brand.accent}""##,
                &format!(r##""accent": "{{brand.accent}}", "surface-inverse": "{light}""##),
            )
        };
        assert!(parse(&with_inverse("#111827", ""), THEMES).is_ok());
        let problems = parse(
            &with_inverse("#111827", r##", "surface-inverse": "#1F2937""##),
            THEMES,
        )
        .unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("themes.dark.colors.surface-inverse differs")),
            "{problems:?}"
        );
        let problems = parse(&with_inverse("#6B7280", ""), THEMES).unwrap_err();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("themes.dark: text-muted on surface-inverse")),
            "{problems:?}"
        );
    }

    /// The committed palette has every hue in every theme, fill and ink.
    #[test]
    fn the_committed_categories_have_a_fill_and_an_ink() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        assert!((6..=8).contains(&CATEGORIES.len()));
        for (name, theme) in &tokens.themes {
            for hue in CATEGORIES {
                for key in [format!("category-{hue}"), format!("category-{hue}-ink")] {
                    assert!(theme.colours.contains_key(&key), "{name} has no {key}");
                }
            }
            for key in ["agent", "agent-ink", "surface-inverse"] {
                assert!(theme.colours.contains_key(key), "{name} has no {key}");
            }
        }
    }

    /// A theme the core cannot name is one nobody can choose.
    #[test]
    fn the_themes_are_the_cores_theme_modes() {
        let problems = parse(&source("", "#6B7280"), &["light", "dark", "ocean"]).unwrap_err();
        assert!(
            problems.iter().any(|p| p.contains("astrid_rules::theme")),
            "{problems:?}"
        );
    }

    #[test]
    fn a_colour_is_a_literal_or_the_brands() {
        assert_eq!(
            Colour::parse("#88dcf8"),
            Some(Colour::Hex(0x88, 0xDC, 0xF8))
        );
        assert_eq!(
            Colour::parse("{brand.accent}"),
            Some(Colour::Brand("accent".to_string()))
        );
        assert_eq!(Colour::parse("#FFF"), None);
        assert_eq!(Colour::parse("red"), None);
    }

    /// The web composes `rgb(var(--x))`, and a partner's accent must still win over Astrid's.
    #[test]
    fn the_web_gets_triplets_and_a_brand_fallback() {
        let tokens = parse(&source("", "#6B7280"), THEMES).expect("valid");
        let css = web_css(&tokens);
        assert!(css.contains(".dark {\n  color-scheme: dark;"), "{css}");
        assert!(css.contains("  --astrid-bg-primary: 17, 24, 39;"), "{css}");
        assert!(
            css.contains("  --astrid-accent: var(--brand-accent-rgb, 59, 130, 246);"),
            "{css}"
        );
        assert!(css.contains("  --astrid-space-4: 4px;"), "{css}");
        assert!(
            css.contains("  --astrid-size-comfortable-leading-control: 34px;"),
            "{css}"
        );
        assert!(
            css.contains("  --astrid-layout-compact-row-min-height: 52px;"),
            "{css}"
        );
        assert!(
            css.contains("  --astrid-layout-three-column-breakpoint: 1100px;"),
            "{css}"
        );
        assert!(css.contains("  --astrid-state-press-scale: 0.98;"), "{css}");
        assert!(
            css.contains("  --astrid-size-repeat-frame-scale: 1.25;"),
            "{css}"
        );
    }

    /// Compose takes the brand as a parameter rather than a literal, so a partner's build passes
    /// `BuildConfig`'s accent instead of regenerating the file (AATD-85).
    #[test]
    fn compose_takes_the_brand_as_a_parameter() {
        let tokens = parse(&source("", "#6B7280"), THEMES).expect("valid");
        let kt = compose_kotlin(&tokens);
        assert!(kt.starts_with("package com.astrid.design\n"), "{kt}");
        assert!(
            kt.contains("    val accent: Color = Color(0xFF3B82F6),\n"),
            "{kt}"
        );
        assert!(
            kt.contains("fun dark(brand: AstridBrand = AstridBrand()): AstridPalette = AstridPalette(\n        appearance = AstridAppearance.DARK,"),
            "{kt}"
        );
        assert!(kt.contains("        accent = brand.accent,"), "{kt}");
        assert!(
            kt.contains("        bgPrimary = Color(0xFF111827),"),
            "{kt}"
        );
        assert!(kt.contains("        \"dark\" -> dark(brand)"), "{kt}");
        assert!(kt.contains("        val s4: Dp = 4.dp"), "{kt}");
        assert!(kt.contains("        val sm: Dp = 6.dp"), "{kt}");
        assert!(
            kt.contains("AstridShadow(y = 1.dp, blur = 2.dp, alpha = 0.05f)"),
            "{kt}"
        );
        assert!(
            kt.contains("AstridTextStyle(size = 17.sp, weight = FontWeight(400))"),
            "{kt}"
        );
        assert!(
            kt.contains("        val fastDurationMillis: Int = 150"),
            "{kt}"
        );
        assert!(
            kt.contains("            val leadingControl: Dp = 34.dp"),
            "{kt}"
        );
        assert!(
            kt.contains("        val repeatFrameScale: Float = 1.25f"),
            "{kt}"
        );
        assert!(kt.contains("        val pressScale: Float = 0.98f"), "{kt}");
    }

    /// ADEV-1015: how a touch moves and how long things wait are tokens too. `gesture.*` (lengths
    /// in points, speeds in points a second, fractions) and `timing.*` (milliseconds) reach every
    /// platform under their own names, as `state.*` does, so web, Android and Windows read the
    /// iPhone's thresholds instead of inventing their own.
    #[test]
    fn adev_1015_gesture_and_timing_reach_every_platform() {
        let with_sections = source("", "#6B7280").replace(
            r#""state": { "press-scale": 0.98 }"#,
            r#""state": { "press-scale": 0.98 },
  "gesture": { "swipe-commit-distance": 80 },
  "timing": { "banner-dismiss-ms": 5000 }"#,
        );
        assert!(
            with_sections.contains("\"gesture\""),
            "the fixture took the sections"
        );
        let tokens = parse(&with_sections, THEMES).expect("valid");

        let css = web_css(&tokens);
        assert!(
            css.contains("  --astrid-gesture-swipe-commit-distance: 80;"),
            "{css}"
        );
        assert!(
            css.contains("  --astrid-timing-banner-dismiss-ms: 5000;"),
            "{css}"
        );

        let swift = apple_swift(&tokens);
        assert!(
            swift.contains(
                "    enum Gesture {\n        static let swipeCommitDistance: Double = 80\n"
            ),
            "{swift}"
        );
        assert!(
            swift
                .contains("    enum Timing {\n        static let bannerDismissMs: Double = 5000\n"),
            "{swift}"
        );

        let kt = compose_kotlin(&tokens);
        assert!(
            kt.contains("    object Gesture {\n        val swipeCommitDistance: Float = 80f\n"),
            "{kt}"
        );
        assert!(
            kt.contains("    object Timing {\n        val bannerDismissMs: Float = 5000f\n"),
            "{kt}"
        );

        let xaml = windows_xaml(&tokens);
        assert!(
            xaml.contains("<x:Double x:Key=\"AstridGestureSwipeCommitDistance\">80</x:Double>"),
            "{xaml}"
        );
        assert!(
            xaml.contains("<x:Double x:Key=\"AstridTimingBannerDismissMs\">5000</x:Double>"),
            "{xaml}"
        );
    }

    /// ADEV-1027: the UIKit timings CONTRACTS.md marked "to measure" were measured in the running
    /// iPhone app (iOS 27.2 simulator, astrid-ios `UIKitMotionMeasurementUITests`) and are tokens,
    /// so a client without UIKit copies the iPhone's numbers instead of guessing them. Each value
    /// is checked against the range the measurement allows, not only for presence.
    #[test]
    fn adev_1027_uikit_motion_measured_on_ios_is_tokens() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let value = |section: &str, name: &str| {
            tokens.raw[section][name]
                .as_f64()
                .unwrap_or_else(|| panic!("{section}.{name} is not a token"))
        };
        let within = |section: &str, name: &str, low: f64, high: f64| {
            let v = value(section, name);
            assert!(
                (low..=high).contains(&v),
                "{section}.{name} = {v}, outside {low}..={high}"
            );
        };
        within("timing", "nav-push-ms", 300.0, 500.0);
        within("timing", "nav-pop-ms", 200.0, 400.0);
        within("timing", "sheet-present-ms", 250.0, 500.0);
        within("gesture", "nav-pop-commit-fraction", 0.4, 0.6);
        within("gesture", "sheet-dismiss-fraction", 0.1, 0.9);
        within("gesture", "context-menu-press-ms", 250.0, 600.0);
        within("state", "sheet-backdrop-dim", 0.05, 0.5);
        // A UIKit long press opens the menu sooner than Astrid's own timed long press.
        assert!(value("gesture", "context-menu-press-ms") < value("gesture", "long-press-ms"));

        let swift = apple_swift(&tokens);
        assert!(swift.contains("static let navPushMs: Double = "), "{swift}");
        assert!(
            swift.contains("static let sheetBackdropDim: Double = "),
            "{swift}"
        );
    }

    /// ADEV-1021: one size-class definition and the remaining waits, read from the iPhone and
    /// iPad apps, so web's seven phone/tablet definitions and its disagreeing timers have one
    /// source. iOS splits the window on every iPad (the narrowest is the iPad mini, 744 pt wide
    /// in portrait) and shows three columns in landscape (iPad landscape starts at 1133 pt,
    /// portrait ends at 1032), so the widths that reproduce it are 744 and the existing 1100.
    #[test]
    fn adev_1021_size_class_and_timing_tokens_follow_ios() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let value = |section: &str, name: &str| {
            tokens.raw[section][name]
                .as_f64()
                .unwrap_or_else(|| panic!("{section}.{name} is not a token"))
        };
        assert_eq!(value("layout", "size-class-regular-min-width"), 744.0);
        assert_eq!(value("layout", "size-class-wide-min-width"), 1100.0);
        assert_eq!(
            value("layout", "size-class-wide-min-width"),
            value("layout", "three-column-breakpoint"),
            "one wide threshold, not two"
        );
        assert_eq!(value("gesture", "long-press-slop"), 10.0);
        assert_eq!(value("timing", "search-debounce-ms"), 300.0);
        assert_eq!(value("timing", "mention-filter-debounce-ms"), 100.0);
        assert_eq!(value("timing", "autosave-debounce-ms"), 300.0);
        assert_eq!(value("timing", "copy-feedback-ms"), 2000.0);
        assert_eq!(value("timing", "saved-feedback-ms"), 1000.0);

        let swift = apple_swift(&tokens);
        assert!(
            swift.contains("static let sizeClassRegularMinWidth: CGFloat = 744"),
            "{swift}"
        );
        assert!(
            swift.contains("static let copyFeedbackMs: Double = 2000"),
            "{swift}"
        );
        let css = web_css(&tokens);
        assert!(
            css.contains("  --astrid-timing-search-debounce-ms: 300;"),
            "{css}"
        );
    }

    /// Material's slots are filled from Astrid's names, so a standard Compose component needs no
    /// second palette; a slot whose token a theme does not define is left at Material's own.
    #[test]
    fn compose_fills_materials_slots_from_astrids_names() {
        let tokens = parse(&source("", "#6B7280"), THEMES).expect("valid");
        let kt = compose_kotlin(&tokens);
        assert!(kt.contains("        primary = palette.accent,\n"), "{kt}");
        assert!(
            kt.contains("        background = palette.bgPrimary,\n"),
            "{kt}"
        );
        assert!(
            kt.contains("        onBackground = palette.textPrimary,\n"),
            "{kt}"
        );
        // The fixture has no `error`, so Material keeps its own.
        assert!(!kt.contains("        error = palette.error,\n"), "{kt}");
    }

    /// A VS Code theme is literals: the accent reaches the workbench by being generated into it.
    #[test]
    fn a_vscode_theme_maps_the_workbench_onto_the_tokens() {
        let tokens = parse(&source("", "#6B7280"), THEMES).expect("valid");
        let (name, dark) = &tokens.themes[1];
        let json = vscode_theme(&tokens, name, dark);
        assert!(json.starts_with("{\n  \"name\": \"Astrid Dark\",\n  \"type\": \"dark\","));
        assert!(
            json.contains("    \"editor.background\": \"#111827\""),
            "{json}"
        );
        assert!(
            json.contains("    \"sideBar.background\": \"#1F2937\""),
            "{json}"
        );
        assert!(json.contains("    \"foreground\": \"#FFFFFF\""), "{json}");
        assert!(
            json.contains("    \"descriptionForeground\": \"#D1D5DB\""),
            "{json}"
        );
        // A key whose token the fixture does not define is left out, not emitted empty.
        assert!(!json.contains("focusBorder"), "{json}");
        let parsed: Value = serde_json::from_str(&json).expect("a theme file is JSON");
        assert_eq!(parsed["semanticHighlighting"], Value::Bool(true));
    }

    /// Every key both emitters map names a token the real themes resolve. A token renamed in the
    /// source would otherwise silently drop a workbench colour or a Material slot.
    #[test]
    fn both_emitters_map_tokens_the_committed_themes_define() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        for (name, theme) in &tokens.themes {
            for (slot, token) in VSCODE_COLOURS {
                assert!(
                    theme.colours.contains_key(*token),
                    "vscode {slot} names {token}, which themes.{name} does not define"
                );
            }
            for (slot, token) in MATERIAL_SLOTS {
                assert!(
                    theme.colours.contains_key(*token),
                    "material {slot} names {token}, which themes.{name} does not define"
                );
            }
        }
    }

    /// AWTD-1699: Windows gets its brushes from the register, in the three dictionaries WinUI
    /// resolves a `ThemeResource` from, under the names the shell already uses.
    #[test]
    fn xaml_has_light_dark_and_high_contrast_with_the_shells_names() {
        let root = crate::repo_root();
        let text = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&text, &core_theme_names()).expect("valid");
        let xaml = windows_xaml(&tokens);
        for key in ["Light", "Dark", "HighContrast"] {
            assert!(
                xaml.contains(&format!("x:Key=\"{key}\"")),
                "{key} dictionary"
            );
        }
        for name in ["AstridSurface", "AstridBorder", "AstridTextMuted"] {
            assert_eq!(
                xaml.matches(&format!("x:Key=\"{name}\"")).count(),
                4,
                "{name} is in every dictionary"
            );
        }
        assert!(xaml.contains("<CornerRadius x:Key=\"AstridRadiusSmall\">6</CornerRadius>"));
        assert!(xaml.contains("x:Key=\"AstridSpringDamping\""));
        // ADEV-215: the compact layout tokens and a Thickness form of the space scale.
        for line in [
            "<x:Double x:Key=\"AstridRowMinHeight\">52</x:Double>",
            "<CornerRadius x:Key=\"AstridRowRadius\">8</CornerRadius>",
            "<CornerRadius x:Key=\"AstridDetailPanelRadius\">14</CornerRadius>",
            "<Thickness x:Key=\"AstridRowPadding\">12,9</Thickness>",
            "<Thickness x:Key=\"AstridBoardCardPadding\">8</Thickness>",
            "<Thickness x:Key=\"AstridBoardColumnHeaderPadding\">10,10,10,8</Thickness>",
            "<Thickness x:Key=\"AstridBoardColumnBodyPadding\">10,0</Thickness>",
            "<Thickness x:Key=\"AstridBoardPadding\">16</Thickness>",
            "<x:Double x:Key=\"AstridSubtaskIndent\">16</x:Double>",
            "<Thickness x:Key=\"AstridInset8\">8</Thickness>",
        ] {
            assert!(xaml.contains(line), "{line}");
        }
        assert!(
            xaml.contains("SystemColorWindowTextColor"),
            "high contrast uses system colours"
        );
        assert!(outputs(&tokens)
            .iter()
            .any(|(path, _)| path == "windows/AstridTokens.xaml"));
    }

    /// ADEV-217: the type scale reaches Windows too, as a size and a weight per style, outside the
    /// theme dictionaries, so the shell's `FontSize` literals have a resource to name.
    #[test]
    fn xaml_has_the_type_scale_as_size_and_weight_doubles() {
        let root = crate::repo_root();
        let text = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&text, &core_theme_names()).expect("valid");
        let xaml = windows_xaml(&tokens);
        assert!(xaml.contains("<x:Double x:Key=\"AstridTypeCompactDetailBodySize\">13</x:Double>"));
        assert!(xaml.contains("<x:Double x:Key=\"AstridTypeCompactRowTitleWeight\">500</x:Double>"));
        for (density, styles) in object(&tokens.raw, "type") {
            for (name, _) in styles.as_object().into_iter().flatten() {
                let base = format!(
                    "AstridType{}{}",
                    capitalised(&camel(&density)),
                    capitalised(&camel(name))
                );
                for suffix in ["Size", "Weight"] {
                    assert_eq!(
                        xaml.matches(&format!("x:Key=\"{base}{suffix}\"")).count(),
                        1,
                        "{base}{suffix} is emitted once, outside the theme dictionaries"
                    );
                }
            }
        }
    }

    /// The brushes of one theme dictionary in the generated XAML: (key, colour).
    fn xaml_brushes(xaml: &str, dictionary: &str) -> Vec<(String, String)> {
        let start = format!("<ResourceDictionary x:Key=\"{dictionary}\">");
        let body = xaml
            .split(&start)
            .nth(1)
            .unwrap_or_else(|| panic!("no {dictionary} dictionary"));
        let body = body.split("</ResourceDictionary>").next().unwrap();
        body.lines()
            .filter_map(|line| {
                let key = line.split("x:Key=\"").nth(1)?.split('"').next()?;
                let colour = line.split("Color=\"").nth(1)?.split('"').next()?;
                Some((key.to_string(), colour.to_string()))
            })
            .collect()
    }

    fn committed_xaml() -> String {
        let root = crate::repo_root();
        let text = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        windows_xaml(&parse(&text, &core_theme_names()).expect("valid"))
    }

    /// ADEV-1, gap 1: WinUI resolves `Default`, not `Light`, when the system states no preference,
    /// and the shell's `ThemeBrushes.Resolve` asks for `"Default"` by name. It carries the light
    /// values, and `Light` stays beside it.
    #[test]
    fn xaml_has_a_default_dictionary_with_the_light_values_adev_1() {
        let xaml = committed_xaml();
        let default = xaml_brushes(&xaml, "Default");
        assert!(!default.is_empty(), "Default dictionary has brushes");
        assert_eq!(default, xaml_brushes(&xaml, "Light"), "Default is Light");
        assert_ne!(default, xaml_brushes(&xaml, "Dark"));
        let order: Vec<usize> = ["Default", "Light", "Dark", "HighContrast"]
            .iter()
            .map(|d| xaml.find(&format!("x:Key=\"{d}\"")).expect(d))
            .collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "dictionary order");
    }

    /// ADEV-1, gaps 2 and 3: the five names astrid-windows' `GeneratedNames` table maps by hand
    /// (`DesignTokenTests.cs`), each the token that table names in that theme. `AstridSurface` is
    /// the card (DS9, ADEV-160): the `surface` token itself, no longer an alias of `bg-hover` on
    /// light and `bg-secondary` on dark.
    #[test]
    fn xaml_emits_the_shells_surface_and_winui_accent_names_adev_1() {
        let xaml = committed_xaml();
        let expected = [
            ("AstridSurface", "AstridBgHover", "AstridBgSecondary"),
            ("AstridSurfaceHover", "AstridBgTertiary", "AstridBgTertiary"),
            (
                "AccentFillColorDefaultBrush",
                "AstridAccent",
                "AstridAccent",
            ),
            (
                "AccentFillColorSecondaryBrush",
                "AstridAccentHover",
                "AstridAccentHover",
            ),
            (
                "TextOnAccentFillColorPrimaryBrush",
                "AstridAccentText",
                "AstridAccentText",
            ),
        ];
        for (dictionary, dark) in [("Default", false), ("Light", false), ("Dark", true)] {
            let brushes = xaml_brushes(&xaml, dictionary);
            let colour = |name: &str| {
                let found: Vec<&String> = brushes
                    .iter()
                    .filter(|(key, _)| key == name)
                    .map(|(_, colour)| colour)
                    .collect();
                assert_eq!(found.len(), 1, "{name} once in {dictionary}");
                found[0].clone()
            };
            for (alias, light_source, dark_source) in expected {
                let source = if dark { dark_source } else { light_source };
                assert_eq!(colour(alias), colour(source), "{alias} in {dictionary}");
            }
        }
        // The case the old single-token alias got wrong: Dark's card is not its page.
        let dark = xaml_brushes(&xaml, "Dark");
        assert!(dark.contains(&("AstridSurface".into(), "#1F2937".into())));

        // High Contrast: the Astrid surfaces take the system window colour, and WinUI's own accent
        // keys are left to WinUI, which derives them from the user's high-contrast colours.
        let contrast = xaml_brushes(&xaml, "HighContrast");
        for alias in ["AstridSurface", "AstridSurfaceHover"] {
            assert!(contrast.contains(&(
                alias.into(),
                "{ThemeResource SystemColorWindowColor}".into()
            )));
        }
        for winui in [
            "AccentFillColorDefaultBrush",
            "AccentFillColorSecondaryBrush",
            "TextOnAccentFillColorPrimaryBrush",
        ] {
            assert!(
                contrast.iter().all(|(key, _)| key != winui),
                "{winui} is not overridden under High Contrast"
            );
        }
    }

    /// ADEV-160 (DS9): the surfaces are tokens, and the panel shadow carries its direction into
    /// every client's file.
    #[test]
    fn surfaces_and_the_directional_panel_shadow_are_tokens_adev_160() {
        let xaml = committed_xaml();
        for (dictionary, surface, panel) in [
            ("Light", "#FFFFFF", "#FFFFFF"),
            ("Dark", "#1F2937", "#1F2937"),
        ] {
            let brushes = xaml_brushes(&xaml, dictionary);
            assert!(brushes.contains(&("AstridSurface".into(), surface.into())));
            assert!(brushes.contains(&("AstridPanelBg".into(), panel.into())));
            for name in ["AstridSurfaceBorder", "AstridSidebarBg", "AstridCommentBg"] {
                assert!(brushes.iter().any(|(key, _)| key == name), "{name}");
            }
        }
        let root = crate::repo_root();
        let read = |path: &str| std::fs::read_to_string(root.join(path)).expect(path);
        assert!(read("design/generated/web/astrid-tokens.css")
            .contains("--astrid-shadow-panel: -2px 4px 16px rgba(0, 0, 0, 0.18);"));
        assert!(read("design/generated/android/AstridTokens.kt")
            .contains("AstridShadow(x = -2.dp, y = 4.dp, blur = 16.dp, alpha = 0.18f)"));
        assert!(read("design/generated/apple/AstridTokens.swift")
            .contains("(Color.black.opacity(0.18), 16, -2, 4)"));
    }

    /// ADEV-1: a duplicate key is not valid XAML. Every key in a dictionary is unique.
    #[test]
    fn xaml_keys_are_unique_in_every_dictionary_adev_1() {
        let xaml = committed_xaml();
        for dictionary in ["Default", "Light", "Dark", "HighContrast"] {
            let brushes = xaml_brushes(&xaml, dictionary);
            let mut keys: Vec<&String> = brushes.iter().map(|(key, _)| key).collect();
            let all = keys.len();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), all, "duplicate key in {dictionary}");
        }
    }

    /// The stamp is a hash of the body, so a consumer can detect a hand edit on its own.
    #[test]
    fn a_generated_file_carries_a_hash_of_its_body() {
        let file = stamped("/*", " */", "body\n");
        let mut lines = file.splitn(3, '\n');
        assert!(lines.next().unwrap().contains("Do not edit."));
        assert_eq!(
            lines.next().unwrap(),
            format!("/* body-sha256: {} */", sha256("body\n"))
        );
        assert_eq!(lines.next().unwrap(), "body\n");
    }

    /// AITD-612: the repeat arrows round someone else's photo or the "U" are the plain square's
    /// own size on every platform (Jon, 2026-11-11). At 1.25 they were bigger than the squares
    /// beside them and stuck out of the column. Reopened the same day: the photo inside must be
    /// the same size as a non-repeating task's photo ("The same size as the default profile
    /// photo"), so the arrows are the photo's border and the inner scale is 1.0, not 0.625.
    #[test]
    fn the_repeat_frame_is_the_size_of_the_square_it_replaces() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let json: serde_json::Value = serde_json::from_str(&source).expect("json");
        assert_eq!(json["size"]["repeat-frame-scale"].as_f64(), Some(1.0));
        assert_eq!(json["size"]["repeat-frame-inner-scale"].as_f64(), Some(1.0));
    }

    /// The real file: valid, and already generated. This is what fails a pull request that edits
    /// the source and forgets to regenerate.
    #[test]
    fn the_committed_tokens_are_valid_and_generated() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        assert_eq!(
            tokens.themes[0].0, "light",
            "the theme the others extend comes first"
        );
        for (relative, expected) in outputs(&tokens) {
            let actual = std::fs::read_to_string(root.join(GENERATED).join(&relative))
                .unwrap_or_else(|_| panic!("{relative} is missing; run cargo xtask gen-design"));
            assert_eq!(
                lf(&actual),
                lf(&expected),
                "{relative} is stale; run cargo xtask gen-design"
            );
        }
    }

    /// ADEV-153: a pill's wash is iOS's 15%, its label is the ink, and each board state names a
    /// meaning (inbox error, waiting warning, ready success, doing info, done accent).
    #[test]
    fn the_pill_is_ios_s_capsule_with_the_board_state_meanings() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let pill = object(&tokens.raw, "pill");
        assert_eq!(pill["fill-opacity"].as_f64(), Some(0.15));
        assert_eq!(pill["stroke-opacity"].as_f64(), Some(0.4));
        assert_eq!(pill["text"].as_str(), Some("ink"));
        let states: Vec<(String, String)> = pill_states(&pill);
        for (state, meaning) in [
            ("inbox", "error"),
            ("waiting", "warning"),
            ("ready", "success"),
            ("doing", "info"),
            ("done", "accent"),
        ] {
            assert!(
                states.contains(&(state.to_string(), meaning.to_string())),
                "{state} should be {meaning}"
            );
        }
        let css = web_css(&tokens);
        assert!(css.contains("  --astrid-pill-fill-opacity: 0.15;"), "{css}");
        assert!(
            css.contains("  --astrid-pill-ready-ink: var(--astrid-success-ink);"),
            "{css}"
        );
    }

    /// ADEV-1787: a board column header's count is the size of a list's count in the sidebar, so
    /// both read one step: iOS's callout on touch, the Mac sidebar's 11 on pointer layouts.
    #[test]
    fn a_count_has_one_size_in_the_sidebar_and_the_board_header_adev_1787() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        for (density, size) in [("comfortable", 16.0), ("compact", 11.0)] {
            let count = &tokens.raw["type"][density]["count"];
            assert_eq!(count["size"].as_f64(), Some(size), "type.{density}.count");
            assert_eq!(count["weight"].as_f64(), Some(400.0));
        }
        assert!(web_css(&tokens).contains("  --astrid-type-comfortable-count-size: 16px;"));
    }

    /// ADEV-839 (task acaf1175): the values the UI convergence audit (ADEV-824) found typed out on
    /// web because the core had no token for them, at the numbers iOS draws (the Mac's for compact).
    #[test]
    fn the_convergence_audit_tokens_hold_ios_s_values_adev_839() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let raw = &tokens.raw;
        // L2: metadata at subheadline (TaskRowView.swift:247); compact already had 11.
        assert_eq!(
            raw["type"]["comfortable"]["row-meta"]["size"].as_f64(),
            Some(15.0)
        );
        assert_eq!(
            raw["type"]["comfortable"]["row-meta"]["weight"].as_f64(),
            Some(400.0)
        );
        let lengths = [
            // L3: title to metadata (TaskRowView.swift:154; MacTaskRow.swift:189).
            ("comfortable", "row-meta-gap", 6.0),
            ("compact", "row-meta-gap", 4.0),
            // L8: the chip (TaskRowView.swift:298-305; compact MacTaskRow.swift:242, a capsule).
            ("comfortable", "chip-padding-x", 10.0),
            ("comfortable", "chip-padding-y", 4.0),
            ("comfortable", "chip-radius", 12.0),
            ("comfortable", "chip-border-width", 1.0),
            ("compact", "chip-padding-x", 7.0),
            ("compact", "chip-padding-y", 2.0),
            // B4, B8, B11: the board.
            ("comfortable", "board-column-symbol", 24.0),
            ("comfortable", "board-drop-ring", 3.0),
            ("comfortable", "board-padding", 8.0),
        ];
        for (density, key, value) in lengths {
            assert_eq!(
                raw["layout"][density][key].as_f64(),
                Some(value),
                "layout.{density}.{key}"
            );
        }
        // P6: the error banner (AppErrorBanner.swift:24-28), the same at every density.
        for (key, value) in [
            ("toast-radius", 10.0),
            ("toast-padding-x", 14.0),
            ("toast-padding-y", 10.0),
            ("toast-inset", 16.0),
            ("toast-max-width", 520.0),
        ] {
            assert_eq!(raw["layout"][key].as_f64(), Some(value), "layout.{key}");
        }
        // C3: chat bubbles per theme (ChatMessageBubble.swift:25-44). Ocean's other bubble is
        // white at 50% over the ocean background.
        let bubbles = [
            ("light", "bubble-mine", Colour::Hex(0xF9, 0xFA, 0xFB)),
            ("light", "bubble-other", Colour::Hex(0xFF, 0xFF, 0xFF)),
            ("dark", "bubble-mine", Colour::Hex(0x1F, 0x29, 0x37)),
            ("dark", "bubble-other", Colour::Hex(0x11, 0x18, 0x27)),
            ("ocean", "bubble-mine", Colour::Hex(0xFF, 0xFF, 0xFF)),
            ("ocean", "bubble-other", Colour::Hex(0xC4, 0xEE, 0xFC)),
        ];
        for (theme, key, expected) in bubbles {
            let (_, resolved) = tokens
                .themes
                .iter()
                .find(|(name, _)| name == theme)
                .expect("theme");
            assert_eq!(resolved.colours.get(key), Some(&expected), "{theme}.{key}");
        }
        let css = web_css(&tokens);
        assert!(
            css.contains("  --astrid-layout-comfortable-chip-radius: 12px;"),
            "{css}"
        );
        assert!(
            css.contains("  --astrid-layout-toast-max-width: 520px;"),
            "{css}"
        );
        assert_eq!(
            high_contrast_colour("bubble-mine"),
            "SystemColorWindowColor"
        );
        assert_eq!(
            high_contrast_colour("bubble-other"),
            "SystemColorWindowColor"
        );
    }

    /// ADEV-1004: the composer's field at the compact (Mac) density, at the numbers the Mac's add
    /// bar (`MacQuickAddBar`, list style) draws today, beside DS44's comfortable ones (ADEV-943).
    #[test]
    fn the_compact_composer_tokens_hold_the_mac_s_values_adev_1004() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let raw = &tokens.raw;
        for (density, key, value) in [
            ("comfortable", "composer-field-padding-x", 13.0),
            ("comfortable", "composer-field-padding-y", 12.0),
            ("comfortable", "composer-field-radius", 8.0),
            ("comfortable", "composer-field-border-width", 1.0),
            ("comfortable", "composer-assignee-scale", 1.0),
            ("compact", "composer-field-padding-x", 12.0),
            ("compact", "composer-field-padding-y", 9.0),
            ("compact", "composer-field-radius", 8.0),
            ("compact", "composer-field-border-width", 0.5),
            ("compact", "composer-assignee-scale", 1.0),
        ] {
            assert_eq!(
                raw["layout"][density][key].as_f64(),
                Some(value),
                "layout.{density}.{key}"
            );
        }
        let css = web_css(&tokens);
        assert!(
            css.contains("  --astrid-layout-compact-composer-field-border-width: 0.5px;"),
            "{css}"
        );
    }

    /// ADEV-1356: web lays the empty state out from the tokens and the native clients can ask the
    /// `emptyArt` rule; they agree only while the rule's numbers are the tokens'.
    #[test]
    fn the_empty_art_rule_s_numbers_are_the_tokens_adev_1356() {
        use astrid_rules::empty_art;
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let raw = &tokens.raw;
        for (density, key, value) in [
            ("comfortable", "empty-art", empty_art::ART),
            ("comfortable", "empty-art-min", empty_art::ART_MIN),
            (
                "comfortable",
                "empty-bubble-min-width",
                empty_art::BUBBLE_MIN_WIDTH,
            ),
            ("compact", "empty-art", empty_art::ART_MIN),
        ] {
            assert_eq!(
                raw["layout"][density][key].as_f64(),
                Some(value),
                "layout.{density}.{key}"
            );
        }
        assert!(
            raw["space"]
                .as_array()
                .is_some_and(|steps| steps.iter().any(|s| s.as_f64() == Some(empty_art::GAP))),
            "the gap is a spacing step"
        );
    }

    /// ADEV-153: a pill naming a meaning with no ink, or a label the wash would swallow, is refused.
    #[test]
    fn a_pill_with_an_unreadable_label_or_an_unknown_meaning_is_refused() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let unknown = source.replace("\"inbox\": \"error\"", "\"inbox\": \"nope\"");
        let problems = parse(&unknown, &core_theme_names()).expect_err("an unknown meaning");
        assert!(
            problems.iter().any(|p| p.contains("pill.states.inbox")),
            "{problems:?}"
        );
        let heavy = source.replace("\"fill-opacity\": 0.15", "\"fill-opacity\": 1");
        let problems = parse(&heavy, &core_theme_names()).expect_err("an opaque wash");
        assert!(
            problems.iter().any(|p| p.contains("pill's wash")),
            "{problems:?}"
        );
    }

    /// astrid-web AWTD-1625 (register DS24): Markdown headings are type tokens, so web stops
    /// writing rem sizes. Every density names h1 to h4, a heading never grows as its level
    /// deepens, and each one is at least the density's body text, which it introduces.
    #[test]
    fn markdown_headings_are_type_tokens_in_every_density() {
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let body = |density: &str| match density {
            "comfortable" => "body",
            _ => "detail-body",
        };
        for (density, styles) in object(&tokens.raw, "type") {
            let size = |name: &str| {
                styles[name]["size"]
                    .as_f64()
                    .unwrap_or_else(|| panic!("type.{density}.{name} has no size"))
            };
            let mut previous = f64::INFINITY;
            for level in 1..=4 {
                let name = format!("markdown-h{level}");
                let this = size(&name);
                assert!(
                    this <= previous,
                    "type.{density}.{name} grows past h{}",
                    level - 1
                );
                assert!(
                    this >= size(body(&density)),
                    "type.{density}.{name} is smaller than the body it introduces"
                );
                previous = this;
            }
        }
        let css = web_css(&tokens);
        assert!(
            css.contains("  --astrid-type-comfortable-markdown-h1-size: 28px;"),
            "{css}"
        );
    }

    /// A scratch checkout of a client holding `contents` at `path`, for the ADEV-162 tests.
    fn scratch_client(label: &str, path: &str, contents: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("adev-162-{label}-{}", std::process::id()));
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
        dir
    }

    fn ios() -> &'static Client {
        CLIENTS
            .iter()
            .find(|client| client.name == "astrid-ios")
            .expect("astrid-ios vendors design output")
    }

    /// ADEV-162: every client that vendors design output is checked, not only web's.
    #[test]
    fn every_client_that_vendors_design_output_is_checked_adev_162() {
        let names: Vec<&str> = CLIENTS.iter().map(|client| client.name).collect();
        for expected in [
            "astrid-web",
            "astrid-windows",
            "astrid-ios",
            "astrid-android",
        ] {
            assert!(names.contains(&expected), "{expected} is not checked");
        }
    }

    /// ADEV-198: astrid-vscode ships the generated workbench themes and the web tokens (Astrid Code
    /// defaults to them), so its copies are checked against the revision it records.
    #[test]
    fn astrid_vscode_vendored_design_is_checked_adev_198() {
        let client = CLIENTS
            .iter()
            .find(|client| client.name == "astrid-vscode")
            .expect("astrid-vscode is not checked");
        assert_eq!(client.revision_file, Some("design/REVISION"));
        let mut expected: Vec<(String, String)> = ["light", "dark", "ocean"]
            .iter()
            .map(|name| {
                let file = format!("astrid-{name}-color-theme.json");
                (format!("vscode/{file}"), format!("design/{file}"))
            })
            .collect();
        expected.push((
            "web/astrid-tokens.css".to_string(),
            "design/astrid-tokens.css".to_string(),
        ));
        let files: Vec<(String, String)> = client
            .files
            .iter()
            .map(|(generated, vendored)| (generated.to_string(), vendored.to_string()))
            .collect();
        assert_eq!(files, expected);
        // Every file it names is one this repository generates.
        let root = crate::repo_root();
        let source = std::fs::read_to_string(root.join(SOURCE)).expect("design/tokens.json");
        let tokens = parse(&source, &core_theme_names()).expect("design/tokens.json is valid");
        let generated: Vec<String> = outputs(&tokens).into_iter().map(|(path, _)| path).collect();
        for (file, _) in &files {
            assert!(generated.contains(file), "{file} is not generated");
        }
    }

    /// ADEV-162: a client with no recorded revision (astrid-ios) was unchecked entirely. A copy
    /// that is exactly a generated file at a commit here passes; a hand-edited one fails.
    #[test]
    fn a_copy_with_no_revision_is_compared_by_content_adev_162() {
        let root = crate::repo_root();
        let (generated, vendored) = ios().files[0];
        // Main's copy, not HEAD's: a branch that changes a token is not on main yet, and failed
        // here until it merged (ADEV-1787). The order is `compare_anywhere_on_main`'s.
        let committed = ["origin/main", "main", "HEAD"]
            .iter()
            .find_map(|branch| {
                git_output(
                    &root,
                    &["show", &format!("{branch}:{GENERATED}/{generated}")],
                )
            })
            .expect("the generated Swift file is committed");

        let clean = scratch_client("clean", vendored, &committed);
        match compare_anywhere_on_main(&root, ios(), &clean) {
            Vendored::Compared { differences, .. } => {
                assert!(differences.is_empty(), "{differences:?}")
            }
            Vendored::Unavailable(why) => panic!("{why}"),
        }

        let edited = scratch_client("edited", vendored, &format!("{committed}// by hand\n"));
        match compare_anywhere_on_main(&root, ios(), &edited) {
            Vendored::Compared { differences, .. } => {
                assert_eq!(differences.len(), 1, "{differences:?}");
                assert!(differences[0].contains("at no commit on main"));
            }
            Vendored::Unavailable(why) => panic!("{why}"),
        }
    }

    /// ADEV-162: a vendored copy may say what it came from, in its own header, since this
    /// repository's generated files cannot name the commit that contains them.
    #[test]
    fn a_copy_can_name_its_revision_in_its_header_adev_162() {
        let copy = scratch_client(
            "revision",
            ios().files[0].1,
            "// GENERATED by `cargo xtask gen-design`\n// astrid-core-revision: 2acba9417dc30ac5531418931f54526d09dfdd5e\n",
        );
        assert_eq!(
            revision_of(ios(), &copy).as_deref(),
            Some("2acba9417dc30ac5531418931f54526d09dfdd5e")
        );
    }
}
