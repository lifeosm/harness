---
code: HRNS-4
id: I_kwDOV_KtYs8AAAABjX9URw
databaseId: 6668899399
number: 4
url: https://github.com/lifeosm/harness/issues/4
title: "release: v0.1.0"
issueType: Task
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: CLOSED
stateReason: COMPLETED
duplicateOf: null
createdAt: 2026-11-28T17:23:01Z
updatedAt: 2027-01-02T13:32:14Z
lastEditedAt: 2027-01-02T13:32:14Z
closedAt: 2026-12-03T11:16:54Z
---

# release: v0.1.0

## Motivation

The first release turns iteration 1 into something to install and upgrade, and the site stops saying "in design" for the part that ships. A release is a curated note plus a signed tag; what can be checked by a machine is checked before the tag, what needs a real terminal is checked by hand.

## PoC

```bash
$ git tag -s v0.1.0 -F .agents/release/v0.1.0/annotation.txt && git tag -v v0.1.0 && git push --atomic origin main v0.1.0
$ gh release view v0.1.0 --json name,assets -q '.name, .assets[].name'
```

## Acceptance criteria

- [x] The release commit `chore(release): prepare v0.1.0` adds the note and updates the site, README and AGENTS.md with the Releasing section.
- [x] After the push: `cd` is green, the release has both archives and `checksums.txt`, the tap commit is signed by the App, `brew install octolab/tap/harness` works on this Mac and the hooks point to it.

## Out of scope

Iteration 2: causes, the review of rules, the success rate.

<!-- 2026-11-29T13:00Z https://github.com/lifeosm/harness/issues/4#issuecomment-7256177105
Shipped in v0.1.0: https://github.com/lifeosm/harness/releases/tag/v0.1.0
-->

<!-- 2027-01-02T13:32Z https://github.com/lifeosm/harness/issues/4#issuecomment-8307984891
The feature commit already set the version to 0.1.0. The release commit added the release note and updated the documentation. The v0.1.0 hooks pointed to a versioned Cellar path. v0.1.1 switched to `/opt/homebrew/bin/harness`, and the v0.2.0 installation check confirmed that path.
-->
