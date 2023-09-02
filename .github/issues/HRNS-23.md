---
code: HRNS-23
id: I_kwDOV_KtYs8AAAABjuztYw
databaseId: 6692859235
number: 23
url: https://github.com/lifeosm/harness/issues/23
title: "with: --yolo runs either agent without approvals or sandbox"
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
createdAt: 2026-11-30T09:15:06Z
updatedAt: 2026-11-30T12:20:26Z
lastEditedAt: 2026-11-30T12:19:49Z
closedAt: 2026-11-30T12:20:26Z
---

# with: --yolo runs either agent without approvals or sandbox

## Motivation

Each agent has its own long flag to run without approvals: Claude Code `--dangerously-skip-permissions`, Codex `--dangerously-bypass-approvals-and-sandbox` (and a `--yolo` that its `--help` does not list). They are easy to get wrong: `harness with codex yolo` passes `yolo` as the first prompt and starts Codex with the usual sandbox and approvals. One option of harness for both agents is easier to remember. Recording the mode a session ran in is [[HRNS-26]].

## PoC

```bash
$ harness with codex yolo            # today: Codex gets the prompt "yolo", the sandbox stays on
$ harness with --yolo codex          # expected: codex --dangerously-bypass-approvals-and-sandbox
$ harness with --yolo claude         # expected: claude --dangerously-skip-permissions
```

## Acceptance criteria

- [x] Investigation, before code, in the spec of [[HRNS-24]] or one of its own: the documented flag of each agent (Claude Code bypasses permission checks; Codex bypasses approvals and its sandbox), where it goes when a subcommand follows (`codex resume`, `codex exec`), and what a repeat does (Codex refuses it; Claude Code accepts it).
- [x] `harness with --yolo claude|codex [args]` adds the agent's documented flag, not an undocumented alias, as the first argument. Nothing is added when the arguments before `--` already carry it or its alias (`--yolo` for Codex), so Codex never sees a repeat.
- [x] harness reads its own options only before the agent; everything after the agent goes to it as is. Today clap also takes `--no-wait` and `--help` after the agent (`harness with codex --help` prints harness's help); a `try_parse_from` test pins the new rule.
- [x] `harness with --help` and the README show `--yolo` and say plainly what it turns off for each agent.
- [x] Unit tests cover the arguments for both agents, with the flag given and not, its alias, `--`, and a subcommand. No end-to-end run with a real model goes without its sandbox: the stand-in agent checks the arguments.

## Out of scope

Recording the mode in the note ([[HRNS-26]]); shell completion ([[HRNS-27]]); making the mode a default in the config; carrying the mode into the printed resume command.

<!-- 2026-11-30T11:57Z https://github.com/lifeosm/harness/issues/23#issuecomment-7277759906
Known limits of v0.2.2, accepted for the patch:
- The line `harness: --yolo left out: <why>` is printed before the agent starts, so Codex's TUI takes the screen right after it and the line is easy to miss until exit. Repeating it after the agent exits is a candidate for v0.3.
- Any argument before `--` that starts with `-a` counts as a choice of approvals, an option's value included (`-C -abc`); `--yolo` is then left out, with its line. The failure is the safe one: the agent keeps its checks.
-->
