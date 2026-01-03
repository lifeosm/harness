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
updatedAt: 2027-01-02T13:33:05Z
lastEditedAt: 2027-01-02T13:33:05Z
closedAt: null
---

# archive: copy every transcript out of the agents' reach on a schedule

## Motivation

Claude Code deletes a session at startup once it is older than `cleanupPeriodDays` (30 by default): the transcript, its folder with the subagents and tool results, and its `file-history`. The age is the file's mtime, and nothing goes to the trash. With the default, about 600 real sessions were lost on one Mac between May and September 2026; Time Machine can bring back only those a backup happened to catch. harness reads transcripts to learn from them, so a transcript the agent has already deleted is a lesson lost for good. A longer period only postpones the loss: the archive has to live where the agents do not clean up.

Archiving in `harness resume` hides a session in the browser. This task makes an independent copy of the data and leaves browser preferences unchanged.

## PoC

```bash
$ harness archive install            # a launchd agent, once a day
$ harness archive
claude  1 204 sessions  +3 new  +12 grown  2.1 GB  ~/.local/share/harness/archive/claude
codex     389 sessions  +1 new   +4 grown  0.6 GB  ~/.local/share/harness/archive/codex
$ harness archive restore 3f2c9a1e   # extract to a separate recovery directory
```

## Acceptance criteria

- [ ] `harness archive` copies every Claude Code transcript with its session folder and `file-history`, and every Codex rollout, into the archive; the original files are only read.
- [ ] Include Antigravity CLI logs only after validating the conversation ID and CLI provenance. Exclude App and IDE activity. Test mismatched IDs and shared directories.
- [ ] Codex keeps the names of its sessions apart from the rollouts, in the append-only `$CODEX_HOME/session_index.jsonl` (checked in openai/codex `rust-v0.172.0`); the archive copies it by the same rule as a rollout, so a restored session keeps its name.
- [ ] A copy is made when a session is new or has grown; a grown file replaces its copy only if the copy is its exact prefix, otherwise both versions are kept and named in the report.
- [ ] The archive keeps the mtime and the permissions of the originals and is never pruned by harness.
- [ ] A run with nothing new writes nothing; a run that fails halfway leaves no partial file in the archive and the next run finishes the job.
- [ ] `harness archive install|uninstall` adds or removes a launchd agent that runs it daily; the run logs to `harness.log` and exits 0 when an agent's folder is missing.
- [ ] Sessions of chosen paths are skipped (`[archive] skip = [...]` in the config), e.g. the usage probes of a menu-bar app that start `claude` many times a day.
- [ ] `harness archive restore <session>` extracts the archived files into a separate recovery directory without overwriting existing files. Show the original paths and calculate the recovery destination from the current project path, including when the project has moved. Report any conflicts before manual recovery. Never write into an agent’s transcript store.
- [ ] README says where the archive lives, how it is scheduled, and that Codex retention was checked in its documentation.

## Out of scope

Compressing or deduplicating the archive; syncing it to another machine; reading the archive for lessons (the Trace step).

<!-- 2027-01-02T13:33Z https://github.com/lifeosm/harness/issues/7#issuecomment-8308000336
The original restore example placed files directly in the agent’s project directory. The read-only transcript rule means harness can stage a recovery copy and calculate the destination for the current project path. The user completes the final import. The moved-project case still needs coverage.
-->
