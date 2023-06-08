# AGENTS.md

harness is a thin harness for Claude Code and Codex: it marks sessions with a
verdict and a cause and turns the lessons into better rules, skills and
prompts. Iteration 1 of the CLI lives in `src/` (Rust); the site lives in `docs/`.

## Ground rules

- Do not describe planned features as shipped. The CLI is not released;
  iteration 1 marks and notes sessions only. Causes, the weekly review and
  the success rate are plans, and samples of them say so.
- State facts about Claude Code and Codex only after checking their
  documentation; their storage formats change between versions.
- harness reads transcripts and never rewrites them. Keep every design and
  every sample consistent with that.
- AgentOS is a sibling project in early design. Mention it as such, without
  inventing its features.

## The CLI

- `cargo test` runs the unit tests; `cargo clippy --all-targets` must be clean.
- `tests/e2e.sh` runs the real `claude` and `codex` on temporary configs;
  with `HARNESS_OPENAI_API_KEY` set it also checks the summary.
- A hook must stay silent and fast and always exit 0: it runs in every
  session of the user, tracked or not.

## The site

The site lives in `docs/` and is described in [docs/README.md](docs/README.md).

- `./Taskfile docs install -- publish -- serve` builds the static export and
  serves it at <http://localhost:4173/> as GitHub Pages would.
- `node --test .github/scripts/*.test.mjs` tests the Pages scripts and that
  every external action is pinned by SHA with its tag in a comment.
- Every animation must stop under `prefers-reduced-motion: reduce`.
- No new runtime dependencies without a reason: the page runs on Next.js and
  React alone.

## Commits

Conventional subjects in the style of `git log`, `type(scope): summary`, and
an optional short body on why. No attribution lines.
