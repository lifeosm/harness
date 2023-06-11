//! Session notes in `1. Stream` of the Logbook.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::config::Config;
use crate::note::{self, Note, SCHEMA};
use crate::paths;
use crate::state::{self, Session};
use crate::template::Template;
use crate::transcript;

pub const RESULTS: [&str; 3] = ["success", "failure", "wip"];

pub fn key(agent: &str, id: &str) -> String {
    format!("{agent}-{id}")
}

/// `claude-8a7cdce1-…` → (`claude`, `8a7cdce1-…`).
pub fn split_key(key: &str) -> (&str, &str) {
    key.split_once('-').unwrap_or((key, ""))
}

pub fn placeholder_title(key: &str) -> String {
    let (agent, id) = split_key(key);
    format!("{agent} {}", id.get(..8).unwrap_or(id))
}

pub fn note_path(cfg: &Config, key: &str) -> PathBuf {
    cfg.stream_dir().join(format!("{key}.md"))
}

pub fn read(path: &Path) -> Result<Note> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Ok(Note::parse(&text))
}

/// Writes a note as it is: harness does not convert notes of v0.1.
pub fn write(path: &Path, n: &Note) -> Result<()> {
    paths::write_atomic(path, &n.render()).with_context(|| format!("write {}", path.display()))
}

/// Creates the note of a root session. Does nothing if it exists.
pub fn create(cfg: &Config, s: &Session) -> Result<bool> {
    let path = note_path(cfg, &s.key);
    if path.exists() {
        return Ok(false);
    }
    let facts = s
        .transcript
        .as_deref()
        .map(|t| transcript::facts(&s.agent, &paths::expand(t)))
        .unwrap_or_default();
    let data = json!({
        "schema": SCHEMA,
        "agent": s.agent,
        "cli": facts.cli,
        "model": facts.model.or_else(|| s.model.clone()),
        "cwd": s.cwd,
        "head": s.head,
        "threads": s.threads,
        "rules": s.rules,
        "transcript": s.transcript,
        "started_at": s.started_at,
        "marked_at": null,
        "marked_by": null,
        "why": null,
        "summary": null,
    });
    let uid = uuid::Uuid::new_v4().to_string();
    let n = Note::new(
        &[
            ("uid", Some(&uid)),
            ("title", None),
            ("project", Some(&s.project)),
            ("session", Some(&s.key)),
            ("result", Some("wip")),
        ],
        &placeholder_title(&s.key),
        &data,
        Template::load(&cfg.memory_dir()).footnote.as_deref(),
    );
    write(&path, &n)?;
    Ok(true)
}

/// Adds a thread to the root: to its note if it exists, else to its record.
pub fn add_thread(cfg: &Config, root: &str, thread: Value) -> Result<()> {
    let path = note_path(cfg, root);
    if path.exists() {
        let mut n = read(&path)?;
        let mut data = n.data().unwrap_or_else(|| json!({"schema": SCHEMA}));
        if note::add_thread(&mut data, &thread) {
            n.set_data(&data);
            write(&path, &n)?;
        }
        return Ok(());
    }
    let p = state::session_path(root);
    if let Some(mut s) = state::load::<Session>(&p) {
        let r = thread.get("ref");
        if !s.threads.iter().any(|t| t.get("ref") == r) {
            s.threads.push(thread);
            state::save(&p, &s)?;
        }
    }
    Ok(())
}

/// Refreshes the CLI version and the model from the transcript.
pub fn refresh_facts(n: &mut Note) {
    let Some(mut data) = n.data() else { return };
    let agent = data["agent"].as_str().unwrap_or("claude").to_string();
    let Some(t) = data["transcript"].as_str().map(paths::expand) else {
        return;
    };
    let f = transcript::facts(&agent, &t);
    let mut changed = false;
    if f.cli.is_some() && data["cli"].as_str() != f.cli.as_deref() {
        data["cli"] = json!(f.cli);
        changed = true;
    }
    if f.model.is_some() && data["model"].as_str() != f.model.as_deref() {
        data["model"] = json!(f.model);
        changed = true;
    }
    if changed {
        n.set_data(&data);
    }
}

/// Sets the verdict of a session.
pub fn mark(cfg: &Config, key: &str, result: &str, why: Option<&str>) -> Result<()> {
    if !RESULTS.contains(&result) {
        bail!("result must be one of success, failure, wip");
    }
    let _g = state::global_lock()?;
    let path = note_path(cfg, key);
    let mut n = read(&path)?;
    refresh_facts(&mut n);
    n.set("result", Some(result));
    let mut data = n.data().unwrap_or_else(|| json!({"schema": SCHEMA}));
    data["marked_at"] = json!(state::now());
    data["marked_by"] = json!("human");
    let why = why.map(str::trim).filter(|w| !w.is_empty());
    if why.is_some() || result != "failure" {
        data["why"] = json!(why);
    }
    n.set_data(&data);
    write(&path, &n)
}

/// Marks unless the answer keeps a verdict already given: Enter on a marked
/// note leaves it as it is, `marked_at` and `why` included.
pub fn mark_if_changed(cfg: &Config, key: &str, result: &str, why: Option<&str>) -> Result<bool> {
    let n = read(&note_path(cfg, key))?;
    let marked = n.data().is_some_and(|d| !d["marked_at"].is_null());
    if marked && n.get("result").as_deref() == Some(result) && why.is_none() {
        return Ok(false);
    }
    mark(cfg, key, result, why)?;
    Ok(true)
}

/// Every session note in the Stream, newest first.
pub fn list(cfg: &Config) -> Vec<(String, Note)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(cfg.stream_dir()) else {
        return out;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(key) = name.strip_suffix(".md") else { continue };
        if !(key.starts_with("claude-") || key.starts_with("codex-")) {
            continue;
        }
        if let Ok(n) = read(&e.path())
            && n.data().is_some()
        {
            out.push((key.to_string(), n));
        }
    }
    out.sort_by_key(|(_, n)| {
        std::cmp::Reverse(
            n.data()
                .and_then(|d| d["started_at"].as_str().map(String::from))
                .unwrap_or_default(),
        )
    });
    out
}

/// Finds a session by its key, its id, a unique prefix of either, or a path.
pub fn find(cfg: &Config, query: &str) -> Result<String> {
    let q = query.trim();
    if q.ends_with(".md") {
        let p = paths::expand(q);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if note_path(cfg, stem).exists() {
            return Ok(stem.to_string());
        }
        bail!("{q} is not a session note in {}", paths::abbrev(&cfg.stream_dir()));
    }
    let all = list(cfg);
    let hits: Vec<&String> = all
        .iter()
        .map(|(k, _)| k)
        .filter(|k| k.as_str() == q || k.starts_with(q) || split_key(k).1.starts_with(q))
        .collect();
    match hits.as_slice() {
        [one] => Ok((*one).clone()),
        [] => bail!("no session matches {q}"),
        many if many.iter().any(|k| k.as_str() == q) => Ok(q.to_string()),
        many => bail!("{q} matches {} sessions; give more of the id", many.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(split_key("codex-01a2-ff"), ("codex", "01a2-ff"));
        assert_eq!(placeholder_title("claude-8a7cdce1-1ed8"), "claude 8a7cdce1");
    }
}
