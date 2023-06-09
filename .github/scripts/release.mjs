// Release checks of harness, run by cd.yml and doctor.yml and by hand.
//
//   release.mjs check <tag>                       the tag, the version in Cargo.toml and Cargo.lock, the note
//   release.mjs signature <tag>                   GitHub verifies the tag's signature (CI)
//   release.mjs preflight                         the Releaser secrets exist; outputs the tap (CI)
//   release.mjs render <tag> [--out <file>]       the note without its frontmatter; prints its title

import { execFileSync } from 'node:child_process'
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

const SETTINGS = '.github/settings.json'

export function settings(text = readFileSync(SETTINGS, 'utf8')) {
  const r = JSON.parse(text)['x-release'] || {}
  return {
    tag_pattern: r.tag_pattern || '^v\\d+\\.\\d+\\.\\d+$',
    notes: r.notes || 'docs/changelog/{tag}.md',
    tap: r.tap || 'octolab/homebrew-tap',
  }
}

// The version of the harness package: [package] version in Cargo.toml and
// its entry in Cargo.lock.
export function cargoVersion(toml) {
  const pkg = /^\[package\][^[]*?^version\s*=\s*"([^"]+)"/ms.exec(toml)
  return pkg ? pkg[1] : null
}

export function lockVersion(lock, name = 'harness') {
  const re = new RegExp(`\\[\\[package\\]\\]\\s*name = "${name}"\\s*version = "([^"]+)"`)
  const m = re.exec(lock)
  return m ? m[1] : null
}

// The note: frontmatter with a title, then Markdown.
export function parseNote(text) {
  const m = /^---\n([\s\S]*?)\n---\n?([\s\S]*)$/.exec(text)
  if (!m) return { title: null, body: text }
  const t = /^title:\s*(.+)$/m.exec(m[1])
  const title = t ? t[1].trim().replace(/^(["'])(.*)\1$/, '$2') : null
  return { title, body: m[2].replace(/^\s*# .*\n+/, '') }
}

export function check(tag, read = (p) => (existsSync(p) ? readFileSync(p, 'utf8') : null)) {
  const s = settings(read(SETTINGS))
  const errors = []
  if (!new RegExp(s.tag_pattern).test(tag)) errors.push(`${tag}: does not match ${s.tag_pattern}`)
  const version = tag.replace(/^v/, '')
  const toml = cargoVersion(read('Cargo.toml') || '')
  if (toml !== version) errors.push(`Cargo.toml: version is ${toml}, the tag says ${version}`)
  const lock = lockVersion(read('Cargo.lock') || '')
  if (lock !== version) errors.push(`Cargo.lock: harness is ${lock}, the tag says ${version}; run cargo update -p harness --offline`)
  const notes = s.notes.replace('{tag}', tag)
  const note = read(notes)
  if (note === null) errors.push(`${notes}: the release note is missing`)
  else if (!parseNote(note).title) errors.push(`${notes}: the note has no title in its frontmatter`)
  return errors
}

function gh(...args) {
  return execFileSync('gh', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
}

function signature(tag) {
  const slug = process.env.GITHUB_REPOSITORY
  if (!slug) return ['GITHUB_REPOSITORY is not set']
  const fix = `git push --delete origin ${tag}, git tag -s, then push it with the branch`
  let ref
  try {
    ref = JSON.parse(gh('api', `repos/${slug}/git/ref/tags/${encodeURIComponent(tag)}`))
  } catch (e) {
    return [`${tag}: not found on ${slug}: ${e.message}`]
  }
  if (ref.object.type !== 'tag') return [`${tag}: lightweight tag; replace it with a signed one: ${fix}`]
  const { object, verification } = JSON.parse(gh('api', `repos/${slug}/git/tags/${ref.object.sha}`))
  if (object.type !== 'commit') return [`${tag}: points at a ${object.type}, not a commit: ${fix}`]
  if (!verification?.verified) return [`${tag}: GitHub does not verify its signature (${verification?.reason || 'unsigned'}): ${fix}`]
  return []
}

function preflight() {
  const missing = ['OCTOLAB_RELEASER_CLIENT_ID', 'OCTOLAB_RELEASER_KEY'].filter((n) => !process.env[n])
  if (missing.length) return [`${missing.join(' and ')}: not available to this repository; set them as secrets of the organization`]
  const [owner, name] = settings().tap.split('/')
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `tap-owner=${owner}\ntap-name=${name}\n`)
  return []
}

function render(tag, out) {
  const notes = settings().notes.replace('{tag}', tag)
  const { title, body } = parseNote(readFileSync(notes, 'utf8'))
  if (out) writeFileSync(out, body)
  else process.stderr.write(body)
  console.log(title)
  return []
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [cmd, tag, ...rest] = process.argv.slice(2)
  const out = rest[0] === '--out' ? rest[1] : undefined
  const run = { check: () => check(tag), signature: () => signature(tag), preflight, render: () => render(tag, out) }[cmd]
  if (!run || (cmd !== 'preflight' && !tag)) {
    console.error('usage: release.mjs check|signature|render <tag> [--out <file>] | preflight')
    process.exit(2)
  }
  const errors = run()
  for (const e of errors) console.error(`release: ${e}`)
  process.exitCode = errors.length ? 1 : 0
}
