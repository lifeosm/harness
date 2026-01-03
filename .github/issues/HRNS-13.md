---
code: HRNS-13
id: I_kwDOV_KtYs8AAAABjfau3Q
databaseId: 6676721373
number: 13
url: https://github.com/lifeosm/harness/issues/13
title: "note: take the title from the session's name before the model's"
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
createdAt: 2026-11-29T08:41:33Z
updatedAt: 2027-01-02T13:32:52Z
lastEditedAt: 2027-01-02T13:32:52Z
closedAt: 2026-11-29T12:58:37Z
---

# note: take the title from the session's name before the model's

## Motivation

A session the human named with `/rename` got a different title from the summary model ("Solver Vault Migration" instead of the name the human gave it): harness does not read the session's name. The agreed order is: a title the human typed in the note, then the session's own name, then the model's.

## PoC

```bash
$ harness mark s 52a9bd98
$ grep '^title:' "1. Stream/claude-52a9bd98-b54a-4d25-a1d6-6677410a1cbd.md"
title: Sandbox and Solver move
```

## Acceptance criteria

- [x] Investigation, before code: the `custom-title` record of Claude Code and the Codex name index are checked against their documentation and source, with the versions and the date written in the issue; the documentation calls the Claude transcript format internal, so the reader is built to fail quietly.
- [x] Claude Code: the latest `custom-title` record of the transcript is the session's name; a missing or unknown format falls back silently.
- [x] Codex: the latest entry for the thread in `$CODEX_HOME/session_index.jsonl` (`id`, `thread_name`, `updated_at`; checked in openai/codex `rust-v0.172.0`) is the session's name; harness reads it without SQLite. Codex can name a thread itself, so the name is recorded as the saved session name, not as the human's.
- [x] The note keeps where its title came from; a title or H1 the human changed is never overwritten; a later `/rename` replaces only a title harness set.
- [x] The summary model's title is used only when there is neither.
- [x] Fixtures cover repeated renames, no rename, and a Codex index without the thread.

## Out of scope

Renaming the session in the agent from harness; editing the title in the card.

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/13#issuecomment-7256174708
Shipped in v0.2.0: https://github.com/lifeosm/harness/releases/tag/v0.2.0
-->

<!-- 2027-01-02T13:32Z https://github.com/lifeosm/harness/issues/13#issuecomment-8307996429
Checked on 2026-11-29 with Claude Code 2.1.332 and codex-cli 0.172.0 (openai/codex `rust-v0.172.0`, commit 3d86e43).

- Claude Code documents `/rename` ("Rename the current session and show the name on the prompt bar") and, in the Agent SDK reference, that renaming works "by appending a custom-title entry", the most recent winning, exposed as `customTitle`. The JSONL shape of the entry is not documented, and the sessions page says the entry format "is internal to Claude Code and changes between versions". Real transcripts hold `{"type":"custom-title","customTitle":…,"sessionId":…}`, repeated; the latest is the current name. The reader skips anything else quietly.
- Codex appends `{id, thread_name, updated_at}` to `$CODEX_HOME/session_index.jsonl` on `/rename` (`codex-rs/rollout/src/session_index.rs`: "Name updates are append-only; the most recent entry wins"), through the app-server's `thread/name/set`, and also for the TUI's automatic title when the user has not named the thread. The rollout is not rewritten, and the same name goes to the SQLite state database, which harness does not read.
-->
