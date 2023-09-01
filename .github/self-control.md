# Self-control

Open checks that outlive a working session: things to look at later, decisions
that are waiting, and follow-ups that still need an issue. Each item says when
to look, what proves it and what to do if it fails. An item is removed once it
is proven or moved into an issue.

## Watch

- [ ] **In the first days of v0.2.0** ([HRNS-16](issues/HRNS-16.md)): the
  manual scenarios M1–M7 in a real terminal, each ticked in the issue with the
  date and the build: the card in Terminal.app, iTerm2 and tmux, on a light and
  a dark theme; the summary watched to the end and let go with Esc; a closed
  terminal that does not stop it; a missing key and a broken prompt; `/rename`
  in Claude Code and in Codex; `NO_COLOR`, `TERM=dumb`, a narrow terminal and
  `motion = false`; a Russian template. Also: `codex resume` from another
  directory (the TUI asks which to use). What fails becomes an issue.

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
  each agent; `o` opens the note in its app. What fails becomes an issue, and a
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

- [ ] **When planning v0.3.0**: bound the log and the session records. Agreed
  on 2026-11-29 for v0.3: `harness.log` is capped with one `.1` copy, checked
  at launch and never in a hook; a session record in `sessions/` goes only when
  its note exists and its launch ended more than N days ago, and a resumed
  thread still links to its root (a test proves it); the summary locks stay;
  `prompts/<sha>.md` goes when no note names its sha. It becomes an issue of
  v0.3.0 together with [HRNS-6](issues/HRNS-6.md) for the backups; if it is
  dropped, the reason goes here before the item does.
