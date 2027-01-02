# Claude Code — astrid-core operational adapter

*Local Claude Code CLI workflow for Astrid's shared Rust core.*

**Repository:** https://github.com/Graceful-Tools/astrid-core
**Web app + API (separate repo, defines the wire; the shared rules are defined here):** https://github.com/Graceful-Tools/astrid-web
**Windows app (consumes this crate):** https://github.com/Graceful-Tools/astrid-windows
**Apple apps (consume this crate through UniFFI, `astrid-ios/core`):** https://github.com/Graceful-Tools/astrid-ios

---

## Read README.md before writing code

**[README.md](./README.md) holds the rules** — the service layer, the Outbox, repeating tasks, the
`/api/v1` guard, and the cross-platform contracts. [docs/CONTRACTS.md](./docs/CONTRACTS.md) holds
the decisions and the known divergences between clients. This file holds only commands and
workflow.

### Critical rules (full detail in README.md)

1. **Backend writes go through a service** — never the API client from a caller.
2. **Complete a task ONLY via `TaskService::complete` (or `complete_as`).**
3. **Next-occurrence math lives ONLY in `astrid_core::repeating`.**
4. **API paths are `/api/v1/...` only.**
5. **Preserve offline behaviour.** Everything writes through the Outbox unless its service says why not.
6. **Bug fixes are TDD:** RED regression test naming the task id, then green, then the gate.
7. **Contracts are fixtures, not prose.** A shared rule changes here first, with its fixture, then
   each client re-pins. A fixture still generated in web moves its generator here with the change.
   **On disagreement, follow iOS:** where this crate and iOS differ, the crate takes iOS's
   behaviour (Jon, 2026-10-03; README rule 6).
8. **`astrid-rules` stays pure.** No clock, disk, network or entropy in `crates/astrid-rules` —
   "now" and the zone are arguments. It is what the web loads as WebAssembly; CI builds it for
   `wasm32-unknown-unknown`, and a dependency that breaks that build belongs in `astrid-core`.
   The web's binding is `crates/astrid-rules-wasm`; `scripts/build-wasm.sh <out>` builds it, and
   astrid-web vendors the output at a pinned revision (its `packages/astrid-rules/REVISION`).
9. **Nothing platform-specific lives here.** A platform need arrives through a trait in
   `astrid_core::platform`, implemented by the shell. The Windows C ABI is astrid-windows's
   `astrid-ffi` (UniFFI has no C# generator); the Swift and Kotlin bindings are
   `crates/astrid-uniffi`, here, shared by astrid-ios and astrid-android (Jon, 2026-11-12, AWTD2-168).

---

## Quick start

```bash
cargo test --workspace                                   # the inner loop
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test -p astrid-rules --no-default-features          # every rules-* feature off, as CI runs it
cargo clippy -p astrid-rules --no-default-features --all-targets -- -D warnings
cargo xtask check-contracts                              # against ../astrid-web
cargo xtask check-design                                 # design/generated is current (design/README.md)
cargo xtask check-strings                                # the string catalog covers this core (strings/README.md)
cargo xtask check-schema                                 # generated/schema is what the wire types produce
cargo xtask check-deny                                   # supply-chain/deny.<repo>.toml is what deny.toml renders
cargo build -p astrid-rules --target wasm32-unknown-unknown   # the pure rules stay I/O-free
cargo xtask verify-rules                                 # WEEKLY, not per push: property tests + Kani proofs (ADEV-1252)
```

`cargo xtask verify-rules [--cases N] [--seed N] [--skip-kani]` runs `crates/astrid-rules/tests/properties.rs`
(repeats, permissions, Waiting) at 10,000 cases and the Kani proofs in `src/permissions/mod.rs` (`mod proofs`: the role ladder; `role_in_list` itself
is too string-heavy for CBMC and is property-tested only).
It prints each property with its case count and seed, and exits `1` on a failure, `2` when a tool
could not run (Kani missing is "could not run", never a pass). A failing property is a finding: save
its case as a regression test and file the fix; never loosen the property. `cargo test` runs the same
properties at 32 cases. Install Kani once: `cargo install --locked kani-verifier && cargo kani setup`.

## Quality gate

All the commands above, green, before pushing (the wasm build needs `rustup target add
wasm32-unknown-unknown` once). CI runs them on Windows, macOS and Linux and
checks the fixtures against astrid-web's `main`. A test that sends a `rules-*` variant through
the door sits behind that feature (`#[cfg(feature = "rules-decisions")]`), or the
`--no-default-features` run cannot parse the rule (ADEV-262, after #121 went red on all three OSes).

**`main` refuses a red merge (ADEV-17, 2026-11-15).** The `protect_main` ruleset requires
`core (linux|macos|windows)`, `astrid-rules (wasm32)` (the size budget), `astrid-core (android,
arm64)`, `cross-platform contracts`, `cargo-deny (licenses bans sources)` and `MSRV`, with no
bypass. Two are left out on purpose: `consumer pins`, which a client's push can still turn red
(the daily `consumers-follow-pins` workflow repairs a row that is merely behind), and
`cargo-deny (advisories)`, which a newly published advisory can turn red overnight. "Branch up to
date" is not required, so a merge never needs `update-branch`, which would move the head the
ship job pinned. Renaming a required job means updating the ruleset in the same change.

**A wire type changed means `cargo xtask gen-schema`, and reading the diff.** `generated/schema/`
is derived from `Command`, `Rule` and the models — it is not a second definition, it is those
types — and every client's bindings gate reads it. The diff is the list of what the clients must
now follow (task 9ef7edb4).

## Test locations

| Type | Path |
|---|---|
| Unit tests | alongside the code, in `#[cfg(test)] mod tests` |
| Fixture-locked contract tests | `crates/astrid-rules/tests/*_contract.rs` |
| The command layer's tests | `crates/astrid-core/src/app/dispatch/tests.rs` |

---

## How work is done here

**Port order for anything coming from Swift:** read the Swift tests first, write the Rust tests
(RED), then port the implementation (GREEN), then refactor. The Swift tests are the specification.
A divergence found on the way goes in `docs/CONTRACTS.md`, not into the code.

**A client's pin bump updates its `CONSUMERS.md` row in the same change** (ADEV-7). A row left
behind no longer turns this repo's CI red — `check-pins` reports it, and the daily `Consumers
follow pins` workflow (`cargo xtask follow-pins`) opens the one-line PR — but that is the safety
net. A pin at a commit not on `main`, a short sha, or an unlisted consumer still fails.

**A change here reaches a client only when that client bumps its pinned revision.** Say so in the
completion report: "on `main` of astrid-core at `<sha>`; astrid-windows pins `<older sha>`". If the
change is one a client must take, file the bump on that client's board.

**Per-task process** (canonical, cross-repo — see `astrid-web/docs/FIXALL_WORKFLOW.md`): post a
strategy comment, RED-GREEN-refactor with a task-id-linked regression test, run the gate, post a
completion report, then mark the task complete.

**One fix, every client** (ADEV-1014): behaviour lives here, each device family copies one
reference client (iPhone, iPad, Mac), and a client that differs on purpose has an entry in
`design/EXCEPTIONS.md`. Triage a bug for every client, fix core causes here with a fixture. See
the note at the top of `docs/CONTRACTS.md`.

---

## Approvals

**Always ask before:** deleting files, and anything that changes a client's pinned revision on
its behalf.

**Autonomous:** code analysis, local builds and tests, implementation, local commits, documentation,
and pushing `main`. A push here builds nothing that reaches anyone.

---

*This file is for Claude Code. Codex reads [AGENTS.md](./AGENTS.md) (same content).*
