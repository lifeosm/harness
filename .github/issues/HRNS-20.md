---
code: HRNS-20
id: I_kwDOV_KtYs8AAAABjhlWiw
databaseId: 6678992523
number: 20
url: https://github.com/lifeosm/harness/issues/20
title: "init: never overwrite an earlier backup"
issueType: Bug
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2026-11-29T12:58:57Z
updatedAt: 2027-01-02T13:33:45Z
lastEditedAt: 2027-01-02T13:33:44Z
closedAt: 2026-11-29T15:02:46Z
---

# init: never overwrite an earlier backup

## Problem

Before it writes `~/.claude/settings.json`, `~/.codex/hooks.json` or the config, harness copies the old file to `backups/<file>.<stamp>` in its state directory. The stamp has a resolution of one second, and the copy is written over any file of that name, so two writes of the same file within one second keep only the later copy: the state before the first write, the way back, is lost.

## PoC

```bash
$ harness hooks uninstall && harness hooks install
$ ls ~/.local/state/harness/backups/ | grep settings.json
settings.json.20261129T130512    # one copy: the file as it was before uninstall is gone
```

## Expected behavior

Every write leaves its own copy, and no copy is ever replaced by a later one.

## Acceptance criteria

- [x] Two writes of the same file within one second leave two distinct copies; tests cover the settings files and the config.
- [x] A copy is created only where no file exists, so an earlier copy is never overwritten.
- [x] A copy holds the exact bytes of the file it was taken from, and its name says which file that is; it is no more readable than that file.
- [x] A copy that cannot be written leaves the file it was to protect unchanged, and harness says why.

## Out of scope

How many copies are kept, listing them and bringing one back ([[HRNS-6]]).

<!-- 2026-11-29T15:30Z https://github.com/lifeosm/harness/issues/20#issuecomment-7257774351
Shipped in v0.2.1: https://github.com/lifeosm/harness/releases/tag/v0.2.1
-->

<!-- 2027-01-02T13:33Z https://github.com/lifeosm/harness/issues/20#issuecomment-8308012016
The v0.2.1 review added file permissions to the backup criteria. A backup must preserve the source file’s access restrictions as well as its contents.
-->
