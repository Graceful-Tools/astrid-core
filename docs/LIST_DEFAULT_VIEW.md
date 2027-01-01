# A list's default view (ADEV-694)

*Spec of record. Decided by Jon, 2026-12-08: shared sort and filters are worth doing, "carefully to
not create additional complexity and to refine current Astrid features, not adding new ui elements
or complexity if it can be avoided".*

## Why it is shaped like this

On 2026-09-13 sort and filters moved from the shared `TaskList` row to a per-person row
(`UserListViewPreference`, web `lib/list-view-preferences.ts`), because changing your filter
silently changed everyone's and two people fought over one list (web task aa4e7eb0: "THERE SHOULD
BE NO SHARED SAVED FILTERS"). This feature must not bring that back. The failure was sharing that
nobody chose. The fix is sharing that **one person chooses, once, on purpose**.

## The rule

1. **Your view stays yours.** Changing a sort or a filter writes only your own row. Unchanged.
2. **A list has one default view.** It is the `TaskList` sort and filter columns, which already
   exist and are what a person with no row of their own sees. An owner or admin sets them by an
   explicit action that copies their current view to the list.
3. **Following and leaving the default.** A person with no row follows the default and sees it
   change when an admin changes it. The moment they change anything they have their own view. The
   existing "clear filters" control returns them to the default by deleting their row. On a list
   with no default this is exactly today's behaviour (no sort, no filters).
4. **A saved filter can have people as members.** A member sees the list's default filters, so web's
   refusal to add people to a saved filter (`SAVED_FILTER_MEMBER_ERROR`) goes. (Web, not core: core
   never refused it.)
5. **Sharing a view never shares a task.** A saved filter applies its filters to the tasks the
   viewer can already see (`filters::filter_refs` returns a subset of what it is given). Membership
   of a saved filter grants access to no task. Pinned in core by
   `filters::tests::adev_694_a_saved_filter_only_ever_narrows_what_the_viewer_already_has`, and on
   the server by web's own test.

`manualSortOrder` stays shared and `showSubtasks` stays as it is; neither is part of this.

## In core

| Piece | Where |
|---|---|
| "May set this list's default view" — owner and admin, its own question | `permissions::can_set_list_default_view`; `Access.canSetDefaultView`; fixture key `canSetListDefaultView` in `contracts/fixtures/permissions.json` |
| Whether a person follows the default | `TaskList.followsDefaultView` on the list payload. `true`: no view of their own. `false`: their own. Absent: the server did not say, read as their own (`TaskList::follows_default_view()`) |
| Set the list default from my current view | `Command::SetListDefaultView { listId }` |
| Return to the list default | `Command::ReturnToListDefaultView { listId }` |
| What the Sort & Filters surface draws | `filterOptions` answers `canSetDefaultView` and `followsDefaultView` beside `isFiltered` |

### Commands

Both are applied to the cache at once and journaled, so they work offline, as `updateList` entries:

- `setListDefaultView` → `PUT /api/v1/lists/{id}` with body
  `{ "defaultView": { sortBy, filterCompletion, filterDueDate, filterAssignee, filterAssignedBy,
  filterRepeating, filterPriority, filterInLists } }`. The values are my cached view, sent whole
  (a `null` is "none"), not "copy whatever my row holds when this arrives", so a replay a week later
  still writes what was chosen. Refused locally for anyone who is not owner or admin, with
  `code: "LIST_DEFAULT_VIEW_FORBIDDEN"`; the server refuses again with 403.
- `returnToListDefaultView` → `PUT /api/v1/lists/{id}` with body `{ "resetView": true }`. Any
  member may.

Both refuse My Tasks and the board's synthesised columns, which have no list row.

A local edit of the sort or of any saved filter (`updateList`, `setFilter`) flips a list that said
`followsDefaultView: true` to `false`, because the server writes a row for it. A list that said
nothing is left saying nothing.

### What the server does (astrid-web)

- `PUT /api/v1/lists/{id}` with `defaultView`: owner/admin only, else 403. Writes the values to the
  `TaskList` columns and **deletes the caller's own row**, so the admin follows what they just set.
- `PUT /api/v1/lists/{id}` with `resetView: true`: any member. Deletes the caller's
  `UserListViewPreference` row.
- Every list payload carries `followsDefaultView` for the caller: `true` when they have no row.
- The same on the legacy route. A non-admin cannot write the default on either (403).

### Known limit

The core's cache holds only the view the person sees, not the default's values. After
`returnToListDefaultView` the list is marked as following, and the old values stay on screen until
the write's answer replaces the list. A render task that wants it instant offline needs the server
to send the default beside the person's view; ask for that when it matters.

### Clear on the "Filtered" line (ADEV-1706)

Clear keeps the sort, and returning to the default cannot: `resetView` deletes the whole row. Saving
the sort again afterwards would make a new row whose empty filters hide the default's. The server also
sends `followsDefaultView` for every list, so core cannot tell a list with a default from one without.
So:

| The person | Clear |
|---|---|
| Follows the default, and it hides tasks | Not offered |
| Has their own view and no sort of their own (none, or `auto`) | Returns to the default |
| Has their own view and chose a sort | Turns the filters off and keeps the sort |

The last row leaves them with no filters rather than the default's. To return to the default's filters
*and* keep the sort, the server has to send the default's values beside the person's view, the same
addition the limit above needs.

`clearFilters` takes the filters out of the cache at once. If the default has filters of its own, they
arrive with the write's answer.

## UI budget, for the render tasks

One new control in total: "make this the default for everyone", shown only when `canSetDefaultView`,
inside the existing Sort & Filters surface. No new screens, tabs or view pickers. Reset reuses the
existing clear control, and sends `returnToListDefaultView` on a list that has a default
(`followsDefaultView` is not absent) and today's clearing otherwise.
