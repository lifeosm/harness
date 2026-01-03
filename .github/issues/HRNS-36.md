---
code: HRNS-36
id: I_kwDOV_KtYs8AAAABu_YaRw
databaseId: 7448435271
number: 48
url: https://github.com/lifeosm/harness/issues/48
title: "state: bound log growth and retire unused sessions and prompts"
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
createdAt: 2027-01-02T12:24:32Z
updatedAt: 2027-01-02T12:27:39Z
lastEditedAt: 2027-01-02T12:27:39Z
closedAt: null
---

# state: bound log growth and retire unused sessions and prompts

## Motivation

The log, session records and saved summary prompts accumulate across launches. A session record may be the only link from a resumed thread to its root. A saved prompt may explain a summary in an older note. Cleanup needs evidence that the data is no longer needed.

## Acceptance criteria

- [ ] Document the size limit for `harness.log` and the retention period N in days. Rotate an oversized log at launch, keeping one `.1` copy. Never rotate in a hook.
- [ ] Remove a record in `sessions/` only when its note exists and its launch ended more than N days ago. Preserve active sessions and records with unknown end times. Account for the existing weekly cleanup of launch records before relying on `ended_at`.
- [ ] Keep thread records without their own notes. A root note mentioning a child cannot substitute for its explicit thread role. Check that the browser still blocks direct launch of a nested task and that parent navigation works. Preserve root records needed to attach Antigravity subagents.
- [ ] Test that resuming a thread after cleanup still finds its original root and note. Cover the age boundary, a missing note and a missing launch record.
- [ ] Keep summary locks, `resume.lock` and every `resume/<key>.json` preference. Test that archive state and manual origin choices survive cleanup. A second worker must never enter while the first holds the lock.
- [ ] Delete a saved copy in `prompts/` only after checking that no note references its SHA-256. Keep it if the scan is incomplete. Test two notes sharing a prompt and an unreadable note.
- [ ] Test repeated cleanup and a failed rotation. Cleanup failures preserve the agent's exit status and leave hooks silent.

## Out of scope

Settings backups belong to [[HRNS-6]]. Leave notes, transcripts and user templates untouched. Exclude legacy `tags/` records and `tags.lock` from age-based cleanup.
