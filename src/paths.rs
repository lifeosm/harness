//! Where harness keeps its files, and how paths are shown in notes.

use std::env;
use std::path::{Path, PathBuf};

pub fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Expands a leading `~` to the home directory.
pub fn expand(s: &str) -> PathBuf {
    if s == "~" {
        home()
    } else if let Some(rest) = s.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(s)
    }
}

/// Shows a path under the home directory as `~/...`.
pub fn abbrev(p: &Path) -> String {
    let home = home();
    match p.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

/// `~/.config/harness/config.toml`, or `$HARNESS_CONFIG`.
pub fn config_file() -> PathBuf {
    if let Some(p) = env::var_os("HARNESS_CONFIG") {
        return PathBuf::from(p);
    }
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"));
    base.join("harness").join("config.toml")
}

/// `~/.local/state/harness`, or `$HARNESS_STATE`.
pub fn state_dir() -> PathBuf {
    if let Some(p) = env::var_os("HARNESS_STATE") {
        return PathBuf::from(p);
    }
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local").join("state"));
    base.join("harness")
}

/// `~/.claude/settings.json`, or `$HARNESS_CLAUDE_SETTINGS`.
pub fn claude_settings() -> PathBuf {
    env::var_os("HARNESS_CLAUDE_SETTINGS")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".claude").join("settings.json"))
}

/// `$CODEX_HOME/hooks.json` (default `~/.codex`), or `$HARNESS_CODEX_HOOKS`.
pub fn codex_hooks() -> PathBuf {
    if let Some(p) = env::var_os("HARNESS_CODEX_HOOKS") {
        return PathBuf::from(p);
    }
    let base = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".codex"));
    base.join("hooks.json")
}

/// Writes a file through a temporary sibling and a rename.
pub fn write_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_and_abbrev_round_trip() {
        let p = expand("~/Reflection/Logbook");
        assert!(p.is_absolute());
        assert_eq!(abbrev(&p), "~/Reflection/Logbook");
        assert_eq!(abbrev(Path::new("/opt/x")), "/opt/x");
    }
}
