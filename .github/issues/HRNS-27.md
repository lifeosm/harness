---
code: HRNS-27
id: I_kwDOV_KtYs8AAAABjvUIqQ
databaseId: 6693390505
number: 27
url: https://github.com/lifeosm/harness/issues/27
title: "cli: shell completion for harness and the agent behind harness with"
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
createdAt: 2026-11-30T09:45:50Z
updatedAt: 2026-11-30T09:45:51Z
lastEditedAt: null
closedAt: null
---

# cli: shell completion for harness and the agent behind harness with

## Motivation

`harness with claude` and `harness with codex` take the agent's arguments, so the shell completes neither harness's own commands nor the agent's: the user loses the completion they had with the plain agent. Codex ships its own (`codex completion zsh`); Claude Code 2.1.332 has none. harness knows something the agents' completion does not: the sessions in its notes, with their titles.

## PoC

```bash
$ harness <TAB>                       # with  mark  summarize  hooks  init …
$ harness with <TAB>                  # claude  codex  --no-wait  --yolo
$ harness with codex <TAB>            # Codex's own completion, as after `codex`
$ harness with claude --resume <TAB>  # sessions from the notes, titles as descriptions
```

## Acceptance criteria

- [ ] `harness completion zsh` prints the completion of harness's commands, options and agent names (`clap_complete`, the clap family harness already uses).
- [ ] After `harness with [options] <agent>`, completion is the agent's own when the shell has it, as zsh does after `sudo` or `env`; with none (Claude Code), harness completes a few common flags.
- [ ] `--resume` of Claude Code, `resume` of Codex and `harness mark … <session>` complete session ids from the notes with their titles; reading the notes stays fast on a Logbook of thousands of notes.
- [ ] The Homebrew formula installs the zsh completion; the README shows how to load it otherwise. bash and fish follow only if the work is the same.
- [ ] Tests check the generated script and the session list; the delegation is checked by hand in zsh.

## Out of scope

The aliases of [[HRNS-5]] (this works with or without them); completion of the agents' own subcommands beyond what they ship.
