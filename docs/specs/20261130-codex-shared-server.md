---
uid: 5e532e5d-8026-47e5-be26-8672c8138cb2
timestamp: 2026-11-30T09:59:59Z
model: claude-opus-5.5-high
---

# with: how Codex runs hooks with and without its shared server

Codex 0.172 runs an interactive session in a shared background server, and the hooks of that session get the server's environment, where the launch's `HARNESS_TOKEN` is not; harness loses every such session ([[HRNS-24]]). This document records, as of 2026-11-30, where Codex runs hooks, which invocations take `--no-daemon`, where harness's own flags go in Codex's arguments, and how `/new` reaches the hooks. It decides the argument rule of `harness with codex`, the config key that keeps the server, and how a second `startup` session of one launch is linked; the code is [[HRNS-24]], [[HRNS-21]] and [[HRNS-23]].

## Context and problem

**Current state.** `harness with codex [args]` runs `codex [args]` with `HARNESS_TOKEN` in the environment; the hooks in `~/.codex/hooks.json` read it to link the session to the launch (`src/hook.rs`). Codex 0.172.0 starts the TUI as a client of `codex app-server --managed-daemon`, a long-lived process shared by every TUI of the user; the session runs there, and a hook gets a snapshot of that process's environment (`std::env::vars_os()`, `hooks/src/registry.rs:84`). Observed on 2026-11-30: a session of hours with no session record, the launch with `"roots": []`, the session's log lines in `~/.codex/logs_2.sqlite` under the server's process, while `codex exec` sessions of the same hour were recorded.

**Who is affected.** Everyone who starts an interactive Codex through `harness with` while the server runs: the session gets no note, no verdict, no summary, and nothing says why.

**Why now.** It is the only data-loss bug known in v0.2.1, and [[HRNS-5]] would route every Codex session through `harness with`.

## Goals and non-goals

**Goals.**

- A session of an interactive `harness with codex` is linked to its launch whether the shared server runs or not.
- harness adds arguments only where Codex accepts them, and never makes a working invocation fail.
- The user can keep the shared server, knowing the session will not be recorded.

**Non-goals.**

- Linking a session that runs in the shared server: [[HRNS-25]].
- Recording the permission mode of a session: [[HRNS-26]].

**Success criteria.**

- **SC-1.** With the server running, `harness with codex` and `harness with codex resume <id>` produce a note on the first `Stop` and a card after exit.
- **SC-2.** No invocation that works with plain `codex` fails under `harness with codex` because of an argument harness added.

## Scenarios, requirements and invariants

### S-1. A tracked session while the server runs

**Actor and intent.** The maintainer starts Codex through harness and expects a note.

**Preconditions.** The shared server runs; the hooks are installed and trusted; `[codex] shared_server` is unset.

**Main path.**

1. `harness with codex` runs `codex --no-daemon`; the TUI runs the session in its own process.
2. The hooks get the launch's environment and link the session; the note appears on the first `Stop`.
3. After exit, the card asks for the verdict.

**Acceptance.** Given a running server; when the maintainer runs one turn and exits; then the launch has one root, its note exists and the card is shown.

**Edges and failures.** `/new` in that TUI: a second root, its own note and card (REQ-6). A Codex without `--no-daemon` (before 0.156.0) or a help that cannot be read: nothing added, the session is lost as before and [[HRNS-21]] says so.

### S-2. Keeping the server

**Actor and intent.** A user who needs `/rc`, `codex queue` or leaving a task running on exit.

**Main path.** `[codex] shared_server = true`; `harness with codex` adds nothing; the session runs in the server; after exit the launch has no root and the line of [[HRNS-21]] names the key.

### Requirements

- **REQ-1.** harness adds `--no-daemon` as the first argument, `codex --no-daemon [args]`. At the root it merges into `resume` and `fork` (`cli/src/main.rs:2794`, test `resume_and_fork_preserve_no_daemon` at `:4014`) and cannot land after `--` or inside a prompt.
- **REQ-2.** The invocation is interactive, and takes the flag, when the first positional argument before `--` is not a Codex subcommand, or is `resume` or `fork`. Every other subcommand gets nothing: `exec` and `e` ignore the flag, `queue` refuses it (`tui/src/session_queue_commands.rs:39`), `remote-control` changes behaviour (`cli/src/main.rs:1565`), `archive`, `unarchive` and `delete` stop reusing the server. `agents` gets nothing in this version (Q-3).
- **REQ-3.** harness learns the subcommands, their visible aliases, the options that take a value, and whether `--no-daemon` exists from one `codex --help` of the resolved binary, bounded in time, before the launch and never in a hook; the hidden subcommands of 0.172.0 (`tcp-tunnel`, `git-credential`, `execpolicy`, `responses-api-proxy`, the alias `cloud-tasks`) and hidden root flags (`--yolo`, `--not-so-yolo`, `cli/src/main.rs:150-241`, `utils/cli/src/shared_options.rs:46,56`) are a fixed list. Walking the arguments, an option that takes a value consumes its operand, and one that takes several (`-i <FILE>...`) every argument up to the next option; options may follow the prompt, and a second positional after it is ambiguous, since Codex dispatches it as a subcommand (`codex hi remote-control` runs `remote-control`, checked with 0.172.0). An option harness does not know, a flag written with `=`, or an operand equal to the name of a subcommand other than `resume` and `fork` makes the invocation ambiguous (`-m resume` is interactive either way). One bound of 1 s covers the help's exit and its output, so a wrapper that leaves a child holding the pipe cannot hold the launch.
- **REQ-4.** Nothing is added, and the arguments go as given in one launch, when: the invocation is not interactive or is ambiguous; `--no-daemon` is already there (Codex refuses a repeat: "cannot be used multiple times", checked with 0.172.0); `--remote` or `--remote=…` is there (Codex refuses the pair, `tui/src/startup_orchestration.rs:16`); the help does not list `--no-daemon` or cannot be read; `[codex] shared_server = true`.
- **REQ-5.** `[codex] shared_server` is a boolean, default `false`. It keeps the server only where Codex would use it: Codex itself runs a session in process with `--oss`, `--profile`, `--strict-config`, `--dangerously-bypass-hook-trust`, `--search`, `--approve-for-me` (it becomes overrides), `CODEX_EXEC_SERVER_URL`, or a `-c` other than a boolean `features.<name>` or `tui.fullscreen_transcript`, a non-empty `features` table of booleans or a `tui` table of `fullscreen_transcript` alone, the value read as TOML, the key trimmed and `use_legacy_landlock` read as a feature, `-c=KEY=V` as `-c KEY=V` (`tui/src/daemon_startup.rs:62-122`), and then the line of [[HRNS-21]] does not blame the key.
- **REQ-5a.** When harness adds nothing to an interactive or ambiguous invocation that Codex would run in its server (the help unreadable or without the flag, arguments it cannot read), the line of [[HRNS-21]] says so as the last cause, after the hooks and the trust: Codex may have run it in its shared server.
- **REQ-6.** A `startup` session of a launch that already has a root is a new root when it comes from the process of the launch's last root (Codex `/new` sends `startup`: `FreshSessionStart::NewConversation` carries no source, `tui/src/app/event_dispatch.rs:283`, and `InitialHistory::New` maps to `Startup`, `core/src/session/session.rs:2178`), and a thread when it runs in another process under the launch. The process is told by the hook: past the shells that run the hook command, the first process up is the one that reports the session, and the session record keeps its pid. A second `startup` reported from the process of the launch's last root is `/new`; from any other process it is a thread. A session started from the agent's shell tool is a process of its own even when the shell execs it (`sh`, `bash` and `zsh` exec a simple `-c` command), and an npm shim does not matter, since both sessions of the TUI report from the same binary. A root resumed in a launch takes the process of that launch, so `/new` after `resume` is a root too. A root of 0.2.1, without the pid, keeps today's rule; so does a hook run through a non-shell wrapper (`env`, `timeout`), which reports a new process each time. `/clear` sends `clear` (`event_dispatch.rs:617`) and stays a root, as today.
- **REQ-7.** harness reads its own options only before the agent name; everything after it goes to the agent. Today clap also takes them after it: `harness with codex --help` prints harness's help (checked with 0.2.1).
- **REQ-8.** `harness with --yolo` adds the agent's documented flag as the first argument: Codex `--dangerously-bypass-approvals-and-sandbox` (a root flag; its hidden alias `--yolo`, `utils/cli/src/shared_options.rs:54-59`), Claude Code `--dangerously-skip-permissions`. For Codex nothing is added when the flag or its alias is already before `--`; when the arguments carry `--remote` (`exec --remote` refuses it, `exec/src/remote.rs:13-31`: the server configures the agent); when the arguments choose the approvals (`-a`, `--ask-for-approval`, `--approve-for-me`, `--not-so-yolo`), which Codex refuses with it (`tui/src/cli.rs:148-152`, `utils/cli/src/shared_options.rs:44-49`); or for a subcommand that runs no session (`queue` refuses the overrides the flag becomes): then harness says in one line that it left `--yolo` out. It is added only to a form harness has read: the TUI forms, `exec`, `e`, `review`; an invocation it cannot read, or a help it cannot read, gets nothing and the line (review round 3). Claude Code accepts a repeat (checked with 2.1.332).

### Invariants and constraints

- **INV-1.** A hook never runs `codex` and never reads its help: the probe belongs to the launcher.
- **INV-2.** An argument harness adds never turns a working invocation into a failing one (SC-2).
- **CON-1.** The facts were checked on 2026-11-30 against Codex at tag `rust-v0.172.0` (commit 3d86e43), paths under `codex-rs/`, with the installed `codex-cli 0.172.0` for argument parsing only, and Claude Code 2.1.332.

### Facts for [[HRNS-21]]

- **Codex runs `SessionStart` with the first turn**, not when the TUI opens (`core/src/session/turn.rs:412`, `hook_runtime.rs:133`): a Codex launch that ends before a turn links no session, and that is not an error.
- **Trust is a hash harness does not repeat.** Codex keeps `[hooks.state."<file>:<event>:<group>:<handler>"]` with `trusted_hash` and `enabled` in `$CODEX_HOME/config.toml` (`hooks/src/lib.rs:125`); the hash is a SHA-256 over Codex's own TOML normalization of the handler (`hooks/src/engine/discovery.rs:992`). harness can tell a hook that was never trusted or was turned off (no `trusted_hash`, `enabled = false`), not one whose trusted hash no longer matches after a change. It names `/hooks` in the first case only; `harness hooks install` already names `/hooks` after a change. `--dangerously-bypass-hook-trust` skips the trust, not `enabled = false`, so a hook turned off is named even then.

## Solution model and contracts

| Invocation | First positional | Adds `--no-daemon` | Why |
|---|---|---|---|
| `codex`, `codex "fix it"`, `codex -m x "fix it"` | none or a prompt | yes | interactive TUI |
| `codex resume …`, `codex fork …` | `resume`, `fork` | yes | interactive TUI, the root flag merges |
| `codex exec …`, `codex e …`, `codex review …`, `codex mcp …` | another subcommand | no | not a TUI session, or the flag has another effect |
| `codex queue …`, `codex remote-control …`, `codex archive …` | another subcommand | no | refuses or changes meaning |
| `codex agents …` | `agents` | no | Q-3 |
| `codex --remote unix:// …` | any | no | refused pair |
| `codex --no-daemon …` | any | no | already there |
| `codex -X …` (an option harness does not know), `codex -C exec …` (an operand equal to a name) | ambiguous | no | conservative |
| `codex -- exec` | none before `--` | yes | `exec` is a prompt there |
| `codex --yolo`, `codex -m resume` | none, or `resume` read either way | yes | hidden flag known; both readings interactive |
| `codex --help`, `codex -V` | — | no | no session; [[HRNS-21]] says nothing |

`--no-daemon` turns off, for that session only: leaving the task running on exit (`tui/src/app/input.rs:646`), `/rc` (`tui/src/app/remote_control.rs:174`), `codex queue`, the MCP connections shared with other sessions of the server, and probably the live view of the thread from the desktop and mobile apps (not checked). Other sessions of the server keep everything.

## Security and privacy

`--yolo` turns off the agent's safety checks; harness adds it only when the user typed it, says what it turns off in `--help` and the README, and no automated test runs a real model with it. The probe reads Codex's help only; nothing is sent anywhere.

## Migration, rollout and rollback

No state changes shape. A user who relied on the shared server for sessions under harness sets `[codex] shared_server = true`; the changelog leads with it. Rollback is the key, or the previous version.

## Operations

When Codex renames or adds a subcommand, the probe sees it in `--help`; a hidden one needs a line in the fixed list. When a version drops `--no-daemon`, nothing is added and [[HRNS-21]] names the loss.

## Decisions and alternatives

| Decision | Why | Alternatives and their real strengths | Cost and the condition to revisit |
| -------- | --- | ------------------------------------- | --------------------------------- |
| `--no-daemon` by default | The session's environment carries the token; the only reliable link in 0.172 | Link by folder and time: keeps the server, but guesses wrong with two launches in one folder; `thread/start` over the control socket ([[HRNS-25]]): keeps the server, unproven | The session loses `/rc`, queue, leave-running; revisit with [[HRNS-25]] |
| An allowlist of interactive forms | A wrong flag breaks a working launch (`queue` refuses it) | "All but `exec`": shorter, but fails on `queue`, changes `remote-control` | A new interactive subcommand needs a line |
| The help as the source of names | Follows Codex versions without a release of harness | A fixed list only: no process spawn, but stale after an update | One short process per launch; revisit if it is slow |
| `/new` as a root by the reporting process | Matches `/clear` in Claude Code: one card per conversation; an exec'd shell cannot fool it (review round 1) | The agent's pid and an ancestry walk: misreads a nested agent a shell exec'd; every `startup` a root: a nested process without a marker would get its own card | The session record keeps one pid; a hook wrapped in a non-shell (`timeout harness hook …`) keeps today's rule |
| Change nothing | No work | — | Rejected: every interactive session is lost |

## Verification

| ID | How it is checked | Expected evidence |
| -- | ----------------- | ----------------- |
| REQ-1–REQ-4 | Unit tests of the argument rule on the cases of the table, a help fixture of 0.172.0, a help without the flag, an unreadable help | The arguments as in the table |
| REQ-5 | Config tests | Default `false`, `true` adds nothing |
| #22 opener | Unit and PTY: a logging and a failing `open`; one shared bound of 1 s | A failure reported after the second is not seen: a documented limit |
| REQ-5a | Unit tests of the plan and the cause order | The cause after the hooks and the trust |
| REQ-6 | Hook tests on process trees, an exec'd shell included; a second `startup` from the root's process and from another | Root and thread |
| REQ-7, REQ-8 | `try_parse_from` tests of `harness with`; the stand-in agent records its arguments | Options after the agent reach it; one flag, first |
| SC-1 | Manual, real terminal, server running | A note on the first `Stop`, a card after exit |
| SC-2 | The table's cases against the stand-in, and `codex <args> --help` of the real binary for parsing | No new parse errors |

**Acceptance slice.** The maintainer's Mac with the shared server running and the hooks trusted: `harness with codex`, `resume <id>`, `/new`, two launches in one folder beside a plain `codex` (which stays untracked), `[codex] shared_server = true`.

## Risks, assumptions and open questions

| ID | Statement | If it goes wrong or stays open | How to check or close, and by when |
| -- | --------- | ------------------------------ | ---------------------------------- |
| Q-1 | With `--no-daemon` the hooks run in the TUI process with its environment | The fix links nothing | Read: `registry.rs:84` snapshots the running process, `exclusion()` puts the session in process (`tui/src/daemon_startup.rs:69`). Closed on 2026-11-30 by the maintainer with codex-cli 0.172.0 and harness 0.2.1, the server running: `harness with codex --no-daemon`, one turn, exit; the note appeared, the card asked, and Codex logged the turn with `rpc.transport="in-process"`. Codex took longer than usual to exit: noted, not explained (it shuts the session down in its own process) |
| Q-2 | `resume` of a thread the server still has loaded | Two writers of one rollout, or a read-only view | Live check with a throwaway thread before the release; only `harness with codex resume <id>` of a thread started outside harness can meet it |
| Q-3 | Should `agents` take the flag? | A session browser started there stays on the server | Left out in v0.2.2; revisit with a live check |
| Q-4 | `/new` sends `startup` | REQ-6 misfires | Read in the source (above); live check with the hook log before the release |
| Q-5 | The hooks stay trusted in process | Codex asks again | Trust lives in `~/.codex/config.toml` by definition hash, not by process; live check with SC-1 |

## Consequences

Sessions under harness are recorded again; they lose the shared server's features, and the changelog says so first. harness now depends on Codex's help format and subcommand names; the fixtures fail first when they change.

## External review

Researched on 2026-11-30 by claude-opus-5.5-high, claude-fable-5.2-medium and gpt-6.2-astra-high on one brief, then the plan of v0.2.2 validated by the same two; the maintainer chose `--no-daemon` by default with a key to keep the server, and left linking on the server to [[HRNS-25]].

## Sources

- `openai/codex` at `rust-v0.172.0`, under `codex-rs/` — read 2026-11-30: `hooks/src/registry.rs`, `tui/src/daemon_startup.rs`, `tui/src/startup_orchestration.rs`, `tui/src/cli.rs`, `cli/src/main.rs`, `tui/src/app/event_dispatch.rs`, `core/src/session/session.rs`, `core/src/hook_runtime.rs`, `tui/src/session_queue_commands.rs`, `tui/src/app/remote_control.rs`, `tui/src/app/input.rs`, `utils/cli/src/shared_options.rs`.
- `tui/src/cli.rs` at `rust-v0.155.0` (no `no_daemon`) and `rust-v0.156.0` (has it) — read 2026-11-30 through the GitHub API.
- `codex-cli 0.172.0` and Claude Code 2.1.332 on macOS, 2026-11-30: `--help` output and parse errors of repeated flags, no session started.
