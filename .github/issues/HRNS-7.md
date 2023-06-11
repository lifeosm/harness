---
code: HRNS-7
id: I_kwDOV_KtYs8AAAABje7nRQ
databaseId: 6676211525
number: 7
url: https://github.com/lifeosm/harness/issues/7
title: "archive: copy every transcript out of the agents' reach on a schedule"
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
createdAt: 2026-11-29T07:37:03Z
updatedAt: 2026-11-29T08:59:39Z
lastEditedAt: 2026-11-29T08:59:39Z
closedAt: null
---

# archive: copy every transcript out of the agents' reach on a schedule

## Motivation

Claude Code deletes a session at startup once it is older than `cleanupPeriodDays` (30 by default): the transcript, its folder with the subagents and tool results, and its `file-history`. The age is the file's mtime, and nothing goes to the trash. With the default, about 600 real sessions were lost on one Mac between May and September 2026; Time Machine can bring back only those a backup happened to catch. harness reads transcripts to learn from them, so a transcript the agent has already deleted is a lesson lost for good. A longer period only postpones the loss: the archive has to live where the agents do not clean up.

## PoC

```bash
$ harness archive install            # a launchd agent, once a day
$ harness archive
claude  1 204 sessions  +3 new  +12 grown  2.1 GB  ~/.local/share/harness/archive/claude
codex     389 sessions  +1 new   +4 grown  0.6 GB  ~/.local/share/harness/archive/codex
$ harness archive restore 3f2c9a1e   # back into ~/.claude/projects/<slug of today's path>
```

## Acceptance criteria

- [ ] `harness archive` copies every Claude Code transcript with its session folder and `file-history`, and every Codex rollout, into the archive; the original files are only read.
- [ ] Codex keeps the names of its sessions apart from the rollouts, in the append-only `$CODEX_HOME/session_index.jsonl` (checked in openai/codex `rust-v0.172.0`); the archive copies it by the same rule as a rollout, so a restored session keeps its name.
- [ ] A copy is made when a session is new or has grown; a grown file replaces its copy only if the copy is its exact prefix, otherwise both versions are kept and named in the report.
- [ ] The archive keeps the mtime and the permissions of the originals and is never pruned by harness.
- [ ] A run with nothing new writes nothing; a run that fails halfway leaves no partial file in the archive and the next run finishes the job.
- [ ] `harness archive install|uninstall` adds or removes a launchd agent that runs it daily; the run logs to `harness.log` and exits 0 when an agent's folder is missing.
- [ ] Sessions of chosen paths are skipped (`[archive] skip = [...]` in the config), e.g. the usage probes of a menu-bar app that start `claude` many times a day.
- [ ] `harness archive restore <session>` puts a session back without overwriting an existing file; a session of a moved project goes to the folder of its current path.
- [ ] README says where the archive lives, how it is scheduled, and that Codex retention was checked in its documentation.

## Out of scope

Compressing or deduplicating the archive; syncing it to another machine; reading the archive for lessons (the Trace step).
