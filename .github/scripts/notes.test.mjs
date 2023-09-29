// The changelog pages of the site: docs/notes.mjs reads the release notes.
import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../../', import.meta.url))
// notes.mjs reads docs/changelog from the directory the site builds in.
process.chdir(join(root, 'docs'))
const { inline, latest, notes, parse, version } = await import('../../docs/notes.mjs')

test('a wrapped paragraph and list item continue, a fence keeps its lines', () => {
  const md = 'One\nline.\n\n- first\n  wrapped\n- second\n\n```sh\na  b\n- not an item\n```\n\n## Head\n* not a list'
  assert.deepEqual(parse(md), [
    { p: true, text: 'One line.' },
    { ul: true, items: ['first wrapped', 'second'] },
    { code: true, text: 'a  b\n- not an item' },
    { h: true, level: 2, text: 'Head' },
    { p: true, text: '* not a list' },
  ])
  assert.deepEqual(parse('a\r\nb\r\n'), [{ p: true, text: 'a b' }])
})

test('inline code, bold and links, everything else as text', () => {
  assert.deepEqual(inline('run `a <b>` **now: `x`** [site](https://x.y/) <i>'), [
    'run ', { code: 'a <b>' }, ' ', { strong: ['now: ', { code: 'x' }] }, ' ',
    { link: 'https://x.y/', children: ['site'] }, ' <i>',
  ])
})

test('notes come newest first by version, with the slogan and without the repeated h1', () => {
  const dir = mkdtempSync(join(tmpdir(), 'notes-'))
  for (const v of ['v0.9.0', 'v0.10.0', 'v0.9.10']) {
    writeFileSync(join(dir, `${v}.md`), `---\r\ntitle: ${v} — Slogan ${v}.\r\ndescription: "Says \\"what\\"."\r\n---\r\n\r\n# ${v} — Slogan.\r\n\r\nBody.\r\n`)
  }
  writeFileSync(join(dir, 'README.md'), 'not a note')
  const all = notes(dir)
  assert.deepEqual(all.map((n) => n.tag), ['v0.10.0', 'v0.9.10', 'v0.9.0'])
  assert.equal(all[0].slogan, 'Slogan v0.10.0.')
  assert.equal(all[0].description, 'Says "what".')
  assert.deepEqual(all[0].blocks, [{ p: true, text: 'Body.' }])
  assert.equal(latest(dir).tag, 'v0.10.0')
})

test('the site describes the version Cargo.toml releases', () => {
  const cargo = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version = "(.+)"/m)[1]
  assert.equal(version, `v${cargo}`, 'the newest docs/changelog note and Cargo.toml disagree: the release commit changes both')
})
