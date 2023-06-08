//! Reading transcripts of Claude Code and Codex. harness never writes them.

use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Facts {
    pub cli: Option<String>,
    pub model: Option<String>,
}

fn lines(path: &Path) -> impl Iterator<Item = Value> {
    let file = std::fs::File::open(path).ok();
    file.into_iter()
        .flat_map(|f| BufReader::new(f).lines())
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
}

/// The CLI version and the last model used, as the transcript records them.
pub fn facts(agent: &str, path: &Path) -> Facts {
    let mut f = Facts::default();
    for v in lines(path) {
        if agent == "codex" {
            let p = &v["payload"];
            match v["type"].as_str() {
                Some("session_meta") => {
                    if let Some(c) = p["cli_version"].as_str() {
                        f.cli = Some(c.to_string());
                    }
                }
                Some("turn_context") => {
                    if let Some(m) = p["model"].as_str() {
                        f.model = Some(m.to_string());
                    }
                }
                _ => {}
            }
        } else {
            if f.cli.is_none()
                && let Some(c) = v["version"].as_str()
            {
                f.cli = Some(c.to_string());
            }
            if v["type"] == "assistant"
                && let Some(m) = v["message"]["model"].as_str()
                && !m.starts_with('<')
            {
                f.model = Some(m.to_string());
            }
        }
    }
    f
}

/// The words of the human and the agent, without tool calls and their output.
pub fn dialogue(agent: &str, path: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for v in lines(path) {
        if agent == "codex" {
            let p = &v["payload"];
            if v["type"] != "response_item" || p["type"] != "message" {
                continue;
            }
            let role = p["role"].as_str().unwrap_or("");
            if role != "user" && role != "assistant" {
                continue;
            }
            let kinds = &p["internal_chat_message_metadata_passthrough"]["content_item_kinds"];
            let items = p["content"].as_array().cloned().unwrap_or_default();
            for (i, c) in items.iter().enumerate() {
                let Some(text) = c["text"].as_str() else { continue };
                if role == "user" {
                    let kind = kinds.get(i).and_then(Value::as_str);
                    let human = match kind {
                        Some(k) => k == "user.text",
                        None => !text.starts_with('<') && !text.starts_with("# AGENTS.md"),
                    };
                    if !human {
                        continue;
                    }
                }
                push(&mut out, role, text);
            }
        } else {
            let kind = v["type"].as_str().unwrap_or("");
            if (kind != "user" && kind != "assistant") || v["isSidechain"] == true || v["isMeta"] == true {
                continue;
            }
            match &v["message"]["content"] {
                Value::String(s) if kind == "user" => push(&mut out, "user", &clean_user(s)),
                Value::Array(blocks) => {
                    for b in blocks {
                        if b["type"] == "text"
                            && let Some(t) = b["text"].as_str()
                        {
                            let t = if kind == "user" { clean_user(t) } else { t.to_string() };
                            push(&mut out, kind, &t);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn push(out: &mut Vec<(String, String)>, role: &str, text: &str) {
    let t = text.trim();
    if !t.is_empty() {
        out.push((role.to_string(), t.to_string()));
    }
}

/// Drops what the agent added to a user turn; keeps slash commands short.
fn clean_user(s: &str) -> String {
    let mut s = s.to_string();
    for tag in [
        "system-reminder",
        "local-command-stdout",
        "local-command-caveat",
        "local-command-stderr",
    ] {
        s = strip_tag(&s, tag);
    }
    if let Some(name) = inner(&s, "command-name") {
        let args = inner(&s, "command-args").unwrap_or_default();
        return format!("{name} {args}").trim().to_string();
    }
    s
}

fn inner(s: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let a = s.find(&open)? + open.len();
    let b = s[a..].find(&close)? + a;
    Some(s[a..b].trim().to_string())
}

fn strip_tag(s: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find(&open) {
        out.push_str(&rest[..a]);
        match rest[a..].find(&close) {
            Some(b) => rest = &rest[a + b + close.len()..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The dialogue as text, cut in the middle when it is longer than `limit`.
pub fn as_text(turns: &[(String, String)], limit: usize) -> String {
    let mut s = String::new();
    for (role, text) in turns {
        s.push_str(&format!("[{role}]\n{text}\n\n"));
    }
    if s.len() <= limit {
        return s;
    }
    let head = limit / 5;
    let tail = limit - head;
    let a = floor_char(&s, head);
    let b = ceil_char(&s, s.len() - tail);
    format!("{}\n[… {} characters skipped …]\n\n{}", &s[..a], b - a, &s[b..])
}

fn floor_char(s: &str, mut i: usize) -> usize {
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn ceil_char(s: &str, mut i: usize) -> usize {
    while !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn claude_dialogue_skips_tools_and_reminders() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        for l in [
            r#"{"type":"user","version":"2.1.332","message":{"role":"user","content":"Привет <system-reminder>secret</system-reminder>"}}"#,
            r#"{"type":"assistant","message":{"model":"claude-opus-5-5","content":[{"type":"thinking","thinking":"x"},{"type":"text","text":"Ответ"},{"type":"tool_use","name":"Bash"}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"out"}]}}"#,
            r#"{"type":"user","isMeta":true,"message":{"content":"meta"}}"#,
            r#"{"type":"user","message":{"content":"<command-name>/goal</command-name><command-args>do it</command-args>"}}"#,
        ] {
            writeln!(f, "{l}").unwrap();
        }
        let d = dialogue("claude", f.path());
        assert_eq!(
            d,
            vec![
                ("user".into(), "Привет".into()),
                ("assistant".into(), "Ответ".into()),
                ("user".into(), "/goal do it".into())
            ]
        );
        let facts = facts("claude", f.path());
        assert_eq!(facts.cli.as_deref(), Some("2.1.332"));
        assert_eq!(facts.model.as_deref(), Some("claude-opus-5-5"));
    }

    #[test]
    fn codex_dialogue_keeps_only_human_text() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        for l in [
            r#"{"type":"session_meta","payload":{"cli_version":"0.172.0"}}"#,
            r#"{"type":"turn_context","payload":{"model":"gpt-6.2-astra"}}"#,
            r#"{"type":"response_item","payload":{"type":"message","role":"developer","content":[{"type":"input_text","text":"sys"}]}}"#,
            r##"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md x"},{"type":"input_text","text":"<environment_context/>"}],"internal_chat_message_metadata_passthrough":{"content_item_kinds":["agents_md.instructions","environments.environment_context"]}}}"##,
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Сделай"}],"internal_chat_message_metadata_passthrough":{"content_item_kinds":["user.text"]}}}"#,
            r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Готово"}]}}"#,
        ] {
            writeln!(f, "{l}").unwrap();
        }
        let d = dialogue("codex", f.path());
        assert_eq!(
            d,
            vec![("user".into(), "Сделай".into()), ("assistant".into(), "Готово".into())]
        );
        let facts = facts("codex", f.path());
        assert_eq!(facts.cli.as_deref(), Some("0.172.0"));
        assert_eq!(facts.model.as_deref(), Some("gpt-6.2-astra"));
    }

    #[test]
    fn long_text_is_cut_in_the_middle() {
        let turns = vec![("user".to_string(), "я".repeat(1000))];
        let t = as_text(&turns, 500);
        assert!(t.contains("characters skipped"));
        assert!(t.len() < 700);
    }
}
