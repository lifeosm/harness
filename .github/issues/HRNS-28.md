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
state: CLOSED
stateReason: NOT_PLANNED
duplicateOf: null
createdAt: 2026-12-03T11:05:50Z
updatedAt: 2027-01-02T13:31:50Z
lastEditedAt: 2027-01-02T13:31:50Z
closedAt: 2027-01-02T12:25:07Z
---

# with: show the verdict in the resume pickers of the agents

## Motivation

The resume pickers of Claude Code and Codex list sessions by title and time, without the verdict harness asked for and without the session id. To find the session that is still `wip`, or the one that ended in failure, the user opens the Logbook and matches notes to sessions by hand. The verdict should be visible where the user picks a session.

The work comes in two layers: the first for v0.2.3, the second for the patch after it. The first stands on a field the agent made for it: the session tag of Claude Code. The second is a workaround for Codex, which has no tag its picker shows: the verdict goes into the thread name.

## PoC

```bash
$ harness with claude          # the session is marked wip in the card
$ claude --resume
  Refactor the parser
  2m ago · main · 1.2MB · #wip
```

A sketch from the research of 2026-12-03 on Claude Code 2.1.334 and Agent SDK 0.3.335: `tagSession(id, "wip")` appends one record `{"type":"tag","tag":"wip","sessionId":"…"}` to the transcript; the picker shows `#wip` and finds the session by `wip`; the title stays the user's. Checked by hand on a live session the same day: the tag survived the exit of the running Claude.

## Acceptance criteria

### Layer 1: Claude Code, the session tag

- [ ] Investigation, before code, with the versions and the date in a dated spec in `docs/specs/`: the shape of the `tag` record (the SDK writes it with and without `uuid` and `timestamp`), where the picker reads it (the tail of the transcript) and since which Claude Code version; that a running Claude adopts a tag appended from outside and stamps it again at exit; what the issues of anthropics/claude-code say of tags (one tag per session, latest wins; requests for `/tag`, several tags and grouping, such as anthropics/claude-code#95164, #31767 and #54125, are closed without a plan). The spec ends with go or no-go.
- [ ] The contract changes: "harness reads transcripts and never rewrites them; after the card it may append one metadata record, the session tag". AGENTS.md and `src/transcript.rs` say it in the change itself; the README and the site, which describe the released version, in the release commit; the release note says it plainly.
- [ ] After the card, the launcher sets the tag of every Claude session of the launch to its verdict, the default `wip` included: one appended line, only to a non-empty regular file, never while the session runs, never in a hook. A resumed session keeps its tag until a new verdict replaces it; nothing is written when the tag already is the verdict.
- [ ] A tag harness did not write is the user's: the card offers to replace it with the verdict and the user chooses; harness records the tags it wrote in its own state, outside the note and the transcript.
- [ ] Silent and bounded: a failure goes to `harness.log`; the verdict, the note and the exit code stay as they are.
- [ ] `[claude] tag = false` turns the write off; `harness tag <session>…` and `harness tag --all [--dry-run]` tag the sessions noted before, by the same rules, never replacing the user's tag.
- [ ] Unit tests cover the tag rules (own tag, the user's tag, repeated verdict, missing or empty transcript); `tests/e2e.sh` checks the tag record after a marked session on a temporary config; `.github/self-control.md` lists the manual check in `/resume`, made after the release.

### Layer 2: Codex, the verdict in the thread name

- [ ] Investigation, before code, in the same spec: what the issues of openai/codex say of labels and names (independent thread labels are asked for in openai/codex#29978 and #28213, both open; sections exist in app-server but not in the TUI picker, openai/codex#45791, #61019; naming from outside, #46804); `thread/name/set` over `codex app-server` on stdio beside a running shared server and a live TUI of the same thread; its start-up time on a real `CODEX_HOME`; how a name read back through the API differs from `session_index.jsonl`; that the rollout stays unchanged for paginated and legacy threads; since which version the method exists. Go or no-go for this layer; if Codex ships labels its picker shows, they replace the name.
- [ ] After the card, the launcher sets the name of every Codex thread of the launch to `<verdict>: <base>` for every verdict, the default `wip` included. A resumed thread keeps its label until a new verdict replaces it. Never in a hook.
- [ ] harness owns only what it wrote: it records the label it set in its own state, outside the note, and writes nothing when the name already is the label. A name the user changed afterwards is the new base, without the prefix harness wrote last; a user's own `wip: …` stays as it is.
- [ ] The note title stays the base: the label harness wrote never comes back as the title, and a second verdict never stacks prefixes.
- [ ] A thread without a name takes the title of its note as the base.
- [ ] Silent and bounded: a failure, a missing method or a timeout of about 1 s goes to `harness.log`; the verdict, the note and the exit code stay as they are.
- [ ] Unit tests cover the label rules (own prefix, user rename, no name, repeated verdict); `tests/e2e.sh` checks the name of a Codex thread after a marked session; the release issue lists the manual check in the picker.

## Next layers

- `harness sessions`: notes with verdict, session id, project and title, filtered by verdict or project; then `harness resume` that runs `harness with <agent> … <id>` for a chosen one. It writes nothing to the agents and shows the id the pickers hide.

## Out of scope

Any other write to Claude Code transcripts; renaming Claude sessions; renaming sessions not recorded by harness; any change to `harness/session@1`.

<!-- 2027-01-02T13:31Z https://github.com/lifeosm/harness/issues/28#issuecomment-8307977147
Closed as superseded by #46. The original proposal covered two ways to show verdicts in the agents’ own session lists.

- [v0.2.3](https://github.com/lifeosm/harness/releases/tag/v0.2.3) added Claude verdict tags. [v0.4.0](https://github.com/lifeosm/harness/releases/tag/v0.4.0) retired tag writes, the `harness tag` command and the card shortcut. Existing tags stay in place.
- The proposed Codex thread name prefix never shipped.

`harness resume` now reads verdicts from Logbook notes across all three agents. You can filter by verdict while keeping native titles and transcripts intact. See #46 and #47 for the browser and launch checks.
-->
