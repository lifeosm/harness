//! Replay sanitized CLI events in an isolated home. No agent sign-in required.
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_harness");
const ID: &str = "11111111-2222-4333-8444-555555555555";
const CHILD: &str = "22222222-2222-4333-8444-555555555555";
const NEXT: &str = "33333333-2222-4333-8444-555555555555";

fn harness(home: &Path) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.env_clear()
        .current_dir(home)
        .env("HOME", home)
        .env("PATH", format!("{}:/usr/bin:/bin", home.display()))
        .env("HARNESS_STATE", home.join("state"))
        .env("HARNESS_CONFIG", home.join("config.toml"))
        .env("BIN", BIN);
    cmd
}

fn agent(home: &Path, name: &str, script: &str) {
    let path = home.join(name);
    fs::write(&path, format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn warning_is_once_on_stderr_and_does_not_change_the_child_status() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    agent(home, "claude", r#"echo output; echo child >&2; exit 19"#);
    for arg in ["--help", "-h", "--version", "-v", "help", "-p", "--resume", ""] {
        let mut cmd = harness(home);
        cmd.args(["with", "claude"]);
        if !arg.is_empty() {
            cmd.arg(arg);
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(19));
        assert_eq!(out.stdout, b"output\n");
        let err = String::from_utf8(out.stderr).unwrap();
        if matches!(arg, "--help" | "-h" | "--version" | "-v" | "help") {
            assert_eq!(err, "child\n");
        } else {
            assert!(err.starts_with("Time to declaude."));
            assert_eq!(err.matches("Time to declaude.").count(), 1);
            assert!(err.contains("https://harness.octolab.org/declaude/\nchild\n"));
        }
    }
}

#[test]
fn missing_agy_returns_127_even_for_help() {
    let tmp = tempfile::tempdir().unwrap();
    for arg in ["--help", "models"] {
        let out = harness(tmp.path()).args(["with", "agy", arg]).output().unwrap();
        assert_eq!(out.status.code(), Some(127));
        assert!(out.stdout.is_empty());
    }
}

fn event(id: &str, root: &str, name: &str) -> Value {
    let mut v: Value = serde_json::from_str(include_str!("fixtures/agy-stop.json")).unwrap();
    v["conversationId"] = json!(id);
    v["rootConversationId"] = json!(root);
    v["transcriptPath"] = json!(v["transcriptPath"].as_str().unwrap().replace(ID, id));
    v["hookEventName"] = json!(name);
    v
}

#[test]
fn local_sessions_keep_their_identity_across_cancel_threads_new_and_resume() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    fs::write(h.join("config.toml"), "memory = \"~/Logbook\"\n").unwrap();
    fs::write(h.join("help"), include_str!("fixtures/agy-1.6.5-help.txt")).unwrap();
    agent(
        h,
        "agy",
        r#"
if [ "$1" = --help ]; then cat help >&2; exit; fi
if [ "$1" != --no-server ]; then
  test -z "${ANTIGRAVITY_ROOT_CONVERSATION_ID:-}"
  test -z "${HARNESS_TOKEN:-}" && echo "unlinked $*"
  exit 12
fi
test -n "$HARNESS_TOKEN"
echo "$HARNESS_TOKEN" >token
while IFS= read -r event; do
  printf '%s\n' "$event" | "$BIN" hook agy
done <events
exit 17"#,
    );
    let launch = |events: &[Value], disabled: bool| {
        let input: String = events.iter().map(|e| format!("{e}\n")).collect();
        fs::write(h.join("events"), input).unwrap();
        let mut cmd = harness(h);
        if disabled {
            cmd.env("HARNESS", "off");
        }
        let out = cmd.args(["with", "agy"]).output().unwrap();
        assert_eq!(out.status.code(), Some(17), "{out:?}");
        assert!(out.stdout.is_empty() && !String::from_utf8_lossy(&out.stderr).contains("declaude"));
        let token = fs::read_to_string(h.join("token")).unwrap();
        let path = h.join(format!("state/launches/{}.json", token.trim()));
        let v: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(v["ended_at"].is_string());
        v["roots"].clone()
    };
    let stop = event(ID, ID, "Stop");
    let mut canceled = stop.clone();
    canceled["terminationReason"] = json!("USER_CANCELED");
    let note = |id: &str| h.join(format!("Logbook/1. Stream/agy-{id}.md"));
    assert_eq!(launch(std::slice::from_ref(&stop), true), json!([]));
    assert!(!note(ID).exists());
    launch(&[event(ID, ID, "SessionStart"), canceled], false);
    assert!(!note(ID).exists());

    // A later Stop from a process with a stale environment cannot claim
    // the canceled launch, even if the conversation ID still matches.
    let token = fs::read_to_string(h.join("token")).unwrap();
    fs::write(h.join("late"), stop.to_string()).unwrap();
    let late = harness(h)
        .env("HARNESS_TOKEN", token.trim())
        .args(["hook", "agy"])
        .stdin(fs::File::open(h.join("late")).unwrap())
        .output()
        .unwrap();
    assert!(late.status.success() && late.stdout.is_empty() && late.stderr.is_empty());
    assert!(!note(ID).exists());

    let transcript = h.join(stop["transcriptPath"].as_str().unwrap().strip_prefix("~/").unwrap());
    fs::create_dir_all(transcript.parent().unwrap()).unwrap();
    let log = include_str!("fixtures/agy-transcript.jsonl");
    fs::write(&transcript, log).unwrap();
    let roots = launch(
        &[
            event(ID, ID, "PreInvocation"),
            event(CHILD, ID, "SessionStart"),
            event(CHILD, ID, "Stop"),
            stop.clone(),
            event(NEXT, NEXT, "Stop"),
        ],
        false,
    );
    assert_eq!(roots, json!([format!("agy-{ID}"), format!("agy-{NEXT}")]));
    let first = fs::read_to_string(note(ID)).unwrap();
    assert!(first.contains(&format!("session: harness with agy --conversation {ID}")));
    assert_eq!(first.matches(CHILD).count(), 1);
    assert!(note(NEXT).exists() && !note(CHILD).exists());
    assert_eq!(launch(&[stop], false), json!([format!("agy-{ID}")]));
    assert_eq!(fs::read_to_string(note(ID)).unwrap(), first);
    let cache = h.join(".gemini/antigravity-cli/cache");
    fs::create_dir_all(&cache).unwrap();
    let titles = json!({"conversations":{(ID):{"summary":{"ID":ID,"Title":"Fix tests"}}}});
    fs::write(cache.join("conversation_metadata.json"), titles.to_string()).unwrap();
    for flag in ["--conversation", "--resume", "-r"] {
        let out = harness(h)
            .args(["mark", "wip", &format!("agy {flag} {ID}")])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    }
    assert!(fs::read_to_string(note(ID)).unwrap().contains("title: Fix tests"));
    assert_eq!(fs::read_to_string(&transcript).unwrap(), log);
    // Replacing the log after a valid hook must not send the next mark
    // to another conversation or pull its model into this note.
    fs::rename(&transcript, h.join("original")).unwrap();
    fs::write(h.join("foreign"), log.replace("gemini-4-neon-high", "foreign-model")).unwrap();
    std::os::unix::fs::symlink(h.join("foreign"), &transcript).unwrap();
    let mark = harness(h)
        .env("ANTIGRAVITY_CONVERSATION_ID", CHILD)
        .env("ANTIGRAVITY_ROOT_CONVERSATION_ID", ID)
        .args(["mark", "wip"])
        .output()
        .unwrap();
    assert!(mark.status.success(), "{mark:?}");
    assert!(!fs::read_to_string(note(ID)).unwrap().contains("foreign-model"));

    for arg in [
        "--server",
        "--no-server=0",
        "--no-server=FALSE",
        "models",
        "server",
        "acp",
        "agentview",
    ] {
        let out = harness(h)
            .env("HARNESS_TOKEN", "unrelated")
            .env("ANTIGRAVITY_ROOT_CONVERSATION_ID", ID)
            .args(["with", "--yolo", "agy", arg])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(12));
        assert_eq!(out.stdout, format!("unlinked {arg}\n").as_bytes());
        if arg == "--server" {
            assert!(String::from_utf8_lossy(&out.stderr).contains("shared server"));
        } else {
            assert!(String::from_utf8_lossy(&out.stderr).contains("--yolo left out"));
        }
    }
}

#[test]
fn agy_yolo_explains_failed_checks_and_accepts_slow_help() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    fs::write(home.join("help"), include_str!("fixtures/agy-1.6.5-help.txt")).unwrap();
    agent(
        home,
        "agy",
        r#"
if [ "${1-}" = --help ]; then
  case "$MODE" in
    timeout) exec sleep 30 ;;
    failed) exit 42 ;;
    malformed) echo secret >&2; exit 0 ;;
    missing) grep -v -- '--no-server' help >&2; exit 0 ;;
    slow) sleep 1.2 ;;
  esac
  cat help >&2
  exit 0
fi
echo "${HARNESS_TOKEN:+linked}|$*"
exit 17
"#,
    );
    for (mode, reason) in [
        ("fast", ""),
        ("slow", ""),
        ("failed", "exited unsuccessfully"),
        ("malformed", "unrecognized `agy --help`"),
        ("missing", "does not list --no-server"),
        ("argument", "unrecognized or incomplete agy arguments"),
        ("timeout", "timed out after 3s"),
    ] {
        let mut cmd = harness(home);
        cmd.env("MODE", mode)
            .env("HARNESS_TOKEN", "outer")
            .args(["with", "--yolo", "agy"]);
        if mode == "argument" {
            cmd.arg("secret");
        }
        let start = std::time::Instant::now();
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(17), "{mode}");
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(!err.contains("secret"));
        if reason.is_empty() {
            assert!(!err.contains("--yolo left out"), "{err}");
            assert_eq!(out.stdout, b"linked|--dangerously-skip-permissions --no-server\n");
        } else {
            let mut lines = err.lines();
            let warning = lines.next().unwrap();
            assert!(
                warning.starts_with("harness: --yolo left out: ") && warning.contains(reason),
                "{mode}: {err}"
            );
            let receipt = lines.next().unwrap();
            assert!(
                receipt.contains("no launch token forwarded") && receipt.contains(reason),
                "{mode}: {err}"
            );
            assert_eq!(
                out.stdout,
                if mode == "argument" { "|secret\n" } else { "|\n" }.as_bytes()
            );
        }
        if mode == "timeout" {
            assert!(start.elapsed().as_secs() < 8);
        }
    }

    let out = harness(home)
        .env("MODE", "failed")
        .args(["with", "agy"])
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        !err.contains("--yolo") && err.contains("exited unsuccessfully") && err.contains("no launch token forwarded"),
        "{err}"
    );
}
