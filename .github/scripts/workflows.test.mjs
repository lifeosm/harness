import assert from 'node:assert/strict'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const github = join(dirname(fileURLToPath(import.meta.url)), '..')
const dir = (name) => (existsSync(join(github, name)) ? readdirSync(join(github, name), { withFileTypes: true }) : [])
const files = [
  ...dir('workflows').filter((f) => f.isFile() && /\.ya?ml$/.test(f.name)).map((f) => join(github, 'workflows', f.name)),
  ...dir('actions').filter((d) => d.isDirectory())
    .flatMap((d) => ['action.yml', 'action.yaml'].map((f) => join(github, 'actions', d.name, f))).filter((f) => existsSync(f)),
]

// Every external action runs at the commit of its release, so a moved tag
// cannot change what builds and deploys the site. Dependabot updates the SHA
// and its comment together.
test('every external action is pinned by full commit SHA, with its tag in a comment', () => {
  const loose = []
  for (const file of files) {
    for (const [i, line] of readFileSync(file, 'utf8').split('\n').entries()) {
      // `uses: x`, and anywhere in a flow mapping: `- { name: y, uses: x }`
      const m = /(?:^\s*(?:-\s*)?|[{,]\s*)uses:\s*([^\s,}]+)([^,}]*)/.exec(line)
      if (!m || m[1].startsWith('./')) continue
      if (!/^[\w.-]+\/[\w./-]+@[0-9a-f]{40}$/.test(m[1]) || !/^\s+# v\d+\.\d+\.\d+$/.test(m[2])) loose.push(`${file.slice(github.length - 7)}:${i + 1}: ${line.trim()}`)
    }
  }
  assert.deepEqual(loose, [])
})

const workflow = (name) => readFileSync(join(github, 'workflows', name + '.yml'), 'utf8')
const cd = workflow('cd')
const hub = workflow('cd.hub')
const doctor = workflow('doctor')
const ci = workflow('ci')

test('only a tag push can publish from cd, after the authenticated doctor', () => {
  assert.match(cd, /preflight:\n    if: github.event_name == 'push'\n    uses: .\/.github\/workflows\/doctor.yml/)
  assert.match(cd, /needs\.preflight\.result == 'success'/)
  assert.match(cd, /args: .*github\.event_name == 'push'.*steps\.note\.outputs\.body-file.*--snapshot --clean --skip=publish/)
  assert.match(cd, /RELEASE_TITLE: \$\{\{ steps\.note\.outputs\.title \}\}/)
  assert.match(cd, /needs\.release\.result == 'success' && github\.event_name == 'push' && !contains\(github\.ref_name, '-'\)/)
  assert.match(cd, /uses: .\/.github\/workflows\/cd\.hub\.yml/)
  assert.match(doctor, /workflow_call:/)
  assert.match(doctor, /owner: octolab\s+repositories: homebrew-tap/)
  assert.match(doctor, /owner: octolab\s+repositories: install/)
  assert.match(doctor, /owner: octolab\s+repositories: changelog/)
  assert.match(doctor, /owner: octopot\s+repositories: kamil\.samigullin\.info/)
  assert.match(doctor, /gh api --paginate[\s\S]*repos\/\$catalog\/actions\/organization-variables\?per_page=100/)
  assert.match(doctor, /check_admission octolab\/homebrew-tap PUB_BREW "\$BREW_TOKEN"/)
  assert.match(doctor, /check_admission octolab\/install PUB_INSTALL "\$INSTALL_TOKEN"/)
  assert.match(doctor, /check_admission octolab\/changelog PUB_CHANGELOG "\$CHANGELOG_TOKEN"/)
  assert.match(doctor, /check_admission octopot\/kamil\.samigullin\.info PUB_CHANGELOG "\$PERSONAL_TOKEN"/)
  assert.match(doctor, /check_ownership octolab\/homebrew-tap harness "\$BREW_TOKEN"/)
  assert.match(doctor, /check_ownership octolab\/install harness "\$INSTALL_TOKEN"/)
  assert.match(doctor, /check_ownership octolab\/changelog harness "\$CHANGELOG_TOKEN"/)
  assert.match(doctor, /check_ownership octopot\/kamil\.samigullin\.info harness "\$PERSONAL_TOKEN"/)
  assert.match(doctor, /stale\)\s+printf '::error title=%s::/)
  assert.doesNotMatch(doctor, /octomation\/brew-action@/)
  assert.doesNotMatch(ci, /OCTOLAB_RELEASER/)
})

test('the same action checks, links and publishes each channel', () => {
  for (const channel of ['brew', 'changelog', 'install']) {
    const uses = new RegExp('uses: (octomation/' + channel + '-action@[a-f0-9]{40}).*\\n        with:\\n((?:          .+\\n)+)', 'g')
    const steps = [ci, doctor, cd, hub].flatMap((text) => [...text.matchAll(uses)])
    assert.equal(new Set(steps.map((m) => m[1])).size, 1, channel)
    assert.deepEqual(
      steps.map((m) => m[2].match(/command: (\w+)/)?.[1]),
      channel === 'changelog' ? ['check', 'check', 'link', 'publish'] : ['check', 'link', 'publish'],
    )
    for (const [, , inputs] of steps) {
      if (channel === 'brew') {
        assert.match(inputs, /name: harness/)
        if (inputs.includes('command: check')) {
          assert.match(inputs, /event-file: \$\{\{ github\.event_path \}\}/)
          assert.doesNotMatch(inputs, /catalog-repository:|^\s*token:/m)
        } else {
          assert.match(inputs, /catalog-repository: octolab\/homebrew-tap/)
          assert.match(inputs, /formula: dist\/homebrew\/Formula\/harness\.rb/)
        }
      } else if (channel === 'install') {
        assert.match(inputs, /version-command: harness --version/)
        if (inputs.includes('command: check')) {
          assert.match(inputs, /event-file: \$\{\{ github\.event_path \}\}/)
          assert.doesNotMatch(inputs, /catalog-repository:|^\s*token:|^\s*tag:|^\s*dry-run:|^\s*links:|^\s*link-file:|^\s*repository:|^\s*dist:/m)
        } else {
          assert.match(inputs, /catalog-repository: octolab\/install/)
        }
      } else {
        assert.match(inputs, /note: docs\/changelog\/\{tag\}\.md/)
        assert.match(inputs, /notes-url: https:\/\/harness\.octolab\.org\/changelog\/\{tag\}\//)
        if (inputs.includes('command: check')) {
          assert.match(inputs, /event-file: \$\{\{ github\.event_path \}\}/)
          assert.doesNotMatch(inputs, /catalog-repository:|^\s*token:|^\s*dry-run:|^\s*links:|^\s*link-file:/m)
        } else {
          assert.match(inputs, /catalog-repository: /)
        }
      }
      if (inputs.includes('command: publish')) assert.match(inputs, /links: \$\{\{ needs\.links\.outputs\.links \}\}/)
    }
  }
  assert.match(hub, /fail-fast: false/)
  assert.match(hub, /owner: octolab, repo: changelog/)
  assert.match(hub, /owner: octopot, repo: kamil\.samigullin\.info/)
})
