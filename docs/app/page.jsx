import Effects from '../components/effects'
import Loop from '../components/loop'
import Orbit from '../components/orbit'
import Starfield from '../components/starfield'
import Terminal from '../components/terminal'
import { chain, engines, phases, principles, problems, record, signals } from '../content.mjs'
import { latest, version } from '../notes.mjs'
import { basePath, repoUrl } from '../site.mjs'

// A heading that decodes from noise when it scrolls in. The real text keeps
// its place in the layout and in the accessibility tree; the noise is drawn
// over it, so the page does not jump while it decodes.
function Title({ as: Tag = 'h2', id, children }) {
  return (
    <Tag id={id} className="title">
      <span className="title-text">{children}</span>
      <span className="title-noise" aria-hidden="true" data-scramble>{children}</span>
    </Tag>
  )
}

function Section({ id, eyebrow, title, lead, children, className = '' }) {
  return (
    <section id={id} className={`section ${className}`} aria-labelledby={`${id}-title`} data-idle>
      <header className="section-head" data-reveal>
        <p className="eyebrow"><span className="eyebrow-dot" />{eyebrow}</p>
        <Title id={`${id}-title`}>{title}</Title>
        {lead && <p className="lead">{lead}</p>}
      </header>
      {children}
    </section>
  )
}

function Github() {
  return (
    <svg viewBox="0 0 16 16" width="18" height="18" aria-hidden="true">
      <path fill="currentColor" d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z" />
    </svg>
  )
}

export default function Home() {
  const release = latest()
  return (
    <>
      <Starfield />
      <div className="nebula" aria-hidden="true" />
      <div className="glow" aria-hidden="true" />
      <div className="scanlines" aria-hidden="true" />
      <div className="progress" aria-hidden="true" />
      <Effects />

      <a className="skip" href="#main">Skip to content</a>
      <nav className="nav" aria-label="Main">
        <a className="brand" href="#top" aria-label="harness, back to top">
          <span className="brand-mark" aria-hidden="true" />
          <span className="brand-word">harness</span>
          <span className="brand-tag">by LifeOS</span>
        </a>
        <ul className="nav-links">
          <li><a href="#loop">Loop</a></li>
          <li><a href="#thin">Design</a></li>
          <li><a href="#flight">Roadmap</a></li>
          <li><a href="#chain">LifeOS</a></li>
          <li><a href={`${basePath}/changelog/`}>Changelog</a></li>
        </ul>
        <a className="nav-gh" href={repoUrl} aria-label="harness on GitHub"><Github /><span aria-hidden="true">GitHub</span></a>
      </nav>

      <main id="main">
        <section id="top" className="hero" aria-labelledby="hero-title" data-idle>
          <div className="hero-copy">
            <a className="status-chip" href={`${basePath}/changelog/${release.tag}/`} title={`${release.title} Read the release.`}><span className="blink" />{release.tag} · MARK SESSIONS, KEEP NOTES</a>
            <h1 id="hero-title" className="hero-title">
              <span className="glitch" data-text="Agents that learn">Agents that learn</span>
              <span className="hero-accent">from your real work.</span>
            </h1>
            <p className="hero-lead">
              <b>harness</b> is a thin layer around <b className="c-agy">Antigravity</b> and <b className="c-codex">Codex</b>.
              Mark a session when you leave the terminal. Your Logbook keeps the verdict, the reason and the command to pick up where you left off.
            </p>
            <div className="hero-cta">
              <a className="btn btn-primary" href="#loop"><span>See the loop</span></a>
              <a className="btn btn-ghost" href={repoUrl}><Github /><span>Follow on GitHub</span></a>
            </div>
            <p className="hero-install"><code>brew install octolab/tap/harness</code></p>
            <p className="fine"><a href="#engines">Set up Antigravity CLI or Codex</a> with {version}.</p>
            <dl className="hero-stats">
              <div><dt>verdicts</dt><dd>3</dd></div>
              <div><dt>hooks per CLI</dt><dd>3</dd></div>
              <div><dt>logs rewritten</dt><dd>0</dd></div>
            </dl>
          </div>
          <div className="hero-visual">
            <Orbit />
          </div>
          <div className="grid-floor" aria-hidden="true" />
        </section>

        <div className="ticker" aria-hidden="true" data-idle>
          <div className="ticker-track">
            {[...signals, ...signals].map((s, i) => <span key={i}>{s}</span>)}
          </div>
        </div>

        <Section id="signal" eyebrow="SIGNAL LOST" title="Your agents can't tell what worked." lead="A transcript records the conversation. Only you know whether the fix worked, the tests ran or the task still needs attention.">
          <div className="cards">
            {problems.map((p, i) => (
              <article key={p.code} className="card card-problem" data-reveal style={{ '--d': `${i * 90}ms` }}>
                <p className="card-code">{p.code}</p>
                <h3>{p.title}</h3>
                <p>{p.text}</p>
              </article>
            ))}
          </div>
        </Section>

        <Section id="loop" eyebrow="THE LOOP" title="Practice in. Improvement out." lead="Five stages, run on your own sessions. The link that session viewers and reflection tools leave open is the middle one: from a verdict, to its cause, to a change you can measure.">
          <div data-reveal><Loop /></div>
        </Section>

        <Section id="record" eyebrow="ONE SESSION, ONE RECORD" title="A verdict you can query." lead="One verdict, given by you: success, failure or wip, with a line on why it failed. The note keeps what a later review needs: the threads, the rules, the commit.">
          <div className="record-grid">
            <div data-reveal>
            <article className="holo" data-tilt>
              <div className="holo-sheen" aria-hidden="true" />
              <p className="holo-head"><span>SESSION RECORD</span><span className="holo-id">#0042</span></p>
              <dl className="holo-rows">
                {record.map(([k, v]) => (
                  <div key={k} className={`holo-row holo-${k}`}><dt>{k}</dt><dd>{v}</dd></div>
                ))}
              </dl>
              <div className="holo-scale" aria-hidden="true">
                <span>result</span><b className="ok">success</b><b className="on">failure</b><b>wip</b>
              </div>
            </article>
            </div>
            <div data-reveal style={{ '--d': '120ms' }}>
              <Terminal version={version} />
              <p className="fine">Sample Antigravity CLI sessions with harness {version}.</p>
            </div>
          </div>
        </Section>

        <Section id="thin" eyebrow="THIN BY DESIGN" title="Keep your workflow." lead="Start the agent from your terminal. Work as usual and give your verdict when you finish.">
          <div className="principles">
            {principles.map((p, i) => (
              <article key={p.title} className="principle" data-reveal style={{ '--d': `${(i % 3) * 80}ms` }}>
                <span className="principle-n">{String(i + 1).padStart(2, '0')}</span>
                <h3>{p.title}</h3>
                <p>{p.text}</p>
              </article>
            ))}
          </div>
        </Section>

        <Section id="engines" eyebrow="QUICK START" title="One harness for both." lead={<>Sign in to your agent and run <code>harness init</code> once. Upgrading to {version}? Run <code>harness hooks install</code> to add Antigravity CLI.</>}>
          <div className="engines">
            {engines.map((e) => (
              <article key={e.key} className={`engine engine-${e.key}`} data-reveal>
                <div className="engine-planet" aria-hidden="true" />
                <h3>{e.name}</h3>
                <dl>
                  {e.rows.map(([k, v]) => (
                    <div key={k}><dt>{k}</dt><dd><code>{v}</code></dd></div>
                  ))}
                </dl>
              </article>
            ))}
            <div className="engine-knot" aria-hidden="true"><span /></div>
          </div>
          <p className="fine">Forgot which agent you used? Run <code>harness resume</code> to search all three, preview replies and record a verdict. <a href={`${basePath}/resume/`}>Explore the session browser</a>.</p>
          <p className="fine">Changing agents? <a href={`${basePath}/declaude/`}>Time to declaude</a> explains our recommendation and compatibility support.</p>
        </Section>

        <Section id="flight" eyebrow="FLIGHT PLAN" title="Seven burns to self-improvement." lead="Each phase is useful on its own, so data starts to pile up long before there is anything to look at.">
          <ol className="flight">
            {phases.map((p, i) => (
              <li key={p.n} className={`burn${p.state === 'now' ? ' now' : ''}`} data-reveal style={{ '--d': `${i * 70}ms` }}>
                <span className="burn-n">{p.n}</span>
                <div>
                  <h3>{p.title}{p.state === 'now' && <em>now</em>}</h3>
                  <p>{p.text}</p>
                </div>
              </li>
            ))}
          </ol>
        </Section>

        <Section id="chain" eyebrow="PART OF LIFEOS" title="Links of one chain." lead="harness is not alone. Agents that are your colleagues need somewhere to work with you, and a way to get better at it.">
          <div className="chain">
            <svg className="chain-rings" viewBox="0 0 600 220" aria-hidden="true">
              <defs>
                <linearGradient id="chain-a" x1="0" x2="1"><stop offset="0" stopColor="#d4ff3a" /><stop offset="1" stopColor="#00f0ff" /></linearGradient>
                <linearGradient id="chain-b" x1="0" x2="1"><stop offset="0" stopColor="#00f0ff" /><stop offset="1" stopColor="#7b5cff" /></linearGradient>
                <linearGradient id="chain-c" x1="0" x2="1"><stop offset="0" stopColor="#7b5cff" /><stop offset="1" stopColor="#ff2bd6" /></linearGradient>
              </defs>
              <ellipse cx="150" cy="110" rx="118" ry="70" stroke="url(#chain-a)" className="link link-a" />
              <ellipse cx="300" cy="110" rx="118" ry="70" stroke="url(#chain-b)" className="link link-b" />
              <ellipse cx="450" cy="110" rx="118" ry="70" stroke="url(#chain-c)" className="link link-c" />
            </svg>
            <div className="chain-cards">
              {chain.map((c, i) => (
                <article key={c.key} className={`chain-card chain-${c.key}`} data-reveal style={{ '--d': `${i * 110}ms` }}>
                  <h3><a href={c.href}>{c.name}</a></h3>
                  <p>{c.text}</p>
                </article>
              ))}
            </div>
          </div>
        </Section>

        <section className="final" aria-labelledby="final-title" data-idle>
          <div className="final-inner" data-reveal>
            <Title id="final-title">Built in the open.</Title>
            <p>harness is built in public. {version} marks sessions and keeps notes; watch the repository for causes and reviews, or open an issue with the lesson your agents keep getting wrong.</p>
            <div className="hero-cta">
              <a className="btn btn-primary" href={repoUrl}><Github /><span>Watch lifeosm/harness</span></a>
              <a className="btn btn-ghost" href={`${repoUrl}/issues/new`}><span>Share a lesson</span></a>
            </div>
          </div>
        </section>
      </main>

      <footer className="footer">
        <span><b>harness</b> · a thin harness for Antigravity and Codex</span>
        <span>MIT © 2026 <a href="https://github.com/lifeosm">LifeOS for Humans</a></span>
      </footer>
    </>
  )
}
