import { inline } from '../notes.mjs'
import { basePath, repoUrl } from '../site.mjs'

function Spans({ text, spans = inline(text) }) {
  return spans.map((s, i) => {
    if (typeof s === 'string') return s
    if (s.code !== undefined) return <code key={i}>{s.code}</code>
    if (s.strong) return <b key={i}><Spans spans={s.strong} /></b>
    return <a key={i} href={s.link}><Spans spans={s.children} /></a>
  })
}

// One note as the release says it: the page owns the h1, so a note's ## is an h2.
export function Note({ blocks }) {
  return blocks.map((b, i) => {
    if (b.h) {
      const H = `h${Math.min(Math.max(b.level, 2), 4)}`
      return <H key={i}><Spans text={b.text} /></H>
    }
    if (b.ul) return <ul key={i}>{b.items.map((t, j) => <li key={j}><Spans text={t} /></li>)}</ul>
    if (b.code) return <pre key={i}><code>{b.text}</code></pre>
    return <p key={i}><Spans text={b.text} /></p>
  })
}

// The bar of the changelog pages: home, the list of releases, the repository.
export function Bar() {
  return (
    <>
      <a className="skip" href="#main">Skip to content</a>
      <nav className="nav" aria-label="Main">
        <a className="brand" href={`${basePath}/`} aria-label="harness, home">
          <span className="brand-mark" aria-hidden="true" />
          <span className="brand-word">harness</span>
          <span className="brand-tag">by LifeOS</span>
        </a>
        <ul className="nav-links nav-links-keep">
          <li><a href={`${basePath}/changelog/`}>Changelog</a></li>
        </ul>
        <a className="nav-gh" href={repoUrl}>GitHub</a>
      </nav>
    </>
  )
}

export function Footer() {
  return (
    <footer className="footer">
      <span><b>harness</b> · a thin harness for Claude Code and Codex</span>
      <span>MIT © 2026 <a href="https://github.com/lifeosm">LifeOS for Humans</a></span>
    </footer>
  )
}
