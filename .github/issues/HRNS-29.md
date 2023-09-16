---
code: HRNS-29
id: I_kwDOV_KtYs8AAAABk2BK0Q
databaseId: 6767528657
number: 29
url: https://github.com/lifeosm/harness/issues/29
title: "store: commit the changes harness makes to the Logbook"
issueType: Feature
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-12-03T11:36:10Z
updatedAt: 2026-12-03T11:36:10Z
lastEditedAt: null
closedAt: null
---

# store: commit the changes harness makes to the Logbook

## Motivation

harness creates and rewrites notes in the Logbook (`memory` in the config): the note on the first turn, the verdict after the card, the summary from the worker, a title from the session name. When the Logbook is a git repository, none of it reaches its history: the changes pile up as uncommitted files, and nobody can tell later what harness wrote, when, and what a person changed by hand. On 2026-12-03 the live Logbook held one commit and dozens of untracked or modified notes. The history should keep itself, with no step for the user.

## PoC

```bash
$ harness with claude          # marked success, the summary lands
$ git -C ~/Reflection/Logbook log --oneline -3
5f1c2aa harness: summary of claude-0943d5f4 (success)
9b03e11 harness: success for claude-0943d5f4
41d7e8c harness: new note claude-0943d5f4
```

The messages and the grain of the commits (one per write, or one per launch) are for the spec to settle.

## Acceptance criteria

- [ ] Investigation, before code, with the git version and the date in a dated spec in `docs/specs/`: which writes of harness get a commit and when (a hook stays silent and fast, so it never runs git: the note it creates is committed later by the launcher, the worker or `harness mark`); one commit per write or per launch; the message; the author and committer; signing that may ask for a passphrase or a touch; a Logbook that is not a git repository, a detached HEAD, a rebase or merge in progress, a held `index.lock`, another tool committing the same folder (the Obsidian Git plugin); two launches and a worker writing at once.
- [ ] harness commits only the files it wrote, by path, and never stages or commits anything else of the user, even in the same folder; a note the person also edited by hand is committed as it is on disk.
- [ ] It works by itself when the Logbook is a git repository, with a config key to turn it off; a Logbook that is not one is left as it is, without a warning on every launch.
- [ ] Silent and bounded: a commit that fails or does not end within its time goes to `harness.log` and is retried by the next write; the verdict, the note and the exit code stay as they are; nothing blocks on a passphrase prompt.
- [ ] harness never pushes, never rewrites history and never touches branches.
- [ ] Tests cover a repository, a plain folder, a foreign staged change that stays staged and out of the commit, a held lock, and two writers; `tests/e2e.sh` checks the log of a temporary Logbook after a marked session with a summary.

## Out of scope

Pushing or syncing the Logbook; reading git history for silence detection, which is a planned feature of its own; versioning the transcripts of the agents.
