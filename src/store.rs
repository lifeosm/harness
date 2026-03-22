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

/// The way back to a session, as a shell command: through harness, with the
/// agent's own resume arguments and no mode flags.
pub fn resume_command(key: &str) -> String {
    match split_key(key) {
        ("agy", id) => format!("harness with agy --conversation {id}"),
        ("codex", id) => format!("harness with codex resume {id}"),
        (agent, id) => format!("harness with {agent} --resume {id}"),
    }
}

/// The resume command to print for a session: with a `cd` first when the
/// session ran elsewhere, since Claude Code resumes in the current directory.
pub fn resume_line(n: &Note, key: &str, here: &Path) -> String {
    let cmd = resume_command(key);
    let Some(cwd) = n.data().and_then(|d| d["cwd"].as_str().map(String::from)) else {
        return cmd;
    };
    let there = paths::expand(&cwd);
    let same = |a: &Path, b: &Path| a == b || std::fs::canonicalize(a).ok() == std::fs::canonicalize(b).ok();
    if same(&there, here) {
        cmd
    } else {
        format!("cd {} && {cmd}", shell_word(&cwd))
    }
}

/// A path as one shell word; `~/` stays unquoted so the shell expands it.
fn shell_word(p: &str) -> String {
    let safe = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+@:,".contains(c));
    let (head, rest) = match p.strip_prefix("~/") {
        Some(r) => ("~/", r),
        None => ("", p),
    };
    if safe(rest) {
        format!("{head}{rest}")
    } else {
        format!("{head}'{}'", rest.replace('\'', "'\\''"))
    }
}

/// The key in a pasted resume command: `harness with claude --resume <id>`,
/// `claude -r <id>`, `codex resume <id>`.
pub fn key_of_command(s: &str) -> Option<String> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let at = words.iter().position(|w| matches!(*w, "agy" | "claude" | "codex"))?;
    let agent = words[at];
    let rest = &words[at + 1..];
    if agent == "agy" {
        for (i, word) in rest.iter().enumerate().take_while(|(_, w)| **w != "--") {
            let (name, inline) = word.split_once('=').map_or((*word, None), |(n, v)| (n, Some(v)));
            if matches!(name, "--conversation" | "--resume" | "-r") {
                let id = inline.or_else(|| rest.get(i + 1).copied())?;
                return (!id.starts_with('-') && !id.is_empty() && !id.contains('/')).then(|| key(agent, id));
            }
        }
        return None;
    }
    let id = if agent == "codex" {
        let i = rest.iter().position(|w| *w == "resume")?;
        rest[i + 1..].iter().find(|w| !w.starts_with('-'))?
    } else {
        let i = rest.iter().position(|w| matches!(*w, "--resume" | "-r"))?;
        rest.get(i + 1).filter(|w| !w.starts_with('-'))?
    };
    Some(key(agent, id))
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

/// The version of this harness, which the frontmatter's `harness` records
/// once, when the note is created; harness never reads it back.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Creates the note of a root session. Does nothing if it exists.
pub fn create(cfg: &Config, s: &Session) -> Result<bool> {
    let path = note_path(cfg, &s.key);
    if path.exists() {
        return Ok(false);
    }
    // The agy hook supplies modelName directly, even on a long resume.
    let facts = s
        .transcript
        .as_deref()
        .filter(|_| s.agent != "agy")
        .map(|t| transcript::facts(&s.agent, &paths::expand(t)))
        .unwrap_or_default();
    write(&path, &new_note(cfg, s, facts))?;
    Ok(true)
}

pub fn new_note(cfg: &Config, s: &Session, facts: transcript::Facts) -> Note {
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
    let mut n = Note::new(
        &[
            ("uid", Some(&uid)),
            ("title", None),
            ("project", Some(&s.project)),
            ("session", Some(&resume_command(&s.key))),
            ("result", Some("wip")),
        ],
        &placeholder_title(&s.key),
        &data,
        Template::load(&cfg.memory_dir()).footnote.as_deref(),
    );
    n.set_text("harness", VERSION);
    n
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

/// A note can be edited between the hook, the verdict and a summary retry.
/// Bind every Antigravity read to the ID in the note filename.
pub fn transcript_path(data: &Value, key: &str) -> Option<PathBuf> {
    let (agent, id) = split_key(key);
    let path = paths::expand(data["transcript"].as_str()?);
    if agent == "agy" || data["agent"] == "agy" {
        if agent != "agy" || data["agent"] != "agy" || !crate::agy::is_transcript(&path, id) {
            return None;
        }
        let full = path.with_file_name("transcript_full.jsonl");
        if full != path && crate::agy::is_transcript(&full, id) && full.is_file() {
            return Some(full);
        }
    }
    Some(path)
}

/// What the transcript says now: the CLI version, the model, the session's
/// name. Read before taking the lock, since hooks wait for it.
pub struct Fresh {
    facts: transcript::Facts,
    name: Option<String>,
}

pub fn fresh(cfg: &Config, key: &str) -> Fresh {
    let data = read(&note_path(cfg, key))
        .ok()
        .and_then(|n| n.data())
        .unwrap_or_default();
    let agent = data["agent"].as_str().unwrap_or("claude").to_string();
    let facts = transcript_path(&data, key)
        .map(|t| transcript::facts(&agent, &t))
        .unwrap_or_default();
    Fresh {
        facts,
        name: session_name(&data, key),
    }
}

/// Puts the CLI version and the model from the transcript into the note.
fn refresh_facts(n: &mut Note, f: &transcript::Facts) -> bool {
    let Some(mut data) = n.data() else { return false };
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
    changed
}

/// Where a title harness set came from, `session` or `summary`, and its
/// value; a title that differs from it is the human's.
fn harness_title(data: &Value) -> Option<(String, String)> {
    let t = &data["title"];
    Some((t["from"].as_str()?.to_string(), t["value"].as_str()?.to_string()))
}

/// Sets the title from the session's own name, or else from the summary's,
/// and records where it came from. A title the human typed, in the
/// frontmatter or as the H1, is never replaced. Returns whether it changed.
pub fn apply_title(n: &mut Note, data: &mut Value, key: &str, session: Option<&str>, model: Option<&str>) -> bool {
    let current = n.get("title");
    let ours = harness_title(data);
    let h1 = n.h1();
    let placeholder = placeholder_title(key);
    let human = match (&current, &ours) {
        (Some(c), Some((_, v))) => c != v,
        (Some(_), None) => true,
        (None, _) => h1
            .as_deref()
            .is_some_and(|h| h != placeholder && ours.as_ref().is_none_or(|(_, v)| h != v)),
    };
    if human {
        return false;
    }
    let (from, value) = match (session, model) {
        (Some(s), _) => ("session", s),
        (None, Some(m)) if ours.as_ref().is_none_or(|(f, _)| f == "summary") => ("summary", m),
        _ => return false,
    };
    if current.as_deref() == Some(value) && ours.as_ref().is_some_and(|(f, _)| f == from) {
        return false;
    }
    let old = ours.map(|(_, v)| v);
    n.set("title", Some(value));
    if h1.as_deref() == Some(placeholder.as_str()) || h1.is_some() && h1 == old {
        n.set_h1(value);
    }
    data["title"] = json!({"from": from, "value": value});
    true
}

/// The session's own name, as its agent saved it.
pub fn session_name(data: &Value, key: &str) -> Option<String> {
    let agent = data["agent"].as_str().unwrap_or("claude");
    let t = transcript_path(data, key)?;
    transcript::session_name(agent, &t, split_key(key).1)
}

/// Takes the title from the session's name again, if it is harness's to take.
pub fn refresh_title(cfg: &Config, key: &str) -> Result<()> {
    let fresh = fresh(cfg, key);
    let _g = state::global_lock()?;
    let path = note_path(cfg, key);
    let mut n = read(&path)?;
    let changed = refresh_facts(&mut n, &fresh.facts);
    let Some(mut data) = n.data() else { return Ok(()) };
    if apply_title(&mut n, &mut data, key, fresh.name.as_deref(), None) || changed {
        n.set_data(&data);
        write(&path, &n)?;
    }
    Ok(())
}

/// Sets the verdict of a session.
pub fn mark(cfg: &Config, key: &str, result: &str, why: Option<&str>) -> Result<()> {
    if !RESULTS.contains(&result) {
        bail!("result must be one of success, failure, wip");
    }
    let fresh = fresh(cfg, key);
    let _g = state::global_lock()?;
    let path = note_path(cfg, key);
    let mut n = read(&path)?;
    refresh_facts(&mut n, &fresh.facts);
    set_verdict(&mut n, key, result, why, fresh.name.as_deref());
    write(&path, &n)
}

pub fn set_verdict(n: &mut Note, key: &str, result: &str, why: Option<&str>, name: Option<&str>) {
    n.set("result", Some(result));
    let mut data = n.data().unwrap_or_else(|| json!({"schema": SCHEMA}));
    apply_title(n, &mut data, key, name, None);
    data["marked_at"] = json!(state::now());
    data["marked_by"] = json!("human");
    // `None` keeps the reason of a failure; an empty one clears it.
    match why.map(str::trim) {
        Some("") => data["why"] = Value::Null,
        Some(w) => data["why"] = json!(w),
        None if result != "failure" => data["why"] = Value::Null,
        None => {}
    }
    if result == "wip" {
        unpend(&mut data, n);
    } else {
        pend(&mut data, n);
    }
    n.set_data(&data);
}

/// Whether a marked note's summary is behind its transcript: missing,
/// failed, or made from a shorter transcript. The worker decides exactly.
pub fn summary_behind(n: &Note, key: &str) -> bool {
    if !matches!(n.get("result").as_deref(), Some("success" | "failure")) {
        return false;
    }
    let Some(d) = n.data() else { return false };
    let s = &d["summary"];
    if s["status"] == "failed" && s["transient"] == false {
        return false;
    }
    if s["status"] != "done" {
        return true;
    }
    let size = transcript_path(&d, key)
        .and_then(|t| std::fs::metadata(t).ok())
        .map(|m| m.len());
    let had = s["transcript_bytes"].as_u64();
    size.is_some() && size != had
}

/// Asks for a summary of a note already marked: the verdict stays as is.
pub fn request_summary(cfg: &Config, key: &str) -> Result<()> {
    let _g = state::global_lock()?;
    let path = note_path(cfg, key);
    let mut n = read(&path)?;
    let mut data = n.data().unwrap_or_else(|| json!({"schema": SCHEMA}));
    pend(&mut data, &mut n);
    n.set_data(&data);
    write(&path, &n)
}

/// The notice of a summary being written.
pub fn pending_notice() -> String {
    let at = chrono::Local::now().format("%H:%M");
    format!("writing the summary since {at}; this line goes away when it lands.")
}

/// The notice of a failed summary, with the command to retry.
pub fn failed_notice(key: &str, error: &str) -> String {
    let cause: String = error.chars().take(200).collect();
    format!("the summary failed: {cause}. Retry: `harness summarize {key}`")
}

/// A summary is due: `status: "pending"` and a notice, before the worker.
/// Every request counts: a worker writes only the answer to the latest one.
fn pend(data: &mut Value, n: &mut Note) {
    if !data["summary"].is_object() {
        data["summary"] = json!({});
    }
    // The count lives beside `summary`, which a cancelled request empties.
    let request = data["requests"].as_u64().unwrap_or(0) + 1;
    data["requests"] = json!(request);
    data["summary"]["status"] = json!("pending");
    n.set_notice(Some(("info", &pending_notice())));
}

/// No summary is due for `wip`: a pending one goes back to what it was.
fn unpend(data: &mut Value, n: &mut Note) {
    let s = &mut data["summary"];
    if s["status"] != "pending" {
        return;
    }
    if s.get("error").is_some() {
        s["status"] = json!("failed");
    } else if s.get("fingerprint").is_some() || s.get("sections").is_some() {
        s["status"] = json!("done");
    } else {
        *s = Value::Null;
    }
    n.set_notice(None);
}

/// Marks unless the answer keeps a verdict already given: Enter on a marked
/// note leaves it as it is, `marked_at` and `why` included.
pub fn mark_if_changed(cfg: &Config, key: &str, result: &str, why: Option<&str>) -> Result<bool> {
    let n = read(&note_path(cfg, key))?;
    let data = n.data().unwrap_or_default();
    let marked = !data["marked_at"].is_null();
    let same_why = why.is_none_or(|w| data["why"].as_str().unwrap_or("") == w.trim());
    if marked && n.get("result").as_deref() == Some(result) && same_why {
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
        if !(key.starts_with("agy-") || key.starts_with("claude-") || key.starts_with("codex-")) {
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

/// Finds a session by its key, its id, a unique prefix of either, a path,
/// or the resume command of its `session` field.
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
    if q.contains(char::is_whitespace) {
        if let Some(k) = key_of_command(q)
            && note_path(cfg, &k).exists()
        {
            return Ok(k);
        }
        bail!("no session matches {q}");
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

    #[test]
    fn the_resume_command_round_trips() {
        let c = "claude-52a9bd98-b54a-4d25-a1d6-6677410a1cbd";
        let x = "codex-01a21d7e-562f-7cb3-b217-5783ed110166";
        assert_eq!(
            resume_command(c),
            "harness with claude --resume 52a9bd98-b54a-4d25-a1d6-6677410a1cbd"
        );
        assert_eq!(
            resume_command(x),
            "harness with codex resume 01a21d7e-562f-7cb3-b217-5783ed110166"
        );
        for k in [c, x] {
            assert_eq!(key_of_command(&resume_command(k)).as_deref(), Some(k));
        }
        let extended = format!("cd ~/x && {} --dangerously-skip-permissions", resume_command(c));
        assert_eq!(key_of_command(&extended).as_deref(), Some(c));
        assert_eq!(
            key_of_command("codex --yolo resume 01a21d7e-562f-7cb3-b217-5783ed110166").as_deref(),
            Some(x)
        );
        assert_eq!(key_of_command("claude -p hello"), None);
        assert_eq!(key_of_command("harness with claude --resume"), None);
    }

    #[test]
    fn marking_makes_the_summary_pending_and_wip_undoes_it() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = crate::testkit::config(dir.path());
        let key = crate::testkit::note(&cfg, dir.path(), "aaaa0000-1111-2222-3333-444444444444", &[]);
        let path = note_path(&cfg, &key);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(&format!("result: wip\nharness: \"{VERSION}\"\n---\n")),
            "{text}"
        );
        mark(&cfg, &key, "success", None).unwrap();
        let n = read(&path).unwrap();
        assert_eq!(n.data().unwrap()["summary"]["status"], "pending");
        assert!(n.notice().unwrap().starts_with("writing the summary since "));
        assert_eq!(n.sections(), "");
        mark(&cfg, &key, "wip", None).unwrap();
        let n = read(&path).unwrap();
        assert!(n.data().unwrap()["summary"].is_null());
        assert_eq!(n.notice(), None);
    }

    fn titled(title: Option<&str>, h1: &str, data: Value) -> (Note, Value) {
        let n = Note::new(&[("uid", Some("u")), ("title", title)], h1, &data, None);
        (n, data)
    }

    #[test]
    fn the_session_name_comes_before_the_model_and_after_the_human() {
        let key = "claude-52a9bd98-b54a";
        let d = json!({"schema": SCHEMA});
        // Nothing yet: the model's title is used.
        let (mut n, mut data) = titled(None, "claude 52a9bd98", d.clone());
        assert!(apply_title(&mut n, &mut data, key, None, Some("Model title")));
        assert_eq!(n.get("title").as_deref(), Some("Model title"));
        assert_eq!(n.h1().as_deref(), Some("Model title"));
        assert_eq!(data["title"], json!({"from": "summary", "value": "Model title"}));
        // A later /rename replaces the title harness set.
        assert!(apply_title(
            &mut n,
            &mut data,
            key,
            Some("Sandbox and Solver move"),
            None
        ));
        assert_eq!(n.get("title").as_deref(), Some("Sandbox and Solver move"));
        assert_eq!(n.h1().as_deref(), Some("Sandbox and Solver move"));
        // The model never replaces the session's name.
        assert!(!apply_title(&mut n, &mut data, key, None, Some("Another model title")));
        assert_eq!(n.get("title").as_deref(), Some("Sandbox and Solver move"));
        // A title the human typed survives every rename.
        n.set("title", Some("My own title"));
        assert!(!apply_title(&mut n, &mut data, key, Some("Renamed again"), Some("x")));
        assert_eq!(n.get("title").as_deref(), Some("My own title"));
        // So does an H1 the human changed while the title was empty.
        let (mut n, mut data) = titled(None, "What I call it", d.clone());
        assert!(!apply_title(&mut n, &mut data, key, Some("Session name"), None));
        assert_eq!(n.h1().as_deref(), Some("What I call it"));
    }

    #[test]
    fn a_reason_is_kept_by_none_and_cleared_by_empty() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = crate::testkit::config(dir.path());
        let key = crate::testkit::note(&cfg, dir.path(), "dddd0000-1111-2222-3333-444444444444", &[]);
        let why = |cfg: &Config| read(&note_path(cfg, &key)).unwrap().data().unwrap()["why"].clone();
        mark(&cfg, &key, "failure", Some("tests")).unwrap();
        mark(&cfg, &key, "failure", None).unwrap();
        assert_eq!(why(&cfg), "tests");
        assert!(!mark_if_changed(&cfg, &key, "failure", Some("tests")).unwrap());
        assert!(mark_if_changed(&cfg, &key, "failure", Some("")).unwrap());
        assert!(why(&cfg).is_null());
    }

    #[test]
    fn the_receipt_adds_cd_only_when_the_session_ran_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path().join("here");
        std::fs::create_dir_all(&here).unwrap();
        let key = "claude-52a9bd98";
        let n = |cwd: &str| Note::new(&[("uid", Some("u"))], "t", &json!({"schema": SCHEMA, "cwd": cwd}), None);
        let at_home = n(&here.display().to_string());
        assert_eq!(
            resume_line(&at_home, key, &here),
            "harness with claude --resume 52a9bd98"
        );
        assert_eq!(
            resume_line(&n("~/Development/My Repo"), key, &here),
            "cd ~/'Development/My Repo' && harness with claude --resume 52a9bd98"
        );
        assert_eq!(
            resume_line(&n("~/Development/public/x"), key, &here),
            "cd ~/Development/public/x && harness with claude --resume 52a9bd98"
        );
    }

    #[test]
    fn find_takes_the_resume_command() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = crate::testkit::config(dir.path());
        let key = crate::testkit::note(&cfg, dir.path(), "52a9bd98-b54a-4d25-a1d6-6677410a1cbd", &[]);
        let path = note_path(&cfg, &key);
        let n = read(&path).unwrap();
        assert_eq!(n.get("session").unwrap(), resume_command(&key));
        assert_eq!(find(&cfg, &resume_command(&key)).unwrap(), key);
        assert_eq!(
            find(&cfg, &path.display().to_string()).unwrap(),
            key,
            "a path with a space in it"
        );
    }
}
