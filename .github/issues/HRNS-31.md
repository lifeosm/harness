---
code: HRNS-31
id: I_kwDOV_KtYs8AAAABox5Rzg
databaseId: 7031640526
number: 36
url: https://github.com/lifeosm/harness/issues/36
title: "research: should harness replace the skills CLI for OctoLab plugins?"
issueType: Task
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-12-15T16:30:14Z
updatedAt: 2027-01-02T13:31:59Z
lastEditedAt: 2027-01-02T13:31:59Z
closedAt: null
---

# research: should harness replace the skills CLI for OctoLab plugins?

## Motivation

[octolab/skills](https://github.com/octolab/skills) publishes plugins. Claude Code and Codex keep the plugin in the name, so two plugins can each supply a skill called `install`. Consider a `hugs` bundle that copies skills from other plugins, keeping some names and shortening others to names such as `install`. A user may want both the bundle and the original plugin.

With `skills@1.9.0`, the version pinned in CI, `npx skills add octolab/skills --skill install` takes the first match in `.claude-plugin/marketplace.json` order and treats the rest as duplicates. Reordering the catalog can change what the same command installs. `npx skills add octolab/skills/plugins/<plugin> --skill '*'` selects the right directory, but the installed names still collide. In 1.9.0, `skills update` follows individual installed skills. A skill added to the plugin later takes another `add`.

## Scope

- Compare the native plugin commands, the pinned and current skills CLI and what harness would have to do for Claude Code and Codex.
- Read a Claude Code marketplace and resolve one plugin, one `plugin:skill` or a named group of skills. Account for copies, renamed members and a skill shared by several groups.
- Distinguish installing a whole plugin from selecting its current members individually. Define how updates handle additions, renames and removals without changing a neighboring plugin.

## Acceptance criteria

- [ ] A written comparison lists the CLI behaviours harness would need to cover, including repository, ref and subdirectory selection, one or several skills, `--skill '*'`, agent choice, project and global installs, non-interactive use, aliases, listing, checking, updating and removal.
- [ ] The comparison shows what happens when two plugins supply `install`, when the catalog order changes and when one copy is updated or removed. It covers both a qualified name and an ambiguous bare name.
- [ ] A worked example adds one skill to `hugs` and another to a sibling plugin. It shows which skills arrive on update for a whole-plugin install and for a single-skill install, including with `--source` and `--discover`.
- [ ] The comparison includes a third option besides keeping or replacing the skills CLI: harness as a wrapper over the native plugin managers, `claude plugin install` and `codex plugin add`, which already keep `plugin:skill` names, update a plugin as a whole and install a bundle as one unit. It names what a flat install into `.claude/skills/<name>` or `.agents/skills/<name>` cannot do by any installer (two skills named `install` cannot sit side by side there), and which agents without plugins would still need a flat install and its renaming rule.
- [ ] The decision says whether harness should replace the skills CLI for OctoLab, why, and which behaviours to preserve or deliberately leave out. If the CLI stays, the decision gives the commands to use and the limitations that remain.

<!-- 2027-01-02T13:31Z https://github.com/lifeosm/harness/issues/36#issuecomment-8307980363
The key question for the comparison is whether an update remembers which plugin the user chose. The [OctoLab CI workflow](https://github.com/octolab/skills/blob/main/.github/workflows/ci.install.yml) pins 1.9.0. The upstream release to compare with it is [v1.13.1](https://github.com/vercel-labs/skills/releases/tag/v1.13.1).

Two changes affect the test cases. The fix for skills belonging to several groups merged, as did the fix for subpaths with symlinks. The same-name discovery and lock key reports are still open. Test two plugins that both provide `install`, then update just one and check the other. The upstream history below records issue and PR outcomes. The comparison on v1.13.1 is still pending.

[vercel-labs/skills](https://github.com/vercel-labs/skills) already reads plugins and groups skills for selection. As of [v1.11.0](https://github.com/vercel-labs/skills/releases/tag/v1.11.0), the [CLI](https://github.com/vercel-labs/skills/blob/v1.11.0/docs/commands.md) can also discover new skills on update. The outstanding question is how discovery handles a plugin selected from a shared repository.

| Marketplace and groups | Upstream outcome |
| --- | --- |
| [#258](https://github.com/vercel-labs/skills/issues/258) → [#259](https://github.com/vercel-labs/skills/pull/259), [#360](https://github.com/vercel-labs/skills/issues/360) → [#361](https://github.com/vercel-labs/skills/pull/361) | Both issues completed. The merged PRs added manifest discovery in v1.3.4 and plugin headings in `add` and `list` in v1.4.2. |
| [#1706](https://github.com/vercel-labs/skills/pull/1706), [#1982](https://github.com/vercel-labs/skills/pull/1982), [#1110](https://github.com/vercel-labs/skills/pull/1110) | Merged. Group headers became selectable in v1.5.19. v1.11.0 fixed grouped search and discovery at declared manifest paths. |
| [#34](https://github.com/vercel-labs/skills/issues/34), [#3130](https://github.com/vercel-labs/skills/issues/3130), [#3132](https://github.com/vercel-labs/skills/pull/3132) | Subdirectory support is marked completed. The symlink bug is closed and its fix merged. |
| [#1329](https://github.com/vercel-labs/skills/issues/1329), [#1334](https://github.com/vercel-labs/skills/pull/1334) | The issue for plugins in other repositories remains open. The PR closed without merging. |
| [#992](https://github.com/vercel-labs/skills/issues/992), [#2480](https://github.com/vercel-labs/skills/issues/2480), [#2481](https://github.com/vercel-labs/skills/pull/2481), [#2482](https://github.com/vercel-labs/skills/pull/2482), [#2483](https://github.com/vercel-labs/skills/pull/2483) | The two feature requests remain open. PR 2481 preserved membership in several groups. The proposals for `add --group` and choosing groups first closed without merging. |
| [#895](https://github.com/vercel-labs/skills/pull/895) → [#1562](https://github.com/vercel-labs/skills/pull/1562) | Both bundle command PRs closed without merging. |
| [#1820](https://github.com/vercel-labs/skills/pull/1820), [#1821](https://github.com/vercel-labs/skills/pull/1821) | Merged in v1.5.22. Hosted packs support selecting all members and updating installed skills. |

| Same-name skills | Upstream outcome |
| --- | --- |
| [#353](https://github.com/vercel-labs/skills/issues/353), [#606](https://github.com/vercel-labs/skills/issues/606) | Open reports of one skill shadowing another during discovery and two sources sharing a lock key. |
| [#611](https://github.com/vercel-labs/skills/pull/611), [#2722](https://github.com/vercel-labs/skills/pull/2722) | Maintainers closed [#611](https://github.com/vercel-labs/skills/pull/611) unmerged and recommend `--rename` for one selected skill at a time (merged in v1.9.0). The alias changes the installed name and lock key. |
| [#1802](https://github.com/vercel-labs/skills/issues/1802) → [#1906](https://github.com/vercel-labs/skills/issues/1906), [#1914](https://github.com/vercel-labs/skills/pull/1914) | Closed as not planned because it duplicates [#1906](https://github.com/vercel-labs/skills/issues/1906). The overwrite question and the PR to prompt before replacing a skill remain open. |
| [#2640](https://github.com/vercel-labs/skills/issues/2640), [#2643](https://github.com/vercel-labs/skills/issues/2643), [#250](https://github.com/vercel-labs/skills/pull/250), [#2653](https://github.com/vercel-labs/skills/pull/2653) | Both namespace issues remain open. The two PRs and [#2642](https://github.com/vercel-labs/skills/pull/2642) closed without merging. |
| [#3111](https://github.com/vercel-labs/skills/pull/3111) | Merged after v1.11.0. Rejects distinct names that map to one folder. Identical names in different plugins still need separate identities. |

| Updating a set | Upstream outcome |
| --- | --- |
| [#2227](https://github.com/vercel-labs/skills/issues/2227) → [#2231](https://github.com/vercel-labs/skills/pull/2231), [#2595](https://github.com/vercel-labs/skills/pull/2595) | Issue completed. Merged fixes use the locked path for mirrored skills in v1.7.2 and for generic Git sources in v1.10.0. |
| [#591](https://github.com/vercel-labs/skills/issues/591) → [#2897](https://github.com/vercel-labs/skills/pull/2897), [#2678](https://github.com/vercel-labs/skills/issues/2678) → [#2913](https://github.com/vercel-labs/skills/pull/2913) | Both completed in v1.10.0. The merged changes add `update --discover` and `--source owner/repo`. Discovery scans tracked Git refs and skips ambiguous names. The source filter selects the repository shared by all the plugins. |
| [#2928](https://github.com/vercel-labs/skills/pull/2928) | Merged in v1.10.1. Plain `update` can suggest `--discover` and `--prune`. Discovery remains opt-in. |
-->
