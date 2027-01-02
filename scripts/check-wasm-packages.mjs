#!/usr/bin/env node
// Check what the two packages scripts/build-wasm.sh writes actually answer (AWTD2-162).
//
//   node scripts/check-wasm-packages.mjs <out-dir>
//
// node/ must answer `renderMarkdown`: astrid-web's server renders through it, and its
// tests/lib/core-rules-markdown-parity.test.ts holds web's renderer to the core's.
// web/ must refuse it: the browser build carries no markdown renderer (task 4d05306d).
// The same for `orchestrationMay` (AWTD-1685): the server asks the orchestration policy, and the
// browser build leaves it out.
// Both must answer an ordinary rule, so a package that refuses everything does not pass as
// markdown-free.
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

const out = path.resolve(process.argv[2] ?? '')
const markdown = JSON.stringify({ kind: 'renderMarkdown', text: '**hi**' })
const orchestration = JSON.stringify({ kind: 'orchestrationMay', agent: 'claude', action: 'merge' })
const ordinary = JSON.stringify({ kind: 'smartParse', text: 'buy milk', today: '2026-03-01' })

const nodePkg = createRequire(path.join(out, 'node', 'x.js'))('./astrid_rules_wasm.js')
const webPkg = await import(pathToFileURL(path.join(out, 'web', 'astrid_rules_wasm.js')).href)
webPkg.initSync({ module: readFileSync(path.join(out, 'web', 'astrid_rules_wasm_bg.wasm')) })

const failures = []
const ask = (name, pkg, request) => JSON.parse(pkg.runJson(request))
const expect = (cond, message) => { if (!cond) failures.push(message) }

const nodeMd = ask('node', nodePkg, markdown)
expect(nodeMd.ok === true, `node/ must answer renderMarkdown (astrid-web's server calls it): ${JSON.stringify(nodeMd)}`)
const webMd = ask('web', webPkg, markdown)
expect(webMd.ok === false && /unknown variant `renderMarkdown`/.test(webMd.error?.message ?? ''),
  `web/ must not carry the markdown renderer: ${JSON.stringify(webMd)}`)
const nodeOrch = ask('node', nodePkg, orchestration)
expect(nodeOrch.ok === true, `node/ must answer orchestrationMay (astrid-web's server asks it): ${JSON.stringify(nodeOrch)}`)
const webOrch = ask('web', webPkg, orchestration)
expect(webOrch.ok === false && /unknown variant `orchestrationMay`/.test(webOrch.error?.message ?? ''),
  `web/ must not carry the orchestration policy: ${JSON.stringify(webOrch)}`)
// The same for `tradeoffEvaluate` (ADEV-273): the server evaluates an estimate, the browser build
// refuses the kind by name. The `policy` sort arm is a comparison and is in both builds, so it is
// asked of both through an ordinary `rows` request.
const tradeoff = JSON.stringify({ kind: 'tradeoffEvaluate', project: { tradeoff: {} }, estimate: null })
const nodeTradeoff = ask('node', nodePkg, tradeoff)
expect(nodeTradeoff.ok === true, `node/ must answer tradeoffEvaluate (astrid-web's server asks it): ${JSON.stringify(nodeTradeoff)}`)
const webTradeoff = ask('web', webPkg, tradeoff)
expect(webTradeoff.ok === false && /unknown variant `tradeoffEvaluate`/.test(webTradeoff.error?.message ?? ''),
  `web/ must not carry the trade-off policy: ${JSON.stringify(webTradeoff)}`)
const policySort = JSON.stringify({
  kind: 'rows', now: '2026-11-25T12:00:00.000Z', idsOnly: true,
  list: { id: 'l', sortBy: 'policy', filterCompletion: 'all' },
  tasks: [
    { id: 'b', title: 'b' },
    { id: 'a', title: 'a', estimate: { label: 'do-now', sortKey: [0] } },
  ],
})
for (const [name, pkg] of [['node', nodePkg], ['web', webPkg]]) {
  const reply = ask(name, pkg, policySort)
  expect(reply.ok === true && JSON.stringify(reply.ids ?? reply.value?.ids) === '["a","b"]',
    `${name}/ must sort by policy (the arm is in every build): ${JSON.stringify(reply)}`)
}
for (const [name, pkg] of [['node', nodePkg], ['web', webPkg]]) {
  const reply = ask(name, pkg, ordinary)
  expect(reply.ok === true, `${name}/ must answer an ordinary rule: ${JSON.stringify(reply)}`)
}

// AWTD2-162 step 2 (docs/BROWSER_DOOR.md §4): the browser answers only the rules web's client-side
// code calls, and says which through kinds(). The node package keeps every rule, since astrid-web's
// server answers all of them.
const browserKinds = [
  'agentIdentity', 'agentNotConnected', 'agentRowStatus', 'agentRows', 'agentSection',
  'commentAccess', 'commentAttachMenu', 'emptyState', 'surfaceHeader', 'connectionCatalog', 'board', 'boardColumnSymbol', 'boardMove', 'boardPresets', 'boardRow', 'boardRows', 'identifierFormat',
  'identifierLinks', 'identifierParse', 'listAccess', 'listSettings', 'manualOrder', 'palette',
  'projectGoalDirection', 'projectSourceConnectFields', 'projectSourceOffering', 'projectView',
  'projectViewDrop', 'projectViewNewTask', 'reminderSnooze',
  'replyHandBack', 'rowSwipe', 'rows', 'searchParse', 'selection', 'selectionPlan', 'smartParse', 'theme',
  // ADEV-955: a card's attention and a row's board status pill, asked while they draw.
  'taskAttention', 'boardStatus',
  // ADEV-944: the shell rules web used to re-decide in TypeScript (`rules-browser-shell`).
  'copyOnly', 'detailLayout', 'leadingPicker', 'listChips', 'listDefaultPicks', 'nesting',
  'quickAddDefaults', 'shortcut', 'sidebar',
  // ADEV-943: what the add-task input shows and does on each surface.
  'composer',
  // ADEV-1043: which Done-since periods a picker offers, the week start and the period starts.
  'viewOptions',
  // ADEV-1053: the list Sort & Filters sheet. ADEV-1448: a project's.
  'listFilterOptions', 'projectViewFilterOptions',
  // ADEV-1706: the "Filtered" line under a header. ADEV-1751: whether a hidden one still is.
  'filteredLine', 'filteredLineHidden',
  // ADEV-1189: the repeat and list pickers' rows. `dueDateOptions` stays server-side: it needs the
  // zone table that the browser build leaves out.
  'repeatOptions', 'listToggles',
  // ADEV-1686: what the Members and AI agent sections hold, for a list and a project.
  'settingsParts',
  // ADEV-1240: which view a chosen list opens in.
  'listOpening',
  // ADEV-1673: when the page closes its live-updates connection, and what it asks on return.
  'liveConnection', 'liveResume',
  // ADEV-1292: who answers a chat message as Astrid.
  'astridReply',
  // ADEV-1376: personal agents, their names and who may give them work.
  'personalAgentName', 'personalAgentPicker', 'personalAgentWorkFrom', 'mayGiveWork', 'mayAddAgent',
  // ADEV-1579: the people in a project, drawn client-side in the Membership tab.
  'listRoster', 'projectPeople', 'projectPeopleChange', 'projectAccessChange', 'projectDeparture',
]
const serverOnly = ['completion', 'nextOccurrence', 'waitingWrite', 'decision', 'dueDateOptions']
const webKinds = [...webPkg.kinds()]
expect(JSON.stringify(webKinds) === JSON.stringify([...browserKinds].sort()),
  `web/ must list exactly the browser's rules: ${JSON.stringify(webKinds)}`)
const nodeKinds = [...nodePkg.kinds()]
for (const kind of [...browserKinds, ...serverOnly]) {
  expect(nodeKinds.includes(kind), `node/ must answer ${kind}: ${JSON.stringify(nodeKinds)}`)
}
const completion = JSON.stringify({
  kind: 'completion', task: { id: 't1', title: 'x' }, completed: true,
  now: '2026-03-01T12:00:00.000Z', timeZone: 'UTC',
})
const nodeCompletion = ask('node', nodePkg, completion)
expect(nodeCompletion.ok === true, `node/ must answer completion (astrid-web's server calls it): ${JSON.stringify(nodeCompletion)}`)
const webCompletion = ask('web', webPkg, completion)
expect(webCompletion.ok === false && /unknown variant `completion`/.test(webCompletion.error?.message ?? ''),
  `web/ must not carry the repeating rules (they keep jiff's bundled zone table): ${JSON.stringify(webCompletion)}`)

if (failures.length) {
  for (const f of failures) console.error(`check-wasm-packages: ${f}`)
  process.exit(1)
}
console.log('check-wasm-packages: node/ answers every rule, web/ only the browser set (kinds() agrees); both answer the door')
