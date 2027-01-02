# astrid-core

The shared core of the [Astrid](https://astrid.cc) clients, in Rust: models, the API client, the
offline SQLite cache, the Outbox write journal, sync, and every rule that must read identically on
web, Apple and Windows — repeating-task rollover, permissions, the keyboard scheme, search and
smart-task parsing, the editing session, board columns and the Waiting lane, connections.

Who uses it, and how:

| Repository | Uses | Through |
|---|---|---|
| [astrid-web](https://github.com/Graceful-Tools/astrid-web) | `astrid-rules` only (the pure rules), on its Node server | WebAssembly committed to `packages/astrid-rules`, pinned in its `REVISION` file |
| [astrid-ios](https://github.com/Graceful-Tools/astrid-ios) (iOS, iPadOS, Mac) | the whole core | UniFFI, through this repository's `crates/astrid-uniffi`, pinned by revision; see its `docs/CORE_MIGRATION.md` |
| [astrid-windows](https://github.com/Graceful-Tools/astrid-windows) (the first consumer) | the whole core | a C ABI (`crates/astrid-ffi`), pinned by revision |
| [astrid-android](https://github.com/Graceful-Tools/astrid-android) | the whole core | UniFFI (`core/`, moving onto `crates/astrid-uniffi`), pinned by revision |

**The shared rules are defined here.** A shared rule changes in astrid-core first, then each client
re-pins (rule 6). astrid-web still generates some of the fixtures this crate is tested against,
until their generators move here; that is where a file is made, not who owns the rule.

## How it fits

```
astrid-windows   app/Astrid.App (WinUI, C#)  ──  crates/astrid-ffi (C ABI)  ──────┐
astrid-ios       Astrid App / Astrid Mac (Swift)  ──  crates/astrid-uniffi (UniFFI) ┤
astrid-android   app/ (Kotlin, Compose)  ──  crates/astrid-uniffi (UniFFI)  ────────┤──  astrid-core
                                                                                   │
                                                        HTTPS /api/v1/*  ◄─────────┘
                                                        astrid-web (astrid.cc)
                                                          └─ runs astrid-rules as wasm (packages/astrid-rules)
                                                          └─ generates the wire fixtures, and for now some rule fixtures ──▶ here
```

The core has no platform dependency. A shell hands it two things through traits — a secure
store for the session and a clock — and a cache directory, and drives it through
one door: JSON commands to `astrid_core::app::App::run_json`, answered with JSON. The shell renders
and dispatches; **it decides nothing**. That split was built once for Windows (which cannot
compile Swift) and is what lets the Apple apps retire their second copy of every rule and let Android start without one.

## The rules

**These numbers are cited from doc comments throughout `crates/`, so they are stable: add at the
end, never renumber.** Until 2026-11-02 those comments cited `docs/ASTRID.md` §0 — astrid-windows's
numbering, from before the core was its own repository — and had already drifted apart from each
other: two sites called the `/api/v1`-only rule rule 5 and a third called it rule 6.

1. **Backend writes go through a service** — never the API client from a shell or a worker.
2. **Complete a task ONLY via `TaskService::complete`** (or `complete_as`) — `update_task(completed: true)`
   skips repeat rollover.
3. **Next-occurrence math lives ONLY in `astrid_core::repeating`** — a change starts here,
   with its fixture (rule 6); the clients take it by bumping their pinned revision.
4. **API paths are `/api/v1/...` only.** The request guard refuses anything else.
5. **Preserve offline behaviour.** Task, list, comment, chat, attachment and account-settings
   writes journal through the Outbox. A write that is online-only on purpose says so in its
   service's doc comment.
6. **A shared rule changes here first, then each client re-pins; on disagreement, follow iOS**
   (Jon, 2027-01-02, astrid-web ADEV-1792). No client's code defines a shared rule, web's
   TypeScript included. The fixtures in `contracts/fixtures/` are generated
   (`cargo xtask gen-core-contracts`), never hand-edited. Where a rule's fixture is still
   generated in astrid-web, its generator moves here as part of the change
   ([contracts/README.md](./contracts/README.md)). Where this crate and the iOS app disagree, this
   crate takes iOS's behaviour and the other clients adopt it as they re-pin (Jon, 2026-10-03; see
   [docs/CONTRACTS.md](./docs/CONTRACTS.md)): that decides what the behaviour is, not where it is
   written. Two things are not shared rules: the wire, which web's server defines, and pure layout
   or platform-only drawing, which stays in the client.
7. **Port from Swift test-first.** The Swift tests are the specification: write the Rust tests
   red, port green, refactor. Do not improve behaviour while porting — a divergence found on the
   way goes in [docs/CONTRACTS.md](./docs/CONTRACTS.md), not into the code.
8. **The shell decides nothing.** It renders what an answer names and dispatches commands back;
   every question with an answer — may this person do that, is this control a checkbox or a face,
   what does a new task inherit — is asked of the core. A `role == "admin"` in XAML or in Swift is
   the shape of bug this rule exists to make impossible. This is the "How it fits" split above,
   stated as a rule because doc comments need a number to cite.

## Design tokens

How Astrid looks has one source too: [`design/tokens.json`](./design/README.md), generated into
each client's own format by `cargo xtask gen-design`. The shared art — the checkbox and the agent
marks — lives beside it in [`design/assets`](./design/README.md#shared-art), with a manifest of
hashes and owners, and is generated the same way. Nothing from either is linked into the core.

## Quick start

```bash
cargo test --workspace          # the inner loop
cargo clippy --all-targets --all-features -- -D warnings
cargo xtask check-contracts     # our fixtures still say what ../astrid-web's do
cargo xtask check-core-contracts  # the fixtures generated here are what the rules answer
cargo xtask check-design        # design/generated is what design/tokens.json and design/assets produce
cargo xtask check-schema        # generated/schema is what the wire types produce (gen-schema writes it)
cargo xtask check-deny          # supply-chain/deny.<repo>.toml is what deny.toml renders (gen-deny writes it)
cargo build -p astrid-rules --target wasm32-unknown-unknown   # the pure rules stay I/O-free
cargo deny check                # advisories, licences, wildcards, where the crates came from
cargo xtask gen-core-contracts  # regenerate this crate's rule fixtures after changing a rule
# the wire fixtures, and the rule fixtures not moved here yet, come from astrid-web (contracts/README.md)
```

The toolchain is pinned in `rust-toolchain.toml`. The core builds and tests on Windows, macOS and
Linux; CI runs all three.

`cargo deny` is the dependency gate — the Rust half of astrid-web's `npm audit`. The rules are in
[`deny.toml`](./deny.toml); CI runs it on every push and PR and again every Monday, because an
advisory is published between commits. Install it with `cargo install cargo-deny --locked`;
`.github/dependabot.yml` proposes the bumps.

astrid-windows, astrid-ios and astrid-android each gate their own lockfile with their own
`deny.toml` — the four resolve much the same versions, so an advisory on the sign-in path is one
advisory in four places. **Those three files are GENERATED from this repository's** by
`cargo xtask gen-deny`, into `supply-chain/deny.<repo>.toml`, with `[sources] allow-git` the only
variance (task `32d7c04d`). That is not a shared config read across repositories: a consumer's copy
changes when it bumps its pin, like every other shared decision, so a licence allowed here does not
silently change anyone else's gate. `cargo xtask check-deny` and an xtask test assert the copies are
current; each consumer asserts its own against `astrid_core::supply_chain` at the revision it pins.

## Consuming it

A client pins a revision and bumps it deliberately, the same discipline as the fixtures:

```toml
[dependencies]
astrid-core = { git = "https://github.com/Graceful-Tools/astrid-core.git", rev = "<sha>" }
```

A shell's bindings are checked against `astrid_core::app::command_kinds()` in the shell's own gate:
every command the shell sends must be one the core has a variant for, or it is a button that does
nothing.

## The web binding's size is a budget

The browser has to **load** `astrid-rules-wasm`, so its compressed size is a product requirement.
CI's `wasm` job holds it to **273,000 brotli bytes** (`scripts/wasm-size.mjs`, reading the number from `scripts/wasm-budget.json`), measured on the
pre-`wasm-bindgen` `wasm`-profile artifact, which is what that job already builds. **The budget
ratchets down after each saving.** Raising it is allowed; doing either without saying what it
bought is not.

Measured on that artifact (task `4d05306d`):

| | raw | gzip | brotli | |
|---|---:|---:|---:|---|
| **Nesting and board state** | 1,441,221 | 367,083 | **272,281** | ADEV-1829: `nesting` (the `]` and `[` keys) and `boardStatus` (a list row's board state) back in the browser build, because web deletes its own copies and asks the core (astrid-web ADEV-1801). `main` measured 268,931 on the same machine, so the two cost 3,350. Budget unchanged at **273,000**: 719 spare, so the next rule to join needs a saving or a raise. The ratchet still applies |
| **Only what web asks** | 1,420,619 | 360,310 | **268,155** | ADEV-1794: −66,254 brotli (`main` measured 334,409 on the same machine). Two savings. `projectView` built its stand-in list with `serde_json::from_value`, which compiled a second complete `TaskList` decoder (−12,851). And 35 rules that nothing in web's client-side code asks moved to `rules-shell` (−53,403); native clients and the Node package still answer them. Budget **335,000 → 273,000**: about 4,800 spare, the same headroom as the rows below. Why it is not split in two: [`docs/BROWSER_DOOR.md` §7](docs/BROWSER_DOOR.md). The ratchet still applies |
| **Filtered line** | 1,922,757 | 460,245 | **330,226** | ADEV-1706: the `filteredLine` rule in the browser build, so web asks the core which filters a header names and what Clear does, instead of deciding it for each surface. CI measured 330,226 on the branch merged with main, 226 over the 330,000 budget; `main` was already close to it, and its own number was not measured, so this rule's share is not known. Budget **330,000 → 335,000**: about 4,800 spare, the same headroom as the rows below. The ratchet still applies |
| **Project people** | 1,857,913 | not measured | **to confirm on CI** | ADEV-1579: `listRoster`, `projectPeople`, `projectPeopleChange`, `projectAccessChange` and `projectDeparture` in the browser build, so web's Membership tab asks the core who is on a list, why, and what the reader may do, instead of deciding who has access a second time. `main` measured 1,767,773 raw on the same machine, so this costs 90,140 raw, mostly reading and writing the rules' JSON. Taking the flattened list out of the request saved only 3,495 raw, so it stayed. Budget **310,000 → 330,000**. The ratchet still applies |
| **Board state filter** | 1,745,006 | 424,639 | **305,755** | ADEV-1448: Board state in Sort & Filters for a list and a project, and the `projectViewFilterOptions` rule in the browser build, so web and every app draw one list of filters from the core instead of adding a filter to each sheet by hand. `main` measured 303,598 on the same machine, 402 under the budget, so this costs 2,157. Budget **304,000 → 310,000**: about 4,200 spare, the same headroom as the row below. The ratchet still applies |
| **Personal agents** | 1,703,790 | 414,850 | **299,420** | ADEV-1376: the five personal agent rules (`personalAgentName`, `personalAgentPicker`, `personalAgentWorkFrom`, `mayGiveWork`, `mayAddAgent`) in the browser build, so web asks the core what an agent is called and who may give it work instead of writing its own check. `main` measured 292,218 on the same machine, so this costs 7,202, mostly reading the rules' JSON. Budget **295,000 → 304,000**: about 4,600 spare, the same headroom as the row below. The ratchet still applies |
| **Picker rows** | 1,630,178 | 401,102 | **290,308** | ADEV-1189: the `repeatOptions` and `listToggles` rules (repeat and list picker rows) in the browser build, so web stops hardcoding what the pickers offer (`dueDateOptions` stays server-side: it needs the zone table). Measured by CI on the branch, 308 over the 290,000 budget. Budget **290,000 → 295,000**: about 4,700 spare, the same headroom as the row below. The ratchet still applies |
| **View options** | 1,587,472 | 394,915 | **285,810** | ADEV-1043 (core#281): the `viewOptions` rule (Done-since periods, week start, period starts) in the browser build, so web and iOS stop hardcoding which options a picker offers. Measured locally on the branch merged with main (sidebar sections and mention candidates), 810 over the 285,000 budget. Budget **285,000 → 290,000**: about 4,200 spare, the same headroom as the row below. The ratchet still applies |
| **Sidebar sections** | 1,562,547 | 387,201 | **280,761** | ADEV-1042 (core#282): `sidebar` also answers the section order, the two public sections (cap 2, total, seeAll) and drops foreign public lists from Lists, so web, iOS and Mac stop deciding them. CI measured 280,761 on the branch, 761 over the 280,000 budget. Budget **280,000 → 285,000**: about 4,200 spare, so the next door rule does not turn every core PR red. The ratchet still applies |
| **Composer** | not measured | not measured | **~280,000 (to confirm on CI)** | ADEV-943 (core#265): the `composer` rule in the browser build, so every client asks one rule what the add-task input shows and does on a surface. Alone it added about 3,000 brotli bytes (252,258 against 249,735 before). On top of the shell-rules row below, budget **275,000 → 280,000**, because 270,936 + ~3,000 leaves too little spare. The ratchet still applies |
| **Browser shell rules** | 1,487,456 | not measured | **270,936** | ADEV-944: `quickAddDefaults`, `detailLayout`, `listChips`, `leadingPicker`, `nesting`, `listDefaultPicks`, `shortcut`, `sidebar` and `copyOnly` in the browser build (feature `rules-browser-shell`, which `rules-shell` implies), so web asks the core for what it re-decides in TypeScript. Measured here on the same artifact: 249,735 before, 270,936 after (+21,201 brotli, +149,919 raw). None was too heavy to keep on its own; they share the `Task`/`TaskList` decoders the browser already carries. Budget **252,000 → 275,000**: about 4,000 spare. The ratchet still applies |
| **Project view** | 1,325,140 | 341,386 | **247,953** | ADEV-709 (core#229): `projectView`, `projectViewNewTask` and `projectViewDrop` in the browser build, so every client opens a project as one list of its lists' tasks (flat, or grouped by list) through one rule instead of its own. CI measured 247,953 on the merge, 16,953 over the 231,000 budget. Budget **231,000 → 252,000**: about 4,000 spare on CI, so the next door rule does not turn every core PR red. The ratchet still applies |
| **Bulk selection** | 1,154,968 | 299,241 | **227,200** | ADEV-696 (core#224): `selection`, `selectionPlan` and `applySelection` in the browser build, so every client extends a selection and applies an action to several tasks through one rule, one journal entry per task. +7,740 brotli over the working-label row on macOS (both measured here). Board-follows-list-view (core#222) adds about 640 more. Budget **222,000 → 231,000** in `scripts/wasm-budget.json`, about 3,100 spare with both on CI, so the next door rule does not turn every core PR red. The ratchet still applies |
| **Working label** | 1,089,418 | 289,654 | **219,159** | ADEV-677 (core#221): `Task.working` and its `ageLabel` on the board row, so every client draws who is on a Doing task (agent, device, session, how long) from one rule instead of its own. +1,488 brotli over main, which sat 28 bytes under 218,000 on macOS (217,972), so any new rule turned the job red. 219,159 is CI's measurement (219,460 on macOS). Budget **218,000 → 222,000**: about 2,840 spare on CI, enough that the next door rule does not turn every core PR red. The ratchet still applies. From this row on, the number lives in `scripts/wasm-budget.json`, so a raise no longer touches `.github/` |
| **List settings** | 1,071,658 | 283,853 | **216,292** | ADEV-535: `listSettings`, `projectSourceOffering` and `projectSourceConnectFields` (ADEV-528) in the browser build, so web draws list settings' tabs, sections and rows client-side from the same rule as iOS, Mac and Android instead of its own layout. +4,291 brotli over the board-column-symbol row; core#184's first CI run measured 216,555 on Linux. Budget **214,000 → 218,000**: about 1,450 spare on CI, since 217,000 would leave ~445 and the next door rule would turn every core PR red. Needs Jon's merge, since the budget lives in `.github/workflows/ci.yml` |
| **Board column symbol** | 1,037,112 | 277,709 | **212,001** | ADEV-512 (core#173): `boardColumnSymbol` in the browser build, so web's board headers ask the core which state symbol leads a column instead of keeping their own table. Main (with ADEV-513/514's attention rules) sat a few hundred bytes under 212,000, and this rule took it 1 byte over. Shrinking it was tried and made it bigger: a `name()` match in place of the `Serialize` derive came to 212,089, and a `Box<str>` id to 212,350. Budget **212,000 → 214,000** (1,999 spare), so the next door rule doesn't turn every core PR red. Needs Jon's merge, since the budget lives in `.github/workflows/ci.yml` |
| **Agents & Connections rules** | 1,018,073 | 273,803 | **209,260** | ADEV-441 (core#156): the six Agents & Connections rules web's settings page asks client-side (section, row status, not-connected, rows, identity, catalog). Main measured 191,959 on the same machine, so **+17,301** brotli. Most of it is serde: each rule is a `Rule` variant deserialized through the tagged enum, and the row-status and not-connected inputs carry nested connection lists and dates. The catalog ships as one JSON template rather than `json!` builders, which saved 1,531 of it (210,791 → 209,260). Budget **200,000 → 212,000** (2,740 spare). Needs Jon's merge, since the budget lives in `.github/workflows/ci.yml` |
| **after jiff** | 877,399 | | **187,191** | `chrono` and `chrono-tz` replaced by `jiff` (ADEV-80, both unmaintained: RUSTSEC-2026-0543 / -0555): **+23,111** brotli (+113,605 raw) over the build before it, measured on the same machine with a brotli-11 of the pre-`wasm-bindgen` artifact. The browser build carries no zone table (`rules-repeating` is off), so there was nothing to save on the table: the growth is jiff's own code, and ~87 KB of the raw bytes of it are `jiff`/`jiff_core` — mostly the `Debug`/`Display` of its error types, which any `jiff` call that can `expect` keeps. Wire text is written by this crate (`model::date`), not by `jiff`'s `strftime`, `FromStr` or `serde` (the feature is off), which is worth ~17 KB brotli by itself (204,694 → 187,166 while it was being written). Budget unchanged at 290,000 when it landed |
| **budget ratchet** | 876,479 | 242,001 | **187,040** | Measured on core `main` `8e03eb6` (task `4d05306d`, 2026-11-17). Budget **290,000 → 200,000**: 12,960 spare, enough that one new door rule doesn't turn every core PR red (see *budget +20 KB* below). Jon accepted this size as the browser build's target on 2026-11-17 (below) |
| before jiff (`2ecf4ea`) | 763,794 | | 164,080 | The first measurement since the rule groups left the browser build; the "today" row below predates them |
| **budget +20 KB** | | | 269,757 | Budget 270,000 → 290,000 (Jon, 2026-11-15: *"raise the budget by 20kb"*). It buys headroom: the budget sat 243 bytes above the build, so each new rule on the door turned main's `wasm` job red and every core PR inherited it (PR #58, PR #62). The ratchet still applies: lower it again after the next saving |
| **today** | | | **269,757** | + the rules door's `waitingHandoff` and the returning holder on `waitingSettle` / `waitingWrite` (AWTD-1686: a handoff files the other half and the source wakes back to the agent that handed it off): **+1,744** (CI's measurement). Budget 269,000 → 270,000, 2026-11-16 |
| before the handoff | 2,025,151 | 409,141 | 268,013 | no second `TaskList`/`Task` decoder: `TaskList::new` and `nextOccurrence` stopped building values with `serde_json::from_value` (AWTD2-162 step 2, slice 1; −11,091 on top of the sidebar). Budget 279,800 → 269,000 (260,034 before the sidebar merged), 2026-11-15 |
| after the sidebar | 2,121,891 | 429,857 | ~279,363 | + the rules door's `sidebar` (AWTD-1681: the sidebar's Projects section, so web and the VS Code extension can draw the same sidebar as the native shells): **+8,192** (279,104 on macOS against 270,912), of which ~5 KB is decoding the request's `Vec<Project>` through serde's buffered `content` path and ~3 KB is serialising `Sections`. Budget 271,800 → 279,800, 2026-11-15 |
| after the row rules | 2,058,873 | 418,605 | 271,171 | + the rest of the row rules (AWTD2-216, PR #58), which merged without raising the budget and turned main's `wasm` job red at 271,171 (CI's measurement; 270,912 on macOS). Budget 269,500 → 271,800 in AWTD2-162's step-1 fix, 2026-11-15 |
| before that | | | 269,113 | + board rows, the callout and `listProjectMoves` (astrid-ios AITD-680: who may move a list into or out of a project, which web's server and client both ask); budget 268,000 → 269,500, 2026-11-15 |
| after task 4d05306d | 1,973,556 | 405,355 | 261,258 | no markdown renderer, 2026-11-15 |
| before that | 2,193,133 | 488,019 | 324,175 | 2026-11-15, at `108c99f` |
| with `opt-level = "s"`, as it was | 2,375,925 | 531,752 | 353,882 | 2026-11-14 |

**The browser build has no markdown renderer. The Node build does.** `astrid-rules-wasm` takes this
crate with `default-features = false`, which drops the `markdown` feature: `pulldown-cmark`,
`rows::chat`, `CommentRow::blocks` with `rows::comment::rows`, and the `renderMarkdown` rule.
`astrid-rules-wasm`'s own `markdown` feature turns it back on. `scripts/build-wasm.sh` builds
twice, `--features markdown` for `node/` and the default for `web/`, and then checks both packages
(`scripts/check-wasm-packages.mjs`): node must answer `renderMarkdown`, because astrid-web's server
renders through it and `tests/lib/core-rules-markdown-parity.test.ts` holds web's renderer to it,
and web must refuse it. The first cut fed both packages from one markdown-free artifact, and the
Node package lost the renderer that way (AWTD2-162). The web renders
markdown itself — that rule exists for the clients that do not — so it was downloading a parser in
order never to call it. **−62,917 brotli bytes, 19.4%**, which is three times `pulldown_cmark`'s
own 4% code share, because the Unicode tables and the `Block`/`Inline` serde code go with it.

**The browser build has no orchestration policy either** (AWTD-1685). The `orchestration` feature
is on for every native client and for the Node package (`astrid-rules-wasm/orchestration`), because
astrid-web's server asks it wherever an agent acts. No page asks it, so the browser artifact is
byte-for-byte what it was before the rules existed. `scripts/check-wasm-packages.mjs` asserts that
node answers `orchestrationMay` and web refuses it. See
[`docs/ORCHESTRATION_POLICY.md`](docs/ORCHESTRATION_POLICY.md).

What stays off that module is deliberate: `shows_text`, `is_empty`, `files_of` and
`renders_inline` are what `Rule::CommentVisibility` asks and none of them parses anything. Both
halves are asserted in `crates/astrid-rules/tests/browser_build.rs`, and CI clippies and tests the
combination directly — nothing else in the workspace compiles it.

**Where the bytes are now**, by `node scripts/wasm-size.mjs <file> --attribute` on a build with
`--config 'profile.wasm.strip=false'` — the code section, 993,771 bytes over 4,610 functions,
beside a 955,451-byte data section that was mostly chrono-tz's zone table (that was before the
rule groups left the browser build and `chrono` left the workspace; ADEV-80's row above has the
current numbers):

| crate | | crate | |
|---|---:|---|---:|
| serde | 26% | chrono | 4% |
| astrid_rules | 20% | chrono_tz (code) | 3% |
| core | 18% | serde_core | 2% |
| serde_json | 16% | hashbrown | 2% |
| alloc | 8% | | |

(An unstripped build is larger and keeps its name section; it is a different artifact from the one
the budget measures, which is the point of the two commands being different.)

**The zone table is the obvious suspect and it is not the obstacle.** (Written about `chrono-tz`,
before ADEV-80 moved the workspace to `jiff`.) Rebuilt with its zone table
filtered down to UTC, the artifact loses 904,638 raw bytes (38%) but only **53,437 brotli bytes
(15%)** — a timezone table compresses almost away. Dropping it costs a cross-crate API change
(the caller would pass offsets from `Intl` instead of an IANA name) and still leaves ~300 KB —
~210 KB now that the renderer is out. It is step 3 of the plan below, after the cheaper two.

What the compressed size is actually made of is **code**, and the largest part of that is serde's
monomorphised deserializers: the biggest non-chrono-tz functions are `Task` and `TaskList`
`Deserialize` instantiations at 8–16 KB each, **each present twice** — once through
`serde_json::value` and once through `serde::private::de::content`, because `Rule` is an
internally tagged enum and serde buffers those. That is the door's wire format, not an oversight.

So a materially smaller browser build means compiling **less of the door**, not optimising it
harder — which is what the markdown feature does and what the rest of the plan does. The target
was **150,000 brotli bytes**, and the agreed order (Jon, 2026-11-15, task `4d05306d`) was one step
per PR, with the budget ratcheted after each.

**The target is now the size the plan reached: ~187 KB brotli, held by the 200,000 budget (Jon,
2026-11-17).** The last ~37 KB to 150,000 would have come from dropping `rows` from the browser
build, and `rows` is the rule web's list pipeline needs in the browser (astrid-web "Adopt the
core's rows door"). The module loads after first paint, so it is off the critical path. Trimming
`jiff`'s error formatting further is welcome but optional, and any saving ratchets the budget.

1. ~~Drop markdown rendering from the browser build.~~ **Done** — 324,175 → 261,258.
2. **Feature-gate the door down to the rules the browser calls.** Design note:
   [`docs/BROWSER_DOOR.md`](docs/BROWSER_DOOR.md). Measured there: the internal `kind` tag costs
   only ~4 KB, so the wire format stays. What costs is how many of the 47 rules are compiled. A
   20-rule browser set measures **169,050**, and it drops chrono-tz's zone table without step 3's
   API change. Slice 1 (the two `from_value` constructors, −11,151) is done. **Slices 2 and 3
   are done:** four default-on rule-group features on `astrid-rules` (`rules-repeating`,
   `rules-waiting`, `rules-decisions`, `rules-shell`), `rules::kinds()` and the binding's
   `kinds()` export, and the browser build now turns all of them off. It answers the 16 rules
   web's client-side code calls (the decision recorded in `docs/BROWSER_DOOR.md` §4); the Node
   package is built with `--features full` and answers all of them. The browser artifact is
   **756,284 bytes raw** (was 1,973,556 + the sidebar, row rules and handoff since). Its brotli
   size is the *budget ratchet* row in the table above (187,040 after jiff). The remaining gap to
   the old 150,000 target was `rows` (§4.1 of the note), which stays (see above).
3. **Time zone offsets from `Intl` instead of the bundled zone table.** (`chrono-tz` until
   ADEV-80, `jiff`'s `tzdb-bundle-always` now.) ~53 KB, cross-crate API change, and no longer an
   issue for the browser build at all: it carries no zone table since step 2.
   Worth doing only if the browser must run repeating rollover itself.

## Layout

Three crates, and the build tool. `astrid-rules` is the pure half — no clock, disk, network or entropy, so it also
builds for `wasm32-unknown-unknown` and the web can run the same rules (CI checks that build).
`astrid-core` is everything that waits on something, and re-exports every `astrid-rules` module at
its old path (`astrid_core::repeating`, `astrid_core::rules`, `astrid_core::model`, …), so a client
names the same items either way. `astrid-uniffi` is the binding layer every UniFFI shell builds —
Swift for the Apple apps, Kotlin for Android — one crate since 2026-11-12 rather than a copy in each
client (astrid-windows keeps its C ABI, `astrid-ffi`, beside its shell: UniFFI has no C# generator).

```
crates/astrid-rules/src/
  model/        wire shapes; lenient decoding, because the server is permissive
  repeating/ permissions/ filters/ parse/ keyboard/ board.rs editing.rs markdown.rs rows/ …
                pure, fixture-locked rules and the projections a screen draws from
  rules.rs      the stateless door: JSON in, JSON out, synchronous (`rules::run_json`)
  envelope.rs   the `{ ok, value?, error? }` answer both doors share
crates/astrid-rules/tests/   the fixture-locked contract tests
crates/astrid-rules-wasm/    `rules::run_json` for the web, via wasm-bindgen; `scripts/build-wasm.sh
                             <out>` writes the Node and browser packages astrid-web vendors
crates/astrid-uniffi/        the UniFFI doors (rules + client) and callbacks, for Swift and Kotlin
crates/astrid-core/src/
  api/          the only place that speaks HTTP
  store/        the SQLite cache; the read path never waits on the network
  outbox/       the write path: idempotent, retrying, dependency-ordered, dead-lettering
  services/     the canonical control points — tasks, lists, comments, chat, connections, …
  sync/ realtime/   the delta pull and the live stream
  app/          the command layer, the one door a shell uses
crates/xtask/   cargo xtask check-contracts
contracts/      the contract fixtures, and where each is generated (see contracts/README.md)
docs/CONTRACTS.md   the decisions and known divergences between clients
docs/ORCHESTRATION_POLICY.md   who takes a task, what an agent may do alone, who it asks (AWTD-1685)
docs/GOAL_SIGNALS.md   decided, not built: the trade-off policy, the Pending results lane, the policy sort (ADEV-269)
docs/CROSS_CLIENT_REVIEW_2026-11.md   what each client still re-implements, theming, white-label gaps
```

## License

MIT. See [LICENSE](./LICENSE).
