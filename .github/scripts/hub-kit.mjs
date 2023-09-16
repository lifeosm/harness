// hub-kit: the contract between the OctoLab hubs (octolab/skills, octolab/homebrew-tap,
// octolab/install, octolab/vanity) and the actions that publish into them
// (octomation/skills-action, brew-action, install-action, vanity-action). Every copy of
// this file is byte-identical; CONTRACT.md next to it describes the rules. Plain Node,
// no dependencies.

export const KIT_VERSION = 3.1
export const RECORD_SCHEMA = 1
export const MANIFEST_SCHEMA = 1
export const MANIFEST_PATH = '.github/card.json'
export const RECORD_DIR = 'catalog'
export const RECORD_FILE = 'index.json'
export const ICON_FILE = 'icon.svg'
export const OG_FILE = 'og.png'
export const VARIABLE_PREFIX = 'PUB_'
export const PUBLISHER_PREFIX = 'octomation/'
export const MAINTAINER = 'maintainer'

export const HUBS = { skills: 'octolab/skills', tap: 'octolab/homebrew-tap', install: 'octolab/install', vanity: 'octolab/vanity' }
export const KINDS = ['service', 'tool', 'library', 'template']
export const STATUSES = ['active', 'experimental', 'template', 'legacy', 'fork', 'archived', 'personal']

const NAME = /^[a-z0-9]+(?:-[a-z0-9]+)*(?:\/[a-z0-9]+(?:-[a-z0-9]+)*)*$/
const REPOSITORY = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/
const MAX_NAME = 100
const MAX_TEXT = { title: 60, tagline: 80, summary: 400, emoji: 16 }
const MAX_SVG = 64 * 1024
const MAX_PNG = 2 * 1024 * 1024

// The order of the keys of a record; canonical() writes them in this order.
export const RECORD_KEYS = ['schema', 'name', 'repository', 'title', 'emoji', 'tagline', 'summary', 'site', 'changelog', 'kind', 'status', 'icon', 'og', 'hub', 'publisher']
const COMMON_KEYS = ['title', 'emoji', 'tagline', 'summary', 'site', 'changelog', 'kind', 'status']
const MANIFEST_KEYS = ['schema', ...COMMON_KEYS, 'icon', 'og', 'hubs']

// What each hub takes from the hubs.<hub> section of a manifest, and its type.
export const HUB_KEYS = {
  skills: {
    description: 'text', keywords: 'words', skill: 'path', 'extra-skills': 'names', binary: 'word',
    embedded: 'bool', guide: 'url', install: 'line', skills: 'summaries',
  },
  tap: { local: 'local', open: 'bool', upstream: 'repository' },
  install: { check: 'line', notice: 'text', upstream: 'repository' },
  vanity: { install: 'line', upstream: 'repository' },
}

const isText = (v) => typeof v === 'string' && v.trim() !== '' && v === v.trim()
const isURL = (v) => {
  if (!isText(v)) return false
  try {
    const u = new URL(v)
    return u.protocol === 'https:' && u.hostname !== ''
  } catch {
    return false
  }
}

export const isName = (name) => typeof name === 'string' && name.length <= MAX_NAME && NAME.test(name)
export const isRepository = (repo) => typeof repo === 'string' && REPOSITORY.test(repo)
export const recordDir = (name) => `${RECORD_DIR}/${name}`
export const recordPath = (name) => `${recordDir(name)}/${RECORD_FILE}`
// releaseTag joins the segments of a nested name with '-': a hub must not hold both
// `a/b` and `a-b` as published names (vendored scripts get no tags).
export const releaseTag = (name, version) => `${name.replaceAll('/', '-')}--v${String(version).replace(/^v/, '')}`

function checkValue(kind, value, at) {
  switch (kind) {
    case 'text':
      return isText(value) ? [] : [`${at} must be a non-empty string without surrounding spaces`]
    case 'line':
      return isText(value) && !/[\r\n]/.test(value) ? [] : [`${at} must be one line`]
    case 'word':
      return isText(value) && /^[A-Za-z0-9._-]+$/.test(value) ? [] : [`${at} must be one word (letters, digits, . _ -)`]
    case 'bool':
      return typeof value === 'boolean' ? [] : [`${at} must be true or false`]
    case 'url':
      return isURL(value) ? [] : [`${at} must be an https URL`]
    case 'path':
      return isText(value) && !value.startsWith('/') && !value.split('/').includes('..') ? [] : [`${at} must be a relative path inside the repository`]
    case 'repository':
      return isRepository(value) ? [] : [`${at} must be owner/name`]
    case 'local':
      return typeof value === 'string' && /^http:\/\/[a-z0-9-]+\.localhost:\d{2,5}\/$/.test(value) ? [] : [`${at} must be http://<name>.localhost:<port>/`]
    case 'words':
      return Array.isArray(value) && value.every((w) => isText(w) && /^[a-z0-9-]+$/.test(w)) && new Set(value).size === value.length
        ? []
        : [`${at} must be a list of distinct lowercase words`]
    case 'names':
      return Array.isArray(value) && value.every(isName) && new Set(value).size === value.length ? [] : [`${at} must be a list of distinct kebab-case names`]
    case 'summaries':
      return value && typeof value === 'object' && !Array.isArray(value) && Object.entries(value).every(([k, v]) => isName(k) && isText(v))
        ? []
        : [`${at} must map skill names to one-line summaries`]
    default:
      return [`${at}: unknown type ${kind}`]
  }
}

function checkCommon(obj, at) {
  const errors = []
  for (const key of ['title', 'tagline', 'summary']) {
    if (!isText(obj[key])) errors.push(`${at}${key} is required: a non-empty string`)
    else if (obj[key].length > MAX_TEXT[key]) errors.push(`${at}${key} is longer than ${MAX_TEXT[key]} characters`)
  }
  if (obj.emoji != null && (!isText(obj.emoji) || obj.emoji.length > MAX_TEXT.emoji)) errors.push(`${at}emoji must be a short string`)
  if (obj.site != null && !isURL(obj.site)) errors.push(`${at}site must be an https URL`)
  if (obj.changelog != null && (typeof obj.changelog !== 'string' || !obj.changelog.includes('{version}') || !isURL(obj.changelog.replace('{version}', '0.0.0')))) {
    errors.push(`${at}changelog must be an https URL with {version} in it`)
  }
  if (!KINDS.includes(obj.kind)) errors.push(`${at}kind must be one of ${KINDS.join(', ')}`)
  if (!STATUSES.includes(obj.status)) errors.push(`${at}status must be one of ${STATUSES.join(', ')}`)
  return errors
}

function checkHub(hub, section, at) {
  const keys = Object.hasOwn(HUB_KEYS, hub) ? HUB_KEYS[hub] : null
  if (!keys) return [`${at}: unknown hub ${hub}; one of ${Object.keys(HUB_KEYS).join(', ')}`]
  if (!section || typeof section !== 'object' || Array.isArray(section)) return [`${at} must be an object`]
  const errors = []
  for (const [key, value] of Object.entries(section)) {
    if (!Object.hasOwn(keys, key)) errors.push(`${at}.${key} is not a field of the ${hub} hub; known: ${Object.keys(keys).join(', ')}`)
    else errors.push(...checkValue(keys[key], value, `${at}.${key}`))
  }
  if (section.open === true && !section.local) errors.push(`${at}.open needs local`)
  return errors
}

// checkManifest validates the .github/card.json of a project: what it says about itself.
export function checkManifest(manifest) {
  if (!manifest || typeof manifest !== 'object' || Array.isArray(manifest)) return [`${MANIFEST_PATH}: not an object`]
  const at = `${MANIFEST_PATH}: `
  const errors = []
  for (const key of Object.keys(manifest)) if (!MANIFEST_KEYS.includes(key)) errors.push(`${at}${key} is not a field; known: ${MANIFEST_KEYS.join(', ')}`)
  if (manifest.schema !== MANIFEST_SCHEMA) errors.push(`${at}schema must be ${MANIFEST_SCHEMA}`)
  errors.push(...checkCommon(manifest, at))
  for (const key of ['icon', 'og']) if (manifest[key] != null) errors.push(...checkValue('path', manifest[key], `${at}${key}`))
  if (typeof manifest.icon === 'string' && !manifest.icon.endsWith('.svg')) errors.push(`${at}icon must be an .svg file`)
  if (typeof manifest.og === 'string' && !manifest.og.endsWith('.png')) errors.push(`${at}og must be a .png file`)
  if (manifest.hubs != null) {
    if (typeof manifest.hubs !== 'object' || Array.isArray(manifest.hubs)) errors.push(`${at}hubs must be an object`)
    else for (const [hub, section] of Object.entries(manifest.hubs)) errors.push(...checkHub(hub, section, `${at}hubs.${hub}`))
  }
  return errors
}

// checkRecord validates catalog/<name>/index.json in a hub, written by an action or by
// the maintainer (publisher "maintainer").
export function checkRecord(record, { hub, path } = {}) {
  if (!record || typeof record !== 'object' || Array.isArray(record)) return [`${path ?? 'record'}: not an object`]
  const name = isName(record.name) ? record.name : '?'
  const at = `${path ?? recordPath(name)}: `
  const errors = []
  const keys = Object.keys(record)
  if (keys.length !== RECORD_KEYS.length || keys.some((k, i) => k !== RECORD_KEYS[i])) errors.push(`${at}keys must be exactly ${RECORD_KEYS.join(', ')}, in this order`)
  if (record.schema !== RECORD_SCHEMA) errors.push(`${at}schema must be ${RECORD_SCHEMA}`)
  if (!isName(record.name)) errors.push(`${at}name must be kebab-case segments joined by /`)
  if (record.repository === null ? record.publisher !== MAINTAINER : !isRepository(record.repository)) {
    errors.push(`${at}repository must be owner/name; only a maintainer record may leave it null`)
  }
  errors.push(...checkCommon({ ...record, emoji: record.emoji ?? undefined, site: record.site ?? undefined, changelog: record.changelog ?? undefined }, at))
  if (record.icon !== null && record.icon !== ICON_FILE) errors.push(`${at}icon must be "${ICON_FILE}" or null`)
  if (record.og !== null && record.og !== OG_FILE) errors.push(`${at}og must be "${OG_FILE}" or null`)
  if (hub) errors.push(...checkHub(hub, record.hub, `${at}hub`))
  else if (!record.hub || typeof record.hub !== 'object' || Array.isArray(record.hub)) errors.push(`${at}hub must be an object`)
  if (record.publisher !== MAINTAINER && !(isText(record.publisher) && /^octomation\/[a-z-]+-action@v\d+\.\d+\.\d+$/.test(record.publisher))) {
    errors.push(`${at}publisher must be "${MAINTAINER}" or octomation/<name>-action@vX.Y.Z`)
  }
  return errors
}

// recordFor builds the record a publication writes into a hub from the project's
// manifest. icon and og say whether the files were found and passed their checks.
export function recordFor({ manifest, hub, name, repository, publisher, icon = false, og = false }) {
  const section = manifest.hubs?.[hub] ?? {}
  return {
    schema: RECORD_SCHEMA,
    name,
    repository,
    title: manifest.title,
    emoji: manifest.emoji ?? null,
    tagline: manifest.tagline,
    summary: manifest.summary,
    site: manifest.site ?? null,
    changelog: manifest.changelog ?? null,
    kind: manifest.kind,
    status: manifest.status,
    icon: icon ? ICON_FILE : null,
    og: og ? OG_FILE : null,
    hub: sortKeys(section),
    publisher,
  }
}

function sortKeys(value) {
  if (Array.isArray(value)) return value.map(sortKeys)
  if (value && typeof value === 'object') return Object.fromEntries(Object.keys(value).sort().map((k) => [k, sortKeys(value[k])]))
  return value
}

// canonical returns the bytes of a record: the keys of RECORD_KEYS in order, nested keys
// sorted, two-space JSON, everything beyond ASCII escaped as \uXXXX (as Python's
// json.dumps(ensure_ascii=True) writes it), and a final newline.
export function canonical(record) {
  const ordered = {}
  for (const key of RECORD_KEYS) ordered[key] = key === 'hub' ? sortKeys(record.hub ?? {}) : record[key] ?? null
  return JSON.stringify(ordered, null, 2).replace(/[\u007f-￿]/g, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`) + '\n'
}

export function parseRecord(text, { hub, path } = {}) {
  let record
  try {
    record = JSON.parse(text)
  } catch (err) {
    return { record: null, errors: [`${path ? `${path}: ` : ''}not JSON: ${err.message}`] }
  }
  const errors = checkRecord(record, { hub, path })
  if (!errors.length && canonical(record) !== text) errors.push(`${path ?? recordPath(record.name)}: not in canonical form; write it with canonical()`)
  return { record: errors.length ? null : record, errors }
}

// checkSvg refuses an icon that could run code or load anything when a site inlines it.
export function checkSvg(text) {
  const errors = []
  if (typeof text !== 'string' || !text.trim()) return ['icon: empty']
  if (Buffer.byteLength(text) > MAX_SVG) errors.push(`icon: larger than ${MAX_SVG / 1024} KiB`)
  if (!/^\s*(<\?xml[^>]*>\s*)?(<!--[\s\S]*?-->\s*)*<svg[\s>]/i.test(text)) errors.push('icon: must start with <svg>')
  if (/<!DOCTYPE|<!ENTITY/i.test(text)) errors.push('icon: no DOCTYPE or ENTITY')
  if (/<\s*(script|foreignObject|iframe|object|embed|audio|video|style|handler|listener)\b/i.test(text)) errors.push('icon: no script, style, foreignObject or embedded content')
  if (/<\s*[A-Za-z_][\w.-]*:[A-Za-z_]/.test(text)) errors.push('icon: no namespace-prefixed elements')
  if (/[\s/"']on[a-z]+\s*=/i.test(text)) errors.push('icon: no event handler attributes')
  if (/\s[A-Za-z_:][\w:.-]*\s*=\s*[^\s"'>]/.test(text.replace(/<!--[\s\S]*?-->/g, ''))) errors.push('icon: every attribute value must be quoted')
  if (/javascript:|data:text\/html|@import/i.test(text)) errors.push('icon: no javascript: or data:text/html URLs and no @import')
  for (const m of text.matchAll(/(?:xlink:)?href\s*=\s*["']([^"']*)["']/gi)) {
    if (!m[1].startsWith('#')) errors.push(`icon: href "${m[1]}" points outside the file`)
  }
  if (/url\(\s*["']?(?!#)/i.test(text)) errors.push('icon: url() may only point inside the file')
  return errors
}

// checkPng checks a social preview: a PNG of at least 600x315 and at most 2 MiB.
export function checkPng(bytes) {
  const b = Buffer.from(bytes)
  const errors = []
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
  if (b.length < 24 || !b.subarray(0, 8).equals(sig) || b.toString('ascii', 12, 16) !== 'IHDR') return ['og: not a PNG']
  if (b.length > MAX_PNG) errors.push(`og: larger than ${MAX_PNG / 1024 / 1024} MiB`)
  const width = b.readUInt32BE(16)
  const height = b.readUInt32BE(20)
  if (width > 0x7fffffff || height > 0x7fffffff) return ['og: not a PNG (IHDR size out of range)']
  if (width < 600 || height < 315) errors.push(`og: ${width}x${height} is smaller than 600x315`)
  return errors
}

// The gate: one organization variable per publisher, PUB_<NAME> = "<name>=<owner/repo>",
// shared with the hubs that admit it (visibility "selected"). The name of the variable is
// only a key; the value says what is admitted.
export const variableName = (name) => VARIABLE_PREFIX + name.toUpperCase().replace(/[^A-Z0-9]+/g, '_')
export const admission = (name, repository) => `${name}=${repository}`

// admittedIn answers from a list of {name, value} (the REST API) or from the vars
// context of a workflow ({NAME: value}).
export function admittedIn(variables, name, repository) {
  const entries = Array.isArray(variables) ? variables.map((v) => [v.name, v.value]) : Object.entries(variables ?? {})
  const want = admission(name, repository).toLowerCase()
  const hit = entries.find(([k, v]) => k.toUpperCase().startsWith(VARIABLE_PREFIX) && String(v).trim().toLowerCase() === want)
  return hit ? { admitted: true, variable: hit[0].toUpperCase() } : { admitted: false, variable: variableName(name) }
}

// admitted reads the organization variables shared with a hub, with the token the action
// already holds for it. GitHub lists this endpoint under the repository permission
// Variables (read): the App needs it, and the hub token must be minted without
// permission-* inputs so that it inherits it. 401/403 is "forbidden" (a misconfiguration
// the caller fails on, unless the body says it is a rate limit); any other failure of
// the API (network, 5xx, a primary or secondary rate limit) is
// "unverified", never a refusal.
export async function admitted({ rest, hub, name, repository }) {
  const variables = []
  try {
    for (let page = 1; page <= 50; page++) {
      const res = await rest('GET', `/repos/${hub}/actions/organization-variables?per_page=30&page=${page}`)
      if (!res) return { status: 'unverified', reason: `${hub}: the organization variables are not readable (404)` }
      variables.push(...(res.variables ?? []))
      if (variables.length >= (res.total_count ?? 0) || !(res.variables ?? []).length) break
    }
  } catch (err) {
    const status = Number(err?.status ?? /\b(401|403)\b/.exec(String(err?.message))?.[1] ?? 0)
    const limited = /rate limit/i.test(`${err?.message ?? ''} ${err?.body ?? ''}`)
    if ((status === 401 || status === 403) && !limited) {
      return {
        status: 'forbidden',
        reason: `${hub}: the token cannot read the organization variables shared with the hub (${status}). ` +
          'Grant the App the repository permission Variables: read, accept it on the installation, and mint the hub token without permission-* inputs.',
      }
    }
    return { status: 'unverified', reason: `${hub}: ${err.message}` }
  }
  const { admitted: ok, variable } = admittedIn(variables, name, repository)
  return ok ? { status: 'admitted', variable } : { status: 'refused', variable, reason: refusal({ hub, name, repository }) }
}

export function refusal({ hub, name, repository }) {
  const variable = variableName(name)
  const org = hub.split('/')[0]
  return (
    `${hub} does not admit ${admission(name, repository)}. The owner of ${org} admits it: ` +
    `create the variable ${variable} = "${admission(name, repository)}" with access for selected repositories, if it does not exist ` +
    `(gh api -X POST orgs/${org}/actions/variables -f name=${variable} -f value=${admission(name, repository)} -f visibility=selected), ` +
    `then open it to the hub (gh api -X PUT orgs/${org}/actions/variables/${variable}/repositories/$(gh api repos/${hub} -q .id)); ` +
    `if ${variable} already holds another pair, use any free PUB_* name: only the value decides; ` +
    `a 404 while another edit of the same variable runs: wait and repeat. Then run the failed job again.`
  )
}

// Commit trailers of a publication. A hub tells a publication from a bypass by them.
export const trailers = ({ repository, sha, publisher }) => [`Source: ${repository}@${sha}`, `Publisher: ${publisher}`]

// parseTrailers reads the current form and the forms of earlier action releases:
// "Source: owner/repo@sha (vX.Y.Z)" (skills-action ≤ v0.2, vanity-action v0.1) and
// "Source: owner/repo vX.Y.Z (sha)" (install-action v0.1).
export function parseTrailers(message) {
  const text = message ?? ''
  const current = /^Source: ([^@\s]+)@([0-9a-f]{7,40})(?: \(v\d+\.\d+\.\d+[^)]*\))?\s*$/m.exec(text)
  const install = current ? null : /^Source: ([^@\s]+\/[^@\s]+) v\d+\.\d+\.\d+\S* \(([0-9a-f]{7,40})\)\s*$/m.exec(text)
  const source = current ?? install
  const publisher = /^Publisher: (\S+)\s*$/m.exec(text)
  return { repository: source?.[1] ?? null, sha: source?.[2] ?? null, publisher: publisher?.[1] ?? null }
}

// provenance judges the last commit that changed an artifact of a hub. A bot commit
// without a Publisher trailer of an octomation action went around the actions; a
// publication whose source is not admitted is refused; a person's commit is the
// maintainer's own.
// maintainers, when given (the hub's HUB_MAINTAINERS: author emails), is the allowlist of
// the maintainer's own commits; without it any author that is not a bot counts as one.
export function provenance({ author, email, message, name, variables, maintainers }) {
  const listed = Array.isArray(maintainers) && maintainers.length
    ? maintainers.map((m) => String(m).trim().toLowerCase()).includes(String(email ?? '').trim().toLowerCase())
    : !/\[bot\]$/.test(author ?? '')
  if (listed) return { verdict: 'maintainer' }
  const t = parseTrailers(message)
  if (!t.publisher || !t.publisher.startsWith(PUBLISHER_PREFIX)) return { verdict: 'bypass', reason: `${name}: written by ${author} without a Publisher trailer of an octomation action` }
  if (variables && !t.repository) return { verdict: 'refused', reason: `${name}: a publication without a Source trailer cannot be checked against the gate` }
  if (variables && !admittedIn(variables, name, t.repository).admitted) {
    return { verdict: 'refused', reason: `${name}: published from ${t.repository}, which the hub does not admit` }
  }
  return { verdict: 'publication', publisher: t.publisher, repository: t.repository }
}
