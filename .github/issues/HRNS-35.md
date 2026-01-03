---
code: HRNS-35
id: I_kwDOV_KtYs8AAAABu-P_yw
databaseId: 7447248843
number: 47
url: https://github.com/lifeosm/harness/issues/47
title: "resume: find personal conversations hidden by the origin filter"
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
createdAt: 2027-01-02T10:52:21Z
updatedAt: 2027-01-02T10:52:22Z
lastEditedAt: null
closedAt: null
---

# resume: find personal conversations hidden by the origin filter

## Motivation

A developer returning to an older project can see an empty Personal list even though the agent still offers the conversation. Switching to All origins also brings back background work. The browser in [[HRNS-34]] should help find the right conversation and explain what the filters hide.

## PoC

```sh
harness resume with agy
harness resume with --yolo agy
harness resume with codex
harness resume with claude
```

Open a project with interactive Antigravity sessions from before harness tracked them. Find one by title, inspect why it appears and press Tab. Repeat with a search that matches only a hidden session. The number of additional matches should agree with the list after Tab.

## Acceptance criteria

- [ ] Recognize likely personal Antigravity conversations when local interactive history matches the exact conversation and project. Explain the inference in details. Missing, corrupt or conflicting evidence leaves uncertain sessions discoverable under Unknown.
- [ ] Preserve manual choices, archive state, tracked roots, batch runs, linked tasks and launch safeguards. History alone cannot add a session, change its working directory or expose prompt text.
- [ ] In Personal, show how many additional sessions Tab reveals with the other filters and search unchanged. Explain an empty result, distinguish loading and source failures and keep the hint usable in narrow terminals.
- [ ] Check Codex and Claude Code against their native records. Cover personal, delegated, batch and uncertain origins where supported. Keep IDs, projects, titles and verdicts consistent across filtering and selection.
- [ ] Exercise all three catalogs with isolated tests and verify the terminal experience with and without `--yolo`. Update the CLI guide and site.

## Out of scope

Rewriting agent history, generating missing notes, guessing from titles or session length, and running a background indexer.
