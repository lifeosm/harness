//! `~/.config/harness/config.toml`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::paths;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The Logbook: a Sparkle vault that receives session notes.
    pub memory: String,
    /// The switch. Off: hooks act only on sessions started by `harness with`.
    /// On: every root session gets a note, found by a heuristic.
    pub track_all: bool,
    pub summary: Summary,
    pub ui: Ui,
    /// Directory → project name. The longest matching prefix wins.
    pub aliases: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Summary {
    /// `openai` or `anthropic`.
    pub provider: String,
    /// Empty: `gpt-6-luna` for OpenAI, `claude-opus-5-5` for Anthropic.
    pub model: String,
    /// Reasoning effort for OpenAI. Anthropic gets no thinking parameter;
    /// its model may still think, which shows in `usage.reasoning`.
    pub effort: String,
    /// Whether `harness with` waits for the summary in the terminal.
    pub wait: bool,
    /// The whole summary job, retries included, in seconds.
    pub deadline_seconds: u64,
    /// The most of the dialogue sent to the model, in bytes.
    pub limit_bytes: usize,
    /// Seconds to wait before each attempt; not in the config file.
    #[serde(skip)]
    pub retry_delays: Vec<u64>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            memory: "~/Reflection/Logbook".into(),
            track_all: false,
            summary: Summary::default(),
            ui: Ui::default(),
            aliases: BTreeMap::new(),
        }
    }
}

impl Default for Summary {
    fn default() -> Self {
        Summary {
            provider: "openai".into(),
            model: String::new(),
            effort: "max".into(),
            wait: true,
            deadline_seconds: 300,
            limit_bytes: 300_000,
            retry_delays: vec![0, 10, 60],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Ui {
    /// false: no spinner, no ticking clock, no cursor movement.
    pub motion: bool,
}

impl Default for Ui {
    fn default() -> Self {
        Ui { motion: true }
    }
}

impl Ui {
    /// `motion`, unless `HARNESS_MOTION=0` turns it off.
    pub fn motion(&self) -> bool {
        let off = std::env::var("HARNESS_MOTION").is_ok_and(|v| matches!(v.as_str(), "0" | "false" | "off"));
        self.motion && !off
    }
}

impl Summary {
    pub fn model(&self) -> String {
        if !self.model.is_empty() {
            return self.model.clone();
        }
        match self.provider.as_str() {
            "anthropic" => "claude-opus-5-5".into(),
            _ => "gpt-6-luna".into(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Config> {
        Self::load_from(&paths::config_file())
    }

    pub fn load_from(path: &Path) -> Result<Config> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).with_context(|| format!("parse {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
        }
    }

    pub fn memory_dir(&self) -> PathBuf {
        paths::expand(&self.memory)
    }

    pub fn stream_dir(&self) -> PathBuf {
        self.memory_dir().join("1. Stream")
    }

    /// The project name of a directory: the alias with the longest matching
    /// prefix, otherwise the directory itself as `~/...`.
    pub fn project(&self, cwd: &Path) -> String {
        let real = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
        let mut best: Option<(usize, &String)> = None;
        for (dir, alias) in &self.aliases {
            let d = paths::expand(dir);
            let rd = std::fs::canonicalize(&d).unwrap_or_else(|_| d.clone());
            let hit = [&d, &rd].iter().any(|p| cwd.starts_with(p) || real.starts_with(p));
            if hit {
                let n = d.components().count();
                if best.is_none_or(|(m, _)| n > m) {
                    best = Some((n, alias));
                }
            }
        }
        match best {
            Some((_, alias)) => alias.clone(),
            None => paths::abbrev(cwd),
        }
    }
}

/// The text of a new config file, with comments.
pub fn template(aliases: &BTreeMap<String, String>, commented: &BTreeMap<String, String>) -> String {
    let mut s = String::from(
        "# harness configuration: https://harness.octolab.org/\n\
         \n\
         # The Logbook: a Sparkle vault that receives session notes in \"1. Stream\".\n\
         memory = \"~/Reflection/Logbook\"\n\
         \n\
         # The switch. false: hooks act only on sessions started by `harness with`;\n\
         # every other session is left alone. true: every root session gets a note.\n\
         track_all = false\n\
         \n\
         [summary]\n\
         # openai (Responses API, store: false) or anthropic (Messages API).\n\
         provider = \"openai\"\n\
         # Empty: gpt-6-luna for openai, claude-opus-5-5 for anthropic.\n\
         model = \"\"\n\
         # Reasoning effort for openai: low, medium, high, xhigh, max.\n\
         # The request never asks for reasoning summaries.\n\
         effort = \"max\"\n\
         # true: `harness with` stays and shows the summary being written;\n\
         # Esc lets it go on in the background. false: return at once.\n\
         wait = true\n\
         # The whole summary job, retries included, in seconds.\n\
         deadline_seconds = 300\n\
         # The most of the dialogue sent, in bytes. Over it, the human's turns\n\
         # stay whole and the agent's are shortened, then removed from the middle.\n\
         limit_bytes = 300000\n\
         \n\
         # The language and the headings of the sections come from the Session\n\
         # template in the Logbook: 4. Resources/Assets/Templates/Content/Session.md\n\
         \n\
         [ui]\n\
         # false: no spinner, no ticking clock, no cursor movement;\n\
         # HARNESS_MOTION=0 does the same.\n\
         motion = true\n\
         \n\
         # Directory = project. The longest matching prefix wins; a directory\n\
         # without an alias is written as is.\n\
         [aliases]\n",
    );
    for (k, v) in aliases {
        s.push_str(&format!("{} = {}\n", toml_str(k), toml_str(v)));
    }
    for (k, v) in commented {
        s.push_str(&format!("# {} = {}\n", toml_str(k), toml_str(v)));
    }
    s
}

fn toml_str(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_parses_back() {
        let mut a = BTreeMap::new();
        a.insert("~/Reflection/Mindset".to_string(), "@Mindset".to_string());
        let cfg: Config = toml::from_str(&template(&a, &BTreeMap::new())).unwrap();
        assert_eq!(cfg.aliases["~/Reflection/Mindset"], "@Mindset");
        assert!(!cfg.track_all);
        assert_eq!(cfg.summary.model(), "gpt-6-luna");
        assert_eq!(cfg.summary.effort, "max");
        assert_eq!(cfg.summary.retry_delays, [0, 10, 60]);
        assert!(cfg.summary.wait);
        assert_eq!(cfg.summary.deadline_seconds, 300);
        assert_eq!(cfg.summary.limit_bytes, 300_000);
        assert!(cfg.ui.motion);
    }

    #[test]
    fn longest_prefix_wins() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Development");
        let repo = root.join("public/lifeosm/harness");
        std::fs::create_dir_all(repo.join("docs")).unwrap();
        let mut cfg = Config::default();
        cfg.aliases.insert(root.display().to_string(), "@Development".into());
        cfg.aliases
            .insert(repo.display().to_string(), "@Development://harness".into());
        assert_eq!(cfg.project(&repo.join("docs")), "@Development://harness");
        assert_eq!(cfg.project(&root.join("public")), "@Development");
        assert_eq!(cfg.project(Path::new("/nowhere/x")), "/nowhere/x");
    }
}
