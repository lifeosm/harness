---
code: HRNS-38
id: I_kwDOV_KtYs8AAAABvBcM_w
databaseId: 7450594559
number: 50
url: https://github.com/lifeosm/harness/issues/50
title: "with: offer a verdict after resuming a session without a new turn"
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
createdAt: 2027-01-02T14:57:24Z
updatedAt: 2027-01-02T15:32:30Z
lastEditedAt: 2027-01-02T15:32:07Z
closedAt: 2027-01-02T15:32:30Z
---

# with: offer a verdict after resuming a session without a new turn

## Motivation

I sometimes reopen a finished conversation just to check its outcome. After leaving without sending a message I still want to record a verdict for that conversation.

## PoC

Choose an existing conversation in `harness resume`. Read the last reply and quit the agent without typing. Mark the conversation or dismiss the card. Repeat with an explicit ID through `harness with`.

## Acceptance criteria

- [x] Offer the verdict once after a successful explicit resume even without a new turn. Use the exact session and preserve an existing verdict by default.
- [x] Allow a first verdict on verified history without a note. Cancellation leaves no new note or summary job.
- [x] Avoid guesses for implicit, failed, ambiguous, blocked or unverified sessions. Keep ordinary launches, hooks, terminal restoration and the agent exit code intact.
- [x] Test all three agents with isolated histories, including silent exits, normal hooks and cancellation. Document eligibility and limits.

## Out of scope

Prompting on an empty new session, sending synthetic messages and changing the agents’ own histories.

<!-- 2027-01-02T15:30Z https://github.com/lifeosm/harness/issues/50#issuecomment-8310253702
Implemented in bb8d70e and documented in 323d2bb for v0.5.0.

Isolated terminal tests covered all three agents. A successful resume without a turn offered one verdict. Saving created the first note, and accepting the existing verdict kept the note unchanged. Cancelling an exact-ID launch left no new note, including when Claude emitted SessionStart alone.

The real CLI suite also exercised normal hooks, nested sessions, verdict preservation and summaries. The fallback requires an exact ID and skips ambiguous argument lists.
-->
