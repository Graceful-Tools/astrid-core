# Client behaviour register — what core should own, and the recorded exceptions

*Every place a client decides behaviour instead of drawing core's answer, sorted into **move to
core**, **recorded exception** or **bug**. It is the exceptions register that the workflow rule
"one fix, every client" (ADEV-1014) points at.*

**Task:** ADEV-1016. Jon, 2026-12-20: exceptions between clients are too frequent, so he has to
think about each interface independently.
**Snapshot:** astrid-web `main` `e8c83653`, astrid-core `main` `9bbf2b6`, 2026-12-20.

## Scope of this first pass

| Client | State |
|---|---|
| astrid-web | **Audited in full** (groups W1–W25 below), every row with `file:line`. |
| astrid-ios (iPhone, iPad, Mac) | **Not read in this pass.** The unattended runner that wrote it had no iOS checkout. iOS facts below come from `design/README.md` (DS register), `SHARED_PATTERNS.md` and the 2026-12 convergence audit, and say "unknown" otherwise. Audit task filed. |
| astrid-android | Not read. Audit task filed. |
| astrid-windows | Not read. Audit task filed. |

A client audit adds its rows under *Rows by client* with the same columns and a verdict. Rows
already settled elsewhere are cited by id (`A7`, `L12`, `DS39`) and not restated:
[`SHARED_PATTERNS.md`](https://github.com/Graceful-Tools/astrid-web/blob/main/docs/specs/SHARED_PATTERNS.md)
and the [UI convergence audit](https://github.com/Graceful-Tools/astrid-web/blob/main/docs/specs/UI_CONVERGENCE_AUDIT_2026-12.md).

## Families and references

`compact` phone: iPhone app. `regular` tablet: iPad app. `wide` desktop: Mac app. VS Code keeps
its editor-colour exception (DS10). A client differs from its family's reference only through a
row in *Recorded exceptions*, which needs a reason the platform cannot do the reference behaviour.
"Easier on web" is not one. Jon decides contested ones.

## Recorded exceptions (the whole list, by design short)

| # | Client | What differs | Why the platform forces it | Agreed |
|---|---|---|---|---|
| X1 | web (touch) | Touch reorder uses a custom grabber and long-press, not HTML5 drag-and-drop (W4) | iOS and iPadOS WebKit fire no drag events from touch | agent, 2026-12-20; Jon can override |
| X2 | web (iOS WebKit) | Keyboard-open detection, autofocus suppression and scroll-into-view (W12) | The browser shoves the page and has no keyboard API; native has none of this problem | agent, 2026-12-20 |
| X3 | web | Refresh and retry cadence (W15) | No background sync in a browser tab | agent, 2026-12-20 |
| X4 | web | Install-as-app and standalone checks, UA sent with a push subscription (W25) | Browser-only features. Install prompt is dropped on iOS when the native app exists (ADEV-1013) | agent, 2026-12-20 |
| X5 | web | Card gap and column paging follow density tokens by pointer type (part of W19) | Density is the token system's own; the *tokens* are core's | agent, 2026-12-20 |
| X6 | web | Coarse-pointer density in CSS (part of W20) | Token-driven, not a behaviour copy | agent, 2026-12-20 |
| X7 | VS Code | Editor colours in third-party VS Code | DS10 | Jon, 2026-11-21 |

## Rows by client — astrid-web

Verdicts: **MOVE** (becomes a core model, token or fixture), **EXC** (recorded exception above),
**BUG** (differs for no reason). "iOS" says what is known; "unknown" means not yet read.

| # | Group (biggest first) | Where (web) | What the client decides | iOS | Verdict → core name |
|---|---|---|---|---|---|
| W1 | Seven definitions of phone / tablet / narrow | `lib/layout-detection.ts:22-81,164-185`; `hooks/use-layout-type.ts:18-24`; `components/public-lists-browser.tsx:81`; `components/task-detail/TaskDetailDescriptionRow.tsx:44`; `styles/components.css:412,1550,1576`; swipes `hooks/useTaskManagerLayout.ts:197-242`; pull-to-refresh by UA at `components/task-detail.tsx:1049,1265`, `CommentSection.tsx:198,647,661` | Columns per surface, which input model to assume. A narrowed desktop window gets the phone layout without phone gestures | size classes | **MOVE** `layout.size-class` (compact / regular / wide with thresholds) + surface context. UA gates on gestures: **BUG**. Tokens landed: `layout.size-class-*-min-width`, CONTRACTS.md → *The one size-class definition* (ADEV-1021) |
| W2 | Header and pane matrix by layout | `TaskManagerHeader.tsx:222-340`; `MainContent.tsx:538,689-696`; `hooks/task-manager/useTaskManagerLayoutRouter.ts:97-133`; `lib/header-view-toggle.ts:38-58`; `TaskViewToggle.tsx:43-128`; `lib/list-header-spacing.ts` | Which header controls, picture, description, gear each layout shows; where chat lives | one header line (L11, L12) | **MOVE** `surfaceHeader` + `emptyState` (A9–A11, DS39). `lib/mobile-header-mode.ts` is dead: delete |
| W3 | Composer placement and mount drift | `TaskManagerView.tsx:1000-1012`; `MainContent.tsx:488-503,689-699`; `projects/ProjectListView.tsx:109-183`; `lib/mobile-footer-add-task.ts`; `TaskComposer.tsx:48-127` | Footer vs top vs in-column. The footer mount passes no `listMetadata` or `layoutType` | unknown | **MOVE** `composer.placement` (A1). **BUG**: footer mount's missing `listMetadata` |
| W4 | Which surfaces can drag, and how | `lib/touch-drag-sort.ts`; `MainContent.tsx:280-338`; `TaskMain/TaskRow.tsx:231-417`; `project-status-board.tsx:275-331`; `board-card.tsx:84-89`; `ProjectListView.tsx:133-134`; `ProjectBoard.tsx`. English hint at `TaskRow.tsx:416` | Mechanism per device; per-surface availability; drop gap | one `BoardColumnView` drags everywhere (S6) | Mechanism **EXC** X1. Availability **BUG** (A8). Hint → string catalog |
| W5 | Gesture and long-press numbers | `hooks/use-swipe.ts:30-34`; `use-swipe-to-dismiss.ts:16`; `use-pull-to-refresh.ts:19-20`; `project-status-board.tsx:287,299`; `Sidebar/SidebarContextMenu.tsx:12-14`; `useTaskSelection.ts:48`; `lib/board-page-scroll.ts:21` | Commit distance, hold time, edge zone, slop. Two long-presses disagree (280 ms vs 500 ms) | system values; unknown | **MOVE** `gesture.*` tokens (ADEV-1015 spec). 280 vs 500: **BUG** |
| W6 | My Tasks membership copied, and stale | `hooks/task-manager/useTaskDragDrop.ts:158-164,343-346` vs `lib/my-tasks-scope.ts:34-37` | Reorder set includes unassigned tasks created by me that the list does not show (AWTD-1583 removed that fallback) | core `filters::my_tasks` | **BUG** now (call `isInMyTasksScope`); **MOVE** the scope behind core |
| W7 | Comment edit/delete affordance | `components/task-detail/CommentSection.tsx:478,592-623` vs `lib/comment-permissions.ts:40-61` | UI offers Delete to the author only; the server also lets creator, assignee, managers | unknown | **MOVE** `permissions.canEditComment` / `canDeleteComment`. Delete visibility: **BUG** |
| W8 | Permission rules in TS beside core calls | `lib/list-permissions.ts:446-468,504-621`; `lib/list-add-permission.ts:30-36`; `TaskManager.tsx:229-310`; `owner-leave-dialog.tsx:41-44`; `list-members-manager.tsx:117-652`; `LeftSidebar.tsx:417-520`; `projects/ResultsColumnOffer.tsx:31` | Assignable roles, agent assignment, project role, owner-leave successor, who can add | S4: core | **MOVE** `permissions.assignableRoles`, `canAssignAgent`, `projectRole`, `ownerLeave`, `canAddToLists` |
| W9 | Sidebar content rules | `Sidebar/LeftSidebar.tsx:303-343,410-524`; `ProjectsSection.tsx`; `ListItem.tsx:95` | What the sidebar lists, order, cap of 2 public sections | grouping unknown | **MOVE** call core's `sidebar` (A7) |
| W10 | Row and card content rules | `components/task-row-content.tsx:19,109-165`; `lib/list-flavors.ts:130,221`; `TaskRow.tsx:222-238`; unused `isMobile` prop | Chip limit, order, which hide on public lists | L8–L10: two chips then +N | **MOVE** call `listChips`, `rows.TaskRow` (A7). Delete the dead prop |
| W11 | What a tap or click opens | `hooks/useTaskManagerController.ts:476-498`; `lib/task-options-sheet.ts:44-67`; `TaskDetailDescriptionRow.tsx:61-144`; `shared/RichTextInput.tsx:165-173` | Toggle-to-close of the details pane, sheet vs complete, reader vs inline edit | iOS opens details on tap, no toggle-to-close | `leadingPicker` **MOVE** (A5, A7). Toggle-to-close, reader: decide in ADEV-1015's spec, else **BUG** |
| W12 | WebKit keyboard and focus | `lib/layout-detection.ts:187-231`; `task-detail.tsx:241-423`; `hooks/shared/useMobileKeyboard.ts:70-141`; `lib/ipad-keyboard-viewport.ts` | Keyboard-open state, autofocus suppression | n/a | **EXC** X2. Two detectors exist: merge them. `shouldPreventAutoFocus` fires for any touch ≤768 wide, not iOS only: **BUG** |
| W13 | Hardcoded motion and press values | `MainContent.tsx:529-535,709,757`; `styles/components.css:116,412-415,1213`; `useTaskManagerLayout.ts:82,150` | Parallax, press scale, spring curve, 80 px footer height | none for press (B2); parallax unknown | **MOVE** `motion.spring-ease`; parallax: none on iOS, so **remove** it, not a token (ADEV-1021); press scale **BUG** (B2); footer height from composer tokens |
| W14 | Debounce, autosave, feedback timers | `lib/task-search-client.ts:19`; `hooks/use-task-search.ts:4`; `user-picker.tsx:28`; `ListColorSection.tsx:29`; `ListAgentsSettings.tsx:34`; copied-label 2000 ms in 7 files; toasts `TaskManager.tsx:270,279` | Search 200 vs 300 ms for the same search; save and feedback delays | unknown | **MOVE** `timing.*` tokens. 200 vs 300: **BUG**. Tokens landed: `timing.search-debounce-ms` 300, `autosave-debounce-ms`, `copy-feedback-ms`, `saved-feedback-ms` (ADEV-1021) |
| W15 | Sync and refresh cadence | `hooks/task-manager/useTaskListState.ts:34-43`; `offline-provider.tsx:143`; `lib/offline-retry-schedule.ts:14`; `hooks/use-agent-typing.ts:11` | Staleness, re-pull, retry | push and cursors | **EXC** X3 (retry numbers could become a shared sync-policy token) |
| W16 | Mention and reference autocomplete | `hooks/use-chat-mentions.ts:12,78-129`; `lib/task-search-client.ts:18` | Who and what `@` `#` `!` offer, order, limits | unknown | **MOVE** `mentionPicks` rule + fixtures (extends S10) |
| W17 | Sort, filter, done-since option sets | `list-settings/filter-options.tsx:98-155`; `lib/board-done-since.ts:23-31` | Which options a picker offers; done-since saved in this browser only | iOS and Mac share the rules; persistence unknown | **MOVE** `filters.options`, `doneSince` picks. Client-only persistence: **BUG** if iOS syncs |
| W18 | List scope, subtask and search pipeline in hooks | `hooks/useFilterState.ts:311-366`; `useTaskManagerController.ts:292-318`; `useTaskDragDrop.ts:329-351` | Public scope, universal-search access, subtask nesting, depth cap 10 | core owns `filters`, `nesting` | **MOVE** call core (A7, `nesting`; `filters.scope`) |
| W19 | Board column behaviour in components | `board-column.tsx:29-31,69,173`; `lib/virtualize-task-list.ts:12`; `project-status-board.tsx:123-198,374-383`; `lib/board-page-scroll.ts` | Card gap, virtualisation threshold, a phone opens on Inbox, paging | gap B10; paging unknown | Gap **EXC** X5. Start column, virtualisation **MOVE** (`board` surface context) |
| W20 | Four coarse-pointer subscriptions | `styles/components.css:704-739`; `board-column.tsx:29-31`; `TaskViewToggle.tsx:43-67`; `shared/RichTextInput.tsx:165-173` | One query read four ways | touch = comfortable | CSS **EXC** X6. TS: **BUG**, one `useCoarsePointer()` |
| W21 | Two components, one job | `quick-add.tsx` / `board-column-quick-add.tsx` / `priority-assignee-picker.tsx`; `ProjectListView` vs `MainContent`; `project-status-board.tsx` vs `ProjectBoard.tsx`; `LeftSidebar.tsx:303-323` vs `ListItem.tsx`, `:337-368` vs `:410-452`; `use-swipe.ts` vs `use-swipe-to-dismiss.ts`; pull-to-refresh bound at `MainContent.tsx:239`, `task-detail.tsx:1046`, `CommentSection.tsx:194` | Drift by duplication | — | **BUG** (A5, A8, W3). New: sidebar twin blocks, three pull-to-refresh mounts |
| W22 | Public lists browser forked for phones | `components/public-lists-browser.tsx:75-87,154-174,273-315,443-570` | Own breakpoint, copy flow, wording by width | unknown | **BUG** (fold into W1; wording to catalog) |
| W23 | iPad UA special cases | `MainContent.tsx:524-527`; `secure-attachment-viewer.tsx:209-211`; `lib/layout-detection.ts:65-68` | Spacing and modal size by UA | unknown | Margin **BUG** (inline regex bypasses `isIPadDevice`); modal size via W1 |
| W24 | Core fallbacks kept in TS | `lib/empty-state-rule.ts:49-67`; `lib/composer-core.ts`; `lib/initials.ts:8-23`; `lib/list-permissions.ts:431-444` | Words, art, initials when core cannot be asked | DS38: initials | **MOVE** (DS38, A11, S13); retire per `CORE_RULES_FALLBACK_RETIREMENT.md` |
| W25 | PWA install and standalone checks | `components/pwa-install-prompt.tsx:25`; `push-notification-settings.tsx:115`; `reminder-settings.tsx:235` | Offer install; label a push subscription | n/a | **EXC** X4 |

## Rows by client — astrid-ios, astrid-android, astrid-windows

Not yet audited. Known open items recorded elsewhere, so the audit starts from them and does not
repeat them: the iOS/Mac per-app copies of pickers and defaults (A3, A4, A6, A13), the Swift copies
of `asks_in_lane`, board status and one permission check (A13), literals that restate tokens (A14),
the Windows `Astrid.App` 32-wide leading control (DS39), and the open rows of the DS register for
Android and Windows. Add rows here in the same columns.

## Method

Web: read-only search of `app/`, `components/`, `lib/`, `hooks/` for four kinds of code — platform
and width branches that change behaviour rather than layout, duplicated predicates (who may, what a
picker offers, what a tap opens), hardcoded timing and gesture thresholds, and surface-specific
copies of a shared component. Findings already covered by the two settled documents are cited, not
re-derived. CSS motion is almost all `--astrid-motion-*` tokens, so CSS timing is not a finding.
