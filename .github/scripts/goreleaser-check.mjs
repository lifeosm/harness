import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

// GoReleaser v2.18.2 generates a Formula, and its service block, only through
// brews, but check exits 2 for it. Accept only this deliberate exception, never
// arbitrary validation failures.
export function acceptedBrewsDeprecation(status, output) {
  const plain = output.replace(/\x1b\[[0-9;]*m/g, '')
  const warnings = plain.split('\n').filter(line => line.includes('DEPRECATED:'))
  return status === 2
    && plain.includes('configuration is valid, but uses deprecated properties')
    && warnings.length === 1
    && /DEPRECATED:\s+brews\s+should not be used anymore/.test(warnings[0])
    && /error=1 out of 1 configuration file\(s\) have issues/.test(plain)
}

export function checkGoreleaser(env = process.env) {
  const result = spawnSync('goreleaser', ['check', '.goreleaser.yml'], {
    encoding: 'utf8', env,
  })
  if (result.error) throw result.error
  const output = (result.stdout || '') + (result.stderr || '')
  const accepted = acceptedBrewsDeprecation(result.status, output)
  return { ok: result.status === 0 || accepted, accepted, output }
}

const read = (file) => (existsSync(file) ? readFileSync(file, 'utf8') : null)
const scalar = (v) => v.replace(/\s+#.*$/, '').trim().replace(/^(["'])(.*)\1$/, '$2')

// The first entry of brews or homebrew_casks in .goreleaser.yml, read by
// indentation: its name, directory and skip_upload with GoReleaser's
// defaults, and whether its repository block hands GoReleaser a token.
export function homebrewEntry(text) {
  const lines = text.split(/\r?\n/)
  const start = lines.findIndex((l) => /^(brews|homebrew_casks):\s*(#.*)?$/.test(l))
  if (start < 0) return null
  const section = lines[start].split(':')[0]
  const first = lines.findIndex((l, i) => i > start && /^\s+-\s/.test(l))
  if (first < 0 || lines.slice(start + 1, first).some((l) => /^\S/.test(l))) return null
  const dash = lines[first].indexOf('-')
  const col = dash + 2
  const depth = (l) => l.length - l.trimStart().length
  const entry = [' '.repeat(col) + lines[first].slice(dash + 1).trimStart()]
  for (const l of lines.slice(first + 1)) {
    if (/^\S/.test(l) || (/^\s*-\s/.test(l) && depth(l) <= dash)) break
    entry.push(l)
  }
  const at = (k) => entry.findIndex((l) => depth(l) === col && l.trimStart().startsWith(`${k}:`))
  const value = (k) => (at(k) < 0 ? undefined : scalar(entry[at(k)].trimStart().slice(k.length + 1)))
  let token = false
  if (at('repository') >= 0) {
    for (const l of entry.slice(at('repository') + 1)) {
      if (l.trim() && depth(l) <= col) break
      if (/^\s+token:/.test(l)) token = true
    }
  }
  const project = lines.find((l) => /^project_name:/.test(l))
  return {
    section,
    name: value('name') ?? (project ? scalar(project.slice('project_name:'.length)) : undefined),
    directory: value('directory') ?? (section === 'homebrew_casks' ? 'Casks' : ''),
    skipUpload: value('skip_upload'),
    token,
  }
}

// Once octomation/brew-action publishes the Formula or the Cask, GoReleaser
// only writes it to dist/homebrew: skip_upload is true, no token reaches it,
// and the file brew-action reads is the one GoReleaser writes.
export function checkBrews({ goreleaser = read('.goreleaser.yml'), cd = read('.github/workflows/cd.hub.yml') } = {}) {
  if (!/uses:\s*['"]?octomation\/brew-action@/.test(cd ?? '')) return []
  const entry = homebrewEntry(goreleaser ?? '')
  if (!entry) return ['.goreleaser.yml: no brews or homebrew_casks entry, but cd.hub.yml runs octomation/brew-action; GoReleaser must write the file it publishes']
  const errors = []
  if (entry.skipUpload !== 'true') {
    errors.push(`.goreleaser.yml: ${entry.section} skip_upload is ${entry.skipUpload ?? 'unset'}; set it to true: the brew job of cd.hub.yml publishes the file with octomation/brew-action`)
  }
  if (entry.token) errors.push(`.goreleaser.yml: ${entry.section} repository.token is set; remove it: GoReleaser no longer writes to the tap`)
  if (entry.name && !entry.name.includes('{{')) {
    const file = ['dist/homebrew', entry.directory, `${entry.name}.rb`].filter(Boolean).join('/')
    const inputs = [...cd.matchAll(/^\s+[\w-]+:\s*['"]?(dist\/homebrew\/\S+?\.rb)['"]?\s*$/gm)].map((m) => m[1])
    if (!inputs.length || inputs.some((input) => input !== file)) {
      errors.push(`.github/workflows/cd.hub.yml: octomation/brew-action reads ${inputs.join(', ') || 'no dist/homebrew/*.rb'}, GoReleaser writes ${file}; make the input name that file`)
    }
  }
  return errors
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const result = checkGoreleaser()
  process.stdout.write(result.output)
  if (result.accepted) console.log('Accepted: brews is required for the Formula.')
  const brews = checkBrews()
  brews.forEach((e) => console.error(e))
  process.exitCode = result.ok && !brews.length ? 0 : 1
}
