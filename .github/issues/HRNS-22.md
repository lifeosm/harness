---
code: HRNS-22
id: I_kwDOV_KtYs8AAAABjuzotw
databaseId: 6692858039
number: 22
url: https://github.com/lifeosm/harness/issues/22
title: "summary: show the note when the summary is written, or open it"
issueType: Feature
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2026-11-30T09:15:02Z
updatedAt: 2026-11-30T12:20:24Z
lastEditedAt: 2026-11-30T12:19:47Z
closedAt: 2026-11-30T12:20:24Z
---

# summary: show the note when the summary is written, or open it

## Motivation

When the summary is written while harness waits, the watch ends with `summary written in 0:55 · 22k in, 7.5k out`, and nothing says where the note is. The path is printed only when the summary is left to the background ([[HRNS-9]]), the case where it matters least. To read what was just written, the human has to find the note by the session id. Often the next step is to read it, so harness may also open it, when asked.

## PoC

```text
 * harness · success · harness v0.2.1
 | + read 9.6 MB · + 190 turns, 93 KB, not cut
 \ summary written in 0:55 · 22k in, 7.5k out
                                       # today: where is the note?

 | summary written in 0:55 · 22k in, 7.5k out
 \ ~/Logbook/claude-<session id>.md
                                       # expected: the path closes the block
```

## Acceptance criteria

- [x] When the summary is written or found up to date in the watch, the block ends with the path of its note, never cut, as the path for the background already is; with several sessions, each note is named. A failure keeps its retry command as the last line.
- [x] While the watch runs, `o` asks to open the note once its summary is written; the hint shows it next to `esc`. After the terminal is restored, each note written or found up to date is opened once, by its absolute path, with the system's default app for it (`open` on macOS), and its path is printed as well.
- [x] `[summary] open = true` opens the notes every time; the default is `false`, the path only.
- [x] Nothing opens on detach with Esc or Ctrl-C (even after `o`), with `--no-wait`, after SIGTERM or SIGHUP, or for a failed summary.
- [x] Opening never delays or fails the exit: a failure to open is one line, and the exit code stays the agent's.
- [x] Wherever the watch runs (with a terminal, `TERM=dumb` included), the path is printed; with no terminal there is no watch and nothing changes.
- [x] Snapshot tests of `watch::render` cover a written and an up-to-date summary, several sessions, mixed outcomes and the hint with `o`; the PTY regression uses a logging stand-in for `open` and checks the absolute path, a failing opener, and that Esc after `o` opens nothing; the release lists the manual scenario.

## Out of scope

Choosing the app (an editor, an `obsidian://` link); opening notes from `harness mark` or other commands; openers of other platforms.

<!-- 2026-11-30T11:57Z https://github.com/lifeosm/harness/issues/22#issuecomment-7277759011
Known limit of v0.2.2, accepted for the patch: the openers of the notes get one shared second after the terminal is restored. A failure an opener reports within it is one line; a failure reported later is not seen, so the exit is never held longer than that second.
-->
