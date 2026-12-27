// Writes `strings/shared/` — the strings iOS and web both carry, hoisted into the core catalog
// (AITD-662, Jon's option 1).
//
// WHAT IT TAKES. Every astrid-ios key whose English is exactly a web key's English, once iOS's
// printf placeholders are put into web's named arguments by index. "Exactly" is deliberate: these
// are the strings the two clients already agree on word for word, so hoisting them changes no
// screen. A string the two say differently is a product decision about which one is right, and is
// not this script's to make.
//
// WHAT IT NAMES THEM. iOS's key in the core's dotted snake_case (`time.atDueTime` becomes
// `time.at_due_time`): divergences follow iOS, and the core's keys are snake_case. `sources.json`
// keeps the iOS key and the web keys each one came from, which is what a client's switch-over
// needs to re-point its lookups.
//
// WHERE THE WORDS COME FROM, per language: iOS's translation, then web's. A value iOS leaves in
// English never outranks a real translation from web, the rule `seed-strings.mjs` already has.
//
// WHAT IT LEAVES OUT, and lists: anything it cannot carry into all four formats without changing
// a word — ICU plurals and selects, a literal `%` (it means "format argument" to three of the four
// formats), a brace that is not an argument, an apostrophe before a brace (ICU reads it as
// quoting), a language with no usable value, and names that collide with the core's keys or with
// each other once the dots become underscores.
//
// It is a SEEDER, like `seed-strings.mjs`: run by hand, its output reviewed and committed, and
// `cargo xtask gen-strings` then generates the four formats from it.
//
//   node scripts/hoist-shared-strings.mjs [--check] [--only settings.agents,settings.openclaw.subtitle]
//   node scripts/hoist-shared-strings.mjs [--check] --web-first chat.computer,chat.agentWorking
//
// `--only` refreshes the keys under those prefixes and keeps every other key as it is.
// `--web-first` takes the WEB keys under those prefixes though iOS does not say them yet, so a
// feature web shipped first is worded here before iOS builds it (ADEV-1289). It needs no iOS
// checkout and keeps every other key as it is. Such a key has no `ios` in `sources.json`; every
// later run carries it from web until iOS has the same key and English, and then it is ordinary.
// `--check` writes nothing and prints the report. ASTRID_WEB_DIR / ASTRID_IOS_DIR point it at
// another checkout (see `catalogs.mjs`).

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { LOCALES, PRINTF, fromPrintf, iosCatalog, root, webCatalog } from './catalogs.mjs'

const check = process.argv.includes('--check')
/** The comma-separated prefixes after a flag, or `null` without the flag. */
const prefixes = (flag) => {
  const at = process.argv.indexOf(flag)
  if (at < 0) return null
  const value = process.argv[at + 1]
  if (!value || value.startsWith('--')) {
    console.error(`${flag} needs a comma-separated list of key prefixes`)
    process.exit(1)
  }
  return value.split(',')
}
const only = prefixes('--only')
const webFirst = prefixes('--web-first')
if (only && webFirst) {
  console.error('--only and --web-first are two different runs')
  process.exit(1)
}
const out = join(root, 'strings', 'shared')

// ── Names ───────────────────────────────────────────────────────────────────────────────────────

/** A dotted key every format can hold: segments of letters, digits and underscores. */
const KEY = /^[A-Za-z0-9_]+(\.[A-Za-z0-9_]+)*$/

/** iOS's key in the core's dotted snake_case. `tasks.taskId.copy` → `tasks.task_id.copy`. */
function snakeKey(key) {
  return key
    .split('.')
    .map((segment) =>
      segment
        .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
        .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
        .toLowerCase(),
    )
    .join('.')
}

const flat = (key) => key.replace(/\./g, '_')

// ── Values ──────────────────────────────────────────────────────────────────────────────────────

const PLACEHOLDER = /\{([A-Za-z0-9_]+)\}/g

/** The `{name}`s of an ICU value, in order. */
const namesIn = (text) => [...text.matchAll(PLACEHOLDER)].map((match) => match[1])

/**
 * Why a value cannot be carried into all four formats unchanged, or `null` when it can.
 * `names` is the key's declared arguments; every one must appear and nothing else may.
 */
function unsafe(text, names) {
  if (/\{\s*[A-Za-z0-9_]+\s*,/.test(text)) return 'an ICU plural or select'
  if (text.includes('%')) return 'a literal %'
  if (/'[{}]/.test(text)) return 'an apostrophe before a brace'
  const rest = text.replace(PLACEHOLDER, '')
  if (/[{}]/.test(rest)) return 'a brace that is not an argument'
  const used = new Set(namesIn(text))
  if (used.size !== names.length || names.some((name) => !used.has(name))) {
    return 'arguments that differ from the English'
  }
  return null
}

/**
 * The iOS value in the key's named arguments, or `undefined`. Positions come from `names`, which
 * is indexed by printf position.
 */
function fromIos(value, names) {
  if (value === undefined) return undefined
  // `%%` is a literal percent, which `unsafe` refuses; catch it here, before `fromPrintf` turns it
  // into a bare `%` that a later step could mistake for something else.
  if (value.includes('%%')) return undefined
  const text = fromPrintf(value, names)
  if (text === undefined || unsafe(text, names.filter(Boolean))) return undefined
  return text
}

/**
 * The argument names an iOS English value takes from a web English value: the k-th placeholder
 * iOS writes gets the k-th name web writes, at iOS's printf position. `null` when they disagree in
 * number.
 */
function namesByPosition(iosEnglish, webEnglish) {
  const web = namesIn(webEnglish)
  const positions = []
  let next = 0
  for (const match of iosEnglish.matchAll(PRINTF)) {
    if (match[2] === '%') continue
    positions.push(match[1] === undefined ? next++ : Number(match[1]) - 1)
  }
  if (positions.length !== web.length) return null
  const names = []
  positions.forEach((position, k) => {
    names[position] = web[k]
  })
  if (names.length !== web.length || names.some((name) => name === undefined)) return null
  if (new Set(names).size !== names.length) return null
  return names
}

// ── The join ────────────────────────────────────────────────────────────────────────────────────

const ios = Object.fromEntries(LOCALES.map((locale) => [locale.tag, iosCatalog(locale)]))
const web = Object.fromEntries(LOCALES.map((locale) => [locale.tag, webCatalog(locale.web)]))
const translated = LOCALES.filter((locale) => locale.tag !== 'en').map((locale) => locale.tag)

if (!webFirst && Object.keys(ios.en).length === 0) {
  console.error('no astrid-ios Localizable.strings found; set ASTRID_IOS_DIR')
  process.exit(1)
}

const coreKeys = Object.keys(
  JSON.parse(readFileSync(join(root, 'strings', 'catalog.json'), 'utf8')).keys,
)
const coreFlat = new Map(coreKeys.map((key) => [flat(key), key]))

// Web keys by their English with the arguments blanked, so iOS's `%@` and web's `{list}` meet.
const shape = (text) => text.replace(PLACEHOLDER, '\u0000')
const webByShape = new Map()
for (const [key, text] of Object.entries(web.en)) {
  if (!text.trim()) continue
  const at = shape(text)
  if (!webByShape.has(at)) webByShape.set(at, [])
  webByShape.get(at).push(key)
}

const skipped = new Map() // reason → [iOS key]
const skip = (reason, key) => {
  if (!skipped.has(reason)) skipped.set(reason, [])
  skipped.get(reason).push(key)
}

const hoisted = new Map() // shared key → { ios, web, names, values, sources }
const flatTaken = new Map() // flat name → shared key

// Sorted, and keys already in snake_case first, so a collision keeps the name that needs no
// rename on iOS.
const iosKeys = Object.keys(webFirst ? {} : ios.en).sort((a, b) => {
  const renamed = (key) => (snakeKey(key) === key ? 0 : 1)
  return renamed(a) - renamed(b) || a.localeCompare(b)
})

for (const iosKey of iosKeys) {
  const iosEnglish = ios.en[iosKey]
  if (!KEY.test(iosKey)) {
    skip('an iOS key that is not dotted words', iosKey)
    continue
  }
  if (iosEnglish.includes('%%')) {
    skip('a literal % in the English', iosKey)
    continue
  }
  const at = shape(iosEnglish.replace(PRINTF, (whole, _index, conversion) => (conversion === '%' ? '%' : '\u0000')))
  const candidates = (webByShape.get(at) ?? []).slice().sort()
  if (candidates.length === 0) continue // not shared: the ordinary case, not a skip

  // The first web key whose arguments line up with iOS's and whose English then matches exactly.
  let names = null
  let english = null
  for (const webKey of candidates) {
    const tried = namesByPosition(iosEnglish, web.en[webKey])
    if (!tried) continue
    const text = fromPrintf(iosEnglish, tried)
    if (text === web.en[webKey]) {
      names = tried
      english = text
      break
    }
  }
  if (names === null) {
    skip('arguments iOS and web cannot line up', iosKey)
    continue
  }
  const why = unsafe(english, names)
  if (why) {
    skip(`${why} in the English`, iosKey)
    continue
  }
  const webKeys = candidates.filter((webKey) => web.en[webKey] === english)

  const key = snakeKey(iosKey)
  if (coreKeys.includes(key)) {
    skip('already a core key', iosKey)
    continue
  }
  if (coreFlat.has(flat(key))) {
    skip(`flattens onto core key ${coreFlat.get(flat(key))}`, iosKey)
    continue
  }
  if (flatTaken.has(flat(key))) {
    skip(`flattens onto ${flatTaken.get(flat(key))}, already hoisted`, iosKey)
    continue
  }

  const values = { en: english }
  const sources = {}
  let missing = null
  for (const tag of translated) {
    const fromApp = fromIos(ios[tag][iosKey], names)
    // Several web keys can share one English word; one left in English must not hide another that
    // is translated.
    const usable = webKeys
      .map((webKey) => web[tag][webKey])
      .filter((text) => text !== undefined && !unsafe(text, names))
    const fromWeb = usable.find((text) => text !== english) ?? usable[0]
    // iOS first; but an iOS value still in English loses to a real translation from web.
    if (fromApp !== undefined && (fromApp !== english || fromWeb === undefined || fromWeb === english)) {
      values[tag] = fromApp
      sources[tag] = 'ios'
    } else if (fromWeb !== undefined) {
      values[tag] = fromWeb
      sources[tag] = 'web'
    } else {
      missing = tag
      break
    }
  }
  if (missing) {
    skip(`no usable ${missing} value on either client`, iosKey)
    continue
  }

  hoisted.set(key, { ios: iosKey, web: webKeys, names, values, sources })
  flatTaken.set(flat(key), key)
}

// ── Web first (ADEV-1289) ───────────────────────────────────────────────────────────────────────
//
// The keys web says and iOS does not yet: the ones already here, and the ones `--web-first` names.
// Only the named web key is mapped, never another with the same English, because the words are
// that key's translations.

const under = (key, list) => list.some((prefix) => key === prefix || key.startsWith(`${prefix}.`))
const current = JSON.parse(readFileSync(join(out, 'sources.json'), 'utf8')).keys
const fromWebFirst = new Map() // shared key → web key
for (const [key, entry] of Object.entries(current)) {
  if (entry.ios === undefined) fromWebFirst.set(key, entry.web[0])
}
const named = new Set() // the shared keys `--web-first` names: this run's whole scope
for (const webKey of webFirst ? Object.keys(web.en).filter((key) => under(key, webFirst)) : []) {
  const key = snakeKey(webKey)
  if (current[key]?.ios !== undefined) {
    skip('already shared with iOS', webKey)
    continue
  }
  fromWebFirst.set(key, webKey)
  named.add(key)
}
if (webFirst && named.size === 0) {
  console.error(`no web key to take under ${webFirst.join(', ')}`)
  process.exit(1)
}

for (const [key, webKey] of fromWebFirst) {
  if (hoisted.has(key)) continue // iOS says it now, so it is an ordinary shared key
  const english = web.en[webKey]
  if (english === undefined) {
    skip('a web-first key web no longer has', webKey)
    continue
  }
  const names = [...new Set(namesIn(english))]
  const why = unsafe(english, names)
  const taken = coreFlat.get(flat(key)) ?? flatTaken.get(flat(key))
  const missing = translated.find((tag) => web[tag][webKey] === undefined || unsafe(web[tag][webKey], names))
  if (why || taken || missing) {
    skip(why ? `${why} in the English` : taken ? `flattens onto ${taken}` : `no usable ${missing} value on web`, webKey)
    continue
  }
  const values = Object.fromEntries(LOCALES.map(({ tag }) => [tag, web[tag][webKey]]))
  const sources = Object.fromEntries(translated.map((tag) => [tag, 'web']))
  hoisted.set(key, { web: [webKey], names, values, sources })
  flatTaken.set(flat(key), key)
}

// ── Report ──────────────────────────────────────────────────────────────────────────────────────

const keys = [...hoisted.keys()].sort()
const fromWebCount = keys.reduce(
  (sum, key) => sum + Object.values(hoisted.get(key).sources).filter((s) => s === 'web').length,
  0,
)
const englishOnly = keys.filter((key) => {
  const { values } = hoisted.get(key)
  return translated.every((tag) => values[tag] === values.en)
})
const renamed = keys.filter((key) => (hoisted.get(key).ios ?? key) !== key)
const webOnly = keys.filter((key) => hoisted.get(key).ios === undefined)

console.log(`iOS keys: ${Object.keys(ios.en).length}, web keys: ${Object.keys(web.en).length}`)
console.log(`hoisted: ${keys.length}`)
console.log(`  renamed to snake_case from iOS's spelling: ${renamed.length}`)
console.log(`  values from web where iOS had none or English: ${fromWebCount} of ${keys.length * translated.length}`)
console.log(`  the same in every language (deliberately English): ${englishOnly.length}`)
for (const key of englishOnly) console.log(`    ${key} = ${JSON.stringify(hoisted.get(key).values.en)}`)
console.log(`  web first, not on iOS yet: ${webOnly.length}`)
console.log('\nleft out:')
for (const [reason, list] of [...skipped].sort((a, b) => b[1].length - a[1].length)) {
  console.log(`  ${reason}: ${list.length}`)
  for (const key of list.slice(0, 8)) console.log(`    ${key} = ${JSON.stringify(ios.en[key] ?? web.en[key])}`)
  if (list.length > 8) console.log(`    … ${list.length - 8} more`)
}

if (check) process.exit(0)

// ── Writing it ──────────────────────────────────────────────────────────────────────────────────

mkdirSync(out, { recursive: true })
const json = (value) => `${JSON.stringify(value, null, 2)}\n`

// `--only <prefix>[,<prefix>]`: refresh the keys under those prefixes and leave every other key as
// it is in the files. One screen's words can then move without carrying every other string the
// clients have changed since the last whole run.
const partial = only !== null || webFirst !== null
const inScope = (key) =>
  webFirst ? named.has(key) : !only || only.some((prefix) => key === prefix || key.startsWith(prefix))
const written = keys.filter(inScope)

/** The refreshed entries, over the file's own for every key out of scope, in key order. */
function merged(file, field, entry) {
  const entries = Object.fromEntries(written.map((key) => [key, entry(key)]))
  if (partial) {
    const before = JSON.parse(readFileSync(join(out, file), 'utf8'))
    for (const [key, value] of Object.entries(field ? before[field] : before)) {
      if (!inScope(key)) entries[key] = value
    }
  }
  return Object.fromEntries(Object.keys(entries).sort().map((key) => [key, entries[key]]))
}

writeFileSync(
  join(out, 'catalog.json'),
  json({
    note: 'GENERATED by scripts/hoist-shared-strings.mjs (AITD-662). The strings the clients share and the core does not emit. See strings/README.md.',
    keys: merged('catalog.json', 'keys', (key) => {
      const { names } = hoisted.get(key)
      return names.length ? { args: names } : {}
    }),
  }),
)
writeFileSync(
  join(out, 'sources.json'),
  json({
    note: 'GENERATED by scripts/hoist-shared-strings.mjs. Each shared key\'s iOS key and the web keys with the same English: what a client re-points when it switches over. A key with no iOS key is one web said first (ADEV-1289).',
    keys: merged('sources.json', 'keys', (key) => ({ ios: hoisted.get(key).ios, web: hoisted.get(key).web })),
  }),
)
const kept = partial ? JSON.parse(readFileSync(join(out, 'provenance.json'), 'utf8')) : {}
const provenance = (kind, fresh) => [...(kept[kind] ?? []).filter((key) => !inScope(key)), ...fresh].sort()
writeFileSync(
  join(out, 'provenance.json'),
  json({
    note: 'GENERATED by scripts/hoist-shared-strings.mjs. Every shared key rests on a shipped catalog (iOS or web). See strings/README.md.',
    harvested: provenance('harvested', written.filter((key) => !englishOnly.includes(key))),
    authored: provenance('authored', []),
    englishOnly: provenance('englishOnly', written.filter((key) => englishOnly.includes(key))),
  }),
)
// A refresh does not reopen a translation this catalog has settled: while the English is the same,
// a key keeps the words it has, unless those are still English.
const settled = partial
  ? Object.fromEntries(LOCALES.map(({ tag }) => [tag, JSON.parse(readFileSync(join(out, `${tag}.json`), 'utf8'))]))
  : {}
const word = (tag, key) => {
  const { values } = hoisted.get(key)
  const now = settled[tag]?.[key]
  return now !== undefined && settled.en[key] === values.en && now !== values.en ? now : values[tag]
}
for (const locale of LOCALES) {
  writeFileSync(
    join(out, `${locale.tag}.json`),
    json(merged(`${locale.tag}.json`, null, (key) => word(locale.tag, key))),
  )
}
console.log(`\nwrote ${written.length} keys in ${LOCALES.length} locales to strings/shared/`)
