//! `harness init` and `harness hooks`: the config, the Logbook and the hooks.

use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

use crate::config::{self, Config};
use crate::paths;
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
    if path.exists() {
        println!("config   {} (kept)", paths::abbrev(&path));
    } else {
        let proposed = propose_aliases();
        let take = yes
            || (std::io::stdin().is_terminal()
                && confirm(&format!("Add {} proposed project aliases?", proposed.len()))?);
        let (on, off) = if take {
            (proposed, BTreeMap::new())
        } else {
            (BTreeMap::new(), proposed)
        };
        paths::write_atomic(&path, &config::template(&on, &off))?;
        println!("config   {} ({} aliases)", paths::abbrev(&path), on.len());
    }
    let cfg = Config::load()?;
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

fn confirm(q: &str) -> Result<bool> {
    let mut err = std::io::stderr();
    write!(err, "{q} [Y/n] ")?;
    err.flush()?;
    let mut s = String::new();
    std::io::stdin().lock().read_line(&mut s)?;
    Ok(!s.trim().to_lowercase().starts_with('n'))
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

/// Aliases for the Reflection vaults, Sparkle and the repositories in
/// `~/Development/<group>/<owner>/<repo>`.
pub fn propose_aliases() -> BTreeMap<String, String> {
    let home = paths::home();
    let mut out = BTreeMap::new();
    for vault in subdirs(&home.join("Reflection")) {
        let name = file_name(&vault);
        out.insert(paths::abbrev(&vault), format!("@{name}"));
    }
    let sparkle = home.join("Documents").join("Sparkle");
    if sparkle.is_dir() {
        out.insert(paths::abbrev(&sparkle), "@Sparkle".into());
    }
    let mut repos: Vec<(String, String, PathBuf)> = Vec::new();
    for group in subdirs(&home.join("Development")) {
        for owner in subdirs(&group) {
            for repo in subdirs(&owner) {
                if repo.join(".git").exists() {
                    repos.push((file_name(&owner), file_name(&repo), repo));
                }
            }
        }
    }
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, name, _) in &repos {
        *count.entry(name.as_str()).or_default() += 1;
    }
    for (owner, name, path) in &repos {
        let alias = if count[name.as_str()] > 1 {
            format!("@Development://{owner}/{name}")
        } else {
            format!("@Development://{name}")
        };
        out.insert(paths::abbrev(path), alias);
    }
    out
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

fn hook_command(agent: &str) -> Result<String> {
    let exe = stable_exe(&std::env::current_exe()?, std::env::var_os("PATH").as_deref());
    let s = exe.display().to_string();
    if s.contains(' ') {
        bail!("the path of harness has a space: {s}");
    }
    Ok(format!("{s} hook {agent}"))
}

fn is_ours(hook: &Value) -> bool {
    let cmd = hook["command"].as_str().unwrap_or("");
    let mut parts = cmd.split_whitespace();
    let bin = parts.next().unwrap_or("");
    bin.rsplit('/').next() == Some("harness") && parts.next() == Some("hook")
}

/// Puts the harness hooks into a hooks object, replacing older ones.
pub fn add_hooks(hooks: &mut Map<String, Value>, command: &str) {
    remove_hooks(hooks);
    for event in EVENTS {
        let list = hooks.entry(event).or_insert_with(|| Value::Array(vec![]));
        if let Some(a) = list.as_array_mut() {
            a.push(json!({"hooks": [{"type": "command", "command": command, "timeout": 10, "statusMessage": STATUS}]}));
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

fn edit_json(path: &Path, f: impl FnOnce(&mut Map<String, Value>) -> Result<()>) -> Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}".into(),
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
    };
    let mut root: Value = serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    let obj = root
        .as_object_mut()
        .with_context(|| format!("{} is not an object", path.display()))?;
    let hooks = obj.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .with_context(|| format!("hooks in {} is not an object", path.display()))?;
    f(hooks)?;
    if hooks.is_empty() {
        obj.remove("hooks");
    }
    let new = serde_json::to_string_pretty(&root)? + "\n";
    if new == text {
        return Ok(());
    }
    if path.exists() {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let stamp = chrono::Local::now().format("%Y%m%dT%H%M%S");
        let backup = paths::state_dir().join("backups").join(format!("{name}.{stamp}"));
        std::fs::create_dir_all(backup.parent().unwrap_or(Path::new(".")))?;
        std::fs::write(&backup, &text)?;
    }
    paths::write_atomic(path, &new)?;
    Ok(())
}

pub fn install() -> Result<()> {
    for (agent, path) in [("claude", paths::claude_settings()), ("codex", paths::codex_hooks())] {
        let cmd = hook_command(agent)?;
        edit_json(&path, |h| {
            add_hooks(h, &cmd);
            Ok(())
        })?;
        println!("hooks    {} → {cmd}", paths::abbrev(&path));
    }
    state::log("hooks installed");
    Ok(())
}

pub fn uninstall() -> Result<()> {
    for path in [paths::claude_settings(), paths::codex_hooks()] {
        if !path.exists() {
            continue;
        }
        let mut n = 0;
        edit_json(&path, |h| {
            n = remove_hooks(h);
            Ok(())
        })?;
        println!("hooks    {} ({n} removed)", paths::abbrev(&path));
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
