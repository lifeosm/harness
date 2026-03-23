---
code: HRNS-37
id: I_kwDOV_KtYs8AAAABvBcIbA
databaseId: 7450593388
number: 49
url: https://github.com/lifeosm/harness/issues/49
title: "resume: preview, rename and mark sessions from the browser"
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
createdAt: 2027-01-02T14:57:19Z
updatedAt: 2027-01-02T15:32:28Z
lastEditedAt: 2027-01-02T15:32:05Z
closedAt: 2027-01-02T15:32:28Z
---

# resume: preview, rename and mark sessions from the browser

## Motivation

Similar titles and bare IDs make past conversations hard to recognize. I want to review a result, give it a useful name and record my verdict without starting the agent or sending another message.

## PoC

Run `harness resume`, preview two sessions with the same title, rename one and mark it as a failure with a reason. Reopen the browser and find it by the new name and verdict.

## Acceptance criteria

- [x] Preview the selected session on wide and narrow terminals. Show available note context and bounded dialogue excerpts. Exclude tool output and private reasoning.
- [x] Rename and mark eligible sessions across all three agents. Respect manual titles, existing notes, launch safeguards and concurrent edits.
- [x] A session without a note can receive a first verdict from verified history. Create the note only on explicit save. Preserve normal summary behavior.
- [x] Preview, cancellation and errors leave history intact. Never write to agent transcripts. Cover missing or ambiguous data, filters and recovery in tests and the user guide.

## Out of scope

Changing native titles, bulk import and editing transcripts.

<!-- 2027-01-02T15:30Z https://github.com/lifeosm/harness/issues/49#issuecomment-8310252848
Implemented in db8a2b2 and documented in 323d2bb for v0.5.0.

Verified the optimized build with isolated Antigravity, Codex and Claude histories. On each agent, previewed an untracked conversation, renamed it, saved a failure reason and reopened the preview. No conversation launched and the native file stayed byte-for-byte identical.

Tests also cover unreadable notes, concurrent edits, manual titles, large records and private blocks. The guide’s preview, rename and verdict examples worked at 375, 768 and 1280 pixels in Chromium.
-->
