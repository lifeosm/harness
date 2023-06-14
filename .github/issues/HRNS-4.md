---
code: HRNS-4
id: I_kwDOV_KtYs8AAAABjX9URw
databaseId: 6668899399
number: 4
url: https://github.com/lifeosm/harness/issues/4
title: "release: v0.1.0"
issueType: Task
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: CLOSED
stateReason: NOT_PLANNED
duplicateOf: null
createdAt: 2026-11-28T17:23:01Z
updatedAt: 2026-11-29T12:58:48Z
lastEditedAt: 2026-11-29T12:57:39Z
closedAt: 2026-11-29T12:58:48Z
---

# release: v0.1.0

## Motivation

The first release turns iteration 1 into something to install and upgrade, and the site stops saying "in design" for the part that ships. A release is a curated note plus a signed tag; what can be checked by a machine is checked before the tag, what needs a real terminal is checked by hand.

## PoC

```bash
$ git tag -s v0.1.0 -F .agents/release/v0.1.0/annotation.txt && git tag -v v0.1.0 && git push --atomic origin main v0.1.0
$ gh release view v0.1.0 --json name,assets -q '.name, .assets[].name'
```

## Acceptance criteria

- [x] The release commit `chore(release): prepare v0.1.0` adds the note and updates the site, README and AGENTS.md with the Releasing section; the version was already 0.1.0 from the feature commit. (Amended on 2026-11-29 to what shipped.)
- [ ] `cargo test`, clippy and `tests/e2e.sh` with a key pass on the candidate commit.
- [ ] The manual scenarios pass in a real terminal, each recorded with the date and the build:
  - [ ] M1: a Claude session marked success gets its title and sections.
  - [ ] M2: Codex before trusting the hooks warns and writes nothing; after trusting, as M1.
  - [ ] M3: `/clear` in Claude gives two notes and two questions.
  - [ ] M4: `/resume` inside Claude asks about that session with its result as the default; Enter changes nothing.
  - [ ] M5: Ctrl-C interrupts the agent, not harness; Ctrl-C at the question leaves the note `wip`.
  - [ ] M6: `-c`, `codex resume --last` and the bypass flags work as without harness.
  - [ ] M7: a terminal closed mid-session leaves a `wip` note that `harness wip` lists and `harness mark` marks.
  - [ ] M8: sections edited by hand survive a new summary; a Russian `Session` template gives a Russian summary.
- [x] After the push: `cd` is green, the release has both archives and `checksums.txt`, the tap commit is signed by the App, `brew install octolab/tap/harness` works on this Mac and the hooks point to it. (Amended on 2026-11-29: in v0.1.0 the hooks pointed to the versioned Cellar path; v0.1.1 points them to `/opt/homebrew/bin/harness`, and v0.2.0 was checked so.)
- [ ] The summaries use API keys created for harness, not the keys of Sushi.

## Out of scope

Iteration 2: causes, the review of rules, the success rate.

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/4#issuecomment-7256177105
v0.1.0 was released on 2026-11-28: https://github.com/lifeosm/harness/releases/tag/v0.1.0

Its `tests/e2e.sh` run with a key, the manual scenarios M1–M8 and the keys check were never recorded with a date and a build, so they stay unticked and are not claimed. v0.1.0 is frozen, and in v0.2.0 the card replaced the line prompt those scenarios were written for; the manual checks continue in #16. Closed as not planned: superseded by #16.
-->
