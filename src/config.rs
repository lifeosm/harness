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
    pub claude: Claude,
    pub codex: Codex,
    /// Project names by a path pattern, `[[projects]]`.
    pub projects: Vec<Rule>,
    /// Directory → project name, for one directory and what is inside it.
    pub aliases: BTreeMap<String, String>,
}

/// `[[projects]]`: a path pattern with named segments, in the template
/// syntax of the maintainer workspace, and the alias it gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// `~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}`: every
    /// `{{.Name}}` is one whole path component.
    pub path: String,
    /// `@Development://{{.Repo}}`, filled with what the path captured.
    pub alias: String,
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
    /// Whether the watch opens each note once its summary is written;
    /// false: it names the note, and `o` opens it.
    pub open: bool,
    /// The most of the dialogue sent to the model, in bytes; at least 4096.
    /// Unset: the model's own, see `Summary::limit_bytes`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_bytes: Option<usize>,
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
            claude: Claude::default(),
            codex: Codex::default(),
            projects: Vec::new(),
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
            open: false,
            limit_bytes: None,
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

/// `[claude]`: what harness does with Claude Code sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Claude {
    /// true: after the verdict, harness appends one record to the session's
    /// transcript, its tag, which `claude --resume` shows as `#success`.
    /// false: harness never writes a transcript.
    pub tag: bool,
}

impl Default for Claude {
    fn default() -> Self {
        Claude { tag: true }
    }
}

/// `[codex]`: how `harness with codex` runs Codex.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Codex {
    /// true: an interactive session runs in Codex's shared background server
    /// (`/rc`, `codex queue`, leaving a task running on exit), whose hooks
    /// cannot see the launch: the session is not recorded. false: harness
    /// adds `--no-daemon`, and the session runs in the TUI's own process.
    pub shared_server: bool,
}

impl Ui {
    /// `motion`, unless `HARNESS_MOTION=0` turns it off.
    pub fn motion(&self) -> bool {
        let off = std::env::var("HARNESS_MOTION").is_ok_and(|v| matches!(v.as_str(), "0" | "false" | "off"));
        self.motion && !off
    }
}

/// The dialogue a model takes by default, in bytes: a heuristic meant to
/// keep a summary under the price step of a long prompt, not a guarantee.
/// Measured on 2026-11-29 on one real dialogue, whose English lines were the
/// denser of the two languages in it: 2.45 bytes per token on
/// claude-haiku-5-5, 3.76 on gpt-6-luna. Code, logs, hashes, CJK and emoji
/// were not measured and may be denser. claude-haiku-5-5 bills the whole
/// request at 5x over 100 000 prompt tokens: 200 000 bytes is about 82 000
/// tokens of that English. gpt-6-luna bills the whole request at 2x input
/// and cache, 1.5x output over 272 000 input tokens: 800 000 bytes is about
/// 213 000. A model is matched by the start of its id, so a dated id of the
/// same model gets the same limit.
const MODEL_LIMITS: [(&str, usize); 2] = [("claude-haiku-5-5", 200_000), ("gpt-6-luna", 800_000)];
/// For a model harness has not measured, with no price step known to it.
const DEFAULT_LIMIT: usize = 300_000;
/// Instructions up to this size are within the margin of a model's limit;
/// a larger prompt file takes its excess from the dialogue.
const PROMPT_ALLOWANCE: usize = 4096;

impl Summary {
    /// The configured limit, else the model's less what the instructions
    /// take over `PROMPT_ALLOWANCE`. A configured limit is taken as is.
    pub fn limit_bytes(&self, prompt_bytes: usize) -> usize {
        if let Some(l) = self.limit_bytes {
            return l;
        }
        let model = self.model();
        let own = MODEL_LIMITS
            .iter()
            .find(|(m, _)| model.starts_with(m))
            .map_or(DEFAULT_LIMIT, |(_, l)| *l);
        own.saturating_sub(prompt_bytes.saturating_sub(PROMPT_ALLOWANCE))
    }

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

    /// The project name of a directory: the most specific of the explicit
    /// aliases and the `[[projects]]` rules that match it, otherwise the
    /// directory itself as `~/...`. See `resolve`.
    pub fn project(&self, cwd: &Path) -> String {
        self.resolve(cwd).map(|m| m.alias).unwrap_or_else(|| paths::abbrev(cwd))
    }

    /// The match that names a directory. The deepest match wins: an alias
    /// counts the components of its directory, a rule those of its pattern.
    /// At the same depth an explicit alias wins over a rule, then the rule
    /// with more literal components, then the rule written first.
    pub fn resolve(&self, cwd: &Path) -> Option<Match> {
        let real = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
        let mut best: Option<(Rank, Match)> = None;
        let mut offer = |rank: Rank, m: Match| {
            if best.as_ref().is_none_or(|(r, _)| rank > *r) {
                best = Some((rank, m));
            }
        };
        for (dir, alias) in &self.aliases {
            let d = paths::expand(dir);
            let rd = std::fs::canonicalize(&d).unwrap_or_else(|_| d.clone());
            let hit = [&d, &rd].iter().any(|p| cwd.starts_with(p) || real.starts_with(p));
            if hit {
                let depth = d.components().count();
                let m = Match {
                    alias: alias.clone(),
                    rule: None,
                    root: d,
                };
                offer(
                    Rank {
                        depth,
                        explicit: true,
                        literal: depth,
                        order: 0,
                    },
                    m,
                );
            }
        }
        for (i, rule) in self.projects.iter().enumerate() {
            let Ok(pattern) = Pattern::parse(&rule.path) else {
                continue;
            };
            for path in [cwd, real.as_path()] {
                if let Some((root, caps)) = pattern.matches(path)
                    && let Ok(alias) = fill(&rule.alias, &caps)
                {
                    let rank = Rank {
                        depth: pattern.segs.len(),
                        explicit: false,
                        literal: pattern.literals(),
                        order: usize::MAX - i,
                    };
                    offer(
                        rank,
                        Match {
                            alias,
                            rule: Some(i),
                            root,
                        },
                    );
                    break;
                }
            }
        }
        best.map(|(_, m)| m)
    }

    /// Problems of the `[[projects]]` rules: a pattern that does not parse,
    /// an alias that names what the path does not capture, and two
    /// directories on disk that would get the same project from rules.
    pub fn check(&self) -> Vec<String> {
        let mut out = Vec::new();
        for r in &self.projects {
            match Pattern::parse(&r.path) {
                Err(e) => out.push(format!("[[projects]] path {:?}: {e:#}", r.path)),
                Ok(p) => {
                    let names: BTreeMap<String, String> = p.names().into_iter().map(|n| (n.clone(), n)).collect();
                    if let Err(e) = fill(&r.alias, &names) {
                        out.push(format!("[[projects]] alias {:?}: {e:#}", r.alias));
                    }
                }
            }
        }
        for (alias, dirs) in self.collisions() {
            let list: Vec<String> = dirs.iter().map(|d| paths::abbrev(d)).collect();
            out.push(format!(
                "{alias} names {} directories: {}; give one an explicit alias",
                dirs.len(),
                list.join(", ")
            ));
        }
        out
    }

    /// Projects named by a rule for more than one directory on disk.
    pub fn collisions(&self) -> BTreeMap<String, Vec<PathBuf>> {
        let mut by: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for r in &self.projects {
            let Ok(p) = Pattern::parse(&r.path) else { continue };
            for dir in p.walk() {
                if let Some(m) = self.resolve(&dir)
                    && m.rule.is_some()
                    && m.root == dir
                {
                    let list = by.entry(m.alias).or_default();
                    if !list.contains(&dir) {
                        list.push(dir);
                    }
                }
            }
        }
        by.retain(|_, v| v.len() > 1);
        by
    }
}

/// How a directory got its project.
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub alias: String,
    /// The index of the rule in `[[projects]]`; `None` for an explicit alias.
    pub rule: Option<usize>,
    /// The directory the alias or the rule matched.
    pub root: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    depth: usize,
    explicit: bool,
    literal: usize,
    order: usize,
}

#[derive(Debug, Clone, PartialEq)]
enum Seg {
    Lit(std::ffi::OsString),
    Var(String),
}

/// A path pattern: literal components and `{{.Name}}` ones.
#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    segs: Vec<Seg>,
}

fn var_name(component: &str) -> Option<&str> {
    let name = component.strip_prefix("{{.")?.strip_suffix("}}")?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(name)
}

impl Pattern {
    pub fn parse(path: &str) -> Result<Pattern> {
        let p = paths::expand(path);
        if !p.is_absolute() {
            anyhow::bail!("not under ~/ or /");
        }
        let mut segs = Vec::new();
        for c in p.components() {
            let s = c.as_os_str().to_string_lossy();
            if let Some(name) = var_name(&s) {
                segs.push(Seg::Var(name.to_string()));
            } else if s.contains("{{") || s.contains("}}") {
                anyhow::bail!("{s:?}: a name is a whole component, like {{{{.Repo}}}}");
            } else {
                segs.push(Seg::Lit(c.as_os_str().to_os_string()));
            }
        }
        if !segs.iter().any(|s| matches!(s, Seg::Var(_))) {
            anyhow::bail!("no {{{{.Name}}}} in it: use [aliases] for one directory");
        }
        Ok(Pattern { segs })
    }

    fn literals(&self) -> usize {
        self.segs.iter().filter(|s| matches!(s, Seg::Lit(_))).count()
    }

    fn names(&self) -> Vec<String> {
        self.segs
            .iter()
            .filter_map(|s| match s {
                Seg::Var(n) => Some(n.clone()),
                _ => None,
            })
            .collect()
    }

    /// The literal start of the pattern, as written and as resolved.
    fn bases(&self) -> (PathBuf, usize) {
        let mut base = PathBuf::new();
        let mut n = 0;
        for s in &self.segs {
            match s {
                Seg::Lit(l) => {
                    base.push(l);
                    n += 1;
                }
                Seg::Var(_) => break,
            }
        }
        (base, n)
    }

    /// Whether `path` is the pattern or inside it: the directory matched and
    /// the captures. Components are compared whole, so `~/Development2` is
    /// not inside `~/Development`; a symlink in the literal start counts.
    pub fn matches(&self, path: &Path) -> Option<(PathBuf, BTreeMap<String, String>)> {
        let (base, n) = self.bases();
        let real = std::fs::canonicalize(&base).ok();
        for b in std::iter::once(base.clone()).chain(real) {
            let Ok(rest) = path.strip_prefix(&b) else { continue };
            let comps: Vec<&std::ffi::OsStr> = rest.components().map(|c| c.as_os_str()).collect();
            let tail = &self.segs[n..];
            if comps.len() < tail.len() {
                continue;
            }
            let mut caps = BTreeMap::new();
            let mut root = b.clone();
            let mut ok = true;
            for (seg, c) in tail.iter().zip(&comps) {
                root.push(c);
                match seg {
                    Seg::Lit(l) if l.as_os_str() == *c => {}
                    Seg::Lit(_) => {
                        ok = false;
                        break;
                    }
                    Seg::Var(name) => {
                        let v = c.to_string_lossy().to_string();
                        if v.starts_with('.') {
                            ok = false;
                            break;
                        }
                        caps.insert(name.clone(), v);
                    }
                }
            }
            if ok {
                return Some((root, caps));
            }
        }
        None
    }

    /// The directories on disk that match the whole pattern.
    pub fn walk(&self) -> Vec<PathBuf> {
        let (base, n) = self.bases();
        let mut level = vec![base];
        for seg in &self.segs[n..] {
            let mut next = Vec::new();
            for dir in &level {
                match seg {
                    Seg::Lit(l) => {
                        let d = dir.join(l);
                        if d.is_dir() {
                            next.push(d);
                        }
                    }
                    Seg::Var(_) => {
                        let mut subs: Vec<PathBuf> = std::fs::read_dir(dir)
                            .into_iter()
                            .flatten()
                            .flatten()
                            .map(|e| e.path())
                            .filter(|p| p.is_dir())
                            .filter(|p| !p.file_name().is_some_and(|f| f.to_string_lossy().starts_with('.')))
                            .collect();
                        subs.sort();
                        next.extend(subs);
                    }
                }
            }
            level = next;
        }
        level
    }
}

/// `@Development://{{.Repo}}` with the captures; an unknown name is an error.
pub fn fill(template: &str, caps: &BTreeMap<String, String>) -> Result<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(a) = rest.find("{{") {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find("}}") else {
            anyhow::bail!("an unclosed {{{{ in {template:?}");
        };
        let token = &rest[a..a + b + 2];
        let name = var_name(token).ok_or_else(|| anyhow::anyhow!("{token} is not a {{{{.Name}}}}"))?;
        let v = caps
            .get(name)
            .ok_or_else(|| anyhow::anyhow!("{token} is not in the path"))?;
        out.push_str(v);
        rest = &rest[a + b + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The text of a new config file, with comments.
pub fn template(rules: &[Rule], aliases: &BTreeMap<String, String>, commented: &BTreeMap<String, String>) -> String {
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
         # true: the watch opens each note once its summary is written.\n\
         # false: it names the note, and `o` opens it.\n\
         open = false\n\
         # The most of the dialogue sent, in bytes. Over it, the human's turns\n\
         # stay whole and the agent's are shortened, then removed from the middle.\n\
         # Unset: the model's own, meant to keep under its long-prompt price\n\
         # (gpt-6-luna 800000, claude-haiku-5-5 200000, any other 300000);\n\
         # set it only to send more or less than that, in bytes.\n\
         # limit_bytes =\n\
         \n\
         # The language and the headings of the sections come from the Session\n\
         # template in the Logbook: 4. Resources/Assets/Templates/Content/Session.md\n\
         # The instructions, from 4. Resources/Assets/System/Prompts/: see\n\
         # `harness prompt show`.\n\
         \n\
         [ui]\n\
         # false: no spinner, no ticking clock, no cursor movement;\n\
         # HARNESS_MOTION=0 does the same.\n\
         motion = true\n\
         \n\
         [claude]\n\
         # true: after the verdict, harness appends one record to the session's\n\
         # transcript, its tag: `claude --resume` shows #success, #failure or\n\
         # #wip. A tag of your own stays unless you replace it in the card.\n\
         # false: harness never writes a transcript.\n\
         tag = true\n\
         \n\
         [codex]\n\
         # false: `harness with codex` runs an interactive session with\n\
         # `--no-daemon`, in its own process, where the hooks see the launch.\n\
         # true: in Codex's shared background server, keeping `/rc`, `codex queue`\n\
         # and a task left running on exit; such a session is not recorded.\n\
         # Codex keeps some launches off the server anyway: --oss, --profile, -c.\n\
         shared_server = false\n\
         \n\
         # Project names. A rule names every directory its pattern matches, and\n\
         # what is inside it; each {{.Name}} is one path component. An alias names\n\
         # one directory. The deepest match wins; at the same depth an alias wins\n\
         # over a rule. `harness config check` reports two directories named alike.\n",
    );
    for r in rules {
        s.push_str(&format!(
            "\n[[projects]]\npath  = {}\nalias = {}\n",
            toml_str(&r.path),
            toml_str(&r.alias)
        ));
    }
    s.push_str("\n[aliases]\n");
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
        let rules = [rule(
            "~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}",
            "@Development://{{.Repo}}",
        )];
        let cfg: Config = toml::from_str(&template(&rules, &a, &BTreeMap::new())).unwrap();
        assert_eq!(cfg.projects, rules);
        assert_eq!(cfg.aliases["~/Reflection/Mindset"], "@Mindset");
        assert!(!cfg.track_all);
        assert_eq!(cfg.summary.model(), "gpt-6-luna");
        assert_eq!(cfg.summary.effort, "max");
        assert_eq!(cfg.summary.retry_delays, [0, 10, 60]);
        assert!(cfg.summary.wait);
        assert_eq!(cfg.summary.deadline_seconds, 300);
        assert_eq!(cfg.summary.limit_bytes, None);
        assert_eq!(cfg.summary.limit_bytes(0), 800_000, "gpt-6-luna by default");
        let haiku = Summary {
            provider: "anthropic".into(),
            model: "claude-haiku-5-5".into(),
            ..Summary::default()
        };
        assert_eq!(haiku.limit_bytes(1000), 200_000);
        assert_eq!(
            haiku.limit_bytes(30_000),
            200_000 - (30_000 - 4096),
            "a large prompt takes from the dialogue"
        );
        let dated = Summary {
            model: "claude-haiku-5-5-20261101".into(),
            ..haiku.clone()
        };
        assert_eq!(dated.limit_bytes(0), 200_000, "matched by the start of the id");
        let opus = Summary {
            provider: "anthropic".into(),
            ..Summary::default()
        };
        assert_eq!(opus.limit_bytes(0), 300_000);
        let set: Config = toml::from_str("[summary]\nmodel = \"claude-haiku-5-5\"\nlimit_bytes = 50000\n").unwrap();
        assert_eq!(set.summary.limit_bytes(30_000), 50_000, "the config wins, as is");
        assert!(cfg.ui.motion);
        assert!(!cfg.summary.open);
        assert!(!cfg.codex.shared_server);
        assert!(cfg.claude.tag, "on by default");
        let off: Config = toml::from_str("[claude]\ntag = false\n").unwrap();
        assert!(!off.claude.tag);
        let kept: Config = toml::from_str("[codex]\nshared_server = true\n[summary]\nopen = true\n").unwrap();
        assert!(kept.codex.shared_server && kept.summary.open);
        let old: Config = toml::from_str("track_all = false\n").unwrap();
        assert!(
            !old.codex.shared_server && !old.summary.open && old.claude.tag,
            "a config of 0.2.1 reads as before"
        );
    }

    fn rule(path: &str, alias: &str) -> Rule {
        Rule {
            path: path.into(),
            alias: alias.into(),
        }
    }

    #[test]
    fn rules_name_projects_by_pattern_and_survive_a_transfer() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Development");
        let old = root.join("public/lifeosm/harness");
        let moved = root.join("private/octolab/harness");
        let fork = root.join("contrib/golang/tools");
        for d in [&old, &moved, &fork, &root.join("Development2/x/y/z")] {
            std::fs::create_dir_all(d.join("src")).unwrap();
        }
        let r = root.display().to_string();
        let mut cfg = Config {
            projects: vec![
                rule(
                    &format!("{r}/{{{{.Visibility}}}}/{{{{.Owner}}}}/{{{{.Repo}}}}"),
                    "@Development://{{.Repo}}",
                ),
                rule(
                    &format!("{r}/contrib/{{{{.Owner}}}}/{{{{.Repo}}}}"),
                    "@Development://{{.Owner}}/{{.Repo}}",
                ),
            ],
            ..Config::default()
        };
        cfg.aliases.insert(r.clone(), "@Development".into());
        assert_eq!(cfg.project(&old.join("src")), "@Development://harness");
        assert_eq!(
            cfg.project(&moved),
            "@Development://harness",
            "another owner, the same project"
        );
        assert_eq!(
            cfg.project(&fork),
            "@Development://golang/tools",
            "the more literal rule wins"
        );
        assert_eq!(
            cfg.project(&root.join("public")),
            "@Development",
            "the root alias for the folders"
        );
        assert_eq!(
            cfg.project(&dir.path().join("Development2/x/y/z")),
            dir.path().join("Development2/x/y/z").display().to_string()
        );
        // An explicit alias of the same depth wins over the rule.
        cfg.aliases.insert(old.display().to_string(), "@Harness".into());
        assert_eq!(cfg.project(&old.join("src")), "@Harness");
        cfg.aliases.remove(&old.display().to_string());
        // Two checkouts named alike are reported, with their paths.
        let c = cfg.collisions();
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c["@Development://harness"].len(), 2);
        assert!(
            cfg.check()
                .iter()
                .any(|l| l.contains("@Development://harness names 2 directories"))
        );
    }

    #[test]
    fn a_symlinked_root_matches_too() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("Volumes/dev");
        std::fs::create_dir_all(real.join("public/me/repo")).unwrap();
        let link = dir.path().join("Development");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let cfg = Config {
            projects: vec![rule(
                &format!("{}/{{{{.V}}}}/{{{{.O}}}}/{{{{.Repo}}}}", link.display()),
                "@D://{{.Repo}}",
            )],
            ..Config::default()
        };
        assert_eq!(cfg.project(&link.join("public/me/repo")), "@D://repo");
        assert_eq!(cfg.project(&real.join("public/me/repo")), "@D://repo");
    }

    #[test]
    fn broken_rules_are_reported() {
        let cfg = Config {
            projects: vec![
                rule("~/Development/{{.Owner}}-x/{{.Repo}}", "@D://{{.Repo}}"),
                rule("~/Development/{{.Owner}}/{{.Repo}}", "@D://{{.Name}}"),
                rule("~/Development/plain", "@D"),
            ],
            ..Config::default()
        };
        let problems = cfg.check();
        assert_eq!(problems.len(), 3, "{problems:#?}");
        assert!(problems[0].contains("a name is a whole component"));
        assert!(problems[1].contains("{{.Name}} is not in the path"));
        assert!(problems[2].contains("use [aliases]"));
    }

    #[test]
    fn a_tie_between_rules_goes_to_the_one_written_first() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Development");
        let repo = root.join("public/lifeosm/harness");
        std::fs::create_dir_all(&repo).unwrap();
        let r = root.display().to_string();
        let a = rule(
            &format!("{r}/{{{{.Visibility}}}}/{{{{.Owner}}}}/{{{{.Repo}}}}"),
            "@a://{{.Repo}}",
        );
        let b = rule(
            &format!("{r}/{{{{.Group}}}}/{{{{.Org}}}}/{{{{.Name}}}}"),
            "@b://{{.Name}}",
        );
        let cfg = |rules: Vec<Rule>| Config {
            projects: rules,
            ..Config::default()
        };
        // The same depth and the same literals: the order in the file decides.
        assert_eq!(cfg(vec![a.clone(), b.clone()]).project(&repo), "@a://harness");
        assert_eq!(cfg(vec![b.clone(), a.clone()]).project(&repo), "@b://harness");
        // More literal components win before the order is asked.
        let public = rule(
            &format!("{r}/public/{{{{.Owner}}}}/{{{{.Repo}}}}"),
            "@public://{{.Repo}}",
        );
        assert_eq!(cfg(vec![a, b, public]).project(&repo), "@public://harness");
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
