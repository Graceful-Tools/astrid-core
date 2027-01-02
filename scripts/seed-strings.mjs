// Seeds `strings/` — the core's own catalog — from the catalogs that already exist (task 1bdf84d7).
//
// WHY THIS IS A SCRIPT AND NOT A PASTE. The twelve languages in `strings/<locale>.json` are not
// new translations: astrid-web already carries 12 locales over ~970 keys, and astrid-windows'
// `Strings.cs` fallback table is the only place the ENGLISH of the core's own keys is written
// down. So the catalog is seeded by joining the two — core key → its English → the web key with
// the same English → that key's twelve translations. Doing that by hand once would leave nobody
// able to check it or to run it again when the next tranche arrives, so it is here, it is
// committed, and it prints what it could not find rather than quietly writing English.
//
// It is a SEEDER, not a generator. `cargo xtask gen-strings` generates the four platforms' output
// FROM `strings/`; this writes `strings/` itself, is run by hand, and its output is then reviewed
// and committed like any other data. Re-running it overwrites translations, so once a human or a
// translator has corrected one, this stops being the right tool for that key — which is why it
// reports every key it filled and from where.
//
//   node scripts/seed-strings.mjs [--check] [--only <key>[,<key>]]
//
// `--check` writes nothing and only prints the coverage report. `--only` rewrites the named keys
// (and any key under one, `a.b` covering `a.b.c`) and leaves every other key as it is. Either way a
// key this script finds no English for, such as the plurals `add-repeat-plurals.mjs` wrote, keeps
// the words it already has (ADEV-1339).

import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'

import {
  LOCALES,
  PRINTF,
  fromPrintf,
  iosCatalog,
  root,
  sameWords,
  webCatalog,
  windows,
} from './catalogs.mjs'

const out = join(root, 'strings')
const check = process.argv.includes('--check')
const onlyAt = process.argv.indexOf('--only')
const only = onlyAt < 0 ? null : (process.argv[onlyAt + 1] ?? '').split(',').filter(Boolean)
if (only && (only.length === 0 || only[0].startsWith('--'))) {
  console.error('--only needs a comma-separated list of keys')
  process.exit(1)
}
const inScope = (key) =>
  only === null || only.some((name) => key === name || key.startsWith(`${name}.`))

// Core keys whose meaning iOS already carries in other English (AITD-660). A words-match cannot
// find these: iOS says "1 hour before" where the core says "An hour before", and "Recently
// completed" where it says "Recently finished". Each is a real translation of the same choice,
// which beats one written for this catalog, so it fills a language only where nothing else
// harvested does. `with` fills a printf argument the iOS string leaves open, since the core's keys
// fix the number in the key itself.
//
// Kept short and checked by eye on purpose. Left out after reading the translations: the four
// `picker.*` times of day, whose iOS strings add the hour ("Morning (9 AM)") and whose authored
// words already match iOS once that is stripped; `lists.highest_priority`, which iOS spells
// "!!! Urgente" in three languages (not "highest"); `sort.manual` and `sort.created`, which
// the core deliberately words as a sentence ("The order I arranged") where iOS says "Manual".
const IOS_ALIASES = {
  'reminder.at_due_time': { ios: 'time.atDueTime' },
  'reminder.5_minutes_before': { ios: 'time.minutesBefore', with: { count: '5' } },
  'reminder.15_minutes_before': { ios: 'time.minutesBefore', with: { count: '15' } },
  'reminder.30_minutes_before': { ios: 'time.minutesBefore', with: { count: '30' } },
  'reminder.hour_before': { ios: 'time.hourBefore' },
  'reminder.day_before': { ios: 'time.dayBefore' },
  'reminder.week_before': { ios: 'time.weekBefore' },
  'filter.assignee.someone_else': { ios: 'assignee.someone_else' },
  'filter.assigned_by.someone_else': { ios: 'assignee.someone_else' },
  'filter.completion.recent': { ios: 'lists.recently_completed' },
  'filter.lists.not_in_a_list': { ios: 'lists.not_in_any_list' },
}

// Matches that must never be taken, however well their English agrees, because their translations
// carry a context the core's key does not have: iOS keys by prefix, and core keys whose words are
// written for this catalog on purpose. Each says why, in a file `check-strings` reads too, so the
// check never asks for a harvest this script refuses (ADEV-1339).
const exceptions = JSON.parse(readFileSync(join(root, 'scripts', 'seed-exceptions.json'), 'utf8'))
const iosNeverMatches = (iosKey) =>
  Object.keys(exceptions.iosKeyPrefixes).some((prefix) => iosKey.startsWith(prefix))
const authoredOnPurpose = (key) => exceptions.authoredOnPurpose[key] !== undefined

// ── What each key interpolates, IN ORDER ────────────────────────────────────────────────────────
//
// The order is a contract, not something a generator can infer. `.resw` writes `{0} {1}`, Android
// `%1$s %2$s` and Apple `%1$@ %2$@`, all of which are positional — so a language that reorders the
// words still has to mark which argument is which, and the only way that works is if every format
// agrees on what argument 1 is. These orders are astrid-windows' `Converters.cs` `Say()`, which is
// the only shell that assembles the repeat summary today; changing one would silently reorder a
// sentence in a shipped build.
//
// The names are the catalog's own. The core sends a `SummaryPart` carrying `count`, `values` and
// `date`, and the shell turns a count into an ordinal and a wire weekday into a word before it
// formats — so `ordinal` and `weekday` say what the argument IS rather than which field carried it.
const ARGS = {
  'repeat.every_n_days': ['count'],
  'repeat.every_n_weeks': ['count'],
  'repeat.every_n_months': ['count'],
  'repeat.every_n_years': ['count'],
  'repeat.on_weekdays': ['weekdays'],
  'repeat.on_day_of_month': ['ordinal'],
  'repeat.on_nth_weekday': ['ordinal', 'weekday'],
  'repeat.on_last_weekday': ['weekday'],
  'repeat.on_month_and_day': ['month', 'ordinal'],
  'repeat.ends_after': ['count'],
  'repeat.ends_on': ['date'],
  'tasks.addTaskToList': ['list'],
  'project_people.add.whole_project_note': ['project'],
  'project_people.delete.lose_access': ['count'],
  'project_people.group.from_project': ['project'],
  'project_people.leave.still_on': ['lists'],
  'project_people.move.gain_access': ['people'],
  'project_people.move.lose_access': ['people'],
  'project_people.names_and_more': ['names', 'count'],
  'project_people.remove.action': ['project'],
  'project_people.remove.agents_leave': ['agents'],
  'project_people.remove.loses_lists': ['lists'],
  'project_people.remove.not_removed': ['lists'],
  'project_people.remove.still_on': ['lists'],
  'empty.default': ['list'],
  'filter.lists.also_in': ['list'],
  'filtered.assigned_by.person': ['name'],
  'filtered.assignee.person': ['name'],
  'filtered.more': ['first', 'count'],
  'filtered.sentence.more': ['first', 'count'],
  'filtered.sentence.one': ['first'],
  'filtered.sentence.two': ['first', 'second'],
  'filtered.two': ['first', 'second'],
}

// ── English the core needs and no catalog anywhere carries ──────────────────────────────────────
//
// Four of the quick-add prompts are exactly the failure this task exists to end: `placeholder()`
// returns `tasks.addTaskToCurrentList`, and that key is in no catalog on any platform, so every
// client that asked for it would draw the key. Their English is authored HERE, which is now the
// right place for it — and they are the four keys a translator has to be given, since there is
// nothing to harvest their twelve languages from.
// The repeat FILTER's five rows are the other half of it, and they are a sharper find: the filter
// sheet asks for `repeat.daily` while the repeat PICKER asks for `repeating.daily`, two keys for
// one word. `Strings.cs` carries the second and not the first, so astrid-windows' filter sheet
// draws the literal text `repeat.daily` on screen today. Catalogued under both spellings here,
// because the catalog's job is to make every key the core emits sayable; making the core emit one
// of them is a change to a pinned contract and is filed separately.
const AUTHORED = {
  'tasks.addNewTask': 'Add a new task',
  'tasks.addTaskShort': 'Add task',
  'tasks.addTaskToCurrentList': 'Add a task to this list',
  'tasks.addTaskToList': 'Add a task to {list}',
  // My Tasks' "Assigned to me by others" (ADEV-1731).
  'filter.include_assigned.title': 'Assigned to me by others',
  'filter.include_assigned.none': 'Follow the date filter',
  'filter.include_assigned.recent': 'Always show recent',
  'filter.include_assigned.all': 'Always show all',
  // The "in lists" filter's per-list picks (ADEV-736).
  'filter.lists.also_in':'Also in {list}',
  'filter.lists.also_in_unavailable': "Also in a list you can't see",
  // What an empty list or project says (ADEV-945). The English is web's `emptyState.*`, word for
  // word, so the twelve languages are harvested from web; only the project's two lines are new.
  'empty.featured': 'This list is empty right now! Copy it to make it your own and start adding tasks.',
  'empty.today': 'Nothing scheduled for today! Enjoy the free time, or add something new.',
  'empty.my_tasks': "You're all caught up! No tasks assigned to you right now. Time to relax!",
  'empty.assigned': 'No tasks assigned yet! Check back later or create tasks for your team.',
  'empty.not_in_list': 'No orphaned tasks! All your tasks are organized in lists.',
  'empty.shared': 'Start collaborating! Add a task to get this shared list going.',
  'empty.public': 'Share your ideas with the world! Add tasks - anyone can see this public list.',
  'empty.personal': 'Ready to capture your thoughts? Tap add a task to create your first task!',
  'empty.default': 'Let\'s fill up "{list}"! Add your first task to get started.',
  'empty.default_no_name': 'Time to get organized! Add your first task to get started.',
  'empty.no_lists': 'No lists yet. Create your first list to get started!',
  'empty.project': 'Nothing in this project yet! Add a task to get it going.',
  // Tasks are there and a filter or a search hides them all (ADEV-1518). New words: no client had any.
  'empty.filtered': 'No matching tasks! Try changing your filters or search.',
  // The viewer may not add a task here, so nothing asks for one (ADEV-1533). New words too.
  'empty.read_only': 'No tasks here yet! When someone adds one, it will show up here.',
  // The people in a project (ADEV-1579), worded from astrid-web's docs/specs/PROJECT_MEMBERSHIP.md.
  // New words. A count never picks a plural: "{names} and 4 more" and "…: 4" read the same for any.
  'project_people.add.only_this_list': 'Only this list',
  'project_people.add.whole_project': 'The whole project',
  'project_people.add.whole_project_note':
    "They'll see every list in {project}, including lists added later.",
  'project_people.admin_on_list': 'Admin on this list',
  'project_people.delete.lose_access': 'People who will lose access to its lists: {count}',
  'project_people.group.from_project': 'From {project}',
  'project_people.group.only_on_list': 'Only on this list',
  'project_people.here_through_project':
    'This person is here through the project. Remove them from the project instead.',
  'project_people.leave.action': 'Leave project',
  'project_people.leave.still_on': "You'll still be on: {lists}",
  'project_people.move.gain_access': 'Will get access: {people}',
  'project_people.move.lose_access': 'Will lose access: {people}',
  'project_people.names_and_more': '{names} and {count} more',
  // Agents in a project (ADEV-1682).
  'agents.personal.work_from.everyone_in_project': "Everyone on the project's lists",
  'project_people.agent_here_through_project':
    'This agent is here through the project. Remove it from the project instead.',
  'project_people.remove.agents_leave': 'Agents that will leave too: {agents}',
  'project_people.refused.agent_role': 'An agent is always a member of a project, never an admin',
  'project_people.refused.forbidden':
    "Only the project's owner or an admin can change who is in it",
  'project_people.refused.goals_only':
    "This project only holds a list's goals, so people can't be added to it",
  'project_people.refused.on_github': 'GitHub decides who is on this board',
  'project_people.refused.owner_fixed':
    "The project's owner can't be changed or removed, and can't leave",
  'project_people.remove.action': 'Remove from {project}',
  'project_people.remove.also_from_lists': 'Remove from those too',
  'project_people.remove.loses_lists': "They'll lose access to: {lists}",
  'project_people.remove.not_removed':
    'Still on: {lists}. Only an admin of a list can remove them there.',
  'project_people.remove.still_on': "They'll still be on: {lists}",
  // The comment bar's attach menu (ADEV-755). iOS's wording; decision and file are harvested.
  'comment_attach.camera': 'From Camera',
  'comment_attach.documents': 'From Documents',
  'comment_attach.photos': 'From Photos',
  // The board's Done-since menu (ADEV-1043). Web's `board.doneSince.*` and `*.today`/`thisWeek`/
  // `thisMonth` words, so the twelve languages are harvested from web.
  'done_since.menu_title': 'Show Done since',
  'done_since.today': 'Today',
  'done_since.this_week': 'This week',
  'done_since.this_month': 'This month',
  'done_since.this_year': 'This year',
  'done_since.pick_date': 'Pick a date…',
  'done_since.all_time': 'All time',
  'repeat.daily': 'Daily',
  'repeat.weekly': 'Weekly',
  'repeat.monthly': 'Monthly',
  'repeat.yearly': 'Yearly',
  'repeat.custom': 'Custom',
  // The list-settings layout (ADEV-528): new keys, so no catalog has their English yet.
  'list_settings.tab.filters': 'Filters',
  'list_settings.tab.members': 'Members',
  'list_settings.tab.insights': 'Insights',
  'list_settings.tab.admin': 'Admin',
  'list_settings.tab.project_agents': 'Project & Agents',
  'list_settings.section.name_and_description': 'Name and description',
  'list_settings.section.appearance': 'Appearance',
  'list_settings.section.default_task_settings': 'Default task settings',
  'list_settings.section.external_sync': 'External sync',
  'list_settings.section.recently_completed': 'Recently completed',
  'list_settings.section.list_id': 'List ID',
  'list_settings.section.danger_zone': 'Danger zone',
  'list_settings.section.project': 'Project',
  'list_settings.section.board_columns': 'Board columns',
  'list_settings.section.board_rows': 'Board rows',
  'list_settings.section.goals': 'Goals & guardrails',
  'list_settings.section.connected_services': 'Connected services',
  'list_settings.section.ideas': 'How ideas are judged',
  'list_settings.section.ai_agent': 'AI agent',
  'list_settings.section.agent_policy': 'Agent policy',
  'list_settings.row.name': 'Name',
  'list_settings.row.description': 'Description',
  'list_settings.row.image': 'Image',
  'list_settings.row.color': 'Color',
  'list_settings.row.delete_list': 'Delete list',
  'list_settings.row.project': 'Project',
  'list_settings.row.board': 'Show as a board',
  'list_settings.row.project_key': 'Project key',
  'list_settings.row.create_project': 'Create a project',
  'list_settings.row.model': 'Model',
  'list_settings.row.repository': 'Repository',
  // The same layout for a project, and what the Members and AI agent sections hold (ADEV-1686).
  // Web's words, so the twelve languages are harvested from web.
  'list_settings.section.project_lists': 'Lists',
  'list_settings.row.delete_project': 'Delete project',
  'list_settings.part.shared_agents': 'AI agents',
  'list_settings.part.own_agents': 'Your agents',
  'list_settings.part.agents_alive': 'Agents on this board',
  'list_settings.part.privacy': 'List privacy',
  // The "Filtered" line (ADEV-1706): phrases that stand alone, away from the sheet's group titles.
  // New words but for "Clear" and "Hide", which web has.
  'filtered.label': 'Filtered:',
  'filtered.two': '{first}, {second}',
  'filtered.more': '{first} + {count} more',
  'filtered.sentence.one': 'Filters are on: {first}.',
  'filtered.sentence.two': 'Filters are on: {first} and {second}.',
  'filtered.sentence.more': 'Filters are on: {first} and {count} more.',
  'filtered.clear': 'Clear',
  'filtered.clear_sentence': 'Clear filters',
  'filtered.hide': 'Hide',
  'filtered.hide_sentence': 'Hide the filter line',
  'filtered.completion.all': 'To-do + all Done',
  'filtered.assignee.me': 'Assigned to me',
  'filtered.assignee.others': 'Assigned to others',
  'filtered.assignee.person': 'Assigned to {name}',
  'filtered.due.today': 'Due today',
  'filtered.due.this_week': 'Due this week',
  'filtered.due.this_month': 'Due this month',
  'filtered.priority.highest': 'Highest priority',
  'filtered.priority.high': 'High priority',
  'filtered.priority.medium': 'Medium priority',
  'filtered.priority.low': 'Low priority',
  'filtered.assigned_by.me': 'Assigned by me',
  'filtered.assigned_by.others': 'Assigned by others',
  'filtered.assigned_by.person': 'Assigned by {name}',
  'filtered.repeating.custom': 'Custom repeat',
}

// Translations written for this catalog rather than harvested, because no catalog on any reachable
// platform carries the key. Kept as data in a file of its own so that a native speaker correcting
// one is editing a reviewable input rather than a generated artefact — re-running this seeder
// keeps their correction.
const authoredPath = join(root, 'scripts', 'authored-translations.json')

// ── Reading the sources ─────────────────────────────────────────────────────────────────────────

/** Every key the core emits, asked of the core rather than listed here. */
function coreKeys() {
  return execFileSync('cargo', ['run', '-q', '-p', 'xtask', '--', 'strings-keys'], {
    cwd: root,
    encoding: 'utf8',
  })
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
}

/**
 * astrid-windows' `Strings.cs` fallback table, which is where the core keys' English lives.
 *
 * Parsed rather than copied, so re-running this picks up a correction made in the shell. The
 * entries are `["key"] = "text",` with C# escapes; only `\"` and `\\` occur.
 */
function windowsEnglish() {
  const table = {}
  let source
  try {
    source = readFileSync(join(windows, 'app/Astrid.App/Strings.cs'), 'utf8')
  } catch {
    // Optional like astrid-ios (ADEV-776): a key whose English only the shell carries is then
    // reported under NO ENGLISH AT ALL rather than the whole run failing.
    console.warn('astrid-windows is not beside this checkout: seeding without its Strings.cs and German')
    return table
  }
  for (const match of source.matchAll(/\["([^"]+)"\]\s*=\s*"((?:[^"\\]|\\.)*)"/g)) {
    table[match[1]] = match[2].replace(/\\"/g, '"').replace(/\\\\/g, '\\')
  }
  return table
}

/**
 * One of astrid-windows' `.resw` files, keyed back by the core's dotted keys.
 *
 * The shell ships two languages, and its German is a real translation of exactly the keys this
 * catalog is about — the only translated copy of them that is reachable from here at all. The
 * resource names are the dotted keys with underscores (`Strings.Get` makes that swap), so the only
 * way back is to ask which core key underscores to this name.
 */
function windowsResw(language, keys) {
  const path = join(windows, 'app/Astrid.App/Strings', language, 'Resources.resw')
  let source
  try {
    source = readFileSync(path, 'utf8')
  } catch {
    return {}
  }
  const byName = {}
  for (const match of source.matchAll(
    /<data name="([^"]+)"[^>]*>\s*<value>([\s\S]*?)<\/value>/g,
  )) {
    byName[match[1]] = match[2]
      .replace(/&lt;/g, '<')
      .replace(/&gt;/g, '>')
      .replace(/&quot;/g, '"')
      .replace(/&apos;/g, "'")
      .replace(/&amp;/g, '&')
  }
  const table = {}
  for (const key of keys) {
    const name = key.replace(/\./g, '_')
    if (byName[name] !== undefined) table[key] = byName[name]
  }
  return table
}

// ── The join ────────────────────────────────────────────────────────────────────────────────────

const emitted = coreKeys()
const keys = emitted.filter(inScope)
for (const name of only ?? []) {
  if (!keys.some((key) => key === name || key.startsWith(`${name}.`))) {
    console.error(`--only ${name}: the core emits no such key`)
    process.exit(1)
  }
}
const fromWindows = windowsEnglish()
const catalogs = Object.fromEntries(LOCALES.map((locale) => [locale.tag, webCatalog(locale.web)]))
// The shell's own German, which is a translation of these exact keys. It wins over a words-match
// against web, and loses to nothing.
const fromWindowsGerman = windowsResw('de-DE', keys)
let authoredTranslations = {}
try {
  authoredTranslations = JSON.parse(readFileSync(authoredPath, 'utf8'))
} catch {
  // Not there yet on a first run; the report below says how many keys want one.
}

// English text → every web key that says it. A list, because web says "Priority" under four keys
// and they need not be translated identically.
const byEnglish = new Map()
for (const [key, text] of Object.entries(catalogs.en)) {
  const words = sameWords(text)
  if (!words) continue
  if (!byEnglish.has(words)) byEnglish.set(words, [])
  byEnglish.get(words).push(key)
}

// iOS's twelve, and the same English index over them (AITD-660).
const iosCatalogs = Object.fromEntries(LOCALES.map((locale) => [locale.tag, iosCatalog(locale)]))
// Said out loud (ADEV-776): seeding without astrid-ios used to fall back to
// `authored-translations.json` silently, which shipped hand-written words for English iOS already
// translates (ADEV-755).
if (Object.keys(iosCatalogs.en).length === 0) {
  console.warn(
    'WARNING: astrid-ios is not beside this checkout. Nothing is harvested from it, and new keys\nfall back to authored-translations.json; `cargo xtask check-strings` fails such a key later.',
  )
}
// An alias naming an iOS key that has gone is a rename on that side, and it would quietly fall
// back to the authored words; say so instead. Skipped when astrid-ios is not beside this checkout.
if (Object.keys(iosCatalogs.en).length > 0) {
  for (const [key, alias] of Object.entries(IOS_ALIASES)) {
    if (iosCatalogs.en[alias.ios] === undefined) {
      throw new Error(`IOS_ALIASES: ${key} names ${alias.ios}, which astrid-ios no longer carries`)
    }
  }
}
const iosByEnglish = new Map()
for (const [key, text] of Object.entries(iosCatalogs.en)) {
  const words = sameWords(text)
  if (!words) continue
  if (!iosByEnglish.has(words)) iosByEnglish.set(words, [])
  iosByEnglish.get(words).push(key)
}

/** How close a web or iOS key is to a core key, for choosing between several that say the same words. */
function affinity(coreKey, otherKey) {
  const left = coreKey.split('.')
  const right = otherKey.split('.')
  let shared = 0
  for (const segment of left) if (right.includes(segment)) shared += 1
  // A leaf that matches is worth more than a namespace that does: `filter.due.today` should prefer
  // web's `...dueToday` over anything else merely sitting under `filter`. Underscores go on both
  // sides, since web's leaves are camelCase and iOS's are snake_case like the core's.
  const leaf = (segments) => segments[segments.length - 1].replace(/_/g, '').toLowerCase()
  if (leaf(right) === leaf(left)) shared += 2
  return shared
}

const english = {}
const translations = Object.fromEntries(LOCALES.map((locale) => [locale.tag, {}]))
const report = { authored: [], exact: [], matched: [], englishOnly: [], noEnglish: [], ios: new Map() }
// Where each value came from, per language and key. `provenance.json` is computed from this, so a
// key is recorded as authored only while one of its values really is.
const sourceOf = Object.fromEntries(LOCALES.map((locale) => [locale.tag, {}]))

for (const key of keys) {
  // 1. The English. Authored here where nothing carries it, else the shell's own table, else web's
  //    key of the same name (the `tasks.*` keys are web's spelling already).
  const text = AUTHORED[key] ?? fromWindows[key] ?? catalogs.en[key]
  if (text === undefined) {
    report.noEnglish.push(key)
    continue
  }
  english[key] = text

  // 2. The other eleven. A key web carries under the same NAME is the strongest evidence there is;
  //    otherwise the web key that says the same words in English carries the same words in Russian.
  let source = null
  if (catalogs.en[key] !== undefined) {
    source = key
    report.exact.push(key)
  } else {
    const candidates = byEnglish.get(sameWords(text)) ?? []
    if (candidates.length > 0) {
      source = candidates.slice().sort((a, b) => affinity(key, b) - affinity(key, a))[0]
      report.matched.push(`${key} ← ${source}`)
    }
  }

  // iOS, two ways (AITD-660). Under the core's own key, but only while iOS's English says the same
  // words, because iOS reuses some of these names for different text: its `picker.morning` is
  // "Morning (9 AM)" and its `priority.none` is "None", and their translations say that. Otherwise,
  // as with web, the iOS key whose English says the same words, provided its placeholders map onto
  // this key's arguments.
  const names = ARGS[key] ?? []
  const iosEnglish = iosCatalogs.en[key]
  const iosSameKey =
    iosEnglish !== undefined &&
    sameWords(iosEnglish) === sameWords(text) &&
    fromPrintf(iosEnglish, names) !== undefined
      ? key
      : null
  const iosMatches = (iosByEnglish.get(sameWords(text)) ?? []).filter(
    (candidate) =>
      !iosNeverMatches(candidate) &&
      fromPrintf(iosCatalogs.en[candidate], names) !== undefined,
  )
  const iosWords =
    iosMatches.length > 0
      ? iosMatches.slice().sort((a, b) => affinity(key, b) - affinity(key, a))[0]
      : null
  // An iOS value identical to the English is iOS not having translated that string yet (it has a
  // few), so it never outranks a real translation further down the order.
  const fromIosRaw = (tag, iosKey) => {
    const raw = iosKey === null ? undefined : iosCatalogs[tag][iosKey]
    return raw === undefined ? undefined : fromPrintf(raw, names)
  }
  const fromIos = (tag, iosKey) => {
    const value = fromIosRaw(tag, iosKey)
    return value === text ? undefined : value
  }
  // An alias says the same thing in other English, so it is read with the alias's own arguments and
  // then has any `with` values filled in.
  const alias = IOS_ALIASES[key]
  const fromIosAlias = (tag) => {
    if (alias === undefined) return undefined
    const raw = iosCatalogs[tag][alias.ios]
    const fixed = Object.keys(alias.with ?? {})
    let value = raw === undefined ? undefined : fromPrintf(raw, [...fixed, ...names])
    if (value === undefined) return undefined
    for (const name of fixed) value = value.replaceAll(`{${name}}`, alias.with[name])
    return raw === iosCatalogs.en[alias.ios] ? undefined : value
  }

  // 3. Fill each language from the best evidence there is for it, in this order:
  //      the shell's own translation of THIS key > iOS's, under this key with the same English >
  //      web's, by key or by words > iOS's, by words > one written for this catalog > English.
  //    The shell's German and iOS's same-key strings lead because each is a translation of the
  //    very key being asked about. A words-match is a translation of the same English under a
  //    different key, which is nearly as good and is still somebody's work rather than a guess.
  //    Web's words-match outranks iOS's only because it came first: a tranche-1 value stays put
  //    unless something better than another words-match replaces it.
  let harvested = 0
  for (const locale of LOCALES) {
    const tag = locale.tag
    if (tag === 'en') {
      translations.en[key] = text
      continue
    }
    // Web's value is held to iOS's rule (ADEV-1339): identical to the English, it may only be
    // untranslated, so a real translation lower down wins. With none there, it stands: Dutch does
    // say "Filters".
    const fromWeb = source === null ? undefined : catalogs[tag][source]
    const webTranslated = fromWeb === text ? undefined : fromWeb
    const authored = authoredTranslations[key]?.[tag]
    const authoredTranslated = authored === text ? undefined : authored
    const candidates = [
      ['authored', authoredOnPurpose(key) ? authored : undefined, 'authored-translations.json'],
      ['shell', tag === 'de' ? fromWindowsGerman[key] : undefined, 'astrid-windows de-DE'],
      ['ios', fromIos(tag, iosSameKey), iosSameKey],
      ['web', webTranslated, source],
      ['ios', fromIos(tag, iosWords), iosWords],
      ['ios', fromIosAlias(tag), alias?.ios ?? null],
      ['authored', authoredTranslated, 'authored-translations.json'],
      ['web', fromWeb, source],
      // iOS says the English word and the authored file says that IS the word ("Color" in Spanish):
      // iOS supplies it, and the key does not rest on the authored file.
      ['ios', authored === text ? fromIosRaw(tag, iosSameKey ?? iosWords) : undefined, iosSameKey ?? iosWords],
      ['authored', authored, 'authored-translations.json'],
    ]
    const [from, value, where] = candidates.find(([, candidate]) => candidate !== undefined) ?? [
      'english',
      text,
      null,
    ]
    sourceOf[tag][key] = from
    if (from === 'ios') {
      const line = `${key} ← ${where}`
      report.ios.set(line, (report.ios.get(line) ?? 0) + 1)
    }
    if (value !== text) harvested += 1
    // English is the fallback, and a visible one: the report below counts every value that is
    // still English, so "untranslated" is a number somebody can act on rather than a silence.
    translations[tag][key] = value
  }

  if (source !== null) {
    // already reported as exact or matched
  } else if (harvested > 0) {
    report.matched.push(`${key} ← astrid-windows de-DE / astrid-ios / authored`)
  } else if (AUTHORED[key]) {
    report.authored.push(key)
  } else {
    report.englishOnly.push(key)
  }
}

// Placeholders: the core's catalog is ICU with NAMED arguments, so the `{0}` the Windows table
// carries, and web's own argument names, are rewritten into this key's names — BY POSITION, since
// that is the only thing a `{0}` carries.
//
// A message that ALREADY uses this key's names is left exactly alone, and that exception is the
// whole correctness of this step rather than a nicety. A translation is free to reorder the
// arguments — Spanish writes `el {ordinal} de {month}` where English writes `on {month}
// {ordinal}` — so rewriting by position would rename `ordinal` to `month` and produce "el 3 de
// marzo" as "el marzo de 3". It did exactly that before this check existed.
const renameByPosition = (value, names) => {
  const used = [...value.matchAll(/\{([^}]*)\}/g)].map((match) => match[1])
  if (used.length === 0) return value
  if (used.every((name) => names.includes(name))) return value
  let index = 0
  return value.replace(/\{[^}]*\}/g, () => `{${names[index++] ?? 'arg'}}`)
}
for (const [key, names] of Object.entries(ARGS)) {
  for (const locale of LOCALES) {
    const value = translations[locale.tag][key]
    if (value === undefined) continue
    translations[locale.tag][key] = renameByPosition(value, names)
  }
  if (english[key] !== undefined) english[key] = renameByPosition(english[key], names)
}

// ── What it found ───────────────────────────────────────────────────────────────────────────────

// A value identical to English is untranslated — unless the authored file says that IS the
// translation. `({count}x)` is written the same way in every one of the twelve, and counting it as
// a gap would leave a number nobody could ever drive to zero.
const deliberate = (key, tag) => authoredTranslations[key]?.[tag] !== undefined
const stillEnglish = {}
for (const locale of LOCALES) {
  if (locale.tag === 'en') continue
  stillEnglish[locale.tag] = keys.filter(
    (key) =>
      english[key] !== undefined &&
      translations[locale.tag][key] === english[key] &&
      !deliberate(key, locale.tag),
  )
}
const untranslated = Object.fromEntries(
  Object.entries(stillEnglish).map(([tag, list]) => [tag, list.length]),
)

console.log(`keys the core emits: ${keys.length}`)
console.log(`  English from the shell table or web, by name: ${report.exact.length}`)
console.log(`  English matched to a web key by its words:    ${report.matched.length}`)
console.log(`  English authored here (no catalog has it):    ${report.authored.length}`)
console.log(`  English found but no translations:            ${report.englishOnly.length}`)
if (report.noEnglish.length > 0) {
  console.log(`\nNO ENGLISH AT ALL (${report.noEnglish.length}):`)
  for (const key of report.noEnglish) console.log(`  ${key}`)
}
if (report.englishOnly.length > 0) {
  console.log(`\nEnglish only, needs a translator (${report.englishOnly.length}):`)
  for (const key of report.englishOnly) console.log(`  ${key}`)
}
console.log('\nstill English per locale:')
for (const [tag, count] of Object.entries(untranslated)) console.log(`  ${tag}: ${count}`)

// Values that now come from astrid-ios, and the authored translations they replace (AITD-660).
// An authored value nothing reads any more is pruned from `authored-translations.json` below, so
// the file a native speaker is asked to review holds only words that ship. A value identical to
// the English stays: that entry is what marks it deliberate (see `deliberate`, above).
const translated = LOCALES.filter((locale) => locale.tag !== 'en').map((locale) => locale.tag)
const superseded = []
for (const [key, row] of Object.entries(authoredTranslations)) {
  if (key.startsWith('$') || english[key] === undefined) continue
  for (const tag of Object.keys(row)) {
    if (sourceOf[tag]?.[key] !== 'authored' && translations[tag]?.[key] !== english[key]) {
      superseded.push([key, tag])
    }
  }
}
const fromIosCount = [...report.ios.values()].reduce((sum, count) => sum + count, 0)
console.log(`\nvalues from astrid-ios: ${fromIosCount}, across ${report.ios.size} keys`)
for (const [line, count] of report.ios) console.log(`  ${line}  (${count} of ${translated.length})`)
console.log(`authored translations superseded and pruned: ${superseded.length}`)

if (check) process.exit(report.noEnglish.length > 0 ? 1 : 0)

// ── Writing it ──────────────────────────────────────────────────────────────────────────────────

const stable = (table) =>
  Object.fromEntries(
    Object.keys(table)
      .sort()
      .map((key) => [key, table[key]]),
  )

mkdirSync(out, { recursive: true })

// What this run did not decide stays as it is on disk: the keys outside `--only`, and any emitted
// key with no English here. A key the core stopped emitting is still dropped.
const onDisk = (file) => {
  try {
    return JSON.parse(readFileSync(join(out, file), 'utf8'))
  } catch (error) {
    if (error.code === 'ENOENT') return {}
    throw error
  }
}
const isKept = (key) => emitted.includes(key) && english[key] === undefined
const kept = (table = {}) => Object.fromEntries(Object.entries(table).filter(([key]) => isKept(key)))

const catalog = {
  note: 'GENERATED first by scripts/seed-strings.mjs, then maintained by hand. See strings/README.md.',
  keys: stable({
    ...kept(onDisk('catalog.json').keys),
    ...Object.fromEntries(
      Object.keys(english).map((key) => [key, ARGS[key] ? { args: ARGS[key] } : {}]),
    ),
  }),
}
writeFileSync(join(out, 'catalog.json'), `${JSON.stringify(catalog, null, 2)}\n`)

// Where each key's twelve languages CAME from, so the next person can tell a shipped translation
// from one written for this catalog without reading the seeder. `check-strings` asserts the three
// lists partition the catalog, which is what stops a key quietly losing its provenance when it
// gains a translation.
//
// Decided from what each value actually came from (AITD-660). Before, a key was "authored"
// whenever `authored-translations.json` had a row for it, so a key web or iOS had since
// translated in full still read as wanting a native speaker's pass. Now it is authored while ANY
// of its languages still rests on that file, English-only while every one is English, and
// harvested otherwise.
const restsOn = (key, from) => translated.some((tag) => sourceOf[tag][key] === from)
const provenanceBefore = onDisk('provenance.json')
const listed = (kind, belongs) =>
  [...(provenanceBefore[kind] ?? []).filter(isKept), ...Object.keys(english).filter(belongs)].sort()
const provenance = {
  note: 'GENERATED by scripts/seed-strings.mjs. Which evidence each key\'s translations rest on. See strings/README.md.',
  harvested: listed(
    'harvested',
    (key) =>
      !restsOn(key, 'authored') && !translated.every((tag) => sourceOf[tag][key] === 'english'),
  ),
  authored: listed('authored', (key) => restsOn(key, 'authored')),
  englishOnly: listed('englishOnly', (key) =>
    translated.every((tag) => sourceOf[tag][key] === 'english'),
  ),
}

// Prune the superseded authored translations, line by line, so the file keeps its hand-made
// layout (one key per line, blank lines between groups) and its diff shows only what went.
if (superseded.length > 0) {
  const drop = new Set(superseded.map(([key, tag]) => `${key}\u0000${tag}`))
  const lines = readFileSync(authoredPath, 'utf8').split('\n')
  const kept = []
  for (const line of lines) {
    const match = line.match(/^(\s*)("(?:[^"\\]|\\.)*"): (\{.*\})(,?)$/)
    if (!match || match[2] === '"$note"') {
      kept.push(line)
      continue
    }
    const key = JSON.parse(match[2])
    const row = JSON.parse(match[3])
    const remaining = Object.entries(row).filter(([tag]) => !drop.has(`${key}\u0000${tag}`))
    if (remaining.length === 0) continue
    const body = remaining.map(([tag, value]) => `${JSON.stringify(tag)}: ${JSON.stringify(value)}`)
    kept.push(`${match[1]}${match[2]}: { ${body.join(', ')} },`)
  }
  // Only the last entry goes without a comma, and the one removed may have been it.
  const last = kept.findLastIndex((line) => /^\s*".*\},?$/.test(line))
  kept[last] = kept[last].replace(/,$/, '')
  // A group whose every row went leaves two blank lines where it was.
  const text = kept.join('\n').replace(/\n{3,}/g, '\n\n')
  JSON.parse(text) // a malformed rewrite fails here, before anything is written
  writeFileSync(authoredPath, text)
}
writeFileSync(join(out, 'provenance.json'), `${JSON.stringify(provenance, null, 2)}\n`)
writeFileSync(join(out, 'locales.json'), `${JSON.stringify({ locales: LOCALES }, null, 2)}\n`)
for (const locale of LOCALES) {
  writeFileSync(
    join(out, `${locale.tag}.json`),
    `${JSON.stringify(stable({ ...kept(onDisk(`${locale.tag}.json`)), ...translations[locale.tag] }), null, 2)}\n`,
  )
}
console.log(`\nwrote ${LOCALES.length} locales, catalog.json and locales.json to strings/`)
