---
code: HRNS-10
id: I_kwDOV_KtYs8AAAABjfan0g
databaseId: 6676719570
number: 10
url: https://github.com/lifeosm/harness/issues/10
title: "note: record what the summary saw, used and cost"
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
createdAt: 2026-11-29T08:41:20Z
updatedAt: 2027-01-02T13:32:28Z
lastEditedAt: 2027-01-02T13:32:28Z
closedAt: 2026-11-29T12:58:18Z
---

# note: record what the summary saw, used and cost

## Motivation

The JSON block of a note says which model wrote the summary but not what it cost, how long it took, what it was given, or which prompt and headings produced it. Some fields are also misleading: `sha256: "sha256:…"` repeats itself, `source_bytes` reads like the size sent to the model, and `template` duplicates the footnote while missing an edit of the headings. To compare models, efforts and prompts later, every summary has to carry the facts of its own making.

## PoC

```json
"summary": {
  "provider": "openai", "model": "gpt-6-luna", "effort": "max",
  "prompt": {"source": "Session summary.md", "sha256": "sha256:4be1…", "contract": "session-summary@1"},
  "headings": ["About", "Decisions", "Agreements", "Open questions"],
  "input": {"extractor": "dialogue@2", "turns": 137, "dialogue_bytes": 181034, "sent_bytes": 181034, "limit_bytes": 300000, "cut": false},
  "usage": {"input": 61234, "cached": 0, "output": 2104, "reasoning": 1450, "raw": {…}},
  "duration_ms": 74210, "attempts": 1, "server_ms": 72950,
  "at": "2026-11-29T10:55:48+03:00", "status": "done",
  "sections": "sha256:9267…", "transcript_bytes": 8400363
}
```

## Acceptance criteria

- [x] The schema stays `harness/session@1`: the contract changes under the same version, on purpose, as harness has one reader so far; the notes of v0.1 are adapted once, by hand, and harness carries no code to convert them.
- [x] `sha256` becomes `sections`, `source_bytes` becomes `transcript_bytes`, `template` is replaced by `headings`; in a note adapted by hand a hand edit is still detected by the same hash as in v0.1.1, and M5 of [[HRNS-16]] checks it on a real note.
- [x] Investigation, before code: the open questions Q-1 to Q-3 of [the provider usage spec](../../docs/specs/20261129-provider-usage.md) are closed against both APIs' documentation and real responses, and the spec gets a dated row for every change of the mapping.
- [x] `usage` holds `input`, `cached`, `cache_write`, `output`, `reasoning` and the provider's `raw` object, mapped as the spec says; a counter the provider did not return stays absent, not zero.
- [x] Time has the same shape for both providers: `duration_ms` and `attempts` measured by harness, `server_ms` from the provider's header as the spec says; `marked_at` and `at` stay.
- [x] `input` records what was sent, in bytes, and whether it was cut (the cut itself is HRNS-11).
- [x] "Up to date" compares a fingerprint of what the request depends on (selected dialogue, verdict and reason, prompt, headings, provider, model, effort), not the transcript size.
- [x] README describes every field of the note's JSON block.

## Out of scope

Prices and cost in money (computed from the tokens when reading, not stored); the prompt file itself (HRNS-12).

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/10#issuecomment-7256173244
Shipped in v0.2.0: https://github.com/lifeosm/harness/releases/tag/v0.2.0

Two criteria are amended to what shipped. One row of the README table runs into the next sentence; the fix goes to v0.2.1.
-->

<!-- 2027-01-02T13:32Z https://github.com/lifeosm/harness/issues/10#issuecomment-8307989247
The original plan called for `harness/session@2` and an upgrade on write. The [v0.2.0 review, D21](https://github.com/lifeosm/harness/blob/main/.github/reports/20261129T103625Z.md) kept `harness/session@1` and chose a one-time manual conversion for v0.1 notes.
-->
