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
updatedAt: 2026-11-29T14:48:06Z
lastEditedAt: 2026-11-29T14:48:05Z
closedAt: null
---

# hooks: keep a bounded history of the settings backups

## Motivation

Before every write to `~/.claude/settings.json` or `~/.codex/hooks.json`, `harness init` and `harness hooks install|uninstall` copy the old file to `~/.local/state/harness/backups/<file>.<timestamp>`. Nothing ever removes them: each change of the hooks or an upgrade that moves the binary adds two files forever (since v0.2.1 a reinstall that changes nothing adds none). Nor can the user see what a copy holds or bring one back without reading JSON by hand. A backup is worth keeping only while it can still be the way back.

## PoC

```bash
$ harness hooks backups
settings.json  2026-11-28 21:10  hooks: LifeOS Harness → /opt/homebrew/bin/harness
settings.json  2026-11-28 20:23  hooks: LifeOS Harness → /opt/homebrew/Cellar/harness/0.1.0/bin/harness
hooks.json     2026-11-28 21:10  …
$ harness hooks restore settings.json 2026-11-28T20:23
```

## Acceptance criteria

- [ ] At most N copies are kept per file (5 by default, `[hooks] backups = N` in the config); the oldest go first, after a new copy is written.
- [ ] A copy is written only when the file changes, as now; a write that fails leaves the copies as they were.
- [ ] `harness hooks backups` lists the copies per file, newest first, with what the harness hooks in each pointed to.
- [ ] `harness hooks restore <file> [<timestamp>]` puts a copy back, after copying the current file first; without a timestamp it takes the newest.
- [ ] README says where the copies live and how many are kept.

## Out of scope

Backups of files other than the two settings files; versioning them in git.
