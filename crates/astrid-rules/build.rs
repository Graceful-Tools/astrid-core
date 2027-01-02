//! Minify `src/parse/smart_keywords.json` before the quick-add parser embeds it.
//!
//! The file holds twelve languages of "tomorrow" and is pretty-printed so a person can edit it and
//! read the diff. The whitespace is more than half of it, and `astrid-rules-wasm` is downloaded by
//! a browser, so only the minified tables (about 9 KB) go into a binary (task 4d05306d).
//!
//! Until ADEV-1800 the tables were read out of `contracts/fixtures/smart.json`, which astrid-web
//! generated. That fixture is generated here now, from this file, so the parser cannot read its
//! words from it.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"),
    );
    let keywords = manifest.join("src/parse/smart_keywords.json");

    println!("cargo:rerun-if-changed={}", keywords.display());
    println!("cargo:rerun-if-changed=build.rs");

    let source = std::fs::read_to_string(&keywords)
        .unwrap_or_else(|error| panic!("reading {}: {error}", keywords.display()));
    let tables: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&source)
        .unwrap_or_else(|error| panic!("{} is not a JSON object: {error}", keywords.display()));
    let minified = serde_json::to_string(&tables).expect("a JSON object re-serialises");

    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"))
        .join("smart_keywords.json");
    std::fs::write(&out, minified)
        .unwrap_or_else(|error| panic!("writing {}: {error}", out.display()));
}
