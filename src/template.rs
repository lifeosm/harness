//! The session template, kept in the Logbook as Sparkle keeps templates.
//!
//! `4. Resources/Assets/Templates/Content/Session.md` is the HEAD version that
//! harness reads; `4. Resources/Assets/System/Templates/Content/Session v1.md`
//! is the stable one it points to. The four H2 headings of the HEAD name the
//! sections in order: about, decisions, agreements, open questions. Their
//! language is the language of the summary. Its `[^template]` footnote goes
//! into every new note.

use std::path::Path;

pub const HEAD: &str = "4. Resources/Assets/Templates/Content/Session.md";
pub const STABLE: &str = "4. Resources/Assets/System/Templates/Content/Session v1.md";

pub const BUILTIN: &str = "---
uid:
title:
project:
session:
result:
---

# Session

## About

## Decisions

## Agreements

## Open questions

[^template]: [[Session v1]]
";

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub headings: [String; 4],
    pub footnote: Option<String>,
}

impl Template {
    /// The HEAD template of the Logbook, or the built-in one.
    pub fn load(memory: &Path) -> Template {
        std::fs::read_to_string(memory.join(HEAD))
            .ok()
            .and_then(|t| Template::parse(&t))
            .unwrap_or_else(|| Template::parse(BUILTIN).expect("built-in template"))
    }

    /// The template the footnote names: `Session v1` in `[[Session v1]]`.
    pub fn name(&self) -> Option<String> {
        let f = self.footnote.as_deref()?;
        let a = f.find("[[")? + 2;
        let b = f[a..].find("]]")? + a;
        Some(f[a..b].split('|').next().unwrap_or("").to_string())
    }

    pub fn parse(text: &str) -> Option<Template> {
        let mut heads = text
            .lines()
            .filter_map(|l| l.strip_prefix("## "))
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty());
        let headings = [heads.next()?, heads.next()?, heads.next()?, heads.next()?];
        let footnote = text
            .lines()
            .find(|l| l.starts_with("[^template]:"))
            .map(|l| l.trim().to_string());
        Some(Template { headings, footnote })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_is_english() {
        let t = Template::parse(BUILTIN).unwrap();
        assert_eq!(t.headings[0], "About");
        assert_eq!(t.headings[3], "Open questions");
        assert_eq!(t.footnote.as_deref(), Some("[^template]: [[Session v1]]"));
        assert_eq!(t.name().as_deref(), Some("Session v1"));
    }

    #[test]
    fn logbook_template_wins_and_needs_four_headings() {
        let dir = tempfile::tempdir().unwrap();
        let ru = BUILTIN
            .replace("About", "О чём")
            .replace("Decisions", "Решения")
            .replace("Agreements", "Договорённости")
            .replace("Open questions", "Открытые вопросы")
            .replace("[[Session v1]]", "[[Session]]");
        std::fs::create_dir_all(dir.path().join(HEAD).parent().unwrap()).unwrap();
        std::fs::write(dir.path().join(HEAD), &ru).unwrap();
        let t = Template::load(dir.path());
        assert_eq!(t.headings[0], "О чём");
        assert_eq!(t.footnote.as_deref(), Some("[^template]: [[Session]]"));
        assert!(Template::parse("## One\n## Two\n").is_none());
    }
}
