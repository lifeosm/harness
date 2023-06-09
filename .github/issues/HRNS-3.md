---
code: HRNS-3
id: I_kwDOV_KtYs8AAAABjX9Q2Q
databaseId: 6668898521
number: 3
url: https://github.com/lifeosm/harness/issues/3
title: "release: publish the CLI with GoReleaser to the Homebrew tap"
issueType: Task
labels: []
assignees:
  - kamilsk
milestone: null
parent: null
issueFields: {}
state: OPEN
stateReason: null
duplicateOf: null
createdAt: 2026-11-28T17:22:57Z
updatedAt: 2026-11-28T17:22:57Z
lastEditedAt: null
closedAt: null
---

# release: publish the CLI with GoReleaser to the Homebrew tap

## Motivation

Today harness is built from source into `~/.local/bin`. A release should install with one command and upgrade with Homebrew, the same way as maintainer and indexit: a signed tag publishes the archives, the checksums and the formula.

## PoC

```bash
$ brew install octolab/tap/harness
$ harness --version
harness 0.1.0
```

## Acceptance criteria

- [ ] `.goreleaser.yml` builds the binary for darwin arm64 and amd64 with the Rust builder, packs `harness_X.Y.Z_darwin-<arch>.tar.gz` with `LICENSE` and writes `checksums.txt`.
- [ ] `cd.yml` runs on a tag, refuses a tag whose version differs from `Cargo.toml` or which has no release note, and publishes the GitHub release with the note's title and body.
- [ ] The formula `Formula/harness.rb` goes to `octolab/homebrew-tap` with a token of the OctoLab Releaser App; its test runs `harness --version`.
- [ ] `doctor.yml` mints the tap token from the App, so a broken App or secret shows up before a tag.
- [ ] `x-release` in `.github/settings.json` describes the tag pattern and the place of the notes.

## Out of scope

Linux builds, signing and notarization of the binary, a prerelease channel.
