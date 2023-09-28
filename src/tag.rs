//! The session tag of Claude Code: the verdict, appended to the transcript
//! as one metadata record, the way the Agent SDK's `tagSession` writes it.
//! This is the only write harness makes to a transcript
//! (`docs/specs/20261203-claude-session-tag.md`).

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::Config;
use crate::{paths, state, store};

/// The end of the transcript Claude Code reads for its session list
/// (`LITE_READ_BUF_SIZE`, 64 KiB in 2.1.334): a tag before it is not shown,
/// so harness does not count it either.
pub const TAIL: u64 = 64 * 1024;

/// How long a sync waits for another one; then it gives up and logs.
const LOCK_WAIT: Duration = Duration::from_secs(2);

/// The transcript as harness may touch it: `<claude dir>/projects/<project>/
/// <id>.jsonl`, a regular file, not empty.
#[derive(Debug, PartialEq)]
pub enum Target {
    Ok,
    /// Missing: Claude Code removed it, as its retention does.
    Gone,
}

pub fn check(path: &Path, id: &str) -> Result<Target> {
    if path.file_name().and_then(|n| n.to_str()) != Some(&format!("{id}.jsonl")) {
        bail!("{} is not the transcript of {id}", path.display());
    }
    if claude_dir(path).is_none() {
        bail!("{} is not under a projects folder of Claude Code", path.display());
    }
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Target::Gone),
        Err(e) => return Err(e).with_context(|| format!("{}", path.display())),
    };
    if !meta.file_type().is_file() {
        bail!("{} is not a regular file", path.display());
    }
    if meta.len() == 0 {
        bail!("{} is empty", path.display());
    }
    Ok(Target::Ok)
}

/// Opens without blocking on a FIFO swapped in after `check`, and refuses
/// anything that is not a regular file.
fn open(path: &Path, append: bool) -> Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .append(append)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
        .with_context(|| format!("{}", path.display()))?;
    if !f.metadata()?.file_type().is_file() {
        bail!("{} is not a regular file", path.display());
    }
    Ok(f)
}

/// The tag the transcript shows: the last `tag` record in its last `TAIL`
/// bytes; `None` when there is none or the last one cleared it.
pub fn current(path: &Path) -> Result<Option<String>> {
    let mut f = open(path, false)?;
    let len = f.metadata()?.len();
    let from = len.saturating_sub(TAIL);
    // One byte before the window says whether its first line is whole.
    let start = from.saturating_sub(1);
    f.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::with_capacity((len - start) as usize);
    f.take(len - start).read_to_end(&mut buf)?;
    let body = if from == 0 {
        &buf[..]
    } else if buf.first() == Some(&b'\n') {
        &buf[1..]
    } else {
        // A cut first line is not a record.
        match buf.iter().position(|&b| b == b'\n') {
            Some(i) => &buf[i + 1..],
            None => &[][..],
        }
    };
    let mut tag = None;
    for line in body.split(|&b| b == b'\n') {
        // Most lines are dialogue; only a line with the key is parsed.
        if !line.windows(5).any(|w| w == b"\"tag\"") {
            continue;
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if v["type"] == "tag" {
            tag = v["tag"].as_str().map(str::to_string);
        }
    }
    Ok(tag.filter(|t| !t.is_empty()))
}

/// What to do with a session's tag.
#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    /// The tag already is the verdict.
    Same,
    /// No tag, or the one harness wrote: append the verdict.
    Write,
    /// A tag harness did not write: the user's.
    Users(String),
}

/// R-4 to R-6: the current tag, the one harness last wrote, the wanted one.
pub fn plan(current: Option<&str>, own: Option<&str>, wanted: &str) -> Plan {
    match current {
        Some(c) if c == wanted => Plan::Same,
        None => Plan::Write,
        Some(c) if own == Some(c) => Plan::Write,
        Some(c) => Plan::Users(c.to_string()),
    }
}

/// The line `tagSession` of the Agent SDK appends, without the `uuid` and
/// `timestamp` its session stores add.
pub fn record(id: &str, tag: &str) -> String {
    json!({"type": "tag", "tag": tag, "sessionId": id}).to_string() + "\n"
}

/// Appends the tag record to the transcript; never creates, truncates or
/// rewrites it. `check` first.
fn append(path: &Path, id: &str, tag: &str) -> Result<()> {
    let mut f = open(path, true)?;
    let len = f.metadata()?.len();
    if len == 0 {
        bail!("{} is empty", path.display());
    }
    let mut last = [0u8; 1];
    f.seek(SeekFrom::Start(len - 1))?;
    f.read_exact(&mut last)?;
    let mut line = String::new();
    if last[0] != b'\n' {
        line.push('\n');
    }
    line.push_str(&record(id, tag));
    f.write_all(line.as_bytes())?;
    Ok(())
}

/// Whether a running interactive Claude holds the session: Claude keeps
/// `sessions/<pid>.json` beside `projects/` for each. Undocumented, so best
/// effort: unreadable means not running, and `claude -p` keeps no such file.
pub fn live(transcript: &Path, id: &str) -> bool {
    let Some(dir) = claude_dir(transcript) else {
        return false;
    };
    let Ok(entries) = std::fs::read_dir(dir.join("sessions")) else {
        return false;
    };
    entries.flatten().any(|e| {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "json") {
            return false;
        }
        let Some(v) = state::load::<Value>(&p) else {
            return false;
        };
        let pid = v["pid"].as_u64().and_then(|p| i32::try_from(p).ok());
        v["sessionId"] == id && pid.is_some_and(alive)
    })
}

/// `<claude dir>` of `<claude dir>/projects/<project>/<id>.jsonl`.
fn claude_dir(transcript: &Path) -> Option<PathBuf> {
    let projects = transcript.parent()?.parent()?;
    (projects.file_name()? == "projects").then(|| projects.parent().map(Path::to_path_buf))?
}

fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    pid > 0
        && (unsafe { libc::kill(pid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

/// The tag harness wrote last for a session, kept outside the note and the
/// transcript.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Own {
    pub tag: String,
    pub at: String,
}

fn own_path(key: &str) -> PathBuf {
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    paths::state_dir().join("tags").join(format!("{safe}.json"))
}

pub fn own(key: &str) -> Option<String> {
    state::load::<Own>(&own_path(key)).map(|o| o.tag)
}

fn remember(key: &str, tag: &str) -> Result<()> {
    let p = own_path(key);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    state::save(
        &p,
        &Own {
            tag: tag.into(),
            at: state::now(),
        },
    )
}

/// What `sync` did.
#[derive(Debug, Clone, PartialEq)]
pub enum Done {
    /// Not a Claude session, no note, or tagging is off.
    Skipped,
    /// The transcript is gone.
    Gone,
    /// The tag already was the verdict.
    Same(String),
    /// The verdict was appended.
    Written(String),
    /// The user's tag stays.
    Kept { users: String, wanted: String },
    /// A running Claude holds the session.
    Live,
}

/// The verdict of the note and its transcript, when the session is one
/// harness tags.
fn target(cfg: &Config, key: &str) -> Option<(String, PathBuf)> {
    if !cfg.claude.tag || store::split_key(key).0 != "claude" {
        return None;
    }
    let n = store::read(&store::note_path(cfg, key)).ok()?;
    let wanted = n
        .get("result")
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| "wip".into());
    let transcript = paths::expand(n.data()?["transcript"].as_str()?);
    Some((wanted, transcript))
}

/// Before the card: a tag equal to the verdict the note has now becomes
/// harness's own (R-4), so that a new verdict replaces it; any other tag
/// harness did not write is the user's, and the card offers to replace it.
/// Failures are logged; the card then offers nothing.
pub fn users_tag(cfg: &Config, key: &str) -> Option<String> {
    let offer = || -> Result<Option<String>> {
        if target(cfg, key).is_none() {
            return Ok(None);
        }
        let _g = state::lock("tags", LOCK_WAIT)?;
        let Some((wanted, transcript)) = target(cfg, key) else {
            return Ok(None);
        };
        if check(&transcript, store::split_key(key).1)? == Target::Gone {
            return Ok(None);
        }
        match plan(current(&transcript)?.as_deref(), own(key).as_deref(), &wanted) {
            Plan::Same => {
                if own(key).as_deref() != Some(&wanted) {
                    remember(key, &wanted)?;
                }
                Ok(None)
            }
            Plan::Users(t) => Ok(Some(t)),
            Plan::Write => Ok(None),
        }
    };
    offer().unwrap_or_else(|e| {
        state::log(&format!("tag: {key}: {e:#}"));
        None
    })
}

/// Sets the tag of a Claude session to the verdict of its note, by the
/// rules of the spec: `replace` lets the verdict replace the user's tag.
pub fn sync(cfg: &Config, key: &str, replace: bool) -> Result<Done> {
    sync_with(cfg, key, replace, false)
}

/// `dry`: decides as a write would, without writing anything.
pub fn sync_with(cfg: &Config, key: &str, replace: bool, dry: bool) -> Result<Done> {
    if target(cfg, key).is_none() {
        return Ok(Done::Skipped);
    }
    // One sync at a time: the note, the tag and the record of harness's
    // own tag are read under the lock, so a stale verdict is never written.
    let _g = state::lock("tags", LOCK_WAIT)?;
    let Some((wanted, transcript)) = target(cfg, key) else {
        return Ok(Done::Skipped);
    };
    let id = store::split_key(key).1;
    if check(&transcript, id)? == Target::Gone {
        return Ok(Done::Gone);
    }
    let own_tag = own(key);
    let users = match plan(current(&transcript)?.as_deref(), own_tag.as_deref(), &wanted) {
        Plan::Same => {
            if !dry && own_tag.as_deref() != Some(&wanted) {
                remember(key, &wanted)?;
            }
            return Ok(Done::Same(wanted));
        }
        Plan::Users(u) if !replace => return Ok(Done::Kept { users: u, wanted }),
        Plan::Users(u) => Some(u),
        Plan::Write => None,
    };
    if live(&transcript, id) {
        return Ok(Done::Live);
    }
    if dry {
        return Ok(Done::Written(wanted));
    }
    append(&transcript, id, &wanted)?;
    if let Err(e) = remember(key, &wanted) {
        // The tag is in the transcript; the next verdict will take it for
        // the user's and keep it.
        state::log(&format!(
            "tag: {key}: #{wanted} written, but not recorded as harness's: {e:#}"
        ));
    }
    if let Some(u) = users {
        state::log(&format!("tag: {key}: #{u} replaced by #{wanted}, as asked"));
    }
    Ok(Done::Written(wanted))
}

/// `harness mark`: a tag equal to the verdict before is harness's (R-4), so
/// the new verdict replaces it; a tag of the user's stays. Inside the
/// running session the tag waits for its exit (R-7).
pub fn mark(cfg: &Config, key: &str, result: &str, why: Option<&str>) -> Result<()> {
    let _ = users_tag(cfg, key);
    store::mark(cfg, key, result, why)?;
    sync_quietly(cfg, key, false);
    Ok(())
}

/// `sync` for the launcher and `mark`: silent, every outcome but the
/// ordinary ones goes to `harness.log`.
pub fn sync_quietly(cfg: &Config, key: &str, replace: bool) {
    match sync(cfg, key, replace) {
        Ok(Done::Kept { users, wanted }) => state::log(&format!(
            "tag: {key}: the user's tag #{users} stays; the verdict is {wanted}"
        )),
        Ok(Done::Live) => state::log(&format!("tag: {key}: a running Claude holds the session; not tagged")),
        Ok(Done::Gone) => state::log(&format!("tag: {key}: the transcript is gone; not tagged")),
        Ok(_) => {}
        Err(e) => state::log(&format!("tag: {key}: {e:#}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    const ID: &str = "11111111-2222-4333-8444-555555555555";
    const HI: &str = r#"{"type":"user","message":{"content":"hi"}}"#;

    /// A note whose transcript sits where Claude keeps them.
    fn setup(dir: &Path, lines: &[&str]) -> (Config, String, PathBuf) {
        let proj = dir.join("claude").join("projects").join("-x");
        std::fs::create_dir_all(&proj).unwrap();
        let cfg = testkit::config(dir);
        let key = testkit::note(&cfg, &proj, ID, lines);
        forget(&key);
        (cfg, key, proj.join(format!("{ID}.jsonl")))
    }

    fn forget(key: &str) {
        let _ = std::fs::remove_file(own_path(key));
    }

    #[test]
    fn the_last_tag_record_in_the_tail_is_the_tag() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.jsonl");
        std::fs::write(
            &p,
            "{\"type\":\"user\",\"message\":{\"content\":\"the \\\"tag\\\" word\"}}\n",
        )
        .unwrap();
        assert_eq!(current(&p).unwrap(), None);
        std::fs::write(
            &p,
            format!(
                "{}{}not json\n",
                record(ID, "x"),
                "{\"type\":\"tag\",\"tag\":\"y\",\"sessionId\":\"s\",\"uuid\":\"u\"}\n"
            ),
        )
        .unwrap();
        assert_eq!(current(&p).unwrap().as_deref(), Some("y"));
        std::fs::write(&p, record(ID, "y") + &record(ID, "")).unwrap();
        assert_eq!(current(&p).unwrap(), None, "an empty tag clears it");
        let filler = format!("{HI}\n").repeat((TAIL as usize) / HI.len() + 1);
        std::fs::write(&p, record(ID, "old") + &filler).unwrap();
        assert_eq!(current(&p).unwrap(), None, "a tag the list does not see does not count");
        std::fs::write(&p, filler + &record(ID, "new")).unwrap();
        assert_eq!(current(&p).unwrap().as_deref(), Some("new"));
    }

    #[test]
    fn a_whole_record_at_the_edge_of_the_tail_counts_and_a_cut_one_does_not() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.jsonl");
        let tag = record(ID, "review");
        let line = format!("{HI}\n");
        // Dialogue after the tag fills the rest of the window exactly.
        let mut after = line.repeat((TAIL as usize - tag.len()) / line.len());
        let pad = TAIL as usize - tag.len() - after.len();
        if pad > 0 {
            after.push_str(&" ".repeat(pad - 1));
            after.push('\n');
        }
        assert_eq!(tag.len() + after.len(), TAIL as usize);
        std::fs::write(&p, format!("{line}{tag}{after}")).unwrap();
        assert_eq!(current(&p).unwrap().as_deref(), Some("review"), "whole at the edge");
        std::fs::write(&p, format!("{line}x{tag}{after}")).unwrap();
        assert_eq!(current(&p).unwrap(), None, "a line that is not a record");
        std::fs::write(&p, format!("{line}{tag}{after}x\n")).unwrap();
        assert_eq!(current(&p).unwrap(), None, "a whole record cut by the edge");
    }

    #[test]
    fn the_plan_owns_only_what_harness_wrote() {
        assert_eq!(plan(None, None, "wip"), Plan::Write);
        assert_eq!(plan(Some("wip"), None, "wip"), Plan::Same);
        assert_eq!(plan(Some("wip"), Some("wip"), "success"), Plan::Write);
        assert_eq!(plan(Some("wip"), None, "success"), Plan::Users("wip".into()));
        assert_eq!(
            plan(Some("review"), Some("wip"), "success"),
            Plan::Users("review".into())
        );
    }

    #[test]
    fn the_record_is_the_sdks_line() {
        assert_eq!(
            record(ID, "wip"),
            format!("{{\"type\":\"tag\",\"tag\":\"wip\",\"sessionId\":\"{ID}\"}}\n")
        );
    }

    #[test]
    fn only_the_sessions_own_transcript_is_a_target() {
        let d = tempfile::tempdir().unwrap();
        let proj = d.path().join("projects").join("-x");
        std::fs::create_dir_all(&proj).unwrap();
        let p = proj.join(format!("{ID}.jsonl"));
        assert_eq!(check(&p, ID).unwrap(), Target::Gone);
        std::fs::write(&p, "").unwrap();
        assert!(check(&p, ID).is_err(), "empty");
        std::fs::write(&p, HI).unwrap();
        assert_eq!(check(&p, ID).unwrap(), Target::Ok);
        assert!(check(&p, "other").is_err(), "another session's name");
        let elsewhere = d.path().join(format!("{ID}.jsonl"));
        std::fs::write(&elsewhere, HI).unwrap();
        assert!(check(&elsewhere, ID).is_err(), "not under projects/");
        let fifo = proj.join("22222222-2222-4333-8444-555555555555.jsonl");
        let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        // SAFETY: a plain mkfifo on a path in a temporary folder.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert!(check(&fifo, "22222222-2222-4333-8444-555555555555").is_err(), "a FIFO");
        assert!(current(&fifo).is_err(), "never blocks on a FIFO");
        let link = proj.join("33333333-2222-4333-8444-555555555555.jsonl");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        assert!(
            check(&link, "33333333-2222-4333-8444-555555555555").is_err(),
            "a symlink"
        );
    }

    #[test]
    fn append_ends_the_last_line_and_never_creates() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.jsonl");
        assert!(append(&p, ID, "wip").is_err());
        assert!(!p.exists(), "never created");
        std::fs::write(&p, "{\"type\":\"user\"}").unwrap();
        append(&p, ID, "wip").unwrap();
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            format!("{{\"type\":\"user\"}}\n{}", record(ID, "wip"))
        );
    }

    #[test]
    fn a_verdict_is_appended_once_and_replaces_harnesss_own_tag() {
        let _g = testkit::env();
        let d = tempfile::tempdir().unwrap();
        let (cfg, key, t) = setup(d.path(), &[HI]);
        assert_eq!(sync(&cfg, &key, false).unwrap(), Done::Written("wip".into()));
        assert_eq!(sync(&cfg, &key, false).unwrap(), Done::Same("wip".into()));
        store::mark(&cfg, &key, "success", None).unwrap();
        assert_eq!(sync(&cfg, &key, false).unwrap(), Done::Written("success".into()));
        let text = std::fs::read_to_string(&t).unwrap();
        assert_eq!(text.matches("\"type\":\"tag\"").count(), 2);
        assert_eq!(current(&t).unwrap().as_deref(), Some("success"));
    }

    #[test]
    fn the_users_tag_stays_unless_replace_is_asked() {
        let _g = testkit::env();
        let d = tempfile::tempdir().unwrap();
        let user = record(ID, "review");
        let (cfg, key, t) = setup(d.path(), &[HI, user.trim_end()]);
        assert_eq!(users_tag(&cfg, &key).as_deref(), Some("review"));
        let before = std::fs::read(&t).unwrap();
        assert_eq!(
            sync(&cfg, &key, false).unwrap(),
            Done::Kept {
                users: "review".into(),
                wanted: "wip".into()
            }
        );
        assert_eq!(std::fs::read(&t).unwrap(), before, "untouched");
        assert_eq!(sync(&cfg, &key, true).unwrap(), Done::Written("wip".into()));
        assert_eq!(current(&t).unwrap().as_deref(), Some("wip"));
        assert_eq!(users_tag(&cfg, &key), None);
    }

    #[test]
    fn a_tag_equal_to_the_verdict_before_the_card_is_harnesss_and_a_new_verdict_replaces_it() {
        let _g = testkit::env();
        let d = tempfile::tempdir().unwrap();
        // Tagged by hand or by another machine: harness has no record of it.
        let tag = record(ID, "wip");
        let (cfg, key, t) = setup(d.path(), &[HI, tag.trim_end()]);
        let before = std::fs::read(&t).unwrap();
        assert_eq!(users_tag(&cfg, &key), None, "nothing to offer");
        assert_eq!(std::fs::read(&t).unwrap(), before, "adopted without a write");
        assert_eq!(own(&key).as_deref(), Some("wip"));
        store::mark(&cfg, &key, "success", None).unwrap();
        assert_eq!(sync(&cfg, &key, false).unwrap(), Done::Written("success".into()));
    }

    #[test]
    fn mark_adopts_a_tag_equal_to_the_verdict_before_it() {
        let _g = testkit::env();
        let d = tempfile::tempdir().unwrap();
        let tag = record(ID, "wip");
        let (cfg, key, t) = setup(d.path(), &[HI, tag.trim_end()]);
        mark(&cfg, &key, "failure", None).unwrap();
        assert_eq!(current(&t).unwrap().as_deref(), Some("failure"));
        assert_eq!(own(&key).as_deref(), Some("failure"));
    }

    #[test]
    fn off_codex_gone_and_dry_runs_write_nothing() {
        let _g = testkit::env();
        let d = tempfile::tempdir().unwrap();
        let (mut cfg, key, t) = setup(d.path(), &[HI]);
        let before = std::fs::read(&t).unwrap();
        assert_eq!(sync_with(&cfg, &key, false, true).unwrap(), Done::Written("wip".into()));
        assert_eq!(own(&key), None);
        cfg.claude.tag = false;
        assert_eq!(sync(&cfg, &key, false).unwrap(), Done::Skipped);
        cfg.claude.tag = true;
        assert_eq!(sync(&cfg, "codex-019a", false).unwrap(), Done::Skipped);
        assert_eq!(std::fs::read(&t).unwrap(), before);
        std::fs::remove_file(&t).unwrap();
        assert_eq!(
            sync_with(&cfg, &key, false, true).unwrap(),
            Done::Gone,
            "a dry run says it too"
        );
        assert_eq!(sync(&cfg, &key, false).unwrap(), Done::Gone);
        assert!(!t.exists(), "never created");
    }

    #[test]
    fn a_session_a_running_claude_holds_is_not_tagged() {
        let _g = testkit::env();
        let d = tempfile::tempdir().unwrap();
        let (cfg, key, t) = setup(d.path(), &[HI]);
        let sessions = d.path().join("claude").join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        let me = std::process::id();
        let pidfile = sessions.join(format!("{me}.json"));
        std::fs::write(&pidfile, json!({"pid": me, "sessionId": ID}).to_string()).unwrap();
        assert!(live(&t, ID));
        assert_eq!(sync(&cfg, &key, false).unwrap(), Done::Live);
        assert_eq!(current(&t).unwrap(), None);
        std::fs::write(&pidfile, json!({"pid": me, "sessionId": "other"}).to_string()).unwrap();
        assert!(!live(&t, ID));
    }

    #[test]
    fn a_sync_waits_for_another_and_then_gives_up() {
        let _g = testkit::env();
        let d = tempfile::tempdir().unwrap();
        let (cfg, key, t) = setup(d.path(), &[HI]);
        let before = std::fs::read(&t).unwrap();
        let held = state::lock("tags", Duration::ZERO).unwrap();
        let err = sync(&cfg, &key, false).unwrap_err();
        assert!(format!("{err:#}").contains("busy"), "{err:#}");
        assert_eq!(std::fs::read(&t).unwrap(), before);
        drop(held);
        assert_eq!(sync(&cfg, &key, false).unwrap(), Done::Written("wip".into()));
    }
}
