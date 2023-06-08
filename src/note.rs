//! A session note: five frontmatter fields, an H1, the summary sections and
//! the data block. harness edits only what it owns and keeps the rest.

use serde_json::Value;

pub const SCHEMA: &str = "harness/session@1";
const FENCE: &str = "```json";

#[derive(Debug, Clone)]
pub struct Note {
    front: Vec<String>,
    body: String,
}

impl Note {
    pub fn new(fields: &[(&str, Option<&str>)], h1: &str, data: &Value, footnote: Option<&str>) -> Note {
        let front = fields.iter().map(|(k, v)| fm_line(k, *v)).collect();
        let mut body = format!("\n# {h1}\n\n{}", data_block(data));
        if let Some(f) = footnote {
            body.push_str(&format!("\n{f}\n"));
        }
        Note { front, body }
    }

    pub fn parse(text: &str) -> Note {
        let mut lines = text.split_inclusive('\n');
        let mut front = Vec::new();
        let first = lines.clone().next().unwrap_or("");
        if first.trim_end() == "---" {
            lines.next();
            let mut closed = false;
            let mut consumed = first.len();
            for line in lines.by_ref() {
                consumed += line.len();
                if line.trim_end() == "---" {
                    closed = true;
                    break;
                }
                front.push(line.trim_end_matches(['\n', '\r']).to_string());
            }
            if closed {
                let body = text.get(consumed.min(text.len())..).unwrap_or("").to_string();
                return Note { front, body };
            }
            front.clear();
        }
        Note {
            front,
            body: text.to_string(),
        }
    }

    pub fn render(&self) -> String {
        let mut s = String::from("---\n");
        for l in &self.front {
            s.push_str(l);
            s.push('\n');
        }
        s.push_str("---\n");
        s.push_str(&self.body);
        if !s.ends_with('\n') {
            s.push('\n');
        }
        s
    }

    /// The value of a top-level frontmatter key; `None` when empty.
    pub fn get(&self, key: &str) -> Option<String> {
        self.front.iter().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k == key { unquote(v.trim()) } else { None }
        })
    }

    pub fn set(&mut self, key: &str, value: Option<&str>) {
        let line = fm_line(key, value);
        match self
            .front
            .iter()
            .position(|l| l.split_once(':').is_some_and(|(k, _)| k == key))
        {
            Some(i) => self.front[i] = line,
            None => self.front.push(line),
        }
    }

    /// The data block, if the note has one.
    pub fn data(&self) -> Option<Value> {
        self.data_span().map(|(_, _, v)| v)
    }

    /// Replaces the data block, or appends one.
    pub fn set_data(&mut self, data: &Value) {
        let block = data_block(data);
        match self.data_span() {
            Some((start, end, _)) => self.body.replace_range(start..end, block.trim_end()),
            None => {
                if !self.body.ends_with("\n\n") {
                    self.body
                        .push_str(if self.body.ends_with('\n') { "\n" } else { "\n\n" });
                }
                self.body.push_str(&block);
            }
        }
    }

    /// Byte span of the data block, from its fence to its closing fence.
    fn data_span(&self) -> Option<(usize, usize, Value)> {
        let mut found = None;
        let mut offset = 0;
        let lines: Vec<&str> = self.body.split_inclusive('\n').collect();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            if line.trim_end() == FENCE {
                let start = offset;
                let mut json = String::new();
                let mut off = offset + line.len();
                let mut j = i + 1;
                while j < lines.len() && lines[j].trim_end() != "```" {
                    json.push_str(lines[j]);
                    off += lines[j].len();
                    j += 1;
                }
                if j < lines.len() {
                    let end = off + lines[j].trim_end_matches(['\n', '\r']).len();
                    if let Ok(v) = serde_json::from_str::<Value>(&json) {
                        let ours = v
                            .get("schema")
                            .and_then(Value::as_str)
                            .is_some_and(|s| s.starts_with("harness/session@"));
                        if ours {
                            found = Some((start, end, v));
                        }
                    }
                    for l in &lines[i..=j] {
                        offset += l.len();
                    }
                    i = j + 1;
                    continue;
                }
            }
            offset += line.len();
            i += 1;
        }
        found
    }

    /// The first H1 of the body.
    pub fn h1(&self) -> Option<String> {
        self.body
            .lines()
            .find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
    }

    pub fn set_h1(&mut self, title: &str) {
        let mut off = 0;
        for line in self.body.split_inclusive('\n') {
            if line.starts_with("# ") {
                let end = off + line.trim_end_matches(['\n', '\r']).len();
                self.body.replace_range(off..end, &format!("# {title}"));
                return;
            }
            off += line.len();
        }
    }

    /// The text between the H1 and the data block: the summary sections.
    pub fn sections(&self) -> String {
        let (a, b) = self.sections_span();
        self.body[a..b].trim().to_string()
    }

    pub fn set_sections(&mut self, text: &str) {
        let (a, b) = self.sections_span();
        let text = text.trim();
        let new = if text.is_empty() {
            "\n\n".to_string()
        } else {
            format!("\n\n{text}\n\n")
        };
        self.body.replace_range(a..b, &new);
    }

    fn sections_span(&self) -> (usize, usize) {
        let end = self.data_span().map(|(s, _, _)| s).unwrap_or(self.body.len());
        let mut off = 0;
        let mut start = 0;
        for line in self.body.split_inclusive('\n') {
            if off >= end {
                break;
            }
            if line.starts_with("# ") {
                start = off + line.trim_end_matches(['\n', '\r']).len();
                break;
            }
            off += line.len();
        }
        (start.min(end), end)
    }
}

fn data_block(data: &Value) -> String {
    format!(
        "{FENCE}\n{}\n```\n",
        serde_json::to_string_pretty(data).unwrap_or_default()
    )
}

fn fm_line(key: &str, value: Option<&str>) -> String {
    match value {
        None | Some("") => format!("{key}:"),
        Some(v) => format!("{key}: {}", quote(v)),
    }
}

/// A YAML scalar: plain when safe, JSON-quoted otherwise.
fn quote(v: &str) -> String {
    let special = v.starts_with([
        '@', '"', '\'', '[', ']', '{', '}', '*', '&', '!', '|', '>', '%', '`', '#', '-', '?', ',', ' ',
    ]) || v.ends_with(' ')
        || v.contains(": ")
        || v.contains(" #")
        || v.contains('\n')
        || matches!(
            v.to_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "null" | "~"
        )
        || v.parse::<f64>().is_ok();
    if special {
        serde_json::to_string(v).unwrap_or_default()
    } else {
        v.to_string()
    }
}

fn unquote(v: &str) -> Option<String> {
    if v.is_empty() || v == "~" || v == "null" {
        return None;
    }
    if v.starts_with('"') {
        return serde_json::from_str::<String>(v)
            .ok()
            .or_else(|| Some(v.trim_matches('"').to_string()));
    }
    if let Some(inner) = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return Some(inner.replace("''", "'"));
    }
    Some(v.to_string())
}

/// Adds a thread to `data.threads` unless one with the same `ref` is there.
pub fn add_thread(data: &mut Value, thread: &Value) -> bool {
    let Some(obj) = data.as_object_mut() else { return false };
    let threads = obj.entry("threads").or_insert_with(|| Value::Array(vec![]));
    let Some(list) = threads.as_array_mut() else {
        return false;
    };
    let r = thread.get("ref");
    if list.iter().any(|t| t.get("ref") == r) {
        return false;
    }
    list.push(thread.clone());
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Note {
        Note::new(
            &[
                ("uid", Some("u-1")),
                ("title", None),
                ("project", Some("@Development://harness")),
                ("session", Some("claude-abc")),
                ("result", Some("wip")),
            ],
            "claude abc",
            &json!({"schema": SCHEMA, "agent": "claude", "threads": []}),
            Some("[^template]: [[Session v1]]"),
        )
    }

    #[test]
    fn render_parse_round_trip() {
        let text = sample().render();
        assert!(text.starts_with("---\nuid: u-1\ntitle:\nproject: \"@Development://harness\"\n"));
        let n = Note::parse(&text);
        assert_eq!(n.get("project").as_deref(), Some("@Development://harness"));
        assert_eq!(n.get("title"), None);
        assert_eq!(n.h1().as_deref(), Some("claude abc"));
        assert_eq!(n.data().unwrap()["agent"], "claude");
        assert_eq!(n.render(), text);
    }

    #[test]
    fn edits_keep_human_text() {
        let mut text = sample().render();
        text = text.replace("title:", "title: хаб go.octolab.org");
        text = text.replace("result: wip", "result: wip\naliases:\n  - x");
        text.push_str("\nMy own line after the block.\n");
        let mut n = Note::parse(&text);
        assert_eq!(n.get("title").as_deref(), Some("хаб go.octolab.org"));
        let mut d = n.data().unwrap();
        assert!(add_thread(&mut d, &json!({"ref": "codex-1", "kind": "session"})));
        assert!(!add_thread(&mut d, &json!({"ref": "codex-1", "kind": "session"})));
        n.set_data(&d);
        n.set("result", Some("success"));
        n.set_sections("## О чём\n\nО сайте.");
        let out = n.render();
        assert!(out.contains("aliases:\n  - x\n"));
        assert!(out.contains("My own line after the block."));
        assert!(out.contains("# claude abc\n\n## О чём\n\nО сайте.\n\n```json\n"));
        let n2 = Note::parse(&out);
        assert_eq!(n2.get("result").as_deref(), Some("success"));
        assert_eq!(n2.data().unwrap()["threads"][0]["ref"], "codex-1");
        assert_eq!(n2.sections(), "## О чём\n\nО сайте.");
    }

    #[test]
    fn foreign_json_blocks_are_not_ours() {
        let mut n = sample();
        let mut text = n.render();
        text = text.replace("# claude abc\n", "# claude abc\n\n```json\n{\"a\": 1}\n```\n");
        n = Note::parse(&text);
        assert_eq!(n.data().unwrap()["agent"], "claude");
        assert!(n.sections().contains("\"a\": 1"));
    }

    #[test]
    fn quoting() {
        assert_eq!(quote("plain title"), "plain title");
        assert_eq!(quote("@Mindset"), "\"@Mindset\"");
        assert_eq!(quote("a: b"), "\"a: b\"");
        assert_eq!(quote("2026"), "\"2026\"");
        assert_eq!(unquote("'it''s'").as_deref(), Some("it's"));
    }
}
