---
code: HRNS-16
id: I_kwDOV_KtYs8AAAABjfa1rQ
databaseId: 6676723117
number: 16
url: https://github.com/lifeosm/harness/issues/16
title: "release: v0.2.0"
issueType: Task
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-11-29T08:41:46Z
updatedAt: 2026-11-29T12:57:31Z
lastEditedAt: 2026-11-29T12:57:31Z
closedAt: null
---

# release: v0.2.0

## Motivation

v0.1 proved the loop: mark a session, keep it as a note, summarize it. Using it on real sessions showed the seams: a typed prompt at the end, a summary that appears minutes later without a word, a title that ignores the session's name, and a note that cannot say what its summary saw, cost or was asked. v0.2.0 polishes the proof of concept along those seams; its note is titled `v0.2.0 — A clear finish.`

## PoC

```bash
$ node .github/scripts/release.mjs check v0.2.0
$ git tag -s v0.2.0 -F .agents/release/v0.2.0/annotation.txt && git tag -v v0.2.0 && git push --atomic origin main v0.2.0
```

## Acceptance criteria

- [x] Done in this order (data first, HRNS-8 and HRNS-9 not in parallel): [[HRNS-10]], [[HRNS-14]], [[HRNS-9]], [[HRNS-8]], [[HRNS-12]], [[HRNS-11]], [[HRNS-13]], [[HRNS-15]].
- [x] The note `docs/changelog/v0.2.0.md`, titled `v0.2.0 — A clear finish.`, says only what users get.
- [x] `chore(release): prepare v0.2.0` sets the version, adds the note and brings the site, README and AGENTS.md in line.
- [ ] `cargo test`, clippy and `tests/e2e.sh` with a key pass on the candidate commit.
- [ ] The manual scenarios pass in a real terminal, each recorded with the date and the build:
  - [ ] M1: success and failure in the card; Esc and Ctrl-C leave the note as it was.
  - [ ] M2: the summary is watched to the end; Esc detaches; a closed terminal does not stop it.
  - [ ] M3: a missing key and a broken prompt fail visibly with a retry command.
  - [ ] M4: `/rename` in Claude and in Codex gives the title; a title typed in the note survives.
  - [ ] M5: a v0.1 note adapted by hand reads as a v0.2 note; hand-edited sections survive a new summary.
  - [ ] M6: `NO_COLOR`, `TERM=dumb`, a narrow terminal and `motion = false`.
  - [ ] M7: a Russian template gives Russian headings and the prompt records them.

## Out of scope

The transcript archive ([[HRNS-7]]), the settings backups ([[HRNS-6]]) and remote or headless sessions ([[HRNS-17]]); map-reduce, tool ledger and subagents in the summary; prices; causes, the weekly review and the success rate.
