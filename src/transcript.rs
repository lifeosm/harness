//! harness reads transcripts and never writes to them.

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
        if agent == "agy" {
            if v["type"] == "PLANNER_RESPONSE"
                && v["source"] == "MODEL"
                && v["status"] == "DONE"
                && let Some(model) = v["model"].as_str()
            {
                f.model = Some(model.into());
            }
        } else if agent == "codex" {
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

/// The name the session was saved under: the latest `/rename` of Claude
/// Code (a `custom-title` record of the transcript), or the latest entry
/// of the thread in Codex's `session_index.jsonl`. Both formats are the
/// agents' own and change between versions: anything unknown is `None`.
pub fn session_name(agent: &str, path: &Path, id: &str) -> Option<String> {
    let name = if agent == "agy" {
        crate::agy::title(id)
    } else if agent == "codex" {
        let home = std::env::var_os("CODEX_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| crate::paths::home().join(".codex"));
        codex_name(&home.join("session_index.jsonl"), id)
    } else {
        lines(path)
            .filter(|v| v["type"] == "custom-title")
            .filter_map(|v| v["customTitle"].as_str().map(String::from))
            .last()
    };
    name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}

fn codex_name(index: &Path, id: &str) -> Option<String> {
    lines(index)
        .filter(|v| v["id"] == id)
        .filter_map(|v| v["thread_name"].as_str().map(String::from))
        .last()
}

/// The words of the human and the agent, without tool calls and their output.
pub fn dialogue(agent: &str, path: &Path) -> Vec<(String, String)> {
    messages(agent, lines(path))
}

pub fn messages(agent: &str, records: impl IntoIterator<Item = Value>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for v in records {
        if agent == "agy" {
            if let Some((role, text)) = crate::agy::message(&v) {
                push(&mut out, role, text);
            }
        } else if agent == "codex" {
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
                if c["type"]
                    .as_str()
                    .is_some_and(|t| !matches!(t, "input_text" | "output_text" | "text"))
                {
                    continue;
                }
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

/// The dialogue as sent, and what the cut took out of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cut {
    pub text: String,
    /// Assistant turns kept by their beginning and end.
    pub shortened: usize,
    /// Assistant turns taken out whole.
    pub removed: usize,
    /// Turns of any role cut because they alone do not fit.
    pub truncated: usize,
    /// The bytes taken out.
    pub bytes: usize,
    /// Whether the text shows where it was cut.
    pub marked: bool,
}

impl Cut {
    pub fn is_cut(&self) -> bool {
        self.shortened + self.removed + self.truncated > 0
    }

    /// One line for the model: what is missing and where.
    pub fn note(&self) -> Option<String> {
        if !self.is_cut() {
            return None;
        }
        let mut parts = Vec::new();
        if self.shortened > 0 {
            parts.push(format!("{} assistant turns shortened", self.shortened));
        }
        if self.removed > 0 {
            parts.push(format!("{} assistant turns removed", self.removed));
        }
        if self.truncated > 0 {
            parts.push(format!("{} turns too long for the limit cut", self.truncated));
        }
        let where_ = if self.marked {
            "; marks like [… …] show where"
        } else {
            ""
        };
        Some(format!(
            "The transcript was cut to fit: {}, {} bytes in all{where_}.",
            parts.join(", "),
            self.bytes
        ))
    }
}

/// What is kept of a long assistant turn: its beginning and its end.
const KEEP: usize = 1200;

fn block(role: &str, text: &str) -> String {
    format!("[{role}]\n{text}\n\n")
}

/// The dialogue as text, whole.
pub fn as_text(turns: &[(String, String)]) -> String {
    turns.iter().map(|(r, t)| block(r, t)).collect()
}

/// `text` without its middle: `keep` bytes at each end, on character
/// boundaries, and a mark of what was taken out.
fn ends(text: &str, keep: usize) -> (String, usize) {
    if text.len() <= 2 * keep + 64 {
        return (text.to_string(), 0);
    }
    let a = floor_char(text, keep);
    let b = ceil_char(text, text.len() - keep);
    let gone = b - a;
    (
        format!("{}\n[… {gone} bytes shortened …]\n{}", &text[..a], &text[b..]),
        gone,
    )
}

/// `text` in at most `max` bytes: its beginning and end around a mark,
/// or, when even the mark does not fit, its beginning alone.
fn ends_within(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mark = |gone: usize| format!("\n[… {gone} bytes shortened …]\n");
    let room = max.saturating_sub(mark(text.len()).len());
    if room < 2 {
        return text[..floor_char(text, max)].to_string();
    }
    let a = floor_char(text, room / 2);
    let b = ceil_char(text, text.len() - (room - room / 2));
    let b = b.max(a);
    format!("{}{}{}", &text[..a], mark(b - a), &text[b..])
}

/// The dialogue cut to `limit` bytes by turns. Every human turn is kept
/// whole; long assistant turns are shortened to their ends, oldest first;
/// then assistant turns are removed from the middle out. Only when the
/// human's turns alone do not fit are the longest turns cut to their ends,
/// each keeping its role.
pub fn cut(turns: &[(String, String)], limit: usize) -> Cut {
    let mut kept: Vec<Option<String>> = turns.iter().map(|(r, t)| Some(block(r, t))).collect();
    let mut removed = vec![false; turns.len()];
    let whole: usize = kept.iter().flatten().map(String::len).sum();
    let mut c = Cut::default();
    if whole <= limit {
        c.text = kept.into_iter().flatten().collect();
        return c;
    }
    // 1. Long assistant turns, oldest first.
    let mut total = whole;
    for (i, (role, text)) in turns.iter().enumerate() {
        if total <= limit {
            break;
        }
        if role != "assistant" {
            continue;
        }
        let (short, gone) = ends(text, KEEP);
        if gone > 0 {
            let b = block(role, &short);
            total = total - kept[i].as_ref().map_or(0, String::len) + b.len();
            kept[i] = Some(b);
            c.shortened += 1;
        }
    }
    // 2. Whole assistant turns, from the middle out, the marks counted. A
    //    dialogue of one message keeps it, to be cut below.
    let sizes: Vec<usize> = turns.iter().map(|(r, t)| block(r, t).len()).collect();
    // The marks shrink before any human word goes: full, short, none (the
    // note before the transcript still says that it was cut).
    let fits = |kept: &[Option<String>], removed: &[bool]| {
        [Marks::Full, Marks::Short, Marks::None]
            .into_iter()
            .find(|m| size(&sizes, kept, removed, *m) <= limit)
    };
    let mut marks = Marks::Full;
    if total > limit && turns.len() > 1 {
        let mid = turns.len() / 2;
        let mut order: Vec<usize> = (0..turns.len()).filter(|&i| turns[i].0 == "assistant").collect();
        order.sort_by_key(|&i| (i.abs_diff(mid), i));
        for i in order {
            if fits(&kept, &removed).is_some() {
                break;
            }
            kept[i] = None;
            removed[i] = true;
            c.removed += 1;
        }
        marks = fits(&kept, &removed).unwrap_or(Marks::None);
    }
    // 3. Turns that do not fit even so: the longest first, to their ends,
    //    each step strictly shorter.
    let mut shared = false;
    loop {
        let size = size(&sizes, &kept, &removed, marks);
        if size <= limit {
            break;
        }
        // The longest turn not yet down to its two ends; when all are, the
        // longest of them. The oldest goes first among equals.
        let floor = |i: usize| block(&turns[i].0, "").len() + 2 * KEEP + 48;
        let longest = |down: bool| {
            kept.iter()
                .enumerate()
                .filter_map(|(i, k)| k.as_ref().map(|s| (i, s.len())))
                .filter(|(i, l)| down || *l > floor(*i))
                .min_by_key(|(i, l)| (std::cmp::Reverse(*l), *i))
        };
        let (pick, down) = match longest(false) {
            Some(p) => (p, false),
            None => match longest(true) {
                Some(p) => (p, true),
                None => break,
            },
        };
        if down && !shared {
            // Every turn is down to its ends and still too long: each gives
            // its share, so every one keeps a beginning and an end.
            shared = true;
            let total: usize = kept.iter().flatten().map(String::len).sum();
            let budget = limit.saturating_sub(size - total);
            // One ceiling for all: shorter turns stay whole, longer ones are
            // cut to it, and together they fit the budget.
            let mut lens: Vec<usize> = kept.iter().flatten().map(String::len).collect();
            lens.sort_unstable();
            let mut ceiling = 0;
            let mut left = budget;
            for (k, l) in lens.iter().enumerate() {
                let rest = lens.len() - k;
                if l * rest <= left {
                    left -= l;
                    ceiling = *l;
                } else {
                    ceiling = left / rest;
                    break;
                }
            }
            for j in 0..kept.len() {
                let Some(cur) = kept[j].as_ref().map(String::len) else {
                    continue;
                };
                let target = ceiling;
                let (role, text) = (&turns[j].0, &turns[j].1);
                let b = block(role, &ends_within(text, target.saturating_sub(block(role, "").len())));
                if b.len() < cur {
                    kept[j] = Some(b);
                    c.truncated += 1;
                }
            }
            continue;
        }
        let (i, cur) = pick;
        let (role, text) = (&turns[i].0, &turns[i].1);
        // The overflow comes out of the longest turn, but no turn goes below
        // its two ends while another still can give.
        let mut want = cur.saturating_sub(size - limit);
        if !down {
            want = want.max(floor(i));
        }
        let short = ends_within(text, want.saturating_sub(block(role, "").len()));
        let b = block(role, &short);
        if b.len() >= cur {
            break;
        }
        kept[i] = Some(b);
        c.truncated += 1;
    }
    let mut text = assemble(turns, &kept, &removed, marks);
    if text.len() > limit {
        // The last resort: a hard cut, on a character boundary.
        text.truncate(floor_char(&text, limit));
        c.truncated += 1;
    }
    c.bytes = whole.saturating_sub(text.len());
    c.marked = marks != Marks::None || c.shortened + c.truncated > 0;
    c.text = text;
    c
}

/// The length of `assemble`, without building it.
/// How removed turns are marked.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Marks {
    /// `[… 4 assistant turns removed, 12345 bytes …]`
    Full,
    /// `[…]`
    Short,
    None,
}

fn size(sizes: &[usize], kept: &[Option<String>], removed: &[bool], marks: Marks) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < sizes.len() {
        if !removed[i] {
            n += kept[i].as_ref().map_or(0, String::len);
            i += 1;
            continue;
        }
        let start = i;
        let mut bytes = 0;
        while i < sizes.len() && removed[i] {
            bytes += sizes[i];
            i += 1;
        }
        n += mark(i - start, bytes, marks).len();
    }
    n
}

fn mark(n: usize, bytes: usize, marks: Marks) -> String {
    match marks {
        Marks::Short => return "[…]\n\n".into(),
        Marks::None => return String::new(),
        Marks::Full => {}
    }
    let what = if n == 1 {
        "1 assistant turn".to_string()
    } else {
        format!("{n} assistant turns")
    };
    format!("[… {what} removed, {bytes} bytes …]\n\n")
}

/// The kept turns with a mark in place of each run of removed ones: what
/// was removed, `[…]`, or nothing, as `marks` says.
fn assemble(turns: &[(String, String)], kept: &[Option<String>], removed: &[bool], marks: Marks) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < turns.len() {
        if !removed[i] {
            if let Some(k) = &kept[i] {
                out.push_str(k);
            }
            i += 1;
            continue;
        }
        let start = i;
        let mut bytes = 0;
        while i < turns.len() && removed[i] {
            bytes += block(&turns[i].0, &turns[i].1).len();
            i += 1;
        }
        out.push_str(&mark(i - start, bytes, marks));
    }
    out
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
    fn the_latest_rename_is_the_session_name() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        assert_eq!(session_name("claude", f.path(), "x"), None, "no rename");
        for l in [
            r#"{"type":"user","message":{"content":"Hi"}}"#,
            r#"{"type":"custom-title","customTitle":"first name","sessionId":"x"}"#,
            r#"{"type":"ai-title","aiTitle":"a generated one","sessionId":"x"}"#,
            r#"{"type":"custom-title","customTitle":"Sandbox and Solver move","sessionId":"x"}"#,
            r#"{"type":"custom-title","customTitle":42}"#,
            "not json",
        ] {
            writeln!(f, "{l}").unwrap();
        }
        assert_eq!(
            session_name("claude", f.path(), "x").as_deref(),
            Some("Sandbox and Solver move")
        );
    }

    #[test]
    fn the_codex_index_names_threads_and_the_latest_entry_wins() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        for l in [
            r#"{"id":"01a2-aa","thread_name":"first","updated_at":"2026-11-27T14:41:55Z"}"#,
            r#"{"id":"01a2-bb","thread_name":"other","updated_at":"2026-11-27T14:42:00Z"}"#,
            r#"{"id":"01a2-aa","thread_name":"Release notes","updated_at":"2026-11-27T14:43:08Z"}"#,
        ] {
            writeln!(f, "{l}").unwrap();
        }
        assert_eq!(codex_name(f.path(), "01a2-aa").as_deref(), Some("Release notes"));
        assert_eq!(codex_name(f.path(), "01a2-cc"), None, "the index without the thread");
        assert_eq!(codex_name(Path::new("/nowhere/session_index.jsonl"), "01a2-aa"), None);
    }

    fn t(role: &str, text: &str) -> (String, String) {
        (role.to_string(), text.to_string())
    }

    #[test]
    fn under_the_limit_nothing_is_cut() {
        let turns = vec![t("user", "Привет 👋"), t("assistant", "Hello")];
        let whole = as_text(&turns);
        let c = cut(&turns, whole.len());
        assert_eq!(c.text, whole);
        assert!(!c.is_cut());
        assert_eq!(c.note(), None);
        let c = cut(&turns, whole.len() - 1);
        assert!(c.is_cut());
        assert!(c.text.len() < whole.len());
    }

    #[test]
    fn human_turns_stay_whole_and_assistant_turns_go_first() {
        let human = "Решение: переносим Sandbox и Solver в одну папку. 🦀".repeat(10);
        let mut turns = vec![];
        for i in 0..10 {
            turns.push(t("user", &format!("{i}: {human}")));
            turns.push(t("assistant", &format!("{i}: {}", "ответ ".repeat(800))));
        }
        let whole = as_text(&turns).len();
        let c = cut(&turns, whole / 2);
        assert!(c.text.len() <= whole / 2);
        for i in 0..10 {
            assert!(c.text.contains(&format!("{i}: {human}")), "the human turn {i} is whole");
        }
        assert!(c.shortened > 0);
        assert!(c.text.contains("bytes shortened …]"));
        assert_eq!(c.removed, 0);
        assert!(c.note().unwrap().contains("assistant turns shortened"));

        let c = cut(&turns, whole / 6);
        assert!(c.text.len() <= whole / 6);
        assert!(c.removed > 0, "{c:?}");
        assert!(c.text.contains("assistant turns removed") || c.text.contains("1 assistant turn removed"));
        for i in 0..10 {
            assert!(c.text.contains(&format!("{i}: {human}")));
        }
        assert!(
            c.text.contains("[assistant]\n0: "),
            "the oldest assistant turn is kept, shortened"
        );
    }

    #[test]
    fn every_limit_ends_and_is_respected() {
        let shapes = [
            vec![t("user", &"x".repeat(1000))],
            vec![t("assistant", &"ответ 🦀 ".repeat(500))],
            vec![
                t("user", &"a".repeat(100)),
                t("assistant", &"b".repeat(100)),
                t("user", &"c".repeat(100)),
            ],
            vec![
                t("user", "short"),
                t("assistant", &"d".repeat(5000)),
                t("user", "also short"),
            ],
        ];
        for turns in &shapes {
            for limit in [0, 1, 7, 20, 41, 64, 218, 300, 1000, 2600, 4000] {
                let c = cut(turns, limit);
                assert!(c.text.len() <= limit, "{limit}: {}", c.text.len());
                assert!(std::str::from_utf8(c.text.as_bytes()).is_ok());
            }
        }
    }

    #[test]
    fn human_turns_that_fit_are_not_pushed_out_by_marks() {
        let turns = vec![
            t("user", &"a".repeat(100)),
            t("assistant", &"b".repeat(100)),
            t("user", &"c".repeat(100)),
        ];
        let humans = block("user", &"a".repeat(100)).len() * 2;
        let c = cut(&turns, humans + 7);
        assert!(
            c.text.contains(&"a".repeat(100)) && c.text.contains(&"c".repeat(100)),
            "{}",
            c.text
        );
        assert_eq!(c.removed, 1);
        assert_eq!(c.truncated, 0);
    }

    #[test]
    fn a_small_overflow_shortens_the_middle_not_the_newest_words() {
        let turns = vec![
            t("user", &format!("{}END", "q".repeat(500))),
            t("user", &format!("{}END", "w".repeat(500))),
        ];
        let whole = as_text(&turns).len();
        let c = cut(&turns, whole - 10);
        assert!(c.text.len() <= whole - 10);
        assert!(c.text.trim_end().ends_with("END"), "{}", &c.text[c.text.len() - 40..]);
        assert!(c.text.contains("bytes shortened"));
    }

    #[test]
    fn a_large_overflow_shortens_every_long_turn_before_emptying_one() {
        let sizes = [3068, 246, 1503, 3329];
        let turns: Vec<_> = sizes
            .iter()
            .enumerate()
            .map(|(i, n)| t("user", &format!("START{i} {} END{i}", "x".repeat(*n))))
            .collect();
        let c = cut(&turns, 4096);
        assert!(c.text.len() <= 4096);
        for i in 0..4 {
            assert!(c.text.contains(&format!("START{i} ")), "turn {i} keeps its beginning");
            assert!(c.text.contains(&format!(" END{i}")), "turn {i} keeps its end");
        }
    }

    #[test]
    fn marks_never_push_out_human_words_that_fit() {
        let h = "h".repeat(2039);
        let turns = vec![t("user", &h), t("assistant", "a reply"), t("user", &h)];
        let humans = 2 * block("user", &h).len();
        assert_eq!(humans, 4096);
        let c = cut(&turns, humans);
        assert_eq!(c.text.matches(&h).count(), 2, "both human turns whole");
        assert_eq!(c.truncated, 0);
    }

    #[test]
    fn a_single_assistant_message_is_cut_not_removed() {
        let turns = vec![t("assistant", &"word ".repeat(2000))];
        let c = cut(&turns, 1500);
        assert!(c.text.starts_with("[assistant]\nword"));
        assert_eq!(c.removed, 0);
    }

    #[test]
    fn a_single_message_over_the_limit_is_cut_and_keeps_its_role() {
        let turns = vec![t("user", &"я🦀".repeat(5000))];
        let c = cut(&turns, 2000);
        assert!(c.text.len() <= 2000, "{}", c.text.len());
        assert!(c.text.starts_with("[user]\n"));
        assert!(c.truncated > 0);
        assert!(std::str::from_utf8(c.text.as_bytes()).is_ok());
    }
}
