//! `harness init` and `harness hooks`: the config, the Logbook and the hooks.

use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

use crate::config::{self, Config, Rule};
use crate::paths;
use crate::report::{self, Edit, Row, State, Step};
use crate::state;
use crate::template;
use crate::ui;

const SECTIONS: [(&str, &str, &str); 7] = [
    (
        "1. Stream",
        "Stream",
        "The stream of incoming information: notes of sessions with agents.",
    ),
    ("2. Projects", "Projects", "Active commitments."),
    (
        "3. Areas",
        "Areas",
        "Areas of responsibility: roles with a standard but no finish line.",
    ),
    (
        "4. Resources",
        "Resources",
        "Useful resources: references, templates, collections, databases.",
    ),
    (
        "5. Knowledge",
        "Knowledge",
        "Distilled knowledge: what outlived its context.",
    ),
    (
        "6. Legacy",
        "Legacy",
        "The trace of what was lived: finished, outdated, let go.",
    ),
    (
        "7. Essentials",
        "Essentials",
        "The foundation: what cannot be put down.",
    ),
];

pub const EVENTS: [&str; 3] = ["SessionStart", "Stop", "SubagentStart"];

/// The name `/hooks` in Codex shows for each hook, and the spinner text in Claude Code.
pub const STATUS: &str = "LifeOS Harness";

/// What `harness init` reads and writes, and how it draws.
pub struct Ctx {
    pub home: PathBuf,
    pub fetch: PathBuf,
    pub config: PathBuf,
    pub agents: [(&'static str, PathBuf); 3],
    /// The harness the hook commands run, or why there is none.
    pub bin: std::result::Result<String, String>,
    /// Whether to install the hooks; `--no-hooks` only checks them.
    pub hooks: bool,
    pub yes: bool,
    pub mode: ui::Mode,
}

/// The terminal `harness init` talks to; tests talk instead.
pub trait Term {
    /// Whether a human can answer: stdin is a terminal.
    fn interactive(&self) -> bool;
    fn line(&mut self, s: &str);
    /// Shows `prompt` and reads yes or no; Enter gives `default`.
    fn confirm(&mut self, prompt: &str, default: bool) -> Result<bool>;
    /// Whether a key for `provider` is stored or set.
    fn has_key(&self, provider: &str) -> bool;
}

struct Console;

impl Term for Console {
    fn interactive(&self) -> bool {
        std::io::stdin().is_terminal()
    }

    fn line(&mut self, s: &str) {
        println!("{s}");
    }

    fn confirm(&mut self, prompt: &str, default: bool) -> Result<bool> {
        let mut out = std::io::stdout();
        write!(out, "{prompt}")?;
        out.flush()?;
        let mut s = String::new();
        std::io::stdin().lock().read_line(&mut s)?;
        let a = s.trim().to_lowercase();
        Ok(if a.is_empty() { default } else { a.starts_with('y') })
    }

    fn has_key(&self, provider: &str) -> bool {
        crate::keys::source(provider).is_some()
    }
}

/// The mode of this terminal, without styles when stdout is not one.
fn stdout_mode() -> ui::Mode {
    ui::for_output(ui::mode(), std::io::stdout().is_terminal())
}

pub fn run(yes: bool, no_hooks: bool) -> Result<()> {
    let ctx = Ctx {
        home: paths::home(),
        fetch: fetch_toml(),
        config: paths::config_file(),
        agents: settings(),
        bin: hook_bin().map_err(|e| format!("{e:#}")),
        hooks: !no_hooks,
        yes,
        mode: stdout_mode(),
    };
    execute(&ctx, &mut Console)
}

/// `harness init`: an ask block when there is a decision, a result block,
/// and a next block of the steps harness checked are still open.
pub fn execute(ctx: &Ctx, term: &mut dyn Term) -> Result<()> {
    let m = ctx.mode;
    term.line(&report::header(m, "init"));
    term.line("");
    let mut shown = Vec::new();
    let mut rows = vec![match config_step(ctx, term, &mut shown) {
        Ok(r) => r,
        Err(e) => Row::new("config", State::Failed, paths::abbrev(&ctx.config)).loud("error", format!("{e:#}")),
    }];
    let cfg = match Config::load_from(&ctx.config) {
        Ok(c) => c,
        Err(e) => {
            if rows[0].state != State::Failed {
                rows[0] = Row::new("config", State::Failed, paths::abbrev(&ctx.config)).loud("error", format!("{e:#}"));
            }
            return finish(term, m, &rows, &[]);
        }
    };
    for problem in cfg.check() {
        if !shown.contains(&problem) {
            rows[0] = rows[0].clone().loud("problem", problem);
        }
    }
    let memory = paths::expand_in(&ctx.home, &cfg.memory);
    rows.push(match logbook(&memory) {
        Ok(0) => Row::new("logbook", State::Unchanged, paths::abbrev(&memory)),
        Ok(n) => Row::new(
            "logbook",
            State::Created,
            format!("{} · {}", paths::abbrev(&memory), ui::count(n, "file", "files")),
        ),
        Err(e) => Row::new("logbook", State::Failed, paths::abbrev(&memory)).loud("error", format!("{e:#}")),
    });
    let mut hooks = Vec::new();
    if ctx.hooks {
        hooks = install_all(&ctx.agents, &ctx.bin);
        rows.extend(hooks.iter().map(hook_row));
    }
    let mut steps = Vec::new();
    if !term.has_key(&cfg.summary.provider) {
        steps.push(Step {
            command: format!("harness key set {}", cfg.summary.provider),
            why: "store a key for the summaries".into(),
        });
    }
    let mut disabled = false;
    let stale: Vec<&str> = ctx
        .agents
        .iter()
        .filter(|(agent, path)| {
            ctx.bin.as_ref().is_ok_and(|b| match check(agent, path, b) {
                Check::SwitchedOff => {
                    disabled = true;
                    false
                }
                Check::Installed => false,
                _ => true,
            })
        })
        .map(|(agent, _)| agent_name(agent))
        .collect();
    if !stale.is_empty() {
        steps.push(Step {
            command: "harness hooks install".into(),
            why: format!("the hooks of {} are missing or out of date", stale.join(", ")),
        });
    }
    if disabled {
        steps.push(Step {
            command: "Antigravity".into(),
            why: "the harness definition is disabled in hooks.json".into(),
        });
    }
    steps.extend(codex_review(&hooks));
    steps.push(Step {
        command: "harness with agy".into(),
        why: "start a tracked session (or `harness with codex`)".into(),
    });
    finish(term, m, &rows, &steps)
}

/// Prints the result and next blocks; a failed row fails the command.
fn finish(term: &mut dyn Term, m: ui::Mode, rows: &[Row], steps: &[Step]) -> Result<()> {
    for l in report::rows(m, rows) {
        term.line(&l);
    }
    if !steps.is_empty() {
        term.line("");
        for l in report::next(m, steps) {
            term.line(&l);
        }
    }
    let failed = rows.iter().filter(|r| r.state == State::Failed).count();
    if failed > 0 {
        bail!("{} failed; see above", ui::count(failed, "step", "steps"));
    }
    Ok(())
}

/// Writes a new config, or offers the proposal to the one there.
fn config_step(ctx: &Ctx, term: &mut dyn Term, shown: &mut Vec<String>) -> Result<Row> {
    // The Logbook harness itself makes is no vault to name a rule after.
    let memory = Config::load_from(&ctx.config).unwrap_or_default().memory;
    let proposal = propose(&ctx.home, &ctx.fetch, &paths::expand_in(&ctx.home, &memory));
    if ctx.config.exists() {
        return update_config(ctx, term, &proposal, shown);
    }
    let names = names(proposal.rules.len(), proposal.aliases.len());
    let empty = proposal.rules.is_empty() && proposal.aliases.is_empty();
    let take = ctx.yes
        || empty
        || (term.interactive() && {
            let title = format!("Project names · {} (new)", paths::abbrev(&ctx.config));
            let would = config::template(&proposal.rules, &proposal.aliases, &BTreeMap::new());
            let problems = toml::from_str::<Config>(&would).map(|c| c.check()).unwrap_or_default();
            ask(
                term,
                ctx.mode,
                &title,
                &proposal_items(ctx.mode, &proposal, &[], &problems),
            )?;
            shown.extend(problems);
            let q = "Use them? Without a yes, the aliases go in as comments and the rules are left out.";
            let yes = term.confirm(&report::question(ctx.mode, q, true), true)?;
            term.line("");
            yes
        });
    let text = if take {
        config::template(&proposal.rules, &proposal.aliases, &BTreeMap::new())
    } else {
        config::template(&[], &BTreeMap::new(), &proposal.aliases)
    };
    paths::write_atomic(&ctx.config, &text)?;
    let row = Row::new("config", State::Created, paths::abbrev(&ctx.config));
    Ok(if take {
        row.sub("names", names)
    } else {
        row.sub("names", "none; the proposed aliases are there as comments")
    })
}

/// Prints the ask block and a blank line before the question's answer is
/// taken, so the result block starts apart from it.
fn ask(term: &mut dyn Term, m: ui::Mode, title: &str, items: &[String]) -> Result<()> {
    for l in report::ask(m, title, items) {
        term.line(&l);
    }
    Ok(())
}

/// `3 rules, 1 alias`.
fn names(rules: usize, aliases: usize) -> String {
    match (rules, aliases) {
        (0, a) => ui::count(a, "alias", "aliases"),
        (r, 0) => ui::count(r, "rule", "rules"),
        (r, a) => format!(
            "{}, {}",
            ui::count(r, "rule", "rules"),
            ui::count(a, "alias", "aliases")
        ),
    }
}

/// How many entries of a list the ask block shows before it counts the rest.
const SAMPLES: usize = 5;

/// The items of the ask block: what is added and dropped, a few of each
/// with a count of the rest, and the problems the result would have.
fn proposal_items(m: ui::Mode, add: &Proposal, drop: &[(String, String)], problems: &[String]) -> Vec<String> {
    let more = m.pick("…", "...");
    let mut out = Vec::new();
    let mut added: Vec<(String, String)> = add.rules.iter().map(|r| (r.alias.clone(), r.path.clone())).collect();
    added.extend(add.aliases.iter().map(|(k, v)| (v.clone(), k.clone())));
    let width = added
        .iter()
        .take(SAMPLES)
        .map(|(a, _)| a.chars().count())
        .chain(drop.iter().take(SAMPLES).map(|(_, a)| a.chars().count()))
        .max()
        .unwrap_or(0);
    let line = |sign: &str, alias: &str, dir: &str| {
        let pad = " ".repeat(width - alias.chars().count());
        format!("  {sign} {alias}{pad}   {dir}")
    };
    if !added.is_empty() {
        out.push(format!("add   {}", names(add.rules.len(), add.aliases.len())));
        for (alias, dir) in added.iter().take(SAMPLES) {
            out.push(line("+", alias, dir));
        }
        if added.len() > SAMPLES {
            out.push(format!("  + {more} and {} more", added.len() - SAMPLES));
        }
    }
    if !drop.is_empty() {
        out.push(format!(
            "drop  {} the rules give anyway; their names stay",
            ui::count(drop.len(), "alias", "aliases")
        ));
        for (dir, alias) in drop.iter().take(SAMPLES) {
            out.push(line("-", alias, dir));
        }
        if drop.len() > SAMPLES {
            out.push(format!("  - {more} and {} more", drop.len() - SAMPLES));
        }
    }
    for p in problems {
        out.push(format!("check {p}"));
    }
    out
}

/// Project names harness proposes: rules for the folders that hold
/// checkouts and an alias for each such folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proposal {
    pub rules: Vec<Rule>,
    pub aliases: BTreeMap<String, String>,
}

/// `$XDG_CONFIG_HOME/maintainer/fetch.toml`, the maintainer workspace.
fn fetch_toml() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| paths::home().join(".config"))
        .join("maintainer")
        .join("fetch.toml")
}

fn shown(home: &Path, p: &Path) -> String {
    match p.strip_prefix(home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

/// Reads the layout from the maintainer's `fetch.toml` when it exists,
/// otherwise from the folders it finds: `~/Development/<group>/<owner>/<repo>`,
/// the Reflection vaults, Sparkle.
pub fn propose(home: &Path, fetch: &Path, logbook: &Path) -> Proposal {
    let mut p = Proposal::default();
    let expand = |s: &str| match s.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(s),
    };
    let workspace = std::fs::read_to_string(fetch)
        .ok()
        .and_then(|t| toml::from_str::<toml::Value>(&t).ok());
    let mut roots: Vec<(PathBuf, String)> = Vec::new();
    if let Some(w) = &workspace {
        let ws = w.get("workspace");
        let root = ws.and_then(|t| t.get("root")).and_then(|v| v.as_str()).map(expand);
        let layout = ws.and_then(|t| t.get("path")).and_then(|v| v.as_str()).unwrap_or("");
        if let Some(root) = root
            && !layout.is_empty()
        {
            roots.push((root.clone(), layout.to_string()));
            let repos = w.get("repos").and_then(|r| r.as_array()).cloned().unwrap_or_default();
            let mut contrib = false;
            for r in &repos {
                let Some(path) = r.get("path").and_then(|v| v.as_str()).map(expand) else {
                    continue;
                };
                if let Ok(rest) = path.strip_prefix(root.join("contrib")) {
                    contrib |= rest.components().count() == 2;
                } else if !path.starts_with(&root) && !path.starts_with(home.join("Reflection")) {
                    let name = file_name(&path).trim_start_matches('.').to_string();
                    if !name.is_empty() {
                        p.aliases.insert(shown(home, &path), format!("@{name}"));
                    }
                }
            }
            if contrib {
                roots.push((root.clone(), "contrib/{{.Owner}}/{{.Repo}}".into()));
            }
        }
    }
    if roots.is_empty() {
        let dev = home.join("Development");
        let found = subdirs(&dev)
            .iter()
            .flat_map(|g| subdirs(g))
            .flat_map(|o| subdirs(&o))
            .any(|r| r.join(".git").exists());
        if found {
            roots.push((dev, "{{.Visibility}}/{{.Owner}}/{{.Repo}}".into()));
        }
    }
    for (root, layout) in &roots {
        let name = file_name(root);
        let last = layout.rsplit('/').next().unwrap_or("{{.Repo}}");
        p.rules.push(Rule {
            path: format!("{}/{layout}", shown(home, root)),
            alias: format!("@{name}://{last}"),
        });
        p.aliases.insert(shown(home, root), format!("@{name}"));
    }
    let reflection = home.join("Reflection");
    if subdirs(&reflection).iter().any(|d| d != logbook) {
        p.rules.push(Rule {
            path: format!("{}/{{{{.Name}}}}", shown(home, &reflection)),
            alias: "@{{.Name}}".into(),
        });
    }
    let sparkle = home.join("Documents").join("Sparkle");
    if sparkle.is_dir() {
        p.aliases.insert(shown(home, &sparkle), "@Sparkle".into());
    }
    p
}

/// Offers the rules to a config that exists: what to add, and the explicit
/// aliases a rule would give anyway. Nothing is written without a yes, and
/// the problems the result would have are shown before it is asked.
fn update_config(ctx: &Ctx, term: &mut dyn Term, proposal: &Proposal, shown: &mut Vec<String>) -> Result<Row> {
    let path = ctx.config.as_path();
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let cfg = Config::load_from(path)?;
    let add = Proposal {
        rules: proposal
            .rules
            .iter()
            .filter(|r| !cfg.projects.iter().any(|c| c.path == r.path))
            .cloned()
            .collect(),
        aliases: proposal
            .aliases
            .iter()
            .filter(|(k, _)| !cfg.aliases.contains_key(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    };
    let mut after = cfg.clone();
    after.projects.extend(add.rules.iter().cloned());
    after.aliases.extend(add.aliases.clone());
    let mut drop = Vec::new();
    for (dir, alias) in &cfg.aliases {
        let mut without = after.clone();
        without.aliases.remove(dir);
        let d = paths::expand_in(&ctx.home, dir);
        if without
            .resolve(&d)
            .is_some_and(|m| m.rule.is_some() && &m.alias == alias)
        {
            drop.push((dir.clone(), alias.clone()));
        }
    }
    if add.rules.is_empty() && add.aliases.is_empty() && drop.is_empty() {
        return Ok(Row::new("config", State::Unchanged, paths::abbrev(path)));
    }
    let mut want = after;
    for (k, _) in &drop {
        want.aliases.remove(k);
    }
    let added = (!add.rules.is_empty() || !add.aliases.is_empty()).then(|| names(add.rules.len(), add.aliases.len()));
    let dropped = (!drop.is_empty()).then(|| ui::count(drop.len(), "alias", "aliases"));
    // `add 3 rules, 1 alias; drop 142 aliases`, or what was done.
    let say = |a: &str, d: &str, sep: &str| {
        let parts: Vec<String> = [
            added.as_ref().map(|x| a.replace('_', x)),
            dropped.as_ref().map(|x| d.replace('_', x)),
        ]
        .into_iter()
        .flatten()
        .collect();
        parts.join(sep)
    };
    let take = if ctx.yes {
        true
    } else if term.interactive() {
        let problems = want.check();
        let title = format!("Project names · {}", paths::abbrev(path));
        ask(
            term,
            ctx.mode,
            &title,
            &proposal_items(ctx.mode, &add, &drop, &problems),
        )?;
        shown.extend(problems);
        let q = "Write this? The old config is kept as a backup.";
        let yes = term.confirm(&report::question(ctx.mode, q, false), false)?;
        term.line("");
        yes
    } else {
        false
    };
    if !take {
        return Ok(Row::new("config", State::Skipped, paths::abbrev(path))
            .sub("proposal", say("add _", "drop _", "; "))
            .sub("write it", "harness init --yes"));
    }
    let new = edit_config(&text, &add, &drop)?;
    let got = toml::from_str::<Config>(&new).context("the edited config does not parse")?;
    // Everything else must read exactly as before.
    if serde_json::to_value(&got)? != serde_json::to_value(&want)? {
        bail!("the config could not be edited safely; add the lines above by hand");
    }
    let backup = paths::backup(&backups(), &file_name(path), text.as_bytes(), mode_of(path))
        .with_context(|| format!("back up {}; the config is left as it was", paths::abbrev(path)))?;
    paths::write_atomic(path, &new)?;
    let done = say("_ added", "_ dropped", ", ");
    Ok(Row::new("config", State::Changed, done)
        .sub("file", paths::abbrev(path))
        .sub("backup", paths::abbrev(&backup)))
}

/// The config text with the rules before `[aliases]`, the new aliases at its
/// top and the dropped ones taken out; every other line stays as it is.
pub fn edit_config(text: &str, add: &Proposal, drop: &[(String, String)]) -> Result<String> {
    let rules: String = add
        .rules
        .iter()
        .map(|r| {
            format!(
                "[[projects]]\npath  = {}\nalias = {}\n\n",
                toml_str(&r.path),
                toml_str(&r.alias)
            )
        })
        .collect();
    let aliases: String = add
        .aliases
        .iter()
        .map(|(k, v)| format!("{} = {}\n", toml_str(k), toml_str(v)))
        .collect();
    let mut out = String::new();
    let mut section = String::new();
    let mut placed = false;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        // A table header, without the comment it may carry.
        let head = t.split('#').next().unwrap_or("").trim();
        if head.starts_with('[') {
            section = head.replace(' ', "");
        }
        if section == "[aliases]" && head.starts_with('[') && !placed {
            out.push_str(&rules);
            out.push_str(line);
            out.push_str(&aliases);
            placed = true;
            continue;
        }
        if section == "[aliases]"
            && !t.starts_with('#')
            && let Ok(v) = toml::from_str::<BTreeMap<String, String>>(t)
            && v.iter().any(|(k, a)| drop.iter().any(|(dk, da)| dk == k && da == a))
        {
            continue;
        }
        out.push_str(line);
    }
    if !placed {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
        out.push_str(&rules);
        out.push_str("[aliases]\n");
        out.push_str(&aliases);
    }
    Ok(out)
}

fn toml_str(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

/// Creates the top level of a Sparkle vault. Never overwrites a file.
pub fn logbook(dir: &Path) -> Result<usize> {
    let mut made = 0;
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Logbook")
        .to_string();
    let mut moc = String::new();
    for (folder, title, about) in SECTIONS {
        let d = dir.join(folder);
        std::fs::create_dir_all(&d)?;
        let short = about
            .split(':')
            .next()
            .unwrap_or(about)
            .trim_end_matches('.')
            .to_lowercase();
        moc.push_str(&format!("- [[{folder}/README|{title}]] ⋅ {short}.\n"));
        let readme = format!(
            "---\nuid: {}\naliases:\n  - {title}\ntags:\n  - type/section\nremind me:\n---\n\n# {title}\n[[README|{name}]]\n\n{about}\n",
            uuid::Uuid::new_v4()
        );
        made += create_new(&d.join("README.md"), &readme)? as usize;
    }
    let root = format!(
        "---\nuid: {}\naliases:\n  - {name}\ntags:\n  - type/section\nremind me:\n---\n\n# {name}\n\nA log of sessions with agents: the verdict of the human, the context and the summary.\n\n## Map of content\n\n{moc}\n[^template]: [[Section v1]]\n",
        uuid::Uuid::new_v4()
    );
    made += create_new(&dir.join("README.md"), &root)? as usize;
    for rel in [template::HEAD, template::STABLE] {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap_or(dir))?;
        made += create_new(&p, template::BUILTIN)? as usize;
    }
    Ok(made)
}

fn create_new(path: &Path, content: &str) -> Result<bool> {
    if path.exists() {
        return Ok(false);
    }
    std::fs::write(path, content).with_context(|| format!("write {}", path.display()))?;
    Ok(true)
}

/// The mode of a file, for its copy; a private one if it cannot be read.
fn mode_of(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).map_or(0o600, |m| m.permissions().mode())
}

/// Where the copies of the files harness changes are kept.
fn backups() -> PathBuf {
    paths::state_dir().join("backups")
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && !file_name(p).starts_with('.'))
        .collect();
    v.sort();
    v
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// The path of harness that survives an upgrade: the `harness` on `PATH` that
/// is this binary (Homebrew's `/opt/homebrew/bin/harness`, not the versioned
/// Cellar file it links to), else this binary itself.
pub fn stable_exe(exe: &Path, path: Option<&std::ffi::OsStr>) -> PathBuf {
    let real = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    for dir in path.map(std::env::split_paths).into_iter().flatten() {
        let candidate = dir.join("harness");
        if candidate.is_absolute() && candidate.canonicalize().is_ok_and(|c| c == real) {
            return candidate;
        }
    }
    real
}

fn is_ours(hook: &Value) -> bool {
    let cmd = hook["command"].as_str().unwrap_or("");
    let mut parts = cmd.split_whitespace();
    let bin = parts.next().unwrap_or("");
    bin.rsplit('/').next() == Some("harness") && parts.next() == Some("hook")
}

/// The handler harness puts into each event.
fn handler(command: &str) -> Value {
    json!({"type": "command", "command": command, "timeout": 10, "statusMessage": STATUS})
}

/// Puts the harness hooks into a hooks object. A harness handler already
/// there is updated where it stands: Codex keys the trust of a hook by its
/// event, its group and its handler index (`discovery.rs` at rust-v0.172.0),
/// so moving or removing one would untrust it and every hook after it. Only
/// its type and command are set; whatever else it has, or lacks, stays,
/// since Codex hashes that too. A second harness handler in an event is
/// updated as well, not removed: removing it would move the hooks after it,
/// and the hooks are idempotent. An event without a harness handler that
/// runs on every occurrence, none at all or one under a narrower matcher,
/// gets one in a group of its own at the end. An event that is not a list is an
/// error, and the caller writes nothing.
pub fn add_hooks(hooks: &mut Map<String, Value>, command: &str) -> Result<()> {
    let agent = command.rsplit(' ').next().unwrap_or("");
    if let Some(e) = EVENTS
        .iter()
        .find(|e| hooks.get(**e).is_some_and(|v| !v.is_null() && !v.is_array()))
    {
        bail!("hooks.{e} is not a list; fix it by hand, then run this again");
    }
    for event in EVENTS {
        let list = hooks.entry(event).or_insert(Value::Null);
        if list.is_null() {
            *list = json!([]);
        }
        let Some(groups) = list.as_array_mut() else { continue };
        let mut seen = false;
        for g in groups.iter_mut() {
            let all = for_every(agent, event, g);
            let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
                continue;
            };
            for h in hs.iter_mut().filter(|h| is_ours(h)) {
                // One under a narrower matcher stays, and gets company.
                seen |= all;
                if let Some(o) = h.as_object_mut() {
                    o.insert("type".into(), json!("command"));
                    o.insert("command".into(), json!(command));
                }
            }
        }
        if !seen {
            groups.push(json!({"hooks": [handler(command)]}));
        }
    }
    Ok(())
}

/// Whether a group's hooks run on every occurrence of the event: no
/// matcher, `""` or `"*"`; `null` too in Codex, which reads it as none
/// (Claude Code documents no `null`). `Stop` takes no matcher in either.
fn for_every(agent: &str, event: &str, group: &Value) -> bool {
    if event == "Stop" {
        return true;
    }
    match group.get("matcher") {
        None => true,
        Some(Value::String(m)) => m.is_empty() || m == "*",
        Some(Value::Null) => agent == "codex",
        Some(_) => false,
    }
}

/// Removes every harness hook; drops groups and events left empty.
pub fn remove_hooks(hooks: &mut Map<String, Value>) -> usize {
    let mut removed = 0;
    for (_, groups) in hooks.iter_mut() {
        let Some(groups) = groups.as_array_mut() else { continue };
        for g in groups.iter_mut() {
            if let Some(hs) = g["hooks"].as_array_mut() {
                let before = hs.len();
                hs.retain(|h| !is_ours(h));
                removed += before - hs.len();
            }
        }
        groups.retain(|g| g["hooks"].as_array().is_none_or(|h| !h.is_empty()));
    }
    hooks.retain(|_, v| v.as_array().is_none_or(|a| !a.is_empty()));
    removed
}

// Antigravity uses a named definition and flat event lists. Never replace
// the definition as a whole: it may be disabled or contain other handlers.
const AGY_EVENTS: [&str; 3] = ["SessionStart", "PreInvocation", "Stop"];

fn section(agent: &str) -> &'static str {
    if agent == "agy" { "harness" } else { "hooks" }
}

fn agy_handler(h: &Value) -> bool {
    is_ours(h) && h["command"].as_str().is_some_and(|cmd| cmd.ends_with(" hook agy"))
}

fn add_agy(hooks: &mut Map<String, Value>, command: &str) -> Result<bool> {
    let mut had = false;
    for event in AGY_EVENTS {
        let list = hooks
            .entry(event)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .with_context(|| format!("harness.{event} is not a list"))?;
        let mut found = false;
        for h in list.iter_mut().filter(|h| agy_handler(h)) {
            h["type"] = json!("command");
            h["command"] = json!(command);
            found = true;
        }
        had |= found;
        if !found {
            list.push(json!({"type":"command", "command":command, "timeout":10}));
        }
    }
    Ok(had)
}

fn remove_agy(hooks: &mut Map<String, Value>) -> usize {
    let mut removed = 0;
    for event in AGY_EVENTS {
        if let Some(list) = hooks.get_mut(event).and_then(Value::as_array_mut) {
            let before = list.len();
            list.retain(|h| !agy_handler(h));
            removed += before - list.len();
            if before > 0 && list.is_empty() {
                hooks.remove(event);
            }
        }
    }
    removed
}

/// Changes the named hooks object of a settings file. The file is written, after
/// a copy of it, only when its value changes: a file formatted by hand that
/// already says the same is left as it is.
fn edit_json(path: &Path, section: &str, f: impl FnOnce(&mut Map<String, Value>) -> Result<()>) -> Result<Edit> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}".into(),
        Err(e) => return Err(e).with_context(|| format!("read {}", paths::abbrev(path))),
    };
    let mut root: Value = serde_json::from_str(&text).with_context(|| format!("parse {}", paths::abbrev(path)))?;
    let before = root.clone();
    let obj = root
        .as_object_mut()
        .with_context(|| format!("{} is not an object", paths::abbrev(path)))?;
    // An empty `hooks` the file had stays; one this left empty goes.
    let had_empty = obj.get(section).and_then(Value::as_object).is_some_and(Map::is_empty);
    let hooks = obj.entry(section).or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .with_context(|| format!("{section} in {} is not an object", paths::abbrev(path)))?;
    f(hooks).with_context(|| paths::abbrev(path))?;
    if hooks.is_empty() && !had_empty {
        obj.remove(section);
    }
    if root == before {
        return Ok(Edit {
            state: State::Unchanged,
            backup: None,
        });
    }
    let new = serde_json::to_string_pretty(&root)? + "\n";
    let mut backup = None;
    if path.exists() {
        backup = Some(
            paths::backup(
                &backups(),
                &if section == "harness" {
                    format!("agy-{}", file_name(path))
                } else {
                    file_name(path)
                },
                text.as_bytes(),
                mode_of(path),
            )
            .with_context(|| format!("back up {}; it is left as it was", paths::abbrev(path)))?,
        );
    }
    paths::write_atomic(path, &new)?;
    Ok(Edit {
        state: if backup.is_some() {
            State::Changed
        } else {
            State::Created
        },
        backup,
    })
}

/// What `hooks install` or `hooks uninstall` did to the hooks of one agent.
#[derive(Debug, Clone, PartialEq)]
pub struct HookStep {
    pub agent: &'static str,
    pub path: PathBuf,
    /// `created` where there were none, `updated`, `removed`, `unchanged`,
    /// or `skipped` for a file that does not exist.
    pub state: State,
    pub backup: Option<PathBuf>,
    pub command: String,
    pub removed: usize,
    /// Whether other hooks are left in the file after harness's went.
    pub others: bool,
}

/// The settings file of each agent.
fn settings() -> [(&'static str, PathBuf); 3] {
    [
        ("agy", paths::agy_hooks()),
        ("codex", paths::codex_hooks()),
        ("claude", paths::claude_settings()),
    ]
}

/// Puts the hooks of one agent, `<bin> hook <agent>`, into its settings.
fn install_one(agent: &'static str, path: &Path, bin: &str) -> Result<HookStep> {
    let command = format!("{bin} hook {agent}");
    let mut had = false;
    let edit = edit_json(path, section(agent), |h| {
        if agent == "agy" {
            had = add_agy(h, &command)?;
            return Ok(());
        }
        had = h
            .values()
            .flat_map(|g| g.as_array().into_iter().flatten())
            .any(|g| g["hooks"].as_array().is_some_and(|hs| hs.iter().any(is_ours)));
        add_hooks(h, &command)
    })?;
    let state = match edit.state {
        State::Unchanged => State::Unchanged,
        _ if had => State::Updated,
        _ => State::Created,
    };
    Ok(HookStep {
        agent,
        path: path.to_path_buf(),
        state,
        backup: edit.backup,
        command,
        removed: 0,
        others: true,
    })
}

/// Takes the harness hooks out of the settings of one agent.
fn uninstall_one(agent: &'static str, path: &Path) -> Result<HookStep> {
    let mut step = HookStep {
        agent,
        path: path.to_path_buf(),
        state: State::Skipped,
        backup: None,
        command: String::new(),
        removed: 0,
        others: false,
    };
    if !path.exists() {
        return Ok(step);
    }
    let edit = edit_json(path, section(agent), |h| {
        step.removed = if agent == "agy" { remove_agy(h) } else { remove_hooks(h) };
        step.others = !h.is_empty();
        Ok(())
    })?;
    step.state = if edit.state == State::Unchanged {
        State::Unchanged
    } else {
        State::Removed
    };
    step.backup = edit.backup;
    Ok(step)
}

/// The path of this harness for the hook commands.
fn hook_bin() -> Result<String> {
    let exe = stable_exe(&std::env::current_exe()?, std::env::var_os("PATH").as_deref());
    let s = exe.display().to_string();
    if s.contains(' ') {
        bail!("the path of harness has a space: {s}");
    }
    Ok(s)
}

/// How the harness hooks of one agent stand against what `install` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// Every event has its harness handler, as `install` would leave it.
    Installed,
    /// Some are there, but `install` would change them: a stale command,
    /// say a versioned Cellar path, or an event without one.
    Stale,
    SwitchedOff,
    Missing,
}

/// Judges by the full definition: `install` would leave the file as it is.
pub fn check(agent: &str, path: &Path, bin: &str) -> Check {
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| "{}".into());
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return Check::Stale;
    };
    let hooks = v[section(agent)].as_object().cloned().unwrap_or_default();
    if agent == "agy" {
        let mut after = hooks.clone();
        return match add_agy(&mut after, &format!("{bin} hook agy")) {
            Ok(false) => Check::Missing,
            Ok(true) if after == hooks && v["harness"]["enabled"] == false => Check::SwitchedOff,
            Ok(true) if after == hooks => Check::Installed,
            _ => Check::Stale,
        };
    }
    let ours = hooks
        .values()
        .flat_map(|g| g.as_array().cloned().unwrap_or_default())
        .any(|g| g["hooks"].as_array().is_some_and(|hs| hs.iter().any(is_ours)));
    let mut after = hooks.clone();
    let fine = add_hooks(&mut after, &format!("{bin} hook {agent}")).is_ok();
    if fine && after == hooks {
        Check::Installed
    } else if ours {
        Check::Stale
    } else {
        Check::Missing
    }
}

/// How Codex holds the harness hooks, as far as its config tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// Every harness hook has a trusted hash and is not turned off; a hash
    /// that no longer matches a changed hook is not seen here.
    Fine,
    /// A harness hook was never trusted.
    Untrusted,
    /// A harness hook is turned off in `/hooks`; Codex honors that even with
    /// `--dangerously-bypass-hook-trust`.
    Disabled,
}

/// Reads `[hooks.state."<file>:<event>:<group>:<handler>"]` in the
/// `config.toml` beside `hooks` for every harness hook there. Codex computes
/// the hash over its own normalization of the handler, which harness does
/// not repeat. A file that does not read says nothing (`Fine`).
pub fn codex_trust(hooks: &Path) -> Trust {
    let Some(v) = std::fs::read_to_string(hooks)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return Trust::Fine;
    };
    let config = match std::fs::read_to_string(hooks.with_file_name("config.toml")) {
        Ok(t) => match toml::from_str::<toml::Table>(&t) {
            Ok(c) => c,
            Err(_) => return Trust::Fine,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
        Err(_) => return Trust::Fine,
    };
    let state = config.get("hooks").and_then(|h| h.get("state"));
    let mut sources = vec![hooks.display().to_string()];
    if let Ok(real) = std::fs::canonicalize(hooks) {
        sources.push(real.display().to_string());
    }
    let entry = |label: &str, gi: usize, hi: usize| {
        sources
            .iter()
            .find_map(|src| state.and_then(|s| s.get(format!("{src}:{label}:{gi}:{hi}"))))
    };
    let mut trust = Trust::Fine;
    for (event, label) in [
        ("SessionStart", "session_start"),
        ("Stop", "stop"),
        ("SubagentStart", "subagent_start"),
    ] {
        for (gi, g) in v["hooks"][event].as_array().into_iter().flatten().enumerate() {
            for (hi, h) in g["hooks"].as_array().into_iter().flatten().enumerate() {
                if !is_ours(h) {
                    continue;
                }
                let e = entry(label, gi, hi);
                if e.and_then(|e| e.get("enabled")).and_then(|b| b.as_bool()) == Some(false) {
                    return Trust::Disabled;
                }
                if e.and_then(|e| e.get("trusted_hash")).is_none() {
                    trust = Trust::Untrusted;
                }
            }
        }
    }
    trust
}

/// How the hooks of `agent` stand, as `harness hooks status` judges them.
pub fn hooks_of(agent: &str) -> Check {
    let path = if agent == "agy" {
        paths::agy_hooks()
    } else if agent == "codex" {
        paths::codex_hooks()
    } else {
        paths::claude_settings()
    };
    match hook_bin() {
        Ok(bin) => check(agent, &path, &bin),
        Err(_) if agent == "agy" => {
            let v: Value = state::load(&path).unwrap_or_default();
            if check(agent, &path, "harness") == Check::Missing {
                Check::Missing
            } else if v["harness"]["enabled"] == false {
                Check::SwitchedOff
            } else {
                Check::Stale
            }
        }
        Err(_) if check(agent, &path, "harness") == Check::Missing => Check::Missing,
        Err(_) => Check::Installed,
    }
}

pub fn agent_name(agent: &str) -> &'static str {
    match agent {
        "agy" => "Antigravity",
        "codex" => "Codex",
        _ => "Claude Code",
    }
}

/// A step on the hooks of one agent, or the agent, its file and the error.
type HookResult = std::result::Result<HookStep, (&'static str, PathBuf, String)>;

/// Installs the hooks of every agent; one that fails leaves the others.
fn install_all(agents: &[(&'static str, PathBuf); 3], bin: &std::result::Result<String, String>) -> Vec<HookResult> {
    agents
        .iter()
        .map(|(agent, path)| match bin {
            Ok(bin) => install_one(agent, path, bin).map_err(|e| (*agent, path.clone(), format!("{e:#}"))),
            Err(e) => Err((*agent, path.clone(), e.clone())),
        })
        .collect()
}

fn hook_row(s: &HookResult) -> Row {
    match s {
        Ok(s) => {
            let detail = format!("{:<11}  {}", agent_name(s.agent), paths::abbrev(&s.path));
            let mut row = Row::new("hooks", s.state, detail);
            if matches!(s.state, State::Created | State::Updated) {
                row = row.sub("command", &s.command);
            }
            if s.state == State::Removed {
                row = row.sub("handlers", s.removed.to_string());
            }
            if let Some(b) = &s.backup {
                row = row.sub("backup", paths::abbrev(b));
            }
            row
        }
        Err((agent, path, e)) => Row::new(
            "hooks",
            State::Failed,
            format!("{:<11}  {}", agent_name(agent), paths::abbrev(path)),
        )
        .loud("error", e),
    }
}

/// Codex trusts a hook by its place and definition, and harness cannot read
/// whether it does: a changed Codex file gets a line on `/hooks`.
fn codex_review(steps: &[HookResult]) -> Option<Step> {
    let s = steps.iter().flatten().find(|s| s.agent == "codex")?;
    let why = match s.state {
        State::Created | State::Updated => "in Codex: if it asks, review and trust the harness hooks",
        State::Removed if s.others => "in Codex: the hooks after them moved, so it may ask to trust them again",
        _ => return None,
    };
    Some(Step {
        command: "/hooks".into(),
        why: why.into(),
    })
}

/// `harness hooks install|uninstall`: the result block, and `/hooks` when
/// Codex may ask.
fn hooks_command(
    action: &str,
    mode: ui::Mode,
    term: &mut dyn Term,
    agents: &[(&'static str, PathBuf); 3],
    bin: &std::result::Result<String, String>,
) -> Result<()> {
    term.line(&report::header(mode, &format!("hooks {action}")));
    term.line("");
    let steps: Vec<HookResult> = if action == "install" {
        install_all(agents, bin)
    } else {
        agents
            .iter()
            .map(|(agent, path)| uninstall_one(agent, path).map_err(|e| (*agent, path.clone(), format!("{e:#}"))))
            .collect()
    };
    if steps.iter().flatten().any(|s| s.state.done()) {
        state::log(&format!("hooks {action}"));
    }
    let rows: Vec<Row> = steps.iter().map(hook_row).collect();
    let next: Vec<Step> = codex_review(&steps).into_iter().collect();
    finish(term, mode, &rows, &next)
}

pub fn install() -> Result<()> {
    let bin = hook_bin().map_err(|e| format!("{e:#}"));
    hooks_command("install", stdout_mode(), &mut Console, &settings(), &bin)
}

pub fn uninstall() -> Result<()> {
    hooks_command(
        "uninstall",
        stdout_mode(),
        &mut Console,
        &settings(),
        &Err(String::new()),
    )
}

pub fn status() -> Result<()> {
    let bin = hook_bin().ok();
    for (agent, path) in settings() {
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| "{}".into());
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let mut found = Vec::new();
        for e in if agent == "agy" { AGY_EVENTS } else { EVENTS } {
            let has = if agent == "agy" {
                v["harness"][e].as_array().is_some_and(|hs| hs.iter().any(agy_handler))
            } else {
                v["hooks"][e]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|g| g["hooks"].as_array().cloned().unwrap_or_default())
                    .any(|h| is_ours(&h))
            };
            if has {
                found.push(e);
            }
        }
        let list = if found.is_empty() {
            "none".to_string()
        } else {
            found.join(", ")
        };
        let hint = match bin.as_deref().map(|b| check(agent, &path, b)) {
            Some(Check::SwitchedOff) => "; disabled",
            Some(Check::Stale) => "; out of date, run `harness hooks install`",
            _ => "",
        };
        println!("hooks    {}: {list}{hint}", paths::abbrev(&path));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_are_added_once_and_removed_cleanly() {
        let mut v = json!({
            "Stop": [{"hooks": [{"type": "command", "command": "/x/plannotator"}]}]
        });
        let h = v.as_object_mut().unwrap();
        add_hooks(h, "/a/harness hook codex").unwrap();
        add_hooks(h, "/b/harness hook codex").unwrap();
        assert_eq!(h["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(h["SessionStart"][0]["hooks"][0]["command"], "/b/harness hook codex");
        assert_eq!(h["SessionStart"][0]["hooks"][0]["statusMessage"], STATUS);
        assert_eq!(remove_hooks(h), 3);
        assert_eq!(
            Value::Object(h.clone()),
            json!({"Stop": [{"hooks": [{"type": "command", "command": "/x/plannotator"}]}]})
        );
    }

    /// Where each harness handler stands: (event, group, handler).
    fn places(h: &Map<String, Value>) -> Vec<(String, usize, usize)> {
        let mut out = Vec::new();
        for (e, groups) in h {
            for (gi, g) in groups.as_array().into_iter().flatten().enumerate() {
                for (hi, x) in g["hooks"].as_array().into_iter().flatten().enumerate() {
                    if is_ours(x) {
                        out.push((e.clone(), gi, hi));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn a_reinstall_keeps_every_hook_where_it_stands() {
        let foreign = |c: &str| json!({"type": "command", "command": c});
        let mut v = json!({
            "Stop": [
                {"hooks": [foreign("/x/before")]},
                {"hooks": [foreign("/x/mixed"), {"type": "command", "command": "/opt/homebrew/Cellar/harness/0.1.0/bin/harness hook codex", "timeout": 30, "statusMessage": "mine"}]},
                {"hooks": [foreign("/x/after")]}
            ],
            "SessionStart": [{"hooks": [handler("/old/harness hook codex")]}, {"hooks": [foreign("/x/later")]}],
            "PreToolUse": [{"matcher": "Bash", "hooks": [foreign("/x/tool")]}]
        });
        let h = v.as_object_mut().unwrap();
        let before = places(h);
        add_hooks(h, "/opt/homebrew/bin/harness hook codex").unwrap();
        assert_eq!(places(h)[..2], before[..], "both indexes kept");
        assert_eq!(h["Stop"][0]["hooks"][0]["command"], "/x/before");
        assert_eq!(h["Stop"][2]["hooks"][0]["command"], "/x/after");
        assert_eq!(h["SessionStart"][1]["hooks"][0]["command"], "/x/later");
        let mixed = &h["Stop"][1]["hooks"][1];
        assert_eq!(mixed["command"], "/opt/homebrew/bin/harness hook codex");
        assert_eq!(
            (mixed["timeout"].clone(), mixed["statusMessage"].clone()),
            (json!(30), json!("mine"))
        );
        // SubagentStart had none: one group of its own, at the end.
        assert_eq!(
            h["SubagentStart"],
            json!([{"hooks": [handler("/opt/homebrew/bin/harness hook codex")]}])
        );
        assert_eq!(h["PreToolUse"][0]["matcher"], "Bash");
        // The same command again changes nothing.
        let once = h.clone();
        add_hooks(h, "/opt/homebrew/bin/harness hook codex").unwrap();
        assert_eq!(*h, once);
    }

    #[test]
    fn a_second_harness_handler_stays_and_odd_shapes_survive() {
        let foreign = json!({"type": "command", "command": "/x/after"});
        let bare = json!({"type": "command", "command": "/old/harness hook claude"});
        let mut v = json!({
            "Stop": [{"hooks": [handler("/a/harness hook claude"), handler("/b/harness hook claude"), foreign.clone()]}, {"hooks": []}, {"hooks": [foreign.clone()]}],
            "SessionStart": [{"hooks": [bare]}],
            "SubagentStart": [{"matcher": "x"}, 7, {"hooks": [1, "two"]}]
        });
        let h = v.as_object_mut().unwrap();
        add_hooks(h, "/c/harness hook claude").unwrap();
        // Nothing moves: both harness handlers are updated, the foreign ones
        // keep their indexes, an empty group stays.
        let c = handler("/c/harness hook claude");
        assert_eq!(
            h["Stop"],
            json!([{"hooks": [c.clone(), c.clone(), foreign.clone()]}, {"hooks": []}, {"hooks": [foreign]}])
        );
        // A handler without a timeout or a status message keeps lacking them.
        assert_eq!(
            h["SessionStart"],
            json!([{"hooks": [{"type": "command", "command": "/c/harness hook claude"}]}])
        );
        let sub = h["SubagentStart"].as_array().unwrap();
        assert_eq!(
            sub[..3],
            [json!({"matcher": "x"}), json!(7), json!({"hooks": [1, "two"]})]
        );
        assert_eq!(sub[3], json!({"hooks": [c]}));
    }

    #[test]
    fn a_harness_handler_under_a_narrower_matcher_gets_company() {
        let narrow = |m: Value, c: &str| json!({"matcher": m, "hooks": [handler(c)]});
        let mut v = json!({
            "SessionStart": [narrow(json!("startup"), "/c/harness hook claude")],
            "Stop": [narrow(json!("anything"), "/c/harness hook claude")],
            "SubagentStart": [narrow(json!("*"), "/c/harness hook claude")]
        });
        let h = v.as_object_mut().unwrap();
        add_hooks(h, "/c/harness hook claude").unwrap();
        // It stays where it is; a group for every start follows it.
        assert_eq!(
            h["SessionStart"],
            json!([narrow(json!("startup"), "/c/harness hook claude"), {"hooks": [handler("/c/harness hook claude")]}])
        );
        // Stop takes no matcher, and `*` means every one: nothing to add.
        assert_eq!(h["Stop"].as_array().unwrap().len(), 1);
        assert_eq!(h["SubagentStart"].as_array().unwrap().len(), 1);
        // `null` is none in Codex; Claude Code does not document it.
        let mut v = json!({"SessionStart": [narrow(Value::Null, "/c/harness hook codex")]});
        add_hooks(v.as_object_mut().unwrap(), "/c/harness hook codex").unwrap();
        assert_eq!(v["SessionStart"].as_array().unwrap().len(), 1);
        let mut v = json!({"SessionStart": [narrow(Value::Null, "/c/harness hook claude")]});
        add_hooks(v.as_object_mut().unwrap(), "/c/harness hook claude").unwrap();
        assert_eq!(v["SessionStart"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn an_event_that_is_not_a_list_is_an_error_and_null_is_none() {
        for bad in [json!("not a list"), json!({"hooks": []}), json!(3)] {
            let mut v = json!({"Stop": bad.clone()});
            let h = v.as_object_mut().unwrap();
            let e = add_hooks(h, "/c/harness hook codex").unwrap_err();
            assert!(e.to_string().contains("hooks.Stop is not a list"), "{e}");
        }
        let mut v = json!({"SessionStart": null, "Stop": null, "SubagentStart": null});
        let h = v.as_object_mut().unwrap();
        add_hooks(h, "/c/harness hook codex").unwrap();
        assert_eq!(h["Stop"], json!([{"hooks": [handler("/c/harness hook codex")]}]));
        // Such a file is not installed until it is fixed.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.json");
        std::fs::write(
            &path,
            r#"{"hooks":{"SessionStart":null,"Stop":null,"SubagentStart":null}}"#,
        )
        .unwrap();
        assert_eq!(check("codex", &path, "/c/harness"), Check::Missing);
        std::fs::write(&path, r#"{"hooks":{"SessionStart":"x"}}"#).unwrap();
        assert_eq!(check("codex", &path, "/c/harness"), Check::Missing);
    }

    #[test]
    fn a_file_that_already_says_the_same_is_not_written() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: the environment is held by testkit::env.
        unsafe { std::env::set_var("HARNESS_STATE", dir.path().join("state")) };
        let path = dir.path().join("hooks.json");
        let cmd = "/opt/homebrew/bin/harness hook codex";
        let made = edit_json(&path, "hooks", |h| {
            add_hooks(h, cmd).unwrap();
            Ok(())
        })
        .unwrap();
        assert_eq!(made.state, State::Created);
        assert_eq!(made.backup, None, "a new file has nothing to keep");
        assert!(!backups().exists());
        // Formatted by hand: the same value in other bytes.
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let compact = serde_json::to_string(&v).unwrap();
        std::fs::write(&path, &compact).unwrap();
        let again = edit_json(&path, "hooks", |h| {
            add_hooks(h, cmd).unwrap();
            Ok(())
        })
        .unwrap();
        assert_eq!(again.state, State::Unchanged);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), compact);
        assert!(!backups().exists());
        // Broken JSON is an error, and the file stays as it was.
        std::fs::write(&path, "{\"hooks\": ").unwrap();
        assert!(edit_json(&path, "hooks", |_| Ok(())).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"hooks\": ");
    }

    #[test]
    fn hooks_point_to_the_link_on_path_not_to_the_versioned_file() {
        let dir = tempfile::tempdir().unwrap();
        let cellar = dir.path().join("Cellar/harness/0.1.0/bin");
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&cellar).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let real = cellar.join("harness");
        std::fs::write(&real, "").unwrap();
        std::os::unix::fs::symlink(&real, bin.join("harness")).unwrap();
        let path = std::env::join_paths([dir.path().join("none"), bin.clone()]).unwrap();
        assert_eq!(stable_exe(&real, Some(&path)), bin.join("harness"));
        assert_eq!(stable_exe(&real, None), real.canonicalize().unwrap());
    }

    #[test]
    fn the_maintainer_layout_becomes_rules() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        std::fs::create_dir_all(home.join("Reflection/Logbook")).unwrap();
        std::fs::create_dir_all(home.join("Development/public/me/x/.git")).unwrap();
        // harness's own Logbook is no vault to name a rule after; another is.
        let lone = propose(home, &home.join("none.toml"), &home.join("Reflection/Logbook"));
        assert!(
            lone.rules.iter().all(|r| !r.path.starts_with("~/Reflection")),
            "{lone:?}"
        );
        std::fs::create_dir_all(home.join("Reflection/Mindset")).unwrap();
        let fetch = home.join("fetch.toml");
        std::fs::write(
            &fetch,
            r#"
[workspace]
root = "~/Development"
path = "{{.Visibility}}/{{.Owner}}/{{.Repo}}"
[[repos]]
match = { id = 1 }
path = "~/.dotfiles"
[[repos]]
match = { id = 2 }
path = "~/Reflection/Mindset"
[[repos]]
match = { id = 3 }
path = "~/Development/contrib/golang/tools"
"#,
        )
        .unwrap();
        let logbook = home.join("Reflection/Logbook");
        let p = propose(home, &fetch, &logbook);
        let rules: Vec<(&str, &str)> = p.rules.iter().map(|r| (r.path.as_str(), r.alias.as_str())).collect();
        assert_eq!(
            rules,
            [
                (
                    "~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}",
                    "@Development://{{.Repo}}"
                ),
                ("~/Development/contrib/{{.Owner}}/{{.Repo}}", "@Development://{{.Repo}}"),
                ("~/Reflection/{{.Name}}", "@{{.Name}}"),
            ]
        );
        assert_eq!(p.aliases["~/Development"], "@Development");
        assert_eq!(p.aliases["~/.dotfiles"], "@dotfiles");
        assert_eq!(p.aliases.len(), 2);
        // A fetch.toml without a workspace is no layout, not a crash.
        std::fs::write(&fetch, "[[repos]]\npath = \"~/x\"\n").unwrap();
        assert_eq!(
            propose(home, &fetch, &logbook).rules[0].path,
            "~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}"
        );
        std::fs::write(&fetch, "").unwrap();
        let _ = propose(home, &fetch, &logbook);
        // Without fetch.toml, the folders say the same.
        let p2 = propose(home, &home.join("none.toml"), &logbook);
        assert_eq!(p2.rules[0], p.rules[0]);
        assert_eq!(p2.aliases["~/Development"], "@Development");
    }

    #[test]
    fn an_existing_config_gets_the_rules_and_loses_only_what_they_cover() {
        let text = "memory = \"~/L\"\n\n# Directory = project.\n[aliases]\n\"~/Development/public/me/x\" = \"@Development://x\"\n\"~/.dotfiles\" = \"@dotfiles\"\n# \"~/old\" = \"@old\"\n";
        let add = Proposal {
            rules: vec![Rule {
                path: "~/Development/{{.V}}/{{.O}}/{{.Repo}}".into(),
                alias: "@Development://{{.Repo}}".into(),
            }],
            aliases: [("~/Development".to_string(), "@Development".to_string())].into(),
        };
        let drop = [("~/Development/public/me/x".to_string(), "@Development://x".to_string())];
        let new = edit_config(text, &add, &drop).unwrap();
        let cfg: Config = toml::from_str(&new).unwrap();
        assert_eq!(cfg.projects, add.rules);
        assert_eq!(cfg.aliases.len(), 2);
        assert_eq!(cfg.aliases["~/.dotfiles"], "@dotfiles");
        assert!(new.contains("# Directory = project.\n[[projects]]"));
        assert!(new.contains("# \"~/old\" = \"@old\""), "comments stay");
        assert!(new.starts_with("memory = \"~/L\"\n"));
        // A header with a comment, as in README.
        let text = "[aliases]   # one directory each\n\"~/.dotfiles\" = \"@dotfiles\"\n";
        let new = edit_config(text, &add, &[]).unwrap();
        let cfg: Config = toml::from_str(&new).unwrap();
        assert_eq!(cfg.aliases.len(), 2);
        assert_eq!(new.matches("[aliases]").count(), 1);
    }

    #[test]
    fn every_write_of_a_settings_file_keeps_its_own_copy() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: the environment is held by testkit::env.
        unsafe { std::env::set_var("HARNESS_STATE", dir.path().join("state")) };
        let path = dir.path().join("settings.json");
        let v0 = "{\"model\": \"x\"}";
        std::fs::write(&path, v0).unwrap();
        edit_json(&path, "hooks", |h| add_hooks(h, "/a/harness hook claude")).unwrap();
        let v1 = std::fs::read_to_string(&path).unwrap();
        edit_json(&path, "hooks", |h| {
            remove_hooks(h);
            Ok(())
        })
        .unwrap();
        let mut copies: Vec<String> = std::fs::read_dir(backups())
            .unwrap()
            .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
            .collect();
        copies.sort();
        let mut want = vec![v0.to_string(), v1];
        want.sort();
        assert_eq!(copies, want, "two writes, two copies, each the exact bytes it replaced");
    }

    use crate::ui::{Mode, Tier};

    const COLOUR: Mode = Mode {
        tier: Tier::TrueColor,
        unicode: true,
    };
    const NO_COLOR: Mode = Mode {
        tier: Tier::None,
        unicode: true,
    };
    const DUMB: Mode = Mode {
        tier: Tier::None,
        unicode: false,
    };

    /// A terminal that answers from a list and keeps what was shown.
    struct Fake {
        interactive: bool,
        answers: Vec<bool>,
        key: bool,
        out: Vec<String>,
    }

    impl Term for Fake {
        fn interactive(&self) -> bool {
            self.interactive
        }
        fn line(&mut self, s: &str) {
            self.out.push(s.to_string());
        }
        fn confirm(&mut self, prompt: &str, _default: bool) -> Result<bool> {
            let a = self.answers.remove(0);
            self.out.push(format!("{prompt}{}", if a { "y" } else { "n" }));
            Ok(a)
        }
        fn has_key(&self, _: &str) -> bool {
            self.key
        }
    }

    /// A home of its own, with two checkouts and a vault; HOME points to it
    /// while the environment lock is held.
    struct Home {
        _env: std::sync::MutexGuard<'static, ()>,
        dir: tempfile::TempDir,
        old: Option<std::ffi::OsString>,
    }

    impl Home {
        fn new() -> Home {
            let env = crate::testkit::env();
            let dir = tempfile::tempdir().unwrap();
            let old = std::env::var_os("HOME");
            let h = dir.path().join("home");
            for d in [
                "Development/public/me/x/.git",
                "Development/private/you/x/.git",
                "Reflection/Mindset",
            ] {
                std::fs::create_dir_all(h.join(d)).unwrap();
            }
            // SAFETY: the environment is held by testkit::env.
            unsafe {
                std::env::set_var("HOME", &h);
                std::env::set_var("HARNESS_STATE", h.join(".local/state/harness"));
            }
            Home { _env: env, dir, old }
        }

        fn path(&self) -> PathBuf {
            self.dir.path().join("home")
        }

        fn ctx(&self, mode: Mode) -> Ctx {
            let h = self.path();
            Ctx {
                home: h.clone(),
                fetch: h.join("no-fetch.toml"),
                config: h.join(".config/harness/config.toml"),
                agents: [
                    ("agy", h.join(".gemini/config/hooks.json")),
                    ("codex", h.join(".codex/hooks.json")),
                    ("claude", h.join(".claude/settings.json")),
                ],
                bin: Ok("/opt/homebrew/bin/harness".into()),
                hooks: true,
                yes: false,
                mode,
            }
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            // SAFETY: still under the environment lock.
            unsafe {
                match &self.old {
                    Some(v) => std::env::set_var("HOME", v),
                    None => std::env::remove_var("HOME"),
                }
            }
        }
    }

    fn term(answers: &[bool], key: bool) -> Fake {
        Fake {
            interactive: true,
            answers: answers.to_vec(),
            key,
            out: vec![],
        }
    }

    /// Stamps of backups as `<stamp>`.
    fn stamped(lines: &[String]) -> String {
        let s = lines.join("\n");
        let b = s.as_bytes();
        let mut out = String::new();
        let mut i = 0;
        while i < b.len() {
            let is_stamp = i + 15 <= b.len()
                && b[i..i + 8].iter().all(u8::is_ascii_digit)
                && b[i + 8] == b'T'
                && b[i + 9..i + 15].iter().all(u8::is_ascii_digit);
            if is_stamp {
                out.push_str("<stamp>");
                i += 15;
            } else {
                let c = s[i..].chars().next().unwrap();
                out.push(c);
                i += c.len_utf8();
            }
        }
        out
    }

    /// The same words in every mode: colour only adds styles and badges,
    /// `TERM=dumb` only swaps the marks for ASCII.
    fn same_hierarchy(colour: &str, plain: &str, dumb: &str) {
        let unstyled = crate::ui::strip_sgr(colour)
            .replace(" ASK ", "[ASK]")
            .replace(" NEXT ", "[NEXT]");
        assert_eq!(unstyled, plain);
        let ascii: String = plain
            .replace('◢', "*")
            .replace('┃', "|")
            .replace('┗', "\\")
            .replace('✔', "+")
            .replace('✘', "x")
            .replace('…', "...");
        assert_eq!(dumb, ascii);
    }

    /// Runs `scene` in a fresh home once per mode; returns the plain text.
    fn in_every_mode(scene: impl Fn(&Home, Mode) -> (Vec<String>, bool)) -> (String, bool) {
        let mut outs = Vec::new();
        let mut ok = true;
        for m in [COLOUR, NO_COLOR, DUMB] {
            let h = Home::new();
            let (lines, fine) = scene(&h, m);
            ok = fine;
            outs.push(stamped(&lines));
        }
        same_hierarchy(&outs[0], &outs[1], &outs[2]);
        // Unchanged rows are dim in colour, changed ones are not.
        (outs.swap_remove(1), ok)
    }

    #[test]
    fn a_first_init_asks_then_shows_what_it_made_and_what_is_left() {
        let (out, ok) = in_every_mode(|h, m| {
            let mut t = term(&[true], false);
            let r = execute(&h.ctx(m), &mut t);
            (t.out, r.is_ok())
        });
        assert!(ok);
        assert_eq!(
            out,
            "◢ harness init

  [ASK] Project names · ~/.config/harness/config.toml (new)
  ┃ add   2 rules, 1 alias
  ┃   + @Development://{{.Repo}}   ~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}
  ┃   + @{{.Name}}                 ~/Reflection/{{.Name}}
  ┃   + @Development               ~/Development
  ┃ check @Development://x names 2 directories: ~/Development/private/you/x, ~/Development/public/me/x; give one an explicit alias
  ┗ Use them? Without a yes, the aliases go in as comments and the rules are left out. [Y/n] y

  ✔ config   created    ~/.config/harness/config.toml
             names      2 rules, 1 alias
  ✔ logbook  created    ~/Reflection/Logbook · 10 files
  ✔ hooks    created    Antigravity  ~/.gemini/config/hooks.json
             command    /opt/homebrew/bin/harness hook agy
  ✔ hooks    created    Codex        ~/.codex/hooks.json
             command    /opt/homebrew/bin/harness hook codex
  ✔ hooks    created    Claude Code  ~/.claude/settings.json
             command    /opt/homebrew/bin/harness hook claude

  [NEXT] harness key set openai   store a key for the summaries
         /hooks                   in Codex: if it asks, review and trust the harness hooks
         harness with agy         start a tracked session (or `harness with codex`)"
        );
    }

    #[test]
    fn a_second_init_has_nothing_to_do_and_says_so() {
        let (out, ok) = in_every_mode(|h, m| {
            execute(&h.ctx(m), &mut term(&[true], false)).unwrap();
            let mut t = term(&[], true);
            let r = execute(&h.ctx(m), &mut t);
            (t.out, r.is_ok())
        });
        assert!(ok);
        assert_eq!(
            out,
            "◢ harness init

    config   unchanged  ~/.config/harness/config.toml
             problem    @Development://x names 2 directories: ~/Development/private/you/x, ~/Development/public/me/x; give one an explicit alias
    logbook  unchanged  ~/Reflection/Logbook
    hooks    unchanged  Antigravity  ~/.gemini/config/hooks.json
    hooks    unchanged  Codex        ~/.codex/hooks.json
    hooks    unchanged  Claude Code  ~/.claude/settings.json

  [NEXT] harness with agy   start a tracked session (or `harness with codex`)"
        );
        // Colour dims the rows that changed nothing.
        let h = Home::new();
        execute(&h.ctx(COLOUR), &mut term(&[true], true)).unwrap();
        let mut t = term(&[], true);
        execute(&h.ctx(COLOUR), &mut t).unwrap();
        assert!(t.out.iter().any(|l| l.starts_with("    \x1b[2mlogbook  unchanged")));
    }

    const OLD: &str = "memory = \"~/Reflection/Logbook\"\n\n[aliases]\n\"~/Development/public/me/x\" = \"@Development://x\"\n\"~/.dotfiles\" = \"@dotfiles\"\n";

    fn with_old_config(h: &Home) {
        let c = h.path().join(".config/harness/config.toml");
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        std::fs::write(c, OLD).unwrap();
    }

    #[test]
    fn a_changed_config_is_asked_with_its_problems_first_and_kept_as_a_backup() {
        let (out, ok) = in_every_mode(|h, m| {
            with_old_config(h);
            let mut t = term(&[true], true);
            let r = execute(&h.ctx(m), &mut t);
            let c = h.path().join(".config/harness/config.toml");
            let backup = std::fs::read_dir(backups()).unwrap().next().unwrap().unwrap().path();
            assert_eq!(std::fs::read_to_string(backup).unwrap(), OLD, "the exact old bytes");
            // What v0.2.0 wrote for the same input: `edit_config` is untouched.
            assert_eq!(
                std::fs::read_to_string(c).unwrap(),
                "memory = \"~/Reflection/Logbook\"\n\n[[projects]]\npath  = \"~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}\"\nalias = \"@Development://{{.Repo}}\"\n\n[[projects]]\npath  = \"~/Reflection/{{.Name}}\"\nalias = \"@{{.Name}}\"\n\n[aliases]\n\"~/Development\" = \"@Development\"\n\"~/.dotfiles\" = \"@dotfiles\"\n"
            );
            (t.out, r.is_ok())
        });
        assert!(ok);
        assert_eq!(
            out,
            "◢ harness init

  [ASK] Project names · ~/.config/harness/config.toml
  ┃ add   2 rules, 1 alias
  ┃   + @Development://{{.Repo}}   ~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}
  ┃   + @{{.Name}}                 ~/Reflection/{{.Name}}
  ┃   + @Development               ~/Development
  ┃ drop  1 alias the rules give anyway; their names stay
  ┃   - @Development://x           ~/Development/public/me/x
  ┃ check @Development://x names 2 directories: ~/Development/private/you/x, ~/Development/public/me/x; give one an explicit alias
  ┗ Write this? The old config is kept as a backup. [y/N] y

  ✔ config   changed    2 rules, 1 alias added, 1 alias dropped
             file       ~/.config/harness/config.toml
             backup     ~/.local/state/harness/backups/config.toml.<stamp>
  ✔ logbook  created    ~/Reflection/Logbook · 10 files
  ✔ hooks    created    Antigravity  ~/.gemini/config/hooks.json
             command    /opt/homebrew/bin/harness hook agy
  ✔ hooks    created    Codex        ~/.codex/hooks.json
             command    /opt/homebrew/bin/harness hook codex
  ✔ hooks    created    Claude Code  ~/.claude/settings.json
             command    /opt/homebrew/bin/harness hook claude

  [NEXT] /hooks             in Codex: if it asks, review and trust the harness hooks
         harness with agy   start a tracked session (or `harness with codex`)"
        );
    }

    #[test]
    fn a_declined_proposal_leaves_the_config_and_says_how_to_take_it() {
        let (out, ok) = in_every_mode(|h, m| {
            with_old_config(h);
            let mut ctx = h.ctx(m);
            ctx.hooks = false;
            let mut t = term(&[false], true);
            let r = execute(&ctx, &mut t);
            assert_eq!(std::fs::read_to_string(&ctx.config).unwrap(), OLD);
            assert!(!backups().exists());
            (t.out, r.is_ok())
        });
        assert!(ok);
        let result = out.split("[y/N] n\n\n").nth(1).unwrap();
        assert_eq!(
            result,
            "    config   skipped    ~/.config/harness/config.toml
             proposal   add 2 rules, 1 alias; drop 1 alias
             write it   harness init --yes
  ✔ logbook  created    ~/Reflection/Logbook · 10 files

  [NEXT] harness hooks install   the hooks of Antigravity, Codex, Claude Code are missing or out of date
         harness with agy        start a tracked session (or `harness with codex`)"
        );
    }

    #[test]
    fn a_failed_step_is_marked_and_fails_the_command() {
        let (out, ok) = in_every_mode(|h, m| {
            let ctx = h.ctx(m);
            std::fs::create_dir_all(ctx.agents[1].1.parent().unwrap()).unwrap();
            std::fs::write(&ctx.agents[1].1, "{\"hooks\": ").unwrap();
            let mut t = term(&[true], true);
            let r = execute(&ctx, &mut t);
            assert_eq!(std::fs::read_to_string(&ctx.agents[1].1).unwrap(), "{\"hooks\": ");
            (t.out, r.is_ok())
        });
        assert!(!ok);
        let result = out.split("[Y/n] y\n\n").nth(1).unwrap();
        assert_eq!(
            result,
            "  ✔ config   created    ~/.config/harness/config.toml
             names      2 rules, 1 alias
  ✔ logbook  created    ~/Reflection/Logbook · 10 files
  ✔ hooks    created    Antigravity  ~/.gemini/config/hooks.json
             command    /opt/homebrew/bin/harness hook agy
  ✘ hooks    failed     Codex        ~/.codex/hooks.json
             error      parse ~/.codex/hooks.json: EOF while parsing a value at line 1 column 10
  ✔ hooks    created    Claude Code  ~/.claude/settings.json
             command    /opt/homebrew/bin/harness hook claude

  [NEXT] harness hooks install   the hooks of Codex are missing or out of date
         harness with agy        start a tracked session (or `harness with codex`)"
        );
    }

    #[test]
    fn hooks_install_and_uninstall_show_rows_and_when_codex_may_ask() {
        let (out, ok) = in_every_mode(|h, m| {
            let ctx = h.ctx(m);
            let mut t = term(&[], true);
            hooks_command("install", m, &mut t, &ctx.agents, &ctx.bin).unwrap();
            hooks_command("install", m, &mut t, &ctx.agents, &ctx.bin).unwrap();
            // Another hook after harness's in Codex: uninstall moves it.
            let codex = &ctx.agents[1].1;
            let mut v: Value = serde_json::from_str(&std::fs::read_to_string(codex).unwrap()).unwrap();
            v["hooks"]["Stop"]
                .as_array_mut()
                .unwrap()
                .push(json!({"hooks": [{"type": "command", "command": "/x/other"}]}));
            std::fs::write(codex, serde_json::to_string_pretty(&v).unwrap()).unwrap();
            let r = hooks_command("uninstall", m, &mut t, &ctx.agents, &Err(String::new()));
            (t.out, r.is_ok())
        });
        assert!(ok);
        assert_eq!(
            out,
            "◢ harness hooks install

  ✔ hooks    created    Antigravity  ~/.gemini/config/hooks.json
             command    /opt/homebrew/bin/harness hook agy
  ✔ hooks    created    Codex        ~/.codex/hooks.json
             command    /opt/homebrew/bin/harness hook codex
  ✔ hooks    created    Claude Code  ~/.claude/settings.json
             command    /opt/homebrew/bin/harness hook claude

  [NEXT] /hooks   in Codex: if it asks, review and trust the harness hooks
◢ harness hooks install

    hooks    unchanged  Antigravity  ~/.gemini/config/hooks.json
    hooks    unchanged  Codex        ~/.codex/hooks.json
    hooks    unchanged  Claude Code  ~/.claude/settings.json
◢ harness hooks uninstall

  ✔ hooks    removed    Antigravity  ~/.gemini/config/hooks.json
             handlers   3
             backup     ~/.local/state/harness/backups/agy-hooks.json.<stamp>
  ✔ hooks    removed    Codex        ~/.codex/hooks.json
             handlers   3
             backup     ~/.local/state/harness/backups/hooks.json.<stamp>
  ✔ hooks    removed    Claude Code  ~/.claude/settings.json
             handlers   3
             backup     ~/.local/state/harness/backups/settings.json.<stamp>

  [NEXT] /hooks   in Codex: the hooks after them moved, so it may ask to trust them again"
        );
    }

    #[test]
    fn hooks_are_judged_by_their_whole_definition() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.json");
        let bin = "/opt/homebrew/bin/harness";
        assert_eq!(check("codex", &path, bin), Check::Missing);
        let mut h = Map::new();
        add_hooks(&mut h, "/opt/homebrew/Cellar/harness/0.1.0/bin/harness hook codex").unwrap();
        std::fs::write(&path, serde_json::to_string(&json!({"hooks": h})).unwrap()).unwrap();
        assert_eq!(check("codex", &path, bin), Check::Stale, "a Cellar path is not fine");
        let mut h = Map::new();
        add_hooks(&mut h, "/opt/homebrew/bin/harness hook codex").unwrap();
        std::fs::write(&path, serde_json::to_string(&json!({"hooks": h})).unwrap()).unwrap();
        assert_eq!(check("codex", &path, bin), Check::Installed);
        assert_eq!(check("claude", &path, bin), Check::Stale, "another agent's command");
    }

    #[test]
    fn a_copy_that_cannot_be_made_leaves_the_file_as_it_was() {
        let h = Home::new();
        // The folder of the copies cannot be made: a file stands there.
        let state = h.path().join(".local/state/harness");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("backups"), "").unwrap();
        let settings = h.path().join("settings.json");
        std::fs::write(&settings, "{\"model\": \"x\"}").unwrap();
        let e = edit_json(&settings, "hooks", |h| add_hooks(h, "/a/harness hook claude")).unwrap_err();
        assert!(format!("{e:#}").contains("back up"), "{e:#}");
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), "{\"model\": \"x\"}");
        // The config too: its row fails and it keeps its bytes.
        with_old_config(&h);
        let mut ctx = h.ctx(NO_COLOR);
        ctx.yes = true;
        ctx.hooks = false;
        let mut t = term(&[], true);
        assert!(execute(&ctx, &mut t).is_err());
        assert_eq!(std::fs::read_to_string(&ctx.config).unwrap(), OLD);
        assert!(
            t.out.iter().any(|l| l.starts_with("  ✘ config   failed")),
            "{:?}",
            t.out
        );
    }

    #[test]
    fn logbook_is_created_without_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let lb = dir.path().join("Logbook");
        assert_eq!(logbook(&lb).unwrap(), 10);
        std::fs::write(lb.join("1. Stream/README.md"), "mine").unwrap();
        assert_eq!(logbook(&lb).unwrap(), 0);
        assert_eq!(std::fs::read_to_string(lb.join("1. Stream/README.md")).unwrap(), "mine");
        let root = std::fs::read_to_string(lb.join("README.md")).unwrap();
        assert!(root.contains("- [[1. Stream/README|Stream]] ⋅ the stream of incoming information."));
        assert!(lb.join(template::HEAD).exists());
    }

    #[test]
    fn codex_trust_is_read_from_the_state_beside_the_hooks() {
        let dir = tempfile::tempdir().unwrap();
        let hooks = dir.path().join("hooks.json");
        let mut h = Map::new();
        add_hooks(&mut h, "/opt/homebrew/bin/harness hook codex").unwrap();
        // Someone else's handler first in Stop: ours is the second group.
        h["Stop"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"hooks": [{"type": "command", "command": "notify"}]}));
        std::fs::write(&hooks, serde_json::to_string(&json!({"hooks": h})).unwrap()).unwrap();
        assert_eq!(codex_trust(&dir.path().join("none.json")), Trust::Fine, "no hooks file");
        assert_eq!(codex_trust(&hooks), Trust::Untrusted, "no config.toml: never trusted");
        let src = hooks.display().to_string();
        let entry =
            |key: &str, extra: &str| format!("[hooks.state.\"{src}:{key}\"]\ntrusted_hash = \"sha256:x\"\n{extra}\n");
        let config = dir.path().join("config.toml");
        let all = [
            entry("session_start:0:0", ""),
            entry("stop:1:0", ""),
            entry("subagent_start:0:0", ""),
        ]
        .concat();
        std::fs::write(&config, &all).unwrap();
        assert_eq!(codex_trust(&hooks), Trust::Fine, "{all}");
        std::fs::write(
            &config,
            [
                entry("session_start:0:0", ""),
                entry("stop:0:0", ""),
                entry("subagent_start:0:0", ""),
            ]
            .concat(),
        )
        .unwrap();
        assert_eq!(
            codex_trust(&hooks),
            Trust::Untrusted,
            "the other handler of Stop is not ours"
        );
        std::fs::write(
            &config,
            [
                entry("session_start:0:0", "enabled = false"),
                entry("stop:1:0", ""),
                entry("subagent_start:0:0", ""),
            ]
            .concat(),
        )
        .unwrap();
        assert_eq!(codex_trust(&hooks), Trust::Disabled, "turned off in /hooks");
        std::fs::write(&config, "not = [toml").unwrap();
        assert_eq!(
            codex_trust(&hooks),
            Trust::Fine,
            "a config that does not read says nothing"
        );
    }
    #[test]
    fn agy_preserves_disabled_definitions_and_neighbouring_commands() {
        let h = Home::new();
        let path = h.path().join("hooks.json");
        let foreign = json!({"type":"command","command":"other"});
        let original =
            json!({"custom":{"enabled":false},"harness":{"enabled":false,"Stop":[foreign],"PostInvocation":[]}});
        std::fs::write(&path, original.to_string()).unwrap();
        let step = install_one("agy", &path, "/a/harness").unwrap();
        assert_eq!(step.state, State::Created);
        assert_eq!(check("agy", &path, "/a/harness"), Check::SwitchedOff);
        assert_eq!(install_one("agy", &path, "/a/harness").unwrap().state, State::Unchanged);
        assert_eq!(install_one("agy", &path, "/b/harness").unwrap().state, State::Updated);
        let v: Value = state::load(&path).unwrap();
        assert_eq!(v["harness"]["Stop"][0], foreign);
        assert_eq!(v["harness"]["Stop"][1]["command"], "/b/harness hook agy");
        assert_eq!(uninstall_one("agy", &path).unwrap().removed, 3);
        assert_eq!(state::load::<Value>(&path).unwrap(), original);
        assert_eq!(check("agy", &path, "/b/harness"), Check::Missing);
        assert_eq!(uninstall_one("agy", &path).unwrap().state, State::Unchanged);
        let malformed = r#"{"harness":{"Stop":"invalid"}}"#;
        std::fs::write(&path, malformed).unwrap();
        assert!(install_one("agy", &path, "/a/harness").is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), malformed);
    }
}
