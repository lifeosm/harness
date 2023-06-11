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
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-11-29T08:41:20Z
updatedAt: 2026-11-29T11:53:55Z
lastEditedAt: 2026-11-29T11:53:55Z
closedAt: null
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

- [ ] The schema stays `harness/session@1`: the contract changes under the same version, on purpose, as harness has one reader so far; the notes of v0.1 are adapted once, by hand, and harness carries no code to convert them. (Amended on 2026-11-29: the plan was `@2` with an upgrade on write.)
- [ ] `sha256` becomes `sections`, `source_bytes` becomes `transcript_bytes`, `template` is replaced by `headings`; a hand edit is still detected in an adapted note.
- [ ] Investigation, before code: the open questions Q-1 to Q-3 of [the provider usage spec](../../docs/specs/20261129-provider-usage.md) are closed against both APIs' documentation and real responses, and the spec gets a dated row for every change of the mapping.
- [ ] `usage` holds `input`, `cached`, `cache_write`, `output`, `reasoning` and the provider's `raw` object, mapped as the spec says; a counter the provider did not return stays absent, not zero.
- [ ] Time has the same shape for both providers: `duration_ms` and `attempts` measured by harness, `server_ms` from the provider's header as the spec says; `marked_at` and `at` stay.
- [ ] `input` records what was sent, in bytes, and whether it was cut (the cut itself is HRNS-11).
- [ ] "Up to date" compares a fingerprint of what the request depends on (selected dialogue, verdict and reason, prompt, headings, provider, model, effort), not the transcript size.
- [ ] README describes every field of `@2`.

## Out of scope

Prices and cost in money (computed from the tokens when reading, not stored); the prompt file itself (HRNS-12).
