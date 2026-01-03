---
code: HRNS-15
id: I_kwDOV_KtYs8AAAABjfazWA
databaseId: 6676722520
number: 15
url: https://github.com/lifeosm/harness/issues/15
title: "config: project aliases by path pattern, stable across owners"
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
createdAt: 2026-11-29T08:41:41Z
updatedAt: 2027-01-02T13:32:59Z
lastEditedAt: 2027-01-02T13:32:59Z
closedAt: 2026-11-29T12:58:44Z
---

# config: project aliases by path pattern, stable across owners

## Motivation

Project aliases name where a session ran: `@Development://harness` instead of `~/Development/public/lifeosm/harness`. The owner and the visibility are left out on purpose, because repositories move between owners and from private to public, and the project should not change with them. Today `harness init` writes one alias per checkout, 168 lines in the config: a moved or new repository needs a hand edit or a new `init`, and the folders that hold the checkouts, such as `~/Development` itself, get no alias at all. The layout is already described once in the maintainer workspace (`path = "{{.Visibility}}/{{.Owner}}/{{.Repo}}"` under `root = "~/Development"`), so harness can describe it once too.

## PoC

```toml
[[projects]]
path  = "~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}"
alias = "@Development://{{.Repo}}"

[[projects]]
path  = "~/Development/contrib/{{.Owner}}/{{.Repo}}"
alias = "@Development://{{.Repo}}"

[[projects]]
path  = "~/Reflection/{{.Name}}"
alias = "@{{.Name}}"

[aliases]                       # explicit ones win at the same depth
"~/Development" = "@Development"
"~/.dotfiles"   = "@dotfiles"
```

```bash
$ cd ~/Development/public/octolab/harness/src     # after a transfer from lifeosm
$ harness with claude …                           # project: "@Development://harness", as before
```

## Acceptance criteria

- [x] `[[projects]]` rules match a directory by a path pattern with named segments in the maintainer's template syntax (`{{.Owner}}`, `{{.Repo}}`, any `{{.Name}}`), each segment one path component; the alias is the same template filled with the captures.
- [x] A directory inside a matched project gets the project's alias. The deepest match wins (an alias counts the components of its directory, a rule those of its pattern), so `"~/Development" = "@Development"` names the folders and a rule names the checkouts under it; at the same depth an explicit `[aliases]` entry wins over a rule; among rules the most specific match wins (the most literal components), and a tie is resolved by the order in the file.
- [x] Matching respects path boundaries (`~/Development2` does not match `~/Development`) and works through symlinks as today.
- [x] Moving a repository to another owner or visibility keeps its alias without a config change.
- [x] Two checkouts that would get the same alias are reported by `harness init` and by a `harness config check` with the paths, so the human adds an explicit alias; harness does not pick one silently.
- [x] `harness init` proposes the rules (from the maintainer's `fetch.toml` when it exists, otherwise from the folders it finds) and a root alias for each root, instead of one alias per checkout; existing explicit aliases are kept, and a proposal to drop those a rule already covers is shown before anything is written.
- [x] README describes the syntax with these examples.

## Out of scope

Rewriting `project` in existing notes; reading repository identities from GitHub; aliases outside the home directory.

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/15#issuecomment-7256175600
Shipped in v0.2.0: https://github.com/lifeosm/harness/releases/tag/v0.2.0

The order in the file, the last tie-break between rules, has no test yet; it gets one in v0.2.1.
-->

<!-- 2027-01-02T13:32Z https://github.com/lifeosm/harness/issues/15#issuecomment-8307998628
The v0.2.0 review clarified how aliases and rules interact. The original wording gave explicit aliases unconditional priority, which contradicted the example. The deepest match wins. An explicit alias breaks a tie at the same depth.
-->
