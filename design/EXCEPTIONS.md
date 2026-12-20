# Client exceptions register

A client that differs from its family reference **on purpose** is listed here (astrid-web
ADEV-1014, Jon 2026-12-20). Exceptions are exceptions: the default is that every client copies its
family's reference and gets behaviour from core.

| Family (width class) | Reference | Copies it |
|---|---|---|
| Phone (`compact`) | iPhone app | phone web, Android phone |
| Tablet (`regular`) | iPad app | tablet web, Android tablet |
| Desktop (`wide`, compact density) | Mac app | desktop web, Windows |

VS Code is a standing exception: editor colours come from the editor's theme.

## Rules for an entry

1. **What differs**, in one sentence a person can check on screen.
2. **Which client** (and family).
3. **Why the platform forces it**: the API, engine or OS rule that cannot do the reference
   behaviour. "Easier on web" is not a reason.
4. **Who agreed** and when. A contested entry is decided by Jon with a Decision card.
5. A link to the fixture or token that pins it, where one exists.

Review holds a PR that adds client-only behaviour with no entry here. This file is for
behaviour; appearance differences stay in the register in [`README.md`](./README.md).

## Entries

| ID | What differs | Client | Why the platform forces it | Agreed | Pinned by |
|---|---|---|---|---|---|
| X1 | Editor colours follow the editor's theme, not Astrid's tokens | VS Code | The extension host draws inside the editor's theme | standing exception | none |

The seeding audit, "every place a client decides behaviour that core should own", adds the
existing divergences here, or files each as a task to move into core.
