// Release checks of harness, run by cd.yml and doctor.yml and by hand.
//
//   release.mjs check <tag>                       the tag, the version in Cargo.toml and Cargo.lock, the note
//   release.mjs signature <tag>                   GitHub verifies the tag's signature (CI)
//   release.mjs preflight                         the Releaser secrets exist; outputs the tap (CI)
//   release.mjs render <tag> [--out <file>]       the note without its frontmatter; prints its title
//   release.mjs hubs [--tag <tag>] [--fix]        the hubs of cd.yml admit this repository; --fix prints the gh api calls

import { execFileSync } from 'node:child_process'
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { HUBS, MANIFEST_PATH, admission, admitted, checkManifest, checkPng, checkSvg } from './hub-kit.mjs'
import * as brew from './brew-gate.mjs'

const SETTINGS = '.github/settings.json'
const CD = '.github/workflows/cd.yml'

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
  else errors.push(...announcement(note, tag).map((e) => `${notes}: ${e}`))
  return errors
}

// The rules octomation/changelog-action (scripts/note.mjs at v0.1.0) holds
// the note to when the changelog job of cd.yml announces the release; a note
// that breaks them is refused after the release is out, so check them here,
// before the tag. The parsing follows the action: the front matter's title
// and description are plain one-line values (no block scalar, null, YAML
// indicator, broken quote or control character, the last key wins); the
// first # heading outside fenced code is the title; the slogan after the
// dash, whitespace collapsed and one closing period dropped, has at most 48
// code points; the description, collapsed, at most 400. harness asks more
// than the action: the title and the description are required, and the dash
// is " — ".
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

function tryGit(...args) {
  try { return execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }) } catch { return null }
}

// owner/name of this repository: GITHUB_REPOSITORY in CI, the origin remote
// by hand
function repoSlug() {
  if (process.env.GITHUB_REPOSITORY) return process.env.GITHUB_REPOSITORY
  const m = tryGit('remote', 'get-url', 'origin')?.trim().match(/github\.com[:/]([^/]+\/[^/]+?)(?:\.git)?$/)
  return m ? m[1] : null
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

// --- hubs --------------------------------------------------------------------

// The tap admits a repository by ID. The older hub-kit actions use a
// package name and repository pair.
const HUB_ACTIONS = {
  'octomation/skills-action': { hub: 'skills', input: 'tool' },
  'octomation/brew-action': { hub: 'tap', input: 'name' },
  'octomation/install-action': { hub: 'install', input: 'name' },
  'octomation/vanity-action': { hub: 'vanity', input: 'name' },
}
const VANITY_HOST = 'go.octolab.org/'

const readText = (file) => (existsSync(file) ? readFileSync(file, 'utf8') : null)

// The steps of a workflow that use an action, with the inputs of their `with`:
// a reading of the YAML by indentation, enough for the block and one-line flow
// mappings cd.yml writes.
function workflowSteps(text) {
  const lines = text.split(/\r?\n/)
  const depth = (l) => l.length - l.trimStart().length
  const blank = (l) => /^\s*(#.*)?$/.test(l)
  const scalar = (v) => v.replace(/\s+#.*$/, '').trim().replace(/^(["'])(.*)\1$/, '$2')
  const pair = (l) => l.match(/^\s*([\w.-]+):(?:\s+(.*))?$/)
  const steps = []
  lines.forEach((line, i) => {
    const m = line.match(/^( *)- +(\S.*)$/)
    if (!m) return
    const col = line.length - m[2].length
    const item = [' '.repeat(col) + m[2]]
    for (let j = i + 1; j < lines.length && (blank(lines[j]) || depth(lines[j]) > m[1].length); j++) item.push(lines[j])
    const keys = {}
    item.forEach((l, k) => {
      const kv = !blank(l) && depth(l) === col && pair(l)
      if (!kv) return
      if (kv[1] !== 'with') {
        keys[kv[1]] = scalar(kv[2] ?? '')
        return
      }
      const inputs = {}
      const flow = scalar(kv[2] ?? '').match(/^\{(.*)\}$/)
      if (flow) {
        for (const p of flow[1].split(',').map((x) => pair(x)).filter(Boolean)) inputs[p[1]] = scalar(p[2] ?? '')
      } else {
        let inner = null
        for (const l2 of item.slice(k + 1)) {
          if (blank(l2)) continue
          if (depth(l2) <= col) break
          inner ??= depth(l2)
          const p = depth(l2) === inner && pair(l2)
          if (p) inputs[p[1]] = scalar(p[2] ?? '')
        }
      }
      keys.with = inputs
    })
    if (keys.uses) steps.push({ line: i + 1, uses: keys.uses, with: keys.with ?? {} })
  })
  return steps
}

// The hubs cd.yml publishes to: [{ hub, repository, name, action, line }]. A
// name the workflow computes (${{ … }}) is null: only the action knows it.
// vanity-action skips a module outside go.octolab.org, so does this.
function hubsOf({ cd = readText(CD), mod = readText('go.mod'), slug = repoSlug() } = {}) {
  const fallback = slug?.split('/')[1] ?? null
  const out = []
  for (const step of workflowSteps(cd ?? '')) {
    const [uses, ref] = step.uses.split('@')
    const action = HUB_ACTIONS[uses]
    if (!action) continue
    const w = step.with
    let name = w[action.input] || null
    // brew-action: the Formula or Cask file GoReleaser wrote is <name>.rb
    if (!name && action.hub === 'tap') name = Object.values(w).map((v) => v.match(/(?:^|\/)([^/]+)\.rb$/)?.[1]).find(Boolean) ?? null
    if (!name && action.hub !== 'skills') name = fallback
    if (name?.includes('${{')) name = null
    const hub = { hub: action.hub, repository: w['catalog-repository'] || HUBS[action.hub], name, action: step.uses, line: step.line }
    const module = mod?.match(/^module\s+(\S+)/m)?.[1]
    if (action.hub === 'vanity' && module && !module.startsWith(VANITY_HOST)) hub.skip = `${module} is outside go.octolab.org: ${uses} publishes nothing`
    if (!out.some((h) => h.hub === hub.hub && h.repository === hub.repository && h.name === hub.name)) out.push(hub)
  }
  return out
}

// A token that reads a hub: HUB_TOKEN_<HUB>, which the preflight of cd.yml
// mints for every hub, or, outside GitHub Actions, the token of the local gh.
function hubToken(hub) {
  const env = process.env[`HUB_TOKEN_${hub.toUpperCase()}`]
  if (env) return env
  if (process.env.GITHUB_ACTIONS === 'true') return null
  try { return gh('auth', 'token').trim() || null } catch { return null }
}

// The REST call hub-kit's admitted() makes: the parsed body, null on 404, an
// error with the HTTP status on anything else: admitted() reports 401 and 403
// as forbidden, the rest as unverified.
function hubRest(token) {
  const api = (process.env.GITHUB_API_URL || 'https://api.github.com').replace(/\/+$/, '')
  return async (method, path) => {
    let res
    try {
      res = await fetch(`${api}${path}`, {
        method,
        signal: AbortSignal.timeout(15000),
        headers: { accept: 'application/vnd.github+json', authorization: `Bearer ${token}`, 'x-github-api-version': '2022-11-28', 'user-agent': 'release.mjs' },
      })
    } catch (e) {
      throw new Error(`${method} ${path}: ${e.cause?.code || e.message}`)
    }
    if (res.status === 404) return null
    if (!res.ok) {
      const limited = res.status === 403 && (res.headers.get('x-ratelimit-remaining') === '0' || /rate limit/i.test(await res.text()))
      throw Object.assign(new Error(`${method} ${path}: HTTP ${res.status}`), { status: res.status, limited })
    }
    return res.json()
  }
}

// Use the same decision as publish. Preflight can defer a transient read
// failure to publish, but a missing permission or a closed gate must stop it.
async function tapAdmission(h, slug, token) {
  let id = process.env.GITHUB_REPOSITORY_ID
  if (!id && process.env.GITHUB_ACTIONS !== 'true') {
    try { id = gh('api', `repos/${slug}`, '-q', '.id').trim() } catch { /* unavailable */ }
  }
  if (!brew.isId(id)) return { status: 'unverified', reason: `${h.repository}: cannot resolve the repository ID of ${slug}` }

  const rest = hubRest(token)
  const hub = h.repository
  const gate = { variable: brew.VARIABLE, value: `${slug} by ID ${id}`, slug, id }
  const refused = (reason) => ({ ...gate, status: 'refused', reason: `${hub}: ${reason}` })
  const unverified = (reason) => ({ status: 'unverified', reason: `${hub}: ${reason}` })
  try {
    for (let page = 1; page <= 50; page++) {
      const result = await rest('GET', `/repos/${hub}/actions/organization-variables?per_page=30&page=${page}`)
      if (!result) return unverified('the organization variables are not readable (404)')
      const entry = result.variables.find((v) => v.name === brew.VARIABLE)
      if (entry) {
        const { registry, error } = brew.registryOf(entry.value)
        if (error) return refused(error)
        const decision = brew.decide(registry, { repositoryId: id, repository: slug })
        if (!decision.admitted) return refused(`PUB_BREW does not admit ${gate.value}`)
        const warning = decision.stale ? `${hub}: PUB_BREW admits ID ${id} under a previous name` : null
        return { ...gate, status: 'admitted', warning }
      }
      if (page * 30 >= result.total_count) return { ...refused('PUB_BREW is not shared with the tap'), missing: true }
      if (!result.variables.length) break
    }
    return unverified('incomplete organization variable list')
  } catch (err) {
    if ([401, 403].includes(err.status) && !err.limited) {
      return { status: 'forbidden', reason: `${hub}: the token cannot read the organization variables shared with the hub (${err.status}). Grant the App the repository permission Variables: read.` }
    }
    return unverified(err.status ? err.message : 'could not read the organization variables')
  }
}

// The admission of every hub of cd.yml: each hub with its status (admitted,
// refused, unverified, skipped), the variable and value it needs and a reason.
async function hubAdmission(hubs = hubsOf(), slug = repoSlug()) {
  const results = []
  for (const h of hubs) {
    const value = h.name && slug ? admission(h.name, slug) : null
    const unverified = (reason) => results.push({ ...h, value, status: 'unverified', reason: `${h.repository}: ${reason}` })
    if (h.skip) results.push({ ...h, value, status: 'skipped', reason: `${h.repository}: ${h.skip}` })
    else if (!slug) unverified('cannot resolve this repository; set GITHUB_REPOSITORY or the origin remote')
    else if (!h.name && h.hub !== 'tap') unverified(`${CD}:${h.line} computes the name; ${h.action} checks it when it publishes`)
    else {
      const token = hubToken(h.hub)
      if (!token) {
        unverified(process.env.GITHUB_ACTIONS === 'true'
          ? `no token: HUB_TOKEN_${h.hub.toUpperCase()} is empty in this step, the Releaser App credentials are not available to it`
          : 'no token: gh is not logged in; run: gh auth login')
      } else if (h.hub === 'tap') {
        results.push({ ...h, ...(await tapAdmission(h, slug, token)) })
      } else {
        results.push({ ...h, value, ...(await admitted({ rest: hubRest(token), hub: h.repository, name: h.name, repository: slug })) })
      }
    }
  }
  return results
}

// An organization variable as the owner's gh reads it: { value }, null when it
// does not exist, undefined when it cannot be read.
function orgVariable(org, name) {
  try {
    return { value: JSON.parse(gh('api', `orgs/${org}/actions/variables/${name}`)).value }
  } catch (e) {
    return /HTTP 404|Not Found/.test(e.message) ? null : undefined
  }
}

// Only suggest a first registration on a confirmed 404. Never replace an
// unreadable or malformed registry. A PATCH leaves the other publishers and
// the selection of repositories intact.
function tapFix(r, read) {
  const opts = { catalog: r.repository, repository: r.slug }
  const current = read(r.repository.split('/')[0], brew.VARIABLE)
  if (current === undefined) return []
  if (current === null) return [brew.registration({ ...opts, first: true })]
  const { registry } = brew.registryOf(current.value)
  if (!registry) return []
  const calls = []
  if (!Object.hasOwn(registry, r.id)) calls.push(brew.registration(opts))
  if (r.missing) calls.push(brew.sharing(opts))
  return calls
}

// The gh api calls that admit this repository where a hub refused it. The
// variable PUB_<NAME> is read first with the owner's gh: absent, it is
// created; holding this pair, it is only opened to the hubs; holding another
// pair, a free name PUB_<NAME>__<OWNER> (then _2, _3…) takes its place, as
// seed-publishers.mjs names it, and the foreign variable is left alone. Only
// the value decides, so any free PUB_* name admits.
function hubFix(results, read = orgVariable) {
  const groups = new Map()
  const commands = []
  for (const r of results.filter((x) => x.status === 'refused')) {
    if (r.hub === 'tap') {
      commands.push(...tapFix(r, read))
      continue
    }
    const org = r.repository.split('/')[0]
    const key = `${org} ${r.variable} ${r.value}`
    if (!groups.has(key)) groups.set(key, { org, variable: r.variable, value: r.value, hubs: [] })
    groups.get(key).hubs.push(r.repository)
  }
  const creates = []
  const opens = []
  for (const { org, variable, value, hubs } of groups.values()) {
    const owner = value.split('=')[1].split('/')[0].toUpperCase().replace(/[^A-Z0-9]+/g, '_')
    const holds = (v) => v.value.trim().toLowerCase() === value.toLowerCase()
    let name = variable
    let current = read(org, name)
    for (let i = 1; current && !holds(current) && i < 10; i++) {
      name = `${variable}__${owner}${i > 1 ? `_${i}` : ''}`
      current = read(org, name)
    }
    if (!current) creates.push(`gh api -X POST orgs/${org}/actions/variables -f name=${name} -f value=${value} -f visibility=selected`)
    for (const hub of hubs) opens.push(`gh api -X PUT orgs/${org}/actions/variables/${name}/repositories/$(gh api repos/${hub} -q .id)`)
  }
  return [...commands, ...creates, ...opens]
}

// The manifest the actions read at the release tag: valid, with an icon and a
// social preview the hubs accept. Without one the hubs show the package from
// its artifacts alone, so that is only a warning.
function cardCheck() {
  const text = readText(MANIFEST_PATH)
  if (text === null) return { errors: [], warnings: [`${MANIFEST_PATH}: no manifest; the hubs show the package from its artifacts alone`] }
  let card
  try {
    card = JSON.parse(text)
  } catch (e) {
    return { errors: [`${MANIFEST_PATH}: not JSON: ${e.message}`], warnings: [] }
  }
  const errors = checkManifest(card)
  const files = { icon: (path) => checkSvg(readFileSync(path, 'utf8')), og: (path) => checkPng(readFileSync(path)) }
  for (const [key, check] of Object.entries(files)) {
    const path = card[key]
    if (typeof path !== 'string') continue
    if (!existsSync(path)) errors.push(`${MANIFEST_PATH}: ${key} ${path} does not exist`)
    else errors.push(...check(path).map((e) => `${path}: ${e}`))
  }
  return { errors, warnings: [] }
}

// release.mjs hubs: what every hub of cd.yml says, the card first. A refusal,
// a token that cannot read the gate (forbidden: the App lacks Variables: read
// or the token was minted with permission-* inputs) or a broken card fails; a
// hub that cannot be asked (an outage, no token) is a warning, since its
// action asks again before it writes. A prerelease tag (--tag vX.Y.Z-rcN, a
// hyphen as in the job conditions of cd.yml) publishes to no hub, so there a
// refusal and a forbidden read are warnings too. --fix prints only the calls.
async function hubs(opts) {
  const list = hubsOf()
  const results = await hubAdmission(list)
  if (opts.fix) {
    const calls = hubFix(results)
    if (calls.length) console.log(calls.join('\n'))
    return 0
  }
  if (!list.length) {
    console.log(`hubs: ${CD} publishes to no hub`)
    return 0
  }
  const ci = process.env.GITHUB_ACTIONS === 'true'
  const warn = (m) => console.error(ci ? `::warning title=Hubs::${m}` : `hubs: warning: ${m}`)
  const error = (m) => console.error(ci ? `::error title=Hubs::${m}` : `hubs: ${m}`)
  const card = cardCheck()
  card.warnings.forEach(warn)
  card.errors.forEach(error)
  const prerelease = Boolean(opts.tag?.includes('-'))
  for (const r of results) {
    if (r.warning) warn(r.warning)
    if (r.status === 'admitted') console.log(`hubs: ${r.repository} admits ${r.value} (${r.variable})`)
    else if (r.status === 'skipped') console.log(`hubs: ${r.reason}`)
    else if (['refused', 'forbidden'].includes(r.status) && !prerelease) error(r.reason)
    else if (['refused', 'forbidden'].includes(r.status)) warn(`${r.reason} ${opts.tag} is a prerelease and publishes to no hub: fix it before the stable tag`)
    else warn(`${r.reason}; ${r.action} checks the admission again before it writes`)
  }
  const refused = results.some((r) => r.status === 'refused')
  const forbidden = results.some((r) => r.status === 'forbidden')
  if (refused) console.error("hubs: node .github/scripts/release.mjs hubs --fix prints the calls; run them only with the owner's OK")
  return ((refused || forbidden) && !prerelease) || card.errors.length ? 1 : 0
}

const USAGE = 'usage: release.mjs check|signature|render <tag> [--out <file>] | preflight | hubs [--tag <tag>] [--fix]'

// The options of hubs: --tag <tag> and --fix; null on anything else.
export function hubsArgs(argv) {
  const opts = {}
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--fix') opts.fix = true
    else if (argv[i] === '--tag' && argv[i + 1] && !argv[i + 1].startsWith('--')) opts.tag = argv[++i]
    else return null
  }
  return opts
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [cmd, tag, ...rest] = process.argv.slice(2)
  if (cmd === 'hubs') {
    const opts = hubsArgs(process.argv.slice(3))
    if (!opts) {
      console.error(USAGE)
      process.exit(2)
    }
    process.exitCode = await hubs(opts)
  } else {
    const out = rest[0] === '--out' ? rest[1] : undefined
    const run = { check: () => check(tag), signature: () => signature(tag), preflight, render: () => render(tag, out) }[cmd]
    if (!run || (cmd !== 'preflight' && !tag)) {
      console.error(USAGE)
      process.exit(2)
    }
    const errors = run()
    for (const e of errors) console.error(`release: ${e}`)
    process.exitCode = errors.length ? 1 : 0
  }
}
