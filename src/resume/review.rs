//! Review one exact conversation. Nothing is persisted until the user saves.
use super::{
    catalog::{self, Row},
    cli::Agent,
};
use crate::{agy, config::Config, note::Note, paths, state, store, transcript, ui};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::PathBuf,
};

// Compare identity and editable fields only. A worker may update the summary,
// notice and generated title while the browser is open. Always merge an edit
// into the latest note read under the same lock as that worker.
pub fn revision(n: &Note, key: &str) -> [u8; 32] {
    let data = n.data().unwrap_or_default();
    let generated = data["title"]["value"].as_str();
    let manual = |s: &String| Some(s.as_str()) != generated;
    let fields = serde_json::json!([
        n.get("uid"),
        n.get("session"),
        n.get("result"),
        n.get("title").filter(manual),
        n.h1().filter(manual).filter(|h| h != &store::placeholder_title(key)),
        data["schema"],
        data["agent"],
        data["transcript"],
        data["marked_at"],
        data["why"]
    ]);
    Sha256::digest(fields.to_string()).into()
}

fn note(cfg: &Config, r: &Row) -> Result<Option<Note>> {
    let path = store::note_path(cfg, &r.key);
    ensure!(r.result != "?", "Unreadable note");
    if r.revision.is_none() {
        ensure!(
            path.symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
            "Note changed · reopen browser"
        );
        return Ok(None);
    }
    let n = Note::parse(&String::from_utf8(catalog::read_small(&path, 2 << 20)?)?);
    ensure!(
        Some(revision(&n, &r.key)) == r.revision,
        "Note changed · reopen browser"
    );
    Ok(Some(n))
}

fn history_path(r: &Row, n: Option<&Note>) -> Result<PathBuf> {
    let id = r.id();
    ensure!(catalog::valid(id), "Invalid ID");
    let recorded = n.and_then(Note::data).and_then(|d| store::transcript_path(&d, &r.key));
    let path = match r.agent() {
        "agy" => {
            let logs = paths::home()
                .join(".gemini/antigravity-cli/brain")
                .join(id)
                .join(".system_generated/logs");
            ["transcript_full.jsonl", "transcript.jsonl"]
                .iter()
                .map(|name| logs.join(name))
                .find(|p| agy::is_transcript(p, id) && p.metadata().is_ok_and(|m| m.len() > 0))
                .context("No matching CLI log")?
        }
        "codex" => {
            let base = std::env::var_os("CODEX_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| paths::home().join(".codex"))
                .join("sessions");
            let p = r.rollout.clone().or(recorded).context("No local rollout")?;
            ensure!(
                p.canonicalize()?.starts_with(base.canonicalize()?) && p.extension().is_some_and(|e| e == "jsonl"),
                "Invalid rollout"
            );
            p
        }
        "claude" => r.file.clone().context("No transcript")?,
        _ => anyhow::bail!("Unsupported agent"),
    };
    Ok(path)
}

// Read complete records at either end. Large tool payloads cannot force a full scan.
fn excerpts(r: &Row, path: &std::path::Path) -> Result<Vec<(String, String)>> {
    const WINDOW: u64 = 512 * 1024;
    let mut f = catalog::regular(path)?;
    let len = f.metadata()?.len();
    let mut bytes = vec![];
    (&mut f)
        .take(if len > WINDOW * 2 { WINDOW } else { WINDOW * 2 })
        .read_to_end(&mut bytes)?;
    if len > WINDOW * 2 {
        bytes.truncate(bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1));
        f.seek(SeekFrom::Start(len - WINDOW - 1))?;
        let mut tail = vec![];
        f.take(WINDOW + 1).read_to_end(&mut tail)?;
        if let Some(i) = tail.iter().position(|b| *b == b'\n') {
            bytes.extend_from_slice(&tail[i + 1..]);
        }
    }
    let mut records = bytes
        .split(|b| *b == b'\n')
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .peekable();
    if r.agent() == "codex" {
        let meta = records.peek().context("No session metadata")?;
        ensure!(
            meta["type"] == "session_meta" && meta["payload"]["id"] == r.id(),
            "Rollout ID mismatch"
        );
    }
    let turns = transcript::messages(
        r.agent(),
        records.filter(|v| r.agent() != "claude" || v["sessionId"] == r.id()),
    );
    Ok(turns)
}

#[derive(Default, Debug)]
pub struct Preview {
    pub sections: Vec<(&'static str, String)>,
    pub why: String,
}
impl Preview {
    pub fn load(cfg: &Config, r: &Row, dialogue: bool) -> Self {
        let mut out = Self::default();
        let n = match note(cfg, r) {
            Ok(n) => n,
            Err(_) => {
                out.sections
                    .push(("NOTE UNAVAILABLE", "Check the note or reopen the browser.".into()));
                None
            }
        };
        let mut add = |tag, s: &str| {
            let text = s.lines().map(ui::clean).collect::<Vec<_>>().join("\n");
            if !text.trim().is_empty() {
                let mut short: String = text.chars().take(850).collect();
                if short.len() < text.len() {
                    short.push('…')
                }
                out.sections.push((tag, short));
            }
        };
        if let Some(n) = &n {
            out.why = n
                .data()
                .and_then(|d| d["why"].as_str().map(ui::clean))
                .unwrap_or_default();
            add("WHY", &out.why);
            add("SUMMARY", &n.sections());
        }
        if !dialogue {
            return out;
        }
        if let Ok(turns) = history_path(r, n.as_ref()).and_then(|p| excerpts(r, &p)) {
            let asks: Vec<_> = turns.iter().filter(|(role, _)| role == "user").collect();
            if let Some((_, q)) = asks.first() {
                add("FIRST REQUEST", q)
            }
            if asks.len() > 1 {
                add("LATEST REQUEST", &asks.last().unwrap().1)
            }
            if let Some((_, answer)) = turns.iter().rev().find(|(role, _)| role == "assistant") {
                add("LATEST REPLY", answer)
            }
        }
        if out.sections.is_empty() {
            out.sections
                .push(("NO PREVIEW", "No readable dialogue or summary for this session.".into()))
        }
        out
    }
}

pub enum Edit<'a> {
    Title(&'a str),
    Verdict(&'a str, Option<&'a str>),
}

// A large tool result may put all the dialogue outside the preview windows.
// Verify one complete turn at a time, without collecting an entire session.
fn verified_path(r: &Row) -> Result<PathBuf> {
    let path = history_path(r, None)?;
    if !excerpts(r, &path)?.is_empty() {
        return Ok(path);
    }
    let mut reader = BufReader::new(catalog::regular(&path)?);
    let mut buf = Vec::new();
    while !crate::signals::asked_to_stop() {
        buf.clear();
        let size = reader.by_ref().take(8 << 20).read_until(b'\n', &mut buf)?;
        if size == 0 {
            break;
        }
        if size == 8 << 20 && !buf.ends_with(b"\n") {
            reader.skip_until(b'\n')?;
            continue;
        }
        if let Ok(v) = serde_json::from_slice::<Value>(&buf)
            && (r.agent() != "claude" || v["sessionId"] == r.id())
            && !transcript::messages(r.agent(), [v]).is_empty()
        {
            return Ok(path);
        }
    }
    anyhow::bail!("No verified dialogue to save")
}

fn draft(cfg: &Config, r: &Row) -> Result<Note> {
    let path = verified_path(r)?;
    let saved = state::load_session(&r.key);
    let started_at = saved
        .as_ref()
        .filter(|s| s.token.is_none() && !s.started_at.is_empty())
        .map(|s| s.started_at.clone())
        .or_else(|| {
            chrono::DateTime::from_timestamp(r.when, 0)
                .filter(|_| r.when > 0)
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
                })
        })
        .context("Missing date")?;
    let s = state::Session {
        key: r.key.clone(),
        agent: r.agent().into(),
        id: r.id().into(),
        role: state::Role::Root,
        root: None,
        token: None,
        started_at,
        cwd: paths::abbrev(&r.cwd),
        project: r.project.clone(),
        head: None,
        model: (!r.model.is_empty()).then(|| r.model.clone()),
        transcript: Some(paths::abbrev(&path)),
        rules: Value::Null,
        threads: saved.map(|s| s.threads).unwrap_or_default(),
        pid: None,
    };
    let mut n = store::new_note(cfg, &s, transcript::facts(r.agent(), &path));
    if !r.title.starts_with('›') && r.title != store::placeholder_title(&r.key) {
        let mut d = n.data().unwrap();
        store::apply_title(&mut n, &mut d, &r.key, Some(&r.title), None);
        n.set_data(&d)
    }
    Ok(n)
}
pub fn eligible(r: &Row) -> bool {
    r.blocked.is_none() && r.result != "?" && catalog::valid(r.id())
}

#[derive(PartialEq, Eq)]
pub enum Saved {
    Unchanged,
    Local,
    Summary,
}

pub fn save(cfg: &Config, r: &mut Row, edit: Edit<'_>) -> Result<Saved> {
    ensure!(eligible(r), "Session unavailable for editing");
    let draft = r.revision.is_none().then(|| draft(cfg, r)).transpose()?;
    let _lock = state::global_lock()?;
    match catalog::read_small(&state::session_path(&r.key), 2 << 20) {
        Ok(bytes) => {
            let state: state::Session = serde_json::from_slice(&bytes).context("Unreadable session record")?;
            ensure!(
                state.role == state::Role::Root && state.key == r.key && state.id == r.id() && state.agent == r.agent(),
                "Nested or mismatched session"
            );
        }
        Err(e)
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) => {}
        Err(e) => return Err(e),
    }
    let mut n = note(cfg, r)?.or(draft).context("Missing note")?;
    let mut summarize = false;
    match edit {
        Edit::Title(raw) => {
            let title = ui::clean(raw.trim());
            ensure!(
                !title.is_empty() && !raw.contains(['\n', '\r']) && title.chars().count() <= 240,
                "Use a title of 1–240 characters"
            );
            let mut data = n.data().context("Missing note metadata")?;
            let h = n.h1();
            if h == n.get("title")
                || h.as_deref() == Some(&store::placeholder_title(&r.key))
                || h.as_deref() == data["title"]["value"].as_str()
            {
                n.set_h1(&title)
            }
            n.set("title", Some(&title));
            data.as_object_mut().context("Invalid note")?.remove("title");
            n.set_data(&data);
        }
        Edit::Verdict(result, why) => {
            ensure!(store::RESULTS.contains(&result), "Unknown verdict");
            let d = n.data().context("Missing note metadata")?;
            if d["marked_at"].is_string()
                && n.get("result").as_deref() == Some(result)
                && why.is_none_or(|w| w.trim() == d["why"].as_str().unwrap_or(""))
            {
                return Ok(Saved::Unchanged);
            }
            store::set_verdict(&mut n, &r.key, result, why, None);
            summarize = result != "wip";
        }
    }
    store::write(&store::note_path(cfg, &r.key), &n)?;
    r.revision = Some(revision(&n, &r.key));
    if let Edit::Title(_) = edit {
        r.title = n.get("title").unwrap_or_default()
    }
    r.result = n.get("result").unwrap_or_default();
    r.reindex();
    Ok(if summarize { Saved::Summary } else { Saved::Local })
}

pub fn explicit(agent: &str, args: &[String]) -> Option<String> {
    let id = match (agent, args) {
        ("codex", [cmd, id]) if cmd == "resume" => id,
        ("claude", [cmd, id]) if matches!(cmd.as_str(), "--resume" | "-r") => id,
        ("agy", [cmd, id]) if matches!(cmd.as_str(), "--conversation" | "--resume" | "-r") => id,
        ("agy", [arg]) => arg
            .strip_prefix("--conversation=")
            .or_else(|| arg.strip_prefix("--resume="))?,
        ("claude", [arg]) => arg.strip_prefix("--resume=")?,
        _ => return None,
    };
    catalog::valid(id).then(|| id.to_string())
}

pub fn target(cfg: &Config, agent: &str, id: &str) -> Option<Row> {
    let stop = &crate::signals::STOP;
    let r = catalog::lookup(cfg, Agent::named(agent)?, id, stop).ok()?;
    if !eligible(&r) || crate::signals::asked_to_stop() {
        return None;
    }
    if note(cfg, &r).ok()?.is_none() {
        verified_path(&r).ok()?;
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const ID: &str = "11111111-2222-4333-8444-555555555555";

    #[test]
    fn exact_resume_never_guesses_from_operands_or_prompts() {
        for (agent, args) in [
            ("codex", vec!["-m", "resume", ID]),
            ("codex", vec!["fork", ID]),
            ("codex", vec!["resume", "--last"]),
            ("claude", vec!["-p", "--resume", ID]),
            ("agy", vec!["--", "--conversation", ID]),
            ("claude", vec!["--resume", "name"]),
        ] {
            assert!(explicit(agent, &args.into_iter().map(String::from).collect::<Vec<_>>()).is_none());
        }
        assert_eq!(explicit("agy", &[format!("--resume={ID}")]).as_deref(), Some(ID));
    }

    #[test]
    fn bounded_windows_preserve_tail_boundary_and_verify_middle_turns_on_save() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let row = Row {
            key: format!("claude-{ID}"),
            file: Some(file.path().into()),
            ..Row::default()
        };
        let text = format!(
            "{}\n",
            json!({"sessionId":ID,"type":"user","message":{"content":"visible"}})
        );
        let padding = "x".repeat(600000);
        std::fs::write(file.path(), format!("{padding}\n{text}{padding}\n")).unwrap();
        assert!(excerpts(&row, file.path()).unwrap().is_empty());
        assert!(verified_path(&row).is_ok());
        let tail = "x".repeat(512 * 1024 - text.len());
        std::fs::write(file.path(), format!("{padding}\n{text}{tail}")).unwrap();
        assert_eq!(
            excerpts(&row, file.path()).unwrap(),
            [("user".into(), "visible".into())]
        );
    }

    #[test]
    fn codex_preview_rejects_wrong_ids_tools_and_private_blocks() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut row = Row {
            key: format!("codex-{ID}"),
            ..Row::default()
        };
        let meta = json!({"type":"session_meta","payload":{"id":ID}});
        let reply = json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[
            {"type":"reasoning","text":"secret"},{"type":"tool_result","text":"secret"},{"type":"output_text","text":"visible"}]}});
        std::fs::write(file.path(), format!("{meta}\n{reply}\n")).unwrap();
        assert_eq!(
            excerpts(&row, file.path()).unwrap(),
            [("assistant".into(), "visible".into())]
        );
        row.key = row.key.replace("1111", "0000");
        assert!(excerpts(&row, file.path()).is_err());
    }

    #[test]
    fn verdict_keeps_manual_title_and_stale_edits_cannot_replace_the_note() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = crate::testkit::config(dir.path());
        let key = crate::testkit::note(&cfg, dir.path(), ID, &[]);
        let path = store::note_path(&cfg, &key);
        let mut row = Row {
            key,
            revision: Some(revision(&store::read(&path).unwrap(), &store::key("claude", ID))),
            result: "wip".into(),
            ..Row::default()
        };
        let mut updated = store::read(&path).unwrap();
        updated.set_sections("A summary finished in the background.");
        updated.set_notice(Some(("info", "Finished")));
        store::write(&path, &updated).unwrap();
        let mut stale = row.clone();
        assert!(save(&cfg, &mut row, Edit::Title("Manual name")).is_ok());
        assert!(save(&cfg, &mut stale, Edit::Title("Lost update")).is_err());
        assert!(matches!(
            save(&cfg, &mut row, Edit::Verdict("failure", Some("missing test"))),
            Ok(Saved::Summary)
        ));
        let mut n = store::read(&path).unwrap();
        let mut d = n.data().unwrap();
        assert_eq!(d["why"], "missing test");
        assert_eq!(n.sections(), "A summary finished in the background.");
        assert!(!store::apply_title(
            &mut n,
            &mut d,
            &row.key,
            Some("Agent title"),
            Some("Generated title")
        ));
        assert_eq!(n.h1().as_deref(), Some("Manual name"));
        assert!(matches!(
            save(&cfg, &mut row, Edit::Verdict("failure", Some("missing test"))),
            Ok(Saved::Unchanged)
        ));
    }
}
