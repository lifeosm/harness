#!/usr/bin/env node
// Guardrails of harness.octolab.org, shared by cd.docs.yml and local runs.
// Zero dependencies: Node, git, and gh where GitHub is asked.
//
//   site.mjs pages <base-url>            (CI: the Pages URL matches settings.json pages)
//   site.mjs settings                    (Pages on GitHub: source, domain and HTTPS as settings.json declares)
//   site.mjs site-env                    (CI: SITE_URL and BASE_PATH of a preview, from settings.json pages)
//   site.mjs smoke <site-url> [--retries <n>]
//                                        (the site serves the page built for it, its assets, icon, preview, changelog and 404)
//   site.mjs serve [<dir>] [--port <n>]  (local: serves the built site as Pages does, docs/dist by default)
//   site.mjs doctor                      (on demand: settings, workflows and the live site, with remediation)
//
// It follows .github/scripts/site.mjs of octolab/install, without its catalog
// of scripts, so the sites of OctoLab fail the same way.

import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join, normalize, resolve, sep } from 'node:path'
import { pathToFileURL } from 'node:url'

const SETTINGS = '.github/settings.json'
const WORKFLOW = 'cd.docs.yml'

function tryGit(...args) {
  try { return execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }) } catch { return null }
}

const root = () => tryGit('rev-parse', '--show-toplevel')?.trim() ?? process.cwd()

function gh(...args) {
  try {
    return execFileSync('gh', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
  } catch (e) {
    throw new Error((e.stderr || e.message || '').trim())
  }
}

export function settings(dir = root()) {
  const file = join(dir, SETTINGS)
  const cfg = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : {}
  return { pages: cfg.pages || null, actions: cfg.actions || {}, workflows: cfg.workflows || {} }
}

// owner/name from GITHUB_REPOSITORY or the origin remote.
export function repoSlug() {
  if (process.env.GITHUB_REPOSITORY) return process.env.GITHUB_REPOSITORY
  const m = tryGit('remote', 'get-url', 'origin')?.trim().match(/github\.com[:/]([^/]+\/[^/]+?)(?:\.git)?$/)
  return m ? m[1] : null
}

// The URL the site must be built for: the custom domain, or the default one.
export function expectedSite(pages, slug) {
  if (pages?.cname) return `https://${pages.cname}/`
  if (!slug) return null
  const [owner, name] = slug.toLowerCase().split('/')
  return name === `${owner}.github.io` ? `https://${name}/` : `https://${owner}.github.io/${name}/`
}

const slash = (url) => url.replace(/\/*$/, '/')

// The build bakes the base path and the origin in; a domain changed in Settings
// but not in settings.json (or the reverse) must stop the build, not ship it.
export function pagesCheck(baseUrl, pages = settings().pages, slug = repoSlug()) {
  const expected = expectedSite(pages, slug)
  if (!baseUrl) return ['no Pages base URL; is actions/configure-pages set up?']
  if (!expected) return ['cannot resolve the repository; set GITHUB_REPOSITORY or the origin remote']
  if (slash(baseUrl) === expected) return []
  return [`Pages serves ${slash(baseUrl)}, ${SETTINGS} expects ${expected}; ` +
    'update pages.cname there or Settings → Pages → Custom domain so they agree']
}

// The Pages configuration on GitHub against settings.json: the source, the
// custom domain and Enforce HTTPS. `actual` is the answer of GET /repos/{slug}/pages.
export function settingsCheck(actual, want, slug) {
  const errors = []
  const where = `https://github.com/${slug}/settings/pages`
  if (!want) return errors
  if (actual.build_type !== (want.build_type || 'workflow')) errors.push(`Pages builds from ${actual.build_type}; set Settings → Pages → Source: GitHub Actions (${where})`)
  if ((actual.cname || null) !== (want.cname || null)) errors.push(`Pages domain is ${actual.cname || 'default'}, ${SETTINGS} says ${want.cname || 'default'}; align them (${where}), then rebuild: gh workflow run ${WORKFLOW}`)
  if (want.https_enforced !== undefined && Boolean(actual.https_enforced) !== want.https_enforced) {
    errors.push(`Pages HTTPS enforcement is ${actual.https_enforced ? 'on' : 'off'}, ${SETTINGS} wants ${want.https_enforced ? 'on' : 'off'}; ` +
      `toggle Enforce HTTPS (${where}) or: gh api -X PUT repos/${slug}/pages -F https_enforced=${want.https_enforced}`)
  }
  return errors
}

function readPages(slug) {
  return JSON.parse(gh('api', `repos/${slug}/pages`))
}

async function probe(url, init = {}) {
  try {
    const res = await fetch(url, { redirect: 'manual', signal: AbortSignal.timeout(15000), ...init })
    const text = init.method === 'HEAD' ? '' : await res.text()
    return { status: res.status, type: res.headers.get('content-type') || '', location: res.headers.get('location'), text }
  } catch (e) {
    return { status: 0, type: '', location: null, text: '', error: e.cause?.code || e.message }
  }
}

// What the deployed page must say about itself: that it was built for this
// site. A page built for localhost or another domain names it in canonical.
export function pageErrors(html, site) {
  const errors = []
  const canonical = html.match(/<link[^>]+rel="canonical"[^>]+href="([^"]+)"/)?.[1]
  if (!canonical) errors.push(`${site}: no canonical link`)
  else if (slash(canonical) !== slash(site)) errors.push(`${site}: canonical is ${canonical}; SITE_URL is stale, rebuild the site`)
  if (!html.includes('id="hero-title"')) errors.push(`${site}: no hero; is it the harness page?`)
  return errors
}

async function smokeOnce(site, { pages, slug }) {
  const errors = []
  const expect = (cond, msg) => { if (!cond) errors.push(msg) }
  const show = (r) => r.error || `HTTP ${r.status}`

  const home = await probe(site)
  expect(home.status === 200 && home.type.includes('text/html'), `${site}: ${show(home)}, want an HTML page`)
  if (home.status !== 200) return errors

  // A stale base path is exactly this: the page loads, its assets do not.
  const assets = [...new Set(home.text.match(/(?:href|src)="([^"]*\/_next\/static\/[^"]+\.(?:css|js))"/g) || [])]
    .map((a) => new URL(a.replace(/^(?:href|src)="|"$/g, ''), site).href)
  expect(assets.length > 0, `${site}: no /_next/static assets referenced`)
  for (const url of [assets.find((a) => a.endsWith('.css')), assets.find((a) => a.endsWith('.js'))].filter(Boolean)) {
    const r = await probe(url, { method: 'HEAD' })
    expect(r.status === 200, `${url}: ${show(r)}; the site was built for another base path, rebuild it`)
  }

  const og = home.text.match(/<meta[^>]+property="og:image"[^>]+content="([^"]+)"/)?.[1]
  if (og) {
    expect(og.startsWith(site), `og:image ${og} is outside ${site}; SITE_URL is stale, rebuild the site`)
    const r = await probe(og, { method: 'HEAD' })
    expect(r.status === 200 && r.type.startsWith('image/'), `${og}: ${show(r)}, want an image`)
  } else {
    errors.push(`${site}: no og:image`)
  }

  const icon = await probe(new URL('icon.svg', site).href, { method: 'HEAD' })
  expect(icon.status === 200, `${site}icon.svg: ${show(icon)}`)

  errors.push(...pageErrors(home.text, site))

  // The version on the page leads to its release note, and the changelog lists them.
  const chip = home.text.match(/<a\b[^>]*\bclass="[^"]*\bstatus-chip\b[^"]*"[^>]*>/)?.[0]
  const note = chip?.match(/\bhref="([^"]*\/changelog\/v\d+\.\d+\.\d+\/)"/)?.[1]
  expect(note, `${site}: the version does not link to its note under changelog/`)
  const list = await probe(new URL('changelog/', site).href)
  expect(list.status === 200 && list.type.includes('text/html'), `${site}changelog/: ${show(list)}, want the changelog`)
  if (note) {
    expect(list.text?.includes(`href="${note}"`), `${site}changelog/ does not list ${note}, the version the page links to`)
    const r = await probe(new URL(note, site).href)
    expect(r.status === 200 && r.type.includes('text/html'), `${new URL(note, site).href}: ${show(r)}, want the release note`)
  }

  const missing = await probe(new URL('smoke-missing-page/', site).href)
  expect(missing.status === 404 && missing.text.includes('/_next/static/'), `${site}smoke-missing-page/: ${show(missing)}, want the site's own 404`)

  // The checks below ask the public addresses: only for the public site.
  if (site !== expectedSite(pages, slug)) return errors

  // Enforce HTTPS: the plain address only redirects to the secure one.
  if (pages?.cname && pages.https_enforced) {
    const plain = `http://${pages.cname}/`
    const r = await probe(plain)
    expect([301, 308].includes(r.status) && r.location === site,
      `${plain}: ${show(r)} to ${r.location}, want a permanent redirect to ${site}; turn on Enforce HTTPS`)
  }

  // With a custom domain, the default one only redirects, keeping the path.
  const fallback = expectedSite(null, slug)
  if (fallback && fallback !== site) {
    const r = await probe(fallback)
    expect([301, 302, 308].includes(r.status) && r.location === site,
      `${fallback}: ${show(r)} to ${r.location}, want a redirect to ${site}`)
  }
  return errors
}

// Pages may serve the previous deployment for a while after deploy-pages returns.
export async function smoke(site, retries, context) {
  if (!Number.isInteger(retries) || retries < 0) return [`--retries must be a non-negative integer, got ${retries}`]
  const ctx = context ?? { pages: settings().pages, slug: repoSlug() }
  let errors = []
  for (let i = 0; i <= retries; i++) {
    errors = await smokeOnce(slash(site), ctx)
    if (!errors.length || i === retries) break
    await new Promise((r) => setTimeout(r, 15000))
  }
  return errors
}

// --- a local Pages -----------------------------------------------------------

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.txt': 'text/plain; charset=utf-8', '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml',
  '.png': 'image/png', '.ico': 'image/x-icon', '.woff2': 'font/woff2',
}

// How GitHub Pages answers a path of `dir`: a file as it is, a directory
// without a trailing slash by a redirect, a directory by its index.html, and
// anything else by 404.html with status 404.
export function resolvePath(dir, pathname) {
  let path
  try {
    path = decodeURIComponent(pathname)
  } catch {
    return { status: 400 }
  }
  const file = normalize(join(dir, path))
  if (file !== dir && !file.startsWith(dir + sep)) return { status: 404, file: join(dir, '404.html') }
  if (existsSync(file) && statSync(file).isDirectory()) {
    if (!pathname.endsWith('/')) return { status: 301, location: `${pathname}/` }
    const index = join(file, 'index.html')
    return existsSync(index) ? { status: 200, file: index } : { status: 404, file: join(dir, '404.html') }
  }
  if (existsSync(file)) return { status: 200, file }
  if (existsSync(`${file}.html`)) return { status: 200, file: `${file}.html` }
  return { status: 404, file: join(dir, '404.html') }
}

export function serve(dir, port) {
  const server = createServer((req, res) => {
    const { pathname } = new URL(req.url, 'http://localhost')
    const r = resolvePath(dir, pathname)
    if (r.location) {
      res.writeHead(r.status, { location: r.location })
      return res.end()
    }
    if (!r.file || !existsSync(r.file)) {
      res.writeHead(r.status, { 'content-type': 'text/plain; charset=utf-8' })
      return res.end('Not Found\n')
    }
    const body = readFileSync(r.file)
    res.writeHead(r.status, { 'content-type': TYPES[extname(r.file)] ?? 'application/octet-stream', 'content-length': body.length, 'cache-control': 'no-cache' })
    res.end(req.method === 'HEAD' ? undefined : body)
  })
  return new Promise((ok) => server.listen(port, '127.0.0.1', () => ok(server)))
}

// --- doctor ------------------------------------------------------------------

async function doctor() {
  const report = []
  const ok = (m) => report.push(['ok', m])
  const fail = (m) => report.push(['fail', m])
  const slug = repoSlug()
  if (!slug) return [['fail', 'cannot resolve the repository; set GITHUB_REPOSITORY or the origin remote']]
  const { pages: want, actions: policy, workflows: declared } = settings()

  // the policy of the repository: actions pinned by SHA, as the workflows are
  if (policy.sha_pinning_required !== undefined) {
    try {
      const actual = JSON.parse(gh('api', `repos/${slug}/actions/permissions`))
      if (Boolean(actual.sha_pinning_required) === policy.sha_pinning_required) ok(`actions ${policy.sha_pinning_required ? 'must' : 'need not'} be pinned by SHA, as ${SETTINGS} declares`)
      else fail(`sha_pinning_required is ${Boolean(actual.sha_pinning_required)}, ${SETTINGS} wants ${policy.sha_pinning_required}; run: gh api -X PUT repos/${slug}/actions/permissions -F enabled=true -f allowed_actions=${actual.allowed_actions || 'all'} -F sha_pinning_required=${policy.sha_pinning_required}`)
    } catch (e) {
      fail(`actions permissions are not readable (${e.message})`)
    }
  }

  try {
    const permissions = JSON.parse(gh('api', `repos/${slug}/actions/permissions/workflow`))
    if (permissions.default_workflow_permissions === 'read') ok('the default token of workflows reads only')
    else fail(`the default token of workflows can ${permissions.default_workflow_permissions}; run: gh api -X PUT repos/${slug}/actions/permissions/workflow -f default_workflow_permissions=read`)
  } catch (e) {
    fail(`workflow permissions are not readable (${e.message})`)
  }

  try {
    const workflows = JSON.parse(gh('api', `repos/${slug}/actions/workflows`, '--paginate', '--slurp')).flatMap((page) => page.workflows)
    for (const workflow of workflows.filter((w) => w.path.startsWith('.github/workflows/'))) {
      const file = workflow.path.split('/').at(-1)
      const state = declared[file]?.state || 'active'
      // "disabled" accepts any way of being off: by hand, or after 60 days without activity
      const matches = workflow.state === state || (state === 'disabled' && workflow.state.startsWith('disabled'))
      if (matches) ok(`${workflow.name} is ${workflow.state}${declared[file]?.reason ? `: ${declared[file].reason}` : ''}`)
      else if (state === 'active') fail(`${workflow.name} is ${workflow.state}; after pushing the reviewed YAML, run: gh workflow enable ${file} -R ${slug}`)
      else fail(`${workflow.name} is ${workflow.state}, ${SETTINGS} wants ${state}; run: gh workflow disable ${file} -R ${slug}, or drop it from ${SETTINGS}`)
    }
  } catch (e) {
    fail(`workflows are not readable (${e.message})`)
  }

  let actual = null
  try {
    actual = readPages(slug)
  } catch (e) {
    fail(`Pages is not enabled or not readable (${e.message}); enable it: gh api -X POST repos/${slug}/pages -f build_type=workflow`)
  }
  if (actual) {
    const errors = settingsCheck(actual, want, slug)
    errors.forEach(fail)
    if (!errors.length) ok(`Pages publishes ${actual.html_url} from GitHub Actions${actual.https_enforced ? ', HTTPS enforced' : ''}`)
    if (actual.https_certificate?.expires_at) ok(`the certificate of ${actual.cname} is ${actual.https_certificate.state}, valid until ${actual.https_certificate.expires_at}`)
    const site = expectedSite(want, slug)
    const smokeErrors = await smoke(site, 0)
    smokeErrors.forEach((e) => fail(`site: ${e}`))
    if (!smokeErrors.length) ok(`site ${site} serves the page built for it, its assets, icon, preview, changelog and 404`)
  }
  return report
}

async function main(mode, rest) {
  const opts = { _: [] }
  for (let i = 0; i < rest.length; i++) {
    if (rest[i] === '--retries') opts.retries = rest[++i]
    else if (rest[i] === '--port') opts.port = rest[++i]
    else opts._.push(rest[i])
  }
  switch (mode) {
    case 'pages': {
      const errors = pagesCheck(opts._[0])
      errors.forEach((e) => console.error(`pages: ${e}`))
      process.exit(errors.length ? 1 : 0)
    }
    case 'settings': {
      const slug = repoSlug()
      const errors = settingsCheck(readPages(slug), settings().pages, slug)
      errors.forEach((e) => console.error(`settings: ${e}`))
      if (!errors.length) console.log(`settings: Pages of ${slug} match ${SETTINGS}`)
      process.exit(errors.length ? 1 : 0)
    }
    case 'site-env': {
      const site = expectedSite(settings().pages, repoSlug())
      if (!site) throw new Error('cannot resolve the Pages URL')
      console.log(`SITE_URL=${site}`)
      console.log(`BASE_PATH=${new URL(site).pathname.replace(/\/$/, '')}`)
      break
    }
    case 'smoke': {
      if (!opts._[0]) throw new Error('usage: site.mjs smoke <site-url> [--retries <n>]')
      const errors = await smoke(opts._[0], Number(opts.retries ?? 20))
      errors.forEach((e) => console.error(`smoke: ${e}`))
      if (!errors.length) console.log(`smoke: ${slash(opts._[0])} serves the page built for it, its assets, icon, preview, changelog and 404`)
      process.exit(errors.length ? 1 : 0)
    }
    case 'serve': {
      const dir = resolve(opts._[0] ?? join(root(), 'docs/dist'))
      const port = Number(opts.port ?? 4173)
      if (!existsSync(join(dir, 'index.html'))) throw new Error(`${dir}: no index.html; build the site first (see docs/README.md)`)
      await serve(dir, port)
      console.log(`serve: ${dir} at http://localhost:${port}/ (Ctrl+C to stop)`)
      break
    }
    case 'doctor': {
      const report = await doctor()
      for (const [status, msg] of report) console.log(`${status.padEnd(6)} ${msg}`)
      process.exit(report.some(([s]) => s === 'fail') ? 1 : 0)
    }
    default:
      console.error('usage: site.mjs pages|settings|site-env|smoke|serve|doctor ...')
      process.exit(2)
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    await main(process.argv[2], process.argv.slice(3))
  } catch (e) {
    console.error(`site: ${e.message}`)
    process.exit(1)
  }
}
