//! The summary of a marked session: a title and four sections, written by
//! one model through its API. The verdict stays the human's.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::note::SCHEMA;
use crate::paths;
use crate::progress::{Phase, Progress};
use crate::prompt;
use crate::provider::{self, Transient};
use crate::state;
use crate::store;
use crate::template::Template;
use crate::transcript;

/// The shape of the answer the model is asked for: `schema()`.
pub const CONTRACT: &str = "session-summary@1";
/// How the dialogue is taken from the transcript and cut to the limit:
/// `@2` cuts by turns and keeps the human's words whole.
pub const EXTRACTOR: &str = "dialogue@2";
/// The least `limit_bytes` harness honours: below it a summary has nothing to read.
const MIN_LIMIT: usize = 4096;
/// The outcome of a request whose verdict or reason changed meanwhile.
const SUPERSEDED: &str = "superseded by a newer request";
const QUEUED: &str = "the verdict kept changing; the next launch writes the summary.";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sections {
    pub title: String,
    pub about: String,
    pub decisions: Vec<String>,
    pub agreements: Vec<String>,
    pub open_questions: Vec<String>,
}

fn schema() -> Value {
    let list = json!({"type": "array", "items": {"type": "string"}});
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["title", "about", "decisions", "agreements", "open_questions"],
        "properties": {
            "title": {"type": "string"},
            "about": {"type": "string"},
            "decisions": list,
            "agreements": list,
            "open_questions": list,
        }
    })
}

pub fn render(s: &Sections, h: &[String; 4]) -> String {
    let mut out = Vec::new();
    if !s.about.trim().is_empty() {
        out.push(format!("## {}\n\n{}", h[0], s.about.trim()));
    }
    for (head, items) in [
        (&h[1], &s.decisions),
        (&h[2], &s.agreements),
        (&h[3], &s.open_questions),
    ] {
        let items: Vec<String> = items
            .iter()
            .map(|i| i.trim())
            .filter(|i| !i.is_empty())
            .map(|i| format!("- {i}"))
            .collect();
        if !items.is_empty() {
            out.push(format!("## {head}\n\n{}", items.join("\n")));
        }
    }
    out.join("\n\n")
}

/// The answer as the contract defines it: every field, of its type, and
/// nothing else. Anything else fails the summary; nothing is made up.
fn parse_sections(v: &Value) -> Result<Sections> {
    let bad = |why: String| anyhow!("the answer does not match {CONTRACT}: {why}");
    let obj = v.as_object().ok_or_else(|| bad("not an object".into()))?;
    for k in obj.keys() {
        if !["title", "about", "decisions", "agreements", "open_questions"].contains(&k.as_str()) {
            return Err(bad(format!("unknown field {k}")));
        }
    }
    let text = |k: &str| -> Result<String> {
        obj.get(k)
            .and_then(Value::as_str)
            .map(String::from)
            .ok_or_else(|| bad(format!("{k} is not a string")))
    };
    let list = |k: &str| -> Result<Vec<String>> {
        let a = obj
            .get(k)
            .and_then(Value::as_array)
            .ok_or_else(|| bad(format!("{k} is not a list")))?;
        a.iter()
            .map(|x| {
                x.as_str()
                    .map(String::from)
                    .ok_or_else(|| bad(format!("{k} has an item that is not a string")))
            })
            .collect()
    };
    let s = Sections {
        title: text("title")?.trim().to_string(),
        about: text("about")?,
        decisions: list("decisions")?,
        agreements: list("agreements")?,
        open_questions: list("open_questions")?,
    };
    if s.title.is_empty() && s.about.trim().is_empty() {
        bail!("the model returned an empty summary");
    }
    Ok(s)
}

/// Starts `harness summarize --pending` detached from the terminal: its
/// own sessions first, then any note still pending. Its results go to
/// harness.log stamped; its stdout and stderr go there too, for a panic.
pub fn spawn_background(keys: &[String]) -> Option<Child> {
    let Ok(exe) = std::env::current_exe() else { return None };
    let log = paths::state_dir().join("harness.log");
    let _ = std::fs::create_dir_all(paths::state_dir());
    let out = std::fs::OpenOptions::new().create(true).append(true).open(&log);
    let mut cmd = Command::new(exe);
    cmd.arg("summarize")
        .arg("--pending")
        .arg("--log")
        .args(keys)
        .stdin(Stdio::null());
    match out {
        Ok(f) => {
            let e = f.try_clone().map(Stdio::from).unwrap_or_else(|_| Stdio::null());
            cmd.stdout(Stdio::from(f)).stderr(e);
        }
        Err(_) => {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    use std::os::unix::process::CommandExt;
    // SAFETY: setsid and signal are async-signal-safe. The worker leaves the
    // terminal's session, and gets SIGINT and SIGQUIT back: the launcher
    // ignores them, and an ignored signal would pass through exec, so a
    // `kill -INT` of a stuck worker would do nothing.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            libc::signal(libc::SIGQUIT, libc::SIG_DFL);
            Ok(())
        });
    }
    match cmd.spawn() {
        Ok(c) => Some(c),
        Err(e) => {
            state::log(&format!("summarize: cannot start: {e}"));
            None
        }
    }
}

/// The median `duration_ms` of the last summaries with this provider, model
/// and effort; none before three were measured.
pub fn usual_duration(cfg: &Config) -> Option<u64> {
    let s = &cfg.summary;
    let effort = if s.provider == "openai" {
        json!(s.effort)
    } else {
        Value::Null
    };
    let mut v: Vec<u64> = store::list(cfg)
        .into_iter()
        .filter_map(|(_, n)| n.data())
        .map(|d| d["summary"].clone())
        .filter(|x| x["status"] == "done" && x["provider"] == s.provider.as_str())
        .filter(|x| x["model"] == s.model().as_str() && x["effort"] == effort)
        .filter_map(|x| x["duration_ms"].as_u64())
        .take(20)
        .collect();
    if v.len() < 3 {
        return None;
    }
    v.sort_unstable();
    Some(v[v.len() / 2])
}

/// Notes marked success or failure whose summary is missing or failed.
pub fn pending(cfg: &Config) -> Vec<String> {
    store::list(cfg)
        .into_iter()
        .filter(|(_, n)| matches!(n.get("result").as_deref(), Some("success" | "failure")))
        .filter(|(_, n)| {
            let s = n.data().map(|d| d["summary"].clone()).unwrap_or(Value::Null);
            // A failure that another attempt cannot fix waits for a new
            // verdict or an explicit `harness summarize <id>`.
            s.is_null() || s["status"] == "pending" || (s["status"] == "failed" && s["transient"] != false)
        })
        .map(|(k, _)| k)
        .collect()
}

/// What the model was given, in bytes: the `input` of the note.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    /// The whole message: the verdict, then the dialogue as sent.
    pub text: String,
    pub turns: usize,
    /// The dialogue before the cut, and as sent.
    pub dialogue_bytes: usize,
    pub sent_bytes: usize,
    pub limit_bytes: usize,
    pub cut: transcript::Cut,
}

impl Input {
    pub fn record(&self) -> Value {
        let mut v = json!({
            "extractor": EXTRACTOR,
            "turns": self.turns,
            "dialogue_bytes": self.dialogue_bytes,
            "sent_bytes": self.sent_bytes,
            "limit_bytes": self.limit_bytes,
            "cut": self.cut.is_cut(),
        });
        if self.cut.is_cut() {
            v["shortened"] = json!(self.cut.shortened);
            v["removed"] = json!(self.cut.removed);
            v["truncated"] = json!(self.cut.truncated);
        }
        v
    }
}

/// The verdict, then the dialogue, cut to the limit by turns.
pub fn input(turns: &[(String, String)], result: &str, why: Option<&str>, limit: usize) -> Input {
    let dialogue_bytes = transcript::as_text(turns).len();
    let mut cut = transcript::cut(turns, limit);
    let mut text = format!("Verdict of the human: {result}.");
    if let Some(why) = why {
        text.push_str(&format!(" Why: {why}"));
    }
    if let Some(note) = cut.note() {
        text.push_str(&format!("\n\n{note}"));
    }
    text.push_str("\n\nTranscript:\n\n");
    let sent = std::mem::take(&mut cut.text);
    text.push_str(&sent);
    Input {
        text,
        turns: turns.len(),
        dialogue_bytes,
        sent_bytes: sent.len(),
        limit_bytes: limit,
        cut,
    }
}

/// What a summary depends on: the request without the key. Equal
/// fingerprints mean the same request, so the summary is up to date.
pub fn fingerprint(
    text: &str,
    prompt: &str,
    headings: &[String; 4],
    provider: &str,
    model: &str,
    effort: &Value,
) -> String {
    let v = json!([text, prompt, headings, provider, model, effort]);
    sha(&v.to_string())
}

/// Summarizes one session. `force` redoes a finished summary.
pub fn summarize(cfg: &Config, key: &str, force: bool) -> Result<String> {
    let Some(_busy) = state::try_lock(&format!("summary-{key}")) else {
        return Ok("already running".into());
    };
    let mut progress = Progress::start(key);
    // One deadline for the whole job, reruns included.
    let started = Instant::now();
    // A newer request made while the model was writing supersedes this one:
    // the worker that holds the lock runs it again, at most a few times.
    let mut outcome = run(cfg, key, force, &mut progress, started);
    for _ in 0..3 {
        if !outcome.as_ref().is_ok_and(|m| m == SUPERSEDED) {
            break;
        }
        outcome = run(cfg, key, force, &mut progress, started);
    }
    if outcome.as_ref().is_ok_and(|m| m == SUPERSEDED) {
        outcome = queue(cfg, key);
    }
    match &outcome {
        Ok(m) if m.starts_with("failed") => progress.message = Some(m.clone()),
        Ok(m) => progress.message = Some(m.clone()),
        Err(e) => progress.message = Some(format!("failed: {e:#}")),
    }
    let failed = progress.message.as_deref().is_some_and(|m| m.starts_with("failed"));
    let _ = progress.with(if failed { Phase::Failed } else { Phase::Done });
    outcome
}

/// Leaves a request that kept changing to the next launch, and says so.
fn queue(cfg: &Config, key: &str) -> Result<String> {
    let _g = state::global_lock()?;
    let path = store::note_path(cfg, key);
    let mut n = store::read(&path)?;
    n.set_notice(Some(("info", QUEUED)));
    store::write(&path, &n)?;
    Ok(format!("queued: {QUEUED}"))
}

fn run(cfg: &Config, key: &str, force: bool, progress: &mut Progress, started: Instant) -> Result<String> {
    let path = store::note_path(cfg, key);
    let n = store::read(&path)?;
    let result = n.get("result").unwrap_or_default();
    if !force && result != "success" && result != "failure" {
        return Ok(format!("skipped: result is {result}"));
    }
    let data = n.data().ok_or_else(|| anyhow!("{key} has no data block"))?;
    let agent = data["agent"].as_str().unwrap_or("claude").to_string();
    let transcript = data["transcript"].as_str().map(paths::expand);
    let size = transcript
        .as_ref()
        .and_then(|t| std::fs::metadata(t).ok())
        .map(|m| m.len());
    let prev = &data["summary"];
    let s = cfg.summary.clone();
    let tpl = Template::load(&cfg.memory_dir());
    let prompt = prompt::load(&cfg.memory_dir(), &s.provider, &s.model(), &tpl.headings);
    let effort = if s.provider == "openai" {
        json!(s.effort)
    } else {
        Value::Null
    };
    let prompt_meta = match &prompt {
        Ok(p) => json!({"source": p.source, "sha256": p.sha256(), "contract": CONTRACT}),
        Err(_) => json!({"contract": CONTRACT}),
    };
    let summary_prompt = prompt_meta.clone();
    let attempted = json!({"provider": s.provider, "model": s.model(), "effort": effort, "headings": tpl.headings});
    let mut summary = json!({
        "provider": s.provider,
        "model": s.model(),
        "effort": effort,
        "prompt": prompt_meta,
        "headings": tpl.headings,
    });
    progress.model = s.model();
    progress.effort = effort.as_str().map(String::from);
    progress.transcript_bytes = size;
    progress.save();

    let turns = match transcript.as_ref() {
        Some(t) if t.exists() => transcript::dialogue(&agent, t),
        _ => vec![],
    };
    let why = data["why"].as_str().map(String::from);
    // The request this run answers; a newer one makes its answer stale.
    let request = data["requests"].clone();
    let prompt_text = prompt.as_ref().map(|p| p.text.clone()).unwrap_or_default();
    let input = input(
        &turns,
        &result,
        why.as_deref(),
        s.limit_bytes(prompt_text.len()).max(MIN_LIMIT),
    );
    progress.turns = Some(input.turns);
    progress.sent_bytes = Some(input.sent_bytes);
    progress.cut = Some(input.cut.is_cut());
    *progress = std::mem::take(progress).with(Phase::Extracted);
    let fp = fingerprint(
        &input.text,
        &prompt_text,
        &tpl.headings,
        &s.provider,
        &s.model(),
        &effort,
    );
    if !force && prompt.is_ok() {
        // unknown, so a request for it is made once.
        let same = prev["fingerprint"].as_str() == Some(fp.as_str());
        if same {
            let name = store::session_name(&data, key);
            let _g = state::global_lock()?;
            let mut n = store::read(&path)?;
            let mut data = n.data().unwrap_or_else(|| json!({"schema": SCHEMA}));
            let mut changed = false;
            // The summary the note shows matches the request: done again,
            // whatever a pending mark or a failed retry said meanwhile.
            let st = data["summary"]["status"].clone();
            let current = n.get("result").as_deref() == Some(result.as_str())
                && data["why"].as_str().map(String::from) == why
                && data["requests"] == request;
            if !current {
                return Ok(SUPERSEDED.into());
            }
            if st == "pending" || st == "failed" {
                if let Some(o) = data["summary"].as_object_mut() {
                    for k in ["error", "transient", "failed"] {
                        o.shift_remove(k);
                    }
                }
                data["summary"]["status"] = json!("done");
                changed = true;
            }
            if data["summary"]["status"] == "done" && n.notice().is_some() {
                n.set_notice(None);
                changed = true;
            }
            // A rename needs no new summary, only the title.
            changed |= store::apply_title(&mut n, &mut data, key, name.as_deref(), None);
            // Records the agent added without new dialogue: the summary
            // still stands for this transcript.
            if size.is_some() && data["summary"]["transcript_bytes"].as_u64() != size {
                data["summary"]["transcript_bytes"] = json!(size);
                changed = true;
            }
            if changed {
                n.set_data(&data);
                store::write(&path, &n)?;
            }
            return Ok("up to date".into());
        }
    }

    let deadline = Duration::from_secs(s.deadline_seconds.max(1));
    let mut attempts = 0u64;
    let mut duration_ms = 0u64;
    let mut usage = Value::Null;
    let mut server_ms = None;
    let outcome = (|| -> Result<Sections> {
        let prompt = prompt.as_ref().map_err(|e| anyhow!("{e:#}"))?;
        let t = transcript
            .as_ref()
            .ok_or_else(|| anyhow!("the session has no transcript"))?;
        if !t.exists() {
            bail!("transcript {} is gone", paths::abbrev(t));
        }
        if turns.is_empty() {
            bail!("the transcript has no dialogue");
        }
        let delays = &s.retry_delays;
        let mut last: Option<anyhow::Error> = None;
        for (i, d) in delays.iter().enumerate() {
            let wait = Duration::from_secs(*d);
            let left = deadline.saturating_sub(started.elapsed());
            if left <= wait {
                break;
            }
            std::thread::sleep(wait);
            attempts += 1;
            progress.attempt = attempts as u32;
            progress.retry = last.as_ref().map(|e| provider::short(&format!("{e:#}")));
            *progress = std::mem::take(progress).with(Phase::Waiting);
            let left = deadline.saturating_sub(started.elapsed()).max(Duration::from_secs(1));
            prompt::keep(prompt);
            let (reply, ms) = provider::timed(|| provider::call(&s, &prompt.text, &input.text, &schema(), left));
            duration_ms += ms;
            match reply {
                Ok(r) => {
                    usage = r.usage;
                    server_ms = r.server_ms;
                    if let Some(why) = r.refusal {
                        bail!(why);
                    }
                    let text = r.text.unwrap_or_default();
                    return parse_sections(&serde_json::from_str(&text).context("the answer is not JSON")?);
                }
                Err(e) if e.downcast_ref::<Transient>().is_some() && i + 1 < delays.len() => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        match last {
            Some(e) => Err(e.context(format!("no answer within {} s", deadline.as_secs()))),
            None => Err(anyhow!("no answer within {} s", deadline.as_secs())),
        }
    })();

    *progress = std::mem::take(progress).with(Phase::Writing);
    // Transcripts are read before the lock, which hooks wait for.
    let name = store::session_name(&data, key);
    let _g = state::global_lock()?;
    let mut n = store::read(&path)?;
    let mut data = n.data().unwrap_or_else(|| json!({"schema": SCHEMA}));
    let now_why = data["why"].as_str().map(String::from);
    // `force` redoes a summary, but never over a newer request.
    if n.get("result").unwrap_or_default() != result || now_why != why || data["requests"] != request {
        return Ok(SUPERSEDED.into());
    }
    let prev = data["summary"].clone();
    let prev_sections = prev["sections"].as_str().map(String::from);
    // What this request saw, used and took.
    let mut facts = serde_json::Map::new();
    if !turns.is_empty() {
        facts.insert("input".into(), input.record());
    }
    if !usage.is_null() {
        progress.input_tokens = usage["input"].as_u64();
        progress.output_tokens = usage["output"].as_u64();
        facts.insert("usage".into(), usage);
    }
    if attempts > 0 {
        progress.duration_ms = Some(duration_ms);
        facts.insert("duration_ms".into(), json!(duration_ms));
        facts.insert("attempts".into(), json!(attempts));
    }
    if let Some(ms) = server_ms {
        facts.insert("server_ms".into(), json!(ms));
    }
    facts.insert("at".into(), json!(state::now()));
    let message = match outcome {
        Ok(sec) => {
            for (k, v) in facts {
                summary[k.as_str()] = v;
            }
            let body = render(&sec, &tpl.headings);
            let current = n.sections();
            let ours = prev_sections.as_deref().is_some_and(|h| h == sha(&current));
            let message = if current.is_empty() || ours || force {
                n.set_sections(&body);
                summary["sections"] = json!(sha(&n.sections()));
                "done".to_string()
            } else {
                summary["sections"] = json!(prev_sections);
                "done; sections were edited by hand and kept".to_string()
            };
            let model_title = Some(sec.title.as_str()).filter(|t| !t.is_empty());
            store::apply_title(&mut n, &mut data, key, name.as_deref(), model_title);
            n.set_notice(None);
            summary["status"] = json!("done");
            summary["fingerprint"] = json!(fp);
            summary["transcript_bytes"] = json!(size);
            message
        }
        Err(e) => {
            let error = provider::short(&format!("{e:#}"));
            let transient = e.downcast_ref::<Transient>().is_some() || error.starts_with("no answer within");
            n.set_notice(Some(("warning", &store::failed_notice(key, &error))));
            // The record of the summary the note still shows is kept; the
            // failed request goes beside it.
            if ["fingerprint", "sections"].iter().any(|k| prev.get(k).is_some()) {
                summary = prev.clone();
            }
            for k in ["provider", "model", "effort", "headings"] {
                facts.insert(k.into(), attempted[k].clone());
            }
            facts.insert("prompt".into(), summary_prompt.clone());
            facts.insert("error".into(), json!(error));
            summary["status"] = json!("failed");
            summary["error"] = json!(error);
            summary["transient"] = json!(transient);
            summary["failed"] = Value::Object(facts);
            format!("failed: {e:#}")
        }
    };
    data["summary"] = summary;
    n.set_data(&data);
    store::write(&path, &n)?;
    Ok(message)
}

fn sha(s: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(s.trim().as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_sections_are_dropped() {
        let s = Sections {
            title: "хаб".into(),
            about: "Про сайт.".into(),
            decisions: vec!["Статический экспорт.".into(), " ".into()],
            agreements: vec![],
            open_questions: vec!["Домен?".into()],
        };
        let ru = ["О чём", "Решения", "Договорённости", "Открытые вопросы"].map(String::from);
        assert_eq!(
            render(&s, &ru),
            "## О чём\n\nПро сайт.\n\n## Решения\n\n- Статический экспорт.\n\n## Открытые вопросы\n\n- Домен?"
        );
        let en = Template::parse(crate::template::BUILTIN).unwrap().headings;
        assert!(render(&s, &en).starts_with("## About"));
    }

    #[test]
    fn schema_requires_every_field() {
        let v = schema();
        assert_eq!(v["required"].as_array().unwrap().len(), 5);
        assert!(parse_sections(&json!({"title": "", "about": ""})).is_err());
        let ok = sections_json();
        assert!(parse_sections(&ok).is_ok());
        for broken in [
            json!({"title": "t", "about": "a", "decisions": [], "agreements": []}),
            json!({"title": "t", "about": "a", "decisions": [1], "agreements": [], "open_questions": []}),
            json!({"title": "t", "about": "a", "decisions": [], "agreements": [], "open_questions": [], "extra": 1}),
            json!(["not", "an", "object"]),
        ] {
            let e = parse_sections(&broken).unwrap_err().to_string();
            assert!(e.contains(CONTRACT), "{e}");
        }
    }

    #[test]
    fn a_broken_prompt_makes_no_request() {
        use crate::testkit::{self, Canned};
        let _env = testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = testkit::config(dir.path());
        let key = testkit::note(
            &cfg,
            dir.path(),
            "bbbb0000-1111-2222-3333-444444444444",
            &[&testkit::turn("user", "Hi"), &testkit::turn("assistant", "Hello")],
        );
        store::mark(&cfg, &key, "success", None).unwrap();
        let d = cfg.memory_dir().join(prompt::DIR);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("Session summary.md"), "Write in {{language}}.").unwrap();
        let (base, seen) = testkit::serve(vec![Canned::ok(&testkit::openai_answer(&sections_json()), &[])]);
        testkit::base_url("openai", &base);
        let m = summarize(&cfg, &key, false).unwrap();
        assert!(m.contains("Session summary.md") && m.contains("{{language}}"), "{m}");
        assert!(seen.lock().unwrap().is_empty(), "no request with a broken prompt");
        let n = store::read(&store::note_path(&cfg, &key)).unwrap();
        assert!(n.notice().unwrap().contains("Session summary.md"));
        std::fs::write(
            d.join("Session summary.md"),
            "---\nuid: p\n---\nShort. Headings: {{headings}}.",
        )
        .unwrap();
        assert_eq!(summarize(&cfg, &key, false).unwrap(), "done");
        let sent: Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        assert_eq!(
            sent["instructions"],
            "Short. Headings: “About”, “Decisions”, “Agreements”, “Open questions”."
        );
        let p = &store::read(&store::note_path(&cfg, &key)).unwrap().data().unwrap()["summary"]["prompt"];
        assert_eq!(p["source"], format!("{}/Session summary.md", prompt::DIR));
        assert!(p["sha256"].as_str().unwrap().starts_with("sha256:"));
    }

    fn sections_json() -> Value {
        json!({"title": "Fake subject", "about": "A test.", "decisions": ["One."], "agreements": [], "open_questions": []})
    }

    #[test]
    fn a_summary_records_what_it_saw_used_and_cost() {
        use crate::testkit::{self, Canned};
        let _env = testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = testkit::config(dir.path());
        let key = testkit::note(
            &cfg,
            dir.path(),
            "11111111-2222-3333-4444-555555555555",
            &[
                &testkit::turn("user", "Fix the bug"),
                &testkit::turn("assistant", "Fixed it."),
            ],
        );
        store::mark(&cfg, &key, "success", None).unwrap();
        let (base, seen) = testkit::serve(vec![
            Canned::status(503),
            Canned::ok(
                &testkit::openai_answer(&sections_json()),
                &[("openai-processing-ms", "42")],
            ),
        ]);
        testkit::base_url("openai", &base);
        let mut s = cfg.clone();
        s.summary.retry_delays = vec![0, 0, 0];
        assert_eq!(summarize(&s, &key, false).unwrap(), "done");
        assert_eq!(seen.lock().unwrap().len(), 2);
        let n = store::read(&store::note_path(&cfg, &key)).unwrap();
        let d = n.data().unwrap();
        let sum = &d["summary"];
        assert_eq!(d["schema"], SCHEMA);
        assert_eq!(sum["status"], "done");
        assert_eq!(sum["attempts"], 2);
        assert_eq!(sum["server_ms"], 42);
        assert!(sum["duration_ms"].as_u64().is_some());
        assert_eq!(sum["usage"]["input"], 1200);
        assert_eq!(sum["usage"]["cached"], 200);
        assert_eq!(sum["usage"]["reasoning"], 120);
        assert_eq!(sum["input"]["turns"], 2);
        assert_eq!(sum["input"]["cut"], false);
        assert_eq!(sum["input"]["limit_bytes"], 800_000);
        assert_eq!(sum["input"]["extractor"], EXTRACTOR);
        assert_eq!(sum["prompt"]["contract"], CONTRACT);
        assert_eq!(sum["headings"][0], "About");
        assert!(sum["sections"].as_str().unwrap().starts_with("sha256:"));
        assert!(sum.get("sha256").is_none() && sum.get("source_bytes").is_none());
        assert_eq!(n.get("title").as_deref(), Some("Fake subject"));
        // The same request again: up to date, no call.
        assert_eq!(summarize(&s, &key, false).unwrap(), "up to date");
        // A new reason changes the request.
        store::mark(&cfg, &key, "failure", Some("tests not run")).unwrap();
        let (base, seen) = testkit::serve(vec![Canned::ok(
            &json!({"status": "completed", "output": [],
            "usage": {"input_tokens": 5, "output_tokens": 1}}),
            &[],
        )]);
        testkit::base_url("openai", &base);
        let m = summarize(&s, &key, false).unwrap();
        assert!(m.starts_with("failed"), "{m}");
        assert!(seen.lock().unwrap()[0].contains("tests not run"));
        let d = store::read(&store::note_path(&cfg, &key)).unwrap().data().unwrap();
        assert_eq!(d["summary"]["status"], "failed");
        assert_eq!(
            d["summary"]["failed"]["usage"]["input"], 5,
            "a failed answer still records its usage"
        );
        assert_eq!(
            d["summary"]["fingerprint"], sum["fingerprint"],
            "the record of the last summary stays"
        );
        assert_eq!(d["summary"]["usage"], sum["usage"]);
        assert_eq!(d["summary"]["transient"], false);
        assert!(
            pending(&cfg).is_empty(),
            "a failure another attempt cannot fix is not retried by itself"
        );
        assert_eq!(
            d["summary"]["sections"], sum["sections"],
            "the hash of the sections survives a failure"
        );
    }

    #[test]
    fn a_verdict_changed_meanwhile_is_summarized_again() {
        use crate::testkit::{self, Canned};
        let _env = testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = testkit::config(dir.path());
        let key = testkit::note(
            &cfg,
            dir.path(),
            "cccc0000-1111-2222-3333-444444444444",
            &[&testkit::turn("user", "Hi"), &testkit::turn("assistant", "Hello")],
        );
        store::mark(&cfg, &key, "success", None).unwrap();
        let (c2, k2) = (cfg.clone(), key.clone());
        let mut first = Canned::ok(&testkit::openai_answer(&sections_json()), &[]);
        first.meanwhile = Some(Box::new(move || {
            store::mark(&c2, &k2, "failure", Some("it broke")).unwrap()
        }));
        let (base, seen) = testkit::serve(vec![first, Canned::ok(&testkit::openai_answer(&sections_json()), &[])]);
        testkit::base_url("openai", &base);
        assert_eq!(summarize(&cfg, &key, false).unwrap(), "done");
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert!(seen[1].contains("Verdict of the human: failure. Why: it broke"));
        let d = store::read(&store::note_path(&cfg, &key)).unwrap().data().unwrap();
        assert_eq!(d["summary"]["status"], "done");
    }

    #[test]
    fn a_newer_request_with_the_same_verdict_is_not_consumed() {
        use crate::testkit::{self, Canned};
        let _env = testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = testkit::config(dir.path());
        let key = testkit::note(
            &cfg,
            dir.path(),
            "ffff0000-1111-2222-3333-444444444444",
            &[&testkit::turn("user", "Hi"), &testkit::turn("assistant", "Hello")],
        );
        store::mark(&cfg, &key, "success", None).unwrap();
        let (c2, k2) = (cfg.clone(), key.clone());
        let mut first = Canned::ok(&testkit::openai_answer(&sections_json()), &[]);
        // The session was resumed meanwhile and its verdict kept.
        first.meanwhile = Some(Box::new(move || store::request_summary(&c2, &k2).unwrap()));
        let (base, seen) = testkit::serve(vec![first, Canned::ok(&testkit::openai_answer(&sections_json()), &[])]);
        testkit::base_url("openai", &base);
        assert_eq!(summarize(&cfg, &key, false).unwrap(), "done");
        assert_eq!(seen.lock().unwrap().len(), 2, "the newer request was answered too");
    }

    #[test]
    fn force_never_writes_over_a_newer_request_even_after_wip() {
        use crate::testkit::{self, Canned};
        let _env = testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let cfg = testkit::config(dir.path());
        let key = testkit::note(
            &cfg,
            dir.path(),
            "abab0000-1111-2222-3333-444444444444",
            &[&testkit::turn("user", "Hi"), &testkit::turn("assistant", "Hello")],
        );
        store::mark(&cfg, &key, "success", None).unwrap();
        let (c2, k2) = (cfg.clone(), key.clone());
        let mut first = Canned::ok(&testkit::openai_answer(&sections_json()), &[]);
        // wip cancels the request, then the same verdict asks again.
        first.meanwhile = Some(Box::new(move || {
            store::mark(&c2, &k2, "wip", None).unwrap();
            store::mark(&c2, &k2, "success", None).unwrap();
        }));
        let (base, seen) = testkit::serve(vec![first, Canned::ok(&testkit::openai_answer(&sections_json()), &[])]);
        testkit::base_url("openai", &base);
        assert_eq!(summarize(&cfg, &key, true).unwrap(), "done");
        assert_eq!(
            seen.lock().unwrap().len(),
            2,
            "the forced run answered the newer request too"
        );
        let d = store::read(&store::note_path(&cfg, &key)).unwrap().data().unwrap();
        assert_eq!(d["requests"], 2);
    }
}
