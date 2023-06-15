//! The context of a session that a later review needs: the commit and the
//! rule files the agent could have loaded, as hashes.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::paths;

/// `git rev-parse --short HEAD` in `cwd`, if it is a repository.
pub fn head(cwd: &Path) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--short", "HEAD"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Rule files of the agent, path → `sha256:…`, uncommitted edits included.
pub fn rules(agent: &str, cwd: &Path) -> Value {
    let home = paths::home();
    let mut files: Vec<PathBuf> = Vec::new();
    if agent == "codex" {
        let codex = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".codex"));
        files.push(codex.join("AGENTS.md"));
        files.push(codex.join("AGENTS.override.md"));
    } else {
        files.push(home.join(".claude").join("CLAUDE.md"));
        collect_md(&home.join(".claude").join("rules"), &mut files);
    }
    let mut dirs: Vec<PathBuf> = cwd
        .ancestors()
        .take_while(|d| *d != home && d.parent().is_some())
        .map(Path::to_path_buf)
        .collect();
    dirs.reverse();
    for d in dirs {
        if agent == "codex" {
            files.push(d.join("AGENTS.override.md"));
            files.push(d.join("AGENTS.md"));
        } else {
            files.push(d.join("CLAUDE.md"));
            files.push(d.join("CLAUDE.local.md"));
            files.push(d.join(".claude").join("CLAUDE.md"));
            collect_md(&d.join(".claude").join("rules"), &mut files);
            files.push(d.join("AGENTS.md"));
        }
    }
    let mut out = Map::new();
    for f in files {
        if let Ok(bytes) = std::fs::read(&f) {
            let hash = Sha256::digest(&bytes);
            let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
            out.insert(paths::abbrev(&f), Value::String(format!("sha256:{hex}")));
        }
    }
    Value::Object(out)
}

fn collect_md(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut list: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    list.sort();
    for p in list {
        if p.is_dir() {
            collect_md(&p, files);
        } else if p.extension().is_some_and(|e| e == "md") {
            files.push(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_project_rules_on_the_way_down() {
        // HOME is set by tests that hold the environment lock.
        let _env = crate::testkit::env();
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("repo/docs");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.path().join("repo/AGENTS.md"), "rules").unwrap();
        let v = rules("codex", &sub);
        let key = paths::abbrev(&dir.path().join("repo/AGENTS.md"));
        assert_eq!(v[&key], format!("sha256:{:x}", Sha256::digest(b"rules")));
    }
}
