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
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-11-29T08:41:37Z
updatedAt: 2026-11-29T09:13:23Z
lastEditedAt: 2026-11-29T09:13:23Z
closedAt: null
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

- [ ] New notes hold `harness with <agent>` and the agent's own resume arguments with the full id and no mode flags; the value is a valid shell command that a script can run and extend; old notes keep `claude-<uuid>` until harness writes them for another reason.
- [ ] Lookups keep using the file name; `harness mark` and `harness summarize` also accept the pasted value.
- [ ] Investigation, before code: whether a Claude or Codex session resumes from another directory is checked against their documentation and by hand, with the versions and the date; README says it, and the receipt of the card prints the `cd` when it is needed.
- [ ] A session resumed this way lands in the same note and is asked about again with its current result as the default.

## Out of scope

Recording the permission mode or other launch flags; a `harness resume <key>` command that finds the directory by itself.
