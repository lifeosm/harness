---
code: HRNS-9
id: I_kwDOV_KtYs8AAAABjfalPg
databaseId: 6676718910
number: 9
url: https://github.com/lifeosm/harness/issues/9
title: "summary: show the summary being written, and let it go on in the background"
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
createdAt: 2026-11-29T08:41:15Z
updatedAt: 2026-12-03T11:10:55Z
lastEditedAt: 2026-12-03T11:10:55Z
closedAt: 2026-12-03T10:41:27Z
---

# summary: show the summary being written, and let it go on in the background

## Motivation

Today the launcher starts the summary detached and returns at once; the title and sections appear one or two minutes later (75 s for a real session at effort `max`). Nothing tells the human that the note is about to change, so it looks like a bug, and a note opened in an editor meanwhile can be edited while harness is about to write it. The fix is to stay with the human while the summary is written and show why, without making the terminal hostage to it.

## PoC

```text
 ◢ harness · ✔ success · Sandbox and Solver move
 ┃ ✔ read 8.4 MB · ✔ 137 turns, 181 KB, not cut
 ┃ ⠹ gpt-6-luna · effort max · 0:42 (usually about 1:10)
 ┗ esc continue in the background
```

```text
 ◢ harness · ✔ success · Sandbox and Solver move
 ┗ summary written in 1:15 · 61k in, 2.1k out
```

## Acceptance criteria

- [x] Marking success or failure writes `summary.status: "pending"` and a visible line in the note (outside the four sections, not counted as a hand edit) before the worker starts.
- [x] The worker stays a detached process; the launcher only watches it, through a state file the worker writes at each phase it really observes: reading, extracted, waiting for the model (with attempt and retry reason), writing, done or failed.
- [x] By default an interactive `harness with` waits; `[summary] wait = false`, `--no-wait` and a non-TTY return at once as today.
- [x] Esc and Ctrl-C detach and print where the summary will land; closing the terminal does not stop the worker; the exit code is the agent's.
- [x] With several sessions in one launch, all verdicts are asked first, then the summaries are watched together.
- [x] A summary job has a total deadline (5 minutes by default, configurable), retries included.
- [x] A failure shows its cause and the retry command, `harness summarize <id>`, in the card and in the note.
- [x] `[ui] motion = false` or `HARNESS_MOTION=0` gives append-only lines: no spinner, no ticking clock, no cursor movement.
- [x] The worker started by a launch summarizes its own sessions first; an orphaned `pending` note is still picked up afterwards.

## Out of scope

Cancelling a summary in flight; streaming the model's output; showing an estimate before enough summaries were measured.
