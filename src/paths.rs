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
    expand_in(&home(), s)
}

/// Expands a leading `~` to `home`.
pub fn expand_in(home: &Path, s: &str) -> PathBuf {
    if s == "~" {
        home.to_path_buf()
    } else if let Some(rest) = s.strip_prefix("~/") {
        home.join(rest)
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

/// Writes a file through a temporary sibling and a rename. A symlink, as a
/// dotfiles manager makes, stays one: the file it ends at is replaced. A file
/// that exists keeps its mode.
pub fn write_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    let path = &resolve_link(path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, content)?;
    let kept = match std::fs::metadata(path) {
        Ok(m) => std::fs::set_permissions(&tmp, m.permissions()),
        Err(_) => Ok(()),
    };
    let done = kept.and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// The file a chain of symlinks ends at, which may not exist yet; the path
/// itself when it is not a symlink.
fn resolve_link(path: &Path) -> PathBuf {
    let mut p = path.to_path_buf();
    // As many as the kernel follows before it calls it a loop.
    for _ in 0..32 {
        match std::fs::read_link(&p) {
            Ok(target) if target.is_absolute() => p = target,
            Ok(target) => p = p.parent().unwrap_or(Path::new("/")).join(target),
            Err(_) => break,
        }
    }
    p
}

/// Keeps a copy of `bytes`, the content of the file `name`, in `dir` as
/// `<name>.<stamp>`, and returns its path. A copy of that name already there
/// is never replaced: the next one gets `.1`, `.2` and so on after it.
pub fn backup(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let stamp = chrono::Local::now().format("%Y%m%dT%H%M%S").to_string();
    backup_at(dir, name, bytes, &stamp)
}

fn backup_at(dir: &Path, name: &str, bytes: &[u8], stamp: &str) -> std::io::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let base = format!("{name}.{stamp}");
    for n in 0..1000 {
        let path = if n == 0 {
            dir.join(&base)
        } else {
            dir.join(format!("{base}.{n}"))
        };
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        // A copy cut short is no copy: it goes, and the file it was to
        // protect is left alone by the caller.
        if let Err(e) = f.write_all(bytes).and_then(|()| f.sync_all()) {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        format!("1000 copies of {name} in one second"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_and_abbrev_round_trip() {
        // HOME is set by tests that hold the environment lock.
        let _env = crate::testkit::env();
        let p = expand("~/Reflection/Logbook");
        assert!(p.is_absolute());
        assert_eq!(abbrev(&p), "~/Reflection/Logbook");
        assert_eq!(abbrev(Path::new("/opt/x")), "/opt/x");
    }

    #[test]
    fn a_backup_never_replaces_an_earlier_one() {
        let dir = tempfile::tempdir().unwrap();
        let b = dir.path().join("backups");
        let first = backup_at(&b, "settings.json", b"{\"a\": 1}\n", "20261129T130512").unwrap();
        let second = backup_at(&b, "settings.json", b"{}\n", "20261129T130512").unwrap();
        let third = backup_at(&b, "settings.json", b"", "20261129T130512").unwrap();
        assert_eq!(first, b.join("settings.json.20261129T130512"));
        assert_eq!(second, b.join("settings.json.20261129T130512.1"));
        assert_eq!(third, b.join("settings.json.20261129T130512.2"));
        assert_eq!(std::fs::read(&first).unwrap(), b"{\"a\": 1}\n");
        assert_eq!(std::fs::read(&second).unwrap(), b"{}\n");
        assert_eq!(std::fs::read(&third).unwrap(), b"");
        // A directory that cannot be made is an error, and no copy is claimed.
        std::fs::write(dir.path().join("file"), "").unwrap();
        assert!(backup_at(&dir.path().join("file/b"), "x", b"y", "1").is_err());
    }

    #[test]
    fn a_write_goes_through_a_symlink_and_keeps_the_mode() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = tempfile::tempdir().unwrap();
        let dots = dir.path().join("dotfiles/claude");
        let home = dir.path().join("home/.claude");
        std::fs::create_dir_all(&dots).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let real = dots.join("settings.json");
        std::fs::write(&real, "{}").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        // A relative link, as stow makes, to an absolute one.
        let rel = home.join("settings.json");
        symlink("../../dotfiles/claude/settings.json", &rel).unwrap();
        let abs = dir.path().join("abs.json");
        symlink(&rel, &abs).unwrap();
        write_atomic(&abs, "{\"a\": 1}").unwrap();
        assert!(std::fs::symlink_metadata(&abs).unwrap().file_type().is_symlink());
        assert!(std::fs::symlink_metadata(&rel).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "{\"a\": 1}");
        assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
        // A plain file keeps its mode too; a new one gets the default.
        let plain = dir.path().join("config.toml");
        std::fs::write(&plain, "").unwrap();
        std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o640)).unwrap();
        write_atomic(&plain, "x").unwrap();
        assert_eq!(std::fs::metadata(&plain).unwrap().permissions().mode() & 0o777, 0o640);
        write_atomic(&dir.path().join("new/file"), "y").unwrap();
        assert_eq!(std::fs::read_to_string(dir.path().join("new/file")).unwrap(), "y");
        // No temporary file is left behind.
        assert!(
            std::fs::read_dir(&dots)
                .unwrap()
                .all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp"))
        );
    }
}
