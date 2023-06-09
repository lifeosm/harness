---
code: HRNS-1
id: I_kwDOV_KtYs8AAAABjX9JqQ
databaseId: 6668896681
number: 1
url: https://github.com/lifeosm/harness/issues/1
title: "cli: mark sessions and keep them as notes in the Logbook"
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
createdAt: 2026-11-28T17:22:47Z
updatedAt: 2026-11-28T17:22:48Z
lastEditedAt: null
closedAt: null
---

# cli: mark sessions and keep them as notes in the Logbook

## Motivation

A session with Claude Code or Codex ends and leaves nothing a person can review later: no verdict, no link between the session and the rules it ran under, no short record of what was decided. Later iterations want to learn from sessions (SIM, arXiv 2611.18856): which rule change helped, which failure repeats. They can only learn from what was recorded at the time, by the human, with its context. The first step is the smallest record that is worth keeping: the human's verdict and a note in the Logbook, a Sparkle vault.

## PoC

```bash
$ harness init
$ harness with claude            # any flags of claude or codex pass as is
… the session …
harness · claude 8a7cdce1 · @Development://harness
Result success / failure / [wip]: f
Why (optional): the tests were not run
$ harness wip
$ harness mark success 8a7c
```

## Acceptance criteria

- [ ] `harness init` creates `~/.config/harness/config.toml` with proposed project aliases, the Logbook with the Sparkle top level and the `Session` template, and installs the hooks into Claude Code and Codex with a backup of each settings file.
- [ ] Without the launcher token the hooks do nothing; `HARNESS=off` turns them off.
- [ ] `harness with claude|codex [args]` asks for the result after the agent exits, Enter keeps the current one, failure asks why; the exit code of the agent is kept.
- [ ] The root session gets one note on its first finished turn; subagents and nested `claude -p`, `codex exec` and `--resume` runs become its `threads`.
- [ ] The frontmatter holds `uid`, `title`, `project`, `session`, `result`; the rest is in a `json` block with the schema `harness/session@1`.
- [ ] A marked session gets a title and sections from one model in the background (OpenAI Responses with `store: false`, or Anthropic); the headings and their language come from the `Session` template; a failed summary is retried without asking again.
- [ ] Hand edits survive: an existing note, a given verdict, a title set by hand and sections edited by hand are not overwritten.
- [ ] `tests/e2e.sh` passes against the real `claude` and `codex` on temporary configs.

## Out of scope

Causes of failures, the weekly review of rules, the success rate, sessions started from the desktop apps and IDEs.
