import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { DESCRIPTION_MAX, SLOGAN_MAX, announcement, cargoVersion, check, hubsArgs, lockVersion, parseNote, settings } from './release.mjs'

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
  assert.match(check('v0.1.0', files({ 'docs/changelog/v0.1.0.md': 'no frontmatter' })).join('\n'), /no title/)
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
  for (const tag of ['v0.1.0', 'v0.1.1', 'v0.2.0', 'v0.2.1', 'v0.2.2']) {
    assert.deepEqual(announcement(readFileSync(join(root, `docs/changelog/${tag}.md`), 'utf8'), tag), [], tag)
  }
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

test('hubs takes --tag <tag> and --fix, nothing else', () => {
  assert.deepEqual(hubsArgs([]), {})
  assert.deepEqual(hubsArgs(['--tag', 'v0.2.3', '--fix']), { tag: 'v0.2.3', fix: true })
  assert.equal(hubsArgs(['--tag']), null)
  assert.equal(hubsArgs(['--tag', '--fix']), null)
  assert.equal(hubsArgs(['v0.2.3']), null)
})

const script = fileURLToPath(new URL('release.mjs', import.meta.url))
const root = fileURLToPath(new URL('../../', import.meta.url))

// The cd.yml of a project that publishes to all four hubs: harness publishes
// to the tap only, the other jobs prove the reading. The tap gets the Formula
// GoReleaser leaves in dist/homebrew.
const HUB_CD = `jobs:
  brew:
    steps:
      - name: Publish the Formula to the tap
        uses: octomation/brew-action@v0.3.0
        with:
          token: \${{ steps.tap.outputs.token }}
          formula: dist/homebrew/Formula/harness.rb
  skill:
    steps:
      - uses: octomation/skills-action@v0.3.0 # the plugin
        with:
          tool: harness
          token: \${{ steps.catalog.outputs.token }}
  vanity:
    steps:
      - name: Checkout the repository
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with: { persist-credentials: false }
      - name: Publish the module to go.octolab.org
        uses: octomation/vanity-action@v0.2.0
        with: { token: "\${{ steps.catalog.outputs.token }}", packages: all }
  install:
    steps:
      - uses: octomation/install-action@v0.2.0
        with:
          token: \${{ steps.catalog.outputs.token }}
          dist: dist
`

// A local GitHub API answers the organization variables each hub shares; the
// token of the request must be the one of that hub.
async function hubsFixture(fn) {
  const cwd = mkdtempSync(join(tmpdir(), 'harness-hubs-'))
  const shared = {}
  const seen = []
  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://x')
    seen.push(`${req.headers.authorization} ${url.pathname}`)
    const hub = url.pathname.match(/^\/repos\/([^/]+\/[^/]+)\/actions\/organization-variables$/)?.[1]
    const answer = hub && shared[hub]
    if (answer === 'limited') { res.writeHead(403, { 'x-ratelimit-remaining': '0' }); return res.end('{}') }
    if (typeof answer === 'number') { res.writeHead(answer); return res.end('{}') }
    if (!answer || req.headers.authorization !== `Bearer token-${hub.split('/')[1]}`) { res.writeHead(404); return res.end('{}') }
    res.writeHead(200, { 'content-type': 'application/json' })
    const offset = (Number(url.searchParams.get('page')) - 1) * 30
    res.end(JSON.stringify({ total_count: answer.length, variables: answer.slice(offset, offset + 30) }))
  })
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  // a fake gh: the token in gh-token, the organization variables in
  // org-variables.json; never the owner's real one
  const bin = join(cwd, 'bin')
  mkdirSync(bin)
  writeFileSync(join(bin, 'gh'), `#!/usr/bin/env node
const fs = require('fs')
const [, , a, b] = process.argv
const at = (f) => require('path').join(${JSON.stringify(cwd)}, f)
if (a === 'auth' && b === 'token' && fs.existsSync(at('gh-token'))) { process.stdout.write(fs.readFileSync(at('gh-token'))); process.exit(0) }
if (a === 'api' && b === 'repos/lifeosm/harness') { process.stdout.write('1475521890'); process.exit(0) }
const prefix = 'orgs/octolab/actions/variables/'
const name = a === 'api' && b.startsWith(prefix) ? b.slice(prefix.length) : null
const vars = fs.existsSync(at('org-variables.json')) ? JSON.parse(fs.readFileSync(at('org-variables.json'), 'utf8')) : {}
if (name && name in vars) { process.stdout.write(JSON.stringify({ name, value: vars[name] })); process.exit(0) }
process.stderr.write('gh: Not Found (HTTP 404)'); process.exit(1)
`)
  chmodSync(join(bin, 'gh'), 0o755)
  const env = {
    ...process.env, GITHUB_REPOSITORY: 'lifeosm/harness', GITHUB_REPOSITORY_ID: '1475521890', GITHUB_ACTIONS: 'true',
    GITHUB_API_URL: `http://127.0.0.1:${server.address().port}`, PATH: `${bin}:${process.env.PATH}`,
    HUB_TOKEN_TAP: 'token-homebrew-tap', HUB_TOKEN_SKILLS: 'token-skills', HUB_TOKEN_VANITY: 'token-vanity', HUB_TOKEN_INSTALL: 'token-install',
  }
  const run = (args, extra = {}) => new Promise((done) => {
    const child = spawn(process.execPath, [script, ...args], { cwd, env: { ...env, ...extra } })
    let stdout = ''
    let stderr = ''
    child.stdout.on('data', (chunk) => { stdout += chunk })
    child.stderr.on('data', (chunk) => { stderr += chunk })
    child.on('close', (status) => done({ status, stdout, stderr }))
  })
  mkdirSync(join(cwd, '.github/workflows'), { recursive: true })
  writeFileSync(join(cwd, '.github/workflows/cd.yml'), HUB_CD)
  copyFileSync(join(root, '.github/card.json'), join(cwd, '.github/card.json'))
  mkdirSync(join(cwd, 'docs/public'), { recursive: true })
  for (const file of ['icon.svg', 'thumb.png']) copyFileSync(join(root, 'docs/public', file), join(cwd, 'docs/public', file))
  try {
    await fn({ cwd, run, shared, seen })
  } finally {
    server.close()
    rmSync(cwd, { recursive: true, force: true })
  }
}

const brew = (value) => [{ name: 'PUB_BREW', value }]
const BREW = brew('{"1475521890":"lifeosm/harness"}')
const PUB = [{ name: 'PUB_HARNESS', value: 'harness=lifeosm/harness' }]

test('hubs finds the hubs of cd.yml and checks the admission of each with its token', () => hubsFixture(async ({ cwd, run, shared, seen }) => {
  Object.assign(shared, { 'octolab/homebrew-tap': BREW, 'octolab/skills': PUB, 'octolab/vanity': PUB, 'octolab/install': PUB })
  const ok = await run(['hubs'])
  assert.equal(ok.status, 0, ok.stderr)
  assert.equal(ok.stderr, '')
  assert.match(ok.stdout, /homebrew-tap admits lifeosm\/harness by ID 1475521890/)
  for (const hub of ['skills', 'vanity', 'install']) {
    assert.match(ok.stdout, new RegExp(`hubs: octolab/${hub} admits harness=lifeosm/harness \\(PUB_HARNESS\\)`))
    assert.ok(seen.includes(`Bearer token-${hub} /repos/octolab/${hub}/actions/organization-variables`), hub)
  }

  // a refusal names the variable and both calls; --fix prints only the calls
  shared['octolab/skills'] = []
  shared['octolab/install'] = [{ name: 'PUB_OTHER', value: 'harness=someone/else' }]
  const refused = await run(['hubs'])
  assert.equal(refused.status, 1)
  assert.match(refused.stderr, /::error title=Hubs::octolab\/skills does not admit harness=lifeosm\/harness/)
  assert.match(refused.stderr, /gh api -X POST orgs\/octolab\/actions\/variables -f name=PUB_HARNESS/)
  assert.match(refused.stderr, /octolab\/install does not admit/)
  assert.match(refused.stderr, /hubs --fix prints the calls; run them only with the owner's OK/)
  // a prerelease publishes to no hub: a refusal only warns there
  const rc = await run(['hubs', '--tag', 'v9.9.9-rc1'])
  assert.equal(rc.status, 0, rc.stderr)
  assert.match(rc.stderr, /::warning title=Hubs::octolab\/skills does not admit harness=lifeosm\/harness\..* v9\.9\.9-rc1 is a prerelease and publishes to no hub/)
  assert.doesNotMatch(rc.stderr, /::error/)
  assert.equal((await run(['hubs', '--tag', 'v9.9.9'])).status, 1)
  // --fix prints only the calls, after reading the variable with the owner's
  // gh: create it when it is absent, only open it when it holds this pair,
  // take a free name when it holds another pair
  const fix = async (variables) => {
    writeFileSync(join(cwd, 'org-variables.json'), JSON.stringify(variables))
    const result = await run(['hubs', '--fix'])
    assert.equal(result.status, 0, result.stderr)
    return result.stdout.trim().split('\n')
  }
  const post = (name) => `gh api -X POST orgs/octolab/actions/variables -f name=${name} -f value=harness=lifeosm/harness -f visibility=selected`
  const put = (name, hub) => `gh api -X PUT orgs/octolab/actions/variables/${name}/repositories/$(gh api repos/octolab/${hub} -q .id)`
  assert.deepEqual(await fix({}), [post('PUB_HARNESS'), put('PUB_HARNESS', 'skills'), put('PUB_HARNESS', 'install')])
  assert.deepEqual(await fix({ PUB_HARNESS: 'Harness=lifeosm/Harness' }), [put('PUB_HARNESS', 'skills'), put('PUB_HARNESS', 'install')])
  assert.deepEqual(await fix({ PUB_HARNESS: 'harness=someone/else' }),
    [post('PUB_HARNESS__LIFEOSM'), put('PUB_HARNESS__LIFEOSM', 'skills'), put('PUB_HARNESS__LIFEOSM', 'install')])
  assert.deepEqual(await fix({ PUB_HARNESS: 'harness=someone/else', PUB_HARNESS__LIFEOSM: 'harness=lifeosm/harness' }),
    [put('PUB_HARNESS__LIFEOSM', 'skills'), put('PUB_HARNESS__LIFEOSM', 'install')])
  assert.deepEqual(await fix({ PUB_HARNESS: 'harness=someone/else', PUB_HARNESS__LIFEOSM: 'harness=lifeosm/fork' }),
    [post('PUB_HARNESS__LIFEOSM_2'), put('PUB_HARNESS__LIFEOSM_2', 'skills'), put('PUB_HARNESS__LIFEOSM_2', 'install')])

  // a token that cannot read the gate fails a stable tag with the reason and
  // only warns on a prerelease; an outage or a missing token is a warning
  Object.assign(shared, { 'octolab/homebrew-tap': 403, 'octolab/install': 500, 'octolab/skills': PUB })
  const forbidden = await run(['hubs', '--tag', 'v9.9.9'], { HUB_TOKEN_SKILLS: '' })
  assert.equal(forbidden.status, 1)
  assert.match(forbidden.stderr, /::error title=Hubs::octolab\/homebrew-tap: the token cannot read the organization variables shared with the hub \(403\)\. Grant the App the repository permission Variables: read/)
  assert.match(forbidden.stderr, /::warning title=Hubs::octolab\/install: GET \/repos\/octolab\/install\/actions\/organization-variables\?per_page=30&page=1: HTTP 500; octomation\/install-action@v0\.2\.0 checks the admission again/)
  assert.match(forbidden.stderr, /::warning title=Hubs::octolab\/skills: no token: HUB_TOKEN_SKILLS is empty/)
  const forbiddenRc = await run(['hubs', '--tag', 'v9.9.9-rc1'], { HUB_TOKEN_SKILLS: '' })
  assert.equal(forbiddenRc.status, 0, forbiddenRc.stderr)
  assert.match(forbiddenRc.stderr, /::warning title=Hubs::octolab\/homebrew-tap: the token cannot read .* v9\.9\.9-rc1 is a prerelease and publishes to no hub/)
  shared['octolab/homebrew-tap'] = 429
  const unverified = await run(['hubs'], { HUB_TOKEN_SKILLS: '' })
  assert.equal(unverified.status, 0, unverified.stderr)
  assert.doesNotMatch(unverified.stderr, /::error/)
  assert.match(unverified.stderr, /octolab\/homebrew-tap: .*HTTP 429; octomation\/brew-action@v0\.3\.0 checks the admission again/)
  assert.equal((await run(['hubs', '--fix'])).stdout, '')

  // the names: inputs, the Formula file, the repository name; a computed name
  // and a module outside go.octolab.org are not asked
  shared['octolab/homebrew-tap'] = BREW
  writeFileSync(join(cwd, '.github/workflows/cd.yml'), HUB_CD
    .replace('dist/homebrew/Formula/harness.rb', 'dist/homebrew/Casks/sushi.rb')
    .replace('tool: harness', 'tool: ${{ inputs.tool }}')
    .replace('dist: dist', 'dist: dist\n          catalog-repository: octolab/install-staging'))
  writeFileSync(join(cwd, 'go.mod'), 'module github.com/lifeosm/harness\n')
  shared['octolab/install-staging'] = []
  const names = await run(['hubs'], { HUB_TOKEN_INSTALL: 'token-install-staging' })
  assert.equal(names.status, 1)
  assert.match(names.stdout, /octolab\/homebrew-tap admits lifeosm\/harness by ID 1475521890 \(PUB_BREW\)/)
  assert.match(names.stderr, /octolab\/skills: \.github\/workflows\/cd\.yml:\d+ computes the name/)
  assert.match(names.stdout, /octolab\/vanity: github\.com\/lifeosm\/harness is outside go\.octolab\.org/)
  assert.match(names.stderr, /octolab\/install-staging does not admit harness=lifeosm\/harness/)
}))

test('hubs asks with the local gh outside Actions and checks the card', () => hubsFixture(async ({ cwd, run, shared, seen }) => {
  Object.assign(shared, { 'octolab/homebrew-tap': BREW, 'octolab/skills': PUB, 'octolab/vanity': PUB, 'octolab/install': PUB })
  writeFileSync(join(cwd, 'gh-token'), 'token-skills\n')
  const local = await run(['hubs'], { GITHUB_ACTIONS: '', HUB_TOKEN_TAP: '', HUB_TOKEN_SKILLS: '', HUB_TOKEN_VANITY: '', HUB_TOKEN_INSTALL: '' })
  assert.equal(local.status, 0, local.stderr)
  assert.match(local.stdout, /octolab\/skills admits harness=lifeosm\/harness/)
  assert.match(local.stderr, /hubs: warning: octolab\/homebrew-tap: the organization variables are not readable \(404\); octomation\/brew-action@v0\.3\.0 checks/)
  assert.ok(seen.includes('Bearer token-skills /repos/octolab/install/actions/organization-variables'))

  const card = join(cwd, '.github/card.json')
  writeFileSync(card, JSON.stringify({ ...JSON.parse(readFileSync(card, 'utf8')), kind: 'daemon', og: 'docs/public/missing.png' }))
  const broken = await run(['hubs'])
  assert.equal(broken.status, 1)
  assert.match(broken.stderr, /::error title=Hubs::\.github\/card\.json: kind must be one of/)
  assert.match(broken.stderr, /og docs\/public\/missing\.png does not exist/)
  rmSync(card)
  const none = await run(['hubs'])
  assert.equal(none.status, 0)
  assert.match(none.stderr, /::warning title=Hubs::\.github\/card\.json: no manifest/)
  writeFileSync(join(cwd, '.github/workflows/cd.yml'), 'jobs: {}\n')
  assert.equal((await run(['hubs'])).stdout, 'hubs: .github/workflows/cd.yml publishes to no hub\n')
}))

test('the release and doctor use the repository ID shared with the tap', () => hubsFixture(async ({ cwd, run, shared, seen }) => {
  const cd = readFileSync(join(root, '.github/workflows/cd.yml'), 'utf8')
  const publish = cd.match(/uses: octomation\/brew-action@[^\n]+\n        with:\n(?:          .*\n)+/)?.[0]
  assert.ok(publish)
  assert.match(publish, /catalog-repository: octolab\/homebrew-tap\n/)
  assert.match(publish, /tag: \$\{\{ github.ref_name \}\}/)
  writeFileSync(join(cwd, '.github/workflows/cd.yml'), cd)
  const tap = 'octolab/homebrew-tap'
  shared[tap] = BREW
  const ok = await run(['hubs', '--tag', 'v0.2.3'])
  assert.equal(ok.status, 0, ok.stderr)
  assert.equal(ok.stderr, '')
  assert.equal(ok.stdout, 'hubs: octolab/homebrew-tap admits lifeosm/harness by ID 1475521890 (PUB_BREW)\n')
  assert.deepEqual(seen, ['Bearer token-homebrew-tap /repos/octolab/homebrew-tap/actions/organization-variables'])
  assert.equal((await run(['hubs', '--fix'])).stdout, '')

  writeFileSync(join(cwd, 'gh-token'), 'token-homebrew-tap\n')
  const local = await run(['hubs'], { GITHUB_ACTIONS: '', GITHUB_REPOSITORY_ID: '', HUB_TOKEN_TAP: '' })
  assert.equal(local.stdout, ok.stdout)
  assert.equal(local.stderr, '')

  shared[tap] = Array(30).fill(PUB[0]).concat(BREW)
  assert.equal((await run(['hubs'])).stdout, ok.stdout)
  shared[tap] = 'limited'
  const limited = await run(['hubs'])
  assert.equal(limited.status, 0)
  assert.match(limited.stderr, /::warning .*HTTP 403/)
  shared[tap] = brew('{"1475521890":"former/name"}')
  const moved = await run(['hubs'])
  assert.equal(moved.status, 0)
  assert.match(moved.stderr, /previous name/)
  shared[tap] = brew('{"42":"lifeosm/harness"}')
  assert.equal((await run(['hubs'])).status, 1)
  assert.equal((await run(['hubs', '--tag', 'v1.0.0-rc1'])).status, 0)
  shared[tap] = PUB
  assert.equal((await run(['hubs'])).status, 1)

  for (const bad of ['private-data', '[]', '{"harness":1475521890}', '{"1475521890":"lifeosm/harness","2":"private-data"}']) {
    shared[tap] = brew(bad)
    const result = await run(['hubs'])
    assert.equal(result.status, 1)
    assert.match(result.stderr, /PUB_BREW/)
    assert.doesNotMatch(result.stderr, /private-data/)
  }
}))

test('tap fixes preserve the registry and distinguish membership from sharing', () => hubsFixture(async ({ cwd, run, shared }) => {
  copyFileSync(join(root, '.github/workflows/cd.yml'), join(cwd, '.github/workflows/cd.yml'))
  const tap = 'octolab/homebrew-tap'
  const fix = async (variables) => {
    writeFileSync(join(cwd, 'org-variables.json'), JSON.stringify(variables))
    const result = await run(['hubs', '--fix'])
    assert.equal(result.status, 0, result.stderr)
    return result.stdout
  }
  shared[tap] = []
  assert.match(await fix({}), /HTTP 404.*gh variable set PUB_BREW --org octolab --visibility selected --repos homebrew-tap/)
  assert.equal(await fix({ PUB_BREW: BREW[0].value }), 'gh api -X PUT orgs/octolab/actions/variables/PUB_BREW/repositories/$(gh api repos/octolab/homebrew-tap -q .id)\n')
  shared[tap] = brew('{"1":"other/project"}')
  const patch = await fix({ PUB_BREW: shared[tap][0].value })
  assert.match(patch, /gh variable get PUB_BREW.*\. \+ .*gh api -X PATCH orgs\/octolab\/actions\/variables\/PUB_BREW/)
  assert.doesNotMatch(patch, /PUT|POST|PUB_HARNESS/)
  assert.equal(await fix({ PUB_BREW: 'broken' }), '')
}))
