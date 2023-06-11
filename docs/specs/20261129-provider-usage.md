---
uid: d702ee61-a7ac-4849-a1b7-e41f0280a810
timestamp: 2026-11-29T09:12:03Z
model: claude-opus-5.5
---

# summary: one shape for the usage and the time of both providers

A summary is written by OpenAI or Anthropic, and each reports tokens and time in its own shape. To compare models, efforts and prompts, and to price a summary later, harness stores one shape for both, keeps the provider's raw object next to it, and records here what was mapped, why, and as of when. This document decides the shape and the mapping; the code is [[HRNS-10]].

## Context and problem

**Current state.** `summary` in the note's JSON records provider, model, effort, `at` and `marked_at`, but no tokens and no duration. The only measure of time is `at - marked_at` (75 s for a real session on 2026-11-29), which mixes process start, transcript extraction, upload, queue, generation and possible retries.

**Who is affected.** The maintainer comparing summaries across providers and efforts, and later the weekly review that will need cost and latency per session.

**Why now.** v0.2.0 adds `usage` and timing ([[HRNS-10]]). The providers' contracts change over time, so the mapping is tied to the date it was checked: 2026-11-29.

## Goals and non-goals

**Goals.**

- One set of counters and one set of durations for both providers, with the same meaning.
- The raw provider object kept, so a later correction of the mapping can recompute old notes.

**Non-goals.**

- Prices and cost in money: they change more often than tokens and are computed when reading.
- Other providers: added with their own row in the mapping when they appear.

**Success criteria.**

- **SC-1.** For any two notes, `usage.input`, `usage.output` and `duration_ms` mean the same thing whatever the provider.

## Scenarios, requirements and invariants

### S-1. Compare two summaries

**Actor and intent.** The maintainer wants to know which of two summaries cost more and waited longer.

**Preconditions.** Both notes were summarized by v0.2.0 or later, by different providers.

**Main path.**

1. The maintainer reads `summary.usage` and `summary.duration_ms` of both notes.
2. The numbers are directly comparable; `server_ms` shows how much of the wait was the provider's.

**Acceptance.** Given one OpenAI and one Anthropic summary; when their `usage.input` and `usage.output` are compared; then neither counts cached or reasoning tokens twice or leaves them out.

**Edges and failures.** A counter the provider did not return is absent, not zero. A timed-out attempt has unknown usage. A response that fails validation still records its usage.

### Requirements

- **REQ-1.** `usage` has `input`, `cached`, `cache_write`, `output`, `reasoning` as defined in the mapping, and `raw`, the provider's object as returned.
- **REQ-2.** `duration_ms` is measured by harness from the first byte sent to the last byte received, summed over attempts; `attempts` counts them.
- **REQ-3.** `server_ms` is the provider's own processing time of the successful attempt, from a response header; absent if the header is.

### Invariants and constraints

- **INV-1.** `cached <= input`, `reasoning <= output`, `server_ms <= duration_ms` when all are present.
- **CON-1.** The facts below were checked on 2026-11-29 with `anthropic-version: 2023-06-01` (Messages, `claude-opus-5-5`) and `openai-version: 2020-10-01` (Responses, `gpt-6-luna`), by documentation and by one real request each.

## Solution model and contracts

The mapping, as of 2026-11-29:

| Field | Meaning | OpenAI Responses | Anthropic Messages |
|---|---|---|---|
| `input` | every input token, cached or not | `usage.input_tokens` (includes cached) | `usage.input_tokens + cache_creation_input_tokens + cache_read_input_tokens` (`input_tokens` excludes both) |
| `cached` | input read from the cache | `input_tokens_details.cached_tokens` | `cache_read_input_tokens` |
| `cache_write` | input written to the cache | `input_tokens_details.cache_write_tokens` | `cache_creation_input_tokens` |
| `output` | every output token | `usage.output_tokens` (includes reasoning) | `usage.output_tokens` |
| `reasoning` | the part of `output` spent on reasoning | `output_tokens_details.reasoning_tokens` | `output_tokens_details.thinking_tokens` |
| `server_ms` | the provider's processing time | header `openai-processing-ms` | header `server-timing: x-originResponse;dur=<ms>` |

Observed on 2026-11-29 (tiny requests): OpenAI `openai-processing-ms: 1843` against 3.53 s on the client, body `created_at`/`completed_at` in whole seconds; Anthropic `server-timing … dur=1688` against 2.22 s on the client, no time in the body.

```json
"usage": {"input": 61234, "cached": 0, "cache_write": 0, "output": 2104, "reasoning": 1450, "raw": {…}},
"duration_ms": 74210, "attempts": 1, "server_ms": 72950
```

## Security and privacy

`raw` holds counters only; response headers other than the two timings are not stored, so no request ids or organization ids reach the note.

## Migration, rollout and rollback

Notes of `harness/session@1` have no `usage`; they gain it only when summarized again. A corrected mapping is applied by recomputing the normalized fields from `raw`.

## Operations

When a provider changes its shape, the fixtures of the real responses in the tests fail first; the mapping table here gets a new dated row rather than an edit of the old one.

## Decisions and alternatives

| Decision | Why | Alternatives and their real strengths | Cost and the condition to revisit |
| -------- | --- | ------------------------------------- | --------------------------------- |
| Normalized counters plus `raw` | Comparable at a glance, recomputable later | Raw only: no mapping to get wrong, but every reader must know both APIs | One mapping to maintain; revisit when a provider changes `usage` |
| `server_ms` from headers | Millisecond precision for both providers | OpenAI `completed_at - created_at`: in the body, but whole seconds and OpenAI only | Headers are less documented than bodies; revisit if one disappears |
| No money in the note | Prices change; tokens are facts | Store cost: cheaper to read, wrong after a price change | A price table is needed when reading |
| Change nothing | No work | — | Rejected: the maintainer cannot compare summaries |

## Verification

| ID | How it is checked | Expected evidence |
| -- | ----------------- | ----------------- |
| SC-1 | Unit tests on saved real responses of both providers | The same normalized fields for equivalent counts |
| REQ-1 | Fixtures with and without cache and reasoning | Absent counters stay absent |
| REQ-2 | A test server with a delay and a retry | `duration_ms` covers both attempts, `attempts` is 2 |
| INV-1 | The same fixtures | The inequalities hold |

**Acceptance slice.** One real summary of each provider on the candidate build, recorded in [[HRNS-16]].

## Risks, assumptions and open questions

| ID | Statement | If it goes wrong or stays open | How to check or close, and by when |
| -- | --------- | ------------------------------ | ---------------------------------- |
| Q-1 | Does OpenAI `input_tokens` include `cache_write_tokens`? | `input` may count them twice or miss them | Investigation of [[HRNS-10]], before code: documentation and a request that writes to the cache |
| Q-2 | Does Anthropic `output_tokens` include `thinking_tokens`? | `reasoning <= output` may not hold | Same investigation: a request with thinking on |
| Q-3 | Do `openai-processing-ms` and `x-originResponse` measure the same span? | `server_ms` compares well within a provider, less across | Same investigation: documentation; otherwise state it in the README |

## Consequences

The note can answer "how much and how long" per summary; the weekly review and price estimates become possible. The mapping is debt that has to follow the providers.

## External review

Discussed on 2026-11-29 by claude-opus-5.5, fable-5.2-medium and gpt-6-astra-high; the maintainer chose normalized counters with `raw` over raw-only.

## Sources

- Real requests to both APIs on 2026-11-29 — the fields and headers in the mapping.
- [OpenAI API reference, Responses](https://developers.openai.com/api/reference) via Context7 — checked 2026-11-29; `created_at`, `completed_at`, `usage` details.
- [Anthropic prompt caching, tracking cache performance](https://platform.claude.com/docs/en/build-with-claude/prompt-caching#tracking-cache-performance) — cited by gpt-6-astra-high on 2026-11-29; the total input formula.
