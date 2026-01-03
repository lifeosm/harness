---
code: HRNS-14
id: I_kwDOV_KtYs8AAAABjfaxHA
databaseId: 6676721948
number: 14
url: https://github.com/lifeosm/harness/issues/14
title: "note: keep the agent's resume command in session"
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
createdAt: 2026-11-29T08:41:37Z
updatedAt: 2027-01-02T13:32:56Z
lastEditedAt: 2027-01-02T13:32:56Z
closedAt: 2026-11-29T12:58:41Z
---

# note: keep the agent's resume command in session

## Motivation

The frontmatter field `session` repeats the file name, `claude-<uuid>`. What the human needs from it is the way back: copy it, paste it into a terminal and continue, and later let automation run the same line. The way back goes through harness, so the resumed session is tracked and asked about again. The permission mode is a choice of each launch, not of the session: a session started with bypass may be resumed without it, so the field holds no mode flags, and whoever runs it adds them.

## PoC

```yaml
session: harness with claude --resume 52a9bd98-b54a-4d25-a1d6-6677410a1cbd
session: harness with codex resume 01a21d7e-562f-7cb3-b217-5783ed110166
```

```bash
$ cd ~/Development/public/lifeosm/harness && harness with claude --resume 52a9bd98-b54a-4d25-a1d6-6677410a1cbd --dangerously-skip-permissions
$ harness mark s "harness with claude --resume 52a9bd98-b54a-4d25-a1d6-6677410a1cbd"
```

## Acceptance criteria

- [x] New notes hold `harness with <agent>` and the agent's own resume arguments with the full id and no mode flags; the value is a valid shell command that a script can run and extend. Adapt v0.1 notes by hand ([[HRNS-10]]). Keep conversion code out of harness.
- [x] Lookups keep using the file name; `harness mark` and `harness summarize` also accept the pasted value.
- [x] Investigation, before code: whether a Claude or Codex session resumes from another directory is checked against their documentation and by hand, with the versions and the date; README says it, and the receipt of the card prints the `cd` when it is needed.
- [x] A session resumed this way lands in the same note and is asked about again with its current result as the default.

## Out of scope

Recording the permission mode or other launch flags; a `harness resume <key>` command that finds the directory by itself.

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/14#issuecomment-7256175143
Shipped in v0.2.0: https://github.com/lifeosm/harness/releases/tag/v0.2.0

One criterion is amended to what shipped: harness carries no code for the notes of v0.1.
-->

<!-- 2027-01-02T13:32Z https://github.com/lifeosm/harness/issues/14#issuecomment-8307997555
Checked on 2026-11-29 with Claude Code 2.1.332 and codex-cli 0.172.0 (openai/codex `rust-v0.172.0`), by documentation and by hand.

- Claude Code: "You can run `claude --resume <session-id>` from any directory"; it looks in the current project first, then in every other one. By hand, `claude -p --resume <id>` from another directory continued the same session id, appended to the original transcript, and ran in the directory it was started from, not the session's. The documentation does not say which directory a resume by id uses.
- Codex: `codex resume <uuid>` works from any directory; when the current and the session's directories differ, the TUI asks which to use unless `tui.resume_cwd` is `current` or `session`, and `-C` forces one (`tui/src/session_resume.rs`, and the CLI reference). `codex exec resume <uuid>` keeps the session's recorded directory unless `-C` is given; by hand it did.
- So the receipt prints `cd <session directory> &&` before the command when the session ran elsewhere, and README says why.

The original proposal kept `claude-<uuid>` in old notes until their next write. [D21 of the v0.2.0 review](https://github.com/lifeosm/harness/blob/main/.github/reports/20261129T103625Z.md) chose manual conversion instead.
-->
