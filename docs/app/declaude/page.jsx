import { Bar, Footer } from '../../components/note'
import Starfield from '../../components/starfield'
import { basePath, siteUrl } from '../../site.mjs'

const title = 'Time to declaude · harness'
const description = 'Why harness recommends Antigravity CLI and Codex, what Anthropic disclosed, and how to keep using Claude Code.'
const url = `${siteUrl}declaude/`

export const metadata = {
  title, description,
  alternates: { canonical: url },
  openGraph: { title, description, url, type: 'article', images: [`${siteUrl}thumb.png`] },
  twitter: { card: 'summary_large_image', title, description, images: [`${siteUrl}thumb.png`] },
}

export default function Declaude() {
  return (
    <>
      <Starfield />
      <div className="nebula" aria-hidden="true" />
      <Bar />
      <main id="main" className="changelog">
        <article className="release">
          <header className="changelog-head">
            <p className="eyebrow"><span className="eyebrow-dot" />PROJECT POSITION · DECEMBER 2026</p>
            <h1>Time to <span className="release-tag">declaude.</span></h1>
          </header>
          <div className="prose">
            <p>We recommend <a href={`${basePath}/#engines`}>Antigravity CLI and Codex</a>. Claude Code still works with harness. Here’s why we changed our recommendation.</p>
            <h2>What we expect from Anthropic</h2>
            <p>Anthropic built Claude in part on <a href="https://www-cdn.anthropic.com/files/4zrzovbb/website/037f06850df7fbe871e206dad004c3db5fd50340.pdf#page=10">material from the public web</a>. A company that draws on humanity’s shared knowledge owes people a clear account of what it collects and when it limits their work. We believe Anthropic has abused its position and at times treated users and their work unethically.</p>
            <h2>Research restrictions</h2>
            <p>In its <a href="https://www.anthropic.com/news/expanding-safeguards-ai-research">December 18 statement</a>, Anthropic acknowledged that a June safeguard weakened some answers without telling the people affected. It also described slowing improvements in public models’ ability to assist with LLM research and announced a block on pretraining research starting with the next Opus. Anthropic cited safety and exempted its internal research models.</p>
            <p>Researchers need to know when a tool limits an answer. We also object to giving the provider’s own researchers access that others lack. <a href="https://x.com/ylecun/status/2134295429923676256">Yann LeCun’s reply</a> inspired the name of this page. <a href="https://github.com/the-shop/mitnc">MIT + No Capture</a> offers another response to unequal access. The harness license remains MIT.</p>
            <h2>Device reports in Claude Desktop</h2>
            <p>From December 15 to 27, an anti-fraud test sent Anthropic device reports that included hashed identifiers, security settings and VPN or proxy status. In <a href="https://support.claude.com/en/articles/19289096-removing-a-fraud-prevention-test-from-claude">its account of Umber Finch</a>, Anthropic said the code allowed broader access than the test needed, the test had stopped and it was deleting the data.</p>
            <p><b>The test affected a subset of personal Claude Desktop accounts. It excluded Claude Code in the terminal.</b> Anthropic says it did not read chats, documents or typed text. We think users should know before software sends such a report.</p>
            <h2>Using harness</h2>
            <p>Run <code>harness with codex</code> or try <code>harness with agy</code> in the source build. Check each agent’s data policies for your work. This recommendation makes no claim that one provider offers stronger privacy.</p>
            <p>For Claude Code compatibility, use <code>harness with claude</code> as before. The source build prints one warning to stderr and continues without a prompt. Your existing notes and resume commands still work. Set <code>tag = false</code> under <code>[claude]</code> to turn off verdict tags.</p>
          </div>
        </article>
      </main>
      <Footer />
    </>
  )
}
