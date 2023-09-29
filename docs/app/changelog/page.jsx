import Starfield from '../../components/starfield'
import { Bar, Footer } from '../../components/note'
import { notes } from '../../notes.mjs'
import { basePath, siteUrl } from '../../site.mjs'

const description = 'What each harness release gives you, newest first.'

export const metadata = {
  title: 'Changelog · harness',
  description,
  alternates: { canonical: `${siteUrl}changelog/` },
  twitter: { card: 'summary_large_image', title: 'Changelog · harness', description, images: [`${siteUrl}thumb.png`] },
  openGraph: { title: 'Changelog · harness', description, url: `${siteUrl}changelog/`, siteName: 'harness.octolab.org', images: [{ url: `${siteUrl}thumb.png`, width: 1200, height: 630 }] },
}

export default function Changelog() {
  const all = notes()
  return (
    <>
      <Starfield />
      <div className="nebula" aria-hidden="true" />
      <Bar />
      <main id="main" className="changelog">
        <header className="changelog-head">
          <p className="eyebrow"><span className="eyebrow-dot" />CHANGELOG</p>
          <h1>Every release, in its own words.</h1>
          <p className="lead">{description} Each note is the GitHub release as published; upgrade with <code>brew upgrade octolab/tap/harness</code>.</p>
        </header>
        <ol className="releases">
          {all.map((n, i) => (
            <li key={n.tag}>
              <a className="release-entry" href={`${basePath}/changelog/${n.tag}/`}>
                <span className="release-label">{n.tag}{i === 0 ? ' · LATEST' : ''}</span>
                <h2>{n.slogan}</h2>
                {n.description && <p>{n.description}</p>}
                <span className="card-link">Read the release <span aria-hidden="true">→</span></span>
              </a>
            </li>
          ))}
        </ol>
      </main>
      <Footer />
    </>
  )
}
