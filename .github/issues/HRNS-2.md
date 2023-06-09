---
code: HRNS-2
id: I_kwDOV_KtYs8AAAABjX9N0Q
databaseId: 6668897745
number: 2
url: https://github.com/lifeosm/harness/issues/2
title: "ci: check the CLI on every push"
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
createdAt: 2026-11-28T17:22:53Z
updatedAt: 2026-11-28T17:22:53Z
lastEditedAt: null
closedAt: null
---

# ci: check the CLI on every push

## Motivation

The CLI runs inside every agent session of its user: a hook that panics or slows down hurts work that has nothing to do with harness. Each push should prove that the code is formatted, lint-clean and passes its tests, on the platform it ships for.

## PoC

```bash
$ gh run list -w ci.yml -b main -L 1
completed  success  ci  main  push
```

## Acceptance criteria

- [ ] `ci.yml` runs on every push and pull request: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, on a macOS runner.
- [ ] Every external action is pinned by SHA with its tag in a comment, and `node --test .github/scripts/*.test.mjs` checks it.
- [ ] The Pages checks keep running as they do now.

## Out of scope

`tests/e2e.sh`: it needs logged-in `claude` and `codex` and an API key, so it stays a local check before a release.
