import { Chakra_Petch, JetBrains_Mono, Space_Grotesk } from 'next/font/google'
import { version } from '../notes.mjs'
import { basePath, siteUrl } from '../site.mjs'
import './globals.css'

const display = Chakra_Petch({ subsets: ['latin'], weight: ['500', '700'], variable: '--font-display', display: 'swap' })
const body = Space_Grotesk({ subsets: ['latin'], weight: ['400', '500', '700'], variable: '--font-body', display: 'swap' })
const mono = JetBrains_Mono({ subsets: ['latin'], weight: ['400', '700'], variable: '--font-mono', display: 'swap' })

const title = 'harness — agents that learn from your real work'
const description = `A thin harness for Claude Code and Codex: ${version} gives every session your verdict and keeps it as a note; causes and better rules, skills and prompts come next. Part of LifeOS.`

export const metadata = {
  title,
  description,
  metadataBase: new URL(siteUrl),
  alternates: { canonical: siteUrl },
  icons: { icon: `${basePath}/icon.svg` },
  openGraph: {
    title,
    description,
    url: siteUrl,
    siteName: 'harness.octolab.org',
    type: 'website',
    images: [{ url: `${siteUrl}thumb.png`, width: 1200, height: 630, alt: 'harness — agents that learn from your real work' }],
  },
  twitter: { card: 'summary_large_image', title, description, images: [`${siteUrl}thumb.png`] },
}

export const viewport = { themeColor: '#04020c', colorScheme: 'dark' }

export default function RootLayout({ children }) {
  return (
    // The inline script marks the page as scripted before its first paint, so
    // content revealed on scroll is hidden from the start instead of flashing.
    // If the bundle has not taken over in 4 s (blocked, failed), it unmarks the
    // page again, so nothing stays hidden.
    <html lang="en" className={`${display.variable} ${body.variable} ${mono.variable}`} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: "document.documentElement.classList.add('js');setTimeout(function(){if(!window.__harnessEffects)document.documentElement.classList.remove('js')},4000)" }} />
      </head>
      <body>{children}</body>
    </html>
  )
}
