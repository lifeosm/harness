---
code: HRNS-30
id: I_kwDOV_KtYs8AAAABk-6HUQ
databaseId: 6776850257
number: 30
url: https://github.com/lifeosm/harness/issues/30
title: "ci: build and check on Linux runners instead of macOS"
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
createdAt: 2026-12-03T19:37:36Z
updatedAt: 2027-01-02T12:28:05Z
lastEditedAt: 2027-01-02T12:28:05Z
closedAt: null
---

# ci: build and check on Linux runners instead of macOS

## Motivation

Two jobs wait for a macOS runner: `Checking` in `ci.yml` and `Releasing` in `cd.yml`, both on `macos-26`. GitHub warns that macOS arm64 runners may queue longer for lack of capacity, and they do. The `Releasing` job of v0.2.3 was still queued more than 9 minutes after it was created (2026-12-03, run 47185243839), with `brew`, `changelog` and `notify` waiting behind it, while every `ubuntu-24.04` job of the repository starts within seconds. A release, and every push that touches `src/`, waits on the slowest queue for work that does not need a Mac to compile.

## Scope

- `cd.yml`: GoReleaser builds `aarch64-apple-darwin` and `x86_64-apple-darwin` on Linux by cross-compiling (for example its `zig` builder via cargo-zigbuild, or osxcross), with the same archive names, checksums and Formula as today.
- `ci.yml`: fmt, clippy and the unit tests run on Linux. Code behind `cfg(target_os = "macos")` (`proc_info` in `src/hook.rs` and `argv` in `src/agy.rs`) and macOS-only commands (`security` in `src/keys.rs`, `open` in `src/launcher.rs`) is still type-checked for macOS, for example `cargo clippy --target aarch64-apple-darwin`, so a Linux run does not hide a break on the only platform harness ships for.
- What only a Mac can prove is named: the release no longer runs the built binary (`Check the built binary`, `harness --version`), and the macOS-only paths are no longer executed by tests in CI. Either a small macOS job stays for them, off the critical path of the release, or the check moves to the release steps (`brew upgrade` and `harness --version` after the push, as the release plan already does).

## Acceptance criteria

- [ ] `cd.yml` builds and publishes both macOS archives from an `ubuntu-24.04` job; a dispatch snapshot and a real tag produce the same file names and a Formula that `brew install` takes on an Apple Silicon and an Intel Mac (the Intel one at least by `file` on the binary).
- [ ] The binaries are signed or not exactly as today: nothing changes for Gatekeeper on a brew install.
- [ ] `ci.yml` runs on Linux and still fails on a macOS-only compile error (check `proc_info` and Antigravity argument detection in `argv` with deliberate compile errors on a test branch).
- [ ] AGENTS.md and the comments in `ci.yml`, `cd.yml` and `.goreleaser.yml` that say the build runs on a Mac are updated; the release steps say where the binary is first run.
- [ ] The time from tag to the `brew` job and from push to a green `ci` is measured before and after and written in the pull request.

## Out of scope

- Linux or Windows builds of harness: it still ships for macOS only.
- Code signing and notarization, if they are not done today.
- Moving `doctor.yml` or `cd.docs.yml`: they already run on Linux.
