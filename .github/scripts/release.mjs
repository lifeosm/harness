// Local release checks and the signed tag check of cd.yml.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

const SETTINGS = '.github/settings.json'

export function settings(text = readFileSync(SETTINGS, 'utf8')) {
  const r = JSON.parse(text)['x-release'] || {}
  return {
    tag_pattern: r.tag_pattern || '^v\\d+\\.\\d+\\.\\d+$',
    notes: r.notes || 'docs/changelog/{tag}.md',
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
  else errors.push(...announcement(note, tag).map((e) => `${notes}: ${e}`))
  return errors
}

// Keep the project's front matter and length checks available offline.
// The pinned changelog action validates the full announcement before release.
export const SLOGAN_MAX = 48
export const DESCRIPTION_MAX = 400

const oneLine = (s) => s.replace(/\s+/g, ' ').trim()

function frontMatter(src) {
  const m = /^---\n([\s\S]*?)\n---(?:\n|$)/.exec(src)
  if (!m) return null
  const fields = {}
  const errors = []
  for (const line of m[1].split('\n')) {
    const kv = /^([A-Za-z_][\w.-]*):(?:\s+(.*))?$/.exec(line)
    if (!kv || !['title', 'description'].includes(kv[1])) continue
    let value = (kv[2] ?? '').trim()
    delete fields[kv[1]]
    if (/^[>|[{&*!]/.test(value) || /^(null|~)$/i.test(value) || (value.startsWith("'") && !/^'.*'$/.test(value))) {
      errors.push(`${kv[1]} must be a plain one-line value, not ${value}`)
      continue
    }
    if (value.startsWith('"')) {
      try { value = JSON.parse(value) } catch { errors.push(`${kv[1]} is not a valid double-quoted string`); continue }
      if (typeof value !== 'string') { errors.push(`${kv[1]} is not a string`); continue }
    } else if (/^'.*'$/.test(value)) value = value.slice(1, -1).replace(/''/g, "'")
    if (/[\p{Cc}\u2028\u2029]/u.test(value.replace(/[\t\n]/g, ' '))) { errors.push(`${kv[1]} holds a control character`); continue }
    fields[kv[1]] = value
  }
  return { fields, errors, body: src.slice(m[0].length) }
}

// the first level-one heading outside fenced code
function heading(body) {
  let fence = null
  for (const line of body.split('\n')) {
    const f = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line)
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length && !f[2].trim()) fence = null
      continue
    }
    if (f) { fence = f[1]; continue }
    const m = /^#\s+(.+?)(?:\s+#+)?\s*$/.exec(line)
    if (m) return m[1]
  }
  return null
}

export function announcement(text, tag) {
  const fm = frontMatter(text.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n'))
  if (!fm) return ['no frontmatter']
  const { fields, body } = fm
  const errors = [...fm.errors]
  const h1 = heading(body)
  const prefix = `${tag} — `
  if (h1 === null) errors.push(`no # heading; the note starts with "# ${prefix}Slogan."`)
  else if (!h1.startsWith(prefix)) errors.push(`the # heading "${h1}" does not start with "${prefix}"`)
  else {
    const slogan = [...oneLine(h1.slice(prefix.length)).replace(/([^.])\.$/, '$1')]
    if (!slogan.length) errors.push(`the # heading has no slogan after "${prefix.trim()}"`)
    if (slogan.length > SLOGAN_MAX) errors.push(`the slogan has ${slogan.length} characters, at most ${SLOGAN_MAX}`)
  }
  if (fields.title === undefined) { if (!fm.errors.some((e) => e.startsWith('title'))) errors.push('the note has no title in its frontmatter') }
  else if (h1 !== null && fields.title !== h1) errors.push(`the title "${fields.title}" is not the # heading "${h1}"`)
  const description = fields.description === undefined ? '' : oneLine(fields.description)
  if (!description) { if (!fm.errors.some((e) => e.startsWith('description'))) errors.push('the note has no description in its frontmatter') }
  else if ([...description].length > DESCRIPTION_MAX) errors.push(`the description has ${[...description].length} characters, at most ${DESCRIPTION_MAX}`)
  return errors
}

// gh fails with what it printed on stderr
function gh(...args) {
  try {
    return execFileSync('gh', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
  } catch (e) {
    const err = new Error((e.stderr || e.message || '').trim())
    err.status = e.status
    throw err
  }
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

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [cmd, tag] = process.argv.slice(2)
  if (!tag || !['check', 'signature'].includes(cmd)) {
    console.error('usage: release.mjs check|signature <tag>')
    process.exit(2)
  }
  const errors = cmd === 'check' ? check(tag) : signature(tag)
  for (const e of errors) console.error(`release: ${e}`)
  process.exitCode = errors.length ? 1 : 0
}
