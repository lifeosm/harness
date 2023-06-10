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
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-11-29T08:41:29Z
updatedAt: 2026-11-29T08:41:29Z
lastEditedAt: null
closedAt: null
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

- [ ] The prompt is looked up in the Logbook as `Session summary.<model>.md`, then `Session summary.<provider>.md`, then `Session summary.md`, then the built-in text; the same text goes to OpenAI `instructions` and Anthropic `system`.
- [ ] The file holds instructions only, with one placeholder, `{{headings}}`; frontmatter is ignored; the JSON schema stays in the binary and is versioned as `contract: "session-summary@1"`.
- [ ] The note records the source and the sha256 of the text after the placeholder is filled; each prompt used is kept once in the state directory under its hash.
- [ ] A file that is not UTF-8, is empty, is larger than 32 KB or has an unknown placeholder makes no request: the summary fails with the file and the reason, in the card and in the note; there is no silent fallback to the built-in.
- [ ] A model response that does not match the schema fails the summary and leaves the note as it was; `parse_sections` no longer fills missing fields with defaults.
- [ ] `harness prompt show|init|check` exist and README describes the lookup.

## Out of scope

A template language beyond `{{headings}}`; prompts for anything other than the session summary; choosing a prompt by evaluation.
