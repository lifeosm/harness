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
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2026-11-29T08:41:24Z
updatedAt: 2027-01-02T13:32:35Z
lastEditedAt: 2027-01-02T13:32:35Z
closedAt: 2026-11-29T12:58:22Z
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

- [x] The limit is a setting, `[summary] limit_bytes`; unset, it is the model's own: 800 000 for `gpt-6-luna`, 200 000 for `claude-haiku-5-5`, 300 000 for the others, less what a prompt file over 4096 bytes takes; it is never below 4096; every message about it says bytes.
- [x] Over the limit, every human turn is kept whole; long assistant turns are shortened to their beginning and end, oldest first; only then whole assistant turns are removed from the middle out. When that is not enough, the marks of what was removed shrink, from the full count to `[…]` to none; only when the human's turns alone do not fit are the longest turns cut to their ends, each keeping its role.
- [x] A single message longer than the limit is cut on a character boundary and keeps its role.
- [x] The prompt says that tool calls and their results are not in the transcript, and that actions are reported as the agent's account.
- [x] Tests cover Cyrillic, emoji, a dialogue just under and just over the limit, and a single oversized message.

## Out of scope

Map-reduce over chunks; a ledger of tool calls; subagent transcripts; a lower default effort. They wait for a month of `input` and `usage` data (HRNS-10).

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/11#issuecomment-7256173765
Shipped in v0.2.0: https://github.com/lifeosm/harness/releases/tag/v0.2.0

Two criteria are amended to what shipped: the limit is sized to the model, and the cut shrinks its marks before it touches the human's turns.
-->

<!-- 2027-01-02T13:32Z https://github.com/lifeosm/harness/issues/11#issuecomment-8307991320
The original proposal used a single 300,000-byte default. v0.2.0 introduced model-specific limits. The order in which truncation markers shrink is documented in [D11 of the v0.2.0 review](https://github.com/lifeosm/harness/blob/main/.github/reports/20261129T103625Z.md).
-->
