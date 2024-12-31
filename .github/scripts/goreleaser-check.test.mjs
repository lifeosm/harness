import { test } from 'node:test'
import assert from 'node:assert/strict'
import { acceptedBrewsDeprecation, checkBrews, homebrewEntry } from './goreleaser-check.mjs'

const output = `  • DEPRECATED:  brews  should not be used anymore
  • .goreleaser.yml error=configuration is valid, but uses deprecated properties
  ⨯ check failed error=1 out of 1 configuration file(s) have issues`

test('accepts the deliberate brews deprecation only', () => {
  assert.equal(acceptedBrewsDeprecation(2, output), true)
  assert.equal(acceptedBrewsDeprecation(1, output), false)
  assert.equal(acceptedBrewsDeprecation(null, output), false)
  assert.equal(acceptedBrewsDeprecation(2, output.replace('brews ', 'archives.format ')), false)
  assert.equal(acceptedBrewsDeprecation(2, output + '\nDEPRECATED: another setting'), false)
  assert.equal(acceptedBrewsDeprecation(2, 'yaml: unknown field'), false)
  assert.equal(acceptedBrewsDeprecation(2, output.replace('configuration is valid,', 'configuration is invalid,')), false)
})

const brews = `version: 2

project_name: harness

brews:
  - name: harness
    ids: [harness]
    skip_upload: true # the brew job publishes it
    directory: Formula
    repository:
      owner: octolab
      name: homebrew-tap

builds:
  - id: harness
`
const cd = `jobs:
  brew:
    steps:
      - uses: octomation/brew-action@v0.3.0
        with:
          token: \${{ steps.tap.outputs.token }}
          formula: dist/homebrew/Formula/harness.rb
`

test('reads the Homebrew entry with the defaults of GoReleaser', () => {
  assert.deepEqual(homebrewEntry(brews), { section: 'brews', name: 'harness', directory: 'Formula', skipUpload: 'true', token: false })
  const legacy = brews.replace('skip_upload: true # the brew job publishes it', 'skip_upload: auto').replace('name: homebrew-tap', 'name: homebrew-tap\n      token: "{{ .Env.HOMEBREW_TAP_TOKEN }}"')
  assert.deepEqual(homebrewEntry(legacy), { section: 'brews', name: 'harness', directory: 'Formula', skipUpload: 'auto', token: true })
  assert.deepEqual(homebrewEntry('project_name: sushi\nhomebrew_casks:\n  - skip_upload: true\n'), { section: 'homebrew_casks', name: 'sushi', directory: 'Casks', skipUpload: 'true', token: false })
  assert.equal(homebrewEntry('builds:\n  - id: x\n'), null)
})

test('once brew-action publishes, GoReleaser only writes the file it reads', () => {
  assert.deepEqual(checkBrews({ goreleaser: brews, cd }), [])
  assert.deepEqual(checkBrews({ goreleaser: brews.replace('skip_upload: true', 'skip_upload: auto'), cd: 'jobs: {}\n' }), [], 'GoReleaser still pushes')
  const errors = checkBrews({ goreleaser: brews.replace('skip_upload: true', 'skip_upload: auto').replace('name: homebrew-tap', 'name: homebrew-tap\n      token: "{{ .Env.HOMEBREW_TAP_TOKEN }}"'), cd })
  assert.match(errors[0], /brews skip_upload is auto; set it to true/)
  assert.match(errors[1], /brews repository\.token is set; remove it/)
  assert.match(checkBrews({ goreleaser: brews.replace('directory: Formula', 'directory: Casks'), cd })[0],
    /brew-action reads dist\/homebrew\/Formula\/harness\.rb, GoReleaser writes dist\/homebrew\/Casks\/harness\.rb/)
  assert.match(checkBrews({ goreleaser: 'version: 2\n', cd })[0], /no brews or homebrew_casks entry/)
})

test('this repository keeps the Formula for the brew job', () => {
  assert.deepEqual(checkBrews(), [])
  const wrongPublish = cd + cd.replace('harness.rb', 'other.rb')
  assert.match(checkBrews({ goreleaser: brews, cd: wrongPublish })[0], /other.rb/)
})
