import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { DESCRIPTION_MAX, SLOGAN_MAX, announcement, cargoVersion, check, lockVersion, settings } from './release.mjs'

const NOTE = '---\ntitle: v0.1.0 — Every session gets a verdict.\ndescription: "Mark every session."\n---\n\n# v0.1.0 — Every session gets a verdict.\n\nBody.\n'
const note = ({ title = 'v0.1.0 — Every session gets a verdict.', description = '"Mark every session."', h1 = title } = {}) =>
  `---\ntitle: ${title}\n${description === null ? '' : `description: ${description}\n`}---\n\n${h1 === null ? '' : `# ${h1}\n\n`}Body.\n`

const files = (over = {}) => {
  const base = {
    '.github/settings.json': JSON.stringify({ 'x-release': { notes: 'docs/changelog/{tag}.md' } }),
    'Cargo.toml': '[package]\nname = "harness"\nversion = "0.1.0"\n\n[dependencies]\nx = { version = "9" }\n',
    'Cargo.lock': '[[package]]\nname = "harness"\nversion = "0.1.0"\n',
    'docs/changelog/v0.1.0.md': NOTE,
  }
  const all = { ...base, ...over }
  return (p) => (p in all && all[p] !== null ? all[p] : null)
}

test('a consistent release passes', () => {
  assert.deepEqual(check('v0.1.0', files()), [])
})

test('the tag, the versions and the note are each checked', () => {
  assert.match(check('0.1.0', files()).join('\n'), /does not match/)
  assert.match(check('v0.1.0-rc1', files()).join('\n'), /does not match/)
  assert.match(check('v0.1.0', files({ 'Cargo.toml': '[package]\nversion = "0.0.9"\n' })).join('\n'), /Cargo.toml: version is 0.0.9/)
  assert.match(check('v0.1.0', files({ 'Cargo.lock': '' })).join('\n'), /Cargo.lock/)
  assert.match(check('v0.1.0', files({ 'docs/changelog/v0.1.0.md': null })).join('\n'), /note is missing/)
  assert.match(check('v0.1.0', files({ 'docs/changelog/v0.1.0.md': 'no frontmatter' })).join('\n'), /no frontmatter/)
})

test('the note keeps the rules of the announcement', () => {
  assert.deepEqual(announcement(note(), 'v0.1.0'), [])
  assert.deepEqual(announcement(note({ description: 'Mark every session.' }), 'v0.1.0'), [])
  assert.deepEqual(announcement(note().replace(/\n/g, '\r\n'), 'v0.1.0'), [])
  const one = (over, re) => assert.match(announcement(note(over), 'v0.1.0').join('\n'), re)
  one({ h1: 'v0.1.0' }, /# heading "v0.1.0" does not start with/)
  one({ h1: null }, /no # heading/)
  one({ title: 'v0.1.1 — Wrong tag.', h1: 'v0.1.0 — Every session gets a verdict.' }, /the title "v0.1.1 — Wrong tag." is not the # heading/)
  one({ title: `v0.1.0 — ${'x'.repeat(SLOGAN_MAX + 1)}.` }, new RegExp(`${SLOGAN_MAX + 1} characters, at most ${SLOGAN_MAX}`))
  assert.deepEqual(announcement(note({ title: `v0.1.0 — ${'ж'.repeat(SLOGAN_MAX)}.` }), 'v0.1.0'), [], 'the closing period is not counted')
  assert.deepEqual(announcement(note({ title: `v0.1.0 — ${'🪢'.repeat(SLOGAN_MAX)}` }), 'v0.1.0'), [], 'code points, not UTF-16 units')
  one({ title: `v0.1.0 — ${'x'.repeat(SLOGAN_MAX - 2)}...` }, new RegExp(`${SLOGAN_MAX + 1} characters`))
  one({ description: null }, /no description/)
  one({ description: '""' }, /no description/)
  one({ description: '|' }, /plain one-line/)
  one({ description: '"broken' }, /not a valid double-quoted/)
  one({ description: JSON.stringify('x'.repeat(DESCRIPTION_MAX + 1)) }, new RegExp(`${DESCRIPTION_MAX + 1} characters`))
  assert.deepEqual(announcement(note({ description: JSON.stringify(`${'x'.repeat(DESCRIPTION_MAX - 2)}   y`) }), 'v0.1.0'), [], 'runs of spaces collapse')
  for (const d of ['[claude] tag', '{x}', '*x', '&x', '!x', 'Null', 'NULL', '~', "'tis broken", '"a\\u0007b"']) one({ description: d }, /plain one-line|control character/)
  one({ title: 'null' }, /title must be a plain one-line value/)
  assert.match(announcement(note().replace('description: "Mark every session."\n', 'description: "Mark every session."\ndescription: |\n'), 'v0.1.0').join('\n'), /block|plain one-line/, 'the last key wins')
  assert.deepEqual(announcement(note({ h1: null }).replace('Body.', '```\n# not a heading\n```\n\n# v0.1.0 — Every session gets a verdict. #\n\nBody.'), 'v0.1.0'), [], 'fences are skipped, closing #s stripped')
  one({ h1: null }, /no # heading/)
  assert.match(announcement(note({ h1: null }).replace('Body.', '```\n# v0.1.0 — Every session gets a verdict.\n```'), 'v0.1.0').join('\n'), /no # heading/, 'a heading in a fence is not one')
  assert.deepEqual(announcement('\uFEFF' + note(), 'v0.1.0'), [], 'a BOM is dropped')
  assert.match(check('v0.1.0', files({ 'docs/changelog/v0.1.0.md': note({ h1: 'v0.1.0' }) })).join('\n'), /docs\/changelog\/v0.1.0.md: the # heading/)
})

test('every published note keeps the rules of the announcement', () => {
  const root = fileURLToPath(new URL('../..', import.meta.url))
  for (const file of readdirSync(join(root, 'docs/changelog'))) {
    if (!/^v\d+\.\d+\.\d+\.md$/.test(file)) continue
    const tag = file.slice(0, -3)
    assert.deepEqual(announcement(readFileSync(join(root, `docs/changelog/${tag}.md`), 'utf8'), tag), [], tag)
  }
})

test('versions come from the package, not from a dependency', () => {
  assert.equal(cargoVersion('[package]\nname = "harness"\nversion = "1.2.3"\n[dependencies]\nversion = "9"\n'), '1.2.3')
  assert.equal(lockVersion('[[package]]\nname = "anyhow"\nversion = "1.0.0"\n\n[[package]]\nname = "harness"\nversion = "0.1.0"\n'), '0.1.0')
})

test('the settings of this repository name the notes', () => {
  const s = settings(readFileSync(new URL('../settings.json', import.meta.url), 'utf8'))
  assert.equal(s.notes, 'docs/changelog/{tag}.md')
})

test('the version of this repository is read from its files', () => {
  const root = new URL('../../', import.meta.url)
  const toml = cargoVersion(readFileSync(new URL('Cargo.toml', root), 'utf8'))
  assert.match(toml, /^\d+\.\d+\.\d+$/)
  assert.equal(lockVersion(readFileSync(new URL('Cargo.lock', root), 'utf8')), toml)
})
