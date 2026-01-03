# Self-control

Open checks that outlive a working session: things to look at later, decisions
that are waiting, and follow-ups that still need an issue. Each item says when
to look, what proves it and what to do if it fails. An item is removed once it
is proven or moved into an issue.

## Watch

- [ ] **On the released build, in a real terminal: what an emulator cannot
  show**, left from [HRNS-16](issues/HRNS-16.md), [HRNS-8](issues/HRNS-8.md),
  [HRNS-9](issues/HRNS-9.md) and v0.2.1. What fails becomes an issue.
  - The card in Terminal.app, iTerm2 and tmux, on a light and a dark theme,
    with Cyrillic and emoji in the title; `kill -TERM` of harness during the
    card and during the watch leaves each of them usable.
  - `harness init` on the real config reads as ask, result and next blocks
    on a light and a dark theme; `harness hooks install` then `/hooks` in
    Codex asks nothing (the hooks did not move).
  - A missing key and a broken prompt fail visibly with a retry command.
  - `/rename` in the real Claude Code and Codex gives the title; a title
    typed in the note survives.
  - A v0.1 note adapted by hand reads as a v0.2 note; hand-edited sections
    survive a new summary.
  - A Russian template gives Russian headings and the prompt records them.
  - `codex resume` from another directory (the TUI asks which to use).

- [ ] **Left from v0.1.0** ([HRNS-4](issues/HRNS-4.md)), with the real
  agents: `/clear` in Claude Code gives two notes and two questions;
  `/resume` inside Claude Code asks about that session with its result as
  the default, and Enter changes nothing; Ctrl-C interrupts the agent, not
  harness, and Ctrl-C at the question leaves the note `wip`; `-c` and
  `codex resume --last` work as without harness; a terminal closed
  mid-session leaves a `wip` note that `harness wip` lists and `harness mark`
  marks. What fails becomes an issue.

- [ ] **With Codex's shared server running**, on the released build
  ([HRNS-24](issues/HRNS-24.md), [HRNS-22](issues/HRNS-22.md)): `harness with
  codex` and `harness with codex resume <id>` get a note on the first turn and
  a card after exit; so does `harness with codex fork --last`; `/new` gets a
  second note and card, also after `resume`; two launches in one folder
  beside a plain `codex`, which stays unrecorded; `resume` of a throwaway
  thread the server still has loaded shows it read-only with its history
  intact, and resumes it writable once the server lets it go. What fails becomes an issue, and a fix of shipped
  behaviour goes into the next patch.

- [ ] **On the released v0.4.0 build in a real terminal**, verify the browser
  from [HRNS-34](issues/HRNS-34.md) on light and dark themes. This replaces
  the Claude tag check from [HRNS-28](issues/HRNS-28.md) because harness
  no longer writes tags. Find one session of each CLI from a subdirectory,
  check the note verdict, switch to agent work and back, archive and restore,
  then resume the right ID and cwd. Confirm the existing tag survives a mark
  and an active conversation stays protected. Open a follow-up issue
  if any of these checks fails.

## Decisions waiting

- [ ] **Open from v0.3.0 planning**, review the visual report "harness v0.2.0:
  как устроен конец сессии" in Sparkle and accept or reject its risks and
  decisions, especially the files that grow without bound: `harness.log`, the
  session records in `sessions/`, the backups ([HRNS-6](issues/HRNS-6.md)), the
  empty summary locks and the prompt copies. What is not accepted becomes an
  issue; the decisions D1–D21 are in
  [the v0.2.0 report](reports/20261129T103625Z.md).

## Follow-ups without an issue

- [ ] **Before the next release after v0.3.0**, replace the Sushi summary
  keys with keys issued for harness (from [HRNS-4](issues/HRNS-4.md)).
  Verify the keys under `org.octolab.harness` in Keychain and run
  `tests/e2e.sh` with the new OpenAI key. If a key is missing or the
  summary fails, correct the project or credentials and rerun the test.

- [ ] **Open from v0.3.0 planning**, file the retention work alongside
  [HRNS-6](issues/HRNS-6.md). The Antigravity release leaves retention
  unchanged. Keep the rules agreed on 2026-11-29 in the issue. Cap
  `harness.log` at launch with one `.1` copy and never rotate it in a hook.
  Remove a record in `sessions/` only if its note exists and its launch
  ended more than N days ago. Test that a resumed thread still links to its
  root. Keep the summary locks. Drop a copy in `prompts/` only once no note
  names its sha. If the work is dropped, record the reason here before
  removing this item.
