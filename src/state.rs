//! State between hooks: launches by token and sessions by key, under one lock.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::paths;

/// One `harness with` run.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Launch {
    pub token: String,
    pub agent: String,
    pub pid: u32,
    pub cwd: String,
    pub started_at: String,
    #[serde(default)]
    pub ended_at: Option<String>,
    /// Root sessions in order; `/clear` or `/resume` inside the agent adds one.
    #[serde(default)]
    pub roots: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Root,
    Thread,
}

/// What hooks learned about a session before its note exists.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub key: String,
    pub agent: String,
    pub id: String,
    pub role: Role,
    /// The root session that owns this thread.
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub token: Option<String>,
    pub started_at: String,
    pub cwd: String,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub head: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub transcript: Option<String>,
    #[serde(default)]
    pub rules: Value,
    /// Threads seen before the note was written.
    #[serde(default)]
    pub threads: Vec<Value>,
    /// The process that runs the session, as its first hook saw it: a
    /// second `startup` from the same process is `/new` in Codex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
}

pub fn launch_path(token: &str) -> PathBuf {
    paths::state_dir()
        .join("launches")
        .join(format!("{}.json", safe(token)))
}

pub fn session_path(key: &str) -> PathBuf {
    paths::state_dir().join("sessions").join(format!("{}.json", safe(key)))
}

fn safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn load<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    paths::write_atomic(path, &serde_json::to_string_pretty(value)?)?;
    Ok(())
}

pub fn load_launch(token: &str) -> Option<Launch> {
    load(&launch_path(token))
}

pub fn load_session(key: &str) -> Option<Session> {
    load(&session_path(key))
}

/// The root that owns a session: itself, or the root of its thread.
pub fn root_of(key: &str) -> Option<String> {
    let s = load_session(key)?;
    match s.role {
        Role::Root => Some(s.key),
        Role::Thread => s.root,
    }
}

/// An exclusive lock on a file in the state directory, released on drop.
pub struct Lock(#[allow(dead_code)] File);

pub fn lock(name: &str, wait: Duration) -> Result<Lock> {
    let dir = paths::state_dir();
    std::fs::create_dir_all(&dir)?;
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(format!("{name}.lock")))?;
    let start = Instant::now();
    loop {
        // SAFETY: flock on a file descriptor that stays open for the lock's lifetime.
        let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc == 0 {
            return Ok(Lock(f));
        }
        if start.elapsed() >= wait {
            bail!("state lock {name} is busy");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Takes the lock only if it is free right now.
pub fn try_lock(name: &str) -> Option<Lock> {
    lock(name, Duration::ZERO).ok()
}

pub fn global_lock() -> Result<Lock> {
    lock("state", Duration::from_secs(5))
}

/// Appends a stamped line to `harness.log` in the state directory.
pub fn log(line: &str) {
    let dir = paths::state_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("harness.log"))
    {
        let _ = writeln!(f, "{} {line}", now());
    }
}

pub fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// Removes launch records and summary states older than a week. Lock files
/// stay: removing one a worker holds would let a second worker in.
pub fn prune_launches() {
    let state = paths::state_dir();
    prune(&state.join("launches"), |_| true);
    prune(&state.join("summaries"), |_| true);
}

fn prune(dir: &Path, pick: impl Fn(&str) -> bool) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let week = Duration::from_secs(7 * 24 * 3600);
    for e in entries.flatten() {
        if !e.file_type().is_ok_and(|t| t.is_file()) || !pick(&e.file_name().to_string_lossy()) {
            continue;
        }
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > week);
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}
