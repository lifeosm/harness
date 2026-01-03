---
code: HRNS-33
id: I_kwDOV_KtYs8AAAABuwIR5g
databaseId: 7432442342
number: 45
url: https://github.com/lifeosm/harness/issues/45
title: "cli: explain why harness omits --yolo on intermittent agy launches"
issueType: Bug
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2027-01-01T15:54:59Z
updatedAt: 2027-01-01T16:07:59Z
lastEditedAt: 2027-01-01T16:07:59Z
closedAt: 2027-01-01T16:07:05Z
---

# cli: explain why harness omits --yolo on intermittent agy launches

## Problem

On v0.3.0 the same launch sometimes starts without automatic approvals or tracking. The warning gives no way to tell which check failed.

## PoC

```text
$ harness with --yolo agy
harness: --yolo left out: could not confirm a local Antigravity session
```

A repeat launch succeeded. To reproduce the ambiguous warning reliably, use an agy stand-in whose help takes longer than one second, then one whose help exits with an error.

## Expected behavior

Tell the caller which check failed and allow a slow local CLI to start with the requested flags when its capabilities can be verified within a bounded wait.

## Acceptance criteria

- [x] Distinguish a timeout, a failed command, unrecognized help, missing isolation support and ambiguous arguments without printing prompts.
- [x] Cover slow and successful launches, including the exact invocation above.
- [x] Keep an unverified launch bounded and forward neither an added permission bypass nor a tracking token. Preserve the agent exit status.

## Out of scope

Changing remote or shared server support or assuming the cause of the original incident.
