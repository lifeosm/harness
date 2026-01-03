---
code: HRNS-12
id: I_kwDOV_KtYs8AAAABjfasnQ
databaseId: 6676720797
number: 12
url: https://github.com/lifeosm/harness/issues/12
title: "summary: read the prompt from the Logbook, versioned by its hash"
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
createdAt: 2026-11-29T08:41:29Z
updatedAt: 2027-01-02T13:32:46Z
lastEditedAt: 2027-01-02T13:32:46Z
closedAt: 2026-11-29T12:59:21Z
---

# summary: read the prompt from the Logbook, versioned by its hash

## Motivation

The summary prompt is compiled into the binary and versioned by a hand-bumped constant, `summary@1`. Changing a sentence needs a release, a new model may need a different prompt, and nothing checks that the constant was bumped. The prompt belongs with the templates in the Logbook, where the human can edit it, and its version should be its content.

## PoC

```bash
$ harness prompt show
source  4. Resources/Assets/System/Prompts/Session summary.gpt-6-luna.md
sha256  sha256:4be1…
…the text that would be sent…
$ harness prompt init        # writes the built-in prompt to the Logbook, never overwrites
```

## Acceptance criteria

- [x] The prompt is looked up in the Logbook as `Session summary.<model>.md`, then `Session summary.<provider>.md`, then `Session summary.md`, then the built-in text; the same text goes to OpenAI `instructions` and Anthropic `system`.
- [x] The file holds instructions only, with one placeholder, `{{headings}}`; frontmatter is ignored; the JSON schema stays in the binary and is versioned as `contract: "session-summary@1"`.
- [x] The note records the source and the sha256 of the text after the placeholder is filled; each prompt used is kept once in the state directory under its hash.
- [x] A file that is not UTF-8, is empty, is larger than 32 KB or has an unknown placeholder makes no request: the summary fails with the file and the reason, in the card and in the note; there is no silent fallback to the built-in.
- [x] A model response that does not match the schema fails the summary: the sections stay as they were and the JSON block records the failure (`status: failed`, `error`, `transient` and the failed request's own facts); `parse_sections` no longer fills missing fields with defaults.
- [x] `harness prompt show|init|check` exist and README describes the lookup.

## Out of scope

A template language beyond `{{headings}}`; prompts for anything other than the session summary; choosing a prompt by evaluation.

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/12#issuecomment-7256174208
Shipped in v0.2.0: https://github.com/lifeosm/harness/releases/tag/v0.2.0

One criterion is amended to what shipped: a failed summary leaves the sections as they were and records the failure in the JSON block.
-->

<!-- 2027-01-02T13:32Z https://github.com/lifeosm/harness/issues/12#issuecomment-8307994609
[D13 of the v0.2.0 review](https://github.com/lifeosm/harness/blob/main/.github/reports/20261129T103625Z.md) records why a response that fails schema validation leaves the existing sections intact and records the failure in the note.
-->
