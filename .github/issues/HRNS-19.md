---
code: HRNS-19
id: I_kwDOV_KtYs8AAAABjhTvPQ
databaseId: 6678703933
number: 19
url: https://github.com/lifeosm/harness/issues/19
title: "cli: give the output of init and hooks a hierarchy"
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
createdAt: 2026-11-29T12:28:18Z
updatedAt: 2026-11-29T12:28:19Z
lastEditedAt: null
closedAt: null
---

# cli: give the output of init and hooks a hierarchy

## Motivation

`harness init` and `harness hooks install` print every line alike: the decision asked, the work done, what was already in place and what to do next run together in one column, so the maintainer applied v0.2.0's proposal before he understood it. A row that changed a file looks the same as one that did not (`edit_json` knows, but returns nothing), `logbook (0 files created)` reads like a failure, the question "Write them into the config?" has no object, and Next repeats all three steps even when the keys are stored and the hooks trusted. Discussed on 2026-11-29 by claude-opus-5.5, fable-5.2-medium and gpt-6-astra-high.

## PoC

```text
◢ harness init

  [ASK] Project names · ~/.config/harness/config.toml
  ┃ add   3 rules, 1 alias
  ┃   + @Development://{{.Repo}}   ~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}
  ┃   + @dotfiles                  ~/.dotfiles
  ┃ drop  142 aliases the rules above already give; no project name changes
  ┃   - @Development://homebrew-cask   ~/Development/contrib/Homebrew/homebrew-cask
  ┃   - ... and 141 more
  ┗ Write this? The old config is kept as a backup. [y/N] y

  ✔ config   changed    3 rules and 1 alias added, 142 aliases dropped
             backup     ~/.local/state/harness/backups/config.toml.20261129T152105
    logbook  unchanged  ~/Reflection/Logbook
    hooks    unchanged  Claude Code  ~/.claude/settings.json
    hooks    unchanged  Codex        ~/.codex/hooks.json

  [NEXT] harness with claude   start a tracked session (or `harness with codex`)
```

## Acceptance criteria

- [ ] Every row is `mark  noun  state  detail`, the state from a closed set (`created`, `changed`, `updated`, `removed`, `unchanged`, `skipped`, `failed`) reported by the code that did the work (`edit_json` returns whether it wrote); only changed rows get `✔` and normal weight, the rest are dim.
- [ ] At most three blocks, ask, result, next, apart by one blank line; the question names its object, its consequence and its backup, and keeps the safe default; a list shows a few samples and a count; counts are pluralised by one helper.
- [ ] Next lists only steps harness has checked are open: the key by `keys::source`, the hooks by the check of `hooks status`. Codex trust is not read from Codex's config (its format is internal): a line says to open `/hooks` if Codex asks. Decided 2–1; Fable 5.2 would read the trust hashes.
- [ ] `NO_COLOR` and `TERM=dumb` carry the same hierarchy by words, badges in brackets and blank lines; paths are never cut.
- [ ] `add_hooks` replaces the harness group in place instead of removing and appending it: Codex keys trust by the position `path:event:group:handler`, so moving the group untrusts it and any group after it.
- [ ] Tests render the rows of `init` and `hooks install` for a first install, a run with nothing to do and a run that changes the config.

## Out of scope

`--json` output; a TUI or picker for the proposal; changing what `init` writes; the verdict card and the summary watch; reading Codex's trust state.
