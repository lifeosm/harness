# 🪢 harness

A thin harness for Claude Code and Codex that lets them improve on real
practice: every session gets your verdict and a note, and next, a cause and
the lessons turned into better rules, skills and prompts.

**Status: v0.1.1.** The CLI marks sessions with a human verdict and keeps
each one as a note; causes, tuning and measuring come later. The plan and
the reasoning behind it live on the site: <https://harness.octolab.org/>.

harness is part of [LifeOS](https://github.com/lifeosm), next to
[AgentOS](https://github.com/lifeosm/agentos): an operating system where
agents are your partners and colleagues. AgentOS gives them a place to work
with you; harness is how they get better at it.

## The idea in one loop

1. **Work** — start Claude Code or Codex through `harness with`; harness
   listens through their own hooks.
2. **Mark** — when the agent exits, you give the session `success`,
   `failure` or `wip`; an unmarked session stays `wip`.
3. **Trace** (planned) — a cause turns a mark into a lesson: a missing or ignored rule,
   a weak prompt, a skill, a vague spec, the limit of the model.
4. **Tune** (planned) — a weekly review proposes changes to `CLAUDE.md`, `AGENTS.md`,
   skills or prompts; you approve each one.
5. **Measure** (planned) — the success rate shows whether a change helped.

Transcripts are only read, never rewritten. Notes stay on your machine; only
the dialogue of a session you marked goes to the OpenAI or Anthropic API for
its summary.

## v0.1.0

```sh
brew install octolab/tap/harness   # macOS; or: cargo install --path .
harness init          # config, the Logbook, hooks in Claude Code and Codex
harness key set openai
harness with claude   # or: harness with codex [args]
```

- `harness with claude|codex [args]` runs the agent with a token. Only
  sessions with the token get a note; the hooks do nothing for the others.
  After the agent exits, harness asks for the result in the same terminal:
  `success`, `failure` (with an optional why) or `wip` (Enter).
- On the first finished turn the root session gets a note in
  `<Logbook>/1. Stream/<agent>-<session-id>.md`. Subagents and nested
  `claude -p` or `codex exec` runs go to its `threads`.
- The frontmatter holds `uid`, `title`, `project`, `session` and `result`;
  everything else is in a `json` block with the schema `harness/session@1`.
- A session marked `success` or `failure` gets a title and its sections
  (about, decisions, agreements, open questions) from one model in the
  background: OpenAI Responses (`gpt-6-luna`, `store: false`) or Anthropic.
  A failed summary is retried by `harness summarize --pending` and after the
  next `harness with`. The headings, and so the language, of the sections
  come from the Sparkle template `4. Resources/Assets/Templates/Content/Session.md`
  in the Logbook; English by default.
- `harness mark <result> [session]` and `harness wip` work without the
  launcher; `harness hooks uninstall` removes the hooks.

The settings live in `~/.config/harness/config.toml`; `track_all = true`
turns harness on for sessions started without `harness with`. `HARNESS=off`
in the environment turns every hook off.

## Repository

| Path | What |
| --- | --- |
| [`src/`](src/) | The CLI, in Rust |
| [`tests/e2e.sh`](tests/e2e.sh) | End-to-end test with the real `claude` and `codex` on temporary configs |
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
