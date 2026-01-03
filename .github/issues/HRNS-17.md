---
code: HRNS-17
id: I_kwDOV_KtYs8AAAABjfjdzw
databaseId: 6676864463
number: 17
url: https://github.com/lifeosm/harness/issues/17
title: "design: run harness for remote and headless sessions"
issueType: Task
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-11-29T08:59:02Z
updatedAt: 2027-01-02T13:33:07Z
lastEditedAt: 2027-01-02T13:33:07Z
closedAt: null
---

# design: run harness for remote and headless sessions

## Motivation

harness assumes one local Mac and a human at the keyboard: the launcher asks for the verdict in the terminal the agent used, the card talks to that terminal directly (an inline viewport may query the cursor position, which can stall over tmux or ssh), the keys live in the macOS keychain and the transcripts in the local home. Agents also run elsewhere: over ssh on another machine, in cloud sessions, and headless (`claude -p`, `codex exec`, CI, agents started by agents), where nobody is there to give a verdict. Before harness grows into those places, it needs a design that says what a session, a verdict and a note mean there.

## PoC

```bash
$ ssh box 'harness with claude …'     # where is the card drawn, where is the note written?
$ harness with --headless codex exec "…" </dev/null
headless: verdict left wip; the note waits for a human or a rule
```

## Acceptance criteria

- [ ] A design note in `docs/specs/` answers, for ssh, cloud and headless sessions: where the transcript is read, where the note is written, who gives the verdict and when (later by a human, a rule such as the exit code, or a judge model, always marked as not human), and what the card and the summary do without a TTY.
- [ ] Start from v0.4.1 and identify local dependencies (Keychain, terminal queries, hook paths and the session browser). For each environment, explain how to replace or meet those dependencies. Verify all three agents against versioned documentation.
- [ ] Cover the Antigravity invocations harness excludes from local tracking (`--hub`, `--remote-agent`, `--remote-control`, `--server` and `acp`). Separate CLI sessions from App and IDE activity. Explain how Batch and Agent work relate to each case and when a session is safe to resume.
- [ ] It proposes follow-up issues, or says why a case should stay out.

## Out of scope

Implementing any of it; a server or sync between machines; AgentOS, which is a sibling project in early design.
