---
code: HRNS-21
id: I_kwDOV_KtYs8AAAABjjDCOA
databaseId: 6680527416
number: 21
url: https://github.com/lifeosm/harness/issues/21
title: "with: say why a launch recorded no session"
issueType: Bug
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-11-29T15:27:29Z
updatedAt: 2026-11-29T15:27:30Z
lastEditedAt: null
closedAt: null
---

# with: say why a launch recorded no session

## Problem

`harness with claude|codex` learns about a session only from the agent's hooks: the hook links the session to the launch and creates its note. When the hooks do not run, the agent works as usual and, after it exits, harness prints nothing: no card, no note, not a word on why. They do not run when `harness init` was never run or ran with `--no-hooks`, when `harness hooks uninstall` removed them, when the command in them points to a binary that is gone, when `HARNESS=off` is in the environment, and in Codex until its hooks are trusted in `/hooks`.

What follows from the silence:

- The session is lost to harness for good. Nothing records it: there is no note in the Logbook, no verdict and no summary, and `harness mark` later answers `no session matches`, since only the hook creates a note. The transcript stays with the agent, but no command of harness records it after the fact.
- The silence looks like success. A human who expects the card sees the agent exit as without harness and cannot tell a missing hook from a session with nothing to ask; `harness hooks status` would say why, but nothing points to it.
- It repeats on every launch until the hooks are fixed, and [[HRNS-5]] would make it the default: with `claude` and `codex` going through `harness with`, every session would be lost the same way.
- The exit code and the terminal are not affected: they stay the agent's.

## PoC

```bash
$ harness hooks uninstall
$ harness with claude          # any session, then /exit
$ echo $?
0                              # the agent's code; no card, no note, nothing from harness
$ harness hooks status
hooks    ~/.claude/settings.json: none
hooks    ~/.codex/hooks.json: none
```

Checked on 2026-11-29 with v0.2.1 and a stand-in agent in an empty home: the agent's output and its exit code, and not a line from harness.

## Expected behavior

A launch that ends with no session linked, while the agent's hooks are not as `harness hooks install` would leave them or are turned off, ends with one line on stderr that names the cause and the step that fixes it. Everything else stays as it is: the exit code is the agent's, and a launch that recorded a session prints nothing new.

## Acceptance criteria

- [ ] The first step settles, against the source of the Codex version tested, whether harness can tell that Codex has not trusted a hook; the answer and the version are written into this issue. If it cannot, the line for Codex names `/hooks`.
- [ ] After a launch with no session linked, the line names the agent and the cause: hooks missing or out of date (`harness hooks install`), turned off by `HARNESS` (the variable), not trusted in Codex (`/hooks`), as far as the first step allows.
- [ ] A launch that linked a session never prints the line, whatever the state of the hooks; a stale hook that still runs is for `harness hooks status`.
- [ ] A launch whose agent exits before any session starts (`harness with claude --version`) prints nothing when the hooks are installed.
- [ ] The line is not printed after SIGTERM or SIGHUP asked harness to stop; the check reads local files only and does not delay the exit.
- [ ] Tests cover the decision for missing, stale, turned off and installed hooks, with and without a session linked; `tests/e2e.sh` runs a launch on a config without hooks and sees the line.

## Out of scope

Installing the hooks from `with` (it would write the agent's settings without asking); recording a lost session after the fact; changing `harness hooks status`.
