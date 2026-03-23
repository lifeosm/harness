# 🪢 harness

A thin harness for Antigravity CLI and Codex. Mark each session as success, failure or work in progress. Your Logbook keeps the verdict, a note and the command to resume the conversation.

**[v0.5.0 — Review sessions in place.](https://harness.octolab.org/changelog/v0.5.0/)** If you are upgrading from v0.2.x, run `harness hooks install` once to add Antigravity CLI. [Claude Code compatibility](#claude-code-compatibility) includes existing notes and resume commands.

harness is part of [LifeOS](https://github.com/lifeosm). Its sibling [AgentOS](https://github.com/lifeosm/agentos) is in early design.

## The idea in one loop

1. **Work** — start Antigravity CLI or Codex through `harness with`; harness
   listens through their own hooks.
2. **Mark** — when the agent exits, you give the session `success`,
   `failure` or `wip`; an unmarked session stays `wip`.
3. **Trace** (planned) — a cause turns a mark into a lesson: a missing or ignored rule,
   a weak prompt, a skill, a vague spec, the limit of the model.
4. **Tune** (planned) — a weekly review proposes changes to `GEMINI.md`, `AGENTS.md`,
   skills or prompts; you approve each one.
5. **Measure** (planned) — the success rate shows whether a change helped.

harness reads transcripts without changing them. For summaries, it sends the dialogue, verdict and optional reason to your configured OpenAI or Anthropic API.

## Quick start

Sign in to Antigravity CLI (`agy`) or Codex. On macOS, install harness with Homebrew or build it from this checkout with `cargo install --path .`.

```sh
brew install octolab/tap/harness
harness init
harness key set openai  # for summaries
harness with agy        # or harness with codex
harness resume          # return to a session in this project
```

## Antigravity CLI

`harness with agy` runs a local session with `--no-server` so its hooks see only that launch’s token. Local print mode works too. An explicit `--server` keeps the shared server and opts out of launch tracking. Remote, hub and unrecognized commands receive no token or extra permissions. Agent management commands such as `agy server start` run as given.

If you see `--yolo left out`, the warning explains which check failed. harness waits up to three seconds for `agy --help`. If it times out, try `agy --help` directly, then repeat the launch. An unverified launch keeps your original arguments and receives no tracking token.

The [global hook file](https://antigravity.google/docs/hooks/?tab=cli) at `~/.gemini/config/hooks.json` holds a named `harness` definition. Its `SessionStart` and `PreInvocation` handlers identify new and resumed conversations. A completed `Stop` writes `agy-<id>.md`. A subagent joins its root’s threads. An interrupted first turn leaves no empty note. Reinstalling preserves an explicit `"enabled": false`. Check the definition with `harness hooks status`.

Only CLI logs matching the conversation ID under `~/.gemini/antigravity-cli/brain/` qualify. The summary reader takes explicit user requests and completed model replies. It skips hidden thinking, tool records and settings. If the log is missing, restore it at the recorded path before retrying `harness summarize agy-<id>`. The CLI hook supplies the model but no version, so `cli` can be null. Rule hashes cover candidate workspace and global [rule files](https://antigravity.google/docs/rules/?tab=cli), without deciding which triggers fired.

## Using the launcher

- `harness with agy|codex|claude [args]` runs the agent with a token by default.
  After the agent exits, harness asks for the result in a card in the same
  terminal: `success`, `failure` (with an optional why) or `wip`; Enter
  keeps the verdict the session has, `wip` when it is new, and Esc skips
  the question. Then it shows the summary being written. The options of
  harness go before the agent; everything after it is the agent's,
  `--help` included.
- `harness with codex` runs an interactive session (no subcommand, a
  prompt, `resume`, `fork`) with `--no-daemon`: outside Codex's shared
  background server, in the TUI's own process, where the hooks see the
  launch. Codex 0.172 runs every interactive session it can in that server,
  and the hooks of a session there never see the token: v0.2.1 lost those
  sessions. For the sessions harness starts, this turns off what the server
  gives: a task left running after you exit, `/rc`, `codex queue`, MCP
  connections shared with other sessions, and probably the live view of the
  thread from the Codex apps (not checked). Every other Codex session keeps
  the server. `[codex] shared_server = true` keeps it for harness too, and
  such a session is not recorded. harness reads the subcommands from
  `codex --help` and adds nothing to another subcommand (`exec`, `queue`,
  …), to `--remote`, to an invocation it cannot read, or to a Codex without
  the flag; if Codex may then have run the session in its server, the line
  below says so. `/new` in that TUI starts a new root, with its own note and
  card, as `/clear` does in Claude Code.
- A launch that linked no session says why, in one line, when local files
  tell: `HARNESS=off`, the shared Codex server (the key or `--remote`),
  hooks missing or out of date (`harness hooks install`), a Codex hook never
  trusted or turned off (`/hooks`), or an invocation harness could not add
  `--no-daemon` to. A Codex launch that ends before the first turn has no
  session and says nothing.
- `harness with --yolo agy|codex|claude [args]` runs the agent without its
  safety checks: local Antigravity CLI and Claude Code with `--dangerously-skip-permissions` (no
  permission prompts), Codex with
  `--dangerously-bypass-approvals-and-sandbox` (no approvals and no
  sandbox: commands run with your rights). Use it only where something else
  contains the agent. For Codex it applies to the TUI, `exec` and
  `review`; when the arguments already choose the approvals (`-a`,
  `--approve-for-me`), `--remote` is given, the command runs no session
  (`codex queue`), or harness cannot tell the command, it leaves the flag
  out and says so.
- On the first finished turn the root session gets a note in
  `<Logbook>/1. Stream/<agent>-<session-id>.md`. Subagents and nested
  `claude -p` or `codex exec` runs go to its `threads`.
- The frontmatter holds `uid`, `title`, `project`, `session` (the command
  that resumes it), `result` and `harness`, the version that created the
  note; everything else is in a `json` block with the schema
  `harness/session@1`.
- A session marked `success` or `failure` gets a title and its sections
  (about, decisions, agreements, open questions) from one model: OpenAI
  Responses (`gpt-6-luna`, `store: false`) or Anthropic. A failed summary is
  retried by `harness summarize --pending` and after the next
  `harness with` when another attempt may fix it (the network, a busy
  provider, the deadline); `harness summarize <id>` retries any. The
  headings, and so the language, of the sections come from the Sparkle
  template `4. Resources/Assets/Templates/Content/Session.md` in the
  Logbook; English by default.
- `harness mark <result> [session]` and `harness wip` work without the
  launcher; `harness hooks uninstall` removes the hooks.
- `harness init` and `harness hooks install` put one handler into
  `SessionStart`, `Stop` and `SubagentStart` in Codex and Claude Code. Antigravity uses the three events above. Run again, they
  update it where it stands, so no hook moves: Codex keys the trust of a hook
  by its place and its definition, and keeps the trust you gave the hooks of
  other tools and an unchanged harness hook; a changed command is asked
  about again in `/hooks`. A file that already says the same is not
  written. Before a write the old file is
  copied to `~/.local/state/harness/backups/<file>.<time>`, a copy per
  write; a settings file that is a symlink, as a dotfiles manager makes,
  stays one, and every file keeps its mode. The output says what each step
  did, and its Next lists only what is left: a key to store, hooks that are
  missing or out of date, and `/hooks` in Codex when its hooks changed.

The settings live in `~/.config/harness/config.toml`; `track_all = true`
also tracks interactive CLI sessions started without `harness with`. `HARNESS=off`
in the environment turns every hook off.

## Claude Code compatibility

Use `harness with claude` and existing resume commands as before. harness prints one [Time to declaude](https://harness.octolab.org/declaude/) warning to stderr before launch, including print mode. Help and version queries stay quiet. No confirmation is required.

See your verdicts in `harness resume`. As of v0.4.0, harness leaves existing Claude tags alone. The `harness tag` command and the card’s `t` shortcut are gone. Old configs with `[claude] tag` still load and the setting is ignored.

## The data block

Everything harness knows about a session, beyond the six frontmatter
fields, is one `json` block at the end of the note, with the schema
`harness/session@1`. v0.2 changed the contract of this block under the same
schema version, on purpose: harness has one reader so far, and the notes of
v0.1 were adapted once, by hand; harness does not convert a note of v0.1.

`harness: "0.3.0"` in the frontmatter is the version that created the note,
set once, for information: harness never reads it back, and `schema` alone
tells the shape of the block. It is always quoted, so Obsidian and Dataview
take it as text (and sort it as text: `"0.10.0"` before `"0.9.0"`). Which harness wrote the current summary is told by `summary` itself:
its `prompt`, `input.extractor` and contract change when the way a summary
is made changes.

| Field | What |
| --- | --- |
| `agent`, `cli`, `model` | The agent, its version and the last model, from the transcript |
| `cwd`, `head`, `rules` | Where the session ran, the commit, and the rule files the agent could load, as `sha256:` hashes |
| `threads` | Subagents and nested sessions |
| `title` | Where the title harness set came from, `session` or `summary`, and its `value`; a title that differs from it is yours |
| `transcript` | The transcript, read only |
| `started_at`, `marked_at`, `marked_by`, `why` | When the session started and was marked, by whom, and the reason of a failure |
| `summary` | How the summary was made, below; `null` before the first one |
| `requests` | How many summaries were asked for; a worker writes only the answer to the latest |

`summary`:

| Field | What |
| --- | --- |
| `provider`, `model`, `effort` | Who wrote it; `effort` is OpenAI's and `null` for Anthropic |
| `prompt` | `source` of the instructions, their `sha256`, and the `contract` of the answer, `session-summary@1` |
| `headings` | The four headings of the template, which set the language |
| `input` | What the model was given: the `extractor`, the dialogue's `turns`, its size before the cut (`dialogue_bytes`) and as sent (`sent_bytes`), the `limit_bytes`, whether it was `cut`, and if so how many turns were `shortened`, `removed` and `truncated`; the verdict and the reason go before it |
| `usage` | Tokens: `input` (cached ones included), `cached`, `cache_write`, `output` (reasoning included), `reasoning`, and the provider's `raw` object; a counter the provider did not return is absent |
| `duration_ms`, `attempts` | The time harness waited for the provider, over all attempts, and their number |
| `server_ms` | The provider's own processing time of the attempt that answered, from its response header; OpenAI and Anthropic do not say their headers measure the same span, so compare it within one provider |
| `at`, `status` | When it ended; `pending` while one is due, `done`, or `failed` |
| `error`, `transient`, `failed` | Why the last request failed, whether another attempt may fix it (only those are retried by themselves; `harness summarize <id>` retries any), and that request's own `input`, `usage`, times and `prompt`; the fields above stay those of the summary the note shows |
| `sections` | The `sha256` of the sections harness wrote: sections that differ were edited by hand and are kept |
| `fingerprint` | The `sha256` of the request: the dialogue sent, the verdict, the prompt, the headings, the provider, the model and the effort; an equal one means the summary is up to date |
| `transcript_bytes` | The size of the transcript when it was summarized |

The mapping of each provider's counters and
headers, and the date it was checked, is in
[docs/specs/20261129-provider-usage.md](docs/specs/20261129-provider-usage.md).

## The title

The title of a note is, in this order:

1. the title you typed in the note, or its H1: never replaced;
2. the session's own name: the cached Antigravity title, the latest `/rename` in Claude Code, or the
   latest name of the thread in Codex, which Codex may also give a thread
   by itself;
3. the summary's title, when the session has no name.

harness looks up the matching conversation ID in Antigravity’s `~/.gemini/antigravity-cli/cache/conversation_metadata.json`. An empty or missing title leaves room for the summary title.

harness reads Claude Code's name from the `custom-title` records of the
transcript and Codex's from `$CODEX_HOME/session_index.jsonl`, both formats
the agents keep to themselves; anything unknown is skipped quietly. A later
`/rename` replaces only a title harness set.

## The verdict card

When the agent exits, harness asks for the verdict in a card drawn under
the agent's output, never over it:

```text
╭ ◢ harness ───────────────────────────────────────────────╮
│                                                          │
│  Sandbox and Solver move                                 │
│   agy     52a9bd98   54 min   @Development://harness     │
│                                                          │
│  Your result                                             │
│       success     › failure     wip                      │
│                                                          │
│  Why?  optional, one line                                │
│  > the tests were not run                                │
│                                                          │
│  Enter save   Esc back   Ctrl-C cancel                   │
╰──────────────────────────────────────────────────────────╯
```

- Arrows, Tab or `s`, `f`, `w` choose, Enter saves: `s⏎`, `f⏎` and a bare
  `⏎` do what they did. The current result is the default. Failure asks why,
  in one line, starting from the reason the note has; clear it to remove
  it. A pasted text never submits it.
- Esc at the result, or Ctrl-C, leaves the note as it is. The exit code is
  always the agent's.
- Once saved, the card folds into two lines in the scrollback, followed by
  the resume command as plain text.
- The colours are the site's, in truecolor, 256 or 16 colours; the text
  keeps your terminal's colour, so light themes read too. `NO_COLOR` keeps
  the card without colours. `TERM=dumb`, a terminal narrower than 40
  columns or too short, or any trouble with the card, asks by line as v0.1
  did: `Result success / failure / [wip]:`.

## Waiting for the summary

After the verdict, `harness with` stays and shows the summary being written,
phase by phase, as the worker observes them: the transcript read, the
dialogue taken and whether it was cut, the wait for the model with the
attempt and the reason of a retry, and the result with its time and tokens.

```text
 ◢ harness · ✔ success · Sandbox and Solver move
 ┃ ✔ read 8.4 MB · ✔ 137 turns, 181 KB, not cut
 ┃ ⠹ gpt-6-luna · effort max · 0:42 (usually about 1:10)
 ┗ o open the note when written · esc continue in the background
```

- A written or up-to-date summary ends its block with the path of its
  note; a failed one ends with the command to retry. `o` opens the notes
  with their default app (`open` on macOS) once their summaries are written,
  after the terminal is restored; `[summary] open = true` does it every
  time. Nothing opens after Esc, `--no-wait`, a signal or a failure; an
  opener that fails within a second gets one line, and none holds the exit
  longer.
- The summary is written by a detached worker; the terminal only watches
  it. Esc or Ctrl-C lets it go on in the background, and closing the
  terminal does not stop it. The exit code is always the agent's.
- On marking, the note gets `summary.status: "pending"` and a line under its
  title, `> [!info] harness: writing the summary since 10:54; …`, which is not
  part of the sections and goes away when the summary lands. A failed
  summary leaves `> [!warning] harness: the summary failed: …` with the
  command to retry, `harness summarize <id>`.
- A job, retries included, has 5 minutes: `[summary] deadline_seconds`.
- `[summary] wait = false` or `harness with --no-wait agy …` returns at
  once, as v0.1 did; so does a session without a terminal.
- `[ui] motion = false` or `HARNESS_MOTION=0` prints each phase as a new
  line: no spinner, no ticking clock, no cursor movement.
- The usual time appears after three summaries with the same model and
  effort.

## What the summary sees

The model gets the verdict, the reason, and the dialogue: the words of you
and the agent. Tool calls and their results, thinking and subagents are not
in it, and the prompt says so: what the agent says it did is written as its
account, not as a checked fact.

The dialogue goes whole up to `[summary] limit_bytes`, never less than 4096
(an 8.4 MB transcript of a long session had 181 KB of dialogue). Unset, the
limit is the model's own: a heuristic meant to keep a summary under the
price step of a long prompt, where the whole request is billed higher. It
is not a guarantee: the bytes per token were measured on 2026-11-29 on one
real dialogue, and code, logs, hashes, CJK or emoji may be denser than its
English lines.

| Model | Limit | About, in tokens of that English | Price step, for the whole request |
| --- | --- | --- | --- |
| `gpt-6-luna` | 800 000 bytes | 213 000 | over 272 000 input tokens: input and cache 2x, output 1.5x |
| `claude-haiku-5-5` | 200 000 bytes | 82 000 | over 100 000 prompt tokens: 5x |
| any other | 300 000 bytes | not measured | none known to harness |

In that dialogue English took 2.45 bytes per token on Haiku and 3.76 on
luna, Russian 3.81 and 5.52. A model is matched by the start of its id, and
a prompt file over 4 KB takes its excess from the model's limit. Set
`limit_bytes` in the config to send more or less; it is taken as is, and
no new harness is needed.

Over the limit, your turns are kept whole; the agent's long turns are
shortened to their beginning and end, oldest first, and then whole turns of
the agent are removed from the middle out, each run marked with what was
removed. Only if your turns alone do not fit are the longest cut, each
keeping its role. `summary.input` records the sizes, whether the dialogue
was cut, and how many turns were shortened and removed.

## The prompt

The instructions of the summary live in the Logbook, next to the templates,
so you can change them without a new harness, and per model:

1. `4. Resources/Assets/System/Prompts/Session summary.<model>.md`, such as
   `Session summary.gpt-6-luna.md`;
2. `Session summary.<provider>.md`, `openai` or `anthropic`;
3. `Session summary.md`;
4. the built-in text.

The first file that exists is used, as OpenAI's `instructions` or
Anthropic's `system`. It holds instructions only, with one placeholder,
`{{headings}}`, which becomes the four headings of the template; its
frontmatter is ignored. The shape of the answer is not in the file: the
JSON schema stays in harness as the contract `session-summary@1`, and an
answer that does not match it fails the summary and leaves the title and
the sections as they were; only `summary` and the notice under the title
say that it failed.

A file that is not UTF-8, is empty, is larger than 32 KB or has another
placeholder makes no request: the summary fails with the file and the
reason. harness never falls back to the built-in text silently.

```sh
harness prompt show    # the source, its sha256 and the text that would be sent
harness prompt init    # writes the built-in text to Session summary.md, never over a file
harness prompt check   # checks every prompt file of the Logbook
```

The note records the prompt's `source` and the `sha256` of the text after
the placeholder is filled; each prompt used is kept once under its hash in
`~/.local/state/harness/prompts/`, so a summary can be traced to its words.

## Project names

`project` names where a session ran: `@Development://harness` rather than
`~/Development/public/lifeosm/harness`. A rule describes a layout once, in
the template syntax of the maintainer workspace, and names every checkout
in it, so a repository that moves to another owner, or from private to
public, keeps its name:

```toml
[[projects]]
path  = "~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}"
alias = "@Development://{{.Repo}}"

[[projects]]
path  = "~/Development/contrib/{{.Owner}}/{{.Repo}}"
alias = "@Development://{{.Repo}}"

[[projects]]
path  = "~/Reflection/{{.Name}}"
alias = "@{{.Name}}"

[aliases]                       # one directory each
"~/Development" = "@Development"
"~/.dotfiles"   = "@dotfiles"
```

- Each `{{.Name}}` is one whole path component; the alias is filled with
  what the path captured. A directory inside a match gets its name.
- The deepest match wins: `~/Development/public/lifeosm/harness/src` is
  `@Development://harness`, `~/Development/public` is `@Development`. At the
  same depth an explicit alias wins over a rule, and among rules the one
  with more literal components, then the one written first.
- Components are compared whole, so `~/Development2` is not inside
  `~/Development`; a symlink on the way counts as its target.
- `harness config check` reports a rule that does not parse, an alias that
  names what the path does not capture, and two directories that a rule
  names alike, with their paths: give one an explicit alias.
- `harness init` proposes the rules from the maintainer's `fetch.toml`
  (`~/.config/maintainer/fetch.toml`), or from the folders it finds, and an
  alias for each folder that holds checkouts. For a config that exists, it
  shows what it would add and which explicit aliases a rule already gives,
  and writes nothing without a yes; the old file goes to
  `~/.local/state/harness/backups/`.

Notes keep the `project` they were written with.

## Back to a session

Run `harness resume` in a project when you remember the work but forget which agent you used. The browser opens on your personal, unarchived sessions in this project, newest first. [Explore the terminal screens](https://harness.octolab.org/resume/) or try the examples below.

| Start with | Browse | Request a permission bypass |
| --- | --- | --- |
| All three agents | `harness resume` | `harness resume --yolo` |
| Antigravity CLI | `harness resume with agy` | `harness resume with --yolo agy` |
| Codex | `harness resume with codex` | `harness resume with --yolo codex` |
| Claude Code | `harness resume with claude` | `harness resume with --yolo claude` |

Here is a sample project with fictional conversations. A dash means no matching Logbook note. A question mark in the verdict column means harness could not read the verdict.

```text
[harness]  Resume    /repo
[Personal] [All agents] [Any verdict] [Any time] [Active]
 / Search sessions
┌ Sessions   1 / 4  1 hidden · Tab to show ────────────────────────────────────┐
│   AGENT   VERDICT  AGE   ORIGIN          TITLE                               │
│ > codex   wip      3m    Personal        Restore saved filters               │
│   agy     success  2h    Personal        Fix the mobile menu                 │
│   claude  failure  1d    Personal        Investigate a flaky test            │
│   codex   —        2d    Personal        Sketch the settings page            │
└──────────────────────────────────────────────────────────────────────────────┘
 o preview   n rename   m verdict   i details   Tab origin   v archive
 Enter resume    / search    f filters    Space actions    ? help    Esc exit
```

### Find the right conversation

- **You started in Codex and switched to Antigravity.** Open `harness resume with codex`. Only Codex history loads initially. Press `f`, move down to Agent and use ← or → to pick `agy` or All agents. Each additional catalog loads on demand. Enter closes the filter panel. Press `r` to clear search and restore the original filters, including Codex.
- **You want last week’s unfinished work.** Press `f`. Set Verdict to `wip` and Updated to 7 days. Press Enter, then `/` and type `saved filters`. Enter finishes editing. Check the selected row with `i`, return with Esc and press Enter from the list to resume.
- **You remember the review, not the original task.** Press Tab twice from Personal for Agent work. Inspect the evidence with `i`. Back in the list, press `b` for a known parent. This adjusts the filters, even across agents and projects. It selects the parent without starting it.
- **You finished a task.** Press `a` to archive it locally. From Active, press `v` for Archived, find it and press `a` to restore it. Press `r` to return to the starting view.

| Key | Action in the browser |
| --- | --- |
| ↑ / ↓ or `k` / `j` | Move the selection. Page Up, Page Down, Home and End also work. |
| `/` | Search title, project, path, model or ID. Every word must match. Ctrl+U clears the search while editing. |
| `f` | Choose Project, Agent, Origin, Verdict, Updated or Archive with ↑ and ↓. Change values with ← and →. Filters apply together as you edit. |
| Tab / Shift+Tab | Cycle Personal, All origins, Agent work, Batch and Unknown. |
| `p` / `v` / `r` | Toggle all projects, cycle Active → Archived → Both or reset to the starting view. |
| `i` / `?` | Inspect the session or see keys and source status. Scroll with `j` and `k`. |
| o | Preview the note and dialogue. Scroll with j/k or the arrow keys. |
| n | Rename in the Logbook. Ctrl+U clears the field. Enter saves. |
| m | Select success, failure or work in progress with s/f/w. Enter confirms. Failure offers an optional reason before saving. |
| Space | Open actions, including archive, restore and origin correction where available. |
| Enter / Esc | Open the selection or go back. Esc from the list exits. |

### What belongs in the list

**Project.** harness resolves the recorded working directory to its nearest Git worktree or a more specific configured project. Outside both, it matches the directory itself. Sibling worktrees stay separate. Use `p` and search for a path to widen the scope. The browser checks the selected session before launching its exact ID in the recorded directory. For a different project or `--yolo`, review the agent and directory and confirm with `y`. Changing the Agent filter keeps the requested permission mode.

**Verdict.** harness joins local history to notes by agent and UUID. A manual title wins. An unnamed Codex thread may show a short first-line prompt preview marked with ›. This can expose prompt text on a shared screen. A note by itself cannot bring a deleted conversation back.

### Review a session without continuing it

Two rows have the same title? Press `o` on each and compare the first request and latest reply. Preview reads the note and samples the ends of the local transcript. Long turns can be missing or cut short. Tool results and reasoning blocks stay out of the preview. Use `i` for the exact ID and path.

From the preview or list, press `n`, Ctrl+U, type a name and press Enter. Press `m`, then `f`, Enter, type what went wrong and press Enter again. Esc cancels the open dialog. Search and verdict filters update after a save, so the row can leave the list. Press `r` to reset filters and `/` to find the new title.

A dash means no Logbook note. The first save requires a readable conversation bound to that ID. A rename creates a work-in-progress note. A changed success or failure queues the usual summary, which can send dialogue to the configured provider. Preview and rename alone never request a summary. Native titles and transcripts stay untouched.

For `?`, repair the unreadable note before editing. For a nested task, use `b` to find its parent. If the note changed elsewhere, reopen the browser before saving. Missing, conflicting or active sessions can fail the agent check. Check the account and directory with `i` and retry after the session exits.

### Leave without sending a message

After a successful interactive resume, you can give a verdict even if you only read the conversation. Enter keeps the current verdict. Esc skips the card without creating a note. This also works with an exact ID through `harness with codex resume <id>`, `harness with agy --conversation <id>` or `harness with claude --resume <id>`. The fallback needs working hooks and a verifiable local session. It never guesses from the latest session, a title or extra agent arguments.

**Origin.** Interactive CLI records and tracked Antigravity roots normally appear under Personal. Subagents and linked tasks appear under Agent work. Codex compaction and memory maintenance threads stay out of the list. Nested tasks require their parent. A reference in another note alone leaves an independent personal session resumable. Batch includes recognized exec, headless and SDK runs. For older Antigravity conversations, harness also infers Personal when a local input record matches the conversation ID and its single workspace. Slash commands alone do not count. With no reliable evidence, look under Unknown. An agent driving a terminal can look like a human. Use Space to mark a standalone session as personal or agent work, or return to automatic detection.

**Storage.** Archive and origin corrections are local to harness under `~/.local/state/harness/resume/` or the configured state directory. They leave native history, transcripts and notes untouched. Existing Claude tags stay in place. harness no longer writes them, and ignores the old `[claude] tag` setting.

### If something goes wrong

- **Unexpected argument.** End `harness resume with` at the agent name. `harness resume with codex resume` and `harness resume with claude --resume` both ask for the session twice. Omit the last argument to browse. Put `--yolo` once, immediately after `resume` for all agents or after `with` for one. `--`, flags, prompts and IDs after the agent fail before history loads (exit 2). Use `harness resume with --help` for browser help or `harness with codex --help` for agent help.
- **No match.** In Personal, the hidden count tells you how many more sessions match your search and other filters. Press Tab to see them, even while searching. If there are none, reset with `r`, check Agent in `f`, other projects with `p` and archived rows with `v`. Open `?` to distinguish a catalog that has yet to load from partial results or an error. Other agents remain usable.
- **Missing history.** Codex uses the current account’s `codex app-server` index (CLI 0.180.0 or newer). Antigravity needs local CLI conversation files, logs and workspace metadata. Its optional `~/.gemini/antigravity-cli/history.jsonl` only helps infer origin. If missing, unreadable or larger than 16 MiB, harness skips that hint. Claude uses the edges of top-level transcripts. An unavailable CLI, missing metadata or an ambiguous workspace may limit what you can see or open.
- **Launch check failed.** The browser keeps the selection. Check the saved path with `i`. Finish an active Antigravity conversation or Claude background session first. Reopen the browser after fixing a missing CLI or stale history. Esc cancels a pending check.
- **Basic terminal.** `TERM=dumb` offers a numbered personal list in this project, scoped to the requested agent. Enter a number to continue or leave it blank to cancel. If the requested catalog fails, harness exits with status 1. The browser needs a terminal for input and diagnostics.

### Commands in notes

Already know the ID or need native flags such as `--model`? Use `harness with`. It forwards everything after the agent to its CLI. The `session` field of each note contains a command you can paste directly into a terminal.

```sh
harness with agy --conversation 52a9bd98-b54a-4d25-a1d6-6677410a1cbd
harness with codex resume 01a21d7e-562f-7cb3-b217-5783ed110166
harness with claude --resume 127ac710-f8a7-458a-955a-bf88c6b492ad
```

It goes through harness, so the resumed session lands in the same note and
is asked about again, with its current result as the default. It holds no
mode flags: add `--yolo` before the agent (`harness with --yolo codex
resume …`) or any flag of the agent after it yourself. `harness mark` and `harness summarize` also take
the pasted command instead of an id.

Antigravity also accepts `--resume` and `-r`. Run the command from the project directory. Existing Claude Code notes keep `harness with claude --resume <id>`.

Claude Code and Codex find the session by its id from any directory, but they
differ in where they then work (checked on 2026-11-29 with Claude Code
2.1.332 and codex-cli 0.172.0): Claude Code works in the directory you are
in; `codex resume` asks which directory to use when the two differ, unless
`tui.resume_cwd` is set, and `codex exec resume` returns to the session's
own. So run it from the project, or with the `cd` that harness prints after
the verdict when the session ran elsewhere.

## Tested CLIs

Checked on macOS with Antigravity CLI 1.6.7, Codex CLI 0.180.0 and Claude Code 2.1.352. The real-agent test uses temporary settings and a temporary Logbook. Sign in first. Model calls use your accounts and the agents can retain their own history.

## Repository

| Path | What |
| --- | --- |
| [`src/`](src/) | The CLI, in Rust |
| [`tests/e2e.sh`](tests/e2e.sh) | End-to-end test with the real `agy`, `codex` and `claude` on temporary configs |
| [`docs/`](docs/) | The site of harness.octolab.org: Next.js, exported as static files |
| [`.github/workflows/cd.docs.yml`](.github/workflows/cd.docs.yml) | Builds the site and deploys it to GitHub Pages |
| [`.github/scripts/site.mjs`](.github/scripts/site.mjs) | Checks of the Pages domain and settings, smoke test, local server |
| [`.github/settings.json`](.github/settings.json) | What the repository expects of GitHub: the Pages domain, pinned actions |

See the site locally:

```sh
./Taskfile docs install -- publish -- serve   # http://localhost:4173/
```

## License

[MIT](LICENSE) © LifeOS for Humans
