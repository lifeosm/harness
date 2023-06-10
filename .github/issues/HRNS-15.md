---
code: HRNS-15
id: I_kwDOV_KtYs8AAAABjfazWA
databaseId: 6676722520
number: 15
url: https://github.com/lifeosm/harness/issues/15
title: "init: propose aliases for workspace roots"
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
createdAt: 2026-11-29T08:41:41Z
updatedAt: 2026-11-29T08:41:42Z
lastEditedAt: null
closedAt: null
---

# init: propose aliases for workspace roots

## Motivation

`harness init` proposes aliases for each checkout and vault, but not for the folders that hold them, so a session started in `~/Development` itself is recorded as `~/Development` instead of `@Development`.

## PoC

```bash
$ harness init
…
+ "~/Development" = "@Development"
+ "~/Development/public/lifeosm/harness" = "@Development://harness"
Add 168 proposed project aliases? [y/N]
```

## Acceptance criteria

- [ ] `init` proposes an alias for each root it scans, next to the aliases of its repositories; the longest matching prefix still wins.
- [ ] Matching respects path boundaries: `~/Development2` does not match `~/Development`.
- [ ] Nothing is written without a yes; existing aliases are not changed.

## Out of scope

Rewriting `project` in existing notes.
