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
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2026-11-28T17:22:53Z
updatedAt: 2026-11-29T12:58:02Z
lastEditedAt: 2026-11-29T12:57:34Z
closedAt: 2026-11-29T12:58:02Z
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

- [x] `ci.yml` runs on every push and pull request to `main` that touches the CLI (`src/**`, `Cargo.toml`, `Cargo.lock`, `rustfmt.toml`, `ci.yml`), and on dispatch: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, on a macOS runner; a newer push to the same ref cancels the run in progress. (Amended on 2026-11-29 to what shipped.)
- [x] Every external action is pinned by SHA with its tag in a comment, and `node --test .github/scripts/*.test.mjs` checks it.
- [x] The Pages checks keep running as they do now.

## Out of scope

`tests/e2e.sh`: it needs logged-in `claude` and `codex` and an API key, so it stays a local check before a release.

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/2#issuecomment-7256176119
Shipped in v0.1.0: https://github.com/lifeosm/harness/releases/tag/v0.1.0

The first criterion is amended to what shipped: CI runs only for changes to the CLI, and a newer push cancels the run in progress. The last green run is 46260892750 on the v0.2.0 release commit.
-->
