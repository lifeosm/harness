// The release notes, docs/changelog/vX.Y.Z.md, read at build time for the
// changelog pages. A note is the GitHub release as written: frontmatter with
// title and description, then Markdown. Only the Markdown the notes use is
// understood (headings, paragraphs, lists, code blocks, `code`, **bold** and
// links); anything else stays plain text, never raw HTML.
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

// The site builds from docs/ (./Taskfile docs …), where the notes live.
const changelog = join(process.cwd(), 'changelog')
const TAG = /^v(\d+)\.(\d+)\.(\d+)$/

function frontmatter(text) {
  text = text.replace(/\r\n/g, '\n')
  const m = text.match(/^---\n([\s\S]*?)\n---\n/)
  if (!m) return [{}, text]
  const meta = {}
  for (const line of m[1].split('\n')) {
    const kv = line.match(/^(\w+):\s*(.*)$/)
    if (!kv) continue
    let v = kv[2].trim()
    if (v.startsWith('"') && v.endsWith('"')) v = JSON.parse(v)
    meta[kv[1]] = v
  }
  return [meta, text.slice(m[0].length)]
}

// Blocks: { h, level, text } | { p, text } | { ul, items: [text] } | { code, text }.
// A wrapped line continues its paragraph or list item, as in GitHub's Markdown.
export function parse(md) {
  md = md.replace(/\r\n/g, '\n')
  const blocks = []
  let cur = null
  const end = () => { cur = null }
  const lines = md.split('\n')
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]
    if (/^```\S*\s*$/.test(line)) {
      const body = []
      while (++i < lines.length && !/^```\s*$/.test(lines[i])) body.push(lines[i])
      blocks.push({ code: true, text: body.join('\n') })
      end()
      continue
    }
    if (!line.trim()) { end(); continue }
    const h = line.match(/^(#{1,6})\s+(.*)$/)
    if (h) { blocks.push({ h: true, level: h[1].length, text: h[2].trim() }); end(); continue }
    const li = line.match(/^-\s+(.*)$/)
    if (li) {
      if (!cur?.ul) { cur = { ul: true, items: [] }; blocks.push(cur) }
      cur.items.push(li[1])
      continue
    }
    if (cur?.ul) { cur.items[cur.items.length - 1] += ' ' + line.trim(); continue }
    if (cur?.p) { cur.text += ' ' + line.trim(); continue }
    cur = { p: true, text: line.trim() }
    blocks.push(cur)
  }
  return blocks
}

// Inline spans: { code } | { strong: [spans] } | { link, children: [spans] } | string.
export function inline(text) {
  const out = []
  const re = /`([^`]+)`|\*\*(.+?)\*\*|\[([^\]]+)\]\(([^)\s]+)\)/g
  let last = 0
  for (const m of text.matchAll(re)) {
    if (m.index > last) out.push(text.slice(last, m.index))
    if (m[1] !== undefined) out.push({ code: m[1] })
    else if (m[2] !== undefined) out.push({ strong: inline(m[2]) })
    else out.push({ link: m[4], children: inline(m[3]) })
    last = m.index + m[0].length
  }
  if (last < text.length) out.push(text.slice(last))
  return out
}

function semver(tag) {
  return tag.match(TAG).slice(1).map(Number)
}

// Every note, the newest first. The title "vX.Y.Z — Slogan." gives the slogan.
export function notes(dir = changelog) {
  return readdirSync(dir)
    .map((f) => f.replace(/\.md$/, ''))
    .filter((tag) => TAG.test(tag))
    .sort((a, b) => {
      const [x, y] = [semver(a), semver(b)]
      return y[0] - x[0] || y[1] - x[1] || y[2] - x[2]
    })
    .map((tag) => {
      const [meta, body] = frontmatter(readFileSync(join(dir, `${tag}.md`), 'utf8'))
      const blocks = parse(body)
      // The page shows the title itself; the note's own h1 repeats it.
      if (blocks[0]?.h && blocks[0].level === 1) blocks.shift()
      const title = meta.title || tag
      const slogan = title.replace(new RegExp(`^${tag.replace(/\./g, '\\.')}\\s*[—-]\\s*`), '')
      return { tag, title, slogan, description: meta.description || '', blocks }
    })
}

export function latest(dir = changelog) {
  return notes(dir)[0]
}

// The version the site describes: the newest note, which the release commit adds.
export const version = latest().tag
