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
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2026-11-28T17:22:47Z
updatedAt: 2027-01-02T13:32:06Z
lastEditedAt: 2027-01-02T13:32:06Z
closedAt: 2026-11-29T12:57:58Z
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

- [x] `harness init` creates `~/.config/harness/config.toml` with proposed project aliases, the Logbook with the Sparkle top level and the `Session` template, and installs the hooks into Claude Code and Codex with a backup of each settings file.
- [x] Without the launcher token the hooks do nothing; `HARNESS=off` turns them off.
- [x] `harness with claude|codex [args]` asks for the result after the agent exits, Enter keeps the current one, failure asks why; the exit code of the agent is kept.
- [x] The root session gets one note on its first finished turn; subagents and nested `claude -p`, `codex exec` and `--resume` runs become its `threads`.
- [x] The frontmatter holds `uid`, `title`, `project`, `session`, `result`; the rest is in a `json` block with the schema `harness/session@1`.
- [x] A marked session gets a title and sections from one model in the background (OpenAI Responses with `store: false`, or Anthropic); the headings and their language come from the `Session` template; a failed summary is retried without asking again.
- [x] Hand edits survive: an existing note, a given verdict, a title set by hand and sections edited by hand are not overwritten.
- [x] `tests/e2e.sh` passes against the real `claude` and `codex` on temporary configs.

## Out of scope

Causes of failures, the weekly review of rules, the success rate, sessions started from the desktop apps and IDEs.

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/1#issuecomment-7256172738
Shipped in v0.1.0: https://github.com/lifeosm/harness/releases/tag/v0.1.0

Checked against v0.2.0 on 2026-11-29. Two criteria are amended to what v0.2.0 changed: the `harness` field and the resume command in the frontmatter, and which failed summaries retry by themselves.
-->

<!-- 2027-01-02T13:32Z https://github.com/lifeosm/harness/issues/1#issuecomment-8307982528
In v0.2.0, notes gained the `harness` field for the creating version and `session` became the resume command (#14). Automatic retries were limited to transient failures such as network errors, HTTP 429 or 5xx responses and deadlines. Other failures wait for a new verdict or `harness summarize <id>`.
-->
