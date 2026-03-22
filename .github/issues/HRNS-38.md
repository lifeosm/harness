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
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2027-01-02T14:57:24Z
updatedAt: 2027-01-02T14:57:25Z
lastEditedAt: null
closedAt: null
---

# with: offer a verdict after resuming a session without a new turn

## Motivation

I sometimes reopen a finished conversation just to check its outcome. After leaving without sending a message I still want to record a verdict for that conversation.

## PoC

Choose an existing conversation in `harness resume`. Read the last reply and quit the agent without typing. Mark the conversation or dismiss the card. Repeat with an explicit ID through `harness with`.

## Acceptance criteria

- [ ] Offer the verdict once after a successful explicit resume even without a new turn. Use the exact session and preserve an existing verdict by default.
- [ ] Allow a first verdict on verified history without a note. Cancellation leaves no new note or summary job.
- [ ] Avoid guesses for implicit, failed, ambiguous, blocked or unverified sessions. Keep ordinary launches, hooks, terminal restoration and the agent exit code intact.
- [ ] Test all three agents with isolated histories, including silent exits, normal hooks and cancellation. Document eligibility and limits.

## Out of scope

Prompting on an empty new session, sending synthetic messages and changing the agents’ own histories.
