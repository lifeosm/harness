import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { join, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  admitted, admittedIn, canonical, checkManifest, checkPng, checkRecord, checkSvg, parseRecord, parseTrailers,
  provenance, recordFor, releaseTag, refusal, trailers, variableName,
} from './hub-kit.mjs'

const here = dirname(fileURLToPath(import.meta.url))
const fixtures = join(here, 'fixtures', 'hub-kit')
const read = (f) => readFileSync(join(fixtures, f), 'utf8')

const manifest = JSON.parse(read('manifest.json'))

test('the fixture manifest is valid', () => {
  assert.deepEqual(checkManifest(manifest), [])
})

test('a manifest refuses unknown fields and hubs', () => {
  const bad = { ...manifest, colour: 'red', hubs: { ...manifest.hubs, npm: {} } }
  const errors = checkManifest(bad)
  assert.ok(errors.some((e) => e.includes('colour is not a field')))
  assert.ok(errors.some((e) => e.includes('unknown hub npm')))
})

test('a manifest refuses a field of another hub', () => {
  const bad = { ...manifest, hubs: { tap: { check: 'x version' } } }
  assert.ok(checkManifest(bad).some((e) => e.includes('hubs.tap.check is not a field of the tap hub')))
})

test('recordFor and canonical give the bytes of the fixtures, for every hub', () => {
  for (const hub of ['skills', 'tap', 'install', 'vanity']) {
    const name = 'reminders'
    const record = recordFor({ manifest, hub, name, repository: 'tact-app/reminders', publisher: `octomation/${hub === 'tap' ? 'brew' : hub}-action@v1.2.3`, icon: true, og: hub !== 'install' })
    assert.deepEqual(checkRecord(record, { hub }), [], hub)
    assert.equal(canonical(record), read(`record-${hub}.json`), hub)
    assert.deepEqual(parseRecord(read(`record-${hub}.json`), { hub }).errors, [], hub)
  }
})

test('canonical escapes everything beyond ASCII as Python does', () => {
  const text = canonical(JSON.parse(read('record-skills.json')))
  assert.match(text, /"emoji": "\\ud83d\\udcc5"/)
  assert.match(text, /\\u2019/)
  assert.ok(/^[\x00-\x7f]*$/.test(text))
})

test('parseRecord refuses a record that is not canonical', () => {
  const pretty = JSON.stringify(JSON.parse(read('record-tap.json'))) + '\n'
  assert.ok(parseRecord(pretty, { hub: 'tap' }).errors.some((e) => e.includes('not in canonical form')))
})

test('a maintainer record without a repository is valid', () => {
  const record = { ...JSON.parse(read('record-install.json')), repository: null, publisher: 'maintainer', status: 'fork', hub: { upstream: 'cli/cli' } }
  assert.deepEqual(checkRecord(record, { hub: 'install' }), [])
})

test('invalid records are refused with a reason each', () => {
  for (const file of readdirSync(fixtures).filter((f) => f.startsWith('invalid-'))) {
    const { hub, record, expect } = JSON.parse(read(file))
    const errors = checkRecord(record, { hub })
    assert.ok(errors.some((e) => e.includes(expect)), `${file}: ${errors.join(' | ')}`)
  }
})

test('checkSvg keeps a plain icon and refuses active content', () => {
  assert.deepEqual(checkSvg(read('icon.svg')), [])
  assert.ok(checkSvg('<svg><script>alert(1)</script></svg>').length)
  assert.ok(checkSvg('<svg onload="x()"></svg>').length)
  assert.ok(checkSvg('<svg><use href="https://evil.example/x.svg#a"/></svg>').length)
  assert.ok(checkSvg('<svg><a xlink:href="javascript:alert(1)"/></svg>').length)
  assert.ok(checkSvg('<!DOCTYPE svg [<!ENTITY x "y">]><svg/>').length)
  assert.ok(checkSvg('<html><svg/></html>').length)
  assert.deepEqual(checkSvg('<svg><use href="#a"/><path fill="url(#g)"/></svg>'), [])
})

test('checkPng reads the size from IHDR', () => {
  const png = (w, h) => {
    const b = Buffer.alloc(33)
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(b, 0)
    b.writeUInt32BE(13, 8)
    b.write('IHDR', 12, 'ascii')
    b.writeUInt32BE(w, 16)
    b.writeUInt32BE(h, 20)
    return b
  }
  assert.deepEqual(checkPng(png(1200, 630)), [])
  assert.ok(checkPng(png(300, 200))[0].includes('smaller'))
  assert.deepEqual(checkPng(Buffer.from('GIF89a')), ['og: not a PNG'])
})

test('variable names and release tags', () => {
  assert.equal(variableName('reminders'), 'PUB_REMINDERS')
  assert.equal(variableName('tact/reminders'), 'PUB_TACT_REMINDERS')
  assert.equal(variableName('go-tool'), 'PUB_GO_TOOL')
  assert.equal(releaseTag('reminders', 'v0.1.1'), 'reminders--v0.1.1')
  assert.equal(releaseTag('tact/reminders', '0.1.1'), 'tact-reminders--v0.1.1')
})

test('admittedIn reads the REST list and the vars context alike, by value', () => {
  const list = [{ name: 'PUB_REMINDERS', value: 'reminders=tact-app/reminders' }, { name: 'OTHER', value: 'reminders=tact-app/reminders' }]
  assert.deepEqual(admittedIn(list, 'reminders', 'Tact-App/Reminders'), { admitted: true, variable: 'PUB_REMINDERS' })
  assert.equal(admittedIn({ PUB_X: 'reminders=tact-app/reminders' }, 'reminders', 'tact-app/reminders').admitted, true)
  assert.equal(admittedIn({ OTHER: 'reminders=tact-app/reminders' }, 'reminders', 'tact-app/reminders').admitted, false)
  assert.equal(admittedIn(list, 'reminders', 'someone/else').admitted, false)
})

test('admitted pages through the variables and never refuses on an API failure', async () => {
  const pages = {
    1: { total_count: 31, variables: Array.from({ length: 30 }, (_, i) => ({ name: `PUB_T${i}`, value: `t${i}=o/r` })) },
    2: { total_count: 31, variables: [{ name: 'PUB_REMINDERS', value: 'reminders=tact-app/reminders' }] },
  }
  const rest = async (method, path) => pages[Number(new URL(`https://x${path}`).searchParams.get('page'))]
  assert.equal((await admitted({ rest, hub: 'octolab/homebrew-tap', name: 'reminders', repository: 'tact-app/reminders' })).status, 'admitted')
  const refused = await admitted({ rest, hub: 'octolab/homebrew-tap', name: 'harness', repository: 'lifeosm/harness' })
  assert.equal(refused.status, 'refused')
  assert.match(refused.reason, /PUB_HARNESS/)
  const failing = async () => { throw new Error('GET: 429 rate limited') }
  assert.equal((await admitted({ rest: failing, hub: 'octolab/install', name: 'x', repository: 'o/r' })).status, 'unverified')
  assert.equal((await admitted({ rest: async () => null, hub: 'octolab/install', name: 'x', repository: 'o/r' })).status, 'unverified')
})

test('refusal names the variable, both commands and the retry', () => {
  const text = refusal({ hub: 'octolab/homebrew-tap', name: 'harness', repository: 'lifeosm/harness' })
  assert.match(text, /PUB_HARNESS = "harness=lifeosm\/harness"/)
  assert.match(text, /gh api -X POST orgs\/octolab\/actions\/variables/)
  assert.match(text, /gh api -X PUT orgs\/octolab\/actions\/variables\/PUB_HARNESS\/repositories/)
  assert.match(text, /404/)
})

test('trailers round-trip and provenance tells a bypass from a publication', () => {
  const message = ['chore(reminders): publish v0.1.1', '', ...trailers({ repository: 'tact-app/reminders', sha: 'abcdef1', publisher: 'octomation/brew-action@v0.1.0' })].join('\n')
  assert.deepEqual(parseTrailers(message), { repository: 'tact-app/reminders', sha: 'abcdef1', publisher: 'octomation/brew-action@v0.1.0' })
  const vars = { PUB_REMINDERS: 'reminders=tact-app/reminders' }
  assert.equal(provenance({ author: 'octolab-releaser[bot]', message, name: 'reminders', variables: vars }).verdict, 'publication')
  assert.equal(provenance({ author: 'octolab-releaser[bot]', message: 'Brew formula update for harness version v0.2.3', name: 'harness', variables: vars }).verdict, 'bypass')
  assert.equal(provenance({ author: 'octolab-releaser[bot]', message, name: 'reminders', variables: {} }).verdict, 'refused')
  assert.equal(provenance({ author: 'Kamil Samigullin', message: 'docs: fix', name: 'reminders', variables: {} }).verdict, 'maintainer')
})

test('review fixes of kit v2', () => {
  const base = JSON.parse(read('record-install.json'))
  assert.ok(checkRecord({ ...base, changelog: 42 }, { hub: 'install' }).some((e) => e.includes('changelog')))
  assert.ok(checkManifest({ ...manifest, hubs: { constructor: {} } }).some((e) => e.includes('unknown hub constructor')))
  assert.ok(checkManifest({ ...manifest, hubs: { tap: { toString: 'x' } } }).some((e) => e.includes('toString is not a field')))
  assert.ok(checkRecord({ ...base, repository: null }, { hub: 'install' }).some((e) => e.includes('only a maintainer record')))
  assert.ok(checkRecord({ ...base, name: 'x' }, { hub: 'install', path: 'catalog/y/index.json' })[0]?.startsWith('catalog/y/index.json: ') ?? true)
  assert.ok(parseRecord('{', { path: 'catalog/z/index.json' }).errors[0].startsWith('catalog/z/index.json: not JSON'))
  assert.ok(parseRecord('{').errors[0].startsWith('not JSON'))
  const big = Buffer.alloc(33)
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(big, 0)
  big.write('IHDR', 12, 'ascii')
  big.writeUInt32BE(0x80000000, 16)
  big.writeUInt32BE(630, 20)
  assert.match(checkPng(big)[0], /out of range/)
})

test('legacy Source trailers parse, and a Publisher without Source is refused under a gate', () => {
  assert.deepEqual(parseTrailers('Source: octopot/indexit@0123abc (v0.4.2)\nPublisher: octomation/vanity-action'), { repository: 'octopot/indexit', sha: '0123abc', publisher: 'octomation/vanity-action' })
  assert.deepEqual(parseTrailers('Source: tact-app/reminders v0.1.0 (b1034fd9a389f9a48db64c31f5d280efd118d1a4)\nPublisher: octomation/install-action@v0.1.0'), { repository: 'tact-app/reminders', sha: 'b1034fd9a389f9a48db64c31f5d280efd118d1a4', publisher: 'octomation/install-action@v0.1.0' })
  const vars = { PUB_INDEXIT: 'indexit=octopot/indexit' }
  assert.equal(provenance({ author: 'octolab-releaser[bot]', message: 'Source: octopot/indexit@0123abc (v0.4.2)\nPublisher: octomation/vanity-action', name: 'indexit', variables: vars }).verdict, 'publication')
  assert.equal(provenance({ author: 'octolab-releaser[bot]', message: 'Publisher: octomation/vanity-action@v0.2.0', name: 'indexit', variables: vars }).verdict, 'refused')
  assert.equal(provenance({ author: 'octolab-releaser[bot]', message: 'Publisher: octomation/vanity-action@v0.2.0', name: 'indexit' }).verdict, 'publication')
})

test('kit v3: active SVG content is refused in every form of the shared cases', () => {
  const cases = JSON.parse(read('svg-cases.json'))
  for (const svg of cases.refused) assert.ok(checkSvg(svg).length, svg)
  for (const svg of cases.kept) assert.deepEqual(checkSvg(svg), [], svg)
  assert.deepEqual(checkSvg(read('icon.svg')), [])
})

test('kit v3: a manifest with non-string asset paths is refused, not thrown on', () => {
  const errors = checkManifest({ ...manifest, icon: 42, og: 42 })
  assert.ok(errors.some((e) => e.includes('icon')) && errors.some((e) => e.includes('og')))
})

test('kit v3: 401/403 is forbidden, other failures stay unverified', async () => {
  const fail = (status) => async () => { const e = new Error(`GET: ${status}`); e.status = status; throw e }
  assert.equal((await admitted({ rest: fail(403), hub: 'octolab/install', name: 'x', repository: 'o/r' })).status, 'forbidden')
  assert.match((await admitted({ rest: fail(401), hub: 'octolab/install', name: 'x', repository: 'o/r' })).reason, /Variables: read/)
  assert.equal((await admitted({ rest: fail(503), hub: 'octolab/install', name: 'x', repository: 'o/r' })).status, 'unverified')
  assert.equal((await admitted({ rest: async () => { throw new Error('GET /x: 403 Resource not accessible by integration') }, hub: 'octolab/install', name: 'x', repository: 'o/r' })).status, 'forbidden')
})

test('kit v3: the refusal says any free PUB_* name works', () => {
  assert.match(refusal({ hub: 'octolab/homebrew-tap', name: 'harness', repository: 'lifeosm/harness' }), /any free PUB_\* name/)
})

test('kit v3: with HUB_MAINTAINERS only the listed emails are the maintainer', () => {
  const maintainers = ['owner@example.org']
  assert.equal(provenance({ author: 'Owner', email: 'Owner@Example.org', message: 'docs: x', name: 'a', maintainers }).verdict, 'maintainer')
  assert.equal(provenance({ author: 'Someone', email: 'someone@example.org', message: 'chore: x', name: 'a', maintainers }).verdict, 'bypass')
  const pub = 'Source: o/a@0123abc\nPublisher: octomation/brew-action@v0.1.0'
  assert.equal(provenance({ author: 'Someone', email: 's@example.org', message: pub, name: 'a', maintainers, variables: { PUB_A: 'a=o/a' } }).verdict, 'publication')
  assert.equal(provenance({ author: 'Someone', email: 's@example.org', message: 'chore: x', name: 'a' }).verdict, 'maintainer')
})

test('kit v3.1: a 403 of a secondary rate limit stays unverified', async () => {
  const limited = async () => { const e = new Error('GET /x: 403 You have exceeded a secondary rate limit'); e.status = 403; throw e }
  assert.equal((await admitted({ rest: limited, hub: 'octolab/install', name: 'x', repository: 'o/r' })).status, 'unverified')
  const body = async () => { const e = new Error('GET /x: 403'); e.status = 403; e.body = '{"message":"API rate limit exceeded"}'; throw e }
  assert.equal((await admitted({ rest: body, hub: 'octolab/install', name: 'x', repository: 'o/r' })).status, 'unverified')
})
