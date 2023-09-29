# AGENTS.md

harness is a thin harness for Claude Code and Codex: it marks sessions with a
human verdict and keeps them as notes; causes and better rules, skills and
prompts come next. The CLI lives in `src/` (Rust); the site lives in `docs/`.

## Ground rules

- Do not describe planned features as shipped. v0.2.3 marks and notes
  sessions and tags Claude sessions with the verdict, nothing more.
  Causes, the weekly review and the success rate are plans, and samples of
  them say so.
- State facts about Claude Code and Codex only after checking their
  documentation; their storage formats change between versions.
- harness reads transcripts and never rewrites them; after the card it may
  append one metadata record to a Claude Code transcript, the session tag
  (`src/tag.rs`, `[claude] tag`). Keep every design and every sample
  consistent with that.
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

A release is a curated note plus a signed tag. `cd.yml` first checks, in a
`preflight` job of its own, that the tap admits harness; then it checks the
tag, the versions and the note, builds the macOS binaries with GoReleaser
on a Mac and publishes the GitHub release. GoReleaser only writes
`Formula/harness.rb`: the `brew` job publishes it to
[octolab/homebrew-tap](https://github.com/octolab/homebrew-tap) with
octomation/brew-action, together with `catalog/harness/`, what
[.github/card.json](.github/card.json) says about harness, in one commit
signed as the OctoLab Releaser App. A dispatch of `cd.yml` builds a snapshot
and publishes nothing; `doctor.yml` checks weekly that the App is installed
on the tap and that the tap admits harness. The App has the repository
permissions Contents: Read and write and Variables: Read-only on the tap
and on octopot/kamil.samigullin.info, where the `changelog` job writes;
its `OCTOLAB_RELEASER_CLIENT_ID` and `OCTOLAB_RELEASER_KEY` are secrets of
the lifeosm organization.

- The agent brings the shells, the maintainer fires: the agent stages one
  commit at a time and hands over `git contrib < <file>`; the maintainer
  commits, tags and pushes.
- Product changes first, release commit last: `chore(release): prepare
  vX.Y.Z`. It sets `version` in `Cargo.toml` (`cargo update -p harness
  --offline` follows in `Cargo.lock`), adds `docs/changelog/vX.Y.Z.md` and
  brings the site, README and this file in line with the release. The
  newest note is the version the site names and links to, so the site
  shows it from the push of `main`, minutes before the tag;
  `.github/scripts/notes.test.mjs` keeps the note and `Cargo.toml` together.
  The social preview, `docs/public/thumb.png`, names the version in its
  image and is the picture of the announcement: render it again from
  `docs/scripts/thumb.html` (see docs/README.md).
- Before the tag: `cargo test`, clippy, `tests/e2e.sh` with a key, and the
  manual scenarios of the release issue in a real terminal; then push `main`
  and watch `ci.yml` on the final commit to green with
  `gh run watch <id> --exit-status` (dispatch it when the path filters skip
  the commit).
- Before the tag, `node .github/scripts/release.mjs hubs` checks the card
  and asks the tap, with your `gh`, whether it admits harness: a refusal
  names `PUB_HARNESS`, see
  [A hub refused the publication](#a-hub-refused-the-publication).
- After the push, `cd` is green, its `brew` job included, and the tap holds
  the tag `harness--vX.Y.Z` on a verified commit signed as the App, whose
  message ends with `Source: lifeosm/harness@<release commit>` and
  `Publisher: octomation/brew-action@<the version cd.yml pins>`;
  `catalog/harness/index.json` at that tag has the tagline of the card. A
  tap commit without the trailers, such as GoReleaser's
  `Brew formula update for …`, went around brew-action.
- If only the `brew` job failed, the release is out and stays: fix the
  cause, such as the App's installation or permissions on the tap or a
  closed gate, and run `gh run rerun <run-id> --failed`. It publishes the
  Formula the release job kept as the run's `homebrew` artifact and never
  runs GoReleaser again; the artifact lives 30 days.
- A published release is frozen; a missed fix ships in the next patch.
- The `changelog` job of `cd` announces a stable release on
  kamil.samigullin.info with octomation/changelog-action: the title and
  description of the note and `docs/public/thumb.png` become a record in
  octopot/kamil.samigullin.info, which `PUB_CHANGELOG` of octopot admits.
  `release.mjs check` holds the note to the action's rules: the first `#`
  heading equals the title, the slogan has at most 48 characters, the
  description is one line of at most 400. The job does not wait for `brew`;
  if it failed, fix the cause its message names (see
  <https://changelog-action.octolab.org/troubleshooting/>) and run
  `gh run rerun <run-id> --failed`. A published record is frozen.
- [.github/self-control.md](.github/self-control.md) holds the checks a
  release leaves open: when to look, what proves it, what to do if it
  fails. An item goes once proven or filed as an issue; the file is public.

```sh
node .github/scripts/release.mjs check vX.Y.Z && node .github/scripts/release.mjs hubs --tag vX.Y.Z
git tag -s vX.Y.Z -F .agents/release/vX.Y.Z/annotation.txt && git tag -v vX.Y.Z && node .github/scripts/release.mjs check vX.Y.Z && node .github/scripts/release.mjs hubs --tag vX.Y.Z && git push --atomic origin main vX.Y.Z
gh run watch --exit-status "$(gh run list -w cd.yml -c "$(git rev-parse 'vX.Y.Z^{commit}')" -L 1 --json databaseId -q '.[0].databaseId')"
gh api repos/octolab/homebrew-tap/commits/harness--vX.Y.Z -q '.commit.verification.verified, .commit.message'
gh api -H 'Accept: application/vnd.github.raw' 'repos/octolab/homebrew-tap/contents/catalog/harness/index.json?ref=harness--vX.Y.Z' | jq -r '.publisher, .tagline'
```

The note, `docs/changelog/vX.Y.Z.md`, has a `title: vX.Y.Z — Slogan.` in its
frontmatter and says only what users get; it becomes the GitHub release. Write it one
line per paragraph and per bullet, with no hard wrap: GitHub keeps the line
breaks of a release, and a note wrapped at 80 columns reads as a narrow
column beside an empty half of the page (v0.2.1).

### A hub refused the publication

The tap admits harness through an organization variable of octolab,
`PUB_HARNESS` = `harness=lifeosm/harness`, shared with
`octolab/homebrew-tap`. `release.mjs hubs` before the tag, the `preflight`
job of `cd` before the build, `doctor.yml` and brew-action before it writes
read it, with a token of the App minted without `permission-*` inputs, so
that it keeps the App's Variables: read. A tap that cannot be asked (an API
or network failure, no token) is a warning, never a refusal. A refusal
reads:

```text
octolab/homebrew-tap does not admit harness=lifeosm/harness. The owner of octolab admits it: create the variable PUB_HARNESS = "harness=lifeosm/harness" with access for selected repositories, if it does not exist (gh api -X POST orgs/octolab/actions/variables -f name=PUB_HARNESS -f value=harness=lifeosm/harness -f visibility=selected), then open it to the hub (gh api -X PUT orgs/octolab/actions/variables/PUB_HARNESS/repositories/$(gh api repos/octolab/homebrew-tap -q .id)); a 404 while another edit of the same variable runs: wait and repeat. Then run the failed job again.
```

- `node .github/scripts/release.mjs hubs --fix` prints the calls and
  nothing else. It reads `PUB_HARNESS` with your `gh` first: absent, it
  prints the `POST` that creates it and the `PUT` that opens it to the tap;
  holding this pair, only the `PUT`; holding another pair, a free name
  `PUB_HARNESS__LIFEOSM` takes its place and the foreign variable is left
  alone (only the value decides). The `PUT` changes only the tap.
- They run with the owner's `gh`, an owner of octolab. Hand them over and
  run them only with the owner's OK in this conversation; the agent never
  edits the gate on its own.
- A `404` while another edit of the same variable runs: wait a few seconds
  and repeat the call; nothing is lost.
- Then `node .github/scripts/release.mjs hubs` shows `admits`. Before a tag,
  go on with the release. After a refused `cd` the tag stays, since the
  gate is a variable, not a commit: `gh run rerun <run-id> --failed`. A
  refusal in the `preflight` job stopped `cd` before the build, so the rerun
  publishes the release; a refusal in the `brew` job reruns that job alone.
- `the token cannot read the organization variables shared with the hub
  (403)` is no refusal: the App lacks the repository permission Variables:
  read, the installation has not accepted it, or a workflow minted the
  token with a `permission-*` input. The owner grants it in the App's
  settings and accepts it on the octolab installation; then
  `gh run rerun <run-id> --failed`. Like a refusal, it fails a stable tag.

## Commits

Conventional subjects in the style of `git log`, `type(scope): summary`, and
an optional short body on why. No attribution lines.
