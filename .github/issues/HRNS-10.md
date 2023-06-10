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
updatedAt: 2026-11-29T08:59:32Z
lastEditedAt: 2026-11-29T08:59:32Z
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

- [ ] The schema becomes `harness/session@2`; notes of `@1` are read as before and upgraded only when harness writes them for another reason; no bulk migration.
- [ ] `sha256` becomes `sections`, `source_bytes` becomes `transcript_bytes`, `template` is replaced by `headings`; a hand edit is still detected after the upgrade.
- [ ] `usage` holds the same counters for both providers, plus the provider's raw object; a counter the provider did not return stays absent, not zero:

  | Counter | OpenAI Responses | Anthropic Messages |
  |---|---|---|
  | `input`, all input tokens | `input_tokens` | `input_tokens + cache_creation_input_tokens + cache_read_input_tokens` |
  | `cached`, read from the cache | `input_tokens_details.cached_tokens` | `cache_read_input_tokens` |
  | `cache_write` | `input_tokens_details.cache_write_tokens` | `cache_creation_input_tokens` |
  | `output`, all output tokens | `output_tokens` | `output_tokens` |
  | `reasoning`, part of `output` | `output_tokens_details.reasoning_tokens` | `output_tokens_details.thinking_tokens` |

  The mapping is checked against both APIs' documentation and a real response of each before release.
- [ ] Time has the same shape for both: `duration_ms` and `attempts` measured by harness around the request; `server_ms` from the `openai-processing-ms` header or from `dur` of Anthropic's `server-timing: x-originResponse`, absent if the header is; the network and queue share is `duration_ms - server_ms`. OpenAI's `created_at` and `completed_at` are not stored: they are whole seconds and the header is finer. `marked_at` and `at` stay.
- [ ] `input` records what was sent, in bytes, and whether it was cut (the cut itself is HRNS-11).
- [ ] "Up to date" compares a fingerprint of what the request depends on (selected dialogue, verdict and reason, prompt, headings, provider, model, effort), not the transcript size.
- [ ] README describes every field of `@2`.

## Out of scope

Prices and cost in money (computed from the tokens when reading, not stored); the prompt file itself (HRNS-12).
