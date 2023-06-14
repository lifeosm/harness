---
code: HRNS-18
id: I_kwDOV_KtYs8AAAABjg4ykQ
databaseId: 6678262417
number: 18
url: https://github.com/lifeosm/harness/issues/18
title: "init: read the maintainer workspace through an explicit contract"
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
createdAt: 2026-11-29T11:40:33Z
updatedAt: 2026-11-29T11:42:29Z
lastEditedAt: 2026-11-29T11:42:29Z
closedAt: null
---

# init: read the maintainer workspace through an explicit contract

## Motivation

Since v0.2.0 `harness init` proposes project rules by reading the maintainer's own config, `~/.config/maintainer/fetch.toml`: its `[workspace] root` and `path`, and the `path` of every `[[repos]]` entry. That file is maintainer's private format, with no version and no promise to harness; a change of its shape breaks `init` quietly (v0.2.0's review already found a panic on a file without `[workspace]`). Two tools of the same author should meet at a contract, not at each other's configs. v0.2.0 keeps the reading as it is; this issue replaces it.

## PoC

```bash
$ maintainer workspace --format json
{"contract": "maintainer-workspace@1",
 "roots": [{"path": "~/Development", "layout": "{{.Visibility}}/{{.Owner}}/{{.Repo}}"}],
 "checkouts": [{"path": "~/Development/contrib/golang/tools", "kind": "fork"},
               {"path": "~/.dotfiles", "kind": "pinned"}]}
$ harness init     # proposes the same rules, from the contract
```

## Acceptance criteria

- [ ] Investigation, before code: what maintainer can publish and in which form (a command with `--format json`, or a versioned file it writes), agreed in maintainer's own backlog, [octomation/maintainer#584](https://github.com/octomation/maintainer/issues/584), with the contract's name and version.
- [ ] `harness init` reads the workspace only through that contract, checks its version, and falls back to the folders it finds when the contract is missing, older or newer than it knows, saying which.
- [ ] harness no longer opens `fetch.toml`; nothing else in harness reads maintainer's files.
- [ ] Tests use a recorded contract output, not a `fetch.toml`.
- [ ] README says what `init` takes from maintainer and that it works without it.

## Out of scope

The other places harness reads another tool's files (the agents' transcripts, settings and session index, the macOS keychain, the Sparkle layout of the Logbook): they are listed in the v0.2.0 visual report and need their own decisions; reading repository identities from GitHub.
