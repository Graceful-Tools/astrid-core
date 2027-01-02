# Who pins this core, and at which revision

**Ten copies of this core exist, in six repositories**, each taken by **git revision** rather than
by a published version. That is deliberate — there is no crates.io release and the fixtures move
with the code — but it means the core has nine live versions in the world at any moment, and until
2026-11-02 nothing anywhere said what they were. The Windows pin was read as 96 commits behind in
the November platform assessment on the strength of a stale manifest nobody had looked at.

This file is that statement, and `cargo xtask check-pins` keeps it honest on every push and once a
week.

**Nine, not four, since 2026-11-12** (task 97285677). The cross-client review of 2026-11-11
([docs/CROSS_CLIENT_REVIEW_2026-11.md](./docs/CROSS_CLIENT_REVIEW_2026-11.md) §2.1) found four
copies that no row described — astrid-vscode's and astrid-code's vendored rules wasm, and the
vendored design tokens in astrid-web and astrid-ios — and a fifth, astrid-windows's vendored
tokens, landed after it was written. **A repository can hold two copies**: three of them do, taking
the rules or the whole core *and* vendoring the generated design tokens. So a consumer is identified
by `<checkout>/<copy>`, not by its repository.

| Consumer | Repository | Takes | Pinned in | Revision |
|---|---|---|---|---|
| `astrid-web/astrid-rules` | [astrid-web](https://github.com/Graceful-Tools/astrid-web) | `astrid-rules`, as WebAssembly | `packages/astrid-rules/REVISION` | `60f8e3241cce3091a8b8f8b97cad9bc10d41add3` |
| `astrid-web/astrid-design` | [astrid-web](https://github.com/Graceful-Tools/astrid-web) | the generated design tokens | `packages/astrid-design/REVISION` | `2bcdb377e6d033ce5c53d397c01f69d7303df61c` |
| `astrid-web/strings` | [astrid-web](https://github.com/Graceful-Tools/astrid-web) | the generated string catalog (`strings/generated`, web output) | `lib/i18n/core-strings/REVISION` | `cc3977e8f20529ec63c07b1aa787085b9e2a1060` |
| `astrid-windows/core` | [astrid-windows](https://github.com/Graceful-Tools/astrid-windows) | the whole core, through a C ABI | `crates/astrid-ffi/Cargo.toml` (`rev =`) | `cc3977e8f20529ec63c07b1aa787085b9e2a1060` |
| `astrid-windows/design` | [astrid-windows](https://github.com/Graceful-Tools/astrid-windows) | the generated design tokens, hash-gated | `design/REVISION` | `5049d846a5141d42f0c78f5552803ef80d63a3a6` |
| `astrid-ios/core` | [astrid-ios](https://github.com/Graceful-Tools/astrid-ios) | the whole core, through UniFFI (`crates/astrid-uniffi`) | `core/Cargo.toml` (`rev =`) | `22765b597c7ee65277d727cc1e110541fd084a3f` |
| `astrid-ios/design` | [astrid-ios](https://github.com/Graceful-Tools/astrid-ios) | the generated `AstridTokens.swift` | nothing records it — see below | `2acba9417dc30ac5531418931f54526d09dfdd5e` |
| `astrid-android/core` | [astrid-android](https://github.com/Graceful-Tools/astrid-android) | the whole core, through UniFFI (`crates/astrid-uniffi`) | `core/Cargo.toml` (`rev =`) | `f9da69170e20ffc475d239b47dfcb8fec5060ba6` |
| `astrid-vscode/astrid-rules` | astrid-vscode (private) | `astrid-rules`, as WebAssembly | `vendor/astrid-rules/REVISION` | `852207a2fe043ef2567c06c3686059cad9bbb86e` |
| `astrid-vscode/design` | astrid-vscode (private) | the generated VS Code themes and web tokens, hash-gated (ADEV-198) | `design/REVISION` | `51b148237f1888f49dfd386aaaa83cd0ff2e3a55` |
| `astrid-code/astrid-rules` | astrid-code (private) | `astrid-rules`, as WebAssembly | `extensions/astrid/dist/astrid-rules/REVISION` | `852207a2fe043ef2567c06c3686059cad9bbb86e` |

**A pin only moves forward** (ACTD-2). `check-pins` compares each row with the same row in the
table as `main` has it, and fails a move to a revision that does not descend from the old one: an
agent with a stale core checkout can otherwise pin a consumer *behind* a change already landed and
pinned, and nothing else notices. To back out a regression on purpose, say so in this file:
`<!-- pin-rollback: <consumer> — <why> -->`. The check then reports the move as a deliberate
rollback instead of failing it.

<!-- pin-rollback: astrid-web/astrid-rules — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->
<!-- pin-rollback: astrid-web/strings — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->
<!-- pin-rollback: astrid-windows/core — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->
<!-- pin-rollback: astrid-windows/design — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->
<!-- pin-rollback: astrid-ios/core — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->
<!-- pin-rollback: astrid-android/core — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->
<!-- pin-rollback: astrid-vscode/astrid-rules — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->
<!-- pin-rollback: astrid-vscode/design — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->
<!-- pin-rollback: astrid-code/astrid-rules — history rewrite 2026-11-24: the old pin no longer exists; the new pin is the same tree under its rewritten id, not a rollback -->

**Full forty-character shas, never short ones.** A short sha is ambiguous as the history grows,
and `git merge-base --is-ancestor` on an abbreviation that has become ambiguous fails in a way
that reads like a bad pin.

**`astrid-ios/core` took the bump on 2026-11-15** (now `8de00507`), past the leading-action and
board-state answers (CONTRACTS D62, D63) that AITD-656 / AITD-622 / AITD-672 needed to draw rows
from `TaskRow` and delete `TaskLeadingControl` and `TaskDetailProjectStateRow`.

**astrid-ios is also waiting on the rest of its row rules** (AWTD2-216, AITD-622 / AITD-634). The
rule door now answers `detailLayout` (field order, `showsBoardState`, `showsTaskBlockers`),
`leadingPicker` (`pickerShowsProjectState`, `isSomeoneElsesTask`), `listChips` (with
`hiddenListIds`) and `dayOffset`, so the Apple detail views can delete their Swift copies without
reading the App door's `taskDetail`. Taking them is a pin bump past the commit that lands this, and
that bump is a client release decision.

**The table is the source.** `check-pins` reads the rows — the key, the manifest paths out of the
*Pinned in* cell, and the revision out of the last one. It holds no list of paths of its own, so
recording a tenth copy is a row here and nothing in `crates/xtask`. What the code still holds is
which rows must *exist*, so a row cannot be deleted by a bad merge and go unnoticed.

**`astrid-web/strings` is the only strings copy** (ADEV-162): web vendors the catalog's output, the
other clients harvest words or gate on the key list (strings/README.md → *Adoption*), so they hold
no copy to pin. A client that starts vendoring `strings/generated` adds its row in the same change.

**`astrid-android/design` has no row yet.** It vendors `AstridTokens.kt` and does not record the
revision it came from, so a row would have to be a guess. It is nevertheless checked:
`cargo xtask check-design` compares the vendored file by content (see below), which needs no row.
The row follows when the client keeps a `REVISION` beside its copy. astrid-vscode vendors the
generated workbench themes and `web/astrid-tokens.css` under `design/`, with a `design/REVISION`,
and is in `CLIENTS` (ADEV-198).

### `cargo xtask check-design` checks every client's copy (ADEV-162)

`check-design [client checkouts…]` compares what each of astrid-web, astrid-windows, astrid-ios,
astrid-android and astrid-vscode vendors with this repository's generated files, by content. The
client list is `CLIENTS` in `crates/xtask/src/design.rs`. How the revision is found, in order:

1. the client's `REVISION` file (web, Windows);
2. an `astrid-core-revision:` line in the first lines of a vendored file. Core's own generated
   files cannot carry it, because a file cannot name the commit that contains it, so it is written
   by whoever vendors the copy;
3. none recorded (iOS, Android today): each vendored file must equal this repository's at
   **some commit on `main`**. That catches a hand-edited copy and one generated on an unmerged
   branch, and it prints the commit the copy equals.

A client named on the command line that differs fails the check; one found beside this repository
is reported only, and a missing checkout is *unchecked*.

### `astrid-ios/design` is recorded but cannot be checked by `check-pins`

`AstridTokens.swift`'s header carries what generated it and a `body-sha256` of its contents — and a
content hash is not a revision. It answers *has this copy been edited?*, not *which commit was it
generated from*, so **nothing in
astrid-ios can confirm the revision above**. It was `a503a62`, the one the 2026-11-11 review read, until
2026-11-20, when the copy on astrid-ios `main` was hashed against `design/generated/apple/AstridTokens.swift`
at each candidate: it differs from `a503a62`'s and is byte-identical to `2acba94`'s, which is also
what `main` generates today (ADEV-155). That is a reading by hand, not a check. `check-pins` reports the row as *unchecked* rather than comparing a
sha256 against a git sha.

Two ways to close it, either of which this check already understands: astrid-ios keeps a `REVISION`
beside its vendored copy and the row names it, or `gen-design` writes an `astrid-core-revision:`
line into the generated header — `check-pins` reads that line today, so the day the generator emits
it the row starts being compared with no change here. The second changes every generated file's
header and every consumer's vendored hash with it, so it is a deliberate change of its own, not a
tidy-up.

## What the check enforces

`cargo xtask check-pins` runs in CI on every push and pull request, and again on the Monday
schedule. It fails when:

- a row is missing, so a tenth consumer cannot be added without being recorded here;
- a revision is not a full forty-character sha;
- a revision is not a commit in this repository — a typo, or a pin at a branch that was rebased
  away;
- a revision is not an **ancestor of `main`** — a pin at an abandoned branch, which is how a
  client ends up running code that was never reviewed;
- a consumer's own checkout is available, was named on the command line, and the manifest in it
  disagrees with the row above **in any way but one**: it pins a short sha, a commit that is not
  here, a commit that is not on `main`, or a commit *older* than the row (the row is ahead of its
  consumer).

**The one disagreement that does not fail is a row behind its consumer** (task ADEV-7): the
manifest pins a full sha that is on `main` and descends from the row. That is a client that bumped
before the table did, which is not a fault this repository can stop, and on 2026-11-15 failing it
turned core `main` red three times in one day (core PRs #61 and #67), stalling every open PR until
someone hand-edited a row. `check-pins` reports it as *ROW BEHIND* under *Reported, not failed*, and
two things catch the table up:

- **`cargo xtask follow-pins <checkouts>`** moves exactly those rows to the consumer's full sha and
  touches nothing else. It follows only checkouts named on the command line (a sibling beside this
  repository may hold a bump nobody pushed), and a second run changes nothing.
- **The `Consumers follow pins` workflow** (`.github/workflows/consumers-follow-pins.yml`) runs it
  daily at 07:17 UTC and on demand, against the same fresh checkouts and the same
  `CONSUMER_PINS_TOKEN` the `pins` job uses. When a row moved, it opens or updates one pull request
  from `chore/consumers-follow-pins` (one commit on today's `main`), dispatches CI on it, and leaves
  it for a merge-commit merge once green.

Three shapes of manifest are read, by the file the row names:

| File | Read as |
|---|---|
| `REVISION` (or any other plain file) | the sha alone |
| `Cargo.toml` | the `rev =` on the `astrid-core` git dependency, inline or sectioned |
| `*.swift` | an `astrid-core-revision:` line in the generated header, if there is one |

It also prints how far behind `main` each pin is, **in commits and in days**. Those answer different
questions: twenty commits behind is nothing if they landed this morning, and two commits behind can
be a client nobody has touched in a month. **Being behind is not a failure.** A client bumps when it
is ready to take the change, and a pin that lags by a few commits is the system working; the gate
exists so that a pin which lags by a hundred commits is *visible* rather than discovered in an
audit.

### The toolchain, reported for the consumers that build this core

`rust-toolchain.toml` pins an exact Rust version and `Cargo.toml`'s `rust-version` declares the same
one; the `msrv` job in CI fails if they disagree. A consumer building this core with an older Rust
is unsupported, and the two files saying one number is what makes that statement checkable rather
than aspirational.

So `check-pins` reads the `rust-toolchain` of every consumer that **builds** the core — the rows
whose manifest is a `Cargo.toml` — and reports the ones that differ. The 2026-11-11 review found all
three floating `rust-toolchain = "stable"`, which means whatever Rust the machine happened to
install. A copy that only vendors a `REVISION` and some generated output compiles no Rust of ours,
so its toolchain is not this file's business.

This is **reported, never failed**: it is a fact about another repository's file, and the core's gate
has no business going red over it.

### What a comparison needs, and when it is skipped

**Five of the six repositories are private**, and `secrets.GITHUB_TOKEN` is scoped to this
repository alone. So the `pins` job checks `astrid-windows`, `astrid-ios`, `astrid-android`,
`astrid-vscode` and `astrid-code` out with a **`CONSUMER_PINS_TOKEN`** secret — a token with read
access to all five — and those steps are skipped when it is not set. The token predates the two
Astrid Code repositories, so until its access is widened their rows report as unchecked in CI; that
is task `fd7cf5c6`.

`check-pins` reports an unobtainable row as **unchecked**, under *Reported, not failed*, and still
passes. That matters in two ordinary cases: a fork's pull request gets no secrets at all, and a gate
that goes red for a reason the contributor cannot fix is worse than the gap it closed; and the rows
are still checked for shape and history, which is what they were before task `4c891314`.

A row is only ever *failed* on a manifest that is present **and** was named on the command line.
On a development machine the siblings are found beside this repository without being named, and a
working copy there is routinely a few days behind its own remote — so a difference against one of
those is printed, with a note that it may just need a pull, and does not fail. CI clones fresh and
names every path, so there a difference is real. A path is matched to its **repository**, so naming
`../astrid-web` once serves both of that repository's rows.

The alternative — each client asserting its own pin against this file — has the same auth problem
pointing the other way, so it is not a cheaper route.

## Bumping a pin

The pin moves in the consumer, and then the row here moves with it. **A client's pin-bump procedure
updates this row in the same change** — astrid-ios, astrid-windows, astrid-android, and astrid-web's
`REVISION` files alike — so the table is never a commit behind. If it is forgotten, core CI stays
green (the row is only *behind its consumer*) and the daily `Consumers follow pins` workflow opens
the one-line PR; that is the safety net, not the procedure.

1. In the consumer, set the new revision (`crates/astrid-ffi/Cargo.toml` on Windows, then
   `cargo update -p astrid-core`; the `REVISION` file on web, in astrid-vscode and in astrid-code;
   the UniFFI build on Apple and Android; re-vendoring the generated tokens for a `design` row).
2. Run that repository's gate. On Windows a bump trips the bindings contract whenever the core has
   gained a command, which is expected and is what the contract is for.
3. Update this table — `cargo xtask follow-pins ../<consumer>` writes the row from the consumer's
   checkout — and run `cargo xtask check-pins`.

## What a shipped Windows release was built from (ADEV-1545)

A row above says what a client's `main` pins. What its users are running is a different question, and
for Windows two refs here answer it:

- branch **`windows-prod`**: the core commit the newest published Windows release was built from;
- tag **`windows-v<version>-<published, UTC>-<sha7>`**: one per release.

`cargo xtask record-windows-releases <astrid-windows> <releases.json>` moves them, and nobody pushes
them by hand. It reads the `astrid-core` rev in `crates/astrid-ffi/Cargo.toml` at each release's tag.
Drafts and prereleases do not count. A rollback moves the branch back, with a warning. If the newest
release pins a rev that is not on `main`, the run fails and nothing moves. `record-windows-releases.yml` runs it
daily: astrid-windows holds no key that can push here, and needs none.

## Wire schema additions a client can pair against

- **List-settings layout (ADEV-569).** `wire.json` now carries `ListSettingsLayout`, `SettingsTab`,
  `SettingsSection`, `SettingsRow`, `SourcesOffering` and `ConnectFields`, beside `ListDefaultPicks`.
  astrid-windows adds these pairs to `SCHEMA_BACKED_MODELS` (`bindings_contract.rs`) on its next pin
  bump, so a renamed field in its `ListSettingsLayout` records fails its gate.
- **Recently-completed window picker (ADEV-577).** On `main` the rules door answers
  `{"kind":"recentlyCompletedPicks","window":…}` with web's nine presets as rows
  (`key`, `window`, `isSelected`; `RecentlyCompletedPick` in `wire.json`), and
  `strings/generated/windows/*/Resources.resw` carries `recently_completed.label`,
  `recently_completed.description` and `recently_completed.preset.*` in all twelve languages
  (web's own words). The specific-date row has no window: the shell collects the date and stores
  `{"kind":"since-date","date":…}`. Fixture: `contracts/fixtures/recently-completed-picks.json`.
  astrid-windows picks these up on its next pin bump; its Recently completed child task is
  unblocked by that bump.
- **View options (ADEV-1043, W17/AP5).** On `main` the rules door answers
  `{"kind":"viewOptions","doneSince":…,"today":"YYYY-MM-DD"}` with the board's Done-since menu
  (`kind`, `titleKey`, `isSelected`, and `start` — the local day a preset reaches back to), the
  `weekStart` (`1`, Monday) and `menuTitleKey`; `ViewOptions` and `DoneSincePick` are in `wire.json`.
  The strings are `done_since.*` in all twelve languages (web's own words). The sort and filter
  option sets are `listFilterOptions` (below). Web (`lib/board-done-since.ts`,
  `filter-options.tsx`) and iOS (`DoneSince.swift`, `ListSortFiltersTab.swift`) re-pin and call it
  in their own tasks. Fixture: `contracts/fixtures/view-options.json`.
- **List Sort & Filters (ADEV-1053, CONTRACTS D81).** The rules door answers
  `{"kind":"listFilterOptions","list":…,"lists":[…],"policyStated":…}` with `{ isFiltered, groups }`:
  iOS's sort and filter choices in iOS's order, under iOS's keys (`lists.*`, `tasks.*`), Recently
  completed and a conditional Policy sort included; `FilterOptions` is in `wire.json`. The
  `filterOptions` command answers the same groups. **The keys changed**: the old `filter.*` and
  `sort.*` keys are now in the Windows section only, under their resw names, so astrid-windows keeps
  its words until it re-pins; Android and web draw the new keys when they re-pin. Fixture:
  `contracts/fixtures/list-filter-options.json`.
- **Board state in Sort & Filters (ADEV-1448, CONTRACTS D81 points 6 to 8).** `filterOptions`,
  `listFilterOptions` and `projectViewFilterOptions` answer a `filterHiddenStatuses` group, and every
  group carries `kind`. **When you re-pin:** leave out a group whose `kind` you do not know, draw a
  `multi` group's `multi.toggles` as switches, write back the tapped toggle's `value` (it may be
  `null`), and remove your own Board state row. `setFilter`'s `value` may now be `null`. Pass the
  project's `customStates` to `listFilterOptions`, or custom columns are missing.
  `projectViewFilterOptions` is now also a rule on the door, in the browser build too. New words:
  `filter.states.*`.
- **The "Filtered" line (ADEV-1706).** The rules door answers
  `{"kind":"filteredLine","list":…,"live":…,"view":"list"|"board","lists":[…],"customStates":…}` with
  `FilteredLine` (in `wire.json`) or `null`, in the browser build too. Two new commands for a shell
  that asks the cache: `filteredLine` and `clearFilters`, each `{ listId | projectId, view }`. An
  `action.kind` you do not know: leave out Clear. New words: `filtered.*`. Fixture:
  `contracts/fixtures/filtered-line.json`; `docs/CONTRACTS.md`, the ADEV-1706 section.
- **Hide on the "Filtered" line (ADEV-1751).** The line gains `hide`, and a new rule (browser build too)
  and command `filteredLineHidden` say whether a line somebody hid stays hidden and what to remember.
  **When you re-pin:** draw Hide from `hide`, store its `remember`, store each answer's `remember` in
  its place, and delete your own copy of the rule. Storage and the 8 seconds after a refresh stay
  yours. New words: `filtered.hide`, `filtered.hide_sentence`. `docs/CONTRACTS.md`, the ADEV-1706
  section.
- **A list's default view in the cache (ADEV-1713).** `TaskList` has `listDefaultView`: the default's
  sort and filters, `null` for a list with none, absent from an older server. Clear puts the default's
  filters back and keeps the sort, and `returnToListDefaultView` shows the default at once. **When you
  re-pin:** a shell that hands `filteredLine` a list passes the key through as the server sent it, and
  does not turn an absent key into `null`. No new command and no new words.
