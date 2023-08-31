---
code: HRNS-25
id: I_kwDOV_KtYs8AAAABjvKa0w
databaseId: 6693231315
number: 25
url: https://github.com/lifeosm/harness/issues/25
title: "with: link codex sessions while keeping the shared app server"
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
createdAt: 2026-11-30T09:36:31Z
updatedAt: 2026-11-30T09:36:44Z
lastEditedAt: 2026-11-30T09:36:44Z
closedAt: null
---

# with: link codex sessions while keeping the shared app server

## Motivation

[[HRNS-24]] links Codex sessions by running them without the shared background server, and those sessions lose what the server gives: leaving the task running on exit, `/rc`, `codex queue`, the shared MCP pool. A user who needs them now chooses between them and a recorded session. The hook cannot link a session on the server by itself: it gets the server's environment, and its input names no client. The launcher can: it may create the thread itself, so the session id is known before the first hook runs.

## PoC

```bash
$ harness with codex
# 1. harness asks the server for a new thread over its control socket (`thread/start`) and gets its id
# 2. harness records id -> launch token
# 3. harness runs `codex resume <id>`: the TUI attaches to that thread on the shared server
# 4. the hook of the thread finds the launch by the session id, no token in the environment needed
```

A sketch from the app-server protocol of Codex 0.172.0 (`codex-rs/app-server`, docs "app-server"), not tried.

## Acceptance criteria

- [ ] Investigation, before code, with the Codex version and the date in a dated spec in `docs/specs/`: whether the control socket and `thread/start` are meant for other clients and how stable they are (the protocol is marked experimental); whether a TUI attaches to an empty thread with `resume` and runs its first turn and `Stop` as usual; what happens to `/new`, `/resume` and `/fork` inside that TUI, to subagent threads, and to two clients of one thread; what the user sees that differs from a plain `codex`.
- [ ] The spec ends with a decision: go, with the cases that stay unlinked, or no-go, with the reason. A no-go closes this issue as not planned.
- [ ] On go: with the config key of [[HRNS-24]] set to keep the server, `harness with codex` links its sessions this way; a thread it cannot link is named in the line of [[HRNS-21]]; a hook still reads only local files and returns at once.
- [ ] On go: tests cover the mapping and its cleanup; the release issue lists the manual scenario with the server running.

## Out of scope

Guessing the session by folder, time or process; changing the server, its configuration or the hook trust in `~/.codex/config.toml`; sessions not started by `harness with`.
