---
code: HRNS-8
id: I_kwDOV_KtYs8AAAABjfailg
databaseId: 6676718230
number: 8
url: https://github.com/lifeosm/harness/issues/8
title: "cli: ask for the verdict in a card"
issueType: Feature
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-11-29T08:41:11Z
updatedAt: 2026-11-29T14:48:08Z
lastEditedAt: 2026-11-29T14:48:08Z
closedAt: null
---

# cli: ask for the verdict in a card

## Motivation

After the agent exits, harness asks for the verdict as a line of text: `Result success / failure / [wip]: `. It works, but it is the one moment the human spends with harness, and it looks like a debug prompt. The verdict is a choice of three and should be chosen, not typed; the card should carry the identity of the site while staying a terminal citizen: inline under the agent's output, readable on light and dark themes, and never able to lose the verdict or break the terminal.

## PoC

```text
+-- h / harness ---------------------------------------------+
|                                                            |
|  Sandbox and Solver move                                   |
|  ● claude 52a9bd98   @Development://harness   54 min       |
|                                                            |
|  Your result                                               |
|     success     [> failure ]     wip                       |
|                                                            |
|  Why?  optional                                            |
|  > the tests were not run|                                 |
|                                                            |
|  Enter save   Esc back   Ctrl-C cancel                     |
+------------------------------------------------------------+
```

After saving, the card stays in the scrollback as a receipt: the verdict, the reason, what happens to the summary; the resume command follows as plain, selectable text.

## Acceptance criteria

- [x] The card is drawn with Ratatui in an inline viewport over Crossterm on stderr, never in the alternate screen; Ratatui is built without default features and with one Crossterm version in the tree.
- [x] The state machine (`update`) and the drawing (`view`) are pure, so the card is covered by snapshot tests (ratatui `TestBackend`) without a TTY.
- [x] Arrows, Tab and `s`/`f`/`w` move, Enter confirms, so `s⏎`, `f⏎` and a bare `⏎` behave as today; the current result is the default.
- [x] Failure opens an optional one-line reason with Unicode-aware editing (unicode-width, unicode-segmentation); a paste with newlines does not submit.
- [x] Esc at the result and Ctrl-C leave the note as it is; the exit code is always the agent's. (Amended on 2026-11-29: a panic after the agent and a SIGTERM or SIGHUP keep it too since v0.2.1.)
- [ ] Colours come from the site tokens in truecolor, 256 and 16 tiers; text uses the terminal's own foreground and accents set both colours, so a light theme reads without detection; `NO_COLOR` keeps the selector without colours.
- [x] `TERM=dumb`, a width under 40 columns or a height too small, a non-TTY, or any card error before the verdict is saved fall back to today's line prompt with the same choice.
- [x] One terminal guard restores raw mode, cursor and paste mode on every path, panic included; the launcher also saves the termios it saw before starting the agent and restores it at the end. (Amended on 2026-11-29: since v0.2.1 a SIGTERM or SIGHUP after the agent asks the card, the prompt and the watch to end as if left, so their guards run; a watchdog ends harness after 3 s, 12 s during a save, restoring that termios, when a terminal that hung up keeps a read from returning.)
- [x] The receipt says "saved" only after the note is written; executable commands are never shortened.
- [x] The stripped binary grows by a measured amount, written in [the v0.2.0 report](../reports/20261129T103625Z.md): +201 616 bytes for the card. (Amended on 2026-11-29: there was no PR.)
- [ ] Checked by hand in Terminal.app, iTerm2 and tmux, with Cyrillic and emoji in the title and the reason.

## Out of scope

Waiting for the summary in the card ([[HRNS-9]]); editing the title in the card (after [[HRNS-13]]); mouse input; a full-screen interface; remote and headless sessions ([[HRNS-17]]).
