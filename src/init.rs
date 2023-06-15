//! `harness init` and `harness hooks`: the config, the Logbook and the hooks.

use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

use crate::config::{self, Config, Rule};
use crate::paths;
use crate::report::{Edit, State};
use crate::state;
use crate::template;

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

pub fn run(yes: bool, no_hooks: bool) -> Result<()> {
    let path = paths::config_file();
    let proposal = propose(&paths::home(), &fetch_toml());
    if path.exists() {
        update_config(&path, &proposal, yes)?;
    } else {
        let n = proposal.rules.len() + proposal.aliases.len();
        let take = yes
            || (std::io::stdin().is_terminal() && {
                print_proposal(&proposal, &[]);
                confirm(&format!("Use these {n} project names?"), true)?
            });
        let text = if take {
            config::template(&proposal.rules, &proposal.aliases, &BTreeMap::new())
        } else {
            config::template(&[], &BTreeMap::new(), &proposal.aliases)
        };
        paths::write_atomic(&path, &text)?;
        let (r, a) = if take {
            (proposal.rules.len(), proposal.aliases.len())
        } else {
            (0, 0)
        };
        println!("config   {} ({r} rules, {a} aliases)", paths::abbrev(&path));
    }
    let cfg = Config::load()?;
    for problem in cfg.check() {
        println!("config   {problem}");
    }
    let made = logbook(&cfg.memory_dir())?;
    println!("logbook  {} ({made} files created)", paths::abbrev(&cfg.memory_dir()));
    if !no_hooks {
        install()?;
    }
    println!("\nNext:");
    println!("  - run `/hooks` in Codex once and trust the harness hooks;");
    println!("  - store a key: `harness key set openai` (or anthropic);");
    println!("  - start a tracked session: `harness with claude` or `harness with codex`.");
    Ok(())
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
pub fn propose(home: &Path, fetch: &Path) -> Proposal {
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
    if !subdirs(&reflection).is_empty() {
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

fn print_proposal(p: &Proposal, drop: &[(String, String)]) {
    for r in &p.rules {
        println!("  + [[projects]] {} = {}", r.path, r.alias);
    }
    for (k, v) in &p.aliases {
        println!("  + [aliases] {k} = {v}");
    }
    if !drop.is_empty() {
        println!("  - {} explicit aliases a rule already gives, such as:", drop.len());
        for (k, v) in drop.iter().take(5) {
            println!("      {k} = {v}");
        }
    }
}

/// Offers the rules to a config that exists: what to add, and the explicit
/// aliases a rule would give anyway. Nothing is written without a yes.
fn update_config(path: &Path, proposal: &Proposal, yes: bool) -> Result<()> {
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
        let d = paths::expand(dir);
        if without
            .resolve(&d)
            .is_some_and(|m| m.rule.is_some() && &m.alias == alias)
        {
            drop.push((dir.clone(), alias.clone()));
        }
    }
    if add.rules.is_empty() && add.aliases.is_empty() && drop.is_empty() {
        println!("config   {} (kept)", paths::abbrev(path));
        return Ok(());
    }
    println!("config   {}: proposed project names", paths::abbrev(path));
    print_proposal(&add, &drop);
    let take = yes || (std::io::stdin().is_terminal() && confirm("Write them into the config?", false)?);
    if !take {
        println!(
            "config   {} (kept; `harness init --yes` writes the proposal)",
            paths::abbrev(path)
        );
        return Ok(());
    }
    let new = edit_config(&text, &add, &drop)?;
    let mut want = after;
    for (k, _) in &drop {
        want.aliases.remove(k);
    }
    let got = toml::from_str::<Config>(&new).context("the edited config does not parse")?;
    // Everything else must read exactly as before.
    if serde_json::to_value(&got)? != serde_json::to_value(&want)? {
        bail!("the config could not be edited safely; add the lines above by hand");
    }
    let backup = paths::backup(&backups(), &file_name(path), text.as_bytes())
        .with_context(|| format!("back up {}; the config is left as it was", path.display()))?;
    paths::write_atomic(path, &new)?;
    println!(
        "config   {} ({} rules and {} aliases added, {} aliases dropped; the old one is {})",
        paths::abbrev(path),
        add.rules.len(),
        add.aliases.len(),
        drop.len(),
        paths::abbrev(&backup)
    );
    Ok(())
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

fn confirm(q: &str, default: bool) -> Result<bool> {
    let mut err = std::io::stderr();
    write!(err, "{q} {} ", if default { "[Y/n]" } else { "[y/N]" })?;
    err.flush()?;
    let mut s = String::new();
    std::io::stdin().lock().read_line(&mut s)?;
    let a = s.trim().to_lowercase();
    Ok(if a.is_empty() { default } else { a.starts_with('y') })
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
/// so moving it would untrust it and every hook after it. Only its type and
/// command are set; a timeout or a status message it has stay, since Codex
/// hashes them too. An event without a harness handler gets one in a group of
/// its own at the end; a second harness handler in an event goes.
pub fn add_hooks(hooks: &mut Map<String, Value>, command: &str) {
    for event in EVENTS {
        let list = hooks.entry(event).or_insert_with(|| Value::Array(vec![]));
        let Some(groups) = list.as_array_mut() else { continue };
        let mut seen = false;
        let mut emptied = vec![false; groups.len()];
        for (i, g) in groups.iter_mut().enumerate() {
            let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
                continue;
            };
            let before = hs.len();
            hs.retain_mut(|h| {
                if !is_ours(h) {
                    return true;
                }
                if seen {
                    return false;
                }
                seen = true;
                if let Some(o) = h.as_object_mut() {
                    o.insert("type".into(), json!("command"));
                    o.insert("command".into(), json!(command));
                    o.entry("timeout").or_insert(json!(10));
                    o.entry("statusMessage").or_insert(json!(STATUS));
                }
                true
            });
            emptied[i] = before > 0 && hs.is_empty();
        }
        // Only a group this emptied goes; any other keeps its place.
        let mut i = 0;
        groups.retain(|_| {
            i += 1;
            !emptied[i - 1]
        });
        if !seen {
            groups.push(json!({"hooks": [handler(command)]}));
        }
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

/// Changes the `hooks` object of a settings file. The file is written, after
/// a copy of it, only when its value changes: a file formatted by hand that
/// already says the same is left as it is.
fn edit_json(path: &Path, f: impl FnOnce(&mut Map<String, Value>) -> Result<()>) -> Result<Edit> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}".into(),
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
    };
    let mut root: Value = serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    let before = root.clone();
    let obj = root
        .as_object_mut()
        .with_context(|| format!("{} is not an object", path.display()))?;
    // An empty `hooks` the file had stays; one this left empty goes.
    let had_empty = obj.get("hooks").and_then(Value::as_object).is_some_and(Map::is_empty);
    let hooks = obj.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .with_context(|| format!("hooks in {} is not an object", path.display()))?;
    f(hooks)?;
    if hooks.is_empty() && !had_empty {
        obj.remove("hooks");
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
            paths::backup(&backups(), &file_name(path), text.as_bytes())
                .with_context(|| format!("back up {}; it is left as it was", path.display()))?,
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
}

/// The settings file of each agent.
fn settings() -> [(&'static str, PathBuf); 2] {
    [("claude", paths::claude_settings()), ("codex", paths::codex_hooks())]
}

/// Puts the hooks of one agent, `<bin> hook <agent>`, into its settings.
fn install_one(agent: &'static str, path: &Path, bin: &str) -> Result<HookStep> {
    let command = format!("{bin} hook {agent}");
    let mut had = false;
    let edit = edit_json(path, |h| {
        had = h
            .values()
            .flat_map(|g| g.as_array().into_iter().flatten())
            .any(|g| g["hooks"].as_array().is_some_and(|hs| hs.iter().any(is_ours)));
        add_hooks(h, &command);
        Ok(())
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
    };
    if !path.exists() {
        return Ok(step);
    }
    let edit = edit_json(path, |h| {
        step.removed = remove_hooks(h);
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

pub fn install() -> Result<()> {
    let bin = hook_bin()?;
    for (agent, path) in settings() {
        let s = install_one(agent, &path, &bin)?;
        println!("hooks    {} → {}", paths::abbrev(&s.path), s.command);
    }
    state::log("hooks installed");
    Ok(())
}

pub fn uninstall() -> Result<()> {
    for (agent, path) in settings() {
        let s = uninstall_one(agent, &path)?;
        if s.state != State::Skipped {
            println!("hooks    {} ({} removed)", paths::abbrev(&s.path), s.removed);
        }
    }
    Ok(())
}

pub fn status() -> Result<()> {
    for path in [paths::claude_settings(), paths::codex_hooks()] {
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| "{}".into());
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let mut found = Vec::new();
        for e in EVENTS {
            let has = v["hooks"][e]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|g| g["hooks"].as_array().cloned().unwrap_or_default())
                .any(|h| is_ours(&h));
            if has {
                found.push(e);
            }
        }
        let list = if found.is_empty() {
            "none".to_string()
        } else {
            found.join(", ")
        };
        println!("hooks    {}: {list}", paths::abbrev(&path));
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
        add_hooks(h, "/a/harness hook codex");
        add_hooks(h, "/b/harness hook codex");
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
        add_hooks(h, "/opt/homebrew/bin/harness hook codex");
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
        add_hooks(h, "/opt/homebrew/bin/harness hook codex");
        assert_eq!(*h, once);
    }

    #[test]
    fn a_second_harness_handler_goes_and_odd_shapes_survive() {
        let mut v = json!({
            "Stop": [{"hooks": [handler("/a/harness hook claude")]}, {"hooks": [handler("/b/harness hook claude")]}, {"hooks": []}],
            "SessionStart": "not a list",
            "SubagentStart": [{"matcher": "x"}, 7, {"hooks": [1, "two"]}]
        });
        let h = v.as_object_mut().unwrap();
        add_hooks(h, "/c/harness hook claude");
        assert_eq!(
            h["Stop"],
            json!([{"hooks": [handler("/c/harness hook claude")]}, {"hooks": []}])
        );
        assert_eq!(h["SessionStart"], "not a list");
        let sub = h["SubagentStart"].as_array().unwrap();
        assert_eq!(
            sub[..3],
            [json!({"matcher": "x"}), json!(7), json!({"hooks": [1, "two"]})]
        );
        assert_eq!(sub[3], json!({"hooks": [handler("/c/harness hook claude")]}));
    }

    #[test]
    fn a_file_that_already_says_the_same_is_not_written() {
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: the environment is held by testkit::env.
        unsafe { std::env::set_var("HARNESS_STATE", dir.path().join("state")) };
        let path = dir.path().join("hooks.json");
        let cmd = "/opt/homebrew/bin/harness hook codex";
        let made = edit_json(&path, |h| {
            add_hooks(h, cmd);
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
        let again = edit_json(&path, |h| {
            add_hooks(h, cmd);
            Ok(())
        })
        .unwrap();
        assert_eq!(again.state, State::Unchanged);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), compact);
        assert!(!backups().exists());
        // Broken JSON is an error, and the file stays as it was.
        std::fs::write(&path, "{\"hooks\": ").unwrap();
        assert!(edit_json(&path, |_| Ok(())).is_err());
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
        let p = propose(home, &fetch);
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
            propose(home, &fetch).rules[0].path,
            "~/Development/{{.Visibility}}/{{.Owner}}/{{.Repo}}"
        );
        std::fs::write(&fetch, "").unwrap();
        let _ = propose(home, &fetch);
        // Without fetch.toml, the folders say the same.
        let p2 = propose(home, &home.join("none.toml"));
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
        edit_json(&path, |h| {
            add_hooks(h, "/a/harness hook claude");
            Ok(())
        })
        .unwrap();
        let v1 = std::fs::read_to_string(&path).unwrap();
        edit_json(&path, |h| {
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
}
