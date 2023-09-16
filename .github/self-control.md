# Self-control

Open checks that outlive a working session: things to look at later, decisions
that are waiting, and follow-ups that still need an issue. Each item says when
to look, what proves it and what to do if it fails. An item is removed once it
is proven or moved into an issue.

## Watch

- [ ] **On the released build, in a real terminal: the scenarios of v0.2.0**,
  moved here on 2026-12-03 from [HRNS-16](issues/HRNS-16.md),
  [HRNS-8](issues/HRNS-8.md) and [HRNS-9](issues/HRNS-9.md), which closed
  with the release. Record each here with the date and the build when it
  passes; what fails becomes an issue.
  - M1: success and failure in the card; Esc and Ctrl-C leave the note as it
    was; the card in Terminal.app, iTerm2 and tmux, on a light and a dark
    theme, with Cyrillic and emoji in the title and the reason.
  - M2: the summary is watched to the end; Esc detaches; a closed terminal
    does not stop it.
  - M3: a missing key and a broken prompt fail visibly with a retry command.
  - M4: `/rename` in Claude Code and in Codex gives the title; a title typed
    in the note survives.
  - M5: a v0.1 note adapted by hand reads as a v0.2 note; hand-edited
    sections survive a new summary.
  - M6: `NO_COLOR`, `TERM=dumb`, a narrow terminal and `motion = false`.
  - M7: a Russian template gives Russian headings and the prompt records
    them.
  - `codex resume` from another directory (the TUI asks which to use).

- [ ] **Left from v0.1.0** ([HRNS-4](issues/HRNS-4.md)), moved here on
  2026-12-03, the scenarios v0.2.0 does not cover: Codex before the hooks are
  trusted warns and writes nothing; `/clear` in Claude Code gives two notes
  and two questions; `/resume` inside Claude Code asks about that session
  with its result as the default, and Enter changes nothing; Ctrl-C
  interrupts the agent, not harness, and Ctrl-C at the question leaves the
  note `wip`; `-c`, `codex resume --last` and the bypass flags work as
  without harness; a terminal closed mid-session leaves a `wip` note that
  `harness wip` lists and `harness mark` marks. What fails becomes an issue.

- [ ] **In the first days of v0.2.2**, after the tag (the maintainer released
  it without them), on the released build, in a real terminal. Left from v0.2.1: `harness init` on the real config reads as
  ask, result and next blocks on a light and a dark theme; `harness hooks
  install` then `/hooks` in Codex asks nothing (the hooks did not move);
  `kill -TERM` of harness during the card and during the watch leaves the
  terminal usable in Terminal.app, iTerm2 and tmux. New in v0.2.2
  ([HRNS-24](issues/HRNS-24.md), [HRNS-22](issues/HRNS-22.md),
  [HRNS-23](issues/HRNS-23.md)): with Codex's shared server running,
  `harness with codex` and `harness with codex resume <id>` get a note on the
  first turn and a card after exit; so does `harness with codex fork --last`;
  `/new` gets a second note and card, also after `resume`; two launches in
  one folder beside a plain `codex`, which stays unrecorded; `resume` of a
  throwaway thread the server still has loaded shows it read-only with its
  history intact, and resumes it writable once the server lets it go; `[codex]
  shared_server = true` adds nothing and the line names the key; `--yolo` for
  each agent; `o` opens the note in its app. These runs with the server are
  also what [HRNS-24](issues/HRNS-24.md) left to a real terminal. What fails becomes an issue, and a
  fix of shipped behaviour goes into the next patch.

- [ ] **On 2026-12-07 after 06:00 UTC**: a scheduled run of `doctor.yml` is
  green (`gh run list -w doctor.yml -L 3`). None had fired by 10:27 UTC on
  2026-11-30, the first Monday it was due; a dispatch the same day was green
  (run 46395546626), so the App and its secrets can write to the tap, and
  only the schedule is unproven. If none fires again, find out why GitHub
  skips it, or file an issue.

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
