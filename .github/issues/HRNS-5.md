---
code: HRNS-5
id: I_kwDOV_KtYs8AAAABjX9XsA
databaseId: 6668900272
number: 5
url: https://github.com/lifeosm/harness/issues/5
title: "cli: shell integration to run claude and codex through harness with"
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
createdAt: 2026-11-28T17:23:06Z
updatedAt: 2026-11-30T09:46:20Z
lastEditedAt: 2026-11-30T09:46:20Z
closedAt: null
---

# cli: shell integration to run claude and codex through harness with

## Motivation

`harness with claude` is long to type, and a session started as plain `claude` is not tracked. The user wants to wire it into their dotfiles once: `claude` and `codex` in an interactive shell go through the launcher, while scripts and other tools still get the plain binaries. harness should print that wiring, so dotfiles stay a single line.

## PoC

```bash
$ harness shell zsh
alias claude='harness with claude'
alias codex='harness with codex'
$ echo 'eval "$(harness shell zsh)"' >> ~/.zshrc
```

## Acceptance criteria

- [ ] `harness shell zsh|bash|fish` prints aliases or functions for `claude` and `codex` that call `harness with`; nothing else.
- [ ] The output works with `eval` and does not recurse: the launcher runs the binaries from `PATH`, not the aliases.
- [ ] Only interactive shells get the wiring; scripts that call `claude -p` or `codex exec` are not affected.
- [ ] A way to skip it for one call is documented (`command claude`, or `\claude`).
- [ ] README shows the one line for each shell.

## Out of scope

Editing the user's dotfiles; turning on `track_all`; shell completion ([[HRNS-27]]).
