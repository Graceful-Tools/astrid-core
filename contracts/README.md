# Cross-platform contract fixtures

**The shared rules are defined in astrid-core. A shared rule changes here first, then each client
re-pins** (Jon, 2027-01-02, astrid-web ADEV-1792). The JSON in `fixtures/` records what the rules
answer. Never hand-edit it — a rule that is retyped is a rule that drifts, which is the failure this
whole mechanism exists to prevent. Each file is made in one of three ways:

- **Core-first fixtures** are generated here (`cargo xtask gen-core-contracts`) and copied by the
  clients (below). This is where every rule fixture is going.
- **Rule fixtures not moved yet** are still generated in astrid-web, by its
  `scripts/export-contract-fixtures.ts`, and copied here. That is where the file is made, not who
  owns the rule: a change to one of these rules moves its generator here as part of the change.
- **Wire fixtures** (`wire-shapes`, `sync-existence`, `agent-queue`, `agent-modes`, `fixall-claim`,
  `agent-registry`) record what web's server sends. They are not rules, and stay generated in web.

```bash
# in astrid-web, for the fixtures it still generates
npm run export:contract-fixtures             # regenerate
npm run check:contract-fixtures              # fail if stale (its predeploy runs this)

# here
cargo xtask check-contracts [../astrid-web]  # fail unless our copies still say what web's do
```

The comparison ignores line endings, and only those: `core.autocrlf=true` in one of the two
checkouts and not the other gives one working tree CRLF and the other LF, which is a fact about
`git config` rather than about the contract. CI runs this same command, so there is one
implementation of the comparison and not a shell `diff` beside it (f1c7b53f).

The exporter used to exist **twice** — once there and once here as `export-from-web.mjs` — and the
two copies drifted: `permissions.json` alone differed by 1800 lines, and this repo's CI was
checking core against the retired generator. Each fixture has one generator now, and for those
astrid-web still makes, the check here is a comparison rather than a second generation (AWTD-1186).

The Rust tests compile these files in with `include_str!`, so a stale fixture fails the test suite
rather than going unnoticed at runtime.

## What is covered so far

A path in the second column names the code that generates the file, not the owner of the rule. Paths
without a crate are astrid-web's, and those rows are the rule fixtures still to move and the wire.

| Fixture | Generated from | Consumed by |
|---|---|---|
| `shortcuts.json` | `hooks/useKeyboardShortcuts.ts` — the `KEYBOARD_SHORTCUTS` table plus the `if (selectedTask)` guard read from the dispatch switch | `astrid_core::keyboard` |
| `repeating.json` | **core-first since ADEV-1798**: astrid-core `crates/astrid-rules/src/repeating`, **executed** by `cargo xtask gen-core-contracts` from `crates/xtask/src/repeating_cases.json`: simple and custom patterns, end conditions and progressions in UTC; `completions` (50) and `zonedProgressions` (5) are whole `nextOccurrence` requests with the person's zone, what astrid-web's server sends (AWTD-1063). The cases and answers are web's last export | `astrid_core::repeating`, and the rules door's `nextOccurrence` |
| `permissions.json` | **core-first** since astrid-web ADEV-304 (2026-11-26): astrid-core `crates/astrid-rules/src/permissions/mod.rs`, **executed** through the rules door (`listAccess`) by `cargo xtask gen-core-contracts` from `crates/xtask/src/permissions_cases.json`: 73 cases — ownership, memberships of every role and casing, the public fallbacks, and the server-only project, status-list and legacy-array branches — recording all eight predicates per case. The cases and expectations are web's last export of `lib/list-permissions.ts`, the TypeScript rule web then deleted: its browser and server both ask this crate | `astrid_core::permissions`, the rules door's `listAccess`; web's `lib/list-permissions.ts`; the Apple apps |
| `board.json` | `lib/project-status.ts` — **executed**: three board configurations by eight cards, recording which column each card is in, what every move writes, and what a new card carries | `astrid_core::board` |
| `statuses.json` | `lib/project-custom-states.ts` — **executed**: add, rename, reorder and remove over four boards, recording the role each add mints, every refusal and its message, and the exact array stored afterwards | `astrid_core::board` (the writers) |
| `editing.json` | `lib/editing-session.ts` — **executed**: eleven scripted sequences of begin/end/cancel/commitAll, recording after each step which editor is open, what to commit and what to revert (PRODUCT_CONTRACT.md §6) | `astrid_core::editing` |
| `board-column-symbol.json` | **core-first since ADEV-512**: the rules door's `boardColumnSymbol`, **executed** by `cargo xtask gen-core-contracts`: a column's id and kind in, which header symbol (`ideas`, `ready`, `doing`, `waiting`, `results`, `done`, or none for a custom column) out. Web's `lib/board-column-symbol.ts` and iOS's `BoardColumnSymbol.forColumn` each kept this table before | `astrid_rules::board::board_column_symbol`; the symbol names are `design/assets/board-state/board-state-<name>.svg` (register row DS41) |
| `search.json` | **core-first since ADEV-305**: the rules door's `searchParse`, **executed** by `cargo xtask gen-core-contracts` (web generated it from `lib/search-query-parser.ts` until it deleted that parser): thirty-six queries covering every alias, the quoting rule, the identifier shape and the unknown-key fallback, recording the parse and whether it asks for anything | `astrid_core::parse::search`, and the rules door's `searchParse`, which astrid-web's server parses through (AWTD-1062) |
| `task-identifiers.json` | `tests/fixtures/task-identifiers.json` — **copied**, not executed: the server is the only minter of `AWTD-1007`, so there is no client-side arithmetic to run, only the cases every client must parse, autolink and show alike (`docs/specs/TASK_IDENTIFIERS.md`) | `astrid_core::rows::identifier` (the show-rule; the parse and autolink halves are not ported yet) |
| `smart.json` | `lib/task-manager-utils.ts` (`parseTaskInput`) and `lib/i18n/nlp-keywords.ts` — **executed** under a pinned clock: 220 inputs across twelve languages, recording title, lists, due day, priority, repeat and weekdays; the keyword tables themselves ride in the same file so the client reads the same words | `astrid_core::parse::smart` |
| `filters.json` | **core-first since ADEV-1798**: astrid-core `crates/astrid-rules/src/filters`, **executed** through the rules door (`rows`) by `cargo xtask gen-core-contracts` from `crates/xtask/src/filters_cases.json`, under a pinned clock: ten due-date filters by 28 tasks, the completion modes over every window kind at three clocks, and the sort orders; 697 cases, web's last export (D7 and D33–D36 settled by astrid-web AWTD-1583) | `astrid_core::filters` |
| `manual-order.json` | **core-first since ADEV-1798**: astrid-core `crates/astrid-rules/src/manual_order.rs` and the "manual" sort of `filters`, **executed** through the rules door (`manualOrder`, `rows`) by `cargo xtask gen-core-contracts` from `crates/xtask/src/manual_order_cases.json`: 11 reconciliations and 5 arrangements drawn; 16 cases, web's last export (D33 settled, AWTD-1583) | `astrid_core::manual_order`, `filters::sort_by_setting` |
| `reminders.json` | **core-first since ADEV-1798**: astrid-core `crates/astrid-rules/src/reminders.rs`, **executed** through the rules door (`reminderSnooze`) by `cargo xtask gen-core-contracts` from `crates/xtask/src/reminders_cases.json`: when a snoozed reminder comes back; 10 cases, web's last export (D37 settled, AWTD-1583). `minutes` (the accepted range), `ok` and `snoozeCount` are web's v1 snooze route's, carried as written | `astrid_core::reminders` |
| `markdown.json` | `lib/markdown.ts` (`renderMarkdownWithLinks`) — **executed** in a jsdom window, so through DOMPurify as a page is, and the HTML read back into the core's blocks (the driver documents how): 144 texts: GFM, breaks, links and autolinks, references, task ids, HTML, 23 `xss-*` sanitisation cases, and 14 trade-off grid cases (a rated table is a `tradeoffGrid` block, AWTD-1626). 144 cases, none disputed: web adopted D38 (AWTD-1064) | `astrid_core::markdown` |
| `my-tasks.json` | **core-first since ADEV-1798**: astrid-core `crates/astrid-rules/src/filters/my_tasks.rs`, **executed** through the rules door (`rows`) by `cargo xtask gen-core-contracts` from `crates/xtask/src/my_tasks_cases.json`, over ten tasks by reader, priority filter and assignee filter; completion and due date are left to `filters.json` rather than asserted twice. 240 cases, web's last export (D25 settled, AWTD-1583) | `astrid_core::filters::my_tasks` |
| `wire-shapes.json` | each `/api/v1` route's own Prisma select and serializer — **executed** over fixed records, so it is what the server sends rather than a description of it: six surfaces (the task list page and its `?omit=` variant, a task and a list read classic and GitHub-backed). Not a rule but a shape: every key on the wire must survive a decode and re-encode, and none may be invented (D53–D55) | `astrid_rules::model::Task`, `astrid_rules::model::TaskList` |
| `agent-queue.json` | `app/api/v1/agent-queue/route.ts`, `lib/agent-queue.ts` (AWTD-1566) | `astrid_rules::agent_protocol::AgentQueue`, a typed read that ignores unknown fields (AWTD-1550) |
| `agent-modes.json` | `app/api/v1/users/me/agent-modes/route.ts` (AWTD-1566) | `astrid_rules::rows::agent` (`rows`, `settable_modes`, `label_for`) (AWTD-1550) |
| `fixall-claim.json` | `app/api/v1/tasks/[id]/claim-fixall/route.ts` (AWTD-1566) | `astrid_rules::agent_protocol::ClaimOutcome::from_response` (AWTD-1550) |
| `agent-registry.json` | `lib/brand/agent-emails.ts`, `lib/ai/harness-agents.ts` (AWTD-1566) | `astrid_rules::rows::agent`: the locked rule equals `pollingOnly`, and labels equal `harnessAgents` (AWTD-1550) |
| `decisions.json` | `lib/comment-formats.ts` (`parseDecision`, `isTradeoffGrid`, `parseRating`, `chosenNumber`, `decisionReply`, `rowName`, `columnLetter`) — **executed**: the canonical example from `lib/decision-examples.ts` plus 11 near-misses (fenced, indented and list-item code examples, a three-digit marker, one option, an unlettered item), 5 tables, 18 replies against a numbered and a lettered option set, 8 row markers and 9 column letters | `astrid_rules::decisions`, and the rules door's `decision`, `decisionReply`, `decisionChoice`, `tradeoffGrid` and `ratingKey` |
| `decision-grid.json` | `lib/decision-grid.ts` — **executed**: a decision's trade-off grid read and written back losslessly (escaped pipes, empty cells, emoji ratings, rows renumbered, never a score column), a cell edit that leaves the prose around it, a decision started from a project's goals and guardrails, and the chosen-option record (ADEV-180) | not yet consumed: client halves filed per platform |
| `sync-existence.json` | `lib/sync/v1-existence.ts` — **executed** over fixed requests, recording what `POST /api/v1/sync/existence` answers: which of up to 200 ids are gone, in the order asked, where "gone" means the per-row GET would answer 403, 404 or 410 | no consumer here yet: core still prunes from per-row reads, so the batch probe is held for whoever adopts it |
| `empathy-art.json` | `lib/empathy-art/rules.ts` — **executed**: FNV-1a vectors, each list's metaphor across UTC day boundaries, and the column → state map (ADEV-142) | `crates/astrid-rules/tests/empathy_contract.rs` (ADEV-221: Windows was the third client, so the port in `astrid_rules::empathy` landed); iOS and the Mac still implement it in Swift (`EmpathyArt.swift`) and web in TypeScript |
| `leading-control.json` | `lib/task-leading-control.ts` — **executed**: every assignee (none, `''`, the reader, someone else) × reader (signed in, not) × completed, recording the mark and whether a tap opens the picker on a list row and a board card. A completed task is the checked checkbox whoever holds it; someone else's still opens the picker (ADEV-147); and whether completing asks first, `asksBeforeCompleting` (ADEV-255) | `astrid_rules::rows::LeadingControl::for_row` and `TaskRow::build` — so iOS and the Mac, through `leadingControl` |
| `list-default-picks.json` | **core-first**: astrid-core `crates/astrid-rules/src/rows/list_default_picks.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 8 cases — what the repeat, when, priority and time pickers of a list's defaults editor offer, and which row each stored value ticks (unset, set, unrecognised, and a free-form time landing in clock order). Web's own options are inline `SelectItem`s in `components/list-admin/DefaultTaskSettingsSection.tsx` rather than a table, so there was nothing there to export | `astrid_rules::rows::list_default_picks`, and the rules door's `listDefaultPicks`; Windows' `ListSettingsViewModel` (task 92830d81) |
| `mention-candidates.json` | **core-first** (ADEV-1041; `design/EXCEPTIONS.md` W16, AP3): astrid-core `crates/astrid-rules/src/parse/mentions.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 13 cases — who `@` offers (agent, creator, each list's people and then its project's (ADEV-1690), never the reader; name or email match), which lists `#` offers (real ones, ten at most, sharing as the secondary line) and which tasks `!` offers (open list first, unfinished before finished, newest edit first, fifteen at most). Where clients disagreed the core takes iOS | `astrid_rules::parse::mentions::suggestions`, and the rules door's `mentionCandidates`; web `hooks/use-chat-mentions.ts`, iOS `CommentSectionViewEnhanced`/`AutocompleteSupport`, Mac `MacAutocomplete` |
| `palette.json` | **core-first** (ADEV-1690): astrid-core `crates/astrid-rules/src/palette.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 5 cases — lists, projects and tasks in that order; no projects sent, no project rows; an equal score goes to the shorter name; a project with no name goes by its key; eight at most. Commands are `shortcuts.json`'s, and no query here matches one | `astrid_rules::palette::search`, and the rules door's `palette`; in the browser build |
| `recently-completed-picks.json` | **core-first** (ADEV-577): astrid-core `crates/astrid-rules/src/rows/recently_completed_picks.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 9 cases — web's `RECENTLY_COMPLETED_PRESETS` written out in its order, and the row each stored window ticks (none → the 24-hour default, 7 and 30 days, since Sunday and Monday, the 1st, any date → the specific-date row, and windows no row offers, which tick nothing). Web's table is data but no exporter driver reads it yet, so web's copy is compared by hand | `astrid_rules::rows::recently_completed_picks`, and the rules door's `recentlyCompletedPicks`; Windows' list settings |
| `list-settings.json` | **core-first**: astrid-core `crates/astrid-rules/src/rows/list_settings.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`. `oneSided` lists every tab, section, row and part that only a list or only a project has, with its reason (ADEV-1686). The cases cover the same layout for a project, what the Members and AI agent sections hold for both, the list-settings tabs in iOS's order (Filters only where the platform asks for a tab; Admin and Project & Agents for editors only; a saved filter has no Insights, no sync and no project), Admin's and Project & Agents' sections with their gates (board columns and rows need a board; no project offers to create one, ADEV-476), and web's `use-project-sources` offering (ADEV-475) as data | `astrid_rules::rows::list_settings`, and the rules door's `listSettings`, `settingsParts`, `projectSourceOffering` and `projectSourceConnectFields`; every client's list settings (ADEV-528) |
| `board-rows.json` | **core-first**: astrid-core `crates/astrid-rules/src/board_rows.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 13 cases. The expectations are astrid-web's own test cases for `lib/project-board-rows.ts` (`tests/lib/project-board-rows-awtd-1660.test.ts`) and the Mac's `ProjectBoardRowsTests`, written out: the default rows, oldest first however the lists arrive (ADEV-1278), the saved order, an emptied board, dropped ids, *Add list*'s candidates, and one row's cards under the project's columns, including a list with no board and a role the project lacks (D67). Generated here | `astrid_rules::board_rows`, and the rules door's `boardRows` and `boardRow`; the commands `projectBoardRows`, `saveProjectBoardRows` and `projectBoardRow` (AWTD-1676) |
| `list-project-moves.json` | **core-first**: astrid-core `crates/astrid-rules/src/list_project_moves.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 16 cases — owner, admin, member and viewer of a list by owner, admin, member, viewer and stranger of a project: where a list may move, whether it may leave (a list's owner always may, ADEV-1579), and where a new list may be made. The expectations are D68's table written out; astrid-web's list routes enforce the same table (AWTD-1702) | `astrid_rules::list_project_moves`, the rules door's `listProjectMoves`; the commands `setListProject`, `listProjectMoves` and `createList`'s `projectId` (astrid-ios AITD-680) |
| `sidebar-projects.json` | **core-first**: astrid-core `crates/astrid-rules/src/rows/sidebar.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 8 cases — the sidebar's Projects section: absent without Project Mode or with no projects, every visible project by name with its own lists, a project with no lists, a list claimed by a stale nested copy and repeated, a favourite inside a project, the Lists section beside it, and badges. The behaviour is astrid-web's `ProjectsSection.tsx` (AWTD-1660); the decisions are D70, also stated in the fixture's `decisions` | `astrid_rules::rows::sidebar::sections`, the rules door's `sidebar`, and the `sidebar` command (AWTD-1681) |
| `orchestration.json` | **core-first**: astrid-core `crates/astrid-rules/src/orchestration.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 28 cases. They cover resolving (nothing stored is today's behaviour, Astrid's fixall Autonomy as a project policy, a list overriding one field, a list with no project, a `null` routing field), `may` for every action class, including the migration floors and an agent the list does not admit, routing to a named agent or an admitted set, escalation to the owner, the creator or named people, and a refused autonomy word. The fixture's `astridPolicy` is astrid-web `docs/FIXALL_WORKFLOW.md` → *Autonomy* as stored data (D71) | `astrid_rules::orchestration`, the rules door's `orchestrationPolicy`, `orchestrationRoute`, `orchestrationMay` and `orchestrationEscalate`. Web's server reads it through the Node package (AWTD-1693). The browser build does not carry it |
| `tradeoff.json` | **core-first** (ADEV-273): astrid-core `crates/astrid-rules/src/tradeoff.rs` and the `policy` arm of `filters::sort_by_setting`, **executed** through the rules door by `cargo xtask gen-core-contracts`: `tradeoffEvaluate` cases (no policy answers `null`; a clear estimate is `do-now`; missing and stale estimates, guardrail and risk thresholds, low confidence and the policy's experiment-first bar, unknown sections, a goal improving downward, the built-in cap, the sort key as a tuple, refused values) and `rows` cases for the `policy` sort. The sort cases live here, not in `filters.json`, whose cases are web's last export, made before web had a policy sort (D75) | `astrid_rules::tradeoff`, the rules door's `tradeoffEvaluate`, `filters::sort_by_setting`. Web's server evaluates through the Node package and stores the key the sort compares; the browser build carries the sort and refuses the evaluation |
| `waiting.json` | **core-first**: astrid-core `crates/astrid-rules/src/waiting.rs` and the presets in `board.rs`, **executed** through the rules door (`run_json`, the wasm `runJson`) by `cargo xtask gen-core-contracts`: 81 request/answer pairs — creating in Waiting, entering Waiting with and without a condition (date, blocker, both supplied in the write or already held, past, now, all-day), `keepAssignee`, edits inside Waiting that wake it, wake on date / all-day / last blocker, legacy no-condition → Inbox, Ready-with-a-future-date → Waiting unassigned, the hand-back, the handoff (R8: plan, the half completing, the source waking back to its holder), the edit that adds a condition (R10), and the Testing preset | `astrid_rules::waiting`, `board::available_presets`; web's TypeScript mirror and server; the native apps through dispatch |
| `questions.json` | **core-first**: astrid-core `crates/astrid-rules/src/questions.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 13 cases — ask (records the question and hands the task to the answerer; refused to oneself, on a finished task, while one is open, with a resume role other than Ready/Doing), answer (closes it and returns the task to the asker with an agent's `resume`; refused from anyone but the answerer, before the question, twice), questions waiting on a person across lists, and the old `AGENT-HANDBACK:` text marker, still read for one release (AWTD-1687) | `astrid_rules::questions`, the rules door's `questionAsk`, `questionAnswer`, `questionsWaitingOn` and `questionMarker` |
| `board-view.json` | **core-first** (ADEV-695): astrid-core `crates/astrid-rules/src/board_cards.rs` (`BoardView`, `column_cards`), **executed** through the rules door by `cargo xtask gen-core-contracts`: the board shows the cards the list view would show, in its order, keeping Done's window and the float of cards that need a person. Replaces web's `lib/board-live-filters.ts` and row sort | `astrid_rules::board_cards`, the rules door's `board` |
| `project-view.json` | **core-first** (ADEV-709): astrid-core `crates/astrid-rules/src/project_view.rs`, **executed** through the rules door: a project opens like a list whose tasks are the tasks of its lists, as the lane board when sorted by List and otherwise one flat list or board (astrid-web `docs/specs/PROJECT_VIEW.md`, D78) | `astrid_rules::project_view`, the rules door's `projectView`, `projectViewNewTask` and `projectViewDrop`; in the browser build |
| `selection.json` | **core-first** (ADEV-696): the selection rules, **executed** through the rules door from the cases in `crates/xtask/src/selection_cases.json`: each bulk-edit gesture and each skip rule with the answer a person expects | `astrid_rules::rows::selection`, the rules door's `selection` and `selectionPlan`; in the browser build |
| `row-swipe.json` | **core-first** (ADEV-1100, D80): astrid-core `crates/astrid-rules/src/row_swipe.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 6 cases — no task row has a swipe action, on a list or a board, whoever is looking (ADEV-1262: swipe to delete was confused with the swipe that opens the sidebar). `thresholds` names the `gesture.swipe-*` tokens | `astrid_rules::row_swipe`, the rules door's `rowSwipe`; in the browser build. Web's phone and tablet rows (ADEV-1089) |
| `list-opening.json` | **core-first** (ADEV-1240): astrid-core `crates/astrid-rules/src/list_opening.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 14 cases — a project's list opens on its board on a phone or tablet, upright or on its side; a wide window with a mouse keeps the view last used; a list with no board opens as rows; a link that names a task leaves the view alone; a project opens in its saved view, else a board when wide and a list on a phone (ADEV-1690) | `astrid_rules::list_opening`, the rules door's `listOpening`; in the browser build. Web's `useOpenBoardOnListChoice` |
| `live-updates.json` | **core-first** (ADEV-1673): astrid-core `crates/astrid-rules/src/live_updates.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 18 cases — the live-updates connection closes after 5 minutes hidden or 30 on screen untouched, a use while hidden does not count, being shown does; on return the stream is asked from 30 seconds before the last ping, and everything is read again once that is further back than the server's 15-minute replay. `limits` holds the numbers | `astrid_rules::live_updates`, the rules door's `liveConnection` and `liveResume`; in the browser build. Native clients get it from `astrid_core::realtime`; web's `lib/realtime/idle-policy.ts` |
| `astrid-reply.json` | **core-first** (ADEV-1292): astrid-core `crates/astrid-rules/src/astrid_reply.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 37 cases — a mention of Astrid is hers in any conversation, as is every message in My Tasks or in a list with one person in it, and one straight after a question of hers (ADEV-1557); nothing else is; the on-device model answers when it is chosen and available, the server otherwise; the prompt is the message without its mentions, and an empty one asks nobody | `astrid_rules::astrid_reply`, the rules door's `astridReply`; in the browser build. For every client's chat, after it sends a message |
| `personal-agents.json` | **core-first** (ADEV-1376): astrid-core `crates/astrid-rules/src/personal_agents.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: what a personal agent is called ("Jon's Claude" as a pattern and its arguments, two Jons told apart, an owner with no name), who may give it work (its owner; anyone else who can edit only when the owner chose everyone on this list; no exception for the list's owner and admins; never a viewer; in a project one choice for all its lists, which an own seat on a list overrides there, ADEV-1682), who may add it to a list, and what a picker shows | `astrid_rules::personal_agents`, the rules door's `personalAgentName`, `mayGiveWork`, `mayAddAgent`, `personalAgentPicker` and `personalAgentWorkFrom`; in the browser build. For web's server and every client's "who" picker |
| `task-working.json` | **core-first** (ADEV-677): astrid-core `crates/astrid-rules/src/working.rs` and `rows/json.rs`, **executed** through the rules door: a Doing task's `working` object (`agentName`, `device`, `session`, `sessionUrl`, `ageLabel`, `live`, `commentId`) so no client computes the age; the words around it are the client's | `astrid_rules::working`; the `rows` door's task rows |
| `comment-attach-menu.json` | **core-first** (ADEV-755): **executed** through the rules door: the entries under the comment bar's paperclip and their order, per surface and platform capability (`camera`, `photoLibrary`) | the rules door's `commentAttachMenu`; in the browser build |
| `callout-placement.json` | **core-first**: astrid-core's callout geometry, **executed** through the rules door: where a callout sits and where its arrow points, given the anchor row and the viewport | the rules door's `calloutPlacement` (a `rules-shell` rule: the native shells) |
| `empty-art.json` | **core-first** (ADEV-1356): astrid-core `crates/astrid-rules/src/empty_art.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 11 cases — how wide Astrid is beside an empty state's speech bubble, by the width of the row: she gives way on a narrow phone so a long word fits, between 96 and 160 | `astrid_rules::empty_art`, the rules door's `emptyArt` (a `rules-shell` rule: the native shells). Web lays it out in CSS from the tokens |
| `my-tasks-include-assigned.json` | **core-first** (ADEV-1731): astrid-core `crates/astrid-rules/src/filters/include_assigned.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 8 cases — My Tasks' "Assigned to me by others" over `rows`: what others gave the reader that the date filter would hide, and that it is not a filter to clear | `astrid_rules::filters::keeps`, so `rowsForList` and `rows`; `listFilterOptions` |
| `status-filter.json` | **core-first** (astrid-ios ADEV-993): astrid-core `crates/astrid-rules/src/filters/mod.rs` (`matches_hidden_statuses`), **executed** through the rules door by `cargo xtask gen-core-contracts`: 9 cases — a list's `filterHiddenStatuses` (web ADEV-397: hidden column ids, comma-separated, `__inbox__` for no state, `__done__` for a completed task whatever its role) over the list view's `rows` and the `board`. The expectations are web's own tests for `lib/status-filter.ts` (`tests/lib/status-filter-adev-397.test.ts`), written out; web's rule is a TypeScript function no exporter driver runs yet | `astrid_rules::filters::keeps` and `keeps_except_completion`, so `rowsForList`, `rows` and the board's cards; the Apple apps |
| `assigned-by-filter.json` | **core-first** (ADEV-1742): astrid-core `crates/astrid-rules/src/model/task.rs` (`Task::giver_id`), **executed** through the rules door by `cargo xtask gen-core-contracts`: 7 cases — a list's `filterAssignedBy` reads who gave the task to its assignee (`assignedBy`, else the creator; taking a task yourself is not giving it), over the list view's `rows` and the `board` | `astrid_rules::filters::keeps` and `keeps_except_completion`, so `rowsForList`, `rows` and the board's cards; every client that draws a list from the core |
| `project-people.json` | **core-first** (ADEV-1579): astrid-core `crates/astrid-rules/src/project_people.rs`, and `permissions` through `listAccess`, **executed** through the rules door by `cargo xtask gen-core-contracts`: 330 cases — the access test matrix of astrid-web's `docs/specs/PROJECT_MEMBERSHIP.md`, for every row a pure rule decides. Each name starts with its row there (`A1/pm-yes`): what each of ten people may open and change, who may change a project's people, who is on a list and in which group, who gains and loses access when a list moves, what somebody leaving a project keeps, and the agents in it: who adds one, what it reaches and that it goes with its owner (B6, H1, H2, L5, L6; ADEV-1682). Rows M4 to M7 are in `list-project-moves.json` | `astrid_rules::project_people`, the rules door's `listRoster`, `projectPeople`, `projectPeopleChange`, `projectAccessChange` and `projectDeparture`; the commands `projectMembers`, `previewListMove`, `previewProjectDeletion` and `previewProjectDeparture`, and `listMembers`' `roster` |
| `filtered-line.json` | **core-first** (ADEV-1706): astrid-core `crates/astrid-rules/src/rows/filtered_line.rs`, **executed** through the rules door by `cargo xtask gen-core-contracts` — the "Filtered" line under a header: which filters it names, in words, what its Clear does and what its Hide remembers, for a list, a project, My Tasks and a saved filter, in list view and on a board, and for somebody following, changed from and without a list's default view; and whether a hidden line stays hidden (ADEV-1751) | `astrid_rules::rows::filtered_line`, the rules door's `filteredLine` and `filteredLineHidden`; the commands `filteredLine`, `filteredLineHidden` and `clearFilters` |
| `task-attention.json` | **core-first** (ADEV-514): astrid-core `crates/astrid-rules/src/attention.rs`, ported from astrid-web `lib/task-attention.ts` (`taskAttention`, `floatAttentionFirst`) and `docs/specs/STUCK_TASK_ESCALATION.md`: which tasks need a person and the float of those to the top of a column; the expectations are the web functions' own cases | `astrid_rules::attention`, `board_cards::column_cards` |

## Core-first fixtures

Every shared rule is canonical in astrid-core, and these are the ones whose fixture is generated
here too. The first is `waiting.json` (the Waiting lane, Jon
2026-11-12); `list-default-picks.json` is the second, and shows the other way a rule becomes
core-first — web *has* the options, but as inline JSX rather than as a table an exporter can read,
so there is no function to execute. A third way is retirement: `permissions.json` was web-generated
until web deleted its TypeScript rule (ADEV-304), and moved here unchanged. The list rules'
fixtures (`filters.json`, `manual-order.json`, `my-tasks.json`, `reminders.json`, `repeating.json`)
moved the same way (ADEV-1798): their cases are the `*_cases.json` files in `crates/xtask/src`, and
their `disputed` and `disputes` are kept, always empty, because clients' tests read those keys. The
direction is the only thing reversed:

```bash
# here
cargo xtask gen-core-contracts     # regenerate (fails if any case answers other than its `expect`)
cargo xtask check-core-contracts   # fail if stale; `cargo test --workspace` checks the same

# in astrid-web, at the core revision it pins (packages/astrid-rules/REVISION)
#   copy contracts/fixtures/waiting.json and test its mirror against it
```

- Each case is a **request to the rules door and the answer it gave** — the same JSON the
  WebAssembly `runJson` takes — so web can replay it against the wasm *and* against its
  TypeScript mirror, and a native shell against the same door through UniFFI.
- Each case in the generator (`crates/xtask/src/core_contracts.rs`) also carries an `expect`, the
  half a person wrote down; generation fails when the rule answers otherwise, so regenerating
  cannot quietly record a regression as the new truth.
- `cargo xtask check-contracts` skips the core-owned names (`core_contracts::CORE_OWNED`): web's
  copy follows the revision web pins, so a newer one here is web being behind, which web's own
  check reports.
- `repeat-summary-l10n.json` is core-owned too, but written by the ignored test in
  `crates/astrid-rules/tests/repeat_summary_l10n.rs` rather than by `gen-core-contracts`.
- `crates/astrid-rules/tests/waiting_contract.rs`,
  `crates/astrid-rules/tests/list_default_picks_contract.rs` and
  `crates/astrid-rules/tests/board_rows_contract.rs` replay every case through `run_json`, as
  does `crates/astrid-rules/tests/orchestration_contract.rs`.

## Two kinds of export

Some contracts are **tables**, and the exporter reads them out of the source. Others are
**arithmetic**, and the only honest way to lock those is to run the implementation and
record what it returns. Here `gen-core-contracts` does that through the rules door. For the fixtures
not moved yet, the drivers live in astrid-web, under
`scripts/contract-fixtures/drivers/`, and that README section is theirs; the short version is that
each driver imports astrid-web's own module and executes it, with a resolve hook for the `@/…`
alias, stubs for the logger, prisma and the server plumbing imported beside a pure function, and
`TZ=UTC` pinned so a fixture never encodes whoever ran it.

Still planned: all-day date handling and the task leading control.

## Disputed cases

Where the clients disagree, the core follows iOS (`docs/CONTRACTS.md`, top) — so some cases a
driver runs are ones the core is *meant* to answer differently from web. They are not dropped:
astrid-web's `scripts/contract-fixtures/drivers/disputed.mjs` routes them to the fixture's
`disputed` array, each carrying web's answer and the CONTRACTS.md entry that explains it, and the
fixture's `disputes` lists the entries.

- A dispute is a predicate over a case's **inputs** ("an unrecognised due-date filter on an
  undated task is D7's"), never over web's answer, so it cannot hide an unrelated drift.
- A dispute that matches no case fails the export.
- The Rust test requires every `cases` entry to match and, for `disputed`, that **each entry
  still disagrees with web on at least one case** (`crates/astrid-rules/tests/common`). When web
  adopts iOS's behaviour the test fails and the dispute comes out of the driver — an exclusion
  cannot outlive its reason. Where it is cheap, the test also asserts iOS's answer for the
  disputed cases, so that half is locked too.

Older drivers left such cases out of their tables instead (D13's inputs in `smart.json`); those are
inputs no client can reach or a stub no client ports, rather than disputes. `permissions.json` used
to leave out the project-membership and legacy-array branches the same way; it locks them now,
because astrid-web's server decides through this crate with those fields loaded (AWTD-1061).

## Changing a contract

A shared rule changes here first, always in this order:

1. Change the rule in astrid-core, test-first, and its case's `expect` with it.
2. Run `cargo xtask gen-core-contracts`. If the fixture is still generated in astrid-web, move its
   generator here as part of the change: take web's last export as the cases, keep the file name and
   keys, and add the name to `core_contracts::CORE_OWNED`.
3. Each client re-pins: astrid-web (`packages/astrid-rules/REVISION`, which copies the fixtures),
   astrid-ios (`core/Cargo.toml`, iOS and Mac), astrid-windows and astrid-android. A copy of the rule
   a client still keeps follows the core, or is deleted.

**The wire is different.** What `/api/v1` sends is web's server's to define: change it in astrid-web,
regenerate its wire fixture there, deploy it, then copy the fixture here and teach the core to read it.

## Where the generators live

Here, in `crates/xtask/src/core_contracts.rs`, for every core-first fixture. In astrid-web, as
`scripts/export-contract-fixtures.ts`, for the wire fixtures and the rule fixtures not moved yet.
