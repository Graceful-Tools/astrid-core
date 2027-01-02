# Client behaviour register — what core should own, and the recorded exceptions

*Every place a client decides behaviour instead of drawing core's answer, sorted into **move to
core**, **recorded exception** or **bug**. It is the exceptions register that the workflow rule
"one fix, every client" (ADEV-1014) points at.*

**Task:** ADEV-1016. Jon, 2026-12-20: exceptions between clients are too frequent, so he has to
think about each interface independently.
**Snapshot:** astrid-web `main` `e8c83653`, astrid-core `main` `9bbf2b6`, 2026-12-20. Apple rows:
astrid-ios `main` `f70d18ef`, 2026-12-20 (ADEV-1023).

## Scope of this first pass

| Client | State |
|---|---|
| astrid-web | **Audited in full** (groups W1–W25 below), every row with `file:line`. |
| astrid-ios (iPhone, iPad, Mac) | **Audited** (groups AP1–AP14 below; ADEV-1023, astrid-ios `main` `f70d18ef`). The web rows' iOS cells are filled from the same read. |
| astrid-android | **Audited** (groups AN1–AN13 below; ADEV-1044, astrid-android `main` `add85c9`, core pin `f8a0225`). Moved to core's rule since: `emptyState` (AN2, ADEV-1521, core pin `2c563fb`). |
| astrid-windows | **Emitter side** (rows WN1–WN5, ADEV-1064, core `ae37d71`) and **motion, gesture, timing and size class** (WN6–WN9, ADEV-1078, astrid-windows `61dacef`) and **`surfaceHeader`** (WN18–WN22, ADEV-1098). The rest of Windows' own source: **audited** (WN5 closed, WN10–WN17; ADEV-1044, astrid-windows `main` `d5fc5f5`, core pin `ae37d71`). |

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
| X8 | Mac | List composer at the top of the list, not a footer (AP6) | Desktop pointer layout; the wide family's reference (AITD-300) | agent, 2026-12-20 |
| X9 | Mac | Scrolling closes the task pop-out (AP7) | A pointer and scroll wheel, no touch pan to conflict with | agent, 2026-12-20; Jon can override |
| X10 | Windows | No `ocean` theme dictionary: Ocean is one surface painted behind the chrome, not a third theme (WN1) | WinUI resolves only `Default`, `Light`, `Dark` and `HighContrast`; it has no third theme to select | agent, 2026-12-21 (ADEV-1064); Jon can override |
| X11 | Windows | `AccentFillColorDefaultBrush` and the other WinUI accent-button keys are set to `accent`, `accent-hover` and `accent-text`, and left out of `HighContrast` (WN2) | WinUI derives a pale accent from `SystemAccentColor` unless the key is named; DS26 wants one accent fill in every theme. In `HighContrast` the system-colour brushes must win | agent, 2026-12-21 (ADEV-1064) |
| X12 | Windows | A board card starts dragging after 4 px, the system drag rectangle (WN7) | SM_CXDRAG/SM_CYDRAG is the OS's own distance for a pointer. The `gesture.*` distances are touch numbers | agent, 2026-12-21 (ADEV-1078); Jon can override |
| X13 | Windows | One layout: the shell always asks the core for the wide layout and has no width breakpoint (WN8) | A pointer desktop window keeps one layout, the way a narrowed web desktop tab should not become the phone layout (W1) | agent, 2026-12-21 (ADEV-1078); Jon can override. If he does, the fix is a Windows task that passes the window's size class |
| X14 | Windows | The board-state symbols animate over their own periods, gear 8000 ms and sand 1500 ms (WN9) | The period belongs to the DS40/DS41 asset's motion, not to a UI transition; no client times them from a token | agent, 2026-12-21 (ADEV-1078); Jon can override |
| X15 | Android | Permission, exact-alarm and per-app language steps by OS version (AN11) | Android grants notifications (33+) and exact alarms (31+) at run time, and has a per-app language setting only from 33 | agent, 2026-12-22 (ADEV-1044) |
| X16 | Windows | A named list keeps its `funnel` beside the `gear` (WN18) | The rule puts a list's filters in List Settings > Filters. Windows' list settings have no Filters section, so without the funnel there is no way to filter a list | agent, 2026-12-22 (ADEV-1098); Jon can override. Closes when Windows adds the section |
| X17 | Windows | A project has no `gear` (WN19) | Windows has no project settings screen. The gear used to open the settings of whichever list was open before | agent, 2026-12-22 (ADEV-1098); Jon can override. Closes when Windows adds the screen |
| X18 | Windows | `viewSwitch` is up to three buttons (messages, board, project board), not one rotator (WN20) | Each is a toggle with its own state, and a pointer window has the room | agent, 2026-12-22 (ADEV-1098); Jon can override |
| X19 | Windows | `sidebarToggle` is the sidebar's own rail at the window's edge, not in the header (WN21) | The rail stands where the sidebar was | agent, 2026-12-22 (ADEV-1098); Jon can override |
| X20 | web | A bottom sheet drags from its handle only, never from the body (W26) | Pointer events on a body that scrolls would capture the scroll; a browser has no native sheet that arbitrates the two | agent, 2026-12-23 (ADEV-1120); Jon can override |
| X21 | web | From the `sm` breakpoint up a bottom sheet is a card, `max-w-md`, centred and 1rem off the bottom edge, desktop included (W27) | A full-width sheet is wrong on a pointer window; a browser has no sheet presentation that sizes itself. Sort & Filters used to be a centred dialog on desktop and now follows this | agent, 2026-12-23 (ADEV-1120); Jon can override |
| X22 | web | Four surfaces and the Radix dialogs stay centred modals, not bottom sheets (W28) | Each is a blocking confirm, a picker or a browse screen, not the sheet content core's detent and dim describe | agent, 2026-12-23 (ADEV-1120); Jon can override |
| X24 | Windows | The leading control is 32 wide, not the compact `leading-control` 17 (WN5) | 32 is the pointer's click target, around a mark of about 20 to 24. At 17 the target would be smaller than the mark, or every mark would have to shrink | Jon, 2026-12-23 (ADEV-1086) |
| X25 | Windows | The add-task box stays at the top of the list when the task pane is closed, though `composer` answers `columnFooter` for `regular` (WN24) | Desktop pointer layout, the way the Mac does it (X8). Windows takes the answer's words ("Add a task...") and not its place | agent, 2026-12-24 (ADEV-1211, from ADEV-1206); Jon can override |
| X26 | web | Settings has an Import tasks page for CSV and Linear files; no other client has one | Not a platform limit: Jon chose one web screen. It is used once, by someone moving in, and the server does the work (`POST /api/v1/import/tasks`), so tasks imported on the web then appear in every app | Jon, 2027-01-02 (ADEV-1733, option 2, "one web screen"). Closes when the apps get the screen, or web drops it: ADEV-1733 says to remove it if almost nobody has used it by September 2027 |

Closed, and their numbers are not reused:

- **X23** (the notifications bell beside search in the sidebar, web only; ADEV-1116): **CLOSED** by
  ADEV-1407. iPhone, iPad and Mac have the bell since astrid-ios PR #773, and Windows and Android
  already had one. A sidebar without it is now a **BUG** (ADEV-1421).

## Rows by client — astrid-web

Verdicts: **MOVE** (becomes a core model, token or fixture), **EXC** (recorded exception above),
**BUG** (differs for no reason). "iOS" says what is known; "unknown" means not yet read.

| # | Group (biggest first) | Where (web) | What the client decides | iOS | Verdict → core name |
|---|---|---|---|---|---|
| W1 | Seven definitions of phone / tablet / narrow | `lib/layout-detection.ts:22-81,164-185`; `hooks/use-layout-type.ts:18-24`; `components/public-lists-browser.tsx:81`; `components/task-detail/TaskDetailDescriptionRow.tsx:44`; `styles/components.css:412,1550,1576`; swipes `hooks/useTaskManagerLayout.ts:197-242`; pull-to-refresh by UA at `components/task-detail.tsx:1049,1265`, `CommentSection.tsx:198,647,661` | Columns per surface, which input model to assume. A narrowed desktop window gets the phone layout without phone gestures | size classes | **MOVE** `layout.size-class` (compact / regular / wide with thresholds) + surface context. UA gates on gestures: **BUG**. Tokens landed: `layout.size-class-*-min-width`, CONTRACTS.md → *The one size-class definition* (ADEV-1021) |
| W2 | Header and pane matrix by layout | `TaskManagerHeader.tsx:222-340`; `MainContent.tsx:538,689-696`; `hooks/task-manager/useTaskManagerLayoutRouter.ts:97-133`; `lib/header-view-toggle.ts:38-58`; `TaskViewToggle.tsx:43-128`; `lib/list-header-spacing.ts` | Which header controls, picture, description, gear each layout shows; where chat lives | one header line (L11, L12) | **MOVE** `surfaceHeader` + `emptyState` (A9–A11, DS39). `lib/mobile-header-mode.ts` is dead: delete |
| W3 | Composer placement and mount drift | `TaskManagerView.tsx:1000-1012`; `MainContent.tsx:488-503,689-699`; `projects/ProjectListView.tsx:109-183`; `lib/mobile-footer-add-task.ts`; `TaskComposer.tsx:48-127` | Footer vs top vs in-column. The footer mount passes no `listMetadata` or `layoutType` | iPhone/iPad footer, board columns in-column, Mac list composer on top; every mount passes list context; the gate is Swift (AP6) | **MOVE** `composer.placement` (A1): core answers `columnFooter` for `regular` list and project (ADEV-1156); web follows in its own task. **BUG**: footer mount's missing `listMetadata` |
| W4 | Which surfaces can drag, and how | `lib/touch-drag-sort.ts`; `MainContent.tsx:280-338`; `TaskMain/TaskRow.tsx:231-417`; `project-status-board.tsx:275-331`; `board-card.tsx:84-89`; `ProjectListView.tsx:133-134`; `ProjectBoard.tsx`. English hint at `TaskRow.tsx:416` | Mechanism per device; per-surface availability; drop gap | one `BoardColumnView` drags everywhere (S6) | Mechanism **EXC** X1. Availability **BUG** (A8). Hint → string catalog |
| W5 | Gesture and long-press numbers | `hooks/use-swipe.ts:30-34`; `use-swipe-to-dismiss.ts:16`; `use-pull-to-refresh.ts:19-20`; `project-status-board.tsx:287,299`; `Sidebar/SidebarContextMenu.tsx:12-14`; `useTaskSelection.ts:48`; `lib/board-page-scroll.ts:21` | Commit distance, hold time, edge zone, slop. Two long-presses disagree (280 ms vs 500 ms) | system long-press (`contextMenu`, `.draggable`); swipe-dismiss 50 pt / 300 pt/s (AP8) | **MOVE** `gesture.*` tokens (ADEV-1015 spec). 280 vs 500: **BUG** |
| W6 | My Tasks membership copied, and stale | `hooks/task-manager/useTaskDragDrop.ts:158-164,343-346` vs `lib/my-tasks-scope.ts:34-37` | Reorder set includes unassigned tasks created by me that the list does not show (AWTD-1583 removed that fallback) | core `filters::my_tasks` | **BUG** now (call `isInMyTasksScope`); **MOVE** the scope behind core |
| W7 | Comment edit/delete affordance | `components/task-detail/CommentSection.tsx:478,592-623` vs `lib/comment-permissions.ts:40-61` | UI offers Delete to the author only; the server also lets creator, assignee, managers | same: author only, in Swift on iOS and Mac (AP2) | **MOVE** `permissions.canEditComment` / `canDeleteComment`. Delete visibility: **BUG** |
| W8 | Permission rules in TS beside core calls | `lib/list-permissions.ts:446-468,504-621`; `lib/list-add-permission.ts:30-36`; `TaskManager.tsx:229-310`; `owner-leave-dialog.tsx:41-44`; `list-members-manager.tsx:117-652`; `LeftSidebar.tsx:417-520`; `projects/ResultsColumnOffer.tsx:31` | Assignable roles, agent assignment, project role, owner-leave successor, who can add | S4: core | **MOVE** `permissions.assignableRoles`, `canAssignAgent`, `projectRole`, `ownerLeave`, `canAddToLists` |
| W9 | Sidebar content rules | `Sidebar/LeftSidebar.tsx:303-343,410-524`; `ProjectsSection.tsx`; `ListItem.tsx:95` | What the sidebar lists, order, cap of 2 public sections | Swift except Projects; iOS sorts A–Z, Mac keeps cache order (AP4) | **MOVE** call core's `sidebar` (A7) |
| W10 | Row and card content rules | `components/task-row-content.tsx:19,109-165`; `lib/list-flavors.ts:130,221`; `TaskRow.tsx:222-238`; unused `isMobile` prop | Chip limit, order, which hide on public lists | L8–L10: two chips then +N | **MOVE** call `listChips`, `rows.TaskRow` (A7). Delete the dead prop |
| W11 | What a tap or click opens | `hooks/useTaskManagerController.ts:476-498`; `lib/task-options-sheet.ts:44-67`; `TaskDetailDescriptionRow.tsx:61-144`; `shared/RichTextInput.tsx:165-173` | Toggle-to-close of the details pane, sheet vs complete, reader vs inline edit | iPhone pushes details. iPad side panel **does** toggle-to-close (same row again, or a tap outside); Mac re-click on a board card closes, scrolling closes (AP7) | `leadingPicker` **MOVE** (A5, A7). Toggle-to-close, reader: decide in ADEV-1015's spec, else **BUG** |
| W12 | WebKit keyboard and focus | `lib/layout-detection.ts:187-231`; `task-detail.tsx:241-423`; `hooks/shared/useMobileKeyboard.ts:70-141`; `lib/ipad-keyboard-viewport.ts` | Keyboard-open state, autofocus suppression | n/a | **EXC** X2. Two detectors exist: merge them. `shouldPreventAutoFocus` fires for any touch ≤768 wide, not iOS only: **BUG** |
| W13 | Hardcoded motion and press values | `MainContent.tsx:529-535,709,757`; `styles/components.css:116,412-415,1213`; `useTaskManagerLayout.ts:82,150` | Parallax, press scale, spring curve, 80 px footer height | none for press (B2); no parallax; checkbox pop on complete, from `Motion` tokens | **MOVE** `motion.spring-ease`; parallax: none on iOS, so **remove** it, not a token (ADEV-1021); press scale **BUG** (B2); footer height from composer tokens |
| W14 | Debounce, autosave, feedback timers | `lib/task-search-client.ts:19`; `hooks/use-task-search.ts:4`; `user-picker.tsx:28`; `ListColorSection.tsx:29`; `ListAgentsSettings.tsx:34`; copied-label 2000 ms in 7 files; toasts `TaskManager.tsx:270,279` | Search 200 vs 300 ms for the same search; save and feedback delays | Mac search 200 ms; iOS none at the view; mention filter 100 ms; description saves on blur; no copied label (AP9) | **MOVE** `timing.*` tokens. 200 vs 300: **BUG**. Tokens landed: `timing.search-debounce-ms` 300, `autosave-debounce-ms`, `copy-feedback-ms`, `saved-feedback-ms` (ADEV-1021) |
| W15 | Sync and refresh cadence | `hooks/task-manager/useTaskListState.ts:34-43`; `offline-provider.tsx:143`; `lib/offline-retry-schedule.ts:14`; `hooks/use-agent-typing.ts:11` | Staleness, re-pull, retry | push and cursors | **EXC** X3 (retry numbers could become a shared sync-policy token) |
| W16 | Mention and reference autocomplete | `hooks/use-chat-mentions.ts:12,78-129`; `lib/task-search-client.ts:18` | Who and what `@` `#` `!` offer, order, limits | three Swift copies, limits 10/15 (iOS) vs 6/6 (Mac) (AP3) | **MOVE** `mentionPicks` rule + fixtures (extends S10) |
| W17 | Sort, filter, done-since option sets | `list-settings/filter-options.tsx:98-155`; `lib/board-done-since.ts:23-31` | Which options a picker offers; done-since saved in this browser only | options hardcoded in Swift; done-since kept in `UserDefaults` per user and list, not synced (AP5) | **MOVE** `filters.options`, `doneSince` picks. Persistence: client-only on both, so not a divergence; whether it should sync is a product call |
| W18 | List scope, subtask and search pipeline in hooks | `hooks/useFilterState.ts:311-366`; `useTaskManagerController.ts:292-318`; `useTaskDragDrop.ts:329-351` | Public scope, universal-search access, subtask nesting, depth cap 10 | core owns `filters`, `nesting` | **MOVE** call core (A7, `nesting`; `filters.scope`) |
| W19 | Board column behaviour in components | `board-column.tsx:29-31,69,173`; `lib/virtualize-task-list.ts:12`; `project-status-board.tsx:123-198,374-383`; `lib/board-page-scroll.ts` | Card gap, virtualisation threshold, a phone opens on Inbox, paging | gap B10; phone opens on Inbox, one column per page; lazy stacks, no threshold | Gap **EXC** X5. Start column, virtualisation **MOVE** (`board` surface context) |
| W20 | Four coarse-pointer subscriptions | `styles/components.css:704-739`; `board-column.tsx:29-31`; `TaskViewToggle.tsx:43-67`; `shared/RichTextInput.tsx:165-173` | One query read four ways | touch = comfortable | CSS **EXC** X6. TS: **BUG**, one `useCoarsePointer()` |
| W21 | Two components, one job | `quick-add.tsx` / `board-column-quick-add.tsx` / `priority-assignee-picker.tsx`; `ProjectListView` vs `MainContent`; `project-status-board.tsx` vs `ProjectBoard.tsx`; `LeftSidebar.tsx:303-323` vs `ListItem.tsx`, `:337-368` vs `:410-452`; `use-swipe.ts` vs `use-swipe-to-dismiss.ts`; pull-to-refresh bound at `MainContent.tsx:239`, `task-detail.tsx:1046`, `CommentSection.tsx:194` | Drift by duplication | — | **BUG** (A5, A8, W3). New: sidebar twin blocks, three pull-to-refresh mounts |
| W22 | Public lists browser forked for phones | `components/public-lists-browser.tsx:75-87,154-174,273-315,443-570` | Own breakpoint, copy flow, wording by width | no phone fork; Mac has its own sheet, and iOS decides "collaborative" in Swift (AP11) | **BUG** (fold into W1; wording to catalog) |
| W23 | iPad UA special cases | `MainContent.tsx:524-527`; `secure-attachment-viewer.tsx:209-211`; `lib/layout-detection.ts:65-68` | Spacing and modal size by UA | split by idiom + size class; the iPad panel skips the list-permission check (AP1) | Margin **BUG** (inline regex bypasses `isIPadDevice`); modal size via W1 |
| W24 | Core fallbacks kept in TS | `lib/empty-state-rule.ts:49-67`; `lib/composer-core.ts`; `lib/initials.ts:8-23`; `lib/list-permissions.ts:431-444` | Words, art, initials when core cannot be asked | DS38: initials | **MOVE** (DS38, A11, S13); retire per `CORE_RULES_FALLBACK_RETIREMENT.md` |
| W25 | PWA install and standalone checks | `components/pwa-install-prompt.tsx:25`; `push-notification-settings.tsx:115`; `reminder-settings.tsx:235` | Offer install; label a push subscription | n/a | **EXC** X4 |
| W26 | Bottom sheet drag starts on the handle only | `components/ui/bottom-sheet.tsx:71-82,118-123` (`onHandleDown/Move/Up`, `touch-none` on the handle), as of astrid-web PR #1450 (ADEV-1088, `ca1718de`) | The body is never a drag target, so a scrolling body is not captured. Detent, dim, present time and drag-to-dismiss fraction still come from core | native sheets arbitrate body scroll and drag themselves | **EXC** X20 |
| W27 | Bottom sheet is a card from `sm` up | `components/ui/bottom-sheet.tsx:114` (`max-w-md`, `mx-auto`, `sm:bottom-4`, `sm:rounded-[…]`) | Centred card of `max-w-md`, 1rem off the bottom edge, on desktop too. Sort & Filters used to be a centred dialog there | Mac has its own sheet (AP11); phones and iPad use the system sheet | **EXC** X21. Width and offset are literals: **MOVE** if core adds a sheet width token |
| W28 | Surfaces that stay modal | `components/public-lists-browser.tsx:272`; `components/completion-confirmation.tsx:56`; `components/image-picker.tsx`; `components/ui/dialog.tsx`, `components/ui/confirm-dialog.tsx` (Radix) | Centred modals over a dim, not bottom sheets | unknown | **EXC** X22. `public-lists-browser` is also W22 (phone fork): its fold into W1 can change this |

## Rows by client — astrid-ios (iPhone, iPad, Mac)

ADEV-1023, astrid-ios `main` `f70d18ef`. Paths are relative to astrid-ios. Already settled and not
restated: the per-app copies of pickers and defaults (A3, A4, A6), the board and row twins and the
Swift copies of `asks_in_lane`, board status and one permission check (A13), literals that restate
tokens (A14). "Web" names the matching web row.

| # | Group (biggest first) | Where (iOS / Mac) | What the client decides | Web | Verdict → core name |
|---|---|---|---|---|---|
| AP1 | Who may edit a task (read-only details) | `Astrid App/Views/Tasks/TaskListView.swift:1090-1124` (featured, My Tasks, then `ListPermissions.isTaskReadOnly`); `Astrid App/Views/Tasks/iPadTaskManagerView.swift:821-832` (featured only) | Whether details open read-only. The iPad copy skips the list-permission check, so a viewer can edit on iPad | W8 | **BUG** ADEV-1034. Then **MOVE** `permissions.taskReadOnly` (featured case included) |
| AP2 | Comment Edit/Delete | `Views/Tasks/CommentSectionViewEnhanced.swift:1296-1309`; `Astrid Mac/Views/MacCommentThread.swift:471-477` | Author only, `authorId == me` in Swift | W7 (same author-only answer) | **MOVE** `permissions.canEditComment` / `canDeleteComment`: ADEV-1040 (core), ADEV-1045 (Apple) |
| AP3 | `@` `#` `!` autocomplete, three copies | `CommentSectionViewEnhanced.swift:199-230` (own trigger), `:54-89`, `:245-300` (lists ≤10, tasks ≤15); `Views/Components/AutocompleteSupport.swift:103-166`; `MacAutocomplete.swift:55-69` (6 of each, members only, completed dropped) | Trigger (comment box only) and who/what is offered, how many | W16 | Comment-box trigger bypasses core `mentionTrigger`: **BUG** ADEV-1035. Candidates **MOVE** `mentionCandidates`: ADEV-1041 (core), ADEV-1046 (Apple) |
| AP4 | Sidebar content and order | `Views/Lists/ListSidebarView.swift:78-85,399,436,550-554,595`; `Astrid Mac/App/MacRootView.swift:170-175,452-454,1069-1073` | Section order, list order (iOS A–Z, Mac cache order), 2-public cap, Search row (Mac only; iOS dropped it in AITD-497), My Tasks badge (iOS Swift, Mac core) | W9 | iOS/Mac drift: **BUG** ADEV-1036. **MOVE** core `sidebar` beyond Projects: ADEV-1042 (core), ADEV-1047 (Apple) |
| AP5 | Sort, filter, done-since options | `Views/Lists/ListSortFiltersTab.swift:52-163,414-418`; `Core/Board/DoneSince.swift:25-38,131-137`; `Views/Board/BoardColumnView.swift:173-175` | Option sets, done-since presets (default This week), week start forced to Monday, kept in `UserDefaults` | W17 | **MOVE** `viewOptions`: ADEV-1043 (core), ADEV-1048 (Apple). Suspected dropped save at `:414-418` and the Monday week start: **BUG** ADEV-1037 (to confirm with a RED test) |
| AP6 | Composer gate and placement | `TaskListView.swift:118-138,527`; `MacRootView.swift:604-619` | Whether quick add shows (My Tasks, no list, feedback list checked before `ComposerRule`); bottom on iOS, top on Mac | W3 | Gate **MOVE** into core composer `offered` (with A1). Placement: core's `composer.placement` now says `fixedBottom` (phone) or `columnFooter` (iPad), ADEV-1156; the iPad app still decides it in Swift until it asks. Mac on top: **EXC** X8 |
| AP7 | What a tap opens | `TaskListView.swift:502-505,629,744-759,789-791`; `iPadTaskManagerView.swift:234-239`; `MacRootView.swift:92-99,764-775` | iPhone push; iPad panel toggles closed on a second tap; Mac re-click closes, scrolling closes the pop-out; auto-switch to board view | W11 | **MOVE** `openTask` outcome (with W11's ADEV-1015 decision). Mac scroll-close: **EXC** X9 |
| AP8 | Gesture numbers | `Extensions/View+SwipeToDismiss.swift:10-16` (50 pt, 300 pt/s, 10 pt min); `CommentSectionViewEnhanced.swift:531-537` (10 pt drag dismisses keyboard); `Views/MainTabView.swift:172,211,253,262` (drawer 0.85 of width); `TaskListView.swift:689` (indent cap 4 × 16 pt) | Commit distances, drawer size, nesting cap | W5 | **MOVE** `gesture.*` tokens (ADEV-1015 spec); nesting cap → core `nesting` |
| AP9 | Timing literals | `MacRootView.swift:573-576` (search debounce 200 ms, Mac only); `CommentSectionViewEnhanced.swift:101-103` (mention filter 100 ms); `TaskListView.swift:374` (focus 0.3 s); `MacRootView.swift:1368` (`coalesceNanos`) | Debounce and delay values; iOS has no view-level search debounce | W14 | **MOVE** onto `timing.search-debounce-ms` (300, ADEV-1021) on both apps; others → `timing.*` |
| AP10 | Comment thread twins | `CommentSectionViewEnhanced.swift` vs `MacCommentThread.swift`: Reply iOS only (`:1290-1295`), markdown on iOS (`:745`) off on Mac (`:171`), absolute vs relative times (`:1544-1566` vs `:464`), system-comment toggle (`:358` vs `:373-375`) | Same job done differently; not in `scripts/twin-views.json` | — | **BUG**: add the pair to `twin-views.json`, then one thread model (with A13) |
| AP11 | Public list browser | `Views/Lists/PublicListBrowserView.swift:59,69-70,86-88`; Mac `MacPublicListsView` (`MacRootView.swift:1390`) | "Collaborative" decided in Swift, bypassing `PublicListSections`; page size 50 | W22 (no phone fork on iOS) | **BUG** ADEV-1038 → shared `PublicListSections`, later core `publicLists` |
| AP12 | Platform branches that change behaviour | `BoardColumnView.swift:396-413,454-456`; `MainTabView.swift:11-16,72`; `iPadTaskManagerView.swift:567-579` | Composer per platform; iPad "iPhone" portrait mode by idiom + size class; landscape swipe closes the task, portrait swipe opens the sidebar | W1, W23 | Idiom and pointer: **EXC** under the size-class rule (ADEV-1021). Swipe meaning **MOVE** `revealSwipe` (half-asked through `iPadPaneLayout`) |
| AP13 | English in behaviour paths | `CommentSectionViewEnhanced.swift:358,371,462,507,1293,1445`; `AutocompleteSupport.swift:324-326`; `PublicListBrowserView.swift:143`; `Views/Board/ProjectStatusBoardView.swift:126-127`; `InlineTextEditor.swift:113`; `Views/Chat/ChatInputView.swift:28` | Copy | W4 hint | **BUG** ADEV-1039 → `Localizable.strings` |
| AP14 | Virtual list ids | `TaskListView.swift:868` (`my-tasks`, `search`, `shared`, `favorites`); Mac `MacRootView.swift:445` (`__mytasks__`) | Which selections are virtual, under two spellings | — | **MOVE** core virtual-list ids |

## Rows by client — astrid-windows

ADEV-1064 (split from Windows task e629ea50, the ADEV-1044 audit), written against astrid-core
`main` `ae37d71`, the revision Windows pins. This pass read core's emitter and `design/README.md`
and did not have an astrid-windows checkout, so each row cites core's side. Windows' own file
and line for each is still to be added by a run that can read that repo. The rows are the
divergences the ADEV-1044 audit found; the emitter facts were re-read here. "Web" names the
matching web row where there is one.

| # | Group | Where (core) | What the client decides | Web | Verdict → core name |
|---|---|---|---|---|---|
| WN1 | No Ocean theme dictionary | `crates/xtask/src/design.rs:1445-1466` (dictionaries: `Default`, `Light`, `Dark`, `HighContrast`); `design/README.md` (`windows/AstridTokens.xaml`: "No `ocean`: WinUI has no third theme", AWTD-1699, ADEV-1); `crates/astrid-rules/src/theme.rs:79` (Ocean is a *light* appearance with a different surface behind it) | Windows paints Ocean as one surface behind the chrome (astrid-windows `design/README.md`), over the Light brushes, instead of selecting a theme dictionary | Web, iOS and Mac select an `ocean` token set | **EXC** X10. Ocean's page colours still come from core's tokens; only the mechanism differs. Ocean's cyan inks on the page (not held, `design/README.md` status table) apply to this surface too |
| WN2 | WinUI accent-button key names | `crates/xtask/src/design.rs:1395-1403` (`XAML_WINUI_KEYS`: `AccentFillColorDefaultBrush` etc.); `design/README.md` (DS26 paragraph) | The values are tokens (`accent`, `accent-hover`, `accent-text`), so the colours match. What differs is that the *names* are WinUI's, and `HighContrast` omits them so the system colours win | Web names `--astrid-accent*` | **EXC** X11. Not a colour divergence: DS26 holds on Windows. A partner accent must reach these keys too, or WinUI's pale derived fill returns under it |
| WN3 | `Default` theme dictionary | `crates/xtask/src/design.rs:1445-1466`; test at `:3004-3014` (`Default` equals `Light`, ADEV-1) | WinUI resolves `Default`, not `Light`, when the system states no preference, and the shell's `ThemeBrushes.Resolve` asks for `"Default"` by name | none: no other client has a no-preference dictionary | **Closed**: the emitter has written `Default` since `99dc92c` (ADEV-1), and a test holds it equal to `Light`. Listed because the ADEV-1044 audit counted it missing when Windows was behind that revision. A Windows pin older than `99dc92c` still lacks it: **BUG** if a re-vendor finds none |
| WN4 | Shell names that are not tokens | `design/README.md` (`AstridSurface`, `AstridSurfaceHover`; "a few more names that are not tokens"); `design/AstridTokens.xaml` aliases (DS9) | Windows' shell reads aliases, not token names | n/a | **EXC**-adjacent, no new row: core emits and hash-checks them, so they cannot drift. Recorded so the next audit does not rediscover them |
| WN5 | Leading control width | `app/Astrid.App/Views/ShellResources.xaml` (`LeadingControlSize` = 32), used by the rows, the list header, quick add, board cards and column headers, and the task detail | Windows draws one 32-wide leading control everywhere, so the text lines up inside Windows (DS39, DS40). 32 is neither step of the token: `leading-control` is 34 (comfortable) and 17 (compact) | iOS conformed in ADEV-454 | **EXC** X24. It used to be typed twice (`RowLeadingColumn`, `DetailFieldIconColumn`); ADEV-1086 made it one resource |

### Windows' own behaviour: motion, gesture, timing and size class (WN6–WN9)

ADEV-1078, from Windows task beacf107 (ADEV-1015/1021/1027), read against astrid-windows `main`
`61dacef` and core `ae37d71`. The shell already draws every animation from the tokens
(`AstridPanelMs`, the `AstridSpring*` pair and `AstridCompletePopScale`, which `DesignTokenTests`
checks), and the design budget counts exactly one literal duration (`motion.durations` = 1). These
are the rows left. Paths below are astrid-windows'.

| # | Group | Where (Windows) | What the client decides | Web | Verdict → core name |
|---|---|---|---|---|---|
| WN6 | Notice dwell | `app/Astrid.App/Views/TaskRowsView.xaml.cs:251` (`NoticeShown`); `BoardView.xaml.cs:143` | The quick-add "added" notice and the selection notice stay for 2.5 s. No token answers this: `timing.banner-dismiss-ms` is 5000, and web's toasts range from 2000 to 5000 ms (W14) | Toasts at 2000–5000 ms, no shared number | **MOVE** `timing.notice-dismiss-ms`, and every client moves to it. A transient confirmation is not a banner, so pointing it at `banner-dismiss-ms` would be a **BUG**. The token is not added yet: a core task, then a pin bump and a one-line change on the Windows board |
| WN7 | Drag start distance | `app/Astrid.App/Views/BoardCard.cs:35` (`DragThreshold`) | A board card starts dragging after 4 px: Windows' system drag rectangle (SM_CXDRAG/SM_CYDRAG). The `gesture.*` distances (swipe-min 20, drawer-drag-min 10) are touch numbers. Windows has no swipe, drawer, edge-pop or long-press of its own: RightTapped and Holding are the OS's | W5 (`gesture.*` tokens) | **EXC** X12 |
| WN8 | No size class | `app/Astrid.App.ViewModels/ProjectBoardViewModel.cs:137,542` (`wide: true`); no width breakpoint anywhere in the shell | A Windows window can be narrowed below `size-class-wide-min-width` (1100) and still gets the wide project view | W1 | **EXC** X13 for now. Jon can override, and then it is a **BUG** with a Windows fix that passes the window's size class |
| WN9 | Board-state symbol motion | `app/Astrid.App/Views/BoardColumnSymbolView.cs:45-46` | Gear 8000 ms and sand 1500 ms periods, from the DS40/DS41 assets' own motion. No token | none | **EXC** X14. If the SVGs stop carrying their own timing, **MOVE** the periods into `motion.*` beside the assets |

None of these needs a Windows code change today, since nothing in the shell has a token to take.
When WN6's token lands, the Windows adoption is a pin bump plus a one-line change, filed back on
the Windows board.

### Windows' `surfaceHeader` (WN18–WN22)

ADEV-1098, from Windows task 4bb4201f (ADEV-1071), which adopted the core's `surfaceHeader` rule.
Read against the astrid-windows branch `agent/claude-code/ADEV-1071-surface-header`. Code:
`ShellViewModel.HeaderControls` and the properties under it.

| # | Group | Where (Windows) | What the client decides | Web | Verdict → core name |
|---|---|---|---|---|---|
| WN18 | Funnel on a named list | `ShellViewModel.HeaderControls` | A named list keeps its `funnel` beside the `gear`. The rule puts a list's filters in List Settings > Filters, and Windows' list settings have no Filters section | W2 | **EXC** X16. When Windows adds the Filters section, drop the funnel and the row closes |
| WN19 | No project `gear` | `ShellViewModel.HeaderControls` | A project has no `gear`: Windows has no project settings screen. The gear used to open the settings of whichever list was open before | W2 | **EXC** X17. When the screen exists, show the gear |
| WN20 | `viewSwitch` as toggles | `ShellViewModel.HeaderControls` | Up to three buttons (messages, board, project board), each a toggle with its own state, not one rotator | W2 | **EXC** X18 |
| WN21 | `sidebarToggle` position | `ShellViewModel.HeaderControls` | The sidebar's own rail at the window's edge, not a header control | W2 | **EXC** X19 |
| WN22 | No `fullScreen` control | `ShellViewModel.HeaderControls` | Windows has no full-screen board | W2 | **CLOSED** by ADEV-1159: the rule no longer has the control, so there is nothing to build |

### The rest of Windows' own source (WN10–WN17)

ADEV-1044, astrid-windows `main` `d5fc5f5`. Windows asks the core for most answers already: rows,
`sidebar`, comment suggestions, filter and view options, list-default picks, the Recently completed
picks, permissions on list settings, and initials. These are the places it still decides. Where a
Windows task already covers a row, it is named and nothing new is filed.

| # | Group | Where (Windows) | What the client decides | Web | Verdict → core name |
|---|---|---|---|---|---|
| WN10 | English in view models | 32 lines under `app/Astrid.App.ViewModels/`, e.g. `PublicListsViewModel.cs:65,94`, `PublicListViewModel.cs:127,134,152`, `Settings/AccountSettingsViewModel.cs:208,338,410`, `Settings/ConnectionsViewModel.cs:195,256`, `Settings/AgentSettingsViewModel.cs:243,371` | Offline and failure messages ("… needs a connection.") are typed in English, though the shell ships twelve languages of `Resources.resw` | W4, AP13 | **BUG** → the strings table |
| WN11 | Comment Edit/Delete | `TaskDetailViewModel.cs:2434` (`CanEdit => IsBubble && IsMine`), drawn for both Edit and Delete at `Views/TaskDetailPane.xaml:1525,1532` | Author only, in C# | W7, AP2 | **MOVE** `commentAccess`: ADEV-1061 |
| WN12 | Empty state | `Views/TaskRowsView.xaml.cs:41` (`rows.empty`) | One sentence for every kind of list | W24 | **CLOSED** by ADEV-1059 (astrid-windows PR #119): the words are core's `emptyState`. Since ADEV-1522 (PR #157) it also sends `filtered` |
| WN13 | Public lists | `Views/SidebarView.xaml:348-370`; `PublicListsViewModel.cs:61-75` | One flat list in a flyout. Web, iOS and Android draw two sections in the sidebar, two rows each | W9, AP4, AP11 | **MOVE** the core `sidebar`'s public sections: ADEV-1062 |
| WN14 | Search delay | `Views/ListHeaderView.xaml.cs:67-74`; `CommandPaletteOverlay.xaml.cs:48-51`; `TaskDetailPane.xaml.cs:741-747,983-989` | No delay on any search or on comment suggestions: the code's stated reason is that search is a cache read. `timing.search-debounce-ms` is 300 and `timing.mention-filter-debounce-ms` is 100 | W14, AP9 | **MOVE** onto the two tokens. The reason holds for every client that searches the core's cache, so if it is right the *token* should change for all, not Windows alone |
| WN15 | What a click opens | `ShellViewModel.cs:1428-1436` (`OpenOrCloseTaskAsync`) | A second click on the open task closes the pane; another row opens that one | W11, AP7: the same as iPad and Android | **MOVE** `openTask` outcome, with AP7. No divergence today |
| WN16 | Board twins | `Views/BoardView.xaml.cs:69-90` and `Views/ProjectBoardView.xaml.cs:107-128` (`StartAtTheInbox`) | "Start at the inbox when the columns do not fit" is written twice | W19, W21 | **BUG** by duplication, no visible difference today. **MOVE** the start column with W19 |
| WN17 | File size wording | `TaskDetailViewModel.cs:2493-2498` (`SizeLabel`) | "B", "KB", "MB" and whole-number rounding in C# | not compared | **MOVE** a shared size label, low priority |
| WN23 | Unsent text on a task row | `Views/TaskRowsView.xaml:623-627` ("Not synced yet" when `IsPending`); `Models.cs:237` (`HasSecondLine`) | A row that has not synced says so in a second line. The WN10–WN17 audit missed it | AN10: Jon decided on ADEV-1095 (2026-12-22) that no client marks an unsent change on a task row; iOS and Mac have none | **BUG**: remove the text and stop `HasSecondLine` counting `IsPending`. Windows task: "Task rows: remove \"Not synced yet\"" |
| WN24 | Add-task box placement | `app/Astrid.App/Views/TaskRowsView.xaml` | Since ADEV-1156 `composer.placement` answers `columnFooter` for a `regular` list, the iPad's bar. Windows asks as `regular` when its task pane is closed, and draws the box at the top of the list | AP6 (Mac on top: X8) | **EXC** X25. Windows takes the answer's text and not its placement. If Jon overrides, it is a **BUG** with a Windows fix that draws the footer |

## Rows by client — astrid-android

ADEV-1044, astrid-android `main` `add85c9`. Paths are under
`app/src/main/java/com/gracefultools/astrid/`. At this audit Android pinned core `f8a0225`, from before
`emptyState`, `surfaceHeader`, `viewOptions`, the composer rule and the `gesture.*`, `timing.*` and
`layout.size-class-*` tokens. So most rows below are answers it could not yet ask for, and
ADEV-1055 (the pin bump) is where they are adopted.

Already the core's on Android, and not a finding: sidebar sections, order and counts; filter
options; comment suggestions; list-settings permissions; read-only task details (`isCopyOnly`);
assignee, due-date and repeat options in the task detail. No hardcoded English was found in its
screens.

| # | Group (biggest first) | Where (Android) | What the client decides | Web / iOS | Verdict → core name |
|---|---|---|---|---|---|
| AN1 | Size class | `ui/PaneLayout.kt:22-23` (600 and 840 dp), read at `ui/AppRoot.kt:184-186` | Two panes from 600, permanent sidebar and pinned messages from 840. The tokens say 744 and 1100, so the same width gets a different layout on Android than on iPad | W1, AP12 | **LANDED** (layout changed in ADEV-1093): `ui/theme/PaneSizes.kt` reads `sizeClassRegularMinWidth` and `sizeClassWideMinWidth` from the vendored tokens. Android's own window classes are a convention, not a limit, so this is not an exception |
| AN2 | Empty state | `ui/AppRoot.kt:85-93` (`emptyMessage`) | Which sentence an empty list says, by kind of list, in Kotlin | W24, WN12 | **CLOSED** by ADEV-1521 (astrid-android PR #46): `emptyMessage` is deleted, and lists, My Tasks, projects and search say core's `emptyState` words, `filtered` included. An empty board column is AN13 |
| AN3 | Comment Edit/Delete | `ui/detail/DetailComments.kt:216-221` | Author only (`isMine`) | W7, AP2, WN11 | **MOVE** `commentAccess` (`canEdit` / `canDelete` on the comment row, ADEV-1075) |
| AN4 | Search delays | `ui/search/SearchViewModel.kt:34` (150 ms); `ui/common/WaitingConditionPrompt.kt:202` (200); `ui/detail/TaskDetailViewModel.kt:671` (300); `ui/lists/ListSettingsViewModel.kt:465` (300) | Three delays for a search | W14, AP9, WN14 | **BUG** → `timing.search-debounce-ms` (300) |
| AN5 | Other timings | `ui/theme/Timings.kt:21` (error banner 6000 ms; its comment says iOS uses 5 s); `:24` (copied 2000); `:12` (typing stagger 150); `ui/lists/ListSettingsViewModel.kt:463-464` (autosave 500 and 400) | How long things stay or wait | W14, AP9 | Banner **BUG** → `timing.banner-dismiss-ms` (5000). Autosave **BUG** → `timing.autosave-debounce-ms` (300). Copied and stagger already match: **MOVE** onto the tokens |
| AN6 | Gesture numbers | `ui/tasks/TaskListScreen.kt:409-428` (Material's default swipe threshold); `ui/board/BoardScreen.kt:495-496` (fling at a raw ±400 px/s, so it depends on screen density); `ui/reminders/ReminderViewModel.kt:134` (100); `ui/sidebar/SidebarDrawer.kt:127` (0.85 typed, the token exists); `ui/tasks/TaskRowView.kt:105` (indent cap 4) | Commit distances, drawer width, nesting cap | W5, AP8 | Row swipe: **remove it**, no swipe deletes a task (D80, ADEV-1262); drawer → `state.drawer-width-fraction`; cap → `state.subtask-max-depth`: **MOVE**. Pixel fling: **BUG**. Triage distance equals iOS's and has no token yet |
| AN7 | Quick-add assignee order | `ui/tasks/TaskListScreen.kt:549-550` | Quick add re-sorts the core's people (agents, you, then A–Z). The task detail's picker (`ui/detail/DetailPickers.kt:144`) draws the core's order, so Android's two pickers disagree | A3 | **FIXED** (ADEV-1205): quick add (`ui/tasks/TaskListScreen.kt`) and the task details' picker (`ui/detail/DetailPickers.kt`) both draw the core's order, with the shared words in `ui/common/AssigneeRow.kt` |
| AN8 | Option tables | `ui/lists/ListAdminTab.kt:65-75` (default due dates, times, repeats); `ui/lists/RecentlyCompletedPresets.kt:17-26` | Which defaults a list offers | W17, AP5. Windows asks the core (`ListDefaultPicks`, `RecentlyCompletedPicks`) | **MOVE** the core's picks, as Windows does |
| AN9 | Public lists | `ui/publiclists/PublicLists.kt:68-77` | "Collaborative" and the two-row limit, in Kotlin | W9, AP4, AP11 | **MOVE** the core `sidebar`'s public sections (ADEV-1076) |
| AN10 | Row content | `ui/tasks/TaskRowView.kt:262-263` (two chips, then +N); `:267` ("waiting to send" on each unsent row) | Chip limit matches the other clients. The unsent line is Android's own | W10 | Limit **MOVE** `listChips`. Unsent line: nothing about Android forces it, so it is not an exception. **Decided, Jon 2026-12-22 (ADEV-1095): none, match iOS.** An unsent change is marked on no task row, in any app. Android removes both the "waiting to send" text and the 70% dimming of the row in ADEV-1095. Evidence: astrid-ios `main` `TaskRowView.swift` and `MacTaskRow.swift` have no unsent text and no unsent opacity |
| AN11 | OS version branches | `platform/NotificationPermissionUi.kt:49-132`; `platform/ReminderAlarm.kt:65`; `ui/settings/SettingsPages.kt:374-406` | Asks for notifications and exact alarms, offers an app language | n/a | **EXC** X15 |
| AN12 | Initials and membership | `ui/common/Faces.kt:78-84` (`initialsOf`), called from the sidebar, rows, list members, insights and task detail; `ui/lists/ListSettingsViewModel.kt:97-98` (`isMember`) | A face's letters, and whether someone is already on a list, in Kotlin | W24; Windows draws the core's initials | **MOVE** the core's `initials` (the row already carries `leading.initial`) and `listMembers` |
| AN13 | Empty board column | `ui/board/BoardScreen.kt` (`empty_state_default`) | What an empty column says, in Kotlin. Split from AN2 when it closed (ADEV-1531) | not compared | **MOVE** a column answer in `emptyState`, whose `surface` is only `list` or `project` today |

## Method

Web: read-only search of `app/`, `components/`, `lib/`, `hooks/` for four kinds of code — platform
and width branches that change behaviour rather than layout, duplicated predicates (who may, what a
picker offers, what a tap opens), hardcoded timing and gesture thresholds, and surface-specific
copies of a shared component. Findings already covered by the two settled documents are cited, not
re-derived. CSS motion is almost all `--astrid-motion-*` tokens, so CSS timing is not a finding.

iOS and Mac (ADEV-1023): the same four kinds, read in `Astrid App/` and `Astrid Mac/` from the
twins in `scripts/twin-views.json` and the files the source contracts name. The two bugs that lead
the list (AP1, AP3) were re-read by hand before filing. The share extension, `TaskDetailViewNew`,
`TaskSearchModel` and the drawer constants were not read; a later pass should.

Android and the rest of Windows (ADEV-1044): the same four kinds, searched across both trees and
then read at each line cited. Neither app was run, so a row says what the code decides, not what was
seen on a device. Windows' settings dialogs and Android's agent and connection screens were searched
for copy and timing only.
