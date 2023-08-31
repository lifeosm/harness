//! Test helpers: a Logbook in a temporary folder and a fake provider.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde_json::Value;

use crate::config::Config;
use crate::state::{Role, Session};
use crate::store;

static ENV: OnceLock<tempfile::TempDir> = OnceLock::new();
static SERIAL: Mutex<()> = Mutex::new(());

/// Serializes the tests that use the environment and sets it once: a state
/// directory of their own and fake keys.
pub fn env() -> MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = ENV.get_or_init(|| tempfile::tempdir().unwrap());
    // SAFETY: tests that read these variables hold SERIAL; std guards the
    // environment with its own lock.
    unsafe {
        std::env::set_var("HARNESS_STATE", dir.path().join("state"));
        std::env::set_var("HARNESS_OPENAI_API_KEY", "test-openai");
        std::env::set_var("HARNESS_ANTHROPIC_API_KEY", "test-anthropic");
    }
    guard
}

/// A Logbook in `dir` with the built-in template.
pub fn config(dir: &Path) -> Config {
    Config {
        memory: dir.join("Logbook").display().to_string(),
        ..Config::default()
    }
}

/// A note of a Claude session whose transcript has these lines.
pub fn note(cfg: &Config, dir: &Path, id: &str, lines: &[&str]) -> String {
    let t = dir.join(format!("{id}.jsonl"));
    std::fs::write(&t, lines.join("\n") + "\n").unwrap();
    let key = store::key("claude", id);
    let s = Session {
        key: key.clone(),
        agent: "claude".into(),
        id: id.into(),
        role: Role::Root,
        root: None,
        token: None,
        started_at: "2026-11-29T10:00:00+03:00".into(),
        cwd: "~/x".into(),
        project: "@X".into(),
        head: None,
        model: None,
        transcript: Some(t.display().to_string()),
        rules: Value::Null,
        threads: vec![],
        pid: None,
    };
    store::create(cfg, &s).unwrap();
    key
}

/// A user and an assistant turn of a Claude transcript.
pub fn turn(role: &str, text: &str) -> String {
    let content = serde_json::to_string(text).unwrap();
    if role == "user" {
        format!(r#"{{"type":"user","message":{{"role":"user","content":{content}}}}}"#)
    } else {
        format!(
            r#"{{"type":"assistant","message":{{"model":"claude-opus-5-5","content":[{{"type":"text","text":{content}}}]}}}}"#
        )
    }
}

/// One canned HTTP response.
pub struct Canned {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// Runs after the request is read and before the answer: the world
    /// changing while the model writes.
    pub meanwhile: Option<Box<dyn FnOnce() + Send>>,
}

impl Canned {
    pub fn ok(body: &Value, headers: &[(&str, &str)]) -> Canned {
        Canned {
            status: 200,
            headers: headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            body: body.to_string(),
            meanwhile: None,
        }
    }

    pub fn status(status: u16) -> Canned {
        Canned {
            status,
            headers: vec![],
            body: "{}".into(),
            meanwhile: None,
        }
    }
}

/// Serves the responses in order on a local port; returns the base URL and
/// the bodies of the requests it received.
pub fn serve(responses: Vec<Canned>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for r in responses {
            let Ok((stream, _)) = listener.accept() else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some((k, v)) = line.split_once(':')
                    && k.eq_ignore_ascii_case("content-length")
                {
                    len = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; len];
            let _ = reader.read_exact(&mut body);
            log.lock().unwrap().push(String::from_utf8_lossy(&body).to_string());
            if let Some(f) = r.meanwhile {
                f();
            }
            let mut out = stream;
            let mut head = format!(
                "HTTP/1.1 {} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n",
                r.status,
                r.body.len()
            );
            for (k, v) in &r.headers {
                head.push_str(&format!("{k}: {v}\r\n"));
            }
            head.push_str("\r\n");
            let _ = out.write_all(head.as_bytes());
            let _ = out.write_all(r.body.as_bytes());
        }
    });
    (base, seen)
}

/// Points the provider of `provider` at `base`.
pub fn base_url(provider: &str, base: &str) {
    let name = format!("HARNESS_{}_BASE_URL", provider.to_uppercase());
    // SAFETY: called under `env()`.
    unsafe { std::env::set_var(name, base) };
}

/// An OpenAI Responses answer with these sections.
pub fn openai_answer(sections: &Value) -> Value {
    serde_json::json!({
        "status": "completed",
        "output": [{"type": "message", "content": [{"type": "output_text", "text": sections.to_string()}]}],
        "usage": {"input_tokens": 1200, "input_tokens_details": {"cached_tokens": 200, "cache_write_tokens": 0},
                  "output_tokens": 300, "output_tokens_details": {"reasoning_tokens": 120}, "total_tokens": 1500}
    })
}
