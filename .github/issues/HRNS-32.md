---
code: HRNS-32
id: I_kwDOV_KtYs8AAAABt9FXDA
databaseId: 7378917132
number: 44
url: https://github.com/lifeosm/harness/issues/44
title: "agents: time to declaude — give Antigravity CLI full harness support"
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
createdAt: 2026-12-30T06:44:24Z
updatedAt: 2026-12-31T14:39:39Z
lastEditedAt: 2026-12-30T06:45:20Z
closedAt: 2026-12-31T14:39:39Z
---

# agents: time to declaude — give Antigravity CLI full harness support

## Motivation

**Time to declaude.** Someone switching from Claude Code to Google Antigravity should be able to keep the whole harness workflow, from the first turn to resuming a marked session. Lead with Antigravity and Codex on the site. Keep Claude Code available to people who still need it.

Anthropic describes training Claude on [public web content alongside other data](https://www-cdn.anthropic.com/files/4zrzovbb/website/037f06850df7fbe871e206dad004c3db5fd50340.pdf#page=10). We believe companies that draw on humanity’s shared knowledge owe users transparency and fair treatment of their work. Two examples explain our position.

- [Anthropic’s December 18, 2026 statement](https://www.anthropic.com/news/expanding-safeguards-ai-research) acknowledges that a June safeguard weakened some answers without telling affected users. Anthropic says it deliberately slowed improvements in public models’ ability to help with LLM research. It also announced limits on pretraining research starting with the next Opus, citing safety. Its internal research models are exempt from those limits.
- [Anthropic’s account of Umber Finch](https://support.claude.com/en/articles/19289096-removing-a-fraud-prevention-test-from-claude) says a December 15–27, 2026 anti-fraud test sent device reports including hashed identifiers, security settings and VPN or proxy status from a subset of personal Claude Desktop accounts. Anthropic acknowledges the code could access more than the test required. It says it stopped the test and is deleting the data. It explicitly excludes terminal Claude Code and says the test did not read chats, documents or typed text.

[Yann LeCun’s reply](https://x.com/ylecun/status/2134295429923676256) gives this effort its name. [MIT + No Capture](https://github.com/the-shop/mitnc) illustrates the wider objection to asymmetric restrictions on research.

## PoC

```sh
harness init
harness with agy
# Finish a turn, exit, mark success, then resume with the ID from the note.
harness with agy --conversation "$id"
```

Print this warning once to stderr before starting `harness with claude`, without asking for confirmation. Include a link to a new `/declaude/` page explaining the project’s position with the sources above.

> Time to declaude. Anthropic built its models on humanity’s shared knowledge. We believe it abuses its position and sometimes treats users and their work unethically. Try `harness with agy` or `harness with codex`.

## Acceptance criteria

- [ ] Install and remove [Antigravity CLI hooks](https://antigravity.google/docs/hooks/?tab=cli) in `~/.gemini/config/hooks.json` idempotently, preserving unrelated hooks and disabled settings. Stay silent, fast and exit 0. Respect `HARNESS=off` and `track_all` without collecting App or IDE sessions.
- [ ] Test cold and running shared servers against `agy --no-server` (CLI 1.6.5). A launch token must neither disappear nor carry over to concurrent or later sessions. Handle explicit server options and non-session subcommands safely. Explain unlinked launches when the cause is known.
- [ ] Use real hook payloads to check `conversationId`, `rootConversationId` and `transcriptPath`. The first completed turn creates a local `agy-<id>` note. Cancelling before a reply leaves no empty note. Subagents join its threads, a fresh root gets its own note and resume updates the original. Never write to Antigravity transcripts. Handle missing or partial logs without attaching someone else’s session.
- [ ] Exercise the exit card, skip, success, failure with a reason, wip, later `mark`, summary, retry and resume. Recognize `--conversation`, `--resume` and `-r`. Check agent-specific titles, model, rules and context. Send only the intended dialogue for summary, excluding tool output, hidden reasoning and injected metadata.
- [ ] Forward arguments, map explicit `--yolo` to `--dangerously-skip-permissions` only where supported, preserve the agent’s exit status and restore the terminal even on error.
- [ ] Test the warning and its link in interactive and redirected runs, including print mode. Leave help and version queries alone. Keep stdout clean and existing Claude launches, notes, optional tags and Codex behavior intact. No warning in hooks or for other agents.
- [ ] Replace Claude with Antigravity in the landing page, demos, quick start, metadata and social preview. Align the README, AGENTS.md, `init` hints and CLI help. Keep historical release notes and clearly labelled Claude compatibility instructions accurate.
- [ ] Cover the workflow with sanitized fixtures, Rust tests, clippy, `tests/e2e.sh` with real CLIs in temporary configs, a terminal card check and a review of the built site. Record the tested CLI versions.

## Out of scope

Changing the license, removing Claude support, replacing the summary providers or claiming that Antigravity has stronger privacy guarantees.
