//! Antigravity CLI 1.6.5. App and IDE read the same hook file. Only the
//! CLI stores conversations below antigravity-cli/brain.

use crate::paths;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn home() -> PathBuf {
    paths::home().join(".gemini/antigravity-cli")
}

fn valid(id: &str) -> bool {
    uuid::Uuid::try_parse(id).is_ok_and(|u| u.to_string() == id)
}

// Check the binding again before sending a summary: both the note and
// the files on disk may have changed since the hook ran.
pub fn is_transcript(path: &Path, id: &str) -> bool {
    if !valid(id) {
        return false;
    }
    let brain = home().join("brain");
    let logs = Path::new(id).join(".system_generated/logs");
    let Some(file) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if !matches!(file, "transcript_full.jsonl" | "transcript.jsonl") || path != brain.join(&logs).join(file) {
        return false;
    }
    // A log need not exist yet at SessionStart. Reject links to another
    // session at every level below brain, including a replaced file.
    let mut p = brain;
    for part in logs.join(file).components() {
        p.push(part);
        match p.symlink_metadata() {
            Ok(m) if m.is_symlink() || (p == path && !m.is_file()) => return false,
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return false,
            _ => {}
        }
    }
    true
}

pub struct Event<'a> {
    pub id: &'a str,
    pub root: &'a str,
    pub path: PathBuf,
    pub complete: bool,
}

impl Event<'_> {
    pub fn parse(v: &Value) -> Option<Event<'_>> {
        let id = v["conversationId"].as_str()?;
        let root = v["rootConversationId"].as_str()?;
        let event = v["hookEventName"].as_str()?;
        let path = paths::expand(v["transcriptPath"].as_str()?);
        if !matches!(event, "SessionStart" | "PreInvocation" | "Stop")
            || !valid(root)
            || !is_transcript(&path, id)
            || !Path::new(v["cwd"].as_str()?).is_absolute()
        {
            return None;
        }
        let complete = event == "Stop"
            && v["terminationReason"] == "NO_TOOL_CALL"
            && v["fullyIdle"] == true
            && (v["error"].is_null() || v["error"] == "");
        Some(Event {
            id,
            root,
            path,
            complete,
        })
    }
}

// Preserve argument boundaries. In particular, "explain acp and -p" may
// be a single interactive prompt. Neither prompts nor arguments are logged.
#[cfg(target_os = "macos")]
fn argv(pid: u32) -> Option<Vec<String>> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid as i32];
    // SAFETY: sysconf reads the system limit and takes no pointers.
    let max = usize::try_from(unsafe { libc::sysconf(libc::_SC_ARG_MAX) }).ok()?;
    let mut buf = vec![0u8; max];
    let mut size = buf.len();
    // SAFETY: sysctl writes at most size bytes to buf. This is a read-only
    // query, with a three-element MIB and no new value.
    let rc = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            buf.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return None;
    }
    let bytes = buf.get(..size)?;
    // argc, executable path, zero padding, then argc nul-terminated args.
    let count = u32::from_ne_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let rest = bytes.get(4..)?;
    let padding = &rest[rest.iter().position(|&b| b == 0)?..];
    let args = &padding[padding.iter().position(|&b| b != 0)?..];
    Some(
        args.split(|&b| b == 0)
            .take(count)
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect(),
    )
}

#[cfg(not(target_os = "macos"))]
fn argv(pid: u32) -> Option<Vec<String>> {
    let bytes = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    Some(
        bytes
            .split(|&b| b == 0)
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect(),
    )
}

// ACP editor workers share the CLI directory. The process check also
// keeps bare print and remote runs out of track_all.
pub fn interactive(pid: u32) -> bool {
    argv(pid).is_some_and(|args| local_cli(&args))
}

fn local_cli(args: &[String]) -> bool {
    let Some((bin, opts)) = args.split_first() else {
        return false;
    };
    if !matches!(bin.rsplit('/').next(), Some("agy" | "antigravity")) {
        return false;
    }
    let mut args = opts.iter();
    while let Some(arg) = args.next() {
        let (name, inline) = arg.split_once('=').map_or((arg.as_str(), false), |(k, _)| (k, true));
        match name {
            "--" => break,
            "acp" | "-p" | "--print" | "--prompt" | "--hub" | "--remote-agent" | "--remote-control" => return false,
            _ if !inline && crate::invocation::agy_operand(name) => {
                args.next();
            }
            _ => {}
        }
    }
    true
}

pub fn title(id: &str) -> Option<String> {
    let cache: Value = crate::state::load(&home().join("cache/conversation_metadata.json"))?;
    let summary = &cache["conversations"][id]["summary"];
    (summary["ID"] == id).then(|| summary["Title"].as_str().map(String::from))?
}

// The user record also includes settings, timestamps and workspace metadata.
// Accept only the explicit request envelope and public model text. Do not
// fall back to dumping malformed records or to tool, checkpoint or thought fields.
pub fn message(v: &Value) -> Option<(&'static str, &str)> {
    if v["status"] != "DONE" {
        return None;
    }
    let content = v["content"].as_str()?;
    match (v["type"].as_str()?, v["source"].as_str()?) {
        ("USER_INPUT", "USER_EXPLICIT") => {
            let request = content.strip_prefix("<USER_REQUEST>")?.split_once("</USER_REQUEST>")?.0;
            Some(("user", request))
        }
        ("PLANNER_RESPONSE", "MODEL") => Some(("assistant", content)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcript;
    use serde_json::json;

    #[test]
    fn track_all_distinguishes_arguments_from_prompts() {
        assert!(local_cli(&[
            "/path with spaces/agy".into(),
            "-i".into(),
            "fix acp and -p".into()
        ]));
        for arg in [
            "-p",
            "--print=x",
            "--prompt",
            "acp",
            "--hub",
            "--remote-agent",
            "--remote-control",
        ] {
            assert!(!local_cli(&["antigravity".into(), arg.into()]));
        }
    }

    #[test]
    fn dialogue_keeps_only_the_request_and_the_public_answer() {
        let path = Path::new("tests/fixtures/agy-transcript.jsonl");
        assert_eq!(
            transcript::facts("agy", path).model.as_deref(),
            Some("gemini-4-neon-high")
        );
        assert_eq!(
            transcript::dialogue("agy", path),
            [
                ("user".to_string(), "Fix the tests.".to_string()),
                ("assistant".to_string(), "Tests pass.".to_string()),
            ]
        );
    }

    #[test]
    fn only_a_finished_cli_root_can_make_a_note() {
        let _env = crate::testkit::env();
        let sample: Value = serde_json::from_str(include_str!("../tests/fixtures/agy-stop.json")).unwrap();
        assert!(Event::parse(&sample).unwrap().complete);
        for (field, value) in [
            ("fullyIdle", json!(false)),
            ("terminationReason", json!("USER_CANCELED")),
            ("terminationReason", json!("ERROR")),
            ("error", json!("failed")),
            ("error", json!({"code":1})),
            ("hookEventName", json!("PreInvocation")),
        ] {
            let mut v = sample.clone();
            v[field] = value;
            assert!(!Event::parse(&v).unwrap().complete);
        }
        for surface in [
            "antigravity",
            "antigravity-ide",
            "other",
            "antigravity-cli/../antigravity",
        ] {
            let mut v = sample.clone();
            v["transcriptPath"] = json!(
                sample["transcriptPath"]
                    .as_str()
                    .unwrap()
                    .replace("antigravity-cli", surface)
            );
            assert!(Event::parse(&v).is_none());
        }
        for (field, value) in [
            ("rootConversationId", Value::Null),
            ("conversationId", json!("../../bad")),
            ("transcriptPath", Value::Null),
            ("conversationId", json!(uuid::Uuid::new_v4().to_string())),
        ] {
            let mut v = sample.clone();
            v[field] = value;
            assert!(Event::parse(&v).is_none());
        }
    }
}
