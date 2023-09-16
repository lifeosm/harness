---
code: HRNS-28
id: I_kwDOV_KtYs8AAAABk1gJaQ
databaseId: 6766987625
number: 28
url: https://github.com/lifeosm/harness/issues/28
title: "with: show the verdict in the resume pickers of the agents"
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
createdAt: 2026-12-03T11:05:50Z
updatedAt: 2026-12-03T11:05:50Z
lastEditedAt: null
closedAt: null
---

# with: show the verdict in the resume pickers of the agents

## Motivation

The resume pickers of Claude Code and Codex list sessions by title and time, without the verdict harness asked for and without the session id. To find the session that is still `wip`, or the one that ended in failure, the user opens the Logbook and matches notes to sessions by hand. The verdict should be visible where the user picks a session.

The work comes in layers. This issue is the first layer, for v0.2.3: it improves what harness already promises and changes no contract. Later layers are listed below and get issues of their own.

## PoC

```bash
$ harness with codex           # the session is marked success in the card
$ codex resume
  ● success: Refactor the parser       2m ago
    wip: Session picker spike          1h ago
```

A sketch from the research of 2026-12-03 on codex-cli 0.172.0: `thread/name/set` of `codex app-server` sets the name the picker shows, in Codex's state database and `session_index.jsonl`; the rollout stays byte for byte the same.

## Acceptance criteria

- [ ] Investigation, before code, with the versions and the date in a dated spec in `docs/specs/`: `thread/name/set` over `codex app-server` on stdio beside a running shared server and a live TUI of the same thread; its start-up time on a real `CODEX_HOME`; how a name read back through the API differs from `session_index.jsonl`; that the rollout stays unchanged for paginated and legacy threads; since which version the method exists. The spec ends with go or no-go; a no-go closes this issue as not planned.
- [ ] After the card, the launcher sets the name of every Codex thread of the launch to `<verdict>: <base>` for every verdict, the default `wip` included. A resumed thread keeps its label until a new verdict replaces it. Never in a hook.
- [ ] harness owns only what it wrote: it records the label it set in its own state, outside the note, and writes nothing when the name already is the label. A name the user changed afterwards is the new base, without the prefix harness wrote last; a user's own `wip: …` stays as it is.
- [ ] The note title stays the base: the label harness wrote never comes back as the title, and a second verdict never stacks prefixes.
- [ ] A thread without a name takes the title of its note as the base.
- [ ] Silent and bounded: a failure, a missing method or a timeout of about 1 s goes to `harness.log`; the verdict, the note and the exit code stay as they are.
- [ ] Claude Code is untouched in this layer: naming a Claude session from outside means appending to its transcript, and harness never rewrites transcripts.
- [ ] Unit tests cover the label rules (own prefix, user rename, no name, repeated verdict); `tests/e2e.sh` checks the name of a Codex thread after a marked session; the release issue lists the manual check in the picker.

## Next layers

- Claude Code: the verdict as the session `tag` (`#success` in `/resume`, found by its search), which leaves the user's title alone. It appends one metadata record to the transcript, so it waits for a contract change: the rule becomes "harness never rewrites transcripts; it may append one metadata record", with AGENTS.md, `src/transcript.rs` and the site in line. A tag harness did not set is never replaced. Tags are the target for both agents; Codex 0.172.0 has none its picker shows (thread sections exist in the protocol, not in the TUI picker), so its label stays in the name until it does.
- `harness sessions`: notes with verdict, session id, project and title, filtered by verdict or project; then `harness resume` that runs `harness with <agent> … <id>` for a chosen one. It writes nothing to the agents and shows the id the pickers hide.

## Out of scope

Writing to Claude Code transcripts in this layer; renaming sessions not recorded by harness; any change to `harness/session@1`.
