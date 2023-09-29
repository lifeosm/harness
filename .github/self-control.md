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

- [ ] **On v0.2.3, in a real terminal: the session tag**
  ([HRNS-28](issues/HRNS-28.md)), on the released build with the real Claude
  Code. Count the `tag` lines of the transcript while the card waits: a
  running Claude writes the tag it took again at its exit.
  - A new session marked `success` shows `#success` in `claude --resume`,
    and searching for `success` finds it.
  - A resume marked `wip` adds one tag line; the same verdict again adds
    none.
  - A tag of your own (`#mine`, appended while Claude is closed) gets the
    card's `t` line: without `t` it stays and `harness.log` says so, with
    `t` the verdict replaces it.
  - With `[claude] tag = false` the card writes no tag and `harness tag`
    refuses; back on, `harness tag <id>` writes the verdict of the note.
  - The `t` line in a window of 40–50 columns, on a light and a dark theme:
    the key stays visible, only the tail of the line is cut.

  What fails becomes an issue, and a fix ships in the next patch.

- [ ] **After the v0.2.3 tag: the first publication through brew-action and
  changelog-action.** Proven when `cd` is green with its `brew` and
  `changelog` jobs; the tap holds `harness--v0.2.3` on a verified commit
  whose message ends with the `Source:` and `Publisher:` trailers, and
  `catalog/harness/index.json` there has the tagline of the card; and
  octopot/kamil.samigullin.info holds `changelog/<date>-harness-v0.2.3/`
  with a green deploy. If a job failed, fix the cause it names and
  `gh run rerun <run-id> --failed`.

## Decisions waiting

- [ ] **Before planning v0.3.0**: review the visual report "harness v0.2.0:
  как устроен конец сессии" in Sparkle and accept or reject its risks and
  decisions, especially the files that grow without bound: `harness.log`, the
  session records in `sessions/`, the backups ([HRNS-6](issues/HRNS-6.md)), the
  empty summary locks and the prompt copies. What is not accepted becomes an
  issue; the decisions D1–D21 are in
  [the v0.2.0 report](reports/20261129T103625Z.md).

## Follow-ups without an issue

- [ ] **Before the next release**: the summaries use API keys created for
  harness, not the keys of Sushi (moved here on 2026-12-03 from
  [HRNS-4](issues/HRNS-4.md)). Proven when the keychain item
  `org.octolab.harness` holds keys issued for harness and `tests/e2e.sh`
  passes with them; otherwise issue them and replace.

- [ ] **When planning v0.3.0**: bound the log and the session records. Agreed
  on 2026-11-29 for v0.3: `harness.log` is capped with one `.1` copy, checked
  at launch and never in a hook; a session record in `sessions/` goes only when
  its note exists and its launch ended more than N days ago, and a resumed
  thread still links to its root (a test proves it); the summary locks stay;
  `prompts/<sha>.md` goes when no note names its sha. It becomes an issue of
  v0.3.0 together with [HRNS-6](issues/HRNS-6.md) for the backups; if it is
  dropped, the reason goes here before the item does.
