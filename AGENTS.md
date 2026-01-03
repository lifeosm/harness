# AGENTS.md

harness is a thin harness for Antigravity CLI and Codex, with Claude Code compatibility: it marks sessions with a
human verdict and keeps them as notes; causes and better rules, skills and
prompts come next. The CLI lives in `src/` (Rust); the site lives in `docs/`.

## Ground rules

- v0.4.1 tracks Antigravity CLI, Codex and Claude Code. Keep causes, the
  weekly review and the success rate labelled as plans.
- Antigravity CLI shares its hook file with App and IDE. Accept only CLI
  logs bound to their conversation ID and never write to them.
- Keep the Claude launch warning on stderr. Help, version queries and
  hooks stay quiet.
- State facts about Antigravity CLI, Codex and Claude Code only after checking their
  documentation; their storage formats change between versions.
- harness reads transcripts and never writes to them. Keep designs and samples consistent with that.
- AgentOS is a sibling project in early design. Mention it as such, without
  inventing its features.

## Issues

- Draft new issues in `.github/issues/` with `number: null`. Publish with
  maintainer approval. Keep private machine details out of public files.
- Read the issue and comments before editing. Use the frontmatter `number`
  for GitHub (HRNS-31 is #36). Sync the local mirror after each update.
- Keep the problem, example, scope and acceptance criteria in the body.
  Update terminology and examples without losing the original intent or cases.
- Put findings, decisions, verification and release outcomes in comments.
  GitHub dates them. Preserve the proposal on closure. If superseded,
  explain why and link the successor in the closing comment.
- Check off only verified criteria. In [self-control](.github/self-control.md),
  link each deferred check to its issue and give the trigger, evidence and
  action on failure. Check Git history before restoring a removed item.

## The CLI

- `cargo test` runs the unit tests; `cargo clippy --all-targets` must be clean.
- `tests/e2e.sh` runs the real `agy`, `codex` and `claude` on temporary configs;
  with an OpenAI key in the keychain or `HARNESS_OPENAI_API_KEY` it also checks summaries.
- A hook must stay silent and fast and always exit 0: it runs in every
  session of the user, tracked or not.
- The session browser, verdict card and summary watch use pure state and view
  (`resume::picker` and `resume::view`, `card::Card::update`/`view`, `watch::render`), tested with snapshots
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

<!-- hub:presentation v1 -->
### How the hubs present this project

The OctoLab hubs (Go modules, skills, the Homebrew tap, install scripts) build this project's card from what this repository publishes. Nothing is written by hand in the hubs, so keep these in order.

Once:

- **Repository description** — one line, `<emoji> <what it is>.` Every hub shows it.
- **Website** — the https address of the project's site, if it has one.
- **Topics** — declare the axes with topics of the form `<axis>--<value>`: one `kind--<kind>` (a template repository needs none: the Template flag says it), one `theme--<theme>`, at most one `family--<family>`, optionally one `series--<slug>` within that family, and `status--<status>` when the project is not active. An archived project is declared by the Archived flag. The prefixes `kind--`, `theme--`, `family--`, `series--`, `status--` are reserved. Values are open; the ones in use today are:
  - kinds: `cli`, `app`, `action`, `service`, `library`, `research`, `catalog`, `template`, `site`
  - themes: `agents`, `dev-workflow`, `knowledge`, `productivity`, `go-toolkit`, `platform`
  - families: `octolab`, `tact`, `sparkle`, `hugs`, `lifeos`
  - statuses: `experimental`, `legacy`
- **Project guides** — `.github/hugs.json` may hold `{"guides":{"human":"docs/","agent":"docs/agents/"}}`. Supply either path or both, relative to the HTTPS website. Remove or adapt this file when creating a project from a template. Activate guides or series only once every target showcase accepts them.
- **README** — open it with `# Name` and a paragraph about the project before the first subheading. The hubs take the title from that heading and the description from that paragraph. For them to get both: the heading is a `#` line, not `<h1>` and not an underlined title, and not a generic word (`Tool`, `Service`, `Module`, `Library`, `Template`, `Project`); the paragraph stands outside a quote, is not set wholly in bold or italics, and is at most 400 characters. A quote, badges and a bold line in the header are fine, but none of them becomes the description.
- **`docs/public/thumb.png`** — PNG, 2400×1260 or 1200×630, at most 2 MiB. Use the same file as the site's `og:image`.
- **`docs/public/icon.svg`** — a square mark, at most 64 KiB, no scripts and no external references.

For every release:

- If the project publishes a GitHub release, title it `<tag> — Slogan.` with a slogan of at most 48 characters, the same as the heading of the release note. The hubs show the slogan as "what is new". A project released by a tag alone needs nothing here.
- Before creating the tag, run `command: check` of every hub action this repository uses and fix what it refuses; read its warnings.
- The release publishes to every hub this repository uses in one run: `cd.yml` calls `.github/workflows/cd.hub.yml` after the release is built. The `check` steps run in CI on every pull request and push to `main`.

Between releases the hubs do not follow this repository: a change of the description, website or topics reaches them only when the project publishes again. To update the cards without a new release, run the `Hubs` workflow (`.github/workflows/cd.hub.yml`) by hand; an empty tag means the latest stable release.
<!-- /hub:presentation -->

<!-- hub:brew v1 -->
### Homebrew tap

`cd.hub.yml` publishes this project's Formula or Cask to the Homebrew tap that `catalog-repository` names with `octomation/brew-action` (`command: publish`) after the release is built, on stable tags only; on a prerelease tag it does nothing. The card in the tap holds facts only: the site of the tap (Hugs) makes the page and the `brew` commands from them.

- GoReleaser writes the package file: `brews` (or `homebrew_casks`) with `skip_upload: true`. The release job keeps `dist/homebrew` as the artifact `homebrew`; the `brew` job of `cd.hub.yml` downloads it and passes the file as the `formula` (or `cask`) input. Every `url` downloads an asset of the tag's GitHub release, and its `sha256` is that asset's checksum.
- A service: the Formula's `service do` block (from `service:` of the `brews` entry), with its address `http://<name>.localhost:<port>/` in `caveats`, or the `service-url` input. Set `service-open` only when the address alone shows nothing (such as `<binary> service open`).
- The axes must agree with the package: `kind--service` for a Formula with a `service do` block, `kind--app` for a Cask with an `app`. `check` runs locally with zero network calls from `event-file` (or `repository-file`) and refuses a mismatch when given the package file (`package-checked: true`).
- The `link` step writes the link of this channel to `.hub-links/brew.json`: the tap, the name, the tag, Formula or Cask and whether it runs a service, read from `.goreleaser.yml` at the tag. The job `links` merges the files of every channel into one list (`jq -s . .hub-links/*.json`), and `publish` keeps the links of the other showcases as its neighbours. Nothing to set by hand.
- To publish again without a release (a new description, topics, neighbours), run the `Hubs` workflow by hand with the tag, or empty for the latest: the run has no artifact, and `publish` takes the package file of that version from the tap. An older tag writes only its entry in the tap's history.
- When `publish` is refused because the tap does not admit this repository, its message carries the command for an owner of the tap's organization (`PUB_BREW`, keyed by the repository id). Once it has run, rerun the failed job. A name another repository holds in the tap is refused by the tap itself: choose another name.
<!-- /hub:brew -->

### Releasing harness

A release is a curated note plus a signed tag. On a tag push, `cd.yml`
calls the weekly `doctor.yml` as its preflight. It mints scoped App tokens
for the tap, the install hub and both changelogs, verifies admission by
repository ID (`PUB_BREW`, `PUB_INSTALL`, `PUB_CHANGELOG`), and checks
`ownership.yml` for each destination. The release job checks the signed tag
and Rust versions, takes the title and body from changelog-action's check
and builds the macOS release with GoReleaser. A manual run of `cd.yml`
always builds a snapshot.

After a stable release, `cd.hub.yml` collects links and publishes to the tap,
the install hub and both changelogs. A manual run of **Hubs** publishes again. The OctoLab
Releaser App needs Contents read/write and Variables read on each destination.
Mint each token without `permission-*` inputs so it can read the shared
organization variable. The secrets are `OCTOLAB_RELEASER_CLIENT_ID` and
`OCTOLAB_RELEASER_KEY` of lifeosm. Only the owner may change admission.
Hand over the action's suggested commands and run them only with the
owner's explicit OK in the conversation.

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
  manual scenarios of the release plan in a real terminal; then push `main`
  and watch `ci.yml` on the final commit to green with
  `gh run watch <id> --exit-status` (dispatch it when the path filters skip
  the commit).
- The PR checks run without the App token. Release doctor and the tag
  preflight verify admission. A failure to read the gate blocks the build.
- After the push, `cd` is green, its `brew` job included, and the tap holds
  the tag `harness--vX.Y.Z` on a verified commit signed as the App, whose
  message ends with `Source: lifeosm/harness@<release commit>` and
  `Publisher: octomation/brew-action@<the version cd.yml pins>`;
  `catalog/harness/index.json` at that tag names the repository ID and release. A
  tap commit without the trailers, such as GoReleaser's
  `Brew formula update for …`, went around brew-action.
- If only the `brew` job failed, the release is out and stays: fix the
  cause, such as the App's installation or permissions on the tap or a
  closed gate, and run `gh run rerun <run-id> --failed`. It publishes the
  Formula the release job kept as the run's `homebrew` artifact and never
  runs GoReleaser again; the artifact lives 30 days.
- A published release is frozen; a missed fix ships in the next patch.
- [.github/self-control.md](.github/self-control.md) holds the checks a
  release leaves open: when to look, what proves it, what to do if it
  fails. An item goes once proven or filed as an issue; the file is public.

```sh
node .github/scripts/release.mjs check vX.Y.Z
git tag -s vX.Y.Z -F .agents/release/vX.Y.Z/annotation.txt && git tag -v vX.Y.Z && node .github/scripts/release.mjs check vX.Y.Z && git push --atomic origin main vX.Y.Z
gh run watch --exit-status "$(gh run list -w cd.yml -c "$(git rev-parse 'vX.Y.Z^{commit}')" -L 1 --json databaseId -q '.[0].databaseId')"
gh api repos/octolab/homebrew-tap/commits/harness--vX.Y.Z -q '.commit.verification.verified, .commit.message'
gh api -H 'Accept: application/vnd.github.raw' 'repos/octolab/homebrew-tap/contents/catalog/harness/index.json?ref=harness--vX.Y.Z' | jq -r '.written_by, .repository_id, .tag, .sha'
```

The note, `docs/changelog/vX.Y.Z.md`, has a `title: vX.Y.Z — Slogan.` in its
frontmatter and says only what users get; it becomes the GitHub release. Write it one
line per paragraph and per bullet, with no hard wrap: GitHub keeps the line
breaks of a release, and a note wrapped at 80 columns reads as a narrow
column beside an empty half of the page (v0.2.1).

<!-- hub:changelog v1 -->
### Changelog

Each stable release announces itself in the changelogs `octolab/changelog` and `octopot/kamil.samigullin.info` with `octomation/changelog-action`: the job `changelog` of `.github/workflows/cd.hub.yml`, which the release workflow calls after the release is published, writes one announcement of the tag in each and keeps the links of the other channels of the release in it, and the step `Link changelog` of `.github/workflows/cd.hub.yml` gives the other hubs the facts of the announcement in `octolab/changelog`, the changelog they link to (`.hub-links/changelog.json`). The showcase builds its feed and its pages from the announcements.

- The job `changelog` announces in every row of its list, `strategy.matrix.include`: add a row `- { owner: <owner>, repo: <name> }` to announce in one more changelog, delete its row to stop. The job is kept by hand in `cd.hub.yml` until the changelog skill takes it: its connect refuses the job for now. Keep `octolab/changelog` in the list, the changelog the other hubs link to: to stop announcing there, repoint the step `Link changelog` to another changelog first, then delete its row. Each row is a job of its own, `hub / Changelog (<owner>/<repo>)` in the run of the release: a rerun of the failed jobs runs only the changelogs that failed again, and `gh run rerun --job <job-id>` one of them, its `databaseId` in `gh run view <run-id> --json jobs`. The job waits for the job `links` and does not run when it fails, since an announcement is written once; a link step that fails leaves its link out of the announcement.
- Write the note of every release at `docs/changelog/vX.Y.Z.md`, or where the input `note` points: its first heading is `# vX.Y.Z — Slogan.`, the slogan at most 48 characters and the same as the title of the GitHub release. Front matter is optional: a `title` equal to the heading and a one-line `description` of at most 400 characters.
- The picture is `docs/public/thumb.png` of the common block: without it, or with one that fails, the announcement goes out without a picture.
- Set inputs only when needed, the same in the job `changelog` and the regions `hub:link:changelog` and `hub:check:changelog`: `notes-url` (the page of the note on the project's site, `{tag}` for the tag), `project` (the name in the changelog when it is not the repository name) and `note`.
- Before every tag, write its note and run `gh api repos/lifeosm/harness | npx --yes github:octomation/changelog-action#76d4071177d0a99efe8cc3e584a1cac0d59d0aa5 preview --tag vX.Y.Z --repository-file - --notes-url 'https://harness.octolab.org/changelog/{tag}/' --note 'docs/changelog/{tag}.md' # v0.6.0`; fix what it refuses and read its warnings. `preview` and the job `hub-check` of CI run locally with zero network calls from explicit JSON inputs (`--repository-file` / `event-file`) and read no changelog repository.
- Release from an annotated tag `vX.Y.Z` signed with a key GitHub verifies: the announcement refuses a lightweight or unverified tag, and an immutable release made from one keeps it.
- An announcement is written once: a rerun of the same release leaves it as it is; it writes a commit only to claim the name in the changelog's `ownership.yml` when the name has no line there yet, or to rewrite its own line's `owner/repo` label after a rename or transfer. When the announcement fails after the release is out, rerun the failed jobs of the run: `gh run rerun <run-id> --failed`. A run of the `Hubs` workflow by hand from `main` for a released stable tag whose note is in the tagged commit announces it too, with the links of that run, its rows named `Changelog (<owner>/<repo>)`: a tag announced already keeps its announcement.
- When the announcement is refused because the changelog does not admit this repository, its message carries the command for an owner of the changelog's organization (`PUB_CHANGELOG`, one key per repository, whatever projects it announces). Once it has run, rerun the failed job. When it is refused because the name is held by another repository in the changelog's `ownership.yml`, set the input `project` to another name, or ask a maintainer of the changelog to move the line.
<!-- /hub:changelog -->

<!-- hub:install v1 -->
### Install script

The release publishes this project's `install.sh` to the install hub with `octomation/install-action`: the job `install` of `.github/workflows/cd.hub.yml` (`command: publish`), after the step `Link install` wrote the facts of the card for the other hubs (`.hub-links/install.json`). The hub serves the script from its own site.

- Keep `.goreleaser.yml` at `version: 2`, with one archive layout from release to release. The action makes the script from `.goreleaser.yml` at the tag and checks every archive against the assets and the checksums file of the published release: keep the checksums file in the release.
- Set inputs only when needed, the same in `check`, `link` and `publish`: `since` (the oldest release the script installs), `version-command` (one of the binaries and plain arguments that print the version, such as `<binary> version`), `notice` (one line the hub shows by the command).
- `check` runs in CI (`hub-check`) with zero network calls from `event-file` (`${{ github.event_path }}`), parsing `.goreleaser.yml` directly without `cue` or catalog reads; `PUB_INSTALL` admission and `ownership.yml` stay enforced by `publish` and `vet`. To execute `version-command` locally against a snapshot build, run `goreleaser release --snapshot --clean`, then `npx -y github:octomation/install-action#c1f6e7e84fda32832e4e9ea0ec20ddca15bcd870 verify-dist --dist dist --path . # v0.6.0` with the same inputs.
- Publishing a released tag again (the `Hubs` workflow by hand, with the tag; empty is the latest stable release) rewrites the record from the repository as it is now; an older tag adds its version to the hub's history and leaves the current script as it is.
- When `publish` is refused because the hub does not admit this repository, its message carries the command for an owner of the hub's organization (`PUB_INSTALL`, one key per repository, whatever installers it publishes). Once it has run, rerun the failed job. When it is refused because the installer name is held by another repository in the hub's `ownership.yml`, set the input `name` to another name, or ask a maintainer of the hub to move the line.
<!-- /hub:install -->

## Commits

Conventional subjects in the style of `git log`, `type(scope): summary`, and
an optional short body on why. No attribution lines.
