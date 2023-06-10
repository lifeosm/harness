---
code: HRNS-11
id: I_kwDOV_KtYs8AAAABjfaqBw
databaseId: 6676720135
number: 11
url: https://github.com/lifeosm/harness/issues/11
title: "summary: cut long dialogues by turns and say what the model cannot see"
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
createdAt: 2026-11-29T08:41:24Z
updatedAt: 2026-11-29T08:41:25Z
lastEditedAt: null
closedAt: null
---

# summary: cut long dialogues by turns and say what the model cannot see

## Motivation

The summary sees only the dialogue: the human's and the agent's text, without tool calls, tool results, thinking and subagents. For an 8.4 MB session that is 181 KB. Over the limit of 300 000 bytes (the code and the marker call them characters, but they are bytes, about 165 000 Cyrillic characters), harness keeps the first fifth and the last four fifths and drops the middle mid-sentence, including the human's words, which carry the decisions and agreements. And the model is not told that it never saw a tool run, so "the tests passed" may be the agent's claim restated as fact.

## PoC

```text
[user]
…
[… 23 assistant turns shortened, 4 removed, 61 402 bytes …]
[assistant]
…
```

## Acceptance criteria

- [ ] The limit is a setting, `[summary] limit_bytes`, default 300 000, and every message about it says bytes.
- [ ] Over the limit, every human turn is kept whole; long assistant turns are shortened to their beginning and end, oldest first; only then whole assistant turns are removed from the middle. The marker names what was removed.
- [ ] A single message longer than the limit is cut on a character boundary and keeps its role.
- [ ] The prompt says that tool calls and their results are not in the transcript, and that actions are reported as the agent's account.
- [ ] Tests cover Cyrillic, emoji, a dialogue just under and just over the limit, and a single oversized message.

## Out of scope

Map-reduce over chunks; a ledger of tool calls; subagent transcripts; a lower default effort. They wait for a month of `input` and `usage` data (HRNS-10).
