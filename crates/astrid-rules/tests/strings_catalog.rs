//! The string catalog covers this core, and this core's source holds no key it does not know about
//! (task 1bdf84d7).
//!
//! Two questions, and they fail for opposite reasons:
//!
//! 1. **Does `strings/` say every key [`astrid_rules::copy::keys`] names, in every language?** That
//!    is the acceptance line, and `cargo xtask check-strings` asks it too — here as well because
//!    `cargo test --workspace` is the inner loop and a catalog that has fallen behind should fail
//!    in the loop rather than at the gate.
//! 2. **Does `copy::keys()` name every key-shaped literal in this crate's source?** This is the
//!    backstop for the failure nothing else can see: a NEW module that returns a `title_key` and is
//!    never added to `copy.rs`. Its keys would be absent from the catalog, every check above would
//!    pass, and the key itself would reach the screen.
//!
//! An integration test and not a unit one, on purpose. It reads files from the repository, and
//! `astrid-rules` builds for `wasm32-unknown-unknown` where there is no filesystem — compiling the
//! catalog into the library with `include_str!` would put twelve locales into a wasm binary that
//! another task is actively trying to shrink.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The repository root, from this crate's manifest directory.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("astrid-rules lives at <root>/crates/astrid-rules")
        .to_path_buf()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()))
}

/// Every language `strings/locales.json` names.
fn locales() -> Vec<String> {
    let text = read(&root().join("strings/locales.json"));
    let value: serde_json::Value =
        serde_json::from_str(&text).expect("strings/locales.json is JSON");
    value["locales"]
        .as_array()
        .expect("`locales` is an array")
        .iter()
        .map(|row| {
            row["tag"]
                .as_str()
                .expect("every locale has a tag")
                .to_string()
        })
        .collect()
}

/// **The acceptance line.** Every key this core emits has words in every one of the twelve, and the
/// catalog holds nothing the core has stopped emitting.
#[test]
fn every_key_the_core_emits_is_in_the_catalog_in_every_language_1bdf84d7() {
    let keys = astrid_rules::copy::keys();
    let locales = locales();
    assert_eq!(locales.len(), 12, "the product ships twelve languages");

    let catalog_text = read(&root().join("strings/catalog.json"));
    let catalog: serde_json::Value =
        serde_json::from_str(&catalog_text).expect("strings/catalog.json is JSON");
    let declared: BTreeSet<String> = catalog["keys"]
        .as_object()
        .expect("`keys` is an object")
        .keys()
        .cloned()
        .collect();
    let emitted: BTreeSet<String> = keys.iter().cloned().collect();

    let missing: Vec<&String> = emitted.difference(&declared).collect();
    assert!(
        missing.is_empty(),
        "these keys are emitted by this core and are not in strings/catalog.json — a client asking \
         for one draws the key itself on screen: {missing:?}"
    );
    // The other way is not cosmetic either: a key nobody emits is twelve translations nothing will
    // ever read, and it would sit in the catalog for ever because nothing would ever ask for it.
    let orphaned: Vec<&String> = declared.difference(&emitted).collect();
    assert!(
        orphaned.is_empty(),
        "strings/catalog.json carries keys this core no longer emits: {orphaned:?}"
    );

    for locale in &locales {
        let words_text = read(&root().join(format!("strings/{locale}.json")));
        let words: serde_json::Value =
            serde_json::from_str(&words_text).unwrap_or_else(|err| panic!("{locale}.json: {err}"));
        let words = words
            .as_object()
            .unwrap_or_else(|| panic!("strings/{locale}.json is an object"));
        let absent: Vec<&String> = keys
            .iter()
            .filter(|key| !words.contains_key(*key))
            .collect();
        assert!(
            absent.is_empty(),
            "strings/{locale}.json has no words for {absent:?}"
        );
    }
}

/// ADEV-1289: the words for "I run it" in Messages are shared words, so iPhone, iPad, Mac and web
/// read the same ones. They came from web before any other client had them, so `sources.json` names
/// the web key each one feeds, which is what web's sync writes back into.
#[test]
fn the_messages_own_computer_words_are_shared_in_every_language_adev1289() {
    let shared = root().join("strings/shared");
    let json = |name: &str| -> serde_json::Value {
        serde_json::from_str(&read(&shared.join(name)))
            .unwrap_or_else(|err| panic!("strings/shared/{name}: {err}"))
    };
    let keys = [
        ("chat.agent_working", "chat.agentWorking"),
        ("chat.computer.choice", "chat.computer.choice"),
        ("chat.computer.connected", "chat.computer.connected"),
        ("chat.computer.model_note", "chat.computer.modelNote"),
        ("chat.computer.not_seen", "chat.computer.notSeen"),
        ("chat.computer.offline", "chat.computer.offline"),
        ("chat.computer.server_note", "chat.computer.serverNote"),
        ("chat.computer.step_run", "chat.computer.stepRun"),
        ("chat.computer.step_test", "chat.computer.stepTest"),
        ("chat.computer.waiting", "chat.computer.waiting"),
    ];

    let sources = json("sources.json");
    for (key, web) in keys {
        let named = sources["keys"][key]["web"].as_array();
        assert!(
            named.is_some_and(|named| named.iter().any(|one| one == web)),
            "strings/shared/sources.json does not map {key} to web's {web}"
        );
    }

    let english = json("en.json");
    for locale in locales() {
        let words = json(&format!("{locale}.json"));
        for (key, _) in keys {
            let word = words[key].as_str().unwrap_or_default();
            assert!(!word.is_empty(), "{locale} has no words for {key}");
            assert!(
                locale == "en" || word != english[key],
                "{locale} still says {key} in English"
            );
        }
    }
}

/// ADEV-1310: the command in the "I run it" setup asks for credentials (ADEV-1285), so the step
/// that says to run it has to say to create them first. The old words left that out.
#[test]
fn the_run_this_command_step_says_to_create_credentials_adev1310() {
    let words = |tag: &str| -> serde_json::Value {
        let path = root().join(format!("strings/shared/{tag}.json"));
        serde_json::from_str(&read(&path)).unwrap_or_else(|err| panic!("{tag}: {err}"))
    };
    let step = |tag: &str| words(tag)["chat.computer.step_run"].clone();
    assert_eq!(
        step("en"),
        "Create credentials, then run this command on that computer and paste them when it asks."
    );
    // One translation, so a refresh that moved only the English is caught too.
    assert_eq!(
        step("de"),
        "Erstelle Zugangsdaten, führe dann auf diesem Computer den Befehl aus und füge sie ein, wenn er danach fragt."
    );
}

/// ADEV-1371: the note under that command says how to change the model. `--model sonnet` is typed
/// as written, so a translation that touches it hands people a command that fails.
#[test]
fn the_model_note_keeps_the_option_as_typed_in_every_language_adev1371() {
    let note = |tag: &str| -> String {
        let path = root().join(format!("strings/shared/{tag}.json"));
        let words: serde_json::Value =
            serde_json::from_str(&read(&path)).unwrap_or_else(|err| panic!("{tag}: {err}"));
        words["chat.computer.model_note"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    assert_eq!(
        note("en"),
        "Uses Claude Opus. To use another model, add --model sonnet to the end of the command."
    );
    for locale in locales() {
        let words = note(&locale);
        for literal in ["Claude Opus", "--model sonnet"] {
            assert!(
                words.contains(literal),
                "{locale} does not say {literal}: {words:?}"
            );
        }
    }
}

/// ADEV-1392: the setup steps name the agent the person chose, so the name is an argument and no
/// agent is written into the words.
#[test]
fn the_messages_setup_words_take_the_chosen_agents_name_adev1392() {
    let json = |name: &str| -> serde_json::Value {
        serde_json::from_str(&read(&root().join("strings/shared").join(name)))
            .unwrap_or_else(|err| panic!("strings/shared/{name}: {err}"))
    };
    let keys = [
        ("chat.computer.agent_note", "chat.computer.agentNote", true),
        (
            "chat.computer.install_agent",
            "chat.computer.installAgent",
            true,
        ),
        (
            "chat.computer.which_agent",
            "chat.computer.whichAgent",
            false,
        ),
    ];

    let (catalog, sources, english) = (json("catalog.json"), json("sources.json"), json("en.json"));
    for (key, web, named) in keys {
        assert_eq!(
            sources["keys"][key]["web"],
            serde_json::json!([web]),
            "{key}"
        );
        let args = &catalog["keys"][key]["args"];
        if named {
            assert_eq!(*args, serde_json::json!(["agent"]), "{key}");
        } else {
            assert!(args.is_null(), "{key} takes no argument");
        }
    }

    for locale in locales() {
        let words = json(&format!("{locale}.json"));
        for (key, _, named) in keys {
            let word = words[key].as_str().unwrap_or_default();
            assert!(!word.is_empty(), "{locale} has no words for {key}");
            assert!(
                locale == "en" || word != english[key],
                "{locale} still says {key} in English"
            );
            assert_eq!(word.contains("{agent}"), named, "{locale} {key}: {word:?}");
            for agent in ["Claude", "Copilot", "Codex", "Muse"] {
                assert!(
                    !word.contains(agent),
                    "{locale} {key} fixes {agent}: {word:?}"
                );
            }
        }
    }
}

/// ADEV-1400: `install_agent` and `agent_note` replaced two keys that named Claude whichever agent
/// was chosen. No client draws the old ones, so they stay gone.
#[test]
fn the_messages_setup_words_that_named_claude_are_gone_adev1400() {
    let json = |name: &str| -> serde_json::Value {
        serde_json::from_str(&read(&root().join("strings/shared").join(name)))
            .unwrap_or_else(|err| panic!("strings/shared/{name}: {err}"))
    };
    let (catalog, sources) = (json("catalog.json"), json("sources.json"));
    for key in ["chat.computer.own_note", "chat.computer.step_install"] {
        assert!(catalog["keys"][key].is_null(), "catalog.json has {key}");
        assert!(sources["keys"][key].is_null(), "sources.json has {key}");
        for locale in locales() {
            let words = json(&format!("{locale}.json"));
            assert!(words[key].is_null(), "{locale} still has {key}");
        }
    }
}

/// ADEV-1435: with GitHub Copilot the helper reads the sign-in of GitHub's command line, not
/// Copilot's own, so its first step is not `install_agent`. `gh auth login` is typed as written.
#[test]
fn the_copilot_step_signs_in_with_githubs_command_line_adev1435() {
    let json = |name: &str| -> serde_json::Value {
        serde_json::from_str(&read(&root().join("strings/shared").join(name)))
            .unwrap_or_else(|err| panic!("strings/shared/{name}: {err}"))
    };
    let key = "chat.computer.install_copilot";
    assert_eq!(
        json("sources.json")["keys"][key]["web"],
        serde_json::json!(["chat.computer.installCopilot"])
    );
    let english = json("en.json");
    assert_eq!(
        english[key],
        "On your computer, install GitHub's command line (gh). Then run gh auth login and sign in with the account that has Copilot."
    );
    for locale in locales() {
        let words = json(&format!("{locale}.json"));
        let word = words[key].as_str().unwrap_or_default();
        for literal in ["GitHub", "(gh)", "gh auth login", "Copilot"] {
            assert!(
                word.contains(literal),
                "{locale} does not say {literal}: {word:?}"
            );
        }
        assert!(
            locale == "en" || word != english[key],
            "{locale} still says {key} in English"
        );
    }
}

/// ADEV-1762: picking another agent changes only the command, so a line says which agent the
/// computer still answers with. The name is an argument, as in the setup steps.
#[test]
fn the_still_answers_line_names_the_computers_agent_adev1762() {
    let json = |name: &str| -> serde_json::Value {
        serde_json::from_str(&read(&root().join("strings/shared").join(name)))
            .unwrap_or_else(|err| panic!("strings/shared/{name}: {err}"))
    };
    let key = "chat.computer.still_answers";
    assert_eq!(
        json("sources.json")["keys"][key]["web"],
        serde_json::json!(["chat.computer.stillAnswers"])
    );
    assert_eq!(
        json("catalog.json")["keys"][key]["args"],
        serde_json::json!(["agent"])
    );
    let english = json("en.json");
    assert_eq!(
        english[key],
        "Your computer still answers with {agent}. To change that, run the command below on it."
    );
    for locale in locales() {
        let words = json(&format!("{locale}.json"));
        let word = words[key].as_str().unwrap_or_default();
        assert!(word.contains("{agent}"), "{locale}: {word:?}");
        assert!(
            locale == "en" || word != english[key],
            "{locale} still says {key} in English"
        );
        for agent in ["Claude", "Copilot", "Codex"] {
            assert!(!word.contains(agent), "{locale} fixes {agent}: {word:?}");
        }
    }
}

/// ADEV-1388: a server whose organization runs the assistant for everyone. The words name the
/// assistant, which a branded server renames, and nobody's computer or model provider.
#[test]
fn the_messages_service_words_name_only_the_assistant_adev1388() {
    let json = |name: &str| -> serde_json::Value {
        serde_json::from_str(&read(&root().join("strings/shared").join(name)))
            .unwrap_or_else(|err| panic!("strings/shared/{name}: {err}"))
    };
    let (catalog, sources, english) = (json("catalog.json"), json("sources.json"), json("en.json"));
    for word in ["note", "offline", "waiting"] {
        let key = format!("chat.messages_service.{word}");
        assert_eq!(
            sources["keys"][&key]["web"],
            serde_json::json!([format!("chat.messagesService.{word}")]),
            "{key}"
        );
        assert_eq!(
            catalog["keys"][&key]["args"],
            serde_json::json!(["agent"]),
            "{key}"
        );
        for locale in locales() {
            let words = json(&format!("{locale}.json"));
            let text = words[&key].as_str().unwrap_or_default();
            assert!(text.contains("{agent}"), "{locale} {key}: {text:?}");
            assert!(
                locale == "en" || text != english[&key],
                "{locale} still says {key} in English"
            );
            for fixed in ["Astrid", "Claude", "computer", "Computer"] {
                assert!(
                    !text.contains(fixed),
                    "{locale} {key} says {fixed}: {text:?}"
                );
            }
        }
    }
}

/// ADEV-1382: "I run it" offers an agent of your own beside the shared one, and you can add yours
/// to a list. Every app says it in the same words, and in the reader's language.
#[test]
fn the_own_agent_words_are_shared_in_every_language_adev1382() {
    let json = |name: &str| -> serde_json::Value {
        serde_json::from_str(&read(&root().join("strings/shared").join(name)))
            .unwrap_or_else(|err| panic!("strings/shared/{name}: {err}"))
    };
    let (catalog, english) = (json("catalog.json"), json("en.json"));
    for word in [
        "setup.add_to_list",
        "setup.mine",
        "setup.mine_hint",
        "setup.shared",
        "setup.shared_hint",
        "your_agents",
    ] {
        let key = format!("agents.personal.{word}");
        assert!(catalog["keys"][&key].is_object(), "{key}");
        for locale in locales() {
            let words = json(&format!("{locale}.json"));
            let text = words[&key].as_str().unwrap_or_default();
            assert!(!text.is_empty(), "{locale} has no {key}");
            assert!(
                locale == "en" || text != english[&key],
                "{locale} still says {key} in English"
            );
        }
    }
}

/// ADEV-1331: a first load that failed says so (ADEV-1326, ADEV-1328), in Apple's words where web's
/// translation differs.
#[test]
fn the_failed_load_message_is_shared_in_apples_words_adev1331() {
    let message = |tag: &str| -> serde_json::Value {
        let path = root().join(format!("strings/shared/{tag}.json"));
        let words: serde_json::Value =
            serde_json::from_str(&read(&path)).unwrap_or_else(|err| panic!("{tag}: {err}"));
        words["empty.load_failed"].clone()
    };
    assert_eq!(
        message("en"),
        "I couldn't load your tasks. Check your connection and try again."
    );
    // Web wrote "riuscito".
    assert_eq!(
        message("it"),
        "Non sono riuscita a caricare le tue attività. Controlla la connessione e riprova."
    );
}

/// Keys this crate's source holds that are deliberately NOT words.
///
/// A dotted lower-case string is not automatically something to translate. Each of these is the
/// name a **preference is stored under** — a wire value, synced between clients, and translating
/// one would change what the setting is called in the database. Written down with that reason
/// rather than re-decided each time somebody reads the scan below.
const NOT_COPY: &[&str] = &[
    // `astrid_rules::theme::KEY`, `keyboard::chord::KEY`, `title_display::KEY` — stored settings.
    "theme.mode",
    "shell.hotkey",
    "rows.titleDisplay",
    // `decisions::RATING_KEY_PREFIX` — the namespace the five rating words hang under, not a key
    // of its own. `copy::keys()` names `tasks.tradeoffRatings.veryGood` and its four siblings.
    "tasks.tradeoffRatings",
    // `agent_connections::CATALOG_TEMPLATE`'s `include_str!` path: a file name (ADEV-441).
    "agent_connections_catalog.json",
    // Fixture data in tests: file names, a host, and two version strings.
    "shot.png",
    "shot.PNG",
    "plan.pdf",
    "notes.pdf",
    "b.pdf",
    "www.example.com",
    // `agent_connections` tests: the brand's agent address domain, passed in as an argument.
    "astrid.cc",
    "v1.0",
    "v2.1",
];

/// **The backstop.** Nothing in this crate's source looks like a copy key that `copy::keys()` has
/// never heard of.
///
/// A source scan is a blunt instrument and that is the point: it sees a module nobody remembered to
/// add to `copy.rs`, which is the one failure every structured check here is blind to by
/// construction. A false positive costs one line in [`NOT_COPY`] with a reason; a false negative
/// costs a key drawn on screen in a shipped build.
#[test]
fn no_key_shaped_literal_escapes_the_catalog_1bdf84d7() {
    let known: BTreeSet<String> = astrid_rules::copy::keys().into_iter().collect();
    let mut unknown: BTreeSet<String> = BTreeSet::new();

    let mut stack = vec![root().join("crates/astrid-rules/src")];
    while let Some(directory) = stack.pop() {
        for entry in std::fs::read_dir(&directory)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", directory.display()))
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            for literal in key_shaped_literals(&read(&path)) {
                if !known.contains(&literal) && !NOT_COPY.contains(&literal.as_str()) {
                    unknown.insert(literal);
                }
            }
        }
    }

    assert!(
        unknown.is_empty(),
        "these look like string-catalog keys but copy::keys() does not name them. Either add the \
         module that emits them to crates/astrid-rules/src/copy.rs, or — if they are not words — \
         add them to NOT_COPY in this file with the reason: {unknown:?}"
    );
}

/// Every double-quoted literal in `source` shaped like a copy key: dotted, lower-case-leading, and
/// made only of what a resource name on any of the four platforms can carry.
///
/// Deliberately ignorant of context. It cannot tell a `title_key` from a `match` arm, and it does
/// not need to: anything of this shape is either a key the catalog should hold or a thing somebody
/// has to name in [`NOT_COPY`].
fn key_shaped_literals(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(open) = rest.find('"') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('"') else { break };
        let literal = &rest[..close];
        rest = &rest[close + 1..];
        if is_key_shaped(literal) {
            found.push(literal.to_string());
        }
    }
    found
}

fn is_key_shaped(literal: &str) -> bool {
    let mut segments = literal.split('.');
    let Some(first) = segments.next() else {
        return false;
    };
    if !first.starts_with(|c: char| c.is_ascii_lowercase()) {
        return false;
    }
    let mut dotted = false;
    let mut all = vec![first];
    for segment in segments {
        dotted = true;
        all.push(segment);
    }
    dotted
        && all.iter().all(|segment| {
            !segment.is_empty()
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

#[test]
fn the_scan_knows_a_key_from_a_sentence_1bdf84d7() {
    assert!(is_key_shaped("filter.due.today"));
    assert!(is_key_shaped("smart.time.17_00"));
    assert!(is_key_shaped("tasks.tradeoffRatings.veryGood"));
    // Not keys: no dot, a leading capital, an empty segment, a space, punctuation.
    assert!(!is_key_shaped("sort"));
    assert!(!is_key_shaped("My Tasks"));
    assert!(!is_key_shaped("Repeating.daily"));
    assert!(!is_key_shaped("filter..due"));
    assert!(!is_key_shaped("is this a sentence."));
    assert!(!is_key_shaped("a.b-c"));

    assert_eq!(
        key_shaped_literals(r#"let x = "picker.today"; let y = "Not a key";"#),
        vec!["picker.today".to_string()]
    );
}
