//! `harness hook agy|codex|claude`: CLI lifecycle events.
//!
//! A hook never prints, never fails the agent and returns at once. Without a
//! launcher token, and with `track_all = false`, it does nothing at all.

use std::io::{Read, Write};
use std::path::Path;

use anyhow::Result;
use serde_json::{Value, json};

use crate::config::Config;
use crate::context;
use crate::paths;
use crate::state::{self, Role, Session};
use crate::store;

/// Environment variables that point to the session a process was started from.
pub const MARKERS: [&str; 6] = [
    "HARNESS_PARENT",
    "ANTIGRAVITY_CONVERSATION_ID",
    "ANTIGRAVITY_ROOT_CONVERSATION_ID",
    "CODEX_THREAD_ID",
    "CODEX_SESSION_ID",
    "CLAUDE_CODE_SESSION_ID",
];

pub fn run(agent: &str) -> i32 {
    let mut input = String::new();
    let _ = std::io::stdin().take(8 << 20).read_to_string(&mut input);
    if let Err(e) = handle(agent, &input) {
        state::log(&format!("hook {agent}: {e:#}"));
    }
    0
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

pub fn disabled() -> bool {
    matches!(env("HARNESS").as_deref(), Some("off" | "0" | "false"))
}

fn handle(agent: &str, input: &str) -> Result<()> {
    if disabled() || !matches!(agent, "agy" | "claude" | "codex") {
        return Ok(());
    }
    let token = env("HARNESS_TOKEN");
    let cfg = match Config::load() {
        Ok(c) => c,
        // Not started by harness: a config that does not read is
        // `track_all = false`, and a hook of a session harness does not
        // track has nothing to say about it.
        Err(_) if token.is_none() => return Ok(()),
        // Started by harness: said once for the launch, not on every hook.
        Err(e) => {
            if let Some(tok) = &token
                && first_word(tok)
            {
                state::log(&format!("hook {agent}: {e:#}"));
            }
            return Ok(());
        }
    };
    if token.is_none() && !cfg.track_all {
        return Ok(());
    }
    let v: Value = serde_json::from_str(input)?;
    if agent == "agy" {
        return antigravity(&cfg, &v, token.as_deref());
    }
    let Some(sid) = v["session_id"].as_str().filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let key = store::key(agent, sid);
    let event = v["hook_event_name"].as_str().unwrap_or("");
    let _g = state::global_lock()?;
    match event {
        "SessionStart" => {
            ensure(&cfg, agent, &key, &v, token.as_deref())?;
        }
        "Stop" => {
            let Some(s) = ensure(&cfg, agent, &key, &v, token.as_deref())? else {
                return Ok(());
            };
            if s.role != Role::Root || store::note_path(&cfg, &key).exists() || nested_in(agent, &key).is_some() {
                return Ok(());
            }
            if s.token.is_none() && !interactive(agent, s.transcript.as_deref()) {
                return Ok(());
            }
            if store::create(&cfg, &s)? {
                state::log(&format!("note {key}"));
            }
        }
        "SubagentStart" => {
            let Some(s) = ensure(&cfg, agent, &key, &v, token.as_deref())? else {
                return Ok(());
            };
            let root = match s.role {
                Role::Root => s.key.clone(),
                Role::Thread => match s.root {
                    Some(r) => r,
                    None => return Ok(()),
                },
            };
            let id = v["agent_id"].as_str().unwrap_or("");
            if id.is_empty() {
                return Ok(());
            }
            let mut thread = json!({
                "ref": format!("{key}/{id}"),
                "kind": "subagent",
                "type": v["agent_type"].as_str(),
            });
            if key != root {
                thread["parent"] = json!(key);
            }
            store::add_thread(&cfg, &root, thread)?;
        }
        _ => {}
    }
    Ok(())
}

// A server with a stale environment must not claim another launch, even
// while that launch is still open. Embedded hooks descend from our launcher.
fn descended_from(mut pid: u32, launcher: u32) -> bool {
    for _ in 0..32 {
        if pid <= 1 {
            break;
        }
        if pid == launcher {
            return true;
        }
        let Some((parent, _)) = proc_info(pid) else { break };
        pid = parent;
    }
    false
}

fn antigravity(cfg: &Config, v: &Value, token: Option<&str>) -> Result<()> {
    let Some(event) = crate::agy::Event::parse(v) else {
        return Ok(());
    };
    let Some(pid) = reporter() else { return Ok(()) };
    if token.is_none() && !crate::agy::interactive(pid) {
        return Ok(());
    }
    let _g = state::global_lock()?;
    if let Some(tok) = token
        && !state::load_launch(tok)
            .is_some_and(|l| l.ended_at.is_none() && l.token == tok && descended_from(pid, l.pid))
    {
        return Ok(());
    }
    let key = store::key("agy", event.id);
    if event.id != event.root {
        // The root is explicit, even for nested subagents. Never infer it
        // from the most recent conversation (there may be several).
        let root = store::key("agy", event.root);
        if let Some(owner) = state::load_session(&root)
            && owner.token.as_deref() == token
        {
            store::add_thread(
                cfg,
                owner.root.as_deref().unwrap_or(&root),
                json!({"ref":key,"kind":"subagent"}),
            )?;
        }
        return Ok(());
    }
    let model = v["modelName"].as_str().filter(|m| !m.trim().is_empty());
    let fields = json!({"transcript_path":event.path, "model":model, "cwd":v["cwd"]});
    let Some(s) = ensure(cfg, "agy", &key, &fields, token)? else {
        return Ok(());
    };
    if event.complete && s.role == Role::Root && nested_in("agy", &key).is_none() && store::create(cfg, &s)? {
        state::log(&format!("note {key}"));
    }
    Ok(())
}

/// Whether this is the first hook of the launch to report a broken config:
/// a mark next to the launch record, made once.
fn first_word(token: &str) -> bool {
    let mark = state::launch_path(token).with_extension("config-error");
    let _ = std::fs::create_dir_all(mark.parent().unwrap_or(Path::new(".")));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(mark)
        .is_ok()
}

/// The record of a session, created on its first event.
fn ensure(cfg: &Config, agent: &str, key: &str, v: &Value, token: Option<&str>) -> Result<Option<Session>> {
    let path = state::session_path(key);
    if let Some(mut s) = state::load::<Session>(&path) {
        let mut dirty = false;
        if agent == "agy" && s.model.as_deref() != v["model"].as_str() && v["model"].is_string() {
            s.model = v["model"].as_str().map(String::from);
            dirty = true;
        }
        if s.transcript.is_none()
            && let Some(t) = v["transcript_path"].as_str()
        {
            s.transcript = Some(paths::abbrev(Path::new(t)));
            dirty = true;
        }
        // Started from another tracked session (`claude --resume` from a shell
        // tool, say): link it there and never make it a root of this launch.
        if let Some(r) = nested_in(agent, key) {
            if dirty {
                state::save(&path, &s)?;
            }
            store::add_thread(cfg, &r, json!({"ref": key, "kind": "session"}))?;
            return Ok(Some(s));
        }
        if agent == "agy" && token.is_none() && s.token.take().is_some() {
            // A bare track_all resume also owns the new subagents.
            s.pid = reporter();
            dirty = true;
        }
        if s.role == Role::Root
            && let Some(tok) = token
            && s.token.as_deref() != Some(tok)
            && let Some(mut launch) = state::load_launch(tok)
        {
            if !launch.roots.iter().any(|r| r == key) {
                launch.roots.push(key.to_string());
                state::save(&state::launch_path(tok), &launch)?;
            }
            s.token = Some(tok.to_string());
            // Resumed in this launch: its process now, for a `/new` after it.
            s.pid = reporter();
            dirty = true;
        }
        if dirty {
            state::save(&path, &s)?;
        }
        return Ok(Some(s));
    }

    // /clear and /resume inside the agent start a new conversation in the
    // same process: a new root, and so does Codex's /new, which says
    // `startup` from the process of the last root. A new process under a
    // tracked root: a thread.
    let fresh = v["source"].as_str().unwrap_or("startup") == "startup";
    let me = reporter();
    let parent = parent_marker(agent, key);
    let parent_root = parent.as_deref().and_then(state::root_of).filter(|r| r != key);

    let (role, root) = if let Some(r) = parent_root {
        (Role::Thread, Some(r))
    } else if let Some(tok) = token {
        let Some(mut launch) = state::load_launch(tok) else {
            return Ok(None);
        };
        match launch.roots.last() {
            Some(last) if fresh && !same_process(last, me) => (Role::Thread, Some(last.clone())),
            _ => {
                launch.roots.push(key.to_string());
                state::save(&state::launch_path(tok), &launch)?;
                (Role::Root, None)
            }
        }
    } else if parent.is_some() {
        return Ok(None);
    } else {
        (Role::Root, None)
    };

    let id = store::split_key(key).1.to_string();
    let cwd = v["cwd"]
        .as_str()
        .map(Path::new)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| paths::home()));
    let s = if role == Role::Root {
        Session {
            key: key.to_string(),
            agent: agent.to_string(),
            id,
            role,
            root: None,
            token: token.map(String::from),
            started_at: state::now(),
            cwd: paths::abbrev(&cwd),
            project: cfg.project(&cwd),
            head: context::head(&cwd),
            model: v["model"].as_str().map(String::from),
            transcript: v["transcript_path"].as_str().map(|t| paths::abbrev(Path::new(t))),
            rules: context::rules(agent, &cwd),
            threads: vec![],
            pid: me,
        }
    } else {
        Session {
            key: key.to_string(),
            agent: agent.to_string(),
            id,
            role,
            root: root.clone(),
            token: token.map(String::from),
            started_at: state::now(),
            cwd: paths::abbrev(&cwd),
            project: String::new(),
            head: None,
            model: v["model"].as_str().map(String::from),
            transcript: v["transcript_path"].as_str().map(|t| paths::abbrev(Path::new(t))),
            rules: Value::Null,
            threads: vec![],
            pid: me,
        }
    };
    state::save(&path, &s)?;
    if let Some(r) = &root {
        let mut thread = json!({"ref": key, "kind": "session"});
        if let Some(p) = parent.as_deref().filter(|p| p != r) {
            thread["parent"] = json!(p);
        }
        store::add_thread(cfg, r, thread)?;
    }
    if agent == "claude"
        && let Some(file) = std::env::var_os("CLAUDE_ENV_FILE")
        && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file)
    {
        let _ = writeln!(f, "export HARNESS_PARENT={key}");
    }
    Ok(Some(s))
}

/// The root of the tracked session this process was started from, if any.
/// Antigravity can also export its own ID to hooks. Ignore a self-reference.
fn nested_in(agent: &str, key: &str) -> Option<String> {
    parent_marker(agent, key)
        .and_then(|p| state::root_of(&p))
        .filter(|r| r != key)
}

/// The session this process was started from, as its environment shows it.
fn parent_marker(agent: &str, key: &str) -> Option<String> {
    let candidates = [
        env("HARNESS_PARENT"),
        env("ANTIGRAVITY_ROOT_CONVERSATION_ID")
            .or_else(|| env("ANTIGRAVITY_CONVERSATION_ID"))
            .map(|t| store::key("agy", &t)),
        env("CODEX_THREAD_ID").map(|t| store::key("codex", &t)),
        env("CODEX_SESSION_ID").map(|t| store::key("codex", &t)),
        if agent == "codex" {
            env("CLAUDE_CODE_SESSION_ID").map(|t| store::key("claude", &t))
        } else {
            None
        },
    ];
    candidates.into_iter().flatten().find(|p| p != key)
}

/// Shells that run a hook command or a command of the agent's shell tool.
const SHELLS: [&str; 9] = ["sh", "bash", "zsh", "dash", "fish", "ksh", "mksh", "tcsh", "csh"];

/// The process this hook reports for: past the shells that run the hook
/// command, the first process up. An agent's own sessions share it; a
/// session started from its shell tool, even through a shell that execs it,
/// is a process of its own. `None` when the process table does not tell.
fn reporter() -> Option<u32> {
    // SAFETY: getppid has no preconditions.
    let parent = unsafe { libc::getppid() } as u32;
    first_not_shell(parent, proc_info)
}

fn first_not_shell(mut pid: u32, info: impl Fn(u32) -> Option<(u32, String)>) -> Option<u32> {
    for _ in 0..16 {
        if pid <= 1 {
            return None;
        }
        let (parent, name) = info(pid)?;
        if !SHELLS.contains(&name.trim_start_matches('-')) {
            return Some(pid);
        }
        pid = parent;
    }
    None
}

/// Whether the root `key` was reported from the process `me`.
fn same_process(key: &str, me: Option<u32>) -> bool {
    me.is_some() && state::load::<Session>(&state::session_path(key)).is_some_and(|s| s.pid == me)
}

/// The parent and the name of a process.
#[cfg(target_os = "macos")]
fn proc_info(pid: u32) -> Option<(u32, String)> {
    // SAFETY: proc_pidinfo fills a zeroed struct of the size it is given.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let got = unsafe {
        libc::proc_pidinfo(
            pid as libc::c_int,
            libc::PROC_PIDTBSDINFO,
            0,
            (&mut info as *mut libc::proc_bsdinfo).cast(),
            size,
        )
    };
    if got != size {
        return None;
    }
    let name: Vec<u8> = info
        .pbi_comm
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    Some((info.pbi_ppid, String::from_utf8_lossy(&name).into_owned()))
}

#[cfg(not(target_os = "macos"))]
fn proc_info(pid: u32) -> Option<(u32, String)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (head, rest) = stat.rsplit_once(')')?;
    let name = head.split_once('(')?.1.to_string();
    let ppid = rest.split_whitespace().nth(1)?.parse().ok()?;
    Some((ppid, name))
}

/// Whether a session without a launcher was a human one: not `claude -p`,
/// not `codex exec`. Used only with `track_all = true`.
fn interactive(agent: &str, transcript: Option<&str>) -> bool {
    let Some(t) = transcript else { return false };
    let path = paths::expand(t);
    let Ok(f) = std::fs::File::open(&path) else {
        return false;
    };
    use std::io::BufRead;
    for line in std::io::BufReader::new(f).lines().map_while(Result::ok).take(50) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if agent == "codex" {
            if v["type"] == "session_meta" {
                return v["payload"]["source"].as_str() != Some("exec");
            }
        } else if let Some(e) = v["entrypoint"].as_str() {
            return e == "cli";
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hook_reports_for_the_first_process_past_its_shells() {
        // pid → (parent, name)
        let tree = |pid: u32| {
            let t: &[(u32, u32, &str)] = &[
                (10, 1, "harness"),
                (11, 10, "codex"),
                (12, 11, "sh"),
                (20, 11, "zsh"),
                (21, 20, "codex"),
                (22, 21, "sh"),
                (30, 11, "codex"),
                (31, 30, "-bash"),
                (40, 1, "sh"),
            ];
            t.iter()
                .find(|(p, ..)| *p == pid)
                .map(|(_, pp, n)| (*pp, n.to_string()))
        };
        assert_eq!(first_not_shell(12, tree), Some(11), "agent → sh → hook");
        assert_eq!(first_not_shell(11, tree), Some(11), "agent → hook");
        assert_eq!(first_not_shell(22, tree), Some(21), "a session under the agent's shell");
        assert_eq!(
            first_not_shell(31, tree),
            Some(30),
            "a shell that exec'd the nested agent"
        );
        assert_eq!(first_not_shell(40, tree), None, "only shells up to init");
        assert_eq!(first_not_shell(404, tree), None, "a process that is gone");
        // SAFETY: getppid has no preconditions.
        let parent = unsafe { libc::getppid() } as u32;
        assert!(proc_info(std::process::id()).is_some_and(|(pp, _)| pp == parent));
        assert_eq!(reporter(), Some(parent), "the test runner is not a shell");
    }

    #[test]
    fn a_second_startup_from_the_root_process_is_a_root_and_from_another_a_thread() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: the environment is held by testkit::env.
        unsafe {
            std::env::set_var("HARNESS_STATE", dir.path().join("state"));
            std::env::set_var("HARNESS_CONFIG", dir.path().join("config.toml"));
            std::env::set_var("HARNESS_TOKEN", "tok-new");
            for m in MARKERS {
                std::env::remove_var(m);
            }
        }
        let start = |sid: &str| {
            format!(r#"{{"session_id":"{sid}","hook_event_name":"SessionStart","source":"startup","cwd":"/tmp"}}"#)
        };
        let launch = state::Launch {
            token: "tok-new".into(),
            agent: "codex".into(),
            pid: 1,
            cwd: "/tmp".into(),
            started_at: state::now(),
            ended_at: None,
            roots: vec![],
        };
        state::save(&state::launch_path("tok-new"), &launch).unwrap();
        handle("codex", &start("a")).unwrap();
        handle("codex", &start("b")).unwrap();
        let b: Session = state::load(&state::session_path(&store::key("codex", "b"))).unwrap();
        assert_eq!(b.role, Role::Root, "/new: the same process as the root");
        assert_eq!(state::load_launch("tok-new").unwrap().roots.len(), 2);

        // The last root was reported from another process: this one is under it.
        let mut root: Session = state::load(&state::session_path(&store::key("codex", "b"))).unwrap();
        root.pid = Some(u32::MAX - 1);
        state::save(&state::session_path(&root.key), &root).unwrap();
        handle("codex", &start("c")).unwrap();
        let c: Session = state::load(&state::session_path(&store::key("codex", "c"))).unwrap();
        assert_eq!(c.role, Role::Thread);
        assert_eq!(c.root.as_deref(), Some("codex-b"));
        // Resumed under a new launch, from this process: `/new` after it is a root.
        let mut old: Session = state::load(&state::session_path(&root.key)).unwrap();
        old.token = Some("tok-old".into());
        old.pid = Some(u32::MAX - 2);
        state::save(&state::session_path(&old.key), &old).unwrap();
        let resume = r#"{"session_id":"b","hook_event_name":"SessionStart","source":"resume","cwd":"/tmp"}"#;
        handle("codex", resume).unwrap();
        handle("codex", &start("e")).unwrap();
        let e: Session = state::load(&state::session_path(&store::key("codex", "e"))).unwrap();
        assert_eq!(e.role, Role::Root, "/new after a resume");
        let root: Session = state::load(&state::session_path(&store::key("codex", "e"))).unwrap();
        let mut root = root;
        // A root of 0.2.1, with no process: the rule of 0.2.1.
        root.pid = None;
        state::save(&state::session_path(&root.key), &root).unwrap();
        handle("codex", &start("d")).unwrap();
        let d: Session = state::load(&state::session_path(&store::key("codex", "d"))).unwrap();
        assert_eq!(d.role, Role::Thread);
        unsafe {
            std::env::remove_var("HARNESS_TOKEN");
            std::env::remove_var("HARNESS_CONFIG");
        }
    }

    const START: &str = r#"{"session_id":"s1","hook_event_name":"SessionStart","cwd":"/tmp"}"#;

    #[test]
    fn a_broken_config_keeps_an_untracked_session_silent_and_is_said_once_for_a_launch() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let config = dir.path().join("config.toml");
        std::fs::write(&config, "memory = [broken").unwrap();
        // SAFETY: the environment is held by testkit::env.
        unsafe {
            std::env::set_var("HARNESS_STATE", &state);
            std::env::set_var("HARNESS_CONFIG", &config);
            std::env::remove_var("HARNESS_TOKEN");
        }
        for _ in 0..3 {
            handle("claude", START).unwrap();
        }
        assert!(!state.exists(), "an untracked session writes nothing at all");
        unsafe { std::env::set_var("HARNESS_TOKEN", "tok-1") };
        for _ in 0..3 {
            handle("claude", START).unwrap();
        }
        let log = std::fs::read_to_string(state.join("harness.log")).unwrap();
        assert_eq!(log.matches("hook claude: ").count(), 1, "once for the launch: {log}");
        assert!(log.contains("hook claude: parse"));
        unsafe {
            std::env::remove_var("HARNESS_TOKEN");
            std::env::remove_var("HARNESS_CONFIG");
        }
    }
}
