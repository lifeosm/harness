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
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2027-01-02T14:57:19Z
updatedAt: 2027-01-02T14:57:20Z
lastEditedAt: null
closedAt: null
---

# resume: preview, rename and mark sessions from the browser

## Motivation

Similar titles and bare IDs make past conversations hard to recognize. I want to review a result, give it a useful name and record my verdict without starting the agent or sending another message.

## PoC

Run `harness resume`, preview two sessions with the same title, rename one and mark it as a failure with a reason. Reopen the browser and find it by the new name and verdict.

## Acceptance criteria

- [ ] Preview the selected session on wide and narrow terminals. Show available note context and bounded dialogue excerpts. Exclude tool output and private reasoning.
- [ ] Rename and mark eligible sessions across all three agents. Respect manual titles, existing notes, launch safeguards and concurrent edits.
- [ ] A session without a note can receive a first verdict from verified history. Create the note only on explicit save. Preserve normal summary behavior.
- [ ] Preview, cancellation and errors leave history intact. Never write to agent transcripts. Cover missing or ambiguous data, filters and recovery in tests and the user guide.

## Out of scope

Changing native titles, bulk import and editing transcripts.
