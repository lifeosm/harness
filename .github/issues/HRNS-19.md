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
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2026-11-29T12:28:18Z
updatedAt: 2027-01-02T13:33:05Z
lastEditedAt: 2027-01-02T13:33:05Z
closedAt: 2026-11-29T15:02:43Z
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

- [x] Every row is `mark  noun  state  detail`, the state from a closed set (`created`, `changed`, `updated`, `removed`, `unchanged`, `skipped`, `failed`) reported by the code that did the work (`edit_json` returns whether it wrote); only changed rows get `✔` and normal weight, the rest are dim.
- [x] At most three blocks, ask, result, next, apart by one blank line, under a header line; the question names its object, its consequence and its backup, shows the problems the new config would have, and keeps the safe default; a list shows a few samples and a count; counts are pluralised by one helper.
- [x] Next lists only steps harness has checked are open: the key by `keys::source`, the hooks by their whole definition, the check `hooks status` uses too, so a stale command is out of date. Codex trust is not read from Codex's config (its format is internal): a line says to open `/hooks` if Codex asks. Decided 2–1; Fable 5.2 would read the trust hashes.
- [x] `NO_COLOR`, `TERM=dumb` and a stdout that is not a terminal carry the same hierarchy by words, badges in brackets and blank lines; paths are never cut.
- [x] `add_hooks` updates every harness handler where it stands instead of removing and appending its group, setting only its type and command: Codex keys trust by the position `path:event:group:handler` and a hash of the definition, so moving a hook untrusts it and any hook after it. An event without a harness handler that runs every time gets a group of its own at the end; an event that is not a list fails without a write.
- [x] Tests render the rows of `init` and `hooks install` for a first install, a run with nothing to do and a run that changes the config, and also a declined proposal, a failed step and `hooks uninstall`, each in colour, `NO_COLOR` and `TERM=dumb`.

## Out of scope

`--json` output; a TUI or picker for the proposal; changing what `init` writes; the verdict card and the summary watch; reading Codex's trust state.

<!-- 2026-11-29T15:30Z https://github.com/lifeosm/harness/issues/19#issuecomment-7257773854
Shipped in v0.2.1: https://github.com/lifeosm/harness/releases/tag/v0.2.1
-->

<!-- 2027-01-02T13:33Z https://github.com/lifeosm/harness/issues/19#issuecomment-8308000428
The v0.2.1 review covered the three output blocks and added piped output to the plain-text cases. [D1 and D2](https://github.com/lifeosm/harness/blob/main/.github/reports/20261129T140538Z.md) explain why hook updates preserve the position of existing handlers.
-->
