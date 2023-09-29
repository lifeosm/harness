import Starfield from '../../../components/starfield'
import { Bar, Footer, Note } from '../../../components/note'
import { notes } from '../../../notes.mjs'
import { basePath, repoUrl, siteUrl } from '../../../site.mjs'

// Only the notes there are: any other tag is the site's 404.
export const dynamicParams = false

export function generateStaticParams() {
  return notes().map((n) => ({ tag: n.tag }))
}

function find(tag) {
  return notes().find((n) => n.tag === tag)
}

export async function generateMetadata({ params }) {
  const n = find((await params).tag)
  const url = `${siteUrl}changelog/${n.tag}/`
  return {
    title: `${n.title} · harness`,
    description: n.description,
    alternates: { canonical: url },
    twitter: { card: 'summary_large_image', title: n.title, description: n.description, images: [`${siteUrl}thumb.png`] },
    openGraph: { title: n.title, description: n.description, url, type: 'article', siteName: 'harness.octolab.org', images: [{ url: `${siteUrl}thumb.png`, width: 1200, height: 630 }] },
  }
}

export default async function Release({ params }) {
  const { tag } = await params
  const all = notes()
  const i = all.findIndex((n) => n.tag === tag)
  const n = all[i]
  const newer = all[i - 1]
  const older = all[i + 1]
  return (
    <>
      <Starfield />
      <div className="nebula" aria-hidden="true" />
      <Bar />
      <main id="main" className="changelog">
        <article className="release">
          <header className="changelog-head">
            <p className="eyebrow"><span className="eyebrow-dot" /><a href={`${basePath}/changelog/`}>CHANGELOG</a> / {n.tag}{i === 0 ? ' · LATEST' : ''}</p>
            <h1><span className="release-tag">{n.tag}</span> {n.slogan}</h1>
          </header>
          <div className="prose"><Note blocks={n.blocks} /></div>
          <p className="fine">On GitHub: <a href={`${repoUrl}/releases/tag/${n.tag}`}>{n.tag}</a>.</p>
        </article>
        <nav className="release-pager" aria-label="Releases">
          {older ? <a href={`${basePath}/changelog/${older.tag}/`}>← {older.tag}</a> : <span />}
          {newer ? <a href={`${basePath}/changelog/${newer.tag}/`}>{newer.tag} →</a> : <span />}
        </nav>
      </main>
      <Footer />
    </>
  )
}
