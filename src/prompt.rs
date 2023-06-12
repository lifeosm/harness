//! The instructions of the summary, kept in the Logbook next to the
//! templates so the human can edit them, and versioned by their content.
//!
//! `4. Resources/Assets/System/Prompts/` holds `Session summary.<model>.md`,
//! `Session summary.<provider>.md` and `Session summary.md`; the first that
//! exists wins, otherwise the built-in text does. The file holds instructions
//! only, with one placeholder, `{{headings}}`; its frontmatter is ignored.
//! The shape of the answer is not in the file: it is the JSON schema of the
//! binary, the contract `session-summary@1`.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use sha2::{Digest, Sha256};

use crate::paths;

pub const DIR: &str = "4. Resources/Assets/System/Prompts";
const NAME: &str = "Session summary";
const PLACEHOLDER: &str = "{{headings}}";
const MAX_BYTES: u64 = 32 * 1024;

pub const BUILTIN: &str = "\
You summarize one working session between a human and a coding agent \
(Claude Code or Codex) for the human's personal knowledge base. \
The note shows the fields under the headings {{headings}}: write every field \
in the language of these headings. Use only facts from the transcript; \
do not guess.
- title: a very short, dense name of the subject, 2 to 5 words, no verbs, \
for example “go.octolab.org hub”, not “fixing the issues with the \
go.octolab.org site”.
- about: one to three sentences: what the session was about and where it ended.
- decisions: decisions taken in the session, each with its reason in a few words. \
Empty if none.
- agreements: agreements between the human and the agent on how to work: \
conventions, constraints, who does what. Empty if none.
- open_questions: questions left open and steps that still need a decision. \
Empty if none.
Each list item is one sentence. No preamble, no markdown inside the fields. \
The verdict of the human comes before the transcript: use it to find open \
questions, but do not restate it.
The transcript holds only the words of the human and the agent: tool calls \
and their results, thinking and subagents are not in it. What the agent says \
it did or found is its own account, not a checked fact: write it as such. \
A long transcript may be cut; marks like [… …] show where.
";

/// Instructions with their placeholder filled, and where they came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    /// `built-in`, or the file's path inside the Logbook.
    pub source: String,
    pub text: String,
}

impl Prompt {
    pub fn sha256(&self) -> String {
        format!("sha256:{:x}", Sha256::digest(self.text.as_bytes()))
    }
}

/// The files that may hold the prompt, most specific first.
pub fn candidates(memory: &Path, provider: &str, model: &str) -> Vec<PathBuf> {
    let dir = memory.join(DIR);
    let mut out = Vec::new();
    for part in [model, provider] {
        if !part.is_empty() && !part.contains(['/', '\\']) {
            out.push(dir.join(format!("{NAME}.{part}.md")));
        }
    }
    out.push(dir.join(format!("{NAME}.md")));
    out
}

/// `“About”, “Decisions”, …`, the headings as the prompt names them.
pub fn headings_list(headings: &[String; 4]) -> String {
    headings.iter().map(|h| format!("“{h}”")).collect::<Vec<_>>().join(", ")
}

/// Fills the placeholder; any other `{{…}}` is an error.
pub fn fill(template: &str, headings: &[String; 4]) -> Result<String> {
    let mut rest = template;
    while let Some(a) = rest.find("{{") {
        let Some(b) = rest[a..].find("}}") else { break };
        let name = &rest[a..a + b + 2];
        if name != PLACEHOLDER {
            bail!("unknown placeholder {name}; only {PLACEHOLDER} is filled");
        }
        rest = &rest[a + b + 2..];
    }
    Ok(template.replace(PLACEHOLDER, &headings_list(headings)))
}

fn strip_frontmatter(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n")) else {
        return text;
    };
    let mut off = 0;
    for line in rest.split_inclusive('\n') {
        off += line.len();
        if line.trim_end() == "---" {
            return &rest[off..];
        }
    }
    text
}

/// Reads a prompt file and checks it; the error names the reason.
pub fn read_file(path: &Path) -> Result<String> {
    let meta = std::fs::metadata(path)?;
    if meta.len() > MAX_BYTES {
        bail!("{} bytes, more than the 32 KB a prompt may have", meta.len());
    }
    let bytes = std::fs::read(path)?;
    let Ok(text) = String::from_utf8(bytes) else {
        bail!("not UTF-8");
    };
    let body = strip_frontmatter(&text).trim();
    if body.is_empty() {
        bail!("empty");
    }
    Ok(body.to_string())
}

/// The prompt for this provider and model. A file that exists but cannot
/// be used is an error, never a silent fall back to the built-in text.
pub fn load(memory: &Path, provider: &str, model: &str, headings: &[String; 4]) -> Result<Prompt> {
    for path in candidates(memory, provider, model) {
        if !path.exists() {
            continue;
        }
        let shown = path
            .strip_prefix(memory)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| paths::abbrev(&path));
        let checked = read_file(&path).and_then(|t| fill(&t, headings));
        return match checked {
            Ok(text) => Ok(Prompt { source: shown, text }),
            Err(e) => bail!("the prompt {shown}: {e:#}"),
        };
    }
    Ok(Prompt {
        source: "built-in".into(),
        text: fill(BUILTIN, headings)?,
    })
}

/// Keeps each prompt used once, under its hash, in the state directory.
pub fn keep(p: &Prompt) {
    let hex = p.sha256().trim_start_matches("sha256:").to_string();
    let path = paths::state_dir().join("prompts").join(format!("{hex}.md"));
    if !path.exists() {
        let _ = paths::write_atomic(&path, &p.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en() -> [String; 4] {
        ["About", "Decisions", "Agreements", "Open questions"].map(String::from)
    }

    fn put(dir: &Path, name: &str, text: &[u8]) {
        let d = dir.join(DIR);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(name), text).unwrap();
    }

    #[test]
    fn the_most_specific_file_wins() {
        let dir = tempfile::tempdir().unwrap();
        let m = dir.path();
        let p = load(m, "openai", "gpt-6-luna", &en()).unwrap();
        assert_eq!(p.source, "built-in");
        assert!(
            p.text
                .contains("under the headings “About”, “Decisions”, “Agreements”, “Open questions”:")
        );
        put(m, "Session summary.md", b"General {{headings}}.");
        put(
            m,
            "Session summary.openai.md",
            b"---\nuid: x\n---\n\nFor OpenAI {{headings}}.\n",
        );
        assert_eq!(
            load(m, "anthropic", "claude-opus-5-5", &en()).unwrap().source,
            format!("{DIR}/Session summary.md")
        );
        let p = load(m, "openai", "gpt-6-luna", &en()).unwrap();
        assert_eq!(p.source, format!("{DIR}/Session summary.openai.md"));
        assert!(
            p.text.starts_with("For OpenAI “About”"),
            "frontmatter is ignored: {}",
            p.text
        );
        put(m, "Session summary.gpt-6-luna.md", b"For luna {{headings}}.");
        assert_eq!(
            load(m, "openai", "gpt-6-luna", &en()).unwrap().text,
            "For luna “About”, “Decisions”, “Agreements”, “Open questions”."
        );
    }

    #[test]
    fn a_broken_file_fails_without_falling_back() {
        let dir = tempfile::tempdir().unwrap();
        let m = dir.path();
        for (content, why) in [
            (&b"---\nx: 1\n---\n  \n"[..], "empty"),
            (&b"\xff\xfe bad"[..], "not UTF-8"),
            (&b"Use {{heading}} here."[..], "unknown placeholder {{heading}}"),
        ] {
            put(m, "Session summary.md", content);
            let e = load(m, "openai", "gpt-6-luna", &en()).unwrap_err().to_string();
            assert!(e.contains("Session summary.md") && e.contains(why), "{e}");
        }
        put(m, "Session summary.md", "x".repeat(33 * 1024).as_bytes());
        assert!(load(m, "openai", "m", &en()).unwrap_err().to_string().contains("32 KB"));
    }

    #[test]
    fn the_hash_is_of_the_filled_text() {
        let a = Prompt {
            source: "built-in".into(),
            text: fill(BUILTIN, &en()).unwrap(),
        };
        let ru = ["О чём", "Решения", "Договорённости", "Открытые вопросы"].map(String::from);
        let b = Prompt {
            source: "built-in".into(),
            text: fill(BUILTIN, &ru).unwrap(),
        };
        assert_ne!(a.sha256(), b.sha256());
        assert!(b.text.contains("“О чём”"));
    }
}
