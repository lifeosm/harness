# 🪢 harness

A thin harness for Claude Code and Codex that lets them improve on real
practice: every session gets a verdict and a cause, and the lessons become
better rules, skills and prompts.

**Status: in design.** There is nothing to install yet. The plan and the
reasoning behind it live on the site: <https://harness.octolab.org/>.

harness is part of [LifeOS](https://github.com/lifeosm), next to
[AgentOS](https://github.com/lifeosm/agentos): an operating system where
agents are your partners and colleagues. AgentOS gives them a place to work
with you; harness is how they get better at it.

## The idea in one loop

1. **Work** — run Claude Code or Codex as usual; harness listens through
   their own hooks.
2. **Mark** — each session gets a status (`done`, `wip`, `abandoned`) and an
   outcome (`success`, `partial`, `fail`); an unmarked session stays `wip`.
3. **Trace** — a cause turns a mark into a lesson: a missing or ignored rule,
   a weak prompt, a skill, a vague spec, the limit of the model.
4. **Tune** — a weekly review proposes changes to `CLAUDE.md`, `AGENTS.md`,
   skills or prompts; you approve each one.
5. **Measure** — the success rate shows whether a change helped.

Transcripts are only read, never rewritten. Everything stays on your machine.

## Repository

| Path | What |
| --- | --- |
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
