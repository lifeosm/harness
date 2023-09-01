# AGENTS.md

harness is a thin harness for Claude Code and Codex: it marks sessions with a
human verdict and keeps them as notes; causes and better rules, skills and
prompts come next. The CLI lives in `src/` (Rust); the site lives in `docs/`.

## Ground rules

- Do not describe planned features as shipped. v0.2.2 marks and notes
  sessions only. Causes, the weekly review and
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
- The verdict card and the summary watch are pure state and view
  (`card::Card::update`/`view`, `watch::render`), tested with snapshots
  without a terminal. `tests/e2e.sh` asks by line under `TERM=dumb`; the
  card itself is checked by hand in a real terminal, as the release issue
  lists.
- After the agent exits, the exit code is the agent's whatever harness
  does, and the terminal is left as the agent found it.

## The site

The site lives in `docs/` and is described in [docs/README.md](docs/README.md).

- `./Taskfile docs install -- publish -- serve` builds the static export and
  serves it at <http://localhost:4173/> as GitHub Pages would.
- `node --test .github/scripts/*.test.mjs` tests the Pages scripts and that
  every external action is pinned by SHA with its tag in a comment.
- Every animation must stop under `prefers-reduced-motion: reduce`.
- No new runtime dependencies without a reason: the page runs on Next.js and
  React alone.

## Releasing

A release is a curated note plus a signed tag. `cd.yml` checks the tag, the
versions and the note, builds the macOS binaries with GoReleaser on a Mac and
publishes the GitHub release and `Formula/harness.rb` in
[octolab/homebrew-tap](https://github.com/octolab/homebrew-tap), committed by
the OctoLab Releaser App. A dispatch of `cd.yml` builds a snapshot and
publishes nothing; `doctor.yml` checks weekly that the App can write to the
tap. The App's `OCTOLAB_RELEASER_CLIENT_ID` and `OCTOLAB_RELEASER_KEY` are
secrets of the lifeosm organization.

- The agent brings the shells, the maintainer fires: the agent stages one
  commit at a time and hands over `git contrib < <file>`; the maintainer
  commits, tags and pushes.
- Product changes first, release commit last: `chore(release): prepare
  vX.Y.Z`. It sets `version` in `Cargo.toml` (`cargo update -p harness
  --offline` follows in `Cargo.lock`), adds `docs/changelog/vX.Y.Z.md` and
  brings the site, README and this file in line with the release.
- Before the tag: `cargo test`, clippy, `tests/e2e.sh` with a key, and the
  manual scenarios of the release issue in a real terminal; then push `main`
  and watch `ci.yml` on the final commit to green with
  `gh run watch <id> --exit-status` (dispatch it when the path filters skip
  the commit).
- A published release is frozen; a missed fix ships in the next patch.
- After the release, announce it: a row in "Latest contributions" of the
  [kamilsk/kamilsk](https://github.com/kamilsk/kamilsk) profile README
  (checkout `~/Development/public/kamilsk/kamilsk`), newest day first, one
  row per day and project, the label `lh` + version digits, a Notes phrase
  no longer than the others. The commit is
  `chore: add harness vX.Y.Z to contribution log` with a paragraph on the
  release and its slogan, and `Release notes: <url>`.
- [.github/self-control.md](.github/self-control.md) holds the checks a
  release leaves open: when to look, what proves it, what to do if it
  fails. An item goes once proven or filed as an issue; the file is public.

```sh
node .github/scripts/release.mjs check vX.Y.Z
git tag -s vX.Y.Z -F .agents/release/vX.Y.Z/annotation.txt && git tag -v vX.Y.Z && node .github/scripts/release.mjs check vX.Y.Z && git push --atomic origin main vX.Y.Z
```

The note, `docs/changelog/vX.Y.Z.md`, has a `title: vX.Y.Z — Slogan.` in its
frontmatter and says only what users get; it becomes the GitHub release. Write it one
line per paragraph and per bullet, with no hard wrap: GitHub keeps the line
breaks of a release, and a note wrapped at 80 columns reads as a narrow
column beside an empty half of the page (v0.2.1).

## Commits

Conventional subjects in the style of `git log`, `type(scope): summary`, and
an optional short body on why. No attribution lines.
