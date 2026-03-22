import { Bar, Footer } from '../../components/note'
import Starfield from '../../components/starfield'
import { repoUrl, siteUrl } from '../../site.mjs'
import BrowserDemo from './browser-demo'

const title = 'Resume a session · harness'
const description = 'Pick up a conversation in Antigravity CLI, Codex or Claude Code. Search by project and verdict, find a delegated review and restore archived sessions.'
const url = `${siteUrl}resume/`

export const metadata = {
  title, description,
  alternates: { canonical: url },
  openGraph: { title, description, url, type: 'article', images: [`${siteUrl}thumb.png`] },
  twitter: { card: 'summary_large_image', title, description, images: [`${siteUrl}thumb.png`] },
}

export default function Resume() {
  return (
    <>
      <Starfield />
      <div className="nebula" aria-hidden="true" />
      <Bar />
      <main id="main" className="changelog">
        <article className="release">
          <header className="changelog-head">
            <p className="eyebrow"><span className="eyebrow-dot" />TERMINAL GUIDE · V0.4.1</p>
            <h1>Resume a <span className="release-tag">session.</span></h1>
            <p className="lead">Run <code>harness resume</code> from your project. Start with your own conversations across Antigravity CLI, Codex and Claude Code. Pick a row with ↑ and ↓, preview it with <kbd>o</kbd> and press Enter from the list to continue.</p>
          </header>
          <BrowserDemo />
          <div className="prose">
            <h2>Two sessions, one title</h2>
            <p>Press <kbd>o</kbd> to read the note and excerpts from the beginning and end of the conversation. Long turns can be truncated or missing. Scroll with j and k. Press Esc, move down a row and compare the replies. Use <kbd>i</kbd> for the session ID and directory.</p>
            <ol>
              <li>From the preview or list, press <kbd>n</kbd> and Ctrl+U. Type a title you’ll recognize and press Enter. Your name stays in the Logbook. The agent’s history stays untouched.</li>
              <li>Press <kbd>m</kbd> and choose success (s), failure (f) or work in progress (w). Press Enter. For failure, add an optional reason and press Enter again. Esc cancels the open dialog.</li>
              <li>If a filter hides the changed row, press <kbd>r</kbd> and search for the new name with <kbd>/</kbd>.</li>
            </ol>
            <p>A dash means there’s no note yet. The first save needs a verified local conversation. Naming it creates a work-in-progress note. Saving a new success or failure queues a summary and can send dialogue to your configured provider. Preview and rename alone stay local.</p>
            <p>For a nested task use <kbd>b</kbd> to select its parent. Repair an unreadable note (?) before editing. If a note changed, reopen the browser. If a session check fails, verify the account, directory and ID and close any active session before retrying.</p>
            <h2>Just looking?</h2>
            <p>Resume a session, read the last answer and exit normally. Even without another message, you can mark it on the way out. Enter keeps the current result. Esc skips the card without creating a note. This also works with the exact ID commands below. The fallback needs working hooks, an interactive terminal and a verified session. It skips ambiguous launches and extra agent arguments.</p>
            <h2>Start with one agent</h2>
            <pre><code>{`harness resume with codex
harness resume with agy
harness resume with claude`}</code></pre>
            <p>Only the named agent’s history loads at first. Remember doing the work in Claude after all? Press <kbd>f</kbd>, move down to Agent, choose <code>claude</code> with ← or → and press Enter. The browser loads that catalog on demand. Press <kbd>r</kbd> to clear the search and return to your starting filters.</p>
            <h2>Find last week’s unfinished work</h2>
            <ol>
              <li>Press <kbd>f</kbd>. Set Verdict to <code>wip</code> and Updated to 7 days. Enter closes the panel. A dash means there is no matching Logbook note. A question mark means harness couldn’t read the verdict.</li>
              <li>Press <kbd>/</kbd> and type <code>saved filters</code>. Both words must match. Titles, models, paths, project names and IDs are searchable. Enter finishes editing. Ctrl+U clears the query while editing.</li>
              <li>Try <kbd>p</kbd> if you were in another worktree. The default project is the nearest Git worktree or a more specific configured project. Outside both, the directory itself sets the scope.</li>
              <li>Inspect the saved path with <kbd>i</kbd>, then Esc to return. Enter from the list checks the exact session ID and resumes in its directory. Confirm a different project with <kbd>y</kbd>.</li>
            </ol>
            <h2>Who started the session?</h2>
            <p>Tab cycles from Personal to All origins, Agent work, Batch and Unknown. Interactive CLI sessions and tracked Antigravity roots usually count as personal. Agent work includes linked tasks and subagents. Batch covers recognized exec, headless and SDK runs. For older Antigravity sessions, harness looks for a matching conversation ID and workspace in local input history. Slash commands alone don’t count. If the evidence is missing or ambiguous, check Unknown.</p>
            <p>Open details with <kbd>i</kbd> to see the evidence. An agent using an interactive terminal can look like a person. Use Space to correct an independent session’s origin or go back to automatic detection. A reference in someone else’s note alone leaves a personal session resumable. For a nested task, press <kbd>b</kbd> in the list to select its known parent, even in another agent.</p>
            <h2>Archive and restore</h2>
            <p>Press <kbd>a</kbd> to put a session away. From Active, press <kbd>v</kbd> for Archived, choose a row and press <kbd>a</kbd> to restore it. Press <kbd>r</kbd> to see active sessions again. Archive and origin choices stay in local harness state. Notes and agent history stay intact.</p>
            <h2>Permission mode follows your choice</h2>
            <pre><code>{`harness resume --yolo
harness resume with --yolo codex`}</code></pre>
            <p>Place <code>--yolo</code> once, after the last verb. It requests a permission bypass even if you switch agents. Check the actual agent and directory before you press <kbd>y</kbd>. Esc returns to the list.</p>
            <h2>Already have an ID?</h2>
            <p>End a browser command at the agent name. For example, drop the last word from <code>harness resume with codex resume</code>. The browser supplies the session ID. Native flags, IDs and <code>--</code> after the name stop the command before it reads history.</p>
            <p>For direct access, paste the <code>session</code> command from your note in the project directory. Replace the placeholder below with the ID. Only <code>harness with</code> passes arguments through to the agent.</p>
            <pre><code>{`harness with codex resume <id>
harness with agy --conversation <id>
harness with claude --resume <id>`}</code></pre>
            <h2>When a session is missing</h2>
            <p>In Personal, the hidden count shows how many more sessions match your search and filters. Press <kbd>Tab</kbd> to reveal them, even while typing a search. If the list is empty, the browser breaks down those matches by origin.</p>
            <p>Check <kbd>?</kbd> for unloaded, partial or unavailable sources. Reset filters with <kbd>r</kbd>, then try All agents, All origins, other projects and the archive. A session needs local history. harness matches notes by agent and UUID. Unnamed Codex threads can show a short prompt preview marked with ›.</p>
            <p>Check your Codex account, Antigravity workspace metadata or Claude transcript directory. If a launch check fails, the selection stays put. Verify the saved path and finish any active Antigravity conversation or Claude background session before retrying. Esc cancels a check.</p>
            <p>A basic terminal (<code>TERM=dumb</code>) shows a numbered list of personal sessions in this project. Enter a number or leave it blank to cancel.</p>
            <p><a href={`${repoUrl}#back-to-a-session`}>See the full keyboard reference and catalog limits on GitHub</a></p>
          </div>
        </article>
      </main>
      <Footer />
    </>
  )
}
