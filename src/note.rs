//! A session note: six frontmatter fields, an H1, the summary sections and
//! the data block. harness edits only what it owns and keeps the rest.

use serde_json::Value;

pub const SCHEMA: &str = "harness/session@1";
const FENCE: &str = "```json";
/// What follows the callout type in harness's notice: `> [!info] harness: …`.
const NOTICE: &str = "] harness: ";

fn is_notice(line: &str) -> bool {
    line.starts_with("> [!")
        && line
            .split_once(NOTICE)
            .is_some_and(|(kind, _)| kind.len() > 4 && kind[4..].chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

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

    /// Sets a key to a string always double-quoted, so YAML, Obsidian and
    /// Dataview read it as text: `"0.1"` would otherwise be a number.
    pub fn set_text(&mut self, key: &str, value: &str) {
        let line = format!("{key}: {}", serde_json::to_string(value).unwrap_or_default());
        self.put(key, line);
    }

    pub fn set(&mut self, key: &str, value: Option<&str>) {
        self.put(key, fm_line(key, value));
    }

    fn put(&mut self, key: &str, line: String) {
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
        let (h1, end) = self.after_h1();
        let start = self.notice_span().map(|(_, b)| b).unwrap_or(h1);
        (start.min(end), end)
    }

    /// The end of the H1 line and the start of the data block.
    fn after_h1(&self) -> (usize, usize) {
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

    /// The span of harness's notice: the first line after the H1, if it is
    /// `> [!kind] harness: …`, from the end of the H1 to the end of the line.
    fn notice_span(&self) -> Option<(usize, usize)> {
        let (h1, end) = self.after_h1();
        let rest = &self.body[h1..end];
        let lead = rest.len() - rest.trim_start_matches(['\n', '\r']).len();
        let line = rest[lead..].split('\n').next().unwrap_or("");
        is_notice(line).then(|| (h1, h1 + lead + line.trim_end_matches('\r').len()))
    }

    /// harness's notice under the H1, without its callout marker.
    pub fn notice(&self) -> Option<String> {
        let (a, b) = self.notice_span()?;
        let line = self.body[a..b].trim();
        Some(line.split_once(NOTICE).map(|(_, t)| t.to_string()).unwrap_or_default())
    }

    /// Puts a notice under the H1, `kind` being a callout type such as
    /// `info` or `warning`; `None` removes it. Not part of the sections.
    pub fn set_notice(&mut self, notice: Option<(&str, &str)>) {
        let line = notice.map(|(kind, text)| format!("> [!{kind}{NOTICE}{}", text.replace('\n', " ")));
        match (self.notice_span(), line) {
            (Some((a, b)), Some(l)) => self.body.replace_range(a..b, &format!("\n\n{l}")),
            (Some((a, b)), None) => self.body.replace_range(a..b, ""),
            (None, Some(l)) => {
                let (h1, _) = self.after_h1();
                if self.body[..h1].lines().any(|x| x.starts_with("# ")) {
                    self.body.insert_str(h1, &format!("\n\n{l}"));
                }
            }
            (None, None) => {}
        }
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
    fn the_notice_is_not_part_of_the_sections() {
        let mut n = sample();
        n.set_sections("## About\n\nText.");
        let before = n.sections();
        n.set_notice(Some(("info", "writing the summary since 10:54.")));
        assert_eq!(n.notice().as_deref(), Some("writing the summary since 10:54."));
        assert_eq!(n.sections(), before);
        assert!(
            n.render()
                .contains("# claude abc\n\n> [!info] harness: writing the summary since 10:54.\n\n## About")
        );
        n.set_notice(Some(("warning", "the summary failed.")));
        assert_eq!(n.render().matches("] harness:").count(), 1);
        n.set_sections("## About\n\nNew.");
        assert_eq!(n.notice().as_deref(), Some("the summary failed."));
        n.set_notice(None);
        assert_eq!(n.notice(), None);
        assert!(n.render().contains("# claude abc\n\n## About\n\nNew.\n\n```json"));
        // A quote of the human is not ours.
        let mut h = sample();
        h.set_sections("> [!info] mine: a callout of the human");
        assert_eq!(h.notice(), None);
        h.set_notice(None);
        assert!(h.sections().contains("mine"));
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
