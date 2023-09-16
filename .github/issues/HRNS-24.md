---
code: HRNS-24
id: I_kwDOV_KtYs8AAAABjvKV4Q
databaseId: 6693230049
number: 24
url: https://github.com/lifeosm/harness/issues/24
title: "with: record codex sessions that run in the shared app server"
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
createdAt: 2026-11-30T09:36:27Z
updatedAt: 2026-12-03T11:10:47Z
lastEditedAt: 2026-12-03T11:10:47Z
closedAt: 2026-11-30T12:20:28Z
---

# with: record codex sessions that run in the shared app server

## Problem

`harness with codex` records no session when Codex runs it in its shared background server. Codex 0.172 starts the TUI as a client of `codex app-server --managed-daemon`, a long-lived process that serves every TUI of the user and outlives them. The session and its hooks run in that server, and a hook gets the environment of the process that runs the session (`std::env::vars_os()` in `codex-rs/hooks/src/registry.rs`, tag `rust-v0.172.0`): the server's, where `HARNESS_TOKEN` is not. With `track_all = false` the hook takes the session for one harness does not track and does nothing, as designed. The hook's input names no client either (no pid, no client info, no per-thread config value), so the hook cannot tell which launch a session belongs to.

What follows:

- No session record, no note, no card after exit, not a line; the launch stays with `"roots": []`. The session is lost to harness for good, as in [[HRNS-21]].
- It happens to every interactive Codex session started through `harness with` while the server runs, and it runs all the time once started. [[HRNS-5]] would make it every Codex session of the user.
- `codex exec` runs in its own process and its sessions are recorded, and the server is one per `CODEX_HOME`, so `tests/e2e.sh` on a temporary config never meets it.

## PoC

```bash
$ harness with codex                  # a session with a few turns
$ pgrep -fl 'codex app-server'
51701 codex app-server --listen unix:// --analytics-default-enabled --managed-daemon
$ ps eww -p 51701 | grep -c HARNESS_TOKEN
0                                      # the TUI started by harness has it, the server does not
$ cat ~/.local/state/harness/launches/<token>.json
{ "agent": "codex", ..., "roots": [] }
$ ls ~/.local/state/harness/sessions/ | grep <session id>
                                       # nothing: no hook of harness saw the session
```

Observed on 2026-11-30 with harness v0.2.1 and Codex 0.172.0 on macOS: the session's lines in `~/.codex/logs_2.sqlite` carry the server's `process_uuid`, not the TUI's; `codex exec` sessions of the same hour were recorded. `codex --help` lists `--no-daemon`, "Run without the shared background server, even if it is already running"; the TUI then runs the session in its own process.

## Expected behavior

A session started by `harness with codex` is linked to its launch, gets its note on its first `Stop` and its card after exit, as with Claude Code, whether the shared server runs or not. harness runs an interactive Codex without the shared server unless the user keeps it with `[codex] shared_server = true`; such a launch, when it links no session, says why after exit in the line of [[HRNS-21]] (the TUI's alternate screen would wipe anything printed before).

What a session run this way does not get, and only it, while other sessions of the server keep everything (`rust-v0.172.0`, `codex-rs/tui/src/`): leaving the task running on exit (`app/input.rs`; work, `/goal` included, goes on only while the TUI is open), remote control with `/rc` (`app/remote_control.rs`), `codex queue` (`session_queue_commands.rs`), a pool of MCP connections shared with other sessions; and, not checked, a live view of the thread from the desktop or mobile apps. Leaving the task running would not fit harness anyway: the card after exit would ask for a verdict on unfinished work.

## Acceptance criteria

- [x] Investigation, before code, with the Codex version and the date in a dated spec in `docs/specs/`, against its source and in a real terminal with the server running: a new session, `resume` and `fork` with `--no-daemon` run their hooks with the launch's environment; the hooks stay trusted; Codex shows no warning; what `/new` sends to `SessionStart`; what happens when `resume` opens a thread the server still has loaded (read-only view, intact history, a writable resume after the server lets it go); whether `agents` should take the flag; since which version `--no-daemon` exists. The spec also holds the argument facts [[HRNS-23]] needs: the root position and that Codex refuses a repeated flag.
  (Amended on 2026-12-03: done in [the spec](../../docs/specs/20261130-codex-shared-server.md).)
- [x] harness decides from the arguments before `--` and from one bounded `codex --help` of the resolved binary, never in a hook: it adds `--no-daemon` as the first argument when no Codex subcommand is named or the first one is `resume` or `fork` (an allowlist; `agents` as the spec says). It adds nothing for any other subcommand (`exec`, `queue`, `remote-control`, `archive`, …), with `--remote` or `--remote=…`, when `--no-daemon` is already there (Codex refuses a repeat), when an option value equals a subcommand name, or when the help does not list the flag or cannot be read: then the arguments go as given, in one launch.
- [x] `[codex] shared_server = true` keeps the shared server; the default is `false`. The cause "run by the shared Codex server" in [[HRNS-21]] names this key or `--remote`, and only for the forms the rule above calls interactive.
- [x] With the server running, a launch links its session, the note appears on the first `Stop`, and the card follows the exit; the exit code stays the agent's. `/new` in that TUI gets its own root, note and card, as `/clear` does in Claude Code (today a second `startup` source with the launch's token becomes a thread of the last root, `src/hook.rs`).
- [x] The README and the changelog lead with it: `harness with codex` runs Codex without the shared server, what that turns off for the session, and how to keep the server.
- [x] Unit tests cover the rule on `-m resume`, a quoted prompt, `-- exec`, `exec` and its alias, `queue`, `--remote ADDR` and `--remote=ADDR` on either side of `resume`, a repeated flag, a missing flag in the help, and the real parser of `harness with`. The check with the server running is a manual scenario of the release: `tests/e2e.sh` runs `codex exec` with `-c` overrides, which already keep Codex off the server.

## Out of scope

Keeping the server and linking the session some other way, which is [[HRNS-25]]; guessing the session by folder, time or process (wrong with two launches in one folder); recording sessions lost before the fix; changing the server or its configuration; `--yolo`, which is [[HRNS-23]].

<!-- 2026-11-30T11:48Z https://github.com/lifeosm/harness/issues/24#issuecomment-7277565375
On the time bound of the help probe, for a later decision. `harness with codex` runs its own `codex --help` before every launch, even when the user asked for no help, to learn the subcommands and whether this Codex has `--no-daemon`. The probe is bounded at 1 s for its exit and its output together; past that, harness starts Codex with the arguments as given and the no-session line says it could not read the help. The case it guards is mostly synthetic: `codex --help` answers in about 10 ms, and a hang needs a wrapper around `codex` that is slow to start or leaves a child holding the pipe. The test with a wrapper that leaves `sleep 30` on the pipe exists to prove that bound, not because such a wrapper was seen. Keeping it is cheap (a few lines and one test); dropping it would make a hung probe hang the launch with no word.
-->

<!-- 2026-11-30T11:57Z https://github.com/lifeosm/harness/issues/24#issuecomment-7277760830
Known limit of v0.2.2, accepted for the patch: `/new` is told from a session started under the agent by the process that reports it, the first process above the hook that is not a shell. A hook command run through a non-shell wrapper (`env …`, `timeout …`, `mise exec …`) reports a new process each time, so `/new` there falls back to v0.2.1: a thread of the last root, with no note or card of its own. `harness hooks install` writes a bare command, so this needs a hand-edited hook.
-->

<!-- 2026-11-30T12:19Z https://github.com/lifeosm/harness/issues/24#issuecomment-7278283476
Shipped in v0.2.2 (https://github.com/lifeosm/harness/releases/tag/v0.2.2). Two criteria stay unticked: they need a real terminal with Codex's shared server running, and the maintainer released without them. The live checks of the investigation (a resume of a thread the server still has loaded, `fork`, trust in process) and `/new` getting its own note and card are in `.github/self-control.md`, "In the first days of v0.2.2"; what fails there becomes an issue for the next patch.
-->
