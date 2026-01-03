---
code: HRNS-34
id: I_kwDOV_KtYs8AAAABuxYXQg
databaseId: 7433754434
number: 46
url: https://github.com/lifeosm/harness/issues/46
title: "resume: browse and filter sessions across agents in the terminal"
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
createdAt: 2027-01-01T17:20:44Z
updatedAt: 2027-01-02T13:34:05Z
lastEditedAt: 2027-01-02T13:34:05Z
closedAt: 2027-01-01T18:52:47Z
---

# resume: browse and filter sessions across agents in the terminal

## Motivation

When I return to a project I want to find the conversation I left unfinished, even if I forget which agent I used. Sessions from other repositories and background reviews get in the way. My Logbook already has the verdict I need to see.

## PoC

```sh
harness resume
harness resume --yolo
harness resume with codex
harness resume with --yolo agy
harness resume with claude
```

Start in a subdirectory, find a work in progress by title, inspect it and continue it. Switch to another project or look up a delegated review without learning another command.

Use `harness resume with codex` to start with the Codex filter. Switch agents in the browser if the conversation turns out to be in another CLI. Use `harness with codex resume <id>` for a direct native launch.

## Acceptance criteria

- [x] One keyboard-driven browser covers local Antigravity CLI, Codex and Claude Code. It starts with personal conversations in this project and shows agent, title, time and Logbook verdict. Sessions without a note are distinguishable from wip.
- [x] Support `harness resume [--yolo]` and `harness resume with [--yolo] <agy|codex|claude>`. The named agent is the initial filter. Load only its native catalog at startup, load others on demand and let reset restore the initial choice. Switching agents keeps the explicit permission mode and shows the selected agent before confirmation.
- [x] Reject missing or unknown agents, repeated or misplaced --yolo, native arguments, IDs and -- after the agent before loading history or launching anything. Show a short diagnostic on stderr with the correct browser form and a separate native alternative. Keep native argument forwarding exclusive to `harness with`.
- [x] Keep unavailable or partial sources distinct from an empty result. Allow recovery by switching agents. A failed launch check must leave the selection intact.
- [x] Search and combine filters for agent, project, origin, verdict and age in the terminal. A user can inspect the selected session, reset filters, recover from an empty result and cancel safely. Help, narrow terminals and NO_COLOR work.
- [x] Separate nested or delegated work, standalone batch runs and uncertain origins. A personal conversation remains findable after an agent reuses it. Do not guess a parent from time or directory.
- [x] Offer reversible archive and restore in harness. Preserve native history and notes. An archived session stays out of the default list on the next visit.
- [x] Continue the exact session in its working directory through the launcher. Keep the verdict, note identity, summary, child exit code and terminal restoration. Respect explicit --yolo and keep old resume commands working.
- [x] Retire Claude verdict tags, including the tag command and card option. Existing configs still load. Leave old tags and transcripts untouched. Cover the picker, adapters and launch with isolated tests.
- [x] Document the two command families, session matching and limits, error recovery and common workflows. Show a representative terminal screen with fictional data in the README and on the site.

## Out of scope

Deleting or archiving conversations in the agents themselves, importing remote sessions, changing transcript titles and rewriting existing notes. See [[HRNS-28]] for the earlier approach to displaying verdicts.

<!-- 2027-01-02T13:33Z https://github.com/lifeosm/harness/issues/46#issuecomment-8308016073
Verification for [v0.4.0](https://github.com/lifeosm/harness/releases/tag/v0.4.0)

- The isolated CLI tests check malformed commands without echoing the arguments, lazy source selection, switching after a failure, archive persistence, exact IDs and working directories, active sessions, signal handling and child exit codes.
- The browser tests render the [guide](https://harness.octolab.org/resume/) examples at two widths. Checked all four examples in Chromium at 320, 390, 700 and 1200 pixels.
- Browsed local history from a project subdirectory, verified personal and delegated results, opened details and actions and exited with terminal settings restored. The launcher tests use isolated histories.
-->
