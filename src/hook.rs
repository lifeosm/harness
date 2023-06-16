//! `harness hook claude|codex`: SessionStart, Stop and SubagentStart.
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
pub const MARKERS: [&str; 4] = [
    "HARNESS_PARENT",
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
    if disabled() || !matches!(agent, "claude" | "codex") {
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
            dirty = true;
        }
        if dirty {
            state::save(&path, &s)?;
        }
        return Ok(Some(s));
    }

    // /clear and /resume inside the agent start a new conversation in the
    // same process: a new root. A new process under a tracked root: a thread.
    let fresh = v["source"].as_str().unwrap_or("startup") == "startup";
    let parent = parent_marker(agent, key);
    let parent_root = parent.as_deref().and_then(state::root_of).filter(|r| r != key);

    let (role, root) = if let Some(r) = parent_root {
        (Role::Thread, Some(r))
    } else if let Some(tok) = token {
        let Some(mut launch) = state::load_launch(tok) else {
            return Ok(None);
        };
        match launch.roots.last() {
            Some(last) if fresh => (Role::Thread, Some(last.clone())),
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
/// The agents put these markers into the environment of shell commands only,
/// never into the environment of their own hooks, so they are reliable.
fn nested_in(agent: &str, key: &str) -> Option<String> {
    parent_marker(agent, key)
        .and_then(|p| state::root_of(&p))
        .filter(|r| r != key)
}

/// The session this process was started from, as its environment shows it.
fn parent_marker(agent: &str, key: &str) -> Option<String> {
    let candidates = [
        env("HARNESS_PARENT"),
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
