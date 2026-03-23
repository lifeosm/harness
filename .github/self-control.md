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
  ([HRNS-24](issues/HRNS-24.md)): `harness with
  codex` and `harness with codex resume <id>` get a note on the first turn and
  a card after exit; so does `harness with codex fork --last`; `/new` gets a
  second note and card, also after `resume`; two launches in one folder
  beside a plain `codex`, which stays unrecorded; `resume` of a throwaway
  thread the server still has loaded shows it read-only with its history
  intact, and resumes it writable once the server lets it go. What fails becomes an issue, and a fix of shipped
  behaviour goes into the next patch.

- [ ] **On v0.4.1 or later in a real terminal**, finish the browser checks
  from [HRNS-34](issues/HRNS-34.md) and [HRNS-35](issues/HRNS-35.md).
  From a project subdirectory, find a session for each CLI. Check that
  Tab reveals the advertised number of hidden matches without losing
  the query and that `b` selects the parent of a Codex task.
  For an older Antigravity session matched
  through local history, inspect the evidence with `i`, change the origin
  with Space, reopen the browser and verify the choice. Restore the original
  setting. On light and dark themes, compare each CLI verdict with its
  note. Archive and restore a disposable session across launches, then
  resume the expected ID in its original working directory.
  Confirm that a mark preserves an existing Claude tag and the browser
  protects an active conversation. File an issue for any failure.

- [ ] **On the next live Antigravity CLI run** ([HRNS-32](issues/HRNS-32.md),
  [HRNS-33](issues/HRNS-33.md)), use a disposable project. Check that a
  completed turn produces one note, the card and the summary watch.
  Resume the same ID and confirm the note is reused. Run
  `harness resume with --yolo agy`, check the confirmation and cancel
  before starting the agent. File any mismatch with the CLI version and
  launch mode.

- [ ] **On the first installed v0.5.0 build**, repeat the review flow from
  [HRNS-37](issues/HRNS-37.md) and [HRNS-38](issues/HRNS-38.md) in each
  live CLI. Use disposable conversations. Preview and rename one, mark it
  and confirm the name survives the summary. Reopen another by exact ID,
  leave without a turn and skip the single card. Check that no note was
  created and the terminal still works. File any mismatch with the CLI
  version and the launch command, omitting conversation content.

## Decisions waiting

- [ ] **Open from v0.3.0 planning**, review the visual report "harness v0.2.0:
  как устроен конец сессии" in Sparkle and accept or reject its risks and
  decisions, especially the files that grow without bound: `harness.log`, the
  session records in `sessions/`, the backups ([HRNS-6](issues/HRNS-6.md)), the
  empty summary locks and the prompt copies. See [HRNS-36](issues/HRNS-36.md)
  for the agreed retention rules. Any remaining unaccepted risk becomes an
  issue; the decisions D1–D21 are in
  [the v0.2.0 report](reports/20261129T103625Z.md).

## Follow-ups without an issue

- [ ] **Overdue since v0.3.1**, replace the Sushi summary
  keys with keys issued for harness (from [HRNS-4](issues/HRNS-4.md)).
  Verify the issuing projects for both keys under `org.octolab.harness`
  in Keychain and run `tests/e2e.sh` with the new OpenAI key.
  If a key is missing or the summary fails, correct the project or
  credentials and rerun the test.
