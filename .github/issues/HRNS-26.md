---
code: HRNS-26
id: I_kwDOV_KtYs8AAAABjvUDkw
databaseId: 6693389203
number: 26
url: https://github.com/lifeosm/harness/issues/26
title: "note: record the permission mode a session ran in"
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
createdAt: 2026-11-30T09:45:46Z
updatedAt: 2027-01-02T13:33:11Z
lastEditedAt: 2027-01-02T13:33:11Z
closedAt: null
---

# note: record the permission mode a session ran in

## Motivation

A session run without approvals or without a sandbox fails and succeeds for other reasons than one that asks before each step. Reviews of the notes can compare them only if the note says which mode the session ran in, whether the user chose it with `harness with --yolo` ([[HRNS-23]]), with the agent's own flag, or in the agent's configuration. Split from [[HRNS-23]]: the option is small, the record needs facts that are not settled.

## PoC

```yaml
# frontmatter of a note, the field name to be set by the spec
permissions: bypass        # approvals off; sandbox: off
```

## Acceptance criteria

- [ ] Investigation, before code, with the versions and the date in a dated spec in `docs/specs/`: where each agent records the mode of a session (hook input, transcript), for the agent's flag and for its configuration, and how it changes on resume or within a session. Codex's hook `permission_mode` alone does not show the sandbox: `-a never -s read-only` reads as `bypassPermissions` (`codex-rs/core/src/hook_runtime.rs`, `rust-v0.172.0`), so approvals and sandbox are separate facts.
- [ ] The note records the mode as the spec defines it: approvals and sandbox apart, `unknown` when it cannot be read, and a rule for a mode that changes within the session.
- [ ] The field is optional and additive under `harness/session@1` (decision D21 in `.github/reports/20261129T103625Z.md`): notes without it read as before, a fixture of an old note proves it.
- [ ] Test Antigravity CLI, Codex and Claude Code with native flags, configuration, a normal resume without a bypass, `harness with --yolo`, `harness resume --yolo` and an unreadable mode. Distinguish a requested bypass from the effective permissions. If the Antigravity capability check fails ([[HRNS-33]]), the request alone must never count as a bypass.

## Out of scope

Comparing outcomes by mode (the weekly review is a plan); changing the mode of a session; the `--yolo` option itself ([[HRNS-23]]).
