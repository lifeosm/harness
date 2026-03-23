# harness.octolab.org

A landing page about harness and its changelog, on Next.js 16 exported as
static files for GitHub Pages. No docs theme yet, and Nextra can come in when
there are guides to write.

## Run locally

Use Node 24 (the CI version). From the repository root:

```sh
./Taskfile docs install           # npm ci, skipped while the lockfile is unchanged
./Taskfile docs dev               # http://localhost:3000, with hot reload
./Taskfile docs publish -- serve  # the static export, served as Pages serves it, at http://localhost:4173
```

`publish` builds for `https://harness.octolab.org/` unless `SITE_URL` says
otherwise. To smoke-test the local copy, build it for its own address:

```sh
SITE_URL=http://localhost:4173/ ./Taskfile docs publish -- serve
node .github/scripts/site.mjs smoke http://localhost:4173/ --retries 0   # in another terminal
```

## Edit the content

| Location | Purpose |
| --- | --- |
| `content.mjs` | Every word of the page: problems, the loop, principles, the two agents, the roadmap, LifeOS |
| `app/page.jsx` | The order of the sections and their markup |
| `app/globals.css` | Palette, layout and the CSS animations |
| `app/layout.jsx` | Fonts, title, description and social metadata |
| `app/resume/` | Session browser guide. Regenerate the fictional terminal examples with `UPDATE_RESUME_SCREENS=1 cargo test guide_screens_match_the_browser` from the repository root. Keep the README example in sync with `sessions.wide`. |
| `app/declaude/page.jsx` | Why the project recommends Antigravity CLI and Codex, and how Claude Code compatibility works |
| `app/not-found.jsx` | The 404 page |
| `app/changelog/page.jsx` | `/changelog/`: every release, newest first, with its slogan and description |
| `app/changelog/[tag]/page.jsx` | `/changelog/vX.Y.Z/`: one release note; a tag without a note is the 404 |
| `changelog/vX.Y.Z.md` | The release notes, the same files that become the GitHub releases |
| `notes.mjs` | Reads the notes at build time; the newest one is the version the site names and links to |
| `components/note.jsx` | Renders a note, and the bar and footer of the changelog pages |
| `components/starfield.jsx` | The canvas sky: warp on scroll, parallax on pointer, comets |
| `components/orbit.jsx` | Antigravity and Codex orbiting the harness core |
| `components/loop.jsx` | The five stages of the loop |
| `components/terminal.jsx` | The released CLI on sample sessions |
| `components/effects.jsx` | Reveal on scroll, decoding headings, progress beam, pointer glow, tilt |
| `public/thumb.png` | The social preview and the picture of the release announcement, rendered from `scripts/thumb.html` |

v0.5.0 tracks Antigravity CLI and Codex and retains Claude Code compatibility.
Keep samples of future features labelled as plans. Check facts about each
agent against its documentation before stating them.

Every animation stops under `prefers-reduced-motion: reduce`: the canvas
draws one frame, the loop and the terminal show their content at rest. Keep
it so for anything new.

## Social preview

`public/thumb.png`, 1200×630, is the og:image of every page and the picture
the `changelog` job of `cd.yml` announces a release with. It is rendered from
`scripts/thumb.html` with headless Chrome. playwright-core is not a dependency of the site:

```sh
PLAYWRIGHT_CORE=/path/to/node_modules/playwright-core/index.mjs \
CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
node docs/scripts/thumb.mjs
```

## First deployment

The workflow refuses to build while GitHub disagrees with
[`.github/settings.json`](../.github/settings.json), so Pages is set up before
the first push to `main`. DNS is already in place: `harness.octolab.org` is a
CNAME of `lifeosm.github.io`, and the domain is verified for the organization.

1. Turn Pages on, built by GitHub Actions:
   `gh api -X POST repos/lifeosm/harness/pages -f build_type=workflow`
2. Set the custom domain:
   `gh api -X PUT repos/lifeosm/harness/pages -f cname=harness.octolab.org`
3. Wait for the certificate (`gh api repos/lifeosm/harness/pages --jq .https_certificate.state`
   says `approved`), then enforce HTTPS:
   `gh api -X PUT repos/lifeosm/harness/pages -F https_enforced=true`
4. Require actions pinned by SHA, as the workflows are:
   `gh api -X PUT repos/lifeosm/harness/actions/permissions -F enabled=true -f allowed_actions=all -F sha_pinning_required=true`
5. Push `main`, or run `gh workflow run cd.docs.yml -f reason="first deployment"`.

Then `node .github/scripts/site.mjs doctor` should report nothing to fix.
Until step 3 is done, the build stops at "Check the Pages settings".

## Domain

The site is served from `harness.octolab.org`. The build bakes the domain into
metadata, so `pages.cname` in [`.github/settings.json`](../.github/settings.json)
and Settings → Pages → Custom domain must agree: the workflow stops while they
differ. To change it, update both, then `gh workflow run cd.docs.yml -f reason="domain change"`.

`node .github/scripts/site.mjs doctor` checks the Pages settings, the
workflows and the live site, and prints the command that fixes each problem.
