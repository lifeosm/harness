---
code: HRNS-6
id: I_kwDOV_KtYs8AAAABjYxfHg
databaseId: 6669754142
number: 6
url: https://github.com/lifeosm/harness/issues/6
title: "hooks: keep a bounded history of the settings backups"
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
createdAt: 2026-11-28T18:45:25Z
updatedAt: 2027-01-02T13:33:00Z
lastEditedAt: 2027-01-02T13:33:00Z
closedAt: null
---

# hooks: keep a bounded history of the settings backups

## Motivation

When harness changes an existing hook file or its own configuration, it saves the previous contents in `~/.local/state/harness/backups/`. Copies accumulate under four names, `agy-hooks.json` for Antigravity, `hooks.json` for Codex, `settings.json` for Claude Code and `config.toml` for harness. Users must inspect and restore these copies by hand.

The default source paths are `~/.gemini/config/hooks.json`, `~/.codex/hooks.json`, `~/.claude/settings.json` and `~/.config/harness/config.toml`. Reinstalling unchanged hooks must leave the backup directory untouched. A backup is worth keeping only while it can still be the way back.

## PoC

```bash
$ harness hooks backups
settings.json  20261128T211000  hooks: LifeOS Harness → /opt/homebrew/bin/harness
settings.json  20261128T202300  hooks: LifeOS Harness → /opt/homebrew/Cellar/harness/0.1.0/bin/harness
hooks.json     20261128T211000  …
$ harness hooks restore settings.json 20261128T202300
```

## Acceptance criteria

- [ ] At most N copies are kept per file (5 by default, `[hooks] backups = N` in the config); the oldest go first, after a new copy is written.
- [ ] A copy is written only when the file changes, as now; a write that fails leaves the copies as they were.
- [ ] `harness hooks backups` lists the copies per file, newest first, with the target of each harness hook. Identify configuration copies without printing their contents.
- [ ] `harness hooks restore <file> [<stamp>]` puts a copy back, after copying the current file first; without a stamp it takes the newest. Accept the numeric suffix that distinguishes copies made in the same second.
- [ ] Test all four files, including two backups in one second. Restoring Antigravity hooks must leave Codex hooks untouched and vice versa.
- [ ] README says where the copies live and how many are kept.

## Out of scope

Backups of files other than these four files; versioning them in git.
