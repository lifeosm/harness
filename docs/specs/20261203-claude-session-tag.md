---
uid: 9f1d6c2e-4b7a-4d3e-9a51-3c8e2f0b7d14
timestamp: 2026-12-03T14:00:00Z
model: claude-opus-5.5-high
---

# with: the verdict as the session tag of Claude Code

> Historical design for [[HRNS-28]]. [v0.4.0](../changelog/v0.4.0.md) retired tag writes and introduced the session browser ([[HRNS-34]]). Today harness reads verdicts from notes and leaves transcripts and native titles untouched.

The resume picker of Claude Code lists sessions by title and time; the verdict harness asked for is in the Logbook only. This document records, as of 2026-12-03, how Claude Code stores and shows a session tag, what its issue tracker says of tags, and the rules by which harness sets the tag of a Claude session to its verdict after the card. It changes one rule of harness: harness may append one metadata record, the session tag, to a transcript. It is the first layer of [[HRNS-28]]; the second, the verdict in the name of a Codex thread, has a spec of its own.

## Context and problem

**Current state.** harness reads transcripts and never writes them (`src/transcript.rs`, AGENTS.md). A Claude session gets a note in `1. Stream/claude-<id>.md` with `result: success | failure | wip`; `claude --resume` shows the session's title, its age, branch and size, and nothing of the verdict.

**Who is affected.** Everyone who resumes a Claude session: to find the one still `wip`, or the one that failed, they open the Logbook and match notes to sessions by hand.

**Why now.** The maintainer tagged one session by hand on 2026-12-03 with `tagSession` of the Agent SDK, saw `#wip` in the picker, and asked harness to do it on every verdict, in v0.2.3.

## Goals and non-goals

**Goals.**

- After the card, every Claude session of the launch that has a note carries its verdict as its tag.
- A tag the user set is replaced only when the user says so.
- Nothing about the verdict, the note or the exit code depends on the tag.

**Non-goals.**

- Codex: the second layer of [[HRNS-28]].
- Renaming Claude sessions, several tags per session, any other write to a transcript.
- Tagging sessions that have no note, or threads of a root.

**Success criteria.**

- **SC-1.** After `harness with claude` and a verdict, `claude --resume` shows `#<verdict>` in the session's row and finds it by the verdict.
- **SC-2.** A second verdict for the same session replaces the tag; the same verdict appends nothing.
- **SC-3.** A tag harness did not write, as the list shows it, survives unless the user chose to replace it in the card.

## What Claude Code does with a tag

Checked on 2026-12-03 against Claude Code 2.1.334 (the binary) and the Agent SDK 0.3.335 (`sdk.mjs`, `sdk.d.ts`).

- **F-1. The record.** A tag is a line `{"type":"tag","tag":"<text>","sessionId":"<uuid>"}` in the transcript `<claude dir>/projects/<project>/<uuid>.jsonl`. The local `tagSession(id, tag, {dir})` builds exactly this line plus `\n` and appends it with `O_WRONLY|O_APPEND`, refusing a file that is missing or empty. The same function on a `sessionStore` adds `uuid` and `timestamp`: the shape is not fixed even inside one SDK version. `tag` is trimmed and sanitized; `null` clears it, written as `"tag":""`.
- **F-2. One tag, from the tail.** The session lister takes the tag from the last `tag` record in the tail of the file (`yde(tail,"tag")`), read in `LITE_READ_BUF_SIZE` = 65 536 bytes; `listSessions()` documents `tag?: string` as "User-set session tag". There is one tag per session, and the latest record in the tail wins.
- **F-3. The picker.** `/resume` shows the tag dim at the end of the row's second line, `… · main · 1.2MB · #wip`, and its search matches it. Seen on a live session on 2026-12-03.
- **F-4. A running Claude.** It adopts `custom-title`, `ai-title` and `tag` from the tail (`currentSessionTag`) and writes them again when it re-stamps its metadata. A tag appended from outside while the session ran survived its exit on 2026-12-03 (one live session).
- **F-5. No `/tag`.** Claude Code 2.1.334 has `/rename` (alias `/name`) and no command that sets a tag; only the SDK does, and other tools that write the record.
- **F-6. Live sessions.** Claude keeps `<claude dir>/sessions/<pid>.json` with `pid` and `sessionId` for every running interactive session. The file is undocumented.

### What the issue tracker says (anthropics/claude-code, read 2026-12-03)

- Requests for a `/tag` command, grouping by tag and a tag column: #95164, closed 2026-11-25 for inactivity.
- Statuses and labels for sessions in Desktop: #31767, closed as not planned; #54125 ("Status labels / tags on conversation threads") and its duplicates #54412, #42664, closed.
- Colour or tag in the sidebar: #80776, closed as not planned.
- Names: #2112 (fixed in 2.0.64), #69836, #62754, #71552 (session title from a hook, closed).

No issue has an answer from Anthropic about tags; nothing announces several tags, a `/tag` command or a change of the record. The tag rests on the SDK function and on the picker that shows it.

## Decision

**Go**, 2026-12-03: harness tags Claude sessions with their verdict, by the rules below. Checked on Claude Code 2.1.334 and Agent SDK 0.3.335 only; the earliest version whose picker shows a tag is not known, and on an older one the record is ignored, which harms nothing.

## Rules

- **R-1. When.** In the launcher, after the card loop, for every root of the launch whose agent is `claude` and whose note exists; after `harness mark`; by `harness tag`. Never in a hook. Also when the card was skipped, cancelled or not shown (no terminal): the tag follows the note, whatever the note says now.
- **R-2. What.** The wanted tag is the note's `result`, `wip` when there is none.
- **R-3. The current tag.** The `tag` of the last `tag` record in the last 64 KiB of the transcript, as the lister reads it (F-2); `""` means none, and a cut first line or a line that does not parse is skipped. A tag deeper in the file is not shown, so it does not count: the verdict is appended again.
- **R-4. Nothing to do.** When the current tag is the wanted one, nothing is appended; harness records that the tag is its own. Before the card, a tag equal to the verdict the note has then is adopted the same way, so that a new verdict chosen in the card replaces it (a session tagged by hand, or on another machine, or a lost state).
- **R-5. Own or none.** When there is no tag, or the current tag is the one harness last wrote for this session (its own record, R-8), harness appends the wanted one.
- **R-6. The user's tag.** Any other tag is the user's. The card shows it and offers to replace it (`t`); harness appends only when the user chose to replace it and the verdict was saved. Without the card (line prompt, no terminal), with `harness mark` and with `harness tag`, the user's tag stays. Either way a line goes to `harness.log`. A tag the list no longer shows (beyond the tail, R-3) is not a tag: the verdict is appended over it.
- **R-7. The write.** The path is the note's `transcript`, and only if it is `<claude dir>/projects/<project>/<id>.jsonl` of this session: a note edited by hand cannot point the write elsewhere. Only to an existing, non-empty regular file, opened with `O_NOFOLLOW` and `O_NONBLOCK` and checked again once open, so a symlink or a FIFO is refused and never waited on; never created. A missing transcript (Claude's retention) is skipped, not an error. One line, as F-1 without `uuid` and `timestamp`, opened with `O_APPEND`; when the file does not end with `\n`, the line starts with one. Not when a live interactive Claude holds the session (F-6: a `sessions/*.json` beside `projects/` names the session and its `pid` is alive): the tag waits for the next launch. Best effort: `claude -p` and SDK sessions keep no such file.
- **R-7a. One at a time.** A sync takes the state lock `tags` for at most 2 s and reads the note, the tag and its own record under it, so two syncs never write a stale verdict; a busy lock is a logged failure, and `harness tag <session>` sets the tag later.
- **R-8. Ownership.** harness keeps the tag it wrote in its state, `tags/<agent>-<id>.json` (`{"tag": "...", "at": "..."}`), outside the note and the transcript.
- **R-9. Silent and bounded.** Any failure goes to `harness.log`; the verdict, the note, the summary and the exit code stay as they are. Nothing is printed.
- **R-10. Off switch.** `[claude] tag = false` in the config turns the write off; the default is on.

### Invariants

- **INV-1.** harness never rewrites, truncates or reorders a transcript; it appends at most one line per session per launch, and only a `tag` record.
- **INV-2.** The note never learns the tag: the title, the dialogue and the summary's fingerprint read `user` and `assistant` records only (`transcript::dialogue`), so the tag never makes a new summary. The transcript's size grows by one line, and `summary_behind` compares sizes: the launcher appends the tag before the summaries start, so a kept verdict asks for no summary because of it. After `harness tag`, the next kept verdict of a session with a finished summary starts the worker, which finds the same fingerprint and calls no model.

## The contract change

The rule becomes: "harness reads transcripts and never rewrites them; after the card it may append one metadata record, the session tag." AGENTS.md, `src/transcript.rs` and the config template say it with the code. The README and the site describe the released version, so the release commit of v0.2.3 brings them in line (`docs/content.mjs`: "Transcripts stay exactly as Claude Code and Codex wrote them"; README: "Transcripts are only read, never rewritten"), and its note says it plainly, with the off switch.

## Sessions noted before

`harness tag <session>…` or `harness tag --all [--dry-run]` applies R-2 to R-9 to Claude sessions with notes, never replacing a user's tag; one line per session says what it did. `harness mark` applies them too after saving a verdict: inside the running session R-7 defers the tag to the launcher. On 2026-12-03 the maintainer's sessions were tagged with it; the ones still running, which R-7 skips, were tagged with the SDK's `tagSession` and then adopted by `harness tag` under R-4, without a write.

## Verification

| What | How | Proves |
| ---- | --- | ------ |
| R-3 to R-7a | Unit tests on temporary transcripts and state: no tag, own tag, user's tag kept and replaced, adoption before the card, same verdict, a tag beyond the tail, empty, missing, misnamed, symlinked and FIFO targets, no trailing newline, a live session, a busy lock | The rules |
| R-6 | Card snapshot tests: the line about the user's tag, `t` toggles | The card offers it |
| R-1, R-7 | `tests/e2e.sh` with the real `claude` on a temporary config: a `tag` record after a marked session | The launcher writes it |
| SC-1 | Manual, real terminal: `claude --resume` after a verdict | The picker shows it |

## Risks, assumptions and open questions

| ID | Statement | If it goes wrong | How to check |
| -- | --------- | ---------------- | ------------ |
| Q-1 | The record shape stays as F-1, and the lister keeps reading it | The picker ignores the tag; nothing breaks | `tests/e2e.sh` proves only that harness appends the record; that the picker shows it is the manual check SC-1 of every release, and a unit test holds harness's line to the one F-1 records from the SDK |
| Q-2 | The lister reads the last 64 KiB | A long session after resume hides the tag | R-3 reads the same tail, so the next verdict appends it again; a running Claude also re-stamps the tag it adopted (F-4) |
| Q-3 | Anthropic adds several tags or a `/tag` | The single-tag rules (R-5, R-6) are too strict | The issue tracker, before each release; R-6 already leaves the user's tag alone |
| Q-4 | `sessions/*.json` changes | R-7 may write while a session runs; Claude adopts the tag (F-4) | Best effort; nothing else depends on it |

## Sources

- Claude Code 2.1.334, `/opt/homebrew/Caskroom/claude-code@latest/2.1.334/claude`, strings read 2026-12-03.
- `@anthropic-ai/claude-agent-sdk` 0.3.335: `sdk.mjs` (`tagSession`, `tryAppend`), `sdk.d.ts` (`tagSession`, `SDKSessionInfo.tag`).
- The research of 2026-12-03, `.agents/research/2026-12-03-verdict-in-pickers/` (local).
- anthropics/claude-code issues named above, read 2026-12-03 with `gh`.
