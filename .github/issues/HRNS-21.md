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
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2026-11-29T15:27:29Z
updatedAt: 2027-01-02T13:33:51Z
lastEditedAt: 2027-01-02T13:33:50Z
closedAt: 2026-11-30T12:20:20Z
---

# with: say why a launch recorded no session

## Problem

`harness with claude|codex` learns about a session only from the agent's hooks: the hook links the session to the launch and creates its note. When the hooks do not run, the agent works as usual and, after it exits, harness prints nothing: no card, no note, not a word on why. They do not run when `harness init` was never run or ran with `--no-hooks`, when `harness hooks uninstall` removed them, when the command in them points to a binary that is gone, when `HARNESS=off` is in the environment, and in Codex until its hooks are trusted in `/hooks`. In Codex they also run but cannot link the session when Codex runs it in its shared background server, whose environment has no `HARNESS_TOKEN` ([[HRNS-24]]).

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

- [x] The first step settles, against the source of the Codex version tested, whether harness can tell that Codex has not trusted a hook; the answer and the version are written into this issue. If it cannot, the line for Codex names `/hooks`.
- [x] After a launch with no session linked to it, the line says so ("no session linked to this launch") and names the agent and the cause, in this order: turned off by `HARNESS=off|0|false`; run by the shared Codex server (`[codex] shared_server = true` for the forms [[HRNS-24]] calls interactive, or `--remote`, which `codex exec` also honors); hooks of that agent missing or out of date (`harness hooks install`); not trusted in Codex (`/hooks`), as far as the first step allows.
- [x] A launch that linked a session never prints the line, whatever the state of the hooks; a stale hook that still runs is for `harness hooks status`. The check runs after the launch is unlocked and does not stop pending summaries from being handled.
- [x] A launch whose agent exits before any session starts (`harness with claude --version`) prints nothing when the hooks are installed.
- [x] The line is not printed after SIGTERM or SIGHUP asked harness to stop; the check reads local files only and does not delay the exit.
- [x] Tests cover the decision for missing, stale, turned off and installed hooks and for the shared server, with and without a session linked, on stderr, and with a non-zero exit of the agent; `tests/e2e.sh` runs a launch on a config without hooks and sees the line.

## Out of scope

Installing the hooks from `with` (it would write the agent's settings without asking); recording a lost session after the fact; changing `harness hooks status`.

<!-- 2027-01-02T13:33Z https://github.com/lifeosm/harness/issues/21#issuecomment-8308013932
Settled on 2026-11-30 against codex-cli 0.172.0 (`rust-v0.172.0`): Codex keeps `trusted_hash` and `enabled` per handler in `[hooks.state."<file>:<event>:<group>:<handler>"]` of `$CODEX_HOME/config.toml`, the hash over its own normalization of the handler. harness can tell a hook never trusted or turned off, and names `/hooks` then; it cannot tell a trusted hash that no longer matches a changed hook, which `harness hooks install` already names. Codex runs `SessionStart` with the first turn, so a Codex launch that ends before a turn links nothing and says nothing ([spec](https://github.com/lifeosm/harness/blob/main/docs/specs/20261130-codex-shared-server.md)).
-->
