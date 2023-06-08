//! The summary of a marked session: a title and four sections, written by
//! one model through its API. The verdict stays the human's.

use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::config::{Config, Summary};
use crate::keys;
use crate::note::SCHEMA;
use crate::paths;
use crate::state;
use crate::store;
use crate::template::Template;
use crate::transcript;

pub const PROMPT_VERSION: &str = "summary@1";
const LIMIT: usize = 300_000;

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

/// The instructions for the model. The headings set the language.
pub fn instructions(headings: &[String; 4]) -> String {
    let names = headings.iter().map(|h| format!("“{h}”")).collect::<Vec<_>>().join(", ");
    format!(
        "You summarize one working session between a human and a coding agent \
         (Claude Code or Codex) for the human's personal knowledge base. \
         The note shows the fields under the headings {names}: write every field \
         in the language of these headings. Use only facts from the transcript; \
         do not guess.\n\
         - title: a very short, dense name of the subject, 2 to 5 words, no verbs, \
         for example “go.octolab.org hub”, not “fixing the issues with the \
         go.octolab.org site”.\n\
         - about: one to three sentences: what the session was about and where it ended.\n\
         - decisions: decisions taken in the session, each with its reason in a few words. \
         Empty if none.\n\
         - agreements: agreements between the human and the agent on how to work: \
         conventions, constraints, who does what. Empty if none.\n\
         - open_questions: questions left open and steps that still need a decision. \
         Empty if none.\n\
         Each list item is one sentence. No preamble, no markdown inside the fields. \
         The verdict of the human comes before the transcript: use it to find open \
         questions, but do not restate it."
    )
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

fn parse_sections(v: &Value) -> Result<Sections> {
    let list = |k: &str| -> Vec<String> {
        v[k].as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default()
    };
    let s = Sections {
        title: v["title"].as_str().unwrap_or("").trim().to_string(),
        about: v["about"].as_str().unwrap_or("").to_string(),
        decisions: list("decisions"),
        agreements: list("agreements"),
        open_questions: list("open_questions"),
    };
    if s.title.is_empty() && s.about.is_empty() {
        bail!("the model returned an empty summary");
    }
    Ok(s)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(900)))
        .build()
        .into()
}

/// An error worth another attempt: the network, a rate limit, a server fault.
#[derive(Debug)]
struct Transient(String);

impl std::fmt::Display for Transient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Transient {}

fn post(url: &str, headers: &[(&str, String)], body: &Value) -> Result<Value> {
    let mut req = agent().post(url).content_type("application/json");
    for (k, v) in headers {
        req = req.header(*k, v);
    }
    let mut resp = match req.send(body.to_string()) {
        Ok(r) => r,
        Err(e) => return Err(Transient(format!("request to {url}: {e}")).into()),
    };
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    if status == 429 || status >= 500 {
        return Err(Transient(format!("{url}: HTTP {status}: {}", short(&text))).into());
    }
    if status >= 400 {
        bail!("{url}: HTTP {status}: {}", short(&text));
    }
    serde_json::from_str(&text).with_context(|| format!("{url}: not JSON"))
}

fn short(s: &str) -> String {
    s.chars().take(300).collect()
}

fn openai(cfg: &Summary, prompt: &str, text: &str) -> Result<Sections> {
    let key = keys::get("openai")?;
    let base = std::env::var("HARNESS_OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com/v1".into());
    let body = json!({
        "model": cfg.model(),
        "store": false,
        "reasoning": {"effort": cfg.effort},
        "instructions": prompt,
        "input": text,
        "text": {"format": {"type": "json_schema", "name": "session_summary", "strict": true, "schema": schema()}},
    });
    let v = post(
        &format!("{base}/responses"),
        &[("Authorization", format!("Bearer {key}"))],
        &body,
    )?;
    if v["status"].as_str().is_some_and(|s| s != "completed") {
        bail!("OpenAI response is {}: {}", v["status"], v["incomplete_details"]);
    }
    let out = v["output"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["type"] == "message")
        .flat_map(|o| o["content"].as_array().cloned().unwrap_or_default())
        .find_map(|c| {
            (c["type"] == "output_text")
                .then(|| c["text"].as_str().map(String::from))
                .flatten()
        })
        .ok_or_else(|| anyhow!("OpenAI response has no text"))?;
    parse_sections(&serde_json::from_str(&out).context("OpenAI text is not JSON")?)
}

fn anthropic(cfg: &Summary, prompt: &str, text: &str) -> Result<Sections> {
    let key = keys::get("anthropic")?;
    let base = std::env::var("HARNESS_ANTHROPIC_BASE_URL").unwrap_or_else(|_| "https://api.anthropic.com/v1".into());
    let body = json!({
        "model": cfg.model(),
        "max_tokens": 8192,
        "system": prompt,
        "messages": [{"role": "user", "content": text}],
        "output_config": {"format": {"type": "json_schema", "schema": schema()}},
    });
    let v = post(
        &format!("{base}/messages"),
        &[("x-api-key", key), ("anthropic-version", "2023-06-01".into())],
        &body,
    )?;
    if v["stop_reason"] == "max_tokens" {
        bail!("Anthropic summary was cut at max_tokens");
    }
    let out = v["content"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|c| {
            (c["type"] == "text")
                .then(|| c["text"].as_str().map(String::from))
                .flatten()
        })
        .ok_or_else(|| anyhow!("Anthropic response has no text"))?;
    parse_sections(&serde_json::from_str(&out).context("Anthropic text is not JSON")?)
}

fn call(cfg: &Summary, prompt: &str, text: &str) -> Result<Sections> {
    match cfg.provider.as_str() {
        "openai" => openai(cfg, prompt, text),
        "anthropic" => anthropic(cfg, prompt, text),
        p => bail!("unknown summary provider {p}"),
    }
}

/// Starts `harness summarize --pending` detached from the terminal.
pub fn spawn_background(keys: &[String]) {
    let Ok(exe) = std::env::current_exe() else { return };
    let log = paths::state_dir().join("harness.log");
    let _ = std::fs::create_dir_all(paths::state_dir());
    let out = std::fs::OpenOptions::new().create(true).append(true).open(&log);
    let mut cmd = Command::new(exe);
    cmd.arg("summarize").arg("--pending").args(keys).stdin(Stdio::null());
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
    // SAFETY: setsid is async-signal-safe; the child leaves the terminal's session.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    if let Err(e) = cmd.spawn() {
        state::log(&format!("summarize: cannot start: {e}"));
    }
}

/// Notes marked success or failure whose summary is missing or failed.
pub fn pending(cfg: &Config) -> Vec<String> {
    store::list(cfg)
        .into_iter()
        .filter(|(_, n)| matches!(n.get("result").as_deref(), Some("success" | "failure")))
        .filter(|(_, n)| {
            let s = n.data().map(|d| d["summary"].clone()).unwrap_or(Value::Null);
            s.is_null() || s["status"] == "failed" || s["status"] == "pending"
        })
        .map(|(k, _)| k)
        .collect()
}

/// Summarizes one session. `force` redoes a finished summary.
pub fn summarize(cfg: &Config, key: &str, force: bool) -> Result<String> {
    let Some(_busy) = state::try_lock(&format!("summary-{key}")) else {
        return Ok("already running".into());
    };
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
    if !force && prev["status"] == "done" && prev["source_bytes"].as_u64() == size {
        return Ok("up to date".into());
    }
    let s = cfg.summary.clone();
    let tpl = Template::load(&cfg.memory_dir());
    let prompt = instructions(&tpl.headings);
    let meta = json!({
        "provider": s.provider,
        "model": s.model(),
        "effort": if s.provider == "openai" { json!(s.effort) } else { Value::Null },
        "prompt": PROMPT_VERSION,
        "template": tpl.name(),
    });

    let outcome = (|| -> Result<Sections> {
        let t = transcript
            .as_ref()
            .ok_or_else(|| anyhow!("the session has no transcript"))?;
        if !t.exists() {
            bail!("transcript {} is gone", paths::abbrev(t));
        }
        let turns = transcript::dialogue(&agent, t);
        if turns.is_empty() {
            bail!("the transcript has no dialogue");
        }
        let mut text = format!("Verdict of the human: {result}.");
        if let Some(why) = data["why"].as_str() {
            text.push_str(&format!(" Why: {why}"));
        }
        text.push_str("\n\nTranscript:\n\n");
        text.push_str(&transcript::as_text(&turns, LIMIT));
        let delays = [0u64, 10, 60];
        let mut last = None;
        for (i, d) in delays.iter().enumerate() {
            std::thread::sleep(Duration::from_secs(*d));
            match call(&s, &prompt, &text) {
                Ok(v) => return Ok(v),
                Err(e) if e.downcast_ref::<Transient>().is_some() && i + 1 < delays.len() => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        Err(last.unwrap_or_else(|| anyhow!("no attempt made")))
    })();

    let _g = state::global_lock()?;
    let mut n = store::read(&path)?;
    let mut data = n.data().unwrap_or_else(|| json!({"schema": SCHEMA}));
    let mut summary = meta;
    summary["at"] = json!(state::now());
    let message = match outcome {
        Ok(sec) => {
            let body = render(&sec, &tpl.headings);
            let current = n.sections();
            let ours = prev["sha256"].as_str().is_some_and(|h| h == sha(&current));
            let message = if current.is_empty() || ours || force {
                n.set_sections(&body);
                summary["sha256"] = json!(sha(&n.sections()));
                "done".to_string()
            } else {
                summary["sha256"] = prev["sha256"].clone();
                "done; sections were edited by hand and kept".to_string()
            };
            if n.get("title").is_none() && !sec.title.is_empty() {
                n.set("title", Some(&sec.title));
                if n.h1().as_deref() == Some(store::placeholder_title(key).as_str()) {
                    n.set_h1(&sec.title);
                }
            }
            summary["status"] = json!("done");
            summary["source_bytes"] = json!(size);
            message
        }
        Err(e) => {
            summary["status"] = json!("failed");
            summary["error"] = json!(short(&format!("{e:#}")));
            if prev["status"] == "done" {
                summary["sha256"] = prev["sha256"].clone();
            }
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
    }
}
