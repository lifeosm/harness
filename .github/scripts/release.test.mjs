import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { cargoVersion, check, lockVersion, parseNote, settings } from './release.mjs'

const files = (over = {}) => {
  const base = {
    '.github/settings.json': JSON.stringify({ 'x-release': { notes: 'docs/changelog/{tag}.md' } }),
    'Cargo.toml': '[package]\nname = "harness"\nversion = "0.1.0"\n\n[dependencies]\nx = { version = "9" }\n',
    'Cargo.lock': '[[package]]\nname = "harness"\nversion = "0.1.0"\n',
    'docs/changelog/v0.1.0.md': '---\ntitle: v0.1.0 — Every session gets a verdict.\n---\n\n# v0.1.0\n\nBody.\n',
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
  assert.match(check('v0.1.0', files({ 'docs/changelog/v0.1.0.md': 'no frontmatter' })).join('\n'), /no title/)
})

test('versions come from the package, not from a dependency', () => {
  assert.equal(cargoVersion('[package]\nname = "harness"\nversion = "1.2.3"\n[dependencies]\nversion = "9"\n'), '1.2.3')
  assert.equal(lockVersion('[[package]]\nname = "anyhow"\nversion = "1.0.0"\n\n[[package]]\nname = "harness"\nversion = "0.1.0"\n'), '0.1.0')
})

test('the note drops its frontmatter and H1, and gives its title', () => {
  const { title, body } = parseNote('---\ntitle: "v0.1.0 — Slogan."\n---\n\n# v0.1.0 — Slogan.\n\nLead.\n')
  assert.equal(title, 'v0.1.0 — Slogan.')
  assert.equal(body, 'Lead.\n')
})

test('the settings of this repository name the tap and the notes', () => {
  const s = settings(readFileSync(new URL('../settings.json', import.meta.url), 'utf8'))
  assert.equal(s.tap, 'octolab/homebrew-tap')
  assert.equal(s.notes, 'docs/changelog/{tag}.md')
})

test('the version of this repository is read from its files', () => {
  const root = new URL('../../', import.meta.url)
  const toml = cargoVersion(readFileSync(new URL('Cargo.toml', root), 'utf8'))
  assert.match(toml, /^\d+\.\d+\.\d+$/)
  assert.equal(lockVersion(readFileSync(new URL('Cargo.lock', root), 'utf8')), toml)
})
