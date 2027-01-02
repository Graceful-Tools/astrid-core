# Cross-platform contracts, and where the clients disagree

Rules that must behave identically on web, iOS/Mac and Windows. The mechanism is in
[`contracts/README.md`](../contracts/README.md); this file records the **decisions and the known
divergences** — the things a generated fixture cannot tell you.

A divergence listed here is not a Windows bug to fix locally. Fixing one means changing every
client together, and the entry says which behaviour this crate currently follows and why.

> **One fix, every client** (Jon, 2026-12-20, astrid-web ADEV-1014). Behaviour lives here: what a
> surface shows, in what order, what a tap or gesture does, which choices a picker offers, motion
> and timing is a core model, token or fixture, and a client only draws it. Client code that decides
> any of this is a copy, and a copy is moved here, not fixed in place. Each device family has one
> reference client, and the others in it copy it: phone (`compact`) the **iPhone app** (phone web,
> Android phone); tablet (`regular`) the **iPad app** (tablet web, Android tablet); desktop (`wide`)
> the **Mac app** (desktop web, Windows). VS Code stays the exception (editor colours). A bug found
> on any client is triaged for all of them: core or a client's copy is fixed here with a fixture
> that reproduces it, and each client re-pins in its own task; only a platform-only cause is fixed
> in one repo. A client that differs on purpose has an entry in
> [`design/EXCEPTIONS.md`](../design/EXCEPTIONS.md): "easier on web" is not a reason, and review
> holds a PR that adds client-only behaviour without one. The full procedure is astrid-web
> [`docs/FIXALL_WORKFLOW.md`](https://github.com/Graceful-Tools/astrid-web/blob/main/docs/FIXALL_WORKFLOW.md)
> → *One fix, every client*.

> **A list and a project are two sources for one pattern** (Jon, 2027-01-01, ADEV-1686). What one
> has, the other has, unless core says why not. A rule that answers for a list takes what it is for,
> a list or a project, and answers for both from one table; it never grows a second rule for
> projects, and a client never fills the gap with a guess. Each entry states its answer as a
> required field with no default: both, list only or project only, the last two with the reason.
> The worked example is *The settings of a list and of a project*, below.

> **A shared rule changes in astrid-core first, then each client re-pins** (Jon, 2027-01-02,
> astrid-web ADEV-1792). This crate is canonical for every shared rule, and web's TypeScript defines
> none. Where a rule's fixture is still generated in astrid-web, its generator moves here as part of
> the change (§7). Wire fixtures record what web's server sends; they are not rules and stay
> generated in web. Pure layout and platform-only drawing do not belong here. The register of what
> is left in web is astrid-web `docs/architecture/SHARED_RULE_OWNERSHIP.md`.

> **On disagreement, follow iOS** (Jon, 2026-10-03). Where this crate's behaviour differs from the
> iOS app's, the crate changes to iOS's behaviour, and the web adopts it as it moves onto the core.
> This decides what the behaviour is, not where it is written. Entries settled this way say
> "Resolved 2026-10-03 toward iOS".

> **Web's remaining TypeScript copies follow this crate** (astrid-web AWTD-1591, 2026-11-11). A copy
> is its browser's backup or its server's fail-safe, nothing more: change the rule here first, then
> the copy when web re-pins. Each TypeScript copy retires on the dated checklist in astrid-web
> [`docs/architecture/CORE_RULES_FALLBACK_RETIREMENT.md`](https://github.com/Graceful-Tools/astrid-web/blob/main/docs/architecture/CORE_RULES_FALLBACK_RETIREMENT.md).
>
> **List permissions finished that checklist** (astrid-web ADEV-304, 2026-11-26): `listAccess` is
> canonical here outright, web's TypeScript rule is deleted (its browser and server both ask this
> crate, and a question it can't answer is refused), and `permissions.json` is generated here —
> §5.
>
> **The text rules reached it too** (ADEV-1800, from ADEV-1792, 2027-01-02): quick add (D11), task
> numbers, markdown blocks (D38), decisions and the decision grid are canonical here, and
> `smart.json`, `task-identifiers.json`, `markdown.json`, `decisions.json` and `decision-grid.json`
> are generated here from the `*_cases.json` files in `crates/xtask/src`. The cases and answers are
> web's last export, unchanged.
>
> **The list rules reached it too** (ADEV-1798, from ADEV-1792, 2027-01-02): filters and sorting,
> manual order, My Tasks, reminders and repeating are canonical here, and `filters.json`,
> `manual-order.json`, `my-tasks.json`, `reminders.json` and `repeating.json` are generated here by
> `cargo xtask gen-core-contracts` from the `*_cases.json` files in `crates/xtask/src`. The cases
> and answers are web's last export, unchanged. A change to one of these rules starts here: change
> the rule and the case's `expect` together, regenerate, then re-pin the clients.

> **The board and control rules reached it too** (ADEV-1799, 2027-01-02; Rust owns every shared rule,
> ADEV-1792). A change to one of these starts here, and its fixture is generated here by
> `cargo xtask gen-core-contracts` from web's last cases, with the same answers:
>
> | Fixture | Canonical |
> |---|---|
> | `board.json` | `astrid_rules::board` |
> | `statuses.json` | `astrid_rules::board`, the writers |
> | `leading-control.json` | `astrid_rules::rows::LeadingControl` and `TaskRow::build` |
> | `editing.json` | `astrid_rules::editing` |
> | `shortcuts.json` | `astrid_rules::keyboard` (§2) |
> | `empathy-art.json` | `astrid_rules::empathy` |

> **Core-first: the Waiting lane is canonical here from day one** (Jon, 2026-11-12). There is no
> web implementation to run: the rules are `astrid_rules::waiting` (R1–R5) and the presets in
> `astrid_rules::board` (R7), web's TypeScript **mirrors** them, and the fixture
> `contracts/fixtures/waiting.json` is generated **here** and copied by web — §8.

---

## 1. Repeating-task rollover

Canonical: this crate's `nextOccurrence`, which web's server runs (see the note at the top). Since
ADEV-306 (2026-11-26, step B for this rule) web has no TypeScript copy of the whole rule: a change
starts here. Every section of `contracts/fixtures/repeating.json` is generated here since ADEV-1798
(`cargo xtask gen-core-contracts`, from `crates/xtask/src/repeating_cases.json`).
Apple: asks this crate (`rules` → `completion` / `nextOccurrence`) since 2026-09-28.
Web: its server asks this crate (`rules` → `nextOccurrence`, WebAssembly) since AWTD-1063. When the
core cannot answer, the completion is refused with a retryable 503, never a guessed date. The
browser computes no rollover and its build omits `nextOccurrence` (it has no caller, and the rule
would bring the zone table back).
Here: `astrid_core::repeating`.

**Under the follow-iOS rule (2026-10-03), D1–D5 needed no change here:** the Apple apps already
ask this crate for repeating math, so iOS's answer *is* this crate's answer. Web adopted it in
AWTD-1063 (D1's timed-task zone, D3's whose-midnight, D4's server-zone dependence): its TypeScript
now steps in a named zone exactly as this crate does, the browser sends its zone with a
completion, and `repeating.json` locks the zoned answers (`completions`, `zonedProgressions`).
Where this crate reproduces web deliberately (D5), iOS reproduces it
too, so there is no iOS-vs-core disagreement to resolve.

### D1 — Whose calendar a step is taken on

**Settled 2026-09-28: all-day tasks on UTC's, timed tasks on the person's. Web adopted it
2026-10-03 (AWTD-1063)**: the browser sends `timeZone` with a completion and the server steps a
timed task on that calendar; without a zone (API clients, MCP), UTC's, the old answer. Every calendar step in
`astrid_core::repeating` takes a zone (`&jiff::tz::TimeZone`, since ADEV-80 — it was `chrono_tz::Tz`)
and is done on that zone's wall clock.

- **All-day tasks step in UTC.** An all-day date is stored as UTC midnight and names a day, so
  UTC is its calendar — exactly web's `setUTC*` arithmetic, and what every contract fixture checks.
- **Timed tasks step in the person's zone.** "Monthly at 2pm" is 2pm in March as well as in
  February, and "until the 15th" ends on their 15th. Stepping a timed task in UTC — what web does,
  because its server runs in UTC — moves it an hour at every daylight-saving change.

The Apple apps always stepped months and years in the device's calendar (`Calendar.current`);
they now ask this crate, which answers the same for timed tasks and correctly for all-day ones,
which the old Swift did not. Web follows since AWTD-1063; Windows by nothing more than taking
this crate.

### D2 — Weekly patterns ignore their interval

**Closed 2026-10-23 (AITD-547), on web and here together.** "Every 4 weeks on Friday, from the
due date" rolled forward one week: web's `nextWeekdayOccurrence` and this crate's
`next_weekday_occurrence` never read `interval`, so every weekly custom pattern advanced weekly
on every client.

The rule now, the same in `types/repeating.ts` and here: a later selected weekday in the same
week comes next; past the last one, the series jumps `interval` weeks and takes the first
selected weekday of that week. Weeks start on Sunday, the order of web's `WEEKDAYS`. With an
interval of 1 this is exactly the old answer, so every existing weekly series is unchanged; only
patterns with an interval above 1 move. `repeating.json` locks it (the `AITD-547` cases in
`customProgressions`, `completions` and `zonedProgressions`).

### D3 — "Same weekday of the month" drops the time of day

**Reproduced deliberately — on the person's calendar** (web too, since AWTD-1063).

Both web and Swift build this date from the first of the target month, which is midnight, and then
add days — so a task due at 10am on the third Tuesday rolls over to midnight on the next third
Tuesday. Same reasoning D2 had while it was open: fixing it means
changing it here and re-pinning every client, and until then matching matters more.

Whose midnight, though, is D1's question. Web's is UTC midnight, which in California is Monday
evening — a "third Tuesday" task shown on a Monday. Swift's was local midnight, the Tuesday the
person chose. This crate takes the midnight of the zone it steps in (D1): UTC for an all-day task,
the person's zone for a timed one.

`same_date` monthly patterns are unaffected — they keep their time.

### D4 — web's custom-pattern path depends on the server's timezone

**Closed 2026-10-03 (AWTD-1063).** Web's calculator no longer reads the machine's zone: every
step is taken in the zone the request names, as here, and the progression cases pass under any
`TZ` (web runs its tests under UTC, Tokyo, Los Angeles and Lord Howe). What follows is the history.

**This crate is UTC.** The fixture is generated with `TZ=UTC` so it records one defined behaviour.

Web's *simple* patterns use `setUTC*`, but its *custom* patterns use local date methods —
`setMonth`, `getDay`, `new Date(year, month, 1)`. Measured on a machine at UTC-8, "the third
Tuesday of the month" comes back as `2024-02-20T08:00:00Z`: local midnight, not UTC midnight. The
same input on a UTC machine gives `2024-02-20T00:00:00Z`.

So the result of a custom rollover depends on where the code runs. Two users completing the same
task from clients in different zones get instants eight hours apart, and for an all-day task the
displayed date can differ by a day. It also means the answer changes if the server moves.

Weekly patterns happen to be unaffected — they advance by whole days from an anchor, and the
weekday of a UTC instant is the same in any zone that does not shift it across midnight — but that
is luck, not design.

Closing it means moving web's custom path onto UTC methods, with the progression tests re-run under
a non-UTC `TZ`. Until then this crate matches the UTC answer, which is what web produces when
deployed in UTC.

### D5 — "this date does not exist next period" has two answers on web

**This crate matches web case by case**, which means it clamps in exactly one place and overflows
everywhere else. The fixture is what forced that: each of these was found by the generated cases
disagreeing with a port that clamped consistently.

| Step | Web | Example | Apple | Here |
|---|---|---|---|---|
| Simple monthly | **clamps**, with an explicit `setUTCDate(0)` | Jan 31 → **Feb 29** | clamps | clamps |
| Simple yearly | overflows (`setUTCFullYear`) | Feb 29 2024 → **Mar 1 2025** | clamps | overflows |
| Custom monthly, same date | overflows (`setMonth`) | Jan 31 → **Mar 2** | clamps | overflows |
| Custom monthly, same weekday | overflows, then searches that month | 5th Sunday from Dec 29 → **Feb 2** | clamps | overflows |

The custom monthly row is the one worth staring at. A task set to repeat on the **31st of every
month skips February entirely** and lands on March 2nd, because JavaScript rolls the overflow
forward rather than clamping. A user who set "the 31st" reasonably expects the end of February, and
that is what web's own *simple* monthly step would give them — the same product question, answered
two ways a few files apart.

Clamping is very likely right in all four rows: an anniversary on February 29th belongs on February
28th, and a monthly task on the 31st belongs on the last day of the month. But changing any of them
in one app alone would make the same task land on a different date depending on which app the user
completed it in, which is worse than the inconsistency. It changes here first, then each client
re-pins.

Evidence: the web half is **measured** — `contracts/fixtures/repeating.json` holds the answers web's
own calculator gave. The Apple column records the
pre-2026-09-28 Swift calculator (`RepeatingTaskHandler.swift`, now a facade over this crate), which used `Calendar.date(byAdding:)`; Foundation clamps an invalid
result to the last valid day. Worth confirming on a device before the cross-repo fix, since the
point of that fix is to make three clients agree.

### Stored patterns web read differently (closed toward this crate, AWTD-1063)

Moving web onto this crate's arithmetic surfaced five readings of a malformed or partial stored
pattern where web's old TypeScript and this crate disagreed. None is reachable from web's editor;
an API or MCP write can store them. Web now answers as this crate does (it is what iOS runs), and
`repeating.json` locks each:

| Stored | Old web | Here (and web now) |
|---|---|---|
| `endAfterOccurrences: 0` | ignored (falsy): repeats forever | ends at the next completion |
| custom yearly `month`/`day` from an anchor on a day the target month lacks (e.g. 31 Jan → "10 Feb") | `setMonth` overflowed first, then `setDate`: **10 March** | 10 February |
| custom monthly `same_date` with no `monthDay` | invalid: series ended | steps a month (the day was never read) |
| custom pattern with no `interval` | Invalid Date written | series ends |
| custom `interval` < 1 | invalid: series ended | **days**: steps that many days (0 = same date, the series never advances); **months** < 0: ends |

One reading every client shares is a live bug, not a divergence: a custom `months` pattern with
no `monthRepeatType` (`{ unit: "months", interval: 6 }`, ten such tasks in production on
2026-10-03, none written by web's editor) **ends the series at its next completion** on web, iOS
and here alike. Reading it as `same_date` is the likely fix; it is a rule change for every client,
so it is recorded (`repeating.json` locks today's answer) rather than made here.

The last row of the table is the one answer here worth changing: an interval of 0 days re-opens the task on
the same date forever. Which way to fix it (end the series, or read it as 1) is a product decision
for every client at once; until then web matches.

### Settled behaviour (no divergence)

- **"Until date" is inclusive and compared by date, not instant.** "Repeat until Dec 15" means an
  occurrence on Dec 15 still runs.
- **"Never" outranks a stale limit.** An end condition of `never` does not terminate even when
  `end_after_occurrences` or `end_until_date` still hold values from an earlier edit.
- **Month-end clamping.** January 31st plus a month is the last day February has, never March 2nd.
- **The due time survives both repeat modes.** Completing a 9am task at 11pm reschedules it to 9am;
  the completion-anchored mode moves the date, not the time.
- **All-day tasks are UTC midnight** and must stay there through a rollover.

---

## 2. Keyboard shortcuts

Canonical: `astrid_rules::keyboard` (`ALL`), asked through the rules door's `shortcut`.
Locked by: `contracts/fixtures/shortcuts.json`, generated here from that table since ADEV-1799,
including whether a key needs a selected task.

The scheme is bare-key and modifier-less, so muscle memory transfers between platforms. 27 keys
across 24 actions: Delete and Backspace share one, and `j`/down and `k`/up alias.

- **Ctrl-accelerators are additive and are not in this table.** `Ctrl+K` for the palette, `Ctrl+1..9`
  for list jumps, `Ctrl+N`, `Ctrl+Z`, `Ctrl+,` are Windows conventions layered on top. A bare key
  from the shared set must never be shadowed by one.
- **Arrow keys resolve under either name.** The table stores them as glyphs, the way web and Mac
  write them; the core also accepts `ArrowUp` and friends so a Windows `VirtualKey` needs no
  translation before asking.
- **The guard is half the contract.** Shortcuts do not fire while a text field or editor has focus,
  or while a modal is open. A key that fires under a dialog navigates the user away from what they
  were doing.

---

## 3. The session credential

Canonical: `astrid_core::auth::session_cookie`, ported with its tests from
`astrid-ios/Astrid App/Core/Authentication/SessionCookie.swift`.

Secure storage holds a whole `Cookie` request header, not a bare token, and the server returns a
bare JWT when it renews a session. The renewed value is swapped **inside** the stored header:

- Keep whichever cookie name is already stored. Production uses the `__Secure-` prefix and
  development does not; the server accepts either.
- Keep the other cookies. The CSRF cookie travels here too, and dropping it breaks the next write
  rather than the next read — a far more confusing failure than an outright sign-out.
- Split on the first `=` only. Base64url padding puts `=` inside the value, and splitting on every
  one truncates the token silently.
- Never store a bare token. It would be sent as a nameless `Cookie` header, the server would find no
  session, and the user would be signed out on the very launch meant to keep them signed in.
- **On first sign-in there is nothing stored to learn the name from**, and the two names are not
  interchangeable. The exchange response therefore states `sessionCookieName`, and
  `replacing_token_named` uses it. Assuming the production name against a dev server — or the
  reverse — signs in successfully and then reads as signed out on the very next request.
- **A cache belongs to one person** (ADEV-1260). An expired session keeps the cache and journal, so
  the same person signing back in loses nothing. When somebody else is recorded, both are wiped
  first. A `local_…` person signing in to an account keeps their work. A pass that finds a session
  the core has not seen asks `/users/me` whose it is before it sends anything. A shell that signs in
  without `completeSignIn` names the person with `seedCache { currentUser }` before it syncs, and
  drops its own per-person state when the answer says `replaced`.

---

## 4. Desktop hand-off sign-in

A wire protocol, not a shared rule: web's server defines it, in `astrid-web/lib/auth/desktop-handoff.ts`
and the two routes it serves. Here: the client half, `astrid_core::auth::desktop_handoff`.

The app cannot host the sign-in page, so it opens the system browser at `/auth/desktop`, the user
signs in with whatever the web already supports, and the browser returns a one-time code through
`astrid://auth/callback`.

**Any local program can register the same URL scheme.** That single fact produces every rule here,
and both halves enforce them independently:

| Rule | Server | Here |
|---|---|---|
| S256 only; `plain` is refused | `validateGrantRequest` | `CODE_CHALLENGE_METHOD`, no other path |
| The redirect URI is a per-client constant, never read from a request | `DesktopClient.redirectUri` | `CALLBACK_HOST` + `CALLBACK_PATH` |
| `state` is compared before the code is used | echoed, not trusted | `parse_callback` refuses on mismatch **and on absence** |
| A code is single-use and dies in five minutes | conditional-write claim | — |
| A wrong verifier burns the code | claim precedes verification | — |
| The verifier never leaves the client | — | only its SHA-256 is ever sent |

Two details worth keeping straight, because both are easy to get wrong in a way that only fails
against a live server:

- **The challenge hashes the verifier's ASCII bytes**, not the entropy the verifier was encoded
  from. RFC 7636 §4.2. The test locks the published Appendix B vector.
- **`astrid://auth/callback` parses as host `auth`, path `/callback`.** Both are checked, so
  `astrid://task/123` — a real activation this app receives — cannot be mistaken for a sign-in.

The state comparison is not constant-time and does not need to be: `state` binds a callback to the
flow that started it, and it travels in the same URL as the code anyway. The secret is the verifier.

**White label (AWTD2-95).** The scheme and the client id are the shell's to name, in the JSON
`Config` it already hands the core: `urlScheme` (without `://`; `astrid` when absent) and
`handoffClientId` (the platform's registered id — `windows`, `android`, … — when absent). Blank
values fall back the same way, so a shell that says nothing is Astrid byte for byte. The server's
side of the same choice is `BRAND.appUrlScheme` and its `DesktopClient` registry: a partner build
must register the same scheme with its OS and the same id with its server.

**The app's build (`appVersion`, ADEV-938).** The shell may name its build in `Config`; the core
sends it as `x-app-version` on every request. It is the build that identifies a release: iOS and
Mac use `CFBundleVersion`, Android `versionCode`, Windows its package version. Absent or blank,
the header is left out, never sent empty. The server keeps at most 40 characters of
`[A-Za-z0-9_.+()- ]` and ignores anything else (`normalizeAppVersion`, astrid-web
`lib/analytics-events.ts`), so a shell passes its build as is.

**The server is the shell's to name, and it is required (AWTD-1627).** A start config without
`baseUrl` (absent or `null`) fails with `CONFIG_BASE_URL_REQUIRED` at the head of the error's text,
in every build. The core carries no server of its own, so a white-label binary holds no Astrid
address for its API and fails loudly rather than reaching Astrid. **Always pass your brand's
server.** Every shell's app already did before the default was deleted: Android (`Brand.baseUrl`),
iOS / Mac (`Constants.API.baseURL`, required since AITD-651) and Windows (`ServerOrigin`, required
since AWTD2-192). Shell *tests* that start a core without one fail on their next pin bump, by
design; name a server that is never reached, as Windows' `https://nowhere.invalid`.

The `require-base-url` feature (`astrid-core`, passed through by `astrid-uniffi`) predates this and
no longer touches `baseUrl`. It now compiles out only the Markdown fallback origin below, the last
Astrid address in the binary, and is kept so a shell that turned it on goes on building.

**A relative link opens on the reader's server (AWTD-1630).** Markdown's relative links
(`/lists/…`, `/u/…`, an id's `/t/…`) resolve against an origin the caller passes in, never a
constant: `markdown::render(text, origin)`, and `LinkContext::origin` for
`render_with_identifiers`. The App passes its own `Config.base_url`, so a partner build's link opens
the partner's site. The markdown fixture carries each case's `origin`, with cases on a partner's
server. The rules door's `renderMarkdown` takes `origin`: **pass your server.** A request without
one resolves on astrid.cc (`rules::UNNAMED_ORIGIN`), so iOS and Android, which do not pass it yet,
draw what they always drew. In a `require-base-url` build it stays relative. That build carries no
`astrid.cc` literal at all (a release `astrid-uniffi --features require-base-url` dylib: 0 matches;
2 without the feature).

---

## 5. List permissions

Canonical: **this crate's `listAccess`** (astrid-web ADEV-304, 2026-11-26). Web has no
permission rule of its own any more: `lib/list-permissions.ts` keeps its function names and asks
this crate, through the WebAssembly build on its server and the browser build in its client, and
refuses whatever this crate cannot answer. The fixture is **core-first**: generated here by
`cargo xtask gen-core-contracts` from `crates/xtask/src/permissions_cases.json` (each case's list
and the answers a person wrote down; generation fails when the rule answers otherwise) and copied
by web (`scripts/build-astrid-rules.sh`). A behaviour change starts here: change the rule and the
case's `expect` together, regenerate, then re-pin web.
Apple: asks this crate (`rules` → `listAccess`) since 2026-09-28.
Here: `astrid_core::permissions`, locked by `contracts/fixtures/permissions.json`.

The cases and their expectations were carried over unchanged from web's last export of
`lib/list-permissions.ts`, so the history below ("follows web") describes how the answers were
settled, not who decides them now.

Precedence is the part worth stating, because it is invisible from any single predicate: ownership
beats an admin membership, an admin membership beats a plain one, and **any** membership beats the
public-viewer fallback. That last step is what stops a real collaborator on a public list being
silently downgraded to read-only.

Two answers surprise people, and both are deliberate on web:

- **A viewer may edit their own task on a public *collaborative* list**, and a **member may not edit
  someone else's**. Authorship, not role, decides on that one list type. Copy-only lists are the
  other way round: role decides and authorship is irrelevant.
- **Ownership is `ownerId` OR the `owner` relation.** Payloads exist that carry the relation and a
  different id; a client comparing only `ownerId` locks the real owner out of their own list.

**Whether somebody may change a task is asked with the list's project joined** (ADEV-1507). A
project's owner and members edit the tasks on its lists with no seat of their own there, and the
list model carries only `projectId`. So `applySelection` and the copy control (`rows::copy_only`)
ask with `permissions::access_in`, which finds the project among the cached ones; the stateless
`rows` and `copyOnly` take them as `projects`, and a caller that sends none gets the answer it got
before. One question is deliberately left without the join, because the server decides it by the
list's own seats: moving a list between projects (D68).
**Managing a list's people is asked with the join** (ADEV-1579), because the server's member routes
are: see *The people in a project*, below. **So are its settings** (ADEV-1625), its default view
included, since `PUT /api/v1/lists/{id}` loads the project too (web ADEV-1580): a project's owner
and admins change them with no seat on the list. Deleting a list stays with its owner.
**Adding a task is asked with the join too** (ADEV-1514, once the server accepted it in web
ADEV-1508): `composer`, which takes `projects` the same way, the rows' `canAddTasks`, and
`publicList`'s `canAddTask`. A read-only seat with no project role is still not offered it.
The status-list cascade is not joined either: a task on a board sits on its column as well as its
list, so a read-only seat would edit the task through the column.

### D6 — the Swift port resolves roles more strictly than web

**Resolved 2026-09-28: the Apple apps ask this crate** (`rules` → `listAccess`), so all three
clients answer as web does. Kept for the history below.

**This crate follows web. The divergence was on the Apple side, and it cost real users access.**

`TaskList.role(for:)` matches membership rows with `$0.role == "admin"` and `$0.role == "member"`,
exactly and case-sensitively, and matches the member only on `userId`. Web lowercases the role,
treats presence in `listMembers` as membership whatever the role says, and also matches on the
nested `user.id`.

| Membership row | Web | Apple | Here |
|---|---|---|---|
| `role: "admin"` | admin | admin | admin |
| `role: "ADMIN"` | admin | **none**, or viewer on a public list | admin |
| `role: "MEMBER"` | member | **none**, or viewer on a public list | member |
| unrecognised or empty role | member | **none**, or viewer on a public list | member |
| stale `userId`, correct `user.id` | member | **none** | member |

The uppercase rows are not hypothetical: `app/api/v1/lists` created members as `'MEMBER'`, which is
why web was changed to lowercase in the first place (astrid-web task e2803305). Every user added
through that path is, on Apple, either locked out of a private list or silently demoted to a viewer
on a public one — able to see the list and unable to do anything with it, with no error explaining
why.

Evidence: the web column is **measured** — it is what `contracts/fixtures/permissions.json` records
from running `lib/list-permissions.ts`. The Apple column is **read** from `TaskList.swift`; it
should be confirmed against a device before the fix, since the point of the fix is to make three
clients agree. Worth a task in the iOS queue.

### The role a client cannot compute

Web derives a role from three more places, and **none of their fields exist on `V1List`**, the shape
a client receives from `/api/v1/lists`:

| Source | Fields it needs |
|---|---|
| Project owner (as **admin**, never owner) or project member (cascades to every list in the project) | `project.ownerId`, `project.members` |
| Sibling membership on a **status** list (a board column) | `project.lists[].listMembers`, `listType` |
| Legacy denormalised `admins` / `members` arrays | `admins`, `members` |

**This crate now resolves all three when it is given them** (AWTD-1061, 2026-10-03): `ListAccess`
takes optional `listType`, `project { ownerId, members[], lists[].listMembers[] }`, `admins` and
`members`, and `contracts/fixtures/permissions.json` locks every branch and its precedence as web
runs it — list ownership, then an admin membership, then `admins`, then any membership, then
`members`, then the project, then the public viewer fallback. astrid-web's server is the caller
that sends these fields: its list permissions decide through this crate with the project loaded.

**Where a list role and a project role meet, the higher one wins** (Jon, 2026-10-04). A plain
list member — a `listMembers` row of any non-admin role, or the legacy `members` array — who owns
or administers the project is an **admin** of the list. The project's ceiling is admin, never
owner, so that person still cannot delete a list somebody else owns. A plain project member gains
nothing over a plain list membership, and a list owner or list admin is never lowered.

| On the list | On the project | Role on the list |
|---|---|---|
| owner | anything | owner |
| admin (row or `admins`) | anything | admin |
| plain member (row or `members`) | owner | **admin** (was member until 2026-10-04) |
| plain member (row or `members`) | admin | **admin** (was member until 2026-10-04) |
| plain member (row or `members`) | member, or status-list cascade | member |
| none | owner or admin | admin |
| none | member, or status-list cascade | member |

Until that decision the list membership was consulted first and its answer returned, so such a
person was only a **member** of the list; web and this crate changed together and the fixture
records the new answer.

**A client still cannot.** The fields are not on the wire, so a list reached purely through
project membership arrives with the user in none of its `listMembers`, and a client computing a
role locally sees **no access at all** — for a list the server was happy to return. The visible
effect is a list that renders as read-only, or whose controls are all disabled, for someone who is
a full collaborator on the board. A client that sends none of the new fields gets exactly the
answers it got before.

Closing that is a wire change, not a rules change: either `/api/v1/lists` gains a resolved `role`
for the requesting user — the cleaner answer, since the server has already decided the list is
visible — or the project relations join the payload, which this crate can now read as-is.

---

## 6. List filtering and sorting

Canonical: this crate's [`astrid_core::filters`] (ADEV-1798; it was `astrid-web`'s list view);
shared on Apple by `astrid-ios/Astrid App/Core/Filters/ListTaskFiltering.swift`, which iOS and Mac
both call. **Fixture-locked since 2026-10-03** by `contracts/fixtures/filters.json` (the due-date
filter, the completion filter with every window kind, and the sort), `manual-order.json` and
`my-tasks.json`, generated here by `cargo xtask gen-core-contracts` from web's last export of each.
Nothing in them is disputed: web adopted iOS's answers to D7, D25 and D33–D36 (AWTD-1583).

The governing rule on all three clients is that **an unrecognised filter value keeps everything**.
These values are stored on the server and synced between clients, so a build from six months ago
will meet values it has never heard of, and treating one as "matches nothing" empties somebody's
list on their screen for no visible reason.

### ADEV-1742 — "Assigned by" reads who gave the task, not who created it

`filterAssignedBy` read the creator, so "Not me" missed a task the reader made and an agent handed
back. It now reads `Task::giver_id`: `assignedBy` when the server sent it, else the creator.

- **Taking a task is not giving it.** When the assigner is the assignee, the creator is still the
  giver. So "I've Assigned" (assigned by me, to somebody else) keeps a task an agent picked up.
- **A shell that hands the rules door its own tasks must ask the server for `assignedBy`**
  (`?include=assignedBy`). Without it the filter reads the creator, as before.
- Reassigning a task here clears the cached `assignedBy` until the server names the new one.
- Who assigned a task is not a cache column, so `rowsForList` reads whole tasks while this filter is
  on.

Fixture: the core-first `contracts/fixtures/assigned-by-filter.json`. Web's `applyVirtualListFilter`
still reads the creator until it follows.

### D7 — an unrecognised due-date filter hides undated tasks

**Closed 2026-11-12: astrid-web now answers as iOS and this crate do** (AWTD-1583): an unknown due-date filter keeps dated tasks and drops undated ones. `filters.json` no longer disputes it. The paragraphs below are the history.

iOS answers a task with **no due date** before it looks at the filter value:

```
guard let dueDateTime = task.dueDateTime else { return filter == "no_date" }
```

So for a value it does not recognise, dated tasks are kept (the `default:` arm returns true) and
undated ones are dropped. The rule holds for every other filter and fails for this one.

**Measured 2026-10-03, web does not do this**: `applyDateFilter`'s `default` keeps every task,
dated or not (`filters.json`, disputed under D7). Under the follow-iOS rule this crate keeps iOS's
answer, so the paragraph below now describes an iOS-and-core behaviour that web does not share.

- **Where it bites:** a client older than a due-date filter value the server has learned shows a
  list with every undated task missing. Undated tasks are the majority in most lists.
- **This crate follows iOS**, reproduced deliberately with a test that says so.
- **The fix is one line on iOS and here**: answer the undated case inside the `match`, so an
  unknown filter falls through to "keep it" like everything else — which is what web already does.

### D8 — the two Apple clients order the assignee picker differently

**Resolved on the Mac (AITD-401):** `MacAssigneeOptions.build` now calls the shared
`AssigneeOptions.build` with the agent roster and adds its unassigned row, so both Apple
clients answer as this crate does. Kept for the history.

iOS (`AssigneeOptions.build`) sorts **agents first, then you, then everyone by name**, and offers no
unassigned row — its picker adds one in the view. The Mac (`MacAssigneeOptions.build`) offers
**"no one" first, then you, then everyone by name**, and has no agents at all: its picker predates
agents being assignable, so an account's agents cannot be chosen from the Mac detail pane.

- **Where it bites:** the same task, opened on an iPhone and on a Mac, offers a different set of
  people in a different order. On the Mac an AI agent cannot be assigned from the detail pane at
  all, though a task already held by one displays correctly.
- **This crate takes iOS's ordering and the Mac's unassigned row.** iOS's is the one written
  deliberately to stop surfaces drifting (task 1484ea4a), and unassigned is a real choice — a
  picker that cannot express it cannot take a task off somebody. One function,
  `astrid_core::rows::assignee::options`, answers for every surface.
- **The fix is on the Mac**: build its options from the same rule, which is one call once the agent
  roster is available to it.

### D9 — auto-link duplicates a list on Apple when the list cannot reach the server

Apple's auto-link creates the Astrid counterpart of a remote list by awaiting
`ListService.createList`. Offline that returns a temporary id, Apple skips the link with a message,
and — crucially — filters temporary ids out of the lists that may be *adopted* on the next pass. So
the next pass sees no list of that name, creates another, and does so again every five minutes
until the connection comes back.

- **Where it bites:** somebody who turns on an all-lists mode on a train ends up with several lists
  called "Groceries", one per pass, and has to delete them by hand.
- **This crate lets a pending list be adopted.** A list still carrying a temporary id stays in the
  adoptable set, so the next pass adopts the one already made rather than making another; it is
  still refused as a *link* target, for the reason Apple refuses it — a link attached to an id
  about to change is a link to nothing. `AutoLinkReport::waiting_to_be_created` counts them.
- **Why diverge here at all**, when the rule is to port faithfully: the module's own documentation
  says duplicating somebody's list "is not a small bug — it duplicates somebody's list on every
  pass until they notice", and reproducing it would mean shipping that on purpose. The planner's
  own adoption rules already express the fix; only Apple's temp-id filter stands in the way.
- **The fix on Apple** is the same one-line change: keep temporary ids in the adoptable set and
  refuse them only at the link step.

---

## 7. Adding a contract

1. Write the rule here, test-first. If a client already has one, its tests are the specification.
2. Add its cases to `crates/xtask/src/core_contracts.rs`, each with the `expect` a person wrote down,
   and its name to `CORE_OWNED`; then `cargo xtask gen-core-contracts`. If the fixture is still
   generated in astrid-web, move its generator here in the same change, with the same file name and
   keys, because every client's tests read them.
3. Add or update its row in [`contracts/README.md`](../contracts/README.md).
4. Each client re-pins, astrid-web included, and deletes its copy of the rule. Bumping astrid-ios's
   pin covers both iOS and Mac.
5. Add a row to the contracts table in astrid-ios `ASTRID.md` §8.

Something web's server sends is the wire, not a rule: it changes in astrid-web first, is deployed,
and its wire fixture is regenerated there and copied here.

If the clients cannot be aligned in one change, write the divergence down here — with which
behaviour this crate follows and what it would take to close it. An undocumented divergence becomes
a bug report from a confused user.

---

## 8. The Waiting lane (core-first, Jon 2026-11-12)

Canonical: `astrid_rules::waiting` and `astrid_rules::board::{preset_states, available_presets,
add_preset_state}`. Fixture: `contracts/fixtures/waiting.json`, generated here by
`cargo xtask gen-core-contracts` (contracts/README.md "Core-first fixtures"). **Web mirrors these
rules; nobody else spells them** — not fixall, not an agent script, not a shell.

- **R1.** A task may be in Waiting only while it has a wait condition: a due date strictly in the
  future, or an incomplete blocker. Nothing else counts.
- **R2.** Entering Waiting needs a condition, supplied in the write or already on the task;
  without one the write is refused with `WAITING_NEEDS_CONDITION` (the server's code too; a shell
  shows the date / task picker). Entering clears the assignee unless the mover keeps it. A task
  already in Waiting is not entering: an edit that removes its last condition wakes it.
- **R3.** A Waiting task wakes to Ready when every blocker is complete and its date has come,
  keeping its assignee; with no condition at all (legacy) it goes to Inbox, keeping its assignee.
- **R4.** Waiting on a person is Inbox assigned to that person (`handBack`), never Waiting.
- **R5.** A Ready task with a future date moves to Waiting, unassigned (`settle`, which also runs
  R3 — the one function a scheduled job calls per task).
- **R6.** Finished work awaiting its deploy stays in Doing. No rule here: `settle` leaves Doing alone.
- **R7.** Optional preset columns a board can add, none shown by default: `testing` / "Testing" /
  "Deploying, in canary, or in an experiment." A task in it is not Waiting and needs no wait
  condition. A second preset, `results` / "Pending results" (ADEV-274, D74), is the exception: it
  has rules of its own (`astrid_rules::results`), so "needs no wait condition" is true of
  `testing` only.
- **R8 — handoff (AWTD-1686).** One step files the other half of a task on another list and makes
  the source wait for it (`waitingHandoff`). The half is born in Ready with the source as its
  origin; the source enters Waiting with the half as its blocker, unassigned as any entry is (R2),
  and the plan names its holder (`returnAssigneeId`), which the server remembers. When the source
  leaves Waiting by rule with nobody assigned, `waitingSettle` / `waitingWrite` — given the
  remembered `returnAssigneeId` — answer `assignee: "return"` with that id, so it wakes to Ready in
  the queue of the agent or person who handed it off. Somebody assigned during the wait wins. A
  plain move into Waiting remembers nobody and still unassigns. A finished source is refused with
  `HANDOFF_SOURCE_DONE`. Remembering and creating the half are the server's (astrid-web `POST
  /api/v1/tasks/{id}/handoff`); a native client sees the result as ordinary task updates.
- **R10 — an edit that adds a condition (ADEV-1445).** A task on a project board, open and in Inbox
  or Ready, enters Waiting when an edit changes its due date to a future one or adds an open
  blocker (`waitingWrite` with `change.onBoard: true`). The assignee is kept, except that a Ready
  task given only a blocker is unassigned (R2, as before). Doing, Testing, Results and custom
  columns stay put; a lane named in the same write wins. Not for creation or a repeating rollover.
  The server applies it; a native client sees the result as an ordinary task update.

**"Due to start"** is ported from astrid-web `lib/ready-queue-scope.ts` `isDueToStart`: no
readable date is due now, a date is due once `due <= now`. All-day dates are stored at midnight
UTC, so an all-day task wakes at the start of its (UTC) day, and an all-day date for today is no
longer a wait condition once that day has begun.

**The doors.** Rules door (`run_json`, the wasm `runJson`): `waitingWrite`, `waitingWake`,
`waitingSettle`, `handBack`, `waitingHandoff`, `boardPresets`. App door (dispatch): `moveTaskToColumn`,
`setTaskStatus`, `dropBoardCard`, `addBoardCard` and `setTaskStatusRole` take the optional
`dueDateTime`, `isAllDay`, `waitOnTaskId` and `keepAssignee` (`app::command::WaitOptions`), and
`updateTask` reads `keepAssignee` beside its changes, and `createTask` with
`statusRole: "waiting"` takes `waitOnTaskId` and `keepAssignee` beside its own `dueDateTime` (a new
task has no blockers, so it needs one of the two, and is born unassigned unless kept); each refuses with
`{ kind: "refused", code: "WAITING_NEEDS_CONDITION" }` before writing anything. A server refusal
that carries a `code` in its body now reaches the shell as `Failure.code` too.

**Where this crate decides on its own cache.** Dispatch checks a blocker's completion against
this machine's cache; a blocker the cache does not hold counts as **incomplete** (the server
named it, and it answers the same refusal if that is wrong). Wake-on-blocker-completion and the
scheduled `settle` are the server's job; a native client sees their result as ordinary task
updates.

## D10 — A list's *When* default without a *When Time* stamps the creation instant on web

**This crate stores the calendar day.** `astrid_core::services::list_defaults`.

A list can default its new tasks to *today*, *tomorrow* or *next week* (`defaultDueDate`) and to
a time of day (`defaultDueTime`, or `null` for all day). When the date default is set and the
time default is absent, web's `applyListDefaults` takes `parseRelativeDate("today")`, which is
`new Date()` — the moment the task was created, 14:37 and all — and leaves `isAllDay` false. A
"due today" default produces a task due at whatever time it was added.

Here that task is **all-day on the reader's calendar day**, stored the way all-day dates are
stored (`date::all_day_instant`), which is what the setting says and what the task that filed
this asked for. The web should do the same; until it does, the two clients disagree only in
this one corner, and only about the time of day of a task the person never gave a time.

## D11 — Smart parsing: closed 2026-09-11

Canonical: this crate's `parse::smart` and its words, `crates/astrid-rules/src/parse/smart_keywords.json`
(ADEV-1800; it was web's `parseTaskInput` and `lib/i18n/nlp-keywords.ts`). `smart.json` is generated
here from both, and a change to a word or to a reading starts here.

**This crate now reads what web reads.** `astrid_core::parse::smart`, applied in the `createTask`
command when the title came from the quick-add box and the account's `smartTaskCreationEnabled`
is on, ports `parseTaskInput` (`lib/task-manager-utils.ts`) in the web's order: `#list` tags,
"weekly mon and wed", "daily" / "every month", "tomorrow" / "next week" / a weekday, and
"urgent" / "high priority" — in all twelve languages. `contracts/fixtures/smart.json` carries the
words and the answers for 220 inputs under a pinned clock, and `tests/smart_contract.rs` replays
them.

Two things were found on the way and are reproduced faithfully rather than fixed here: "low
priority" strips the words and sets **no** priority, because the web reads `priority || undefined`
and zero is falsy; and "Daily Mail subscription" becomes "Mail subscription", repeating daily,
because a keyword is matched wherever it sits on a word boundary. A change to either is made here
first, then each client re-pins.

### D12 — a date word is a calendar day here and an instant on web

**Resolved on Apple 2026-09-28:** the Apple apps parse through this crate (`rules` →
`smartParse`) and store the day at UTC midnight. Their English-only Swift parser stored local
midnight, which east of UTC is the previous UTC day — "tomorrow" typed in Paris landed on today.

The web's `parseRelativeDate("tomorrow")` is `new Date()` plus a day — 14:37 tomorrow, if that is
when the task was typed — and the task is not all-day. Here the same word gives **tomorrow as an
all-day task**, stored the way every all-day date is (`date::all_day_instant`), for the reason
D10 gives about list defaults: the person said a day, not a time. The fixture compares the
calendar day, which the two agree on.

### D13 — "assign to" and "for" are not read here

The web's last step strips `(assign to|assigned to|for) <word>` from the title and assigns the
task to the signed-in user if the word contains "jon" — a stub, as its comment says. It also
turns "Buy flowers for mum" into "Buy flowers". This crate leaves the phrase in the title and
assigns nobody. Porting a stub that eats "for mum" would be worse than the gap; the driver leaves
such inputs out of the fixture so the divergence is this paragraph and not a failing test.

### D14 — a list without a picture draws nothing here, a default icon on web

The web resolves a list's picture as `imageUrl || coverImageUrl || a default icon hashed from
the list id` (`lib/default-images.ts`), and draws the result over the list and as the sidebar's
mark. This client draws the picture beside the list's name only when the list has one, and its
sidebar keeps the colour discs. The stored value is the same on both — a chosen picture set here
shows on the web and the other way round (task 3a913e52) — so the divergence is what an absent
picture looks like, not what a present one is.

### D15 — the copy control is for a public list the reader cannot edit, not every public list

The web draws its copy control in place of the checkbox on any task in a PUBLIC list
(`lib/public-list-utils.ts` `shouldShowCopyButton`), owners included, and copies with no target,
so the copy lands with the person. This client draws it only when the ported permission rule
(`permissions::can_edit_task`) says the reader may not edit that task: a passer-by on a public
list, or, on a collaborative one, a task somebody else wrote. The owner, the admins and the
members keep their checkboxes, since they can complete. The copy itself is the same request
with no target (task f6bc59e8).

### D16 — full screen is never offered on a board card here; the web now offers it

`PRODUCT_CONTRACT.md` §3 says full-screen task detail is **never offered on the inline/board
panel**, which is deliberately a peek. The web's own code has since opted board cards in (its
task 52bf1efb: "a board card's details are the only way to read a task on the board, so they
need the escape hatch most"), leaving the contract and the web apart. This client follows the
contract, as task 1927c2e7 asked: the expand control is drawn on the side pane only, and a card
that takes the detail ends full screen. If the contract is amended to match the web, the change
here is `ShellViewModel.CanEnterFullScreen` and the pane's place inside the card's slot.

### D17 — after a drag, tasks not on screen keep their place here; iOS puts them newest first

Every client sends the server a whole order and the server reconciles it (`lib/list-manual-order.ts`,
`sanitizeManualOrder`): unknown ids dropped, repeats collapsed, anything unnamed appended in
creation order. What differs is how each client fills in the tasks a drag did not touch — the
ones hidden by a filter or outside the page. iOS (`TaskListView.moveTask`) appends them newest
first. The web moves one task relative to another inside the existing arrangement. This client
(`astrid_core::manual_order::arranged`) leads with the rows as they came to rest, then the rest
of the existing arrangement in its old order, then anything never arranged by creation — the
same answer the server would produce from the same request, so the screen does not jump when
its answer lands. The stored result is the server's either way; only the offline redraw differs.

### D18 — the blocker picker searches this machine's cache; web searches the server

`TASK_BLOCKING_DEPENDENCIES.md` says the "Wait on a task…" picker uses
`GET /api/v1/search` and "does not filter client-side over loaded tasks", because a web picker
that filtered the page it had already loaded offered only what happened to be on screen (web task
`5df85b9f`). `Command::TaskBlockerCandidates` searches the cache instead, through
`services::search::search` — the same path `Command::SearchTasks` takes, because this core has no
server-search endpoint at all.

Two reasons this is a divergence rather than the same bug. It is not one: the cache is the whole
synced account, not a loaded page, and it uses the shared search grammar, so the result set is the
same one the server would rank differently. And it is what every search surface in this app already
does, so a picker that reached past it would be the only screen here whose results a train journey
changes.

What is genuinely lost is the server's permission filter *in the query*
(`listVisibilityWhere`). A task that synced to this machine before a share was revoked can still be
offered as a blocker; the write is then refused server-side, which is the right outcome reached
late rather than early. Growing a server-search path in the core would close it, and is its own
task rather than a detail of the Waiting on row (task 69a840a4).

### D19 — a dependency cycle is reported by the journal here, not by the picker

`TASK_BLOCKING_DEPENDENCIES.md` gives the picker a `cycleError` — "those tasks would end up
waiting for each other" — because web POSTs the link and reads the `409 dependency_cycle` in the
same click. `Command::AddTaskBlocker` cannot: the write is optimistic and journalled
(`services::dependency::add`), so it has already answered by the time the request goes, and the
`409` arrives in `outbox::handlers::add_task_blocker`, which dead-letters the entry.

So a client here has nothing to draw that copy from at pick time, and the Windows shell words its
one failure case — a refusal the core itself returns — as "could not wait on that task" instead
(`detail.waiting_on_error`).

This is very nearly unreachable rather than merely unreported: `pickable` already drops every id in
`dependentIds`, so the picker does not offer a task that would cycle. What remains is the race —
two devices adding opposite edges before either syncs — and a dead-lettered entry with the reason
on it, which is what every other refused write here also leaves behind. Saying it at the moment of
the pick would mean giving up the optimistic write, and blocking a task on a plane is worth more
than a message about a case the picker will not offer (task 69a840a4).

### D20 — a board column's add field is offered in Done here and on the Mac, never on web

`MacBoardView.addCardField(col)` puts an add field at the foot of **every** column, Done included,
and Windows copied that placement when it grew one (task 95c7a68f). Web does not:
`project-status-board.tsx` renders `isDoneColumn ? null : <form>`, so typing a new card straight
into Done is possible on two clients and not on the third.

The behaviour is deliberate on both sides rather than an oversight on one. A card typed into Done is
a thing somebody did and is recording afterwards — the commonest way a list gets an entry it never
had — and `dispatch::board::add_board_card` creates it and then completes it through
`TaskService::complete`, so a repeating card typed there rolls forward exactly as one dragged there
does. Web's reading is that a column meaning "finished" is a strange place to start something, and
its quick-add sits above the board instead.

Nothing in `ColumnCreate` decides this: the rule answers what a card in a column is made of, and
whether a column offers a field at all is each client's own layout. So this is a divergence to know
about rather than one to close — if it does close, it closes on web, by adding the field, not here
by taking it away.

### D21 — completing a repeating task counts the occurrence only on the web

**Server half closed (astrid-web AWTD-1035):** PUT `/api/v1/tasks/:id` accepts `occurrenceCount`
(a non-negative integer) when the same request does not make the server roll, and this crate's
`TaskService::complete` already sends it with the device-rolled due date. A client that rolls on
the device and does not send the count (the Apple apps' own write path, until they drive this
crate's services) still never ends an "after N times" series. What follows is the original entry.

The web completes by sending `completed: true`; the server then rolls the task forward itself
(`lib/repeating-task-handler.ts`) and increments `occurrenceCount`. Every other client — iOS, the
Mac, and this crate's `TaskService::complete` — rolls the task forward on the device and sends
the new due date with `completed: false`, so the server never runs its rollover, and the v1
update route does not read an `occurrenceCount` from the body. The count therefore never moves
for a completion made anywhere but the web.

- **Where it bites:** "end after N times" never ends for somebody who completes from a phone, a
  Mac or Windows; the series repeats forever.
- **This crate counts locally** (`repeating::completion` answers `RollForward` with the new
  count), so the cache is right until the next pull overwrites it with the server's.
- **The fix is on the server first:** accept `occurrenceCount` on the v1 update, or let clients
  send the completion itself (`completed: true` plus `localCompletionDate`) with an idempotency
  key so a retried delivery cannot roll a task twice. Then every client sends it.

### D22 — the Apple completion filter reads values this crate does not

**Resolved 2026-10-03 toward iOS** (Jon: on disagreement follow iOS). `filters::recently_completed::should_show_completed` / `should_show_open`
now read iOS's values (`RecentlyCompletedPresets.applyCompletionFilterWithWindow`, which is also
web's `shouldShowCompletedByFilter`): `completed` (only finished tasks), `incomplete` (only open
ones), `all`, and `default` (open plus recent completions in the window) — with `hide`, `show`,
absent and any unknown value read as `default`. The picker (`rows::filter_picks`, `COMPLETION`)
offers iOS's four in iOS's order: default / all / completed / incomplete (new keys
`filter.completion.completed` and `filter.completion.incomplete`; `filter.completion.hide` is
gone). Tests: `d22_completion_filter_reads_ios_values`, `d22_completion_picker_offers_ios_choices`,
`an_unrecognised_filter_mode_reads_as_default`.

Previously: Apple knew `completed` / `incomplete` and read `hide` or unknown as `default`; this
crate knew only `hide` and `default` and kept everything for any other value, so a list saved on a
Mac as "completed" showed everything on Windows. Reading an unknown value as `default` still never
empties a list: open tasks stay.

### D23 — a mention on the Mac is plain text

`MacAutocomplete.insert` writes `@label ` rather than the `@[Name](id)` reference iOS and this
crate (`parse::mentions::insert`) write, so a mention typed on the Mac is never a reference: no
pill, no notification.

### D24 — snooze moves a different field, by different amounts

**Resolved 2026-10-03 toward iOS** (Jon: on disagreement follow iOS). `SnoozeReminder` (`app::dispatch::reminders::snooze_reminder`) now does
what `ReminderPresenter.snoozeTask` does: it writes `dueDateTime` = now + the snooze, as a timed
task (`isAllDay: false`), and **leaves `reminderTime` untouched** — iOS never writes it when
snoozing. The choices are iOS's: 15 minutes, a day, a week (`reminders::SNOOZE_CHOICES`, from
`ReminderView`), and the notification action's hour is `reminders::NOTIFICATION_SNOOZE_MINUTES`.
iOS reschedules its local notification for the snoozed time; the core's equivalent is a
device-local snooze mark (cache metadata `reminder.snoozed.<id>`), so the in-app reminder comes
back at the later of `reminderTime` and the mark (`reminders::reminder_at`). Tests:
`d24_snooze_moves_the_due_date_as_ios_does`, `d24_a_snoozed_reminder_comes_back_at_the_snoozed_time`,
`d24_snooze_choices_are_ios`, `a_snooze_mark_moves_the_reminder_on_this_device`.

Previously this crate moved `reminderTime` by 10/30/60/1440 minutes — which the v1 task PUT
ignores, so that snooze never reached the server; the due date does.

### D25 — My Tasks on iOS is only what is assigned to you

**Closed 2026-11-12: astrid-web adopted this scope** (AWTD-1583). It now keeps only what is assigned to the reader (the nested assignee counts), is empty signed out, and ignores `filterAssignee`. `my-tasks.json` no longer disputes it.

**Resolved 2026-10-03 toward iOS** (Jon: on disagreement follow iOS). `filters::my_tasks::filter` keeps only tasks assigned to the reader (iOS's
`task.assigneeId == currentUserId`; the nested `assignee` stands in for a missing id). Unassigned
tasks — even ones the reader created — are out, and signed out it is empty. `filterAssignee` is
carried in the preferences for the round trip but never applied, because iOS's My Tasks does not
read it. Tests: `d25_my_tasks_is_assigned_to_the_reader_only`, `d25_my_tasks_ignores_filter_assignee`.
The Mac (`MacMyTasks.filter`) still includes unassigned tasks it created; it should take this.

### D26 — Apple's due-date quick picks cannot clear a date, and pick local midnight

**Resolved 2026-10-03 toward iOS** (Jon: on disagreement follow iOS). `rows::due_picks::DATE_OPTIONS` is iOS's four — Today, Tomorrow, In 3
days, Next week — with no "No due date" row (`DueDateQuickPicks.dateOptions`), and
`dueDateOptions` no longer returns a clearing row; clearing remains `dueDateTime: null` on an
edit. Test: `d26_due_date_quick_picks_are_ios_four` (and the `dueDateOptions` dispatch tests).

**Storage is unchanged, because iOS agrees with it.** iOS's all-day quick pick
(`InlineDatePicker.setQuickDate`) takes the reader's local calendar day and writes it at UTC
midnight, and `TaskService.updateTask` normalises any all-day date to UTC start of day — the same
value `due_picks::all_day_pick` stores. Nothing needed flagging; the "local midnight" in this
entry's title described the picker's arithmetic, not the stored value.

### D27 — priority labels are one step apart

**Resolved 2026-10-03 toward iOS** (Jon: on disagreement follow iOS). The priority filter picks (`rows::filter_picks`, `PRIORITY`) now label
3/2/1/0 as Highest / High / Medium / Low, under the keys iOS's filter sheet resolves:
`lists.highest_priority`, `lists.high_priority`, `lists.medium_priority`, `lists.low_priority`
(iOS `Localizable.strings`: "!!! Highest", "!! High", "! Medium", "○ Low"). The stored numbers
are unchanged. Test: `d27_priority_labels_are_ios_words`. A shell that resolved the old
`priority.*` keys for these picks needs the four new ones. (The search grammar's
`priority:high` = 3 is web's fixture-locked vocabulary and is untouched.)

### D28 — each Apple list picker applies half of "can a task be filed here"

**Resolved 2026-10-03 toward iOS** (Jon: on disagreement follow iOS). `rows::list_picks::is_destination` now refuses only virtual lists, as
iOS's `InlineListsPicker` does; board-status lists and labels are offered. `ListService::destinations`
asks the same function, so there is one rule. Tests: `d28_list_picker_excludes_virtual_lists_only`,
`virtual_lists_are_not_offered_as_destinations`. The Mac's `MacListPicker` (excludes only status
lists) should take this.

**Amended 2026-10-18 (AITD-506):** a GitHub **milestone** or **iteration** list is not offered
either. The server refuses joining or leaving one (`github_milestone_read_only`,
`github_iteration_read_only`), so the row could only fail; a task's iteration changes as a project
field. Both are tags (`TaskList::is_tag_list`, the web's `isTagList`), so neither is a domain list:
out of the sidebar, drawn as a chip. A label is still offered. Tests: `aitd506_*`.

### Subtask splice depth and list search — checked against iOS 2026-10-03

- **Splice depth cap: no divergence.** iOS's private splice in `TaskListView.filteredTasks` and the
  shared `SubtaskSplicing.swift` both stop following children at depth 10 (`depth < 10`), which is
  `filters::subtasks::MAX_SPLICE_DEPTH`. Pinned by `subtask_splice_depth_cap_matches_ios`.
- **Search: resolved toward iOS.** iOS's list search (`TaskListView.applySearchFilter`) matches the
  title, the description and the assignee's name. `services::search` (`search` and `matches`) now
  matches the assignee's name too — the task's `assignee`, or the cached person its `assigneeId`
  names — but not iOS's "Unknown User" placeholder. The structured grammar (`parse::search`, locked
  by the web-generated `search.json`) is untouched and still passes. Test:
  `search_matches_the_assignee_name_as_ios_does`.
- **Search box: now iOS's `TaskSearch.results` exactly (AITD-459, resolved toward iOS
  2026-10-03).** `Command::SearchTasks` answers through `services::search::search_tasks`, which
  differed from iOS four ways and now does not: it searched from **two** characters (iOS: one —
  only an empty query is nothing); it **included completed** tasks (iOS: a list's default
  completion filter — open, and completed inside the 24-hour window; an absent `includeCompleted`
  now means that, `true` everything, `false` open only); it **included subtasks** (iOS: top-level
  only); it sorted **title match, then open, then recency** (iOS: the `priority` list sort). A
  plain query is also iOS's phrase **as typed** — not trimmed, split or unquoted; only a query that
  uses the grammar is read through it. Kept as a superset of iOS: the web's grammar (`is:open`,
  `assignee:me`, …) and a bare identifier as a direct hit. One deliberate difference stays: the
  assignee name never matches iOS's "Unknown User" placeholder. The blocker picker's cache search
  (`services::search::search`, D18) is unchanged — two characters, completed included. The Apple
  apps search through this command and their Swift `TaskSearch` is deleted. Tests: `aitd459_*` in
  `services::search` and `app::dispatch::tests`.

### D29 — Apple refused members of a public copy-only list

Web (`lib/list-permissions.ts`, and so the permissions fixture) lets a **member** of a public
copy-only list add tasks and edit any task in it; only passers-by (viewers) are sent to copy the
list. Apple's `ListPermissions` refused members as well, so a member of such a list could neither
add nor edit on a phone or a Mac what they could on the web. **Resolved 2026-09-28**: the Apple
apps ask this crate, which answers as web does.

### D30 — "low priority" set priority 0 on Apple; the web sets none

Web's `parseTaskInput` answers `priority || undefined`, so "low priority" (0) is no priority: the
words leave the title and the picker or the list's default decides. Apple's parser answered 0,
which overrode a list whose default is high. **Resolved 2026-09-28:** Apple asks this crate.


### D31 — membership changes offline: Apple queued them, the core refused them

The Apple apps queued an invitation, a role change or a removal made offline and sent it when
the network returned; the core (and so Windows) refused all three offline, on the grounds that
a queued invitation would show a member who does not exist to every permission check. Web is
online-only by nature. **Resolved 2026-09-28** in favour of the queue, without the hazard:
every change is sent at once and a refusal fails the command, as before; only when the request
never reached the server is it journalled (`services::members`). A queued invitation is kept
among the list's pending **invitations**, which no permission check reads, never among its
members; the server's answer replaces it. Changes to one list keep their order in the list's
lane.

### D32 — waiting on a task: Apple was online-only, the core journalled

Apple's `TaskBlockerService` sends an add or a removal at once and shows a refusal — a cycle is
refused by the server — as `tasks.waitingOn.addError`, and asks the server's
`GET /api/v1/search` for picker candidates. The core journals both writes optimistically, so a
refused cycle becomes a dead letter the person never sees, and searches its own cache for
candidates. **Resolved 2026-09-28** as D31 was: an add or a removal is sent at once and a
refusal fails the command; only a failed network journals it. The picker asks the server's search
first and falls back to this cache offline.

## Phase 0: what the new fixtures found (2026-10-03)

Four rules the core had ported with no fixture behind them — markdown, filters and date windows,
manual order, reminders — were locked by web-generated fixtures (`contracts/README.md`; all but
markdown are generated here since ADEV-1798). Each
driver routes the cases where the core deliberately follows iOS to its fixture's `disputed` array,
naming the entry below; the tests require each entry still to disagree with web somewhere, so an
entry cannot outlive the divergence.

Two drifts were plain bugs in the core and were fixed rather than recorded: **"Recently
completed" (`completedAt`) sorted as auto here**, while iOS and web both lead with what was
finished last (task c6e87fb8; `filters::sort_by_setting`) — the sort picker
(`rows::filter_picks`) still does not offer it, which a shell adding it needs a string for; and
four markdown corners listed under D38.

### D33 — sort orders: the core's are iOS's

**Closed 2026-11-12: astrid-web sorts as in the right-hand column** (AWTD-1583), and the web-only orders left its menus. `filters.json` and `manual-order.json` no longer dispute it.

**Resolved 2026-10-03 toward iOS** (Jon: on disagreement follow iOS); the core already answered
this way. iOS (`sortTasksByListSetting`) and this crate differ from web's `sortTasksForList` in:

| Order | Web | iOS / here |
|---|---|---|
| `priority` | priority only — a finished task can sit between open ones | completed sink, then priority, then due date |
| `assignee`, `completed`, `incomplete` | sorts by them | not orders iOS has: read as auto |
| `createdAt` | not an order web has: read as auto | newest first |
| `manual`, tasks the arrangement does not name / nothing arranged | oldest first | newest first |

`auto`, `completedAt`, `when`, an unknown order and an absent one agree and are fixture-locked.
`when` agreed in AWTD-1325 (2026-10-22): web used to read the legacy `when` / `dueDate` fields,
which v1 tasks do not carry, so its sort did nothing; it now sorts by due date (ties by priority),
undated after, completed last, as iOS and this crate do.

### D34 — a timed task due earlier today is overdue on web, not on iOS

**Closed 2026-11-12: astrid-web compares days for the list filter** (AWTD-1583). `filters.json` no longer disputes it.

Web's `isTaskOverdue` compares instants for a timed task, so 9am today is overdue at 10:30. iOS's
`applyListDueDateFilter` (and `filters::matches_due_date`) compares days: it is due today, and
overdue tomorrow. **Resolved 2026-10-03 toward iOS.** (`filters::is_overdue`, used for row
styling, compares instants like web — a separate rule, not part of the list filter.)

### D35 — `tomorrow`, `this_calendar_week`, `this_calendar_month` exist only on web

**Closed 2026-11-12: astrid-web retired the three windows** (AWTD-1583). Read as a filter, they are unknown values (D7). A value already saved in a web saved filter or in the My Tasks preferences is read as `this_week` (tomorrow, the calendar week) or `this_month` (the calendar month), and the preferences route rewrites it.

Web filters by them; iOS does not know them and, like any unknown value, keeps every dated task
and drops undated ones (D7). **Resolved 2026-10-03 toward iOS** — the core does the same. If the
windows are wanted on every client, they are added on iOS and here together, from web's
`date-filter-utils.ts` (whose answers this fixture already records).

### D36 — two edges of the recently-completed window

**Closed 2026-11-12: astrid-web clamps, and counts from now for an unreadable date** (AWTD-1583). `filters.json` no longer disputes it.

- **"Since the Nth" when last month has no Nth.** On 9 March, "since the 31st": web's
  `setMonth(-1)` then `setDate(31)` rolls on to **3 March**; iOS's `Calendar` arithmetic and this
  crate clamp to **28 February**. Resolved 2026-10-03 toward iOS. (One more iOS corner, recorded
  not followed: when *this* month lacks the Nth — 9 September, "since the 31st" — iOS builds 31
  September, which Foundation reads as 1 October, and steps back to **1 September**; web and this
  crate say 31 August, the date the setting names. That iOS answer is an accident of lenient date
  building rather than a choice, and the fixture keeps web's answer for it. **Decided 2026-10-03
  (Jon): 31 August.** iOS was changed to match — `getRecentlyCompletedCutoff` clamps the day to
  last month's length, `RecentlyCompletedWindowTests.testCutoff_sinceDayOfMonth_D36_*`.)
- **An unreadable `since-date`.** Web's cutoff becomes an invalid date and hides every completed
  task; iOS (`?? now`) and this crate count from now, which only differs for a completion stamped
  in the future. Resolved toward iOS.

### D37 — web caps a reminder at five snoozes

**Closed 2026-11-12: astrid-web removed the cap** (AWTD-1583). `reminders.json` no longer disputes it.

`lib/reminder-snooze.ts` refuses a sixth snooze of one server reminder. iOS snoozes as often as
asked (and, per D24, moves the due date rather than a queue row), and so does this crate. Both
agree on when a snooze comes back — now plus the minutes, within the v1 route's 1..10080 — which
`reminders.json` locks. Web's in-browser reminder manager decides nothing a client could share
(its check loop is a stub), so `reminders::due_now` stays covered by its unit tests.

### D38 — markdown: what `marked` + DOMPurify and this crate read differently

Canonical: this crate's `markdown::render` for the blocks (ADEV-1800). `markdown.json` is generated
here. Each case's `html` is web's sanitiser's output, carried as written; web tests that half. What
follows is how the two came to agree, when the fixture was still web's.

The web renders HTML through `marked` and its sanitiser; this crate parses with pulldown-cmark
into blocks, which the Apple apps draw (`CoreRules.markdown`) and Windows will. `markdown.json`
compares at the level a reader sees — the web's sanitised HTML read back into blocks in a jsdom
window (astrid-web `scripts/contract-fixtures/drivers/markdown.mjs` says exactly how). Over 107 texts covering what the apps
use, 103 agreed at first (130 texts, all agreeing, since AWTD-1064). **Fixed here** on the way (they were bugs, not choices):

- an address the browser cannot parse (`https://google.com]`, task 11cfaf6d's own description) was
  a link here and is plain text on the page;
- `http://www.` was upgraded to `https://` only for a bare host, not a typed link;
- a reference inside a code span showed its private-use placeholder;
- `<script>` / `<style>` content was shown as text;
- an indented code block lacked the closing newline `marked` gives every block.

**Resolved 2026-10-03 toward iOS; web adopted all three in AWTD-1064.** astrid-web's renderer
(`lib/markdown.ts`, still `marked` + DOMPurify in the browser, held to this crate by
`tests/lib/core-rules-markdown-parity.test.ts`) now keeps an ordered list's `start`, leaves a
reference inside code as typed, and reads typed HTML as its text. `markdown.json` has no disputed
cases, and 23 `xss-*` cases were added. The web's parity test checks their blocks against this
crate and the HTML against the sanitiser's allowlist. The rules door's `renderMarkdown` takes the
reader's `identifiers` (project keys) so a task id links through it as through
`render_with_identifiers`.

What was disputed (the core is what iOS draws, so it followed iOS):

- **An ordered list's start number.** `3. three` is numbered 3 here; on the web it is 1, because
  the sanitiser's attribute allowlist (`RICH_TEXT_ATTRS`) has no `start`. The fix is web's: add it.
- **A reference inside code.** Web draws the pill inside the code span or block; this crate shows
  the reference as typed, since code is literal.
- **Inline HTML the web allowlists** (`<strong>`, `<em>`, `<del>`, `<code>`, `<br>`): web formats;
  this crate reads all HTML as its text.

### D39 — Google Tasks: a deleted remote item is never adopted by title

Both passes (Apple's `GoogleTasksSyncService`, this crate's `services::external`, AWTD2-56) adopt
an unlinked Google item of the same title before creating a twin for a local task. Apple searches
the complete listing as the proxy returns it, which includes **deleted** items
(`showDeleted=true`, `metadata.deleted: "1"`). Adopting one links the local task to a deleted
twin, and the next pass's absence deletion — which treats a deleted item as absent — deletes the
local task. Somebody who once deleted "Buy milk" in Google loses the "Buy milk" they add here.

**Fixed here, not followed:** this is a data-loss bug, not disputed behaviour. The crate skips
deleted and tombstoned items when adopting (test:
`awtd2_56_a_deleted_remote_item_is_not_adopted`). iOS carried the same guard (`GooglePushTwin.find`,
AITD-462) until it moved onto this pass (AITD-463). The cases its tests held are tests here now:
a tombstoned item, deleted and linked items passed over for the live unlinked one, and the My Tasks
push (`aitd463_*`).


### D40 — a list that has never been given a sort is auto, as on web

`sortBy` is nullable on the server, and most lists never set it. Web draws such a list as `auto`
(`list.sortBy || "auto"`): open before completed, then priority, due date, age. iOS drew it as
`manual` (`selectedList.sortBy ?? "manual"`), which with nothing arranged is newest first — so a
completed task sat wherever its creation date put it. This was resolved toward iOS on 2026-10-03
(AITD-460) and **reversed 2026-10-12 toward web** (AITD-495; Jon chose the web pattern on
AWTD-1176): `rowsForList` leaves an absent sort absent, `filters::sort_by_setting` reads `None` as
auto, and the answer says `sortBy: "auto"`. A list *explicitly* set to `manual` is untouched — and
still differs from web when nothing is arranged (newest first here, oldest first there), which is
not settled. Test: `aitd495_a_list_with_no_sort_is_auto_completed_last_as_on_web`.

### D41 — which subtasks a list splices, and from where

iOS (`TaskListView.computeFilteredTasks`, the shared `spliceSubtasks`) splices a parent's
subtasks from **every task it holds**, showing each by the view's **completion filter alone** — a
list filtered to priority 3 still shows a priority-0 subtask under a priority-3 parent: the
filters chose which tasks lead a row, not which of their parts are listed. This crate spliced
only from the list's own members, and only the subtasks that passed every filter, so a subtask
never filed in its parent's list, or of another priority, assignee or due date, vanished. The Mac
showed completed subtasks only under `all` / `completed`. **Resolved 2026-10-03 toward iOS**
(AITD-460): `rowsForList` splices from every cached subtask (`Store::subtasks`) by
`filters::shown_by_completion`. iOS also splices search results' subtasks under them: `searchTasks`
does so when asked (`subtaskDisplay`, `showSubtasks`); unasked it stays flat, as the Mac and web
draw search. Tests: `aitd460_a_subtask_shows_by_the_completion_filter_alone`,
`aitd460_a_subtask_outside_the_list_is_spliced_under_its_parent`,
`aitd460_search_splices_subtasks_when_asked`.

### D42 — ties in a sort fall in iOS's store order

Every list sort is stable, so tasks it cannot tell apart — the same priority and no due date under
`priority`, two subtasks made in the same second — keep the order they were read in. iOS reads its
store in `TaskOrdering` order (due date, undated last; then newest created; then id); this crate
read the cache in storage order, and ordered tied subtasks by id. **Resolved 2026-10-03 toward
iOS** (AITD-460): `rowsForList` and `searchTasks` read in `filters::display_order` first, and the
splice orders children by creation alone, stably. Test: `aitd460_ties_fall_in_ios_store_order`.

### What a shell may tell `rowsForList` (AITD-460)

Not a divergence, but the reason the Apple apps can draw from it without moving a pixel: some of a
list's inputs live in the shell ahead of the cache — the signed-in user (the apps sign in
themselves), My Tasks' filters (written to the account 300 ms after the last change), the
account's subtask display, a sort chosen on one device for a view with no list row (the Mac's sort
menu over My Tasks), and a public list the reader is not in, whose tasks never enter the cache.
`rowsForList` takes each (`RowsInputs`: `currentUserId`, `myTasks`, `subtaskDisplay`, `sortBy`,
`list`, `tasks`) and uses it over the cached one; `idsOnly` answers the ordered ids without
projecting rows, and `matched` counts what the filters kept, subtasks included. `listCounts`
answers that count for many lists in one read — the sidebar's saved-filter badges.

## The board and the pickers, checked against iOS (AITD-461, 2026-10-03)

The Apple apps drew the board and filled their pickers from Swift copies (`ProjectStatus.swift`,
`ProjectStateMove`, `MacBoardMove`, `AssigneeOptions`, `DueDateQuickPicks`, the list pickers'
filters). Those were run against this crate before they were deleted; every difference below was
**resolved toward iOS** (Jon, 2026-10-03: on disagreement follow iOS), and the Mac now draws
through the same commands.

### D43 — which cards a board column holds, and in what order

iOS drew a column from the project's **top-level** tasks, in the opened list's **manual order**
(cards the order never named last, in its store order), with **Done holding recent work only**: the
opened list's completion filter and recently-completed window (`boardColumnTasksSorted`). This crate
drew every domain task, subtasks included, in cache order, every finished task forever, and at
most 50 cards a column. **Resolved toward iOS**: `board` answers through `board_cards::cards` and
`board_cards::column_cards`. Done reads the filter as iOS's board does — absent or `default` is the
window, `show` / `all` (and anything else) everything, `hide` nothing — and times a card by
`updatedAt`, never `completedAt`, because iOS hands its window no completion time
(`board_cards::done_shows`; not the list view's D22 reading). `idsOnly` answers every card's id;
rows still come 50 a column unless `limit` says otherwise — a transport window for a shell that
draws the core's rows, not a limit on the board. A shell that has the project but no list of it may
ask by `projectId`. Tests: `aitd461_cards_are_top_level_in_the_manual_order_and_uncapped`,
`aitd461_done_holds_what_the_window_lets_through`, `aitd461_a_board_can_be_asked_for_by_project`,
`board_cards::tests`. The order since follows the list's own sort: D76.

**Done is newest first, and says when** (Jon, 2026-11-19: "always ordered with the most recently
completed on top… consistent on all platforms"). Done no longer takes the manual order: its cards
sort by `completedAt`, else `updatedAt`, latest on top, ties in store order. Every row carries
`completedOn` (`YYYY-MM-DD`, the reader's local day of that same stamp; null while open), which
each client draws as a date pill under a Done card's title in its own locale's short date. A
drop inside Done still writes the manual order, but Done does not read it. Tests:
`done_is_newest_first_by_completion_whatever_the_manual_order`,
`a_finished_row_carries_the_day_it_was_finished`.

A drop is `dropBoardCard`: the move, then the card's new place in the opened list's manual order
(just above the card it was dropped on, or after the column's last card) with the list's sort set
to manual — what iOS's drop wrote (`resolveBoardReorder` + `updateListOnServer`). Unlike a move, a
drop onto the card's own column rearranges it. iOS placed the card against its column computed
without the board's custom states and with subtasks counted; the slot it was given is the one the
board drew, so this places it against the drawn column. Test:
`aitd461_a_drop_writes_the_move_and_the_manual_order`.

**Waiting leads, and the inbox column is "Ideas/Inbox"** (ADEV-128; web's ADEV-132, astrid-web PR #911).
A board's columns are Waiting, the inbox column, Ready, Doing, the board's own columns, Done:
what is parked sits left of what is new. The inbox column's default name is "Ideas/Inbox" (ADEV-137/138; it read "Ideas" for a day)
(`board.status.inbox` in the shared strings, every language). Its id stays `__virtual_inbox__`
and its kind `inbox`, and nothing else called Inbox (notifications) changes. A board's rename
of `waiting` still renames it in place. A phone opens on the inbox column, not the first one,
so Waiting is a swipe back. Fixture: `contracts/fixtures/board.json`; test:
`a_board_is_waiting_ideas_ready_doing_and_done_adev_128`.

**A header's period replaces the window** (ADEV-140). `board` and `projectBoardRow` take an
optional `doneSince`: `"all"`, or an RFC 3339 instant the shell works out from its own calendar
("This week" starts Monday). Given, Done holds every card finished since it — timed by
`completedAt`, else `updatedAt`, the stamp Done sorts by — in place of the list's completion filter
and window. Without it, the window still decides: it defaults to a day, which is why a
"15 ✓ This week" header that counted inside it read as the last day's work whatever the server
held. A value that is neither is refused. Test: `adev140_done_since_overrides_the_window`.

### D44 — a cached status row names its default column

iOS (`getProjectBoardColumns`) named a default column by a rename stored on the board, else by a
`listType: "status"` row it still had cached for that role, else by the default; the row's
`statusDescription` (or description) was the column's. This crate never read the rows. **Resolved
toward iOS**: `board_cards::columns_with_rows`, for the board and the status menu. Only the name
and description — the id is the role whatever is cached. Legacy Inbox and Done rows are ignored;
when two rows claim a role the last in iOS's order (`statusOrder`, then name) wins. Test:
`aitd461_a_cached_status_row_names_its_default_column`.

### D45 — a move to the card's own column, and leaving Done

iOS (`planProjectColumnMove`) did nothing when a card was moved to the column it was in, and
leaving Done **un-completed first**, then set the column; this crate wrote an edit of nothing, and
un-completed last. **Resolved toward iOS** for `moveTaskToColumn` and `setTaskStatus`; going to
Done still sets the column first, then completes through the completion service. Tests:
`aitd461_a_move_to_its_own_column_writes_nothing`, `aitd461_leaving_done_uncompletes_first`,
`aitd461_going_to_done_moves_then_completes`.

### D46 — the status menu never offers Done

iOS's state picker (`ProjectStatePicker`, task 7574067b) left Done out: it sits beside an explicit
Complete, and the chip was the copy of that action that never said it would finish the task.
`taskStatusOptions` offered it. **Resolved toward iOS**: the columns leave Done out; `current`
still names Done for a finished task. Test: `aitd461_the_status_menu_has_no_done`. A shell that
drew a Done chip from this answer loses it.

### D47 — who the assignee picker offers

Five differences from iOS's `AssigneeOptions.build`, all **resolved toward iOS** in
`rows::assignee::options`:

1. A list member whose user never hydrated is left out (this crate offered a minimal record).
2. You are offered whenever the task's lists name nobody — a list cached before its roster was,
   offline (AITD-413) — not only when no list resolves.
3. Names sort as written (`name`, else email; capitals before lower case), not lower-cased.
4. Who holds the task now is offered only when a caller passes `current_assignee`. The pickers'
   `assigneeOptions` no longer does, as iOS's picker never did; quick-add's preview still does.
5. A shell's own inputs win: `assigneeOptions` takes `listIds`, `discovered` (people its search
   found), `agents` and `currentUser`, and needs no `taskId` — a task not created yet can be asked
   about. Each option carries the person's `user` record for a shell that draws its own avatar.

An agent is offered only when it is a member of one of the task's lists, connected or not
(ADEV-1190): on a list, a picker shows the people and agents added in its settings, nobody else. The
account's connected agents are offered where no list says otherwise: a task on no list, or one whose
lists' members are not known yet. A member with no connection (`isConnected: false`, which
`/users/search` sends for agents only) is drawn in its usual place with
`isAssignable: false` (ADEV-1123), the web's `isAssignable`: a shell draws the row and does not let
it be picked. When two records of one agent meet, the one that
carries `isConnected` is not hidden by the one that does not.

The unassigned row stays first: both Apple pickers draw one there. Tests: `rows::assignee`'s
`aitd461_*`, `aitd461_assignee_options_take_the_editors_inputs`. The Mac's own builder offered
unhydrated members and the current assignee; it follows iOS now.

### D48 — a quick date pick is an all-day date, and a time pick stays on the task's day

iOS's date picker (`InlineDatePicker.setQuickDate`, saved through `updateTask(when:)`) writes the
reader's calendar day at UTC midnight and makes the task all-day — a timed task picked onto
"Tomorrow" loses its time. This crate kept the time of day and anchored on the task's date; the
Mac kept the time too. **Resolved toward iOS**: each `dueDateOptions` date carries the all-day
instant and `isAllDay: true`. The all-day storage contract is unchanged (UTC midnight). A time pick
on an all-day task now lands on the task's calendar date — this crate read the local day of its UTC
midnight, the day before west of UTC, where iOS combined the hour with the UTC date. An editor's
unsaved date travels as `draft`. Tests: `aitd461_a_date_pick_is_an_all_day_date`,
`aitd461_a_time_pick_stays_on_an_all_day_tasks_date`. This supersedes D26's note that only the
all-day pick's storage matched.

### D49 — the repeat presets carry iOS's keys

`rows::repeat` named the presets `repeat.never` … `repeat.custom`, keys iOS's `Localizable.strings`
lacks; iOS names them `repeating.one_time_only`, `repeating.daily` … `repeating.custom`
(`Task.Repeating.displayName`, translated in twelve languages). **Resolved toward iOS**: the presets
and a simple repeat's one-part summary use iOS's keys. A custom pattern's parts keep their
`repeat.*` keys — iOS words that sentence in Swift (`CustomRepeatSummary`, English only) and has no
keys for its fragments. Windows resolves these keys from its own resources and must rename the six
when it takes this revision. Test: `aitd461_the_presets_are_named_with_ios_keys`.

### D50 — the list picker is a checklist

iOS's `InlineListsPicker` offers every list a task can be filed in, its own marked, in the
sidebar's order (`ListOrdering`: favourites, then name), matched anywhere without regard to case,
with no cap and no "create"; this crate's `listPicks` left the task's own lists out, sorted by name,
capped at ten and offered a create. **Resolved toward iOS** as a mode: `listPicks` with `asToggles`
answers `ListToggles`; without it, the editor shape Windows draws is unchanged. An editor's unsaved
lists travel as `listIds`. iOS matched with the locale's case folding; this crate lower-cases. Test:
`aitd461_list_picks_as_toggles`.

### D51 — a board whose series spawns completes the occurrence

The web's `list.supports.repeatMode` is `spawn` on a GitHub board (astrid-web AWTD-1118, spec §10):
the completed issue stays closed as history and the server makes the next occurrence as a new task,
linked back by `previousOccurrenceId`. `TaskService::complete` rolled every repeating task forward
in place, which on such a board would leave the old row open *and* a successor beside it.
**Resolved toward the web, the only place the rule exists**: when the task is on a list that
spawns, a completion the rule would roll forward is sent as a plain completion instead, with the
repeat settings left for the server to move. A series at its end, a reopen and every classic list
are unchanged; an unknown `repeatMode` rolls forward. `repeating::completion` itself is untouched
— it takes no list, so the web's fixture for it still holds. Test:
`aitd_491_a_repeating_task_on_a_spawning_board_is_completed_not_rolled_forward`.

### D52 — the next occurrence is kept when a response does not carry it

The web serves `nextOccurrenceId` on the single-task read and on the row beside a live event only
(astrid-web AWTD-1219): always present there, an id or `null`. A list page leaves the key out, by
design — the full task response is over its wire budget. A plain `Option` would read both as
"none", and every sync pass would then erase a successor the detail read had just supplied.
**Resolved toward the web's own reading rule** ("absent and null alike" is right for a client that
only ever holds one payload; a cache holds both): `Task::next_occurrence_id` keeps absent, none and
an id apart, and `keeping_unsent` fills an absent one from the cached copy, as it does the blocker
ids. Only a response that carries the key can clear it. Tests:
`next_occurrence_id_tells_absent_from_none`,
`a_response_without_the_successor_keeps_the_one_the_cache_knows`.

### D53 — `syncState` is kept through the cache; absent and null are settled

The web keeps `syncState` as a column on the task (astrid-web spec §11.2, migration
`20261010180000_task_sync_state`), so it rides every task response. It writes `pending` when a
task made on a GitHub board has its issue but not yet its item or fields, and `null` when the
write-back job finishes; the spec also names `synced` and `error`, which nothing writes yet. The
cache keeps the model's JSON, so an unnamed key was dropped on the way in. `Task::sync_state` is a
plain optional string: the key is always present, so absent and `null` need not be told apart, and
both mean settled. A value the clients do not know is theirs to ignore. Test:
`aitd_491_sync_state_survives_the_cache_and_null_is_settled`.

### D54 — `backend` is kept through the cache and decides "GitHub-backed"

The web put `backend` on the v1 list payload (astrid-web AWTD-1256, spec §11.2):
`"github_project"` for a GitHub Projects board, `null` for a classic list. The cache keeps the
model's JSON, so the unnamed key was dropped on the way in, and the Apple apps had to recognise a
board from `supports.repeatMode == "spawn"` — true only because the web derives every `supports`
key from the backend. `TaskList::backend` keeps it, and `TaskList::is_github_backed` reads it
first. **When the key is absent or null it falls back to the `supports` derivation**: a server
older than the field still identifies its boards that way, and today's server never sends `null`
with a spawning series. A backend value the clients do not know is not GitHub. Test:
`aitd_491_backend_survives_the_cache_and_decides_github_backed`.

### D55 — every `supports` key and the task's `remote` are kept through the cache

The web put the rest of `supports` on the v1 list payload, and `remote` on a GitHub-backed task
(astrid-web AWTD-1222, spec §11.2). The cache keeps the model's JSON, so the unnamed keys were
dropped on the way in and no app could hide a control a board refuses or draw a `repo#N` chip.
`ListSupports` now names `privateTasks`, `membership`, `priority`, `dueDate`, `comments`, `fields`
and `deleteTask`. **A key the server leaves out reads as its classic value** (`true` for the first
five, `false` for `fields`, `delete` for `deleteTask`), and so does an unknown `deleteTask`, so a
server older than a key never hides a control that works. `Task::remote` is kept whole;
`TaskRemote::chip_label` is `owner/repo#N` only when there is a page to open, so a draft draws no
chip. Tests: `aitd_491_every_supports_key_survives_the_cache_and_absent_is_classic`,
`aitd_491_remote_survives_the_cache_and_names_its_chip`.

### D56 — a GitHub board's project fields: cached beside the task, sent at once, queued offline

Web AWTD-1208 serves a project's field schema once per project (`GET /api/v1/projects/:id/fields`)
and AWTD-1209 writes one value through to GitHub (`PUT /api/v1/tasks/:id/fields/:fieldId`,
`{ "value": <scalar> | null }`). Values ride `GET /api/v1/tasks/:id` but the list route only on
`?include=fields`, so they are **not** a field on the cached `Task` — it would be filled for the
tasks someone opened and absent, reading as "no values", for the rest. `services::project_fields`
caches the schema under `projectFields:<projectId>` and the values under
`taskFieldValues:<taskId>`. `taskProjectFields` answers with the rows task detail draws — web
`visibleProjectFields` (never a mapped field, never an unknown type, `position` order) with
iterations ordered as web `orderIterationChoices` — and with the cache when offline or on a `404`.
`setTaskProjectField` is sent at once like `addTaskBlocker` (D32): a refusal reaches the person by
its code (`auth_required` and `sso_required` are `403`, never `401`, which means the Astrid
session), and only a network failure journals it as `setTaskField`, which dead-letters a
`400`/`403`/`404` on replay. Tests: `aitd_491_*` in `services::project_fields` and
`app::dispatch::tests`.

### D57 — hiding the messages pane is offered in list view on Windows, in board mode only on web

AWTD-1178 gave the 2- and 3-column layouts a hide/show control on the right-hand messages pane,
mirroring the sidebar's on the left, with the choice remembered per device. Both clients have it.
They disagree about **when it may be used**.

Web restricts it to board mode (AWTD-1213). `DesktopChatPane.tsx` computes
`collapsed = boardMode && hidden`, and says why: in the list layout a task's details open *over*
that column, so a hidden one would leave them nowhere to open. There the pane is always drawn,
whatever that browser remembered for the board.

Windows offers it in both. `ShellPage.xaml` is a four-column grid — sidebar, list/board, messages,
task detail — so the detail pane is its own column rather than a tenant of the messages one, and on
the board the detail is lifted into the expanded card. The reason web needs the restriction does not
arise here, and task `ab4cb9ee` asked for a control that "applies in list view as well as board
view". `ShellViewModel.IsSidebarOpen` and `IsChatOpen` are therefore unconditional, each remembered
under its own key (`DevicePreferences`), as web keeps its two flags separately in local storage.

Nothing in this crate decides it: a pane is shell furniture, not a rule, and neither client asks the
core whether its own window may fold a column away. So this is a divergence to know about rather
than one to close — and if it closes, it closes on web by lifting the restriction once a task's
details have somewhere else to go, not here by adding one. Tests: `PaneToggleTests` in
`astrid-windows/app/Astrid.App.Tests` (named for task `ab4cb9ee`), and web's
`desktop-chat-pane.test.tsx`.

### D58 — taking a time off a task keeps the day the reader saw it on

The inverse of D48, which settled only what a *pick* means. Removing a time of day leaves an
all-day task, and the question is which day: the task's **local** calendar day, re-expressed as
midnight UTC (`rows::due_picks::to_all_day`), which is `all_day_instant` of
`due.with_timezone(&reader_offset).date_naive()`.

Neither shortcut works, and both are live in the codebase:

- **Keep the instant, flip the flag.** Nothing normalises the pair — not `TaskChanges::apply`
  (`services/task.rs`), not `changes_from_json`, and not web's PATCH route
  (`services/task.service.ts`; only its *create* path flattens, via `resolveCreateDateFields`).
  Every all-day consumer then reads the **UTC** day through `date::all_day_date`, so a task due
  20:00 in California — `03:00Z` — reads back as tomorrow, and one due 07:00 in Tokyo as
  yesterday.
- **Local midnight.** `astrid-web/components/task-detail.tsx` clears a time client-side with
  `updatedDate.setHours(0, 0, 0, 0)`, which writes the previous UTC day for any reader east of
  UTC. **Web is the one that is wrong** — this is the same mistake D12 records the Apple apps
  having made, and it was not copied as the reference. Filed on the Astrid Web board.

The arithmetic is not new: `external::decisions::push_due`'s timed branch has sent Google this
same day all along. An already-all-day task is left alone rather than recomputed — its stored
midnight reads as the previous afternoon west of UTC, so recomputing would walk the date back a
day per tap. A task with no date has no day to keep and answers a null date.

Exposed as the `dueDateAllDay` command, answering `{ dueDateTime, isAllDay: true }` in the same
shape a quick pick does, because the shell must not do this arithmetic. Tests:
`task_0616f2d1_clearing_a_time_west_of_utc_keeps_the_readers_day` and its east-of-UTC twin in
`rows::due_picks`, and the five `task_0616f2d1_*` dispatch tests.

---

## `rowsForList` decodes only its window (task `a09a1e2c`, AWTD2-145)

From the cache, `rowsForList` no longer decodes the candidates. `select` — the same
`astrid_rules::rows::assemble::select` the stateless door runs — runs over tasks rebuilt from the
indexed columns (`TaskSummary::skeleton`), and `assemble::project` is handed only the decoded
window. **The rules are not written twice**: the skeleton carries exactly the fields the filters,
sorts, splice and parent chain read (`completed`, `completed_at`, `updated_at`, `created_at`,
`due_date_time`, `is_all_day`, `priority`, `repeating`, `parent_task_id`, `assignee_id`,
`creator_id`, and "is filed in a list"), and each column is written from the same expression the
rules read, so the answer is the same by construction. `the_bounded_answer_is_the_decoding_answer`
holds the two paths equal, and `rows_for_a_virtual_list_decode_only_the_window` asserts the count.

Two asks still decode everything, on purpose: one that hands over its own `tasks` (a featured
public list), and a view filtered by `public_lists`, which reads the nested lists no column keeps
(D61). A new filter that reads a field the skeleton does not carry must add it there, or it will
see the empty value.

## Why the palette, mentions and search read every task (task `3845b8a6`, 2026-11-04)

Four reads ask `Store::tasks()` — `SELECT json FROM tasks` plus a full `serde_json` decode per row
— and then filter in Rust:

| Surface | Call site | Matcher |
|---|---|---|
| The search box, offline | `app/dispatch/tasks.rs:939` | `services::search::search_tasks` |
| The blocker/dependency picker, offline | `app/dispatch/tasks.rs:1492` (`cache_search`) | `services::search::search` |
| The mention popup's `!` | `app/dispatch/comments.rs:123` | `parse::mentions::suggestions` |
| The command palette | `app/dispatch/shell.rs:163` | `palette::search` |

The audit asked for by task `a09a1e2c` (itself split from `71ddacb8`, which bounded the reminder
loop and the board) was whether a SQL `WHERE` could narrow them first. **For the first three it
cannot, and this section is why — so that nobody re-audits it.** The fourth, the palette, has been
bounded; that is at the end.

### What a prefilter would get wrong

**1. The free-text match reads the assignee's name and email.** `services::search::text_matches`
(`crates/astrid-core/src/services/search.rs:199-216`) keeps a task whose title *and* description
both miss the needle, when the assignee's `name` or `email` contains it — the assignee resolved
either from `task.assignee` or by looking `task.assignee_id` up in `SearchContext::users`
(`:206-216`). This is iOS's `TaskListView.applySearchFilter`, which the entry above does not get to
change. A `WHERE title LIKE ?1 OR description LIKE ?1` prefilter silently drops that row, and
"searching a person's name stopped finding their tasks" is the bug report.

**2. Nested users' names and emails exist only in `json`.** `parse::mentions::mentionable`
(`crates/astrid-rules/src/parse/mentions.rs:263-281`) notes `task.creator` and `task.assignee` as
whole `User`s, for `name` / `email` / `is_agent()`. The *ids* would be safe — `assignee_id` and
`creator_id` are columns, and the insert already folds the nested fallbacks into them
(`store/mod.rs:1017-1020`: `assignee_id.or_else(|| assignee.map(|u| u.id))`, then
`effective_creator_id()`) — but the names and emails hanging off those users are not columns at
all.

**3. Fuzzy matching is not expressible as `LIKE`.** `palette::score`
(`crates/astrid-rules/src/palette.rs:30`, called at `:203`) is an in-order *subsequence* match: `tdy` matches
`Today`, `ydt` does not (`a_query_must_appear_in_order`, `:231-236`). `LIKE '%tdy%'` matches
neither. And a bare identifier is compared `eq_ignore_ascii_case` (`search.rs:81`,
`palette.rs:188-190`) against `task.identifier`, which is on **neither** `TaskSummary`
(`store/mod.rs:83-104`) nor the `tasks` columns (`schema.rs:38-59`) — it is read out of `json` and
nowhere else.

**4. `matches_in_lists`'s `"public_lists"` arm reads `task.lists`, not `effective_list_ids()`**
(`crates/astrid-rules/src/filters/mod.rs:233-237`, against the `in_a_list` of `:229` that its
sibling arms use at `:231-232`). Here the mismatch runs the
other way: a `task_lists_membership × lists.privacy` join is *strictly more permissive* than the
Rust rule, which sees only the lists the cached `json` happens to carry inline. **Settled as not a
bug — see D61.** The arm stays nested-lists-only, so a summary-backed reader must reproduce that
rather than let the join answer it.

### What *is* safe to push down

For whoever bounds the parts that can be bounded, these are columns on `tasks`
(`store/schema.rs:38-59`, plus the migration at `:185`) and carry the same value the decoded `Task`
reports:

`completed`, `priority`, `due_date_time`, `is_all_day`, `parent_task_id IS NULL`, `assignee_id`,
`creator_id`, `status_role`, `is_private`, `repeating`, `reminder_time`, and membership `list_id`
via `task_lists_membership`.

Indexed today, and only these: `tasks_by_parent` (`parent_task_id`), `tasks_by_due`
(`due_date_time`), `tasks_by_assignee` (`assignee_id`), `tasks_by_updated` (`updated_at`),
`tasks_by_reminder` (`reminder_time`, **partial** — `WHERE reminder_time IS NOT NULL`), and
`membership_by_list` (`task_lists_membership(list_id)`) — `schema.rs:61-64`, `:73`, `:187`. Nothing
on `completed`, `priority`, `creator_id`, `status_role` or `is_private`.

Two traps in that list. `description` is a column but is **not** on `TaskSummary`, which carries
only `has_description: bool` — so a description prefilter is available in SQL and not to a summary
reader. And an unindexed column in a `WHERE` is still usually worth it here: the scan reads one
narrow column per skipped row against a whole `json` parse saved, which is the cost
`store::decodes` was added to measure.

### The palette, which *can* be bounded

`palette::search` uses its `tasks` slice in exactly two places — the exact-identifier lookup
(`palette.rs:182-193`) and the title ranking (`:195-204`) — and **both** open with
`!task.completed`. So `WHERE completed = 0` is not merely a superset of what the matcher keeps, it
is precisely it, with the Rust matcher still the final filter. `Store::tasks_incomplete()`
(`store/mod.rs:271`) does that, and `dispatch/shell.rs:163` calls it.

It bounds the row *count*, not the per-row decode: what the palette reads next (`identifier`,
`title`, `effective_list_ids()`) lives only in `json`, so a surviving row is still decoded whole.
On an account whose history dwarfs its live work — which every account becomes — that is the larger
half. `tests/bounded_reads.rs::the_palette_decodes_only_live_tasks_3845b8a6` pins the ceiling: five
hundred finished tasks and three live ones cost four decodes, not five hundred and four. Its
sibling `a_bounded_palette_still_finds_a_task_by_its_identifier_3845b8a6` guards the other pass,
which a `completed = 0` narrowing could have quietly cost.

No index on `completed` was added, and none should be: a two-valued column where most rows match is
one SQLite would decline to use, and the win here is the decode, not the scan.

The mention popup and the two search surfaces stay unbounded, deliberately. They are not slow by
oversight; they are correct by reading everything.

### D59 — a list's *Next month* default: Apple offers it, web does not

**This crate reads it.** `astrid_rules::list_defaults` (AITD-646).

The Apple apps' list settings offer *Next month* (`defaultDueDate: "next_month"`) beside today,
tomorrow and next week, and their quick-add honoured it. The web's list admin offers only the
three, and its `types/api.ts` union leaves `next_month` out. When the Apple quick-add moved onto
this crate, dropping the word would have silently cost such a list its default, and divergences
follow iOS — so it is read here: the same day next month, or that month's last day when the next
month is shorter (Jan 31 → Feb 28). The Swift it replaces let `Calendar` overflow instead
(Jan 31 → Mar 3). The web should offer and read it too.

### D60 — the repeat filter and the repeat picker ask for different keys for the same word

**Found by building the string catalog** (task `1bdf84d7`), which was the first thing to look at
every key this core emits at once.

`rows::filter_picks` offered the repeat filter's rows as `repeat.daily`, `repeat.weekly`,
`repeat.monthly`, `repeat.yearly` and `repeat.custom`. `rows::repeat` offers the repeat *picker*'s
presets as `repeating.daily` … `repeating.custom`, which is D49's resolution toward iOS. So the
same five words were asked for under two spellings, depending on which sheet was open.

**Resolved toward D49** (task `b0b5f3cc`): `filter_picks` asks for the picker's keys, and the five
`repeat.*` spellings are retired. One word, one key. `filter.repeat.never` is untouched — "Not
repeating" is a filter's word for the absence of a repeat, not the picker's "One time only".

What held this open was that changing a **pinned** core's keys would cost a client that had
already mapped `repeat.daily` its word. By the time it was resolved, no client was in that state:
astrid-windows carried **both** spellings (`Strings.cs` and both `.resw`, since task `b63d8679`),
so it lost nothing and retired the five in the same change; astrid-web and astrid-ios translate
`repeating.*` and have never had a `repeat.daily`, so each **gained** a word it was drawing as a
key. The regression this feared had no one to happen to.

The guard against a third spelling is that
`filter_picks`'s `the_repeat_filter_asks_for_the_pickers_keys_b0b5f3cc` asserts against
`rows::repeat::presets` rather than a written-out list — a second list is what let the two drift.
`strings/` carries one spelling now, and `check-strings` fails on a catalog key the core no longer
emits, which is how the five were found and pruned.

Windows was safe because it gates on the key list. `crates/astrid-ffi/tests/copy_catalog_contract.rs`
holds its words against `astrid_core::copy_keys()`, so a key the core adds fails its build until it
has a word. That is the first adoption of `strings/` by any client, and it never reads
`generated/`: it harvested the words and gated on the keys, the cheaper path `strings/README.md`
§Adoption now describes. A client that does the same cannot draw a key as text, whichever
spelling a future divergence settles on.

### D61 — the `public_lists` filter reads the nested lists, and that is the spec

**Settled against widening** (task `a09a1e2c`, 2026-11-14). Closes the open question left by item 4
of *Why the palette, mentions and search read every task*, above.

`matches_in_lists` (`crates/astrid-rules/src/filters/mod.rs`) answers `in_list` and `not_in_list`
from `Task::effective_list_ids()` — `listIds` or the nested `lists`, whichever the payload carries
— but answers `public_lists` from `task.lists` alone, matching when any inline list has
`privacy == PUBLIC`. So a task that arrives as `listIds: ["open"]` with no inline list does **not**
match `public_lists`, even when the cache separately knows `open` is public.

That asymmetry was read as an oversight when `rowsForList` was scoped for a move onto
`TaskSummary`, because a `task_lists_membership × lists.privacy` join would answer `true` there —
the inverse of the usual prefilter hazard, SQL being *broader* than the Rust rule rather than
narrower. It is not an oversight:

- **An id carries no privacy.** The sibling arms ask only whether the task is filed *anywhere*,
  which an id answers. `public_lists` asks a question about the list itself, and inside a
  `&Task` the nested `lists` are the only place that property exists. "Use `effective_list_ids()`
  like the siblings do" is not a smaller fix; it is not expressible.
- **No client contract turns on it.** `public_lists` is this crate's own fourth choice
  (`rows::filter_picks::IN_LISTS` → `filter.lists.public`). astrid-web types `filterInLists` as
  `"dont_filter" | "not_in_list" | "in_list"` (`types/task.ts`) and `applyVirtualListFilter`
  (`lib/virtual-list-utils.ts`) has no fourth arm at all — it reads `task.lists` for the two it
  does have.
- **Nothing is locked.** `contracts/fixtures/filters.json` carries no `inLists` case of any kind,
  so neither answer is fixtured. The scoping note that read this as a three-client decision was
  working from an assumption rather than the fixture.
- **Widening is a product change wearing a refactor's clothes.** Letting the join answer would
  silently *start* showing rows that are hidden today, with no caller asking for it. A refactor
  whose whole value is that it decodes less must not also change what it returns.

So: the nested-lists reading stands, and a summary-backed `rowsForList` must reproduce it rather
than let a membership join answer this one arm. Pinned by
`filters::tests::the_public_lists_filter_reads_the_nested_lists_a09a1e2c`, which asserts both
halves — the inline-public task matches, the id-only task does not, and `in_list` keeps all three —
so a future join cannot adopt the arm quietly.

Widening it remains available as its own decision, with its own fixture cases, if a surface ever
wants it.

### D62 — someone else's task opens the picker on every surface, and a list row completes only a real checkbox

**The clients follow iOS** (task `aa72f990`, 2026-11-14; AITD-375 and AITD-382). Two divergences
between `rows::LeadingControl::action` and iOS's
`TaskLeadingControl.action(surface:kind:displayMode:currentUserId:)`, both resolved iOS's way under
Jon's rule of 2026-10-03.

**AITD-375 — whose task it is comes before which surface it is on.** The core answered `Complete`
for a list row in list mode whatever the control depicted, on the argument that a row's leading
control is the checkbox affordance even when it is drawn as somebody's face. iOS calls that a
trapdoor: one stray tap finishes another person's work and nothing on the row says it did. The
guard now runs before the surface match, and a reader who is not signed in counts as someone
else's — the safe direction, since it refuses rather than completing the wrong task.

**AITD-382 — a list row completes only when the control IS a checkbox.** Detail already applied
that condition (task `729a190e`); the list row did not, so an `Unassigned` row — the ordinary row
on a fresh board — completed on click instead of first asking whose it is. `ListRow` and `Detail`
are one arm now.

**What this changes for a shipped client.** astrid-windows draws from `TaskRow`, so both answers
change there the moment its pin moves: a list row for someone else's task, and an unassigned list
row, open the picker where they used to complete. That is the point of the change rather than a
side effect of it, but it is a behaviour change to a client in use and not only an unblocking of
the Apple apps.

`action` takes `current_user_id` as a result. Two questions iOS asked alongside it are doors now,
so the Apple apps stop keeping a Swift copy: `LeadingControl::picker_shows_project_state` and
`LeadingControl::is_someone_elses_task` — in which **unassigned is nobody's, not somebody else's**
(task `f1a8ff9f`: they are different states with different marks).

Pinned by `rows::tests::aitd_375_someone_elses_task_opens_the_picker_on_every_surface`,
`rows::tests::aitd_382_a_list_row_completes_only_a_real_checkbox` and
`rows::tests::aa72f990_the_picker_and_whose_task_it_is_are_the_cores_answers`.

### D63 — task detail shows the board state in both display modes

**The clients follow iOS** (task `aa72f990`, 2026-11-14; AITD-555, *"board status is not in task
details — should be"*).

`rows::detail::shows_board_state` was `List && is_in_project && !is_read_only`, and its own doc
comment argued the mode condition: *in project mode the state already lives behind the leading
control*. It does not. That control depicts **who** and **priority**, never the column — so the
detail of a task on a board simply never said where the task was, in the display mode whose whole
subject is boards.

The condition is gone. `display_mode` stays as a parameter, exactly as iOS keeps it, so that no
call site can re-add the rule by passing something else; the body ignores it.

Pinned by the two existing cases in `rows::detail`, one of which asserted the opposite, and by
`app::dispatch::tests::tasks::the_detail_shows_the_board_state_of_a_board_task_in_both_modes_task_5221e43f`
— renamed from `..._in_list_mode_...`, which had become a claim the code no longer made.

### D64 — the whole palette breaks an equal score by the shorter title, as the ⌘K scorer already did

**The clients follow iOS** (task `75a27f7f`, 2026-11-14). The Mac's `MacPaletteSearch` sorts a
higher score first and then gives a tie to the **shorter** title — the closer fit for the same
letters. `palette::rank`, added for the ⌘K palette as AITD-667, does that and names
`MacPaletteSearch` in its doc comment. `palette::search` did not: all three of its kinds sorted
with `sort_by_key(|(score, _)| -score)` under a comment saying *"two equal scores stay in the order
they were found"*.

So the core answered one question two ways, and which answer a shell got depended only on which
door it came through — `Rule::PaletteRank` or `Rule::Palette`. Both are documented as the Mac's.

**It was wrong in the shipping table, not only in theory.** With the commands ranked from
`keyboard::ALL`, the query `t` returns eight rows that all score 5, and the table's own order put a
31-character title ahead of a 27-character one.

The three sorts are now one function, `palette::best_first`, so the two doors cannot drift apart
again. It is still a *stable* sort, so an equal score **and** an equal length keep the order they
were found in — found order is the last tie-break, not the first.

Pinned by `palette::tests::task_75a27f7f_an_equal_score_goes_to_the_shorter_name` and
`palette::tests::task_75a27f7f_the_commands_are_ordered_the_same_way`, which asserts the ordering
rather than naming rows that would change whenever a shortcut is added.

### D65 — the palette offers eight of each kind; the Mac offers six

**The core keeps its own number, and this is the open one of the four** (task `75a27f7f`). The
Mac caps each kind at 6; `palette::PER_KIND` is 8, so a full answer is up to 24 rows against the
Mac's 18.

Unlike D64 this is not a correctness difference — nothing is ordered wrongly, there is simply more
of it — and the number is not obviously the Mac's to set. A Mac palette is a floating sheet over a
window; the Windows and web palettes are the same rule rendered in a desktop-sized list, and
`PER_KIND`'s own comment argues the cap from readability (*"a hundred rows is a list, and a list is
what the search box is for"*) without reference to any client.

**Moving 8 to 6 would shrink the palette for every shipped Windows and web client**, so it is
recorded here rather than changed in passing. If the Apple apps want a shorter palette after
adopting `Rule::Palette`, the honest fix is a cap the caller passes, not a constant that silently
means something different per platform.

### D66 — a typed identifier is matched raw, not through `parse_identifier`

**The core keeps its own answer, with a reason** (task `75a27f7f`, recording a decision AWTD2-161
made in code). The Mac compares the **parsed** identifier on both sides — `TaskIdentifiers.parse`
of what was typed against `TaskIdentifiers.parse` of the task's. `palette::search` compares the
typed string against `task.identifier` ASCII-case-insensitively, after using `parse_identifier`
only to decide that the query *looks* like an identifier at all.

The two differ for exactly one input: a padded sequence. `AWTD-01405` finds the task on the Mac
and does not here.

The reason is already in the code at `palette.rs`: this is how the search box has always compared
it (`services::search::search_tasks`), and resolving a padded id in the palette that the search box
does not would be two answers to one question — a worse divergence than this one, and one a user
would meet far more often.

**The commands divergence from the same list is already answered**, and needs no row of its own:
the Mac ranks its own `CommandRegistry` rather than `keyboard::ALL`, which is exactly what
`Rule::PaletteRank` exists for — the scorer alone, for a palette that keeps its own rows. A client
with its own command list asks `PaletteRank`; one that wants the shared table asks `Palette`.

## The multi-list project board (AWTD-1676, 2026-11-14)

Web shipped the project board in AWTD-1660 (astrid-web `docs/PRODUCT_CONTRACT.md` §9): each chosen
list is a row, the project's status columns stay columns. The Mac followed (AITD-674) with Swift
copies of web's pure `lib/project-board-rows.ts` and its own calls to
`GET|PUT /api/v1/projects/{id}/board-rows`, because this crate had neither. It has both now:
`astrid_rules::board_rows` (rules door `boardRows`, `boardRow`) and the commands
`projectBoardRows`, `saveProjectBoardRows` and `projectBoardRow`. The core-first fixture
`contracts/fixtures/board-rows.json` writes web's own test cases out as its expectations.

### D67 — a row is its list's cards under the PROJECT's columns, whatever board the list has

**The core follows web** (task AWTD-1676). This is not a dispute settled toward iOS. The Mac's
mapping was a stand-in for a rule this crate did not have, and its own source says it was waiting
for the core.

- **Web** (`buildSwimlanes`): a row holds the tasks on the row list. Each card's column is
  `getTaskProjectColumnId` against the **project's** columns: Done when completed, its
  `statusRole`'s column when the project has one, and the Inbox otherwise. Which project the row
  list belongs to plays no part, and neither does whether it belongs to one.
- **The Mac** (`ProjectBoardRows.cells`): it asked the core for the row list's **own** board
  (`board {listId}`) and mapped its columns onto the project's by id. A column the project lacks
  sent its cards to the Inbox. A list with **no board of its own** got `columns: []` back, so it
  drew an **empty row**, even when the list had tasks.

The two agree on everything except that empty row. A card's role is a field on the card, so a
foreign column that maps onto nothing and a role the project has no column for are one case, and
both put the card in the Inbox. The core takes web's rule (`board_rows::row_columns`):

1. The columns are the project's (`board_cards::columns_with_rows` over its `customStates`).
2. The cards are the **top-level** tasks on the row list, chosen by membership of that list
   alone. A card on two row lists shows in both rows.
3. A card's column is `board::column_for` against the project's columns. A role the project has no
   column for is the **Inbox**: it is not dropped, because a card missing from the board but
   present in the list is the failure `getTaskProjectColumnId`'s own comment warns about.
4. The **row list's** manual order arranges each column, and its completion filter and window
   decide Done, as on its own board. Top-level only, and Done timed the native board's way, as D43
   records for the single-list board.

**Where this still differs from web:** web's swimlanes keep subtasks and time Done by
`completedAt`. Both are D43's differences, not new ones. The fixture's finished card carries the
same `completedAt` and `updatedAt`, so web and the core answer it alike.

**The saved rows** follow web exactly. `null` means nothing saved, which draws the project's own
domain lists, **oldest first, then by id, a list with no readable creation time last** (ADEV-1278;
web ADEV-1277). It was the order the lists arrived in, which a server read without an order could
change between two visits. The project view's groups, the quick-add List choices and the fallback
default list read the same function, so they share the order. A saved order is never re-sorted.
`[]` is a board emptied on purpose, and it stays empty. Ids this person cannot see, repeats, status rows and labels are dropped. *Add list* offers domain lists that are neither
virtual nor already rows, sorted by name. A save is at most 100 non-empty ids with repeats
removed, refused locally in the server's words. One small judgement call: web's `localeCompare`
and the Mac's `localizedCompare` sort with collation tables, and the core folds case and then
compares as written. The two orders agree for any name without accents.

**Offline:** `projectBoardRows` keeps the last answer in metadata and serves it when the server
cannot be reached (`fromCache: true`). A refusal (403/404) is still an error. `saveProjectBoardRows`
is online only, like web and the Mac. It is a view preference the server checks against what the
person can see, not task data, so it does not go through the Outbox.

### D68 — who may move a list into or out of a project, and create one inside it

**Core-first** (astrid-ios AITD-680; the server enforces the same table in astrid-web AWTD-1702,
and web's client mirrors the fixture in AWTD-1703). Until this, *Create project board* was the
only control any client had, and it always made a **new** project. The server's
`PUT /api/v1/lists/{id}` already took `projectId` (or `null` to detach) and let **any** project
member attach a list. Project membership cascades onto every list in a project (PRODUCT_CONTRACT),
so a plain project member could pull somebody's list in and hand the whole project access to it.
Attaching changes who can see a list, so it now needs both sides' admins.

| Action | The list | The project(s) |
|---|---|---|
| Move a list in, out, or across | owner or admin **of the list itself** | owner or admin of the project it joins **and** of the one it leaves (the list's owner needs nothing of the one it leaves) |
| Create a list in a project | — (the creator owns it) | owner, admin or member |
| Anything, as a viewer or a stranger | nothing | nothing |

- **The list side reads the list's own ownership and membership**, not the role the project
  cascades onto it (`permissions::access_of`, which carries no project). A project admin who is
  nobody on a list may not carry it off. Detaching is a move, so it needs admin of the project
  left, too.
- **One exception: a list's owner may always take their own list out** (ADEV-1579), whatever they
  are in the project it leaves and even when they cannot see it. Everybody in a project reaches
  every list in it, so without this somebody whose list is in another person's project could not
  stop new people reaching it. A list **admin** still needs both sides, and the project a list
  joins still asks for its own admin.
- **A project role** is the project's `ownerId`, then a membership row read case-blind
  (`owner`/`admin`/`viewer`; anything else, including missing, is `member`: presence is
  membership, as on a list). A list in a project the person cannot see can be moved only by its
  owner: for anybody else nothing shows they may leave it.
- **A board's status list** (`listType: "status"`) is a column, never a movable list.
- **Destinations** never include the list's current project, and they are ordered by name,
  case-blind, then id. So is `creatableIn`.

**What moving does to tasks:** they move with the list. A task whose `statusRole` is a custom
state the destination project doesn't define reads as the **Inbox** there (`board::column_for`'s
existing unknown-role rule, D67). Its stored role is **not** rewritten, so moving back restores
it. Saved board rows that name a list that has left the project drop it on the next read
(`board_rows::resolve`, D67).

**The commands:** `setListProject {listId, projectId | null}` is checked locally against this table
(`code: "LIST_PROJECT_MOVE_FORBIDDEN"`). It is applied to the cache at once, so boards and rows
re-derive, and journalled as the list's own PUT. A refusal there puts the cached `projectId` back
and is dead-lettered with the server's words. `createList` takes `projectId` and sends it on the
create, so the list is born in the project in one request (`LIST_PROJECT_CREATE_FORBIDDEN` when
the person is not a member). `listProjectMoves {listId?}` answers the rules door's
`listProjectMoves` over the signed-in person and the cached projects.

### The people in a project (ADEV-1579)

**Core-first**, from astrid-web's `docs/specs/PROJECT_MEMBERSHIP.md` (ADEV-1578), whose rules are
named R1 to R11. The rule is `astrid_rules::project_people`. Its fixture, `project-people.json`, is
the spec's access test matrix for every row a pure rule decides, and `properties.rs` holds what must
be true of any project. Who has access is still `permissions::role_in_list`; nothing here decides it
a second time.

| Rules door | Answers |
|---|---|
| `listRoster {list, userId, projectKind}` | who is on a list, each person once, in two groups (`fromProject`, `onlyOnList`), with their role, where it comes from, and what the reader may do to them |
| `projectPeople {project, userId, projectKind}` | the project's people, and what the reader may do |
| `projectPeopleChange {project, change, userId, projectKind}` | whether one change is allowed, or the API's `code` and `status` |
| `projectAccessChange {lists, from, to}` | who gains and who loses access when lists change project, or the project is deleted (`to` absent) |
| `projectDeparture {project, personId, lists, userId}` | which lists somebody keeps on leaving, and which of those the remover may take away too |

- **`canRemove` and `canRemoveSeat` differ on purpose.** The first is what a screen offers: it is never
  true of somebody the project keeps on the list. The second is what the server asks before deleting a
  seat, which a project member can have as well.
- **`listRoleChoices` name the seat each role needs.** A project member set back to member needs no
  seat, so theirs is deleted (`seat: null`).
- **Refusals come in the API's order**: a stranger is told the project does not exist whatever they
  asked, then the owner is fixed, then the right to manage, then what is wrong with the request.
- **`showsEmail`** is false for a reader on one list only, about people who are there through the
  project. The App leaves the address out.
- **Agents are in a project the way people are** (ADEV-1682, rule R8), and reach its lists by the same
  rule. A member row that is an agent carries `agent: { shared, ownerId }`, and so does an `add`; the
  App reads it from the account's `isAIAgent` and `agent.owner`.
  - A shared agent is added and removed by whoever manages the people; a personal one is added by its
    owner alone, whatever their role in the project (`AGENT_NOT_YOURS`), and removed by them or a
    manager. An agent with neither field is refused: nobody can say who may add it.
  - An agent is always a member, never an admin (`AGENTS_ARE_MEMBERS`).
  - Answers carry `agent: { ownerId, isMine }` on an agent's row and nothing on a person's,
    `canAddOwnAgent` (`projectPeople`) and `canAddOwnAgentToProject` (`listRoster`).
  - `projectDeparture.agents` are the agents that go out with their owner. **The server removes them in
    the same step**; a seat an agent has of its own follows the list's rule.
  - `listRoleChoices` is empty for an agent whose owner is not an admin of that list by a seat of their
    own, so nobody gains a seat through their agent (ADEV-1592).

**The commands** are `projectMembers`, `refreshProjectMembers`, `inviteToProject`,
`setProjectMemberRole`, `removeProjectMember`, `leaveProject`, `setProjectInvitationRole` and
`cancelProjectInvitation`. **They are online only and never journalled**, unlike a list's own members
(D31): a removal that looked done while the person could still read every list would be worse than one
that failed. `previewListMove`, `previewProjectDeletion` and `previewProjectDeparture` say who and what
is affected first, from the cache. `listMembers` gained `roster`; its `members` is still the list's own
seats. `roster.projectName` is the cached project's, or for a guest who cannot read the project, the one
the list's member read gave (ADEV-1637).

**Live** (ADEV-1637), `project_member_added`, `project_member_updated` and `project_member_removed`
carry ids alone, so the people are fetched and cached. Somebody in the project (`listIds`) hears
`synced` with those lists, which a shell already re-reads its screen on; a guest on one list (`listId`)
hears `list`. Whether this account is still in the project is what the projects read says, never a
refused people read: that can also mean the feature is off. `features` answers `projectMembers`, the
flag that shows any of this.

### D69 — an opened list's board is that list's cards (ADEV-3)

`board` with a `listId` drew the list's **project**: every card of every list in it, under the
project's columns. While each project held one list that was the same thing, so nothing showed it.
When four boards (web, iOS, Windows, Android) moved into one project, Jon: *"The Astrid-dev project
has all the tasks in each list in iOS. It should not."* The Mac's list board, which asks `board`
with the selected list, showed the same.

**Now:** a list opened as a board holds **that list's cards**, top-level, in its manual order with
its Done window (D43), under its **project's** columns: what `projectBoardRow` already draws for
one row (D67). Asked with `projectId` alone, or opened from a status list, the board is still the
whole project's.

**Web agreed first:** `project-status-board.tsx` has narrowed the project's domain tasks to the
selected list since its first board (`3d1bc2a8`: "the list is the management entity"). The core was
the outlier, so this follows web. Test: `a_lists_board_holds_only_that_lists_cards_adev_3`.

### D70 — the sidebar's Projects section: which projects, in what order, with which lists

**Core-first, following web** (AWTD-1681; web's `components/TaskManager/Sidebar/ProjectsSection.tsx`,
AWTD-1660, and PRODUCT_CONTRACT §9). Web, Windows and the Apple apps all need a Projects section for
the Project view. Grouping lists under projects in each shell was three chances to disagree, so the
`sidebar` projection now answers `projects: [{ id, name, color, lists }] | null`
(`rows::sidebar::sections`; the rules door's `sidebar`; the App door's `sidebar` command, which reads
the `project_mode` flag and the cached projects).

1. **Which projects:** every project the reader can see (`GET /api/v1/projects`: owned or member),
   **including one with no lists**, which must stay reachable to get its first. `projects` is
   `null` when Project Mode is off (a flag not fetched yet reads as off) or when there are no
   projects, as web draws no heading then. It is never `[]`.
2. **Order:** by the project's name (else its key, web's `name || key`), case folded, then id. It is
   the project's order and the same for every reader, since no per-reader project order exists.
3. **Lists under a project:** domain lists whose **own `projectId`** names it. Board columns,
   labels, milestones and iterations are not places (as in Lists). `Project.lists` is never read:
   it is a nested copy that goes stale when a list moves (D68). Saved board rows are never read
   either: a list dragged onto another project's board is a row there, not a member. A list
   therefore sits under at most one project, repeats collapse to the first, and a list naming a
   project the reader cannot see is only in Lists. The lists are ordered by name like Lists (web
   draws them in arrival order). They are badged like every other entry.
4. **A favourite inside a project** shows in Favorites **and** under its project, as on web. The
   Lists section is unchanged: a project's non-favourite lists stay there too, as on web.
5. **Archived or hidden projects:** the server's `Project` has neither field, so every visible
   project is a row. A field arriving later is a decision to make here.

Locked by `contracts/fixtures/sidebar-projects.json` (8 cases).

### D79 — the "Public Shared Lists" and "Public Lists" sections hide and show (ADEV-885)

**Core-first, following the project sections** (Jon, 2026-12-13: "make Public Shared Lists
collapsible on all interfaces. This should be part of our shared design."). A project section has
had a hide/show chevron since web ADEV-61 (`useSidebarProjectHidden`, `ProjectsSection.tsx`) and iOS
ADEV-57 (`SidebarProjectCollapse`). The two sidebar sections below My Tasks, Favorites, Lists and
Projects get the same behaviour. This is a client-side presentation rule: nothing is added to the
`sidebar` projection or the wire, and the core does not store the state.

1. **Which sections.** Both **Public Shared Lists** (collaborative public lists the reader does not
   own or administer) and **Public Lists** (suggested public lists, copy-only). Decided to include
   Public Lists: it is the same shape (a heading over a short run of rows, then a "See all" link),
   and one that collapsed beside one that could not would be the divergence this rule exists to
   prevent. No reason found not to.
2. **Same control as a project section.** The same chevron component, in the same place (leading
   edge of the heading row), pointing right when hidden and rotated a quarter turn down when shown,
   with the same transition. The project row's chevron is a button apart from the name because the
   name opens a board; these headings open nothing, so the **whole heading row is the toggle's hit
   target**, with the chevron as its indicator.
3. **What hides.** Everything under the heading: the rows **and** the "See all …" link. The heading
   stays, so the section can be shown again. A section the reader has no rows for still draws no
   heading at all (unchanged); hiding never changes which rows are offered or in what order.
4. **Default: shown.** A section is expanded until the reader hides it, as a project's lists are.
   Server-rendered or first-paint markup is the expanded one, so hydration matches.
5. **Where it is stored: per device, never synced, one flag per section**, reusing the project
   sections' mechanism (web: the persisted-flag store over `localStorage`; iOS: its
   `SidebarProjectCollapse` store). Key: `astrid.sidebarSectionHidden.<section>` with `<section>`
   one of `publicSharedLists` or `publicLists` (project sections keep `astrid.sidebarProjectHidden.<projectId>`).
   Only "hidden" is remembered; showing clears the flag. No server field, no Outbox write, no
   per-account scope. A client without a project-collapse store builds one of the same shape.
6. **Accessibility.** The toggle is a button (a real control, focusable, Enter and Space):
   - **Expanded/collapsed state:** `aria-expanded` is `true` when the rows are shown and `false`
     when hidden. On Apple, the `.isButton` trait with an accessibility value of "expanded" or
     "collapsed"; on Windows, the `ExpandCollapse` automation pattern; on Android,
     `stateDescription` of expanded or collapsed.
   - **Label:** names the action and the section, as the project chevron's "Show lists in {name}" /
     "Hide lists in {name}" does: **"Show {section}"** when hidden, **"Hide {section}"** when shown,
     where `{section}` is the heading's own localised text ("Public Shared Lists" or "Public
     Lists"). Each client words these from its own catalog for now, like the project labels; they are not core keys.
   - The chevron icon itself is decorative (`aria-hidden`); the label comes from the button.
7. **Not part of this.** Hiding the whole sidebar (`useSidebarCollapsed`) is a different control
   and is unchanged. The Lists, Favorites and My Tasks sections are not collapsible by this rule.

Clients implement this in their own tasks, each waiting on ADEV-885. Locked by this prose and not a
fixture, since it is state a shell keeps and the core never sees.

### D80 — the sidebar's section order, public caps and My Tasks badge (ADEV-1042)

**Core-first, web's content with iOS's order** (design/EXCEPTIONS.md W9 and AP4). The `sidebar`
projection already decided Projects (D70), Favorites and Lists. It now also answers:

1. **Section order**, `order`: `myTasks`, `favorites`, `projects`, `lists`, `publicSharedLists`,
   `publicLists` — each the name of the field holding the section. A shell walks it and draws what
   is present; it keeps no order of its own.
2. **Lists A–Z** (iOS wins the divergence): by name, case folded. Already the rule.
3. **Public sections**: `publicSharedLists` (collaborative) and `publicLists` (suggested) each
   `{ lists, total, seeAll }`: the lists the reader does **not** own or administer, repeats collapsed,
   in the order the server ranked them, **at most 2** shown (`PUBLIC_SECTION_CAP`); `seeAll` is
   `total > 2`. `null` when nothing is left. They are answered only when the caller says who the
   reader is (`viewerId`) and passes the candidates (`publicSharedLists`, `publicLists`).
4. **Lists drops a public list the reader does not manage**, as web does, again only when `viewerId`
   is given.
5. **My Tasks takes its badge like any entry**: the number in `badges` under its id, else what it
   arrived with. Unchanged; stated here so no shell counts it itself.

The rules door's `sidebar` answers all of it. **The App door's `sidebar` command now answers it too**
(ADEV-1076): the viewer is `currentUserId`, and the candidates are the last `publicLists` answer,
which the core keeps and splits by `publicListType` (`collaborative` is shared, the rest suggested).
Before a catalogue has been fetched, or with no `currentUserId`, it answers as it did: both sections
`null` and Lists drops nothing. A shell therefore calls `publicLists` once (and on refresh) and
reads the sections from `sidebar`. Locked by `contracts/fixtures/sidebar-projects.json`. Client
halves wait on ADEV-1042.

### D81 — the Sort & Filters sheet is iOS's: choices, order and keys (ADEV-1053)

**Resolved toward iOS** (on disagreement follow iOS). `rows::filter_picks` answered its own sheet,
which the Apple apps could not draw from: it lacked two sorts both iOS and web offer, offered a
choice neither does, came in another order, and asked for keys no Apple string carried, some of
which said other words ("Any" where iOS says "All"). Now:

1. **Sort**: auto, manual, when, priority, createdAt, **completedAt** (Recently completed, which
   `filters::sort_by_setting` already sorted by), then **policy** last, offered only when a
   trade-off policy is stated or it is already the saved sort. A project view keeps List second.
2. **In lists**: `public_lists` is offered only while it is the saved value (D61's value stays
   matched; a list already set to it still shows why it is narrowed).
3. **Groups in iOS's order**: completion, assignee, due, priority, assigned by, repeating, in
   lists, then sort.
4. **iOS's keys** for every group title and pick (`lists.sort_by`, `lists.all`, `lists.me`,
   `tasks.priority`…), harvested with iOS's words in all twelve languages. The repeat cadences keep
   the picker's `repeating.*` (D49, D60), which iOS says identically, and "Also in {list}" keeps
   `filter.lists.also_in` (D77). The old `filter.*` / `sort.*` keys a pinned Windows build ships
   moved to the Windows section under their resw names, so its generated resw is unchanged until it
   bumps and draws the new keys.
5. **A pure synchronous rule**: `listFilterOptions { list, lists?, policyStated? }` on the rules
   door answers `{ isFiltered, groups }`, the same groups the `filterOptions` command answers. The
   command offers Policy only when saved (it does not read the policy).
6. **Board state** (`filterHiddenStatuses`, ADEV-1448), after "assigned by", on a list's sheet and a
   project's. Its choices are the board's columns, so the rule also takes the project's
   `customStates`. Every group says its `kind`: `single` (one of `picks`) or `multi`. A `multi` group
   has empty `picks` and its choices in `multi.toggles`, each with `isShown` and the `value` a tap
   writes: the whole comma-separated list of **hidden** column ids, or `null` for "show all".
   `multi.summary` is the closed control's words and `multi.showAll` the row that clears it. **A
   shell leaves out a group whose `kind` it does not know**, never drawing it as a radio group. The
   ids are the filter's (`__inbox__`, `__done__`), not the board's `__virtual_*` ones.
7. **One list of filters** (ADEV-1448): `filters::FilterField`. The sheet's groups, `is_filtered` and
   the matchers all walk it, so a filter added there is on lists and projects in every app that draws
   from the core. Tests hold the list model's `filter*` fields to it.
8. **The project's sheet as a pure rule** (ADEV-1448): `projectViewFilterOptions { projectId,
   savedListIds?, lists?, view?, customStates?, wide? }` answers `{ isFiltered, groups }`, the groups
   the command of the same name answers.
9. **My Tasks has the same sheet** (ADEV-1556): every group a list has but the assignee, which is
   what My Tasks is (D25). Ask either door with the id `virtual:my-tasks`; board state offers the
   columns every board has. The account's preferences gained `filterAssignedBy`,
   `filterHiddenStatuses`, `filterRepeating` and `filterInLists`, each with a list's values. **One
   left out of a write is kept**, so an app that does not know it cannot clear it. Turning one off
   writes its off value (`all`, `dont_filter`, and `""` for board state).
10. **My Tasks alone has "Assigned to me by others"** (ADEV-1731), under the date filter: field
   `includeAssigned`, a preference beside the others and kept the same way. `recent` also shows what
   somebody else assigned to the reader inside the recently-completed window (24 hours in My Tasks),
   and `all` has no time limit; `none`, the default, changes nothing. It gets past the **date filter
   only**, so it adds tasks and never makes `isFiltered` true, shows the "Filtered" line or is
   cleared by it. Who assigned it is `assignedBy`, else the creator, so **a shell that hands the rules
   door its own tasks must ask the server for `assignedBy`** (`?include=assignedBy`). A list and a
   project do not have it: they hold other people's tasks too. Fixture:
   `contracts/fixtures/my-tasks-include-assigned.json`.

Points 1 to 9 are locked by the core-first `contracts/fixtures/list-filter-options.json`. Web's
`filter-options.tsx` offers the same values under its own words until it moves onto the rule.

## The orchestration policy (AWTD-1685, 2026-11-15)

### D71 — one orchestration policy per project, overridable per list, answered by the core

**Core-first.** No client had this rule. Prompt text, env flags and repo scripts answered it:
astrid-web's generated skill hard-codes "Never merge or deploy" (`lib/agent-skill/loop-recipes.ts`),
and Astrid's own loops follow `docs/FIXALL_WORKFLOW.md` → *Autonomy*. The rules are now
`astrid_rules::orchestration`. The rules door's `orchestrationPolicy`, `orchestrationRoute`,
`orchestrationMay` and `orchestrationEscalate` answer them. The design is
[ORCHESTRATION_POLICY.md](./ORCHESTRATION_POLICY.md).

1. **Shape.** A project stores a partial policy (`routing`, `autonomy`, `escalation`), and so may
   each list. Resolving is field by field: the default, then the project's, then the list's. An
   absent key inherits. Under `routing`, `null` means "any agent" and overrides.
2. **The default is today's behaviour.** Every action (`merge`, `deploy`, `migrate` additive and
   destructive, `release`, `spend`) is `never`. Any agent may claim an unassigned Ready task, and
   the first claim wins. Questions go to the list owner. Nothing changes until a policy is stored.
3. **Autonomy floors.** A destructive migration is never answered more freely than an additive
   one. A migration whose kind is not stated is answered as destructive. An agent the list does
   not admit is answered `never` for everything.
4. **Escalation.** `notify` is everyone named, in order and without repeats. `handBack` is the
   Waiting lane's R4 write for the first of them. Naming nobody falls back to the list owner.
5. **Astrid's own boards are one stored policy, not a special case.** In the fixture's
   `astridPolicy`, merge and deploy are allowed, additive migrations are allowed, and destructive
   migrations, releases and spending ask Jon.
6. **Where it runs.** Every native client and astrid-web's Node package have these rules (the
   `orchestration` feature, on by default and forwarded by `astrid-rules-wasm/orchestration`).
   The browser build leaves them out and refuses the kinds by name. Its artifact did not change:
   268,013 brotli bytes before and after, and 269,784 on both sides after the handoff rule merged.

Locked by `contracts/fixtures/orchestration.json` (28 cases). Decided by the agent and open to
Jon's override (ORCHESTRATION_POLICY.md §8): autonomy is per policy rather than per agent, a list
may loosen its project's policy as well as tighten it, a task on several lists is asked with the
board being worked, and choosing which list a piece of work belongs on waits for a caller that
sends a classifier.

## Goal signals (ADEV-269, 2026-11-25): D72, D73, D74 and D75 shipped

Four core-first decisions for "Goals, Guardrails and Signals". The design is
[GOAL_SIGNALS.md](./GOAL_SIGNALS.md); the spec of record is astrid-web's
`docs/specs/GOALS_GUARDRAILS_SIGNALS.md`. D72, D73 and D75 are in the crates (ADEV-273) and D74 is
(ADEV-274), each locked by fixtures. Jon decided the frame (goals stay per project, open
contracts only, a policy recommends and acts only where allowed). The rest was decided by the
agent and is open to his override (GOAL_SIGNALS.md §8).

### D72 — the trade-off policy: four labels and a lexicographic order, answered by the core

**Core-first; shipped (ADEV-273).** A `tradeoff` key in the orchestration policy (D71), resolved
default, project, list, field by field: a layer that names only `risk.reviewAt` inherits the rest
from the defaults (`risk` review `medium` / refuse `high`, guardrail review `0.1` / refuse `0.5`,
`experimentFirst` confidence below `medium` and risk at least `medium`, `minConfidenceToAct`
`medium`, an empty `goalOrder`). `astrid_rules::tradeoff::evaluate` reads an estimate (per-goal
impact with a range, per-guardrail breach probability, a risk level, a confidence) and answers a
label, the reasons for it, and a sort key. The door's rule is `tradeoffEvaluate`.

1. **Labels are fixed:** `do-now`, `experiment-first`, `needs-review`, `dont`, evaluated
   strictest first. A missing or stale estimate is `needs-review`. The rule reads no clock: the
   caller passes `stale: true` once its window has passed (so `evaluate` takes no `now`).
2. **Unknown is never good.** No `risk`, or no `guardrailImpacts` for a project that states
   guardrails (`guardrailsStated: true`), is `needs-review`; no `confidence` is read as low; no
   `goalImpacts` leaves nothing to improve, so `needs-review`.
3. **A built-in estimate (`source: "builtin_llm"`) is capped at `experiment-first`.** It can
   still be `dont` or `needs-review`.
4. **The order is a tuple of integers, smaller first, not a score:** label, guardrails at review,
   the impact band of each goal in the policy's `goalOrder`, risk level, cost, newer first.
   A goal's band is `0` when even its pessimistic end gains (`low` for an `up` goal, `high` for a
   `down` goal), `1` when the expectation gains, `2` for no effect or no estimate, `3` when the
   expectation loses. Unknown cost sorts last; an estimate that is missing or stale sorts after
   every readable `needs-review` one. Nothing is weighted or totalled, so web's DECISIONS.md
   rule 7 (no score column) is not reopened.
5. **No policy stored answers `null`**, and a client draws nothing.
6. **A bad stored value is refused**, as in D71: a level outside `low|medium|high`, or a
   probability outside 0–1, is a `badRequest`.
7. **Build:** the `tradeoff` feature (default on, implies `orchestration`) gates the
   `tradeoffEvaluate` rule; the Node package has it, the browser build refuses it by name.

Locked by `contracts/fixtures/tradeoff.json` (`tests/tradeoff_contract.rs`).

### D73 — three autonomy actions: promote an idea, start an experiment, stop one

**Core-first; shipped (ADEV-273).** `Action` gains `PromoteIdea`, `ExperimentStart` and
`ExperimentStop`, stored as `autonomy.promoteIdea`, `autonomy.experimentStart` and
`autonomy.experimentStop`. Each defaults to `never` (D71.2) and is answered by `may` like the
others, so the resolved policy `orchestrationPolicy` answers carries three more keys under
`autonomy`.

1. **Floor:** `PromoteIdea` is `never` unless the caller passes a label of `do-now` and a
   confidence at or above the policy's `minConfidenceToAct` (`medium` when no trade-off policy is
   stored). On `orchestrationMay` they are `label` and `confidence`, and both must be present for
   either to count. The reasons are `noEstimate`, `notDoNow` and `belowConfidence`; past the
   floor the answer is the policy's own (`reason: "policy"`). `may` takes the estimate as a fifth
   argument, `Option<EstimateRef>`.
2. A built-in estimate requested by an agent is the existing `Spend`. A built-in estimate cannot
   reach `do-now` (D72.3), so it never promotes.
3. `ask` is the server's approval card, bound to a digest of the estimate or experiment snapshot
   where D71's binds a commit.

Locked by new cases in `contracts/fixtures/orchestration.json`.

### D74 — the Pending results lane: a second preset, with rules

**Core-first; implemented (ADEV-274, task 5a).** `PRESET_STATES` gains role `results`
("Pending results"). `testing` is unchanged. `astrid_rules::results` is modelled on the Waiting
lane, and the door answers `resultsWrite` and `resultsSettle` (feature `rules-waiting`, so the
browser build refuses them by name).

1. **Entry needs a condition:** an experiment that has not concluded, or a verification whose
   deadline is ahead. Otherwise `RESULTS_NEEDS_CONDITION`. Entry unassigns and remembers the
   holder.
2. **Passed goes to Done**, through `TaskService::complete`.
3. **Regressing, inconclusive at the deadline, or a source silent past it, hands back** to the
   policy's escalation target (the Waiting lane's R4 write). Nothing rolls back.
4. **A stale source before the deadline stays put.**
5. **§8's R7 changes:** "a task in a preset needs no wait condition" is true of `testing` only
   (amended above).
6. **Never added automatically (Jon, 2026-11-25).** `results` is a preset and only a preset: no
   default board, template or rule adds the column, and rules 1 to 4 apply only to a task in
   one. `available_presets` offers it to a board that lacks it; adding it is one write, as for
   `testing`. A task with result conditions on a board without the column is an ordinary task.
7. **A verification counts for entry only while open with its deadline ahead**, and an experiment
   while open; a concluded one is nothing to wait for. A task in the lane with no condition at all
   is handed back (nothing measures it).

Locked by `contracts/fixtures/results.json` and the `presets/` cases in `waiting.json`.
`board.json` and `statuses.json` were still generated by astrid-web then, so they hold no preset
case; since ADEV-1799 they are generated here and can take one.

### D75 — a `policy` sort that compares a stored key

**Core-first; shipped (ADEV-273).** `filters::sort_by_setting` gains `"policy"`. It compares the
sort key the server stored with each task's current estimate (D72); a task with none sorts after
those with one, in auto order. A finished task sinks, as in every value-based order, and equal
keys tie through `display_order`.

1. **The arm compares and never evaluates**, so the browser build carries no trade-off rules and
   its size budget is unchanged. It is in every build.
2. **A client pinned before this reads `policy` as Auto**, through `sort_by_setting`'s last arm.
3. A task's wire type gains an optional `estimate: { label, sortKey }` (`model::EstimateSummary`;
   `sortKey` is `i64[]`). Absent means unlabelled.

Locked by the `sort/policy-…` cases of `contracts/fixtures/tradeoff.json`, **not** `filters.json`:
that file was generated from web's implementation (`lib/task-sort.ts`), which had no policy sort,
when these were written. It is generated here since ADEV-1798.

---

## Search parsing is canonical here, with no TypeScript beside it (ADEV-305, 2026-11-26)

Canonical: `astrid_rules::parse::search`, asked through the rules door's `searchParse`. Fixture:
`contracts/fixtures/search.json`, generated **here** by `cargo xtask gen-core-contracts` from the
door's own answers (it was generated from web's `lib/search-query-parser.ts`, and `check-contracts`
now treats it as core-owned). Web copies it at the revision it pins.

This is step B of astrid-web's `docs/architecture/CORE_RULES_FALLBACK_RETIREMENT.md` for
`searchParse`:

- **Web has no TypeScript parse any more.** `GET /api/v1/search` asks the core and nothing else. It
  has no browser caller, so there is no second implementation to keep in step.
- **When the core cannot parse** (not loaded, threw, an error envelope, or an answer that is not a
  parse), the route answers **503** with a retryable error. It never guesses a parse: a wrong
  `assignee:` or `list:` filter returns the wrong tasks, which is worse than asking the caller to
  try again.
- **The grammar is unchanged.** Every query in the fixture parses as it did when web generated it;
  only the generator moved. A change to the grammar is made in `parse::search`, regenerated here,
  and copied by web.

## Stuck-task attention is decided here for native boards (ADEV-513, ADEV-514, 2026-12-01)

Canonical: `astrid_rules::attention::task_attention` (ADEV-513), the Inbox float in
`board_cards::column_cards`, and `TaskRow.attention`. They were ported from web's
`lib/task-attention.ts` (spec: astrid-web `docs/specs/STUCK_TASK_ESCALATION.md`); the
fixture `contracts/fixtures/task-attention.json` is generated **here** (core-owned) and records the
expectations of web's `taskAttention` and `floatAttentionFirst`.

- A card has attention only when it is open, in the Inbox (no `statusRole`) or Ready, and its
  `attentionReason` is one the core knows (`agent_stalled`, `agent_wake_capped`, `agent_question`).
  Ready is an agent's handover to a person (ADEV-647 on web, ADEV-648 here). An unknown reason
  answers none and the stored field survives the cache.
- The Inbox and Ready columns draw attention cards first, newest `attentionAt` first, a missing
  time last among them, ties in the order they had. Every other card keeps the manual order after
  them. Other columns never float. A shell shows a Ready card's pill as "Waiting on you · {age}"
  to its assignee and "New question" to anyone else.
- A drop into the Inbox (`board_cards::reorder`) is placed among the cards the manual order
  arranges; the float is never written into it.
- The reason lines and the "Needs you" prefix are the shells' words (web `tasks.board.attention*`,
  iOS `board.card.attention_*`); no core function returns them, so they are not in `strings/`.
  `{age}` is the row's `attention.ageLabel` (ADEV-675): `attention::age_label` of `attention.at`
  against the answer's `now`, null when the row carries no time. A shell reads it and computes
  nothing; web's `ageLabel` is the behaviour it was ported from.
- **A Doing card's `working` label (ADEV-677).** astrid-web ADEV-676 serves `working: { agent,
  device, session, sessionUrl, since, live, heartbeatAt }` on an open Doing task (`Task.working`).
  The row carries `working: { agentName, device, session, sessionUrl, ageLabel, live }`, or null
  unless the task is open, Doing and names an agent (`working::task_working`). `agentName` drops a
  trailing ` Agent` (`Claude Agent` is `Claude`); `ageLabel` is `attention::age_label` of `since`
  against `now`, null with no time. A shell draws `<agentName> · <device> · <ageLabel>` (device
  omitted when null), the session as secondary text or a link to `sessionUrl`, and says "waiting to
  land" when `live` is false. Like attention, the words are the shells' and not in `strings/`;
  the fixture is `contracts/fixtures/task-working.json`, core-owned.

### D76 — the board follows the list's sort and filters (ADEV-695)

A board opened from a list shows the cards that list's view would show, in the order it would show
them (`board_cards::column_cards`, given a `BoardView` through `BoardList::with_view`; the `board`
rule takes `currentUserId` for the assignee filters). The fixture is
`contracts/fixtures/board-view.json`, generated here (core-owned).

- **Filters.** Priority, due date, assignee, repeating, assigned-by and in-lists, by
  `filters::keeps_except_completion` — the list view's own rule minus completion. An unknown value
  keeps the card.
- **Completion is the board's.** Done and its window decide which finished cards show; the list's
  completion filter does not. The other filters still apply to a finished card.
- **Order.** Every sort orders a column through `filters::sort_by_setting`, the rule `rows` draws the
  list view by (ADEV-1810). So `manual` puts the cards nobody has placed after the placed ones,
  newest first, and a list with no saved sort is automatic, whatever manual order it has stored.
  Until ADEV-1810 `manual` left unplaced cards in store order and no saved sort meant the manual
  order, which web's board never did. Done keeps its own order (D43). Cards that need a person still
  float first in the Inbox and Ready, above the sort and outside the written order (ADEV-514).
- **A project's boards** (D78). The flat board is in the flat list's order, no saved sort included.
  A lane keeps its list's manual order, unplaced cards newest first after it.
- **Drops.** `reorder` is computed over the shown cards; a card the filter hides keeps its place in
  the stored order.
- **In lists names a list.** `filterInLists` takes `list:<id>` (a regular list or a label) besides
  `in_list`, `not_in_list` and `public_lists`: the card must also be in that list. A build that
  predates it reads the value as unknown and keeps every card. `filterOptions` offers it since
  ADEV-736 (D77, below).
- **Left to the shell.** Hidden columns are the viewer's own setting on web (ADEV-397), not a list
  field, so they stay a render concern. Swimlane rows (`board_rows`) are unchanged.

### A board's columns for someone outside its project (ADEV-1335, ADEV-1630)

Columns are the project's `customStates`, and the server sends projects only to their owner and
members. A list on a board, public or not, therefore brings its own copy, `boardStates: [{ role,
name, order }]` (web ADEV-1334 and ADEV-1624, `docs/API_CONTRACT.md`), on `GET`/`PUT
/api/v1/lists/{id}` and the live `v1List`.

- **One lookup:** `board::custom_states_of`. A held project wins, even one with no states; else the
  most recently updated list on that board that carries `boardStates`. The board, moves, the status
  menu, the list's Statuses section and the row's status pill (`board_status`) all read it.
- **Absent is not empty.** `GET /api/v1/lists` never sends the key, so the cache keeps the value it
  has. `[]` means the board has no columns of its own. The kept value goes when the list changes
  project, and only then: a list made private keeps it.
- **Opening a list the cache holds** fetches them (`app::opened_lists`). `board`, `rowsForList`,
  `listMembers` and `refreshListMembers` each draw a list, so each counts as opening it. When the
  list is on a board whose project is not held, a background loop reads the list, keeps only its
  `boardStates`, and publishes `synced` naming the list if they changed. The drawing never waits
  for it. The list is not read again for five minutes, or until the next drawing after a failed
  read. A shell that sends none of the four commands, or does not start the background loops, gets
  no fetch.
- **Opening a public list by id** (`publicList`) refreshes the columns of a list the cache already
  holds, and still caches nothing else. A shell that draws a board with the `board` rule and does not hold the
  project passes the list's `boardStates` as `customStates`.

### D77 — the "in lists" filter offers "Also in <list>" (ADEV-736)

`filterOptions` for a list appends to the `filterInLists` group one pick per **other** list the
viewer can see, regular and label lists (not virtual ones, milestones or iterations; the same
`list_picks::is_destination` rule as the list picker), ordered by name ignoring case:

- `value` is `list:<id>` and `titleKey` is `filter.lists.also_in` ("Also in {list}"). The new
  `title` field on `FilterPick` carries the list's **name**, the argument the shell puts in
  `{list}`. It is absent on every other pick, whose key is the whole title. `FilterPick.value` is
  now a `String` (it was `&'static str`).
- **A saved `list:<id>` whose list is gone or unreadable** stays on the sheet as the selected pick
  under `filter.lists.also_in_unavailable` ("Also in a list you can't see"), with no `title`. It is
  not folded into "don't filter", because the rule still narrows by it and a sheet that said
  otherwise would hide why the list is short.
- My Tasks offers none (it has no "in lists" filter). Choosing a pick is an ordinary `setFilter`;
  the D76 rule does the narrowing in the list and on the board.

### D78 — the project view (ADEV-709)

A project opens like a list whose tasks are the tasks of its lists (`project_view`; spec
`astrid-web docs/specs/PROJECT_VIEW.md`, decided by Jon 2026-12-08). The fixture is
`contracts/fixtures/project-view.json`, generated here (core-owned). Rules: `projectView`,
`projectViewNewTask`, `projectViewDrop`.

- **Contents.** The top-level tasks of `board_rows::resolve`'s lists, each once.
- **Sorted by `list`** the answer has one group per list, in that order; a task in two lists is in
  both groups, as a card on two row lists is in both lanes. Each group's board is what `board_rows`
  draws for that list (`column_cards` with that list's manual order); the view's filters apply.
  Otherwise there is one group with no `listId`. `column_cards` reads `list` as "not a column sort".
- **Chips.** Every list the task is in that the viewer can see (`lists` is what they can see), the
  project's lists first in order, then the rest. A group drops its own list's chip; a project with
  one list is never grouped and has no chip for that list.
- **Defaults.** No saved mode or sort: a wide screen opens as a board sorted by `list`, a phone as a
  list with the automatic sort. The answer says which (`viewMode`, `sortBy`).
- **New task.** The group's list; else the list picked in the quick-add List row
  (`pickedListId`, ADEV-930) while it is one of the choices; else the one list
  `filterInLists: "list:<id>"` names, if it is one of the project's; else the default list: the
  chosen one while it is among the project's lists, else the first. The answer is
  `{ listId, choices, offersPicker }`: `choices` are the project's lists in row order,
  `offersPicker` is false in a group (the group is the list) and for a project with one list.
- **Quick add (ADEV-930, iOS ADEV-927 is the design).** Every composer in a project view — the list
  view's and each flat-board column's "+ Add task" — opens the same sheet from its checkbox, with
  rows in this order: **List**, **Who**, **Priority**. Each row is drawn as the task details draw
  that field: its mark on the left (the list, person and `!!!` marks), its choices to the right.
  The List row is a menu that fills its row (the list's dot, its name on one line, a chevron at
  the trailing edge) and is drawn only when `offersPicker`. A pick holds while the project view is
  open and the new task takes that list's defaults (priority, assignee). A lane in a board grouped
  by list has no List row: the lane is the list.
- **Drops.** In a group, the reorder of that list (its manual order). In the flat board, another
  column changes status and the same column writes nothing; no order is stored on the project.
- **Not here.** The sort name `list` in `filters.json` came from web's exporter (its cases are kept
  as they were, ADEV-1798); the server columns for the person's view are astrid-web's.
- **App commands over the store (ADEV-782).** A shell that asks the core (Windows, Android) never
  gathers lists and tasks for these rules (ASTRID.md §0: no business logic in `app/`). It names the
  project:
  - `projectView { projectId, wide, viewMode?, limit? }` builds the view from the store: the lists,
    the tasks of the rows, the cached saved rows and the cached saved view (`sortBy`, `filter*` as
    a list's, `defaultListId`), the current user, now and the offset. No network, so offline is the
    ordinary case. `viewMode` wins over the saved one. The answer is the `projectView` rule's, plus
    `rows` (each drawn task once, in `rowsForList`'s shape: board-card surface in board mode, list
    row otherwise; a group's `chips` say which lists to draw; `limit` windows `rows` only) and
    `isFiltered`.
  - `projectViewNewTaskList { projectId, groupListId? }` answers `{ listId }`, as
    `projectViewNewTask` does, from the saved filter and default list.
  - `moveProjectViewCard { projectId, taskId, column, index?, groupListId?, …waitOptions }` is
    `projectViewDrop` written: the status through the services (a drop on Done completes through
    `TaskService::complete`, Waiting needs its condition), and in a group that list's manual order
    with its sort set to manual. Answers `{ task, list }`, `list` null on the flat board. All of it
    goes through the Outbox.
  - Saving mode, sort and filters is `saveProjectBoardRows { view }` (ADEV-766); nothing new.
  The dispatch tests replay the `projectView` and `projectViewNewTask` cases of the fixture.

## Bulk edit extends the selection; there is no bulk mode (ADEV-696, 2026-12-08)

Canonical: `astrid_rules::selection`, locked by `contracts/fixtures/selection.json` (hand-written
here by `cargo xtask gen-core-contracts` from `crates/xtask/src/selection_cases.json`; web has no bulk selection yet). Asked through the stateless door as `selection` (one gesture)
and `selectionPlan` (which tasks an action reaches), and acted on through the command
`applySelection`. The shells draw nothing new: selected rows use the existing selected style.

- **The selection** is `{ ids, anchor, focus }`, by task id, so a re-sort changes nothing. `focus` is the
  task last selected: the detail pane keeps showing it. The command context reports the count
  (`resolveShortcut.selectionCount`); any count above zero is a selection.
- **Gestures** (fixture `gestures`): a click selects one; shift+click and shift+arrow (`extend`, `step`)
  take the range from the anchor to the target over the displayed sequence, in displayed order; cmd/ctrl+click
  (`toggle`) adds or removes one task and may reach a card in another column (`visible`); escape (`clear`) returns to the focused task.
  A range never leaves the sequence it is asked in (a list, or one board column); with no anchor
  there, the first press is a click. `refresh` after a re-sort or a filter drops what left the view.
- **Acting.** `applySelection { taskIds, action }` expands to the existing single-task command for
  each task, in selection order: one journal entry per task, no batch route. Each task follows its own
  rules (a repeating task rolls forward through `CompleteTask`; a Waiting move needs a condition for
  each task). A task is **skipped**, not half-applied, when it is not found, the person may not edit it
  (any list that allows it), or a Waiting move names no condition and the task has none. The answer is
  `{ applied, skipped: [{ id, reason }], failed, notice }`; `notice` is `{ skipped, reasons: [{ reason, count }] }`
  or null, the data for the one line a shell says. The wording is the shell's.
- **Not here yet.** The Shift and Cmd/Ctrl bindings are in the fixture, not in `shortcuts.json`: that
  file holds the bare keys of `astrid_rules::keyboard` (§2). Touch selection and its collision with drag-to-reorder is the render
  tasks' Decision, as the task says. No selection across lists in one gesture; no cap on size.

### The comment bar's attach menu (ADEV-755)

The entries under the comment bar's paperclip, and their order, are the core's
(`comment_attach_menu`; rule `commentAttachMenu`; fixture `contracts/fixtures/comment-attach-menu.json`,
generated here). iOS, web and Windows each hardcoded it, and web's order (Ask for a decision, then
Attach file) had drifted from iOS's (Ask for a decision, From Camera, From Documents, From Photos).
Input: `surface` (`taskComment` | `listChat`) and `capabilities` (`camera`, `photoLibrary`, both
default false). Answer: `[{ id, labelKey }]`.

- **Ids** are `decision`, `camera`, `documents`, `photos`, `file`; keys are `comment_attach.<id>`.
- **Order**: `decision`, `camera`, then `documents` and `photos`, or `file`.
- **`decision` only on `taskComment`**: a decision is asked about a task, not in a list's chat.
- **A photo library means the split**: `documents` + `photos` (iOS). Without one, a single `file`.
  Never both. `camera` only where the device has one.
- **Left to the shell**: the action and icon behind each id, and the words (the catalog).

### Who may edit or delete a comment (ADEV-1022)

`comment_permissions`; rule `commentAccess`; fixture `contracts/fixtures/comment-access.json`
(generated here). Web's comment menu showed Delete to the author only, while the server also
allows the task's creator, its assignee and anyone who manages a list the task is on (ADEV-1016,
row W7). Input: `userId`, `commentAuthorId` (absent for a system comment) and `task`
(`creatorId`, `assigneeId`, `lists` in the `listAccess` wire shape). Answer: `{ canEdit,
canDelete }`.

- **Edit is the author's alone**; a system comment has no editor.
- **Delete** is the author, the creator, the assignee or a list owner or admin; a system comment
  falls through to the last three.

### The composer (ADEV-943)

What the add-task input shows and does on one surface is the core's (`composer`; rule `composer`;
fixture `contracts/fixtures/composer.json`, generated here; in the browser build too). It composes
the pieces the core already owned — placement, layout and placeholder (`parse::quick_add`), the
list gate (`permissions::can_edit_tasks`), `list_picks`' destinations — so a surface asks once
instead of wiring them itself (web had four "may this person add here" gates; the List row took
four fixes across two repos in a week). Input: `surface` (`list` | `boardColumn` | `project` |
`projectBoardColumn` | `share` | `globalEntry`), `list` (the surface's list; absent for My Tasks),
`lists` (a project's lists, or a share's destinations), `projects` (the projects those lists are in,
with their owner and members, ADEV-1514), `statusRole` (a board column's),
`viewer.userId`, `widthClass` (`compact` | `regular` | `wide`). Answer: `canAdd`, `copyOnly`,
`placement`, `layout`, `placeholder { key, listName }`, `defaults { listId, statusRole?,
followsPickedList }`, `rows`, `afterCreate`.

- **The gate**: `canAdd` is "may edit tasks" on the list (on a surface with several destinations, on
  any one). A viewer by the public fallback (a public list that is not collaborative) cannot add
  but `copyOnly`. Nobody signed in is neither. My Tasks needs only a signed-in viewer.
- **Placement**: `fixedBottom` on a `compact` list, project or global entry (a bar floating over
  the whole one-column screen); `columnFooter` on a `regular` list or project (ADEV-1156: the iPad
  app's bar sits at the foot of the list's own column, beside the message panel, above the keyboard).
  `fixedBottom` cannot say that, because it means full screen width, so the two-pane layout has its
  own value. `wide` stays `inline` (X8: the Mac's list composer is on top); a board column and the
  share sheet are always inline, and so is the global entry above `compact`. Layout follows the
  width class; the placeholder is `quick_add::placeholder`'s answer, and both bottom placements
  answer "Add a task" (`tasks.addTaskPlaceholder`), and so does a `compact` board column (the
  iPhone's, ADEV-1239). A client that draws `columnFooter` opens the
  `#list` suggestions and the options sheet upward.
- **Rows**, in order, ids `list`, `who`, `priority`, `due`. `list` (with `choices`, the
  destinations the viewer may add to) only where there is something to choose: more than one
  destination, or the share sheet; never on `list`. A project with one list has no row and takes
  that list's defaults. `who` follows the picked list (ask `assigneeOptions` for it); the share
  sheet has none.
- **Decided: a due row on every client.** iOS's sheet is the reference (README rule 7), and the
  date is the field people reach for first after the title. Web and Windows add it.
- **`afterCreate`**: `openTask` on a list and the global entry, `stay` everywhere else (iOS: the
  list opens the new task, the board does not).
- **`defaults`** says which list's defaults apply (what `quickAddDefaults` is asked with), the
  column's status role, and whether the picked list replaces the list.
- **Appearance** (`design/tokens.json`, `layout.comfortable.composer-*`, from the 2026-12 audit's
  L13, L15, B1): the field is `input-bg` with a 1 px `input-border`, `radius.md`, padding 13 × 12;
  the assignee face fills its square (scale 1.0); a board column draws no header, outline or
  add-field divider (`board-column-divider-width` 0). The options sheet's detent, the return key and
  the **+** button are in *Interaction and motion* below (ADEV-1015). The sheet's row metrics are
  still not recorded.

### The project view's Sort & Filters (ADEV-786)

`projectViewFilterOptions { projectId, wide }` answers `{ projectId, isFiltered, groups }`, the
shape `filterOptions` answers, filled from the person's saved project view (spec
`astrid-web docs/specs/PROJECT_VIEW.md`, rules 4, 5, 7, 8).

- **`sortBy` gains `list`** (`sort.list`, "Grouped by list"), second after `auto`. It is selected
  when nothing is saved and `wide`; a phone's default stays `auto`.
- **"Also in {list}"** offers the project's resolved lists only (rule 4), not every list.
- **Every filter a list offers is here** (ADEV-1448), "Board state" included: D81, points 6 to 8.
- **Every pick's `field` and `value`** is what `saveProjectBoardRows { view: { <field>: <value> } }`
  takes, so a shell writes a pick back untranslated. Defaults are written as their own values
  (`all`, `dont_filter`, `auto`), as a list's are.
- **`tasks.addTaskToList`** needs no new `strings/windows/` entry: the core section already
  generates it into every Windows `Resources.resw` as `tasks_addTaskToList` (`{0}` = the list),
  and a Windows-section name flattening onto it would be refused by `check-strings`.

### The "Filtered" line (ADEV-1706)

One thin line under a header, only while filters are on, says which ones and takes them off:

> **Filtered:** High priority, Assigned to me  **Clear**

One rule for a list, a project, My Tasks and a saved filter, in list view and on a board
(`astrid_rules::rows::filtered_line`; fixture `contracts/fixtures/filtered-line.json`). A tap on the
words opens Sort & Filters. The gear and the Sort & Filters button do not change, and a search is
not a filter. A shell draws the answer and decides nothing.

Ask it in one of two ways. The answer is the same `FilteredLine` (`wire.json`), or `null` for no line:

- the rule **`filteredLine`** `{ list, live?, view?, lists?, customStates? }`, in every build, for a
  shell that holds the list. `list` is the list as saved for this person; for a project or My Tasks
  it is the saved view in a list's shape, with the id `project-view` or `virtual:my-tasks` (several
  My Tasks priorities are comma-separated in `filterPriority`). `live` is the filters on screen,
  where the shell holds some it has not saved. `view` is `list` (the default) or `board`.
- the command **`filteredLine`** `{ listId | projectId, view? }`, which reads the cache.

The answer is `{ labelKey, filters, textKey?, moreCount?, sentenceKey, hide, clear? }`.

- **When it shows.** When any filter narrows the view, as `isFiltered` says, with two exceptions. A
  board does not apply the completion filter, so on a board that one does not count. A saved filter
  is its own filters, so only what is added on top counts, and only that is named. A sort alone
  never shows it.
- **The words.** `filters` holds every filter that is on, in the sheet's order, each as
  `{ field, titleKey?, title?, shown?, total? }`: say `titleKey` with `title` as its one argument, or
  `shown` and `total` as its two; with no `titleKey`, `title` is the words (a board column's name).
  They are phrases, because "Me" or "High" says nothing away from its group's title. With one filter
  its words are the text. With two, say `textKey` with `first` and `second`. With more, say it with
  `first` and `count` (`moreCount`): "High priority + 2 more". `sentenceKey` takes the same arguments
  (`first` alone with one filter) and is what a screen reader says for the line.
- **Clear.** `clear` is `{ titleKey, sentenceKey, action }`, and is absent where there is nothing to
  clear: the list's default is what hides the tasks. `action` is one of:
  - `{ kind: "changes", changes }`: write these fields to the view and nothing else, so the sort
    stays. `null` clears a field.
  - `{ kind: "returnToDefaultView" }`: `returnToListDefaultView`.

  The command **`clearFilters`** `{ listId | projectId, view? }` does either, wherever that surface
  keeps its filters, and answers the line that is left. On a board it leaves the completion filter.

**Clear goes back to the list's default filters and keeps the sort (ADEV-1713).** Send the list with the
`listDefaultView` the server gave it, `null` included. A person with no sort to lose is returned to the
default. One who chose a sort keeps it, and `changes` holds the default's filters. Where
`listDefaultView` is `null` or absent, `changes` turns the filters off (`docs/LIST_DEFAULT_VIEW.md`,
*Clear on the "Filtered" line*).

**When filters hide every task** the line stays, and the empty state ("No matching tasks") has no
Clear of its own.

**Hide (ADEV-1751).** Every line has `hide`, `{ titleKey, sentenceKey, remember }`. A tap puts the line
away and leaves the filters on. The shell keeps `remember` for that list, project or My Tasks, on that
device. While it keeps something for a view, it asks the rule **`filteredLineHidden`**
`{ list, live?, hidden }` (`list` and `live` as above, `hidden` what it kept), or the command
**`filteredLineHidden`** `{ listId | projectId, hidden }`. The answer is `{ hidden, remember }`
(`HiddenLine` in `wire.json`): whether to leave the line out, and what to keep from now on in place of
what was kept. An empty `remember` means keep nothing.

- **It stays hidden while every filter that is on is one of those remembered.** An added or changed
  filter brings it back, whoever changed it. A sort never does.
- **A filter taken off is forgotten**, so adding it again brings the line back. A shell therefore stores
  `remember` each time it differs from what it kept.
- **One Hide is for the list view and the board.** The rule takes no `view`, and the completion filter
  counts on a board though the line does not name it there.
- **A filter that holds several values** (My Tasks' priorities, board states) is remembered value by
  value, so taking one value off does not bring the line back.
- **Left to the shell:** the storage, and showing a hidden line for 8 seconds after a refresh. Ask only
  once the view's filters have loaded: filters not read yet look like filters taken off, and would be
  forgotten.

Web (ADEV-1750) and the Apple apps (ADEV-1740) each had this rule first. They differed in two places:
Apple never forgot a filter taken off, and compared board states as one value. Both follow web here
(agent, 2027-01-02; Jon can override).

### The surface header and the empty list (ADEV-945)

Two shell patterns that had no home in the core now have one. Both are answered in every build,
the browser's included (rules `surfaceHeader` and `emptyState`; fixtures
`contracts/fixtures/surface-header.json` and `empty-state.json`, generated here).

**`surfaceHeader`** — in: `surface` (`list` | `systemList` | `savedView` | `project`), `view`
(`list` | `board`, a board of a list or of a project), `width` (`compact` | `regular`), `canManage`,
`member`, `public`, `featured`, `sidebarCollapsed`, `chatPaneHidden`, `hasBoard`,
`projectModeOffered` (default true). Out: `[{ id, opens? }]`, the controls in order. Ids:
`sidebarToggle` (opens `sidebar`), `title`, `copy` (`copyList`), `viewSwitch` (`view`), `funnel`
(`sortAndFilters`), `gear` (`listSettings` or `projectSettings`).

**iOS's header since ADEV-997** (iOS wins a divergence; web and the Mac follow):

- **A named list has one control for filters and settings: the gear.** It always opens List
  Settings (Filters is a section there), for anyone with a role on the list, and never changes with
  the current filters: admin access (Members, Admin) has nothing to do with them (ADEV-1185,
  ADEV-1191). A list has no `funnel`.
  System lists, saved views and projects keep the `funnel` (sort and filters are the viewer's own),
  and a board keeps whatever its surface has.
- **No `share` in the header**: sharing is in settings.
- **No `chatToggle`**: on a list `viewSwitch` is the rotator list → messages → board, offered when
  the list has a board or its messages are not pinned beside it (`chatPaneHidden`). A system list
  whose messages are not beside it has it too (My Tasks' messages are the viewer's own channel).
- **`copy`** straight after the title on a featured list, which is otherwise read-only.
- **No board `fullScreen`** since ADEV-1159: it hid the sidebar and the messages pane, and each has
  its own button. A board's header is its list's or project's. A client that kept the state in
  storage ignores it, so nobody is left in a full screen with no way out.
- **Read-only** is a featured list, or a public list the viewer has no role on (neither `canManage`
  nor `member`): no gear, but the rotator still turns to its messages. A member keeps the gear
  (`ListPermissions.canOpenSettings`).
- **A project's gear needs Project Mode** (`projectModeOffered`).
- **`sidebarToggle`** is unchanged: always on a compact width (the sidebar is a drawer), only while
  collapsed otherwise. iOS's own menu button is the header's frame, not one of these controls.
- **Left to the shell**: the icons, the labels (existing catalog keys) and the tokens
  (`layout.<density>.header-control-size`, `header-control-gap`: 16 comfortable, iOS's spacing;
  8 compact, the Mac title bar's).

**`emptyState`** — in: `surface` (`list` | `project`), `system` (`today` | `myTasks` | `assigned` |
`notInList` | `public`), `public`, `memberCount`, `featured`, `listCount`, `listName`, `canAdd`
(default true), `filtered` (default false). Out: `{ messageKey, listName?, art, showAddPrompt }`.
Keys `empty.*` replace web's `emptyState.*`, iOS's `EmptyStateMessage.decide` words and the Mac's
`mac.empty.*`.

- **Order**: filtered, then featured, then a system list's own line, then (a project) no lists /
  project, then (a list) public, shared (more than one member), personal, and a list of unknown
  kind says `empty.default` with its name or `empty.default_no_name`.
- **`filtered` means tasks are hidden, not that a filter is on** (ADEV-1518): the surface has tasks
  and a filter or a search hides every one. A list with no tasks at all sends `false`, filter or
  not. A search that finds nothing sends `true`, with no list named. It answers `empty.filtered` on
  every surface. It wins over `featured` too, whose "this list is empty right now" would be untrue.
  iOS, iPadOS and the Mac had no line to follow: on 2026-12-30 (astrid-ios `e61f429`) a filtered list
  said the list's own empty words, and a search said "Time to get organized!" on iOS and "No results
  found" on the Mac.
- **Nobody who may not add is asked to** (ADEV-1533): with `canAdd: false`, a line that asks for a
  task (`today`, `assigned`, `public`, `shared`, `personal`, `default`, `default_no_name`, `project`)
  becomes `empty.read_only`, with no `listName`. `filtered`, `featured`, `my_tasks` and `not_in_list`
  ask for none and stay. So does `no_lists`, which asks for a list: nobody has anywhere to add there,
  so `canAdd: false` does not mean a read-only seat. **A client has to send `canAdd`**; left out, it
  is true and the words still ask.
- **A project is never silent**: `empty.project` with lists, `empty.no_lists` without (and then
  nowhere to add, so no prompt). Web's dashed box and bare list are retired by adopting this.
- **`art` is `astrid`** (the character beside a speech bubble) on every surface today.
- **`showAddPrompt`** is `canAdd`, not featured, and not a project with no lists. `filtered` does not
  change it: a person may still add to a list whose tasks a filter hides.

**`emptyArt`** (ADEV-1356; fixture `contracts/fixtures/empty-art.json`; a `rules-shell` rule) — how
wide Astrid is beside the speech bubble at the comfortable density. In: `rowWidth`, the art, the gap
and the bubble together, with the empty state's side margins already taken off. Out: `{ art }`.

- **The words come first.** The bubble keeps `layout.comfortable.empty-bubble-min-width` (216, which
  is 184 for the words) and the art takes the rest: `rowWidth − 12 − 216`, never above `empty-art`
  (160) or below `empty-art-min` (96). It was a fixed 160, and at 375 a long word had 123 and split.
- **Phones** (24 margins): 320 → 96, 375 → 99, 390 → 114, 402 → 126, 430 → 154, 436 and wider → 160.
  At 320 the words get 132, so the longest words can still split there.
- **It is the row's width, not the screen's**: a narrow board column gives way the same way.
- **The message does not decide.** Astrid is one size on a screen in every language.
- **The compact density does not ask**: its art is already 96.
- **Web lays it out in CSS** from the same tokens:
  `clamp(empty-art-min, 100% − space-12 − empty-bubble-min-width, empty-art)`.

**Tokens**: `layout.<density>.header-control-size` and `header-control-gap`, and for a picker
`picker-row-min-height`, `picker-row-gap` and `picker-sheet-radius`. These are **not verified
against iOS**: no iOS checkout was available when they were added. They follow the existing row
and hit-target tokens (44 comfortable; the Mac's compact density smaller), and the first client
task to adopt them confirms or corrects them against `astrid-ios`.

### The settings of a list and of a project (ADEV-1686)

Rules `listSettings` and `settingsParts`, in every build; fixture `contracts/fixtures/list-settings.json`.

- **One table, asked with `settingsFor`**: `list`, the default, or `project`. Same tabs, same order,
  same section ids and strings. A request that does not say is for a list and answers as it did
  before, so a client moves when it re-pins.
- **Every tab, section and row states `Serves`**: `Both`, `ListOnly(reason)` or
  `ProjectOnly(reason)`. It is a required field, so a new section that has not decided does not
  compile. `adev_1686_a_list_and_a_project_differ_only_with_a_reason` compares the two answers, and
  the fixture's `oneSided` lists the allowed differences for a client's own test.
- **A project's tabs** are Members, Admin, and Project & Agents. Filters is a list's (a project's
  funnel is in its header) and so is Insights (it measures one list). The list's order holds: Project
  & Agents is last.
- **Project & Agents** leaves out which project the list is in, board on or off, and "Create a
  project". The project key, board columns and rows, goals and guardrails, connected services, how
  ideas are judged, AI agent and agent policy are the same for both.
- **Admin** has the name, the color, which lists are in the project, and "Delete project".
- **`settingsParts`** says what is inside two of those sections, in order: `people`, `sharedAgents`,
  `ownAgents` and, on a list, `privacy` in Members; `agentsAlive` in AI agent. It is a rule of its own
  because adding them to the layout would change the answer a list already gets. In: `settingsFor`,
  `listKind`, `canEditSettings`, `canEditTasks`.
- **Ignored for a project**: `inProject` (it is in itself) and `listKind`.
- **The layout says what is offered, not who may press it.** Only the owner may delete a project, and
  who may add people or agents is `projectPeople`'s and the agent rules' answer.

## Interaction and motion, read from the iPhone and iPad apps (ADEV-1015, 2026-12-20)

Colours, sizes and layout were tokens already. How Astrid **moves and responds** was not, so each
client made its own (Jon, 2026-12-20: mobile web should work almost exactly like the iPhone app,
tablet web like the iPad app). This section is that behaviour. Every value was read from the
astrid-ios source at `origin/main` `dba1710c`, and each one cites its file (paths are under
`Astrid App/`). The numbers are tokens in `design/tokens.json`, generated for every client:
`motion.*`, `state.*`, and two new sections, **`gesture.*`** (lengths in points, speeds in points
a second, durations in `-ms`) and **`timing.*`** (milliseconds). Web reads
`--astrid-gesture-*` / `--astrid-timing-*` (unitless) or `tokens.resolved.json`. Apple reads
`AstridTokens.Gesture` / `.Timing`, Android `AstridTokens.Gesture` / `.Timing`, and Windows
`AstridGesture*` / `AstridTiming*`.

**Width classes**, as the composer uses them: `compact` is the phone's one pane, `regular` the
split layout (every iPad, and a phone regular in both size classes, such as an unfolded foldable:
`Core/Layout/iPadPaneLayout.swift` `usesSplitLayout`), and `wide` the split layout with the list
picker pinned as a third pane. A row below that does not name a class holds in all three.

**The one size-class definition** (ADEV-1021). iOS decides the class by device, not by width:
every iPad splits (`usesSplitLayout`), and an iPad shows the third pane in landscape (window wider
than tall, the keyboard ignored) when the person's setting allows it
(`Views/Tasks/iPadTaskManagerView.swift`, `Core/Layout/iPadPaneLayout.swift`). A client that only
knows its width reproduces that with two thresholds, each the width of the window, in points or CSS
pixels:

| Class | Width | Why this number |
|---|---|---|
| `compact` | below `layout.size-class-regular-min-width` (744) | 744 is the narrowest iPad (iPad mini, portrait). Every iPhone in portrait is narrower |
| `regular` | from 744, below `layout.size-class-wide-min-width` (1100) | every iPad in portrait is 744 to 1032 wide |
| `wide` | from 1100 | every iPad in landscape is 1133 or wider. Equal to `layout.three-column-breakpoint`, which stays as its alias for the Mac |

The class picks the layout **and nothing else**. A narrowed desktop window is `compact` and gets
the phone's layout, but it keeps the pointer's input model. A client decides touch gestures (row
swipes, pull-to-refresh, the edge drawer) by whether the pointer is coarse, never by user agent and
never by the class. An iPhone in landscape is wider than 744 and still `compact` on iOS, because it
is not an iPad. A width-only client draws it `regular`, and that is accepted.

**A system default is not a value.** Where iOS hands a behaviour to UIKit without setting a number
(a navigation push, a sheet's drag-to-dismiss), this section says what UIKit does. Any number not
yet measured in the running app is marked **(to measure)**, and astrid-ios' follow-up task records
it. Until then a client uses its platform's own native transition for those rows, which this file
already allows.

**How the UIKit numbers were measured** (ADEV-1027, 2026-12-20, iPhone 17 simulator, iOS 27.2
build 24B8117; astrid-ios `Astrid AppUITests/UIKitMotionMeasurementUITests.swift`). An XCUITest
action returns only once the app's animations are idle, so a transition cannot be watched frame by
frame. A duration is the action's own time less a tap on the status bar that starts nothing, the
median of three to five runs, good to a few tens of milliseconds and rounded to 10. A threshold is
found by stepping: a drag held still before release at a series of fractions, a press of a series
of lengths. A dim is read from screenshot pixels. The same limit means a curve is not observable,
so none is recorded. These are UIKit's values on that release, not Astrid's choice: a later iOS may
move them, and the test re-measures.

### Navigation

- **compact: a task opens by a push**, a list row and a board card alike (DS30). Nothing zooms out
  of the row: `DetailPanelChrome.zoomsFromRow` answers `false` (`Core/Layout/DetailPanelChrome.swift`).
  The push is the `NavigationStack`'s own (`Views/Tasks/TaskListView.swift`, `navigationDestination`).
  Back is the back button or UIKit's interactive swipe from the leading edge. The push takes
  `timing.nav-push-ms` (400) and the back button's pop `timing.nav-pop-ms` (290). The interactive
  pop, released without a throw, commits past `gesture.nav-pop-commit-fraction` (0.5) of the width
  and otherwise springs back. The curve is UIKit's own and could not be observed (below), so a
  client uses its platform's native ease for it. *Measured on the iPhone 17 simulator, iOS 27.2
  (24B8117), ADEV-1027.*
- **What stays in place:** nothing slides over the list's header, because the header belongs to the
  list screen and goes with it (`SurfaceHeader`, `Views/Components/FloatingHeaderChrome.swift`; the
  navigation bar is hidden there). The details screen has its own inline bar, and its comment bar
  sits at the bottom of that screen.
- **regular and wide: a task opens in the panel beside the list** (DS7, DS32). The panel opens
  over `motion.panel` with an ease-out and **no slide**, only a fade where it belongs
  (`panelOpenSlide` is 0, ADEV-862). Its arrow follows the row over `motion.fast`. Tapping the open
  row or card closes it (`DetailPanelTap`). On regular and wide a list row's selected state changes
  at once, with no animation (`TaskListView.swift`, `.animation(nil, value: selectedTaskForPanel?.id)`).
- **The sidebar on compact is a drawer under the content** (`Views/MainTabView.swift`, `iPhoneLayout`):
  - **Open.** The content slides right by `state.drawer-width-fraction` (0.85) of the screen. Under
    it the sidebar grows from `state.drawer-sidebar-scale` (0.95) to 1, rises `state.drawer-sidebar-rise`
    (20) to 0, and fades in from `state.drawer-sidebar-opacity` (0.8), all with the drag's progress.
  - **The content while open:** opacity falls by `state.drawer-content-dim` (0.3), saturation by
    `state.drawer-content-desaturate` (0.5), and a black shadow at `state.drawer-content-shadow-opacity`
    (0.3) (radius 10, x −5) grows with progress. It stops taking taps once progress passes
    `state.drawer-content-inert-progress` (0.95).
  - **Opening and closing** run on `motion.drawer-spring`. Opening dismisses the keyboard first. A
    light haptic lands once the spring settles, after the spring's own 250 ms
    (`Views/Board/SidebarDrawer.swift`, `settleDelay`).
  - **Gestures.** A swipe opens it: rightward, more horizontal than vertical, starting after
    `gesture.swipe-min-distance` (20). It commits past `gesture.swipe-commit-distance` (80), or a
    predicted end past `gesture.swipe-commit-predicted` (200) (`Core/Layout/MobileListSwipeGate.swift`,
    `isRightwardSwipeGesture`). From the leading edge it commits past 80 or above
    `gesture.edge-commit-velocity` (300) (`shouldTriggerLeadingEdgeSwipe`). To close, drag the exposed
    15% strip leftward after `gesture.drawer-drag-min-distance` (10). It closes past
    `gesture.drawer-close-distance` (100) or a predicted `gesture.drawer-close-predicted` (200), and
    otherwise springs back on `motion.spring`. A tap on the strip also closes it.
  - **Who owns a horizontal swipe** is `shouldListSwipeOpenSidebar` / `shouldBoardSwipeOpenSidebar`:
    a list view's swipe opens the sidebar, and a board's carousel owns horizontal pans except at its
    first column.
- **regular: the details panel closes on the same rightward swipe** (`shouldSwipeCloseTaskPanel`).
  A swipe that starts on sideways-scrolling content (a decision grid) scrolls that content instead,
  unless it starts within `gesture.edge-zone` (20) of the screen's leading edge.
- **Board paging:** compact pages one column per screen, and regular snaps to each column's leading
  edge. A light haptic marks each snap (`Views/Board/PagedBoard.swift`). Scrolling the board to an
  opened task's column runs on `motion.spring`.

### Sheets

| Surface | Detents | Source |
|---|---|---|
| The composer's options (list, who, priority, due) | `state.quick-add-sheet-detent` (0.75), then large; drag indicator shown | `Views/Tasks/QuickAddTaskView.swift` (ADEV-927) |
| Project settings, edit project, assignee picker, waiting condition | medium, large | `ProjectSettingsSheet`, `EditProjectSheet`, `InlineAssigneePicker`, `WaitingConditionPrompt` |
| A comment's sheet, a new project, sign-in options | medium | `CommentSectionViewEnhanced`, `ListProjectViews`, `LoginView` |
| Date, time and repeat pickers, list editing | large | `InlineDatePicker`, `InlineTimePicker`, `InlineRepeatPicker`, `ListEditView` |
| The sign-in prompt | a fixed 380, drag indicator shown | `SignInPromptView` |

- **Drag to dismiss** is UIKit's on every sheet. The only sheet that turns it off is the image picker
  while it crops (`interactiveDismissDisabled`). A sheet rises over `timing.sheet-present-ms` (350).
  Released without a throw, a drag down closes it past `gesture.sheet-dismiss-fraction` (0.5) of
  its height and otherwise springs back. Behind it the screen darkens by `state.sheet-backdrop-dim`
  (0.2: black at 20%, so white reads 0.8). *Measured on the iPhone 17 simulator, iOS 27.2,
  ADEV-1027, on the composer's options sheet at its 0.75 detent.*
- **Keyboard and sheets:** the composer closes the keyboard before it opens its options sheet, so the
  sheet never opens over the keys (`QuickAddTaskView.swift`, 42013da7).

### Rows

- **Tap.** compact pushes the details. regular and wide open the panel, as above. While touch
  selection is on (ADEV-750), a tap adds the row to the selection or takes it out.
- **Long press opens the context menu** (`Views/Tasks/TaskRowView.swift`, `.contextMenu`): Select
  and the selection's actions, then *Copy task id* when the task has one. The menu opens on a press
  of `gesture.context-menu-press-ms` (400); a shorter one is a tap (iPhone 17 simulator, iOS 27.2,
  ADEV-1027: 390 ms opened nothing, 400 ms the menu). A long press Astrid times itself is
  `gesture.long-press-ms` (500): a sidebar list row (`Views/Lists/ListRowView.swift`), with a medium haptic.
- **Swipe** (D80 below). A task row has **no** swipe actions, so no swipe deletes a task (ADEV-1262).
  A rightward swipe on a list belongs to the drawer.
- **Reorder:** in a list, press, hold and drag, which is the list's own move (`.onMove`). Dropping on
  a row nests the task under it (`TaskRowNestingDrop`). On a board, a card drags across columns, and
  one drop target per column takes the release point against the cards' frames
  (`Views/Board/BoardColumnView.swift`).
- **Completing:** the checkbox pops to `state.complete-pop-scale` (1.28) and back after `motion.fast`
  (DS16). Completing gives a success haptic, and reopening a light one (`TaskRowView.swift`,
  `handleLeadingTap`). A tap that opens the quick changer instead (somebody else's task, D62) gives
  no haptic.
- **Pressed state:** a sidebar row fills with `bg-active` and scales to `state.press-scale` (0.98)
  over `motion.press` (`ListRowView.swift`, `ListRowButtonStyle`).

### D80 — no swipe deletes a task, on any platform

**Changed 2026-12-25 (Jon, ADEV-1262).** A list row used to offer a trailing Delete, performed by a
full swipe with no confirmation and no undo. It was confused with the horizontal swipe that opens the
sidebar, and tasks were deleted by accident. So **a task row has no swipe actions on any client**. A
task is deleted from its details, or from a selection, which asks first; `selection::plan` still
decides who may. The rule `rowSwipe` answers it as data (ADEV-1100, below).

### A task row's swipe actions (ADEV-1100)

`row_swipe`; rule `rowSwipe`; fixture `contracts/fixtures/row-swipe.json` (generated here; in the
browser build too). D80 as data, for clients that draw their own swipe (web's phone and tablet
rows, ADEV-1089; Android). Input: `row` in the `selectionPlan` target shape (`id`, `canEdit`,
`found`; absent is yes) and `surface` (`list`, the default, or `board`). Answer: `{ leading,
trailing }`, each a list of `{ action, tone, fullSwipePerforms, labelKey }`, nearest the edge first.

- **Both lists are always empty** (ADEV-1262), on a list and on a board, whoever is looking.
- **Empty means nothing is offered**: the row does not move under a horizontal drag. The answer keeps
  its shape, so a client that draws what it is told needs only the new revision.
- **The distances are tokens, not part of the answer** (`gesture.swipe-min-distance`,
  `gesture.swipe-commit-distance`, `gesture.swipe-commit-predicted`), and the drawer's swipe uses
  them. The fixture's `thresholds` names them.

### When the live-updates connection closes, and what the return asks for (ADEV-1673)

`live_updates`; rules `liveConnection` and `liveResume`; fixture
`contracts/fixtures/live-updates.json` (generated here; in the browser build too). An open
connection costs the server whether or not anybody is looking, and the iPhone and iPad app held 82%
of that time (ADEV-1426, approved by Jon on 2026-12-28).

- **It closes after 5 minutes hidden, or 30 minutes on screen untouched.** Being shown counts as a
  use. A use while hidden does not.
- **Showing or touching the app connects again at once**, also when the stream was waiting out a
  failed attempt.
- **A native client reports one word**, `reportActivity { activity }`: `active`, `idle` or `hidden`.
  `astrid_core::realtime` keeps the clock, closes and connects. A client that reports nothing keeps
  its connection as before.
- **The return asks `since` 30 seconds before the last ping**, on every reconnection. A change made on
  another server can arrive up to 15 seconds after a ping sent later than it. Events the overlap
  repeats are dropped. The moment does not move on at `connected`, which is sent before the replay.
- **The server replays 15 minutes.** When `since` is further back than that, which is 14 and a half
  minutes after the last ping, the answer is `readEverything`. Native clients hear
  `{"change":"streamResumed","readEverything":true}`: sync, and read the open thread or chat again.
- **Time away is the server's clock**, read off its frames. The clock that decides when to close
  counts the time a phone was asleep.
- **Paused is not failed.** `stream` changes and `streamState` carry `paused`. The background pass
  stays at 10 minutes instead of one, and a chat panel polls nothing. Otherwise closing the
  connection would cost more requests than it saved.
- **Push notifications and reminders do not use this connection.**

### Personal agents: their name, and who may give them work (ADEV-1376)

`personal_agents`; fixture `contracts/fixtures/personal-agents.json` (generated here; in the browser
build too). "Jon's Claude" belongs to Jon and runs on his computer and plan, so Jon decides who may
give it work, list by list (Jon, 2026-12-28). The shared built-in agents (`claude@` and the rest) have
no owner, are not asked about here, and keep their rules.

An agent is `{ id, ownerId, owner, kind, name, workFrom, projectWorkFrom, isConnected }`. `workFrom` is
the owner's choice **for the list being asked about**, and `projectWorkFrom` the one for the project
that list is in (ADEV-1682).

| Rule | Answers |
|---|---|
| `mayGiveWork` (`actorId`, `agent`, `list`, `people`) | `{ allowed, reason }` |
| `mayAddAgent` (`actorId`, `agent`, `list`) | `{ allowed, reason }` |
| `personalAgentPicker` (`actorId`, `agents`, `list`, `people`) | the rows to show, each with `canPick` and `reason` |
| `personalAgentName` (`agent`, `people`) | `{ chosen, owner }`, or a pattern `key` with `owner` and `agent` |
| `personalAgentWorkFrom` (`chosen`, `scope`) | the owner's setting as rows, for a list or, with `scope: "project"`, for a project |

- **Giving it work.** The owner may, where they can edit tasks. Anyone else who can edit may only when
  the owner chose `everyoneOnList`. The list's owner and admins get **no** exception. Missing or
  unknown settings read as `onlyMe`.
- **In a project** (ADEV-1682) the owner chooses once for all its lists. That choice counts where the
  agent is in `list.project.members` and has no row in `listMembers`; an own seat's choice wins on its
  list, and one with nothing chosen is `onlyMe`. The wire value stays `everyoneOnList`, and means
  everyone who can edit the list in question, its guests included.
- **A viewer never may**, its owner included. This asks for a real role (`has_explicit_list_role`), not
  `can_edit_tasks`, which also lets a passer-by add tasks to a public collaborative list.
- **Another agent** handing work over is judged as itself, so it needs the owner's yes too.
- **Adding it to a list**: its owner, on a list they can edit. Nobody adds somebody else's.
- **A task on several lists** is asked one list at a time: the owner's yes on one says nothing about
  another.
- **The picker** shows the ones that are on the list, by a seat or through its project (as ADEV-1190
  settled), mine first. One that
  can't be picked stays, with the reason. An agent known to have no connection can't be picked.
- **The name** is the owner's first name and the kind; the full name when somebody else in `people`
  shares the first; the email address when they share both, or there is no name. `owner` comes beside a
  chosen name too, because anybody may call their agent "Jon's Claude". The pattern is translated
  whole. French and Russian put the owner in brackets, since names elide or decline there.
- **The words** are `agents.personal.*` in `strings/`.
- **In a client** (ADEV-1382) the server has already asked these rules: `/users/search` puts `agent`
  (`kind`, `owner`, `name`, `isMine`, `canAssign`, `reason`) on each personal agent. `assigneeOptions`
  keeps it on the option's `user`, puts your own first among the agents, and answers
  `isAssignable: false` when `canAssign` is false. `registerCustomAgent` with `agentKind` makes one;
  `updateCustomAgent` changes its name, `workFrom`, keyed by list id, or `projectWorkFrom`, keyed by
  project id.

### Who answers a chat message as Astrid (ADEV-1292)

`astrid_reply`; rule `astridReply`; fixture `contracts/fixtures/astrid-reply.json` (generated here;
in the browser build too). The message POST does not start her reply, so the client that sent the
message asks this rule, then asks for the reply. Input: `content` as sent, `listId` (absent,
`my-tasks` or `virtual:my-tasks` is My Tasks), `onDeviceChosen` and `onDeviceAvailable`; absent is
no. Answer: `{ responder, prompt }`.

- **`@Astrid` is hers in any conversation**, and **every message in My Tasks is hers**. This was all
  of iOS's rule (`OnDeviceAstrid.isAddressed`), and the Mac app shares its code.
- **So is every message in a list with one person in it, and one straight after a question of hers in
  any list** (ADEV-1557, Jon, 2026-12-30). Neither holds when the message mentions somebody else.
  Two inputs say so, and a client that leaves one out gets the older answer for that half:
  - `list`: the list in its wire shape (`ownerId`, `privacy`, `publicListType`, `listMembers` with
    each `user`). Agents are not people. A member with no `user` counts as a person, and a public
    collaborative list never has one person.
  - `previous`: the message this one replies to, or else the one just before it, in its wire shape
    (`content`, `clientRequestId`, `author`). It is a question of hers when she or an
    `astrid-reply:` request wrote it and a sentence in it ends in a question mark.
- **`onDevice`** when the on-device model is chosen and can run; **`server`** otherwise, asked with
  `requestAstridResponse`, passing `prompt` as its `content` and the sent message's id. A client with
  no on-device model leaves both flags out.
- **`prompt` is the message without its mentions.** When nothing is left, the answer is `nobody`.
- **A client on the whole core does not ask for the reply itself** (ADEV-1301). It sends
  `sendChatMessage` with `askAstrid`, whose `onDeviceChosen` and `onDeviceAvailable` are this rule's
  (`{}` for a device with no model). The core fills in `list` and `previous` from its cache. When the answer is `server`, the question is queued in the
  Outbox behind the message and goes out with the server's id, on a later launch if need be. Its
  failure never fails or resends the message. When the answer is `onDevice` nothing is queued, and
  the device answers. **The decision comes back with the message**, as `astridReply`
  (`{ responder, prompt }`), and the client acts on that one: it does not ask the rule again
  (ADEV-1562). The core looks accounts up that the client may not hold, so a second answer could
  differ, and the message would be answered twice or not at all. **`askAstrid` left out asks nobody**, so a client that still sends
  `requestAstridResponse`, or answers on the device without saying so, is not doubled by a re-pin.
- **A device that was to answer and could not** sends `requestAstridResponse` after all, with the id
  `sendChatMessage` gave it (ADEV-1303). While that id is temporary the question is queued like the
  one above, and asked once with the server's id.
- **Web's first rule differed in two places** (ADEV-1290), and iOS won both. Web answered every
  message in a private list only its owner is in, where iOS waited for a mention; ADEV-1557 brings
  that back for every client. In My Tasks, web
  stayed quiet when another agent was mentioned, where iOS still asks her.

### Which view a chosen list or project opens in (ADEV-1240, ADEV-1690)

`list_opening`; rule `listOpening`; fixture `contracts/fixtures/list-opening.json` (generated here;
in the browser build too). Input: `hasBoard`, `wide` (the wide size class), `touch` (the primary
pointer is a finger) and `namesTask`; absent is no. Answer: `{ view }`, one of `board`, `list` and
`keep` (leave the view as it is).

- **A phone or tablet opens a project's list on its board**, every time it is chosen, upright or on
  its side: iOS checks neither the size class nor the orientation (`TaskListView.swift`,
  `.onChange(of: selectedListId)`).
- **A wide window with a mouse keeps the view last used**, as the Mac app does (`MacRootView.swift`,
  `contentMode`). The finger tells it from a tablet on its side, which is as wide.
- **A narrow window with a mouse** has the phone's layout, so it opens the board as a phone does.
- **A list with no board** opens as rows, and **a link that names a task** opens that task's
  details and leaves the view alone.
- It answers only the moment of choosing. Within the list the person switches freely.
- **A project** (ADEV-1690) is asked about with `openingFor: "project"`, `wide` and `savedView`
  (`board`, `list` or absent: what this person saved for it). It opens in the saved view, else a
  board on a wide screen and a list on a phone. That is D78's answer, from the same function
  `projectView` draws with, so the two cannot disagree. It differs from a list because a project's
  view is saved per project; `hasBoard` and `touch` are ignored. A link that names a task is `keep`,
  as for a list. `openingFor` left out is a list, which ignores `savedView`.

### Projects in the command palette and the `@` list (ADEV-1690)

- **Palette.** Rule `palette`; fixture `contracts/fixtures/palette.json` (generated here; in the
  browser build too). `projects` are matched on their name, or their key when they have no name, and
  ranked as every other kind is. Rows have `kind: "project"` and come after the lists and before the
  tasks, eight at most. Choosing one opens the project in the view `listOpening` answers.
- **A caller that sends no `projects` gets no `project` rows**, so a client meets the kind only when
  it is ready to open one. The app command `palette` takes `projects: true` for the same reason, and
  answers them only with Project Mode. A client that calls the rule sends none without Project Mode.
- **`@`.** Rule `mentionCandidates`; fixture `contracts/fixtures/mention-candidates.json`. `projects`
  carry their `owner` and `members` with each `user`. After a list's own people come the owner and
  members of the project that list is in, each person once. Nobody from the project's other lists is
  offered: they are not on this one.
- **They hear about it.** astrid-web notifies whoever a comment mentions by id, in the app and by
  push (`lib/comments/post-comment-side-effects.ts`), however they reach the list.
- **The app command `commentSuggestions`** reads the cached projects, so a native shell that uses it
  offers them on its next re-pin with nothing new to send. A guest on one list cannot see the
  project, so for them it takes the people the list's member read named, without addresses (R9). A
  client that calls the rule itself does the same.

### Headers

- **No large title collapses on scroll.** The list's header is the floating `SurfaceHeader` card,
  pinned above the rows in the same stack (`TaskListView.swift`, `floatingHeader`), with the system
  navigation bar hidden. It stays put, and the rows scroll in the space below it. Its
  chrome is the header surface with a black 8% shadow (radius 4, y 2), inset 8 to the rows' margin
  (`FloatingHeaderChrome`). The controls are `surfaceHeader`'s (ADEV-945, ADEV-997).
- **Details and settings screens** use an inline title (`.navigationBarTitleDisplayMode(.inline)`).
  The public-list browser is the one large title (`Views/Lists/PublicListBrowserView.swift`).

### Keyboard

- **The focused field stays above the keys, and the page is never shoved.** The composer and the
  task's comment bar sit in the screen's bottom inset (`safeAreaInset(edge: .bottom)`,
  `TaskDetailViewNew.swift`). They ride up with the keyboard, and the content above shrinks to the
  room that is left rather than moving. On iPad a floating keyboard takes no room at all, and a docked one's room is measured by
  the app and moves with the keyboard's own animation duration (`Core/Layout/QuickAddInputHeight.swift`,
  `ignoresFloatingKeyboard`, ADEV-963).
- **The composer grows** up to the room between the top safe area and the keyboard
  (`quickAddMaxInputHeight`), never past it.
- **Return, per field:**
  - The composer: return adds the task and keeps the keyboard up for the next one. Return on an empty
    field closes the keyboard. The **+** button adds the task and follows the composer's
    `afterCreate`: on a list it closes the keyboard and opens the new task (`QuickAddTaskView.swift`).
    The button is `plus.circle.fill` at `title2` in the accent, muted while the field is empty. It
    shares one slot with the microphone, which shows while the field is empty (ADEV-808).
  - A subtask field: return adds the subtask (`SubtasksSectionView`).
  - A project field: **Done**, which commits (`TaskDetailProjectFieldsRows`).
  - The server address: **Go** (`ServerPickerSheet`).
- **Dismissing the keyboard:**
  - Task details and chat close the keyboard interactively as they scroll (`scrollDismissesKeyboard(.interactively)`).
  - A downward drag on the composer or the comment bar of more than `gesture.keyboard-dismiss-drag`
    (10) unfocuses it.
  - Opening the drawer closes it.
- **The comment bar gives way to another field.** In task details, while another field owns the
  keyboard (the description, a subtask), the comment bar collapses but keeps its draft. It decides
  `timing.comment-bar-settle-ms` (150) after focus moves, then animates over `motion.medium`.
  Focusing the comment box scrolls the details to the bottom over `motion.panel`
  (`TaskDetailViewNew.swift`).

### Feedback

| Haptic on iOS | When | Source |
|---|---|---|
| Success | completing a task; adding a task; sending a comment or message; completing a reminder in triage | `TaskRowView`, `QuickAddTaskView`, `RichTextInput`, `ReminderTriageView` |
| Light | reopening a task; the drawer settling open or closed; a board column snapping; picking a priority, assignee or time; tapping a sidebar row; opening the composer's options | `TaskRowView`, `SidebarDrawer`, `PagedBoard`, `PriorityButtonPicker`, `InlineAssigneePicker`, `InlineTimePicker`, `ListRowView`, `QuickAddTaskView` |
| Medium | a long press on a sidebar row; copying a task from a public list | `ListRowView`, `TaskRowView` |

**A device with no haptic adds nothing in its place.** The visual the action already has carries it:
the pop, the press state, the column settling. Web has no haptic. Android maps success, light and
medium to its own confirm, tick and long-press feedback. Windows has none.

**Toasts and undo.** iOS has one transient surface, the error banner (`Core/Platform/AppErrorBanner.swift`,
DS43's `layout.toast-*`). It enters on `motion.banner-spring` (a critically damped spring over
`motion.panel`'s 300) and leaves after `timing.banner-dismiss-ms` (5000), and a new banner restarts
the clock (`Core/Platform/AppActions.swift`). **iOS has no undo toast**, for delete or anything else,
so a client adds none.

### Waits, debounces and press slop (ADEV-1021)

These values were read from astrid-ios at `origin/main` `f70d18ef`, with paths under `Astrid App/`.

| Token | Value | What waits | iOS source |
|---|---|---|---|
| `timing.search-debounce-ms` | 300 | a search that asks the server: people to add to a list, a user picker | `Views/Lists/AddMemberSheet.swift` |
| `timing.mention-filter-debounce-ms` | 100 | narrowing the `@` mention list as the person types | `Views/Tasks/CommentSectionViewEnhanced.swift` |
| `timing.autosave-debounce-ms` | 300 | saving a setting after the last change: user settings, My Tasks filters | `Models/UserSettingsService.swift`, `Models/MyTasksPreferences.swift` |
| `timing.copy-feedback-ms` | 2000 | how long "Copied" shows after a copy control | `Core/Platform/AgentHubRows.swift`, `Core/Platform/ConnectionsScreen.swift`, `Views/Components/ShareTargetView.swift` |
| `timing.saved-feedback-ms` | 1000 | how long an inline "Saved" shows | `Views/Lists/ListDefaultsView.swift` |
| `gesture.long-press-slop` | 10 | how far a finger may move during `gesture.long-press-ms` before the press is a scroll instead | SwiftUI's `onLongPressGesture` default `maximumDistance`, which `Views/Lists/ListRowView.swift` leaves unset |

- **Search over tasks the client already holds has no debounce.** iOS filters on every keystroke
  (`Views/Tasks/TaskListView.swift`, `.task(id:)`), so a local task search adds none. One debounce
  applies to the same search on every surface: web's 200 and 300 for one search is a bug.
- **Text is saved when the field is left, not on a timer.** The title saves when it loses focus,
  and the title and description save again when the details close
  (`Views/Tasks/TaskDetailViewNew.swift`). `autosave-debounce-ms` is for toggles and pickers only.
  iOS's custom list colour waits 400 (`Views/Components/ListColorSwatches.swift`), an outlier
  that should follow the token.
- **iOS's copy feedback has one outlier.** The task identifier in the detail header shows "Copied" for
  1.5 s (`Views/Tasks/TaskDetailHeaderBar.swift`) and should follow the token.
- **Pull-to-refresh is the platform's own** (`.refreshable`, `Views/Components/ConditionalRefreshable.swift`).
  iOS sets no distance, so there is no token. A client without a native control uses its
  platform's own, offers it only to a coarse pointer, and never chooses it by user agent.
- **There is no parallax.** iOS scrolls nothing at a different rate from its content. A client's
  parallax is a divergence to remove, not a `motion.parallax` token.

### Motion tokens and reduced motion

- `motion.spring` is the ordinary state change: expand, collapse, select, snap back, scroll to a
  column. `motion.panel-spring` is a panel opening beside the list, `motion.drawer-spring` the
  drawer, and `motion.banner-spring` the error banner. A spring's `ms` is SwiftUI's `response` and
  its `damping` the damping fraction (`Core/Platform/ReducedMotion.swift`).
- The eases: `motion.medium` for mode switches, collapsing the comment bar and expanding a section;
  `motion.panel` for scrolling to the top or bottom of the details; `motion.press` for a row's press;
  `motion.hover`; `motion.fast` for the arrow following its row and the checkbox pop's hold.
- `motion.typing-dot` is the agent's typing dots: three dots pulsing ease-in-out, auto-reversing, each
  `timing.typing-dot-stagger-ms` (150) after the last (`Views/Chat/AgentTypingIndicator.swift`).
- **Reduced motion** (DS17): every spring and every pop resolves to no animation, so the change lands
  at once. Short eases (hovers, cross-fades, the press state, the typing dots) still play, since they
  are not motion in the sense the setting means. `check:contracts` in astrid-ios
  (`springs-honour-reduce-motion`) refuses a spring outside `ReducedMotion`. A client honours the same
  split: springs and pops off, short eases on.
