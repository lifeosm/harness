import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { expectedSite, pageErrors, pagesCheck, resolvePath, serve, settingsCheck } from './site.mjs'

const pages = { cname: 'harness.octolab.org', https_enforced: true, build_type: 'workflow' }

test('the expected site follows the custom domain, or the default one', () => {
  assert.equal(expectedSite(pages, 'lifeosm/harness'), 'https://harness.octolab.org/')
  assert.equal(expectedSite(null, 'LifeOSM/harness'), 'https://lifeosm.github.io/harness/')
  assert.equal(expectedSite(null, 'lifeosm/lifeosm.github.io'), 'https://lifeosm.github.io/')
})

test('the Pages URL must match settings.json', () => {
  assert.deepEqual(pagesCheck('https://harness.octolab.org', pages, 'lifeosm/harness'), [])
  assert.match(pagesCheck('https://lifeosm.github.io/harness/', pages, 'lifeosm/harness')[0], /expects https:\/\/harness\.octolab\.org\//)
  assert.match(pagesCheck('', pages, 'lifeosm/harness')[0], /no Pages base URL/)
})

test('Pages settings: source, domain and HTTPS enforcement', () => {
  assert.deepEqual(settingsCheck({ ...pages }, pages, 'o/r'), [])
  const errors = settingsCheck({ build_type: 'legacy', cname: null, https_enforced: false }, pages, 'o/r')
  assert.equal(errors.length, 3)
  assert.match(errors[1], /rebuild: gh workflow run cd\.docs\.yml/)
  assert.match(errors[2], /HTTPS enforcement is off/)
  assert.deepEqual(settingsCheck({ build_type: 'legacy' }, null, 'o/r'), [])
})

test('the page must be built for the site it is served on', () => {
  const site = 'https://harness.octolab.org/'
  const page = (href) => `<link rel="canonical" href="${href}"/><h1 id="hero-title">x</h1>`
  assert.deepEqual(pageErrors(page(site), site), [])
  assert.match(pageErrors(page('http://localhost:3000/'), site)[0], /canonical is http:\/\/localhost:3000\/; SITE_URL is stale/)
  assert.match(pageErrors('<h1 id="hero-title">x</h1>', site)[0], /no canonical link/)
  assert.match(pageErrors(`<link rel="canonical" href="${site}"/>`, site)[0], /no hero/)
})

function site() {
  const dir = mkdtempSync(join(tmpdir(), 'harness-pages-'))
  mkdirSync(join(dir, '_next'))
  writeFileSync(join(dir, 'index.html'), '<html>home</html>')
  writeFileSync(join(dir, '404.html'), '<html>missing</html>')
  writeFileSync(join(dir, 'icon.svg'), '<svg/>')
  return dir
}

test('the local server answers paths as GitHub Pages does', () => {
  const dir = site()
  assert.deepEqual(resolvePath(dir, '/'), { status: 200, file: join(dir, 'index.html') })
  assert.deepEqual(resolvePath(dir, '/icon.svg'), { status: 200, file: join(dir, 'icon.svg') })
  assert.deepEqual(resolvePath(dir, '/_next'), { status: 301, location: '/_next/' })
  assert.deepEqual(resolvePath(dir, '/_next/'), { status: 404, file: join(dir, '404.html') })
  assert.deepEqual(resolvePath(dir, '/index'), { status: 200, file: join(dir, 'index.html') })
  assert.deepEqual(resolvePath(dir, '/nope/'), { status: 404, file: join(dir, '404.html') })
  assert.equal(resolvePath(dir, '/%2e%2e/%2e%2e/etc/passwd').status, 404)
  assert.equal(resolvePath(dir, '/%E0%A4%A').status, 400)
})

test('the local server serves files with their types and the 404 page', async () => {
  const dir = site()
  const server = await serve(dir, 0)
  const { port } = server.address()
  try {
    const icon = await fetch(`http://127.0.0.1:${port}/icon.svg`)
    assert.equal(icon.status, 200)
    assert.equal(icon.headers.get('content-type'), 'image/svg+xml')
    const missing = await fetch(`http://127.0.0.1:${port}/nope`)
    assert.equal(missing.status, 404)
    assert.equal(await missing.text(), '<html>missing</html>')
  } finally {
    server.close()
  }
})
