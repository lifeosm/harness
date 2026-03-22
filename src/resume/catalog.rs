//! Join local history to notes by exact key. No part of a note is a command.
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{cli::Agent, codex, process};
use crate::{agy, config::Config, note, paths, state, store, ui};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Personal,
    Agent,
    Batch,
    #[default]
    Unknown,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Personal => "Personal",
            Self::Agent => "Agent work",
            Self::Batch => "Batch",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    pub archived: bool,
    pub kind: Option<Kind>,
}

fn preference_path(key: &str) -> PathBuf {
    paths::state_dir().join("resume").join(format!("{key}.json"))
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub key: String,
    pub title: String,
    pub preview: String,
    pub workspaces: Vec<PathBuf>,
    pub project: String,
    pub cwd: PathBuf,
    pub root: PathBuf,
    pub result: String,
    pub when: i64,
    pub kind: Kind,
    pub evidence: String,
    pub model: String,
    pub parent: Option<String>,
    pub children: usize,
    pub prefs: Preferences,
    pub blocked: Option<&'static str>,
    pub file: Option<PathBuf>,
    pub search: String,
    pub revision: Option<[u8; 32]>,
    pub rollout: Option<PathBuf>,
}

impl Row {
    pub fn reindex(&mut self) {
        let r = self;
        r.search = format!(
            "{} {} {} {} {} {} {}",
            r.title,
            r.key,
            r.project,
            r.cwd.display(),
            r.model,
            r.result,
            r.parent.as_deref().unwrap_or("")
        )
        .to_lowercase();
        for dir in &r.workspaces {
            r.search.push(' ');
            r.search.push_str(&dir.to_string_lossy().to_lowercase());
        }
    }
    pub fn agent(&self) -> &str {
        store::split_key(&self.key).0
    }
    pub fn id(&self) -> &str {
        store::split_key(&self.key).1
    }
    pub fn origin(&self) -> Kind {
        self.prefs.kind.unwrap_or(self.kind)
    }
    pub fn save(&mut self, prefs: Preferences) -> Result<()> {
        ensure!(valid_key(&self.key), "Invalid session key");
        let _guard = state::try_lock("resume").ok_or_else(|| anyhow::anyhow!("Another browser is saving"))?;
        let path = preference_path(&self.key);
        ensure!(
            preferences(&path)? == self.prefs,
            "Session changed. Refresh before saving."
        );
        state::save(&path, &prefs)?;
        self.prefs = prefs;
        Ok(())
    }
}

fn preferences(path: &Path) -> Result<Preferences> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
        _ => Ok(serde_json::from_slice(&read_small(path, 4096)?)?),
    }
}

pub fn project_root(cfg: &Config, cwd: &Path) -> PathBuf {
    let git = cwd.ancestors().find(|p| p.join(".git").exists());
    let alias = cfg
        .resolve(cwd)
        .and_then(|m| m.root.canonicalize().ok())
        .filter(|p| cwd.starts_with(p));
    match (git, alias) {
        (Some(g), Some(a)) if a.starts_with(g) => a,
        (Some(g), _) => g.to_owned(),
        (_, a) => a.unwrap_or_else(|| cwd.to_owned()),
    }
}

pub fn valid(id: &str) -> bool {
    uuid::Uuid::try_parse(id).is_ok_and(|u| u.to_string() == id)
}
fn valid_key(k: &str) -> bool {
    let (agent, id) = store::split_key(k);
    matches!(agent, "agy" | "claude" | "codex") && valid(id)
}

pub(super) fn regular(path: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    ensure!(f.metadata()?.is_file(), "Not a regular file");
    Ok(f)
}
pub(super) fn read_small(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    regular(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "File too large");
    Ok(bytes)
}
fn nonempty(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}
fn mtime(m: &fs::Metadata) -> i64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64)
}
fn files(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_owned()
}

#[derive(Default)]
struct Index {
    sessions: HashMap<String, state::Session>,
    notes: HashMap<String, note::Note>,
    parents: HashMap<String, String>,
    children: HashMap<String, HashSet<String>>,
    broken: HashSet<String>,
}

impl Index {
    fn link(&mut self, root: &str, thread: &Value) {
        let Some(child) = thread["ref"].as_str() else { return };
        if child == root || child.len() > 180 {
            return;
        }
        self.children.entry(root.into()).or_default().insert(child.into());
        if valid_key(child) {
            self.parents.entry(child.into()).or_insert_with(|| root.to_owned());
        }
    }
    fn load(cfg: &Config, stop: &AtomicBool) -> Self {
        let mut index = Self::default();
        for path in files(&paths::state_dir().join("sessions")) {
            if stop.load(Ordering::Relaxed) {
                return index;
            }
            let Some(key) = path.file_stem().and_then(|x| x.to_str()).filter(|k| valid_key(k)) else {
                continue;
            };
            if let Some(s) = read_small(&path, 2 << 20)
                .ok()
                .and_then(|b| serde_json::from_slice::<state::Session>(&b).ok())
                && s.key == key
                && (s.agent.as_str(), s.id.as_str()) == store::split_key(key)
            {
                for t in &s.threads {
                    index.link(key, t);
                }
                index.sessions.insert(s.key.clone(), s);
            }
        }
        for path in files(&cfg.stream_dir()) {
            if stop.load(Ordering::Relaxed) {
                return index;
            }
            let Some(key) = path
                .file_name()
                .and_then(|p| p.to_str())
                .and_then(|p| p.strip_suffix(".md"))
                .filter(|k| valid_key(k))
            else {
                continue;
            };
            if let Some(n) = read_small(&path, 2 << 20)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .map(|s| note::Note::parse(&s))
                && let Some(d) = n.data()
                && d["schema"] == note::SCHEMA
                && d["agent"] == store::split_key(key).0
                && n.get("session")
                    .is_none_or(|cmd| store::key_of_command(&cmd).as_deref() == Some(key))
            {
                for t in d["threads"].as_array().into_iter().flatten() {
                    index.link(key, t);
                }
                index.notes.insert(key.into(), n);
            } else {
                index.broken.insert(key.into());
            }
        }
        index
    }
    fn enrich(&self, cfg: &Config, mut r: Row) -> Option<Row> {
        if !valid_key(&r.key) || !r.cwd.is_absolute() {
            return None;
        }
        let s = self.sessions.get(&r.key);
        let n = self.notes.get(&r.key);
        let root = s.is_some_and(|s| s.role == state::Role::Root) || n.is_some();
        if let Some(parent) = s.filter(|s| s.role == state::Role::Thread).and_then(|s| s.root.clone()) {
            r.parent = Some(parent);
        }
        if r.parent.is_some() || s.is_some_and(|s| s.role == state::Role::Thread) {
            r.kind = Kind::Agent;
            r.blocked = Some("Nested task · resume its parent");
            r.evidence = "Linked to a parent session".into();
        }
        // A foreign note can mention a pre-existing independent session.
        // Only native parentage or an explicit thread role inhibits launch.
        if !root
            && r.parent.is_none()
            && let Some(parent) = self.parents.get(&r.key)
        {
            r.evidence = "Also referenced by another session".into();
            if r.kind != Kind::Personal {
                r.kind = Kind::Agent;
            }
            r.parent = Some(parent.clone());
        }
        if r.agent() == "agy" && root && r.kind == Kind::Unknown {
            r.kind = Kind::Personal;
            r.evidence = "Tracked CLI root · inferred".into();
        }
        r.children = self.children.get(&r.key).map_or(0, HashSet::len);
        r.result = if self.broken.contains(&r.key) { "?" } else { "—" }.into();
        if let Some(n) = n {
            r.revision = Some(super::review::revision(n, &r.key));
            let d = n.data()?;
            r.result = n
                .get("result")
                .filter(|v| store::RESULTS.contains(&v.as_str()))
                .unwrap_or_else(|| "?".into());
            let last = d["title"]["value"].as_str();
            let title = n.get("title").filter(|t| !t.trim().is_empty());
            let h1 = n.h1().filter(|t| t != &store::placeholder_title(&r.key));
            let manual = title
                .as_ref()
                .filter(|t| Some(t.as_str()) != last)
                .or_else(|| h1.as_ref().filter(|t| Some(t.as_str()) != last));
            if let Some(t) = manual.or_else(|| title.as_ref().or(h1.as_ref()).filter(|_| r.title.is_empty())) {
                r.title = t.clone();
            }
            if let Some(m) = d["model"].as_str().filter(|s| !s.is_empty()) {
                r.model = m.to_owned();
            }
        }
        if r.title.is_empty() && !r.preview.is_empty() {
            r.title = format!("› {}", r.preview);
            r.evidence.push_str(" · prompt preview");
        }
        if r.title.is_empty() {
            r.title = store::placeholder_title(&r.key)
        }
        r.preview.clear();
        r.title = ui::clean(&r.title);
        r.model = ui::clean(&r.model);
        if let Ok(real) = r.cwd.canonicalize()
            && real.is_dir()
        {
            r.cwd = real;
            r.root = project_root(cfg, &r.cwd);
        } else {
            r.blocked = Some("Working directory unavailable");
            r.root = r.cwd.clone();
        }
        r.project = ui::clean(&cfg.project(&r.root));
        match preferences(&preference_path(&r.key)) {
            Ok(p) => r.prefs = p,
            Err(_) => r.blocked = Some("Unreadable harness preferences"),
        }
        r.reindex();
        Some(r)
    }
}

pub enum Update {
    Rows(Vec<Row>),
    Warning(String),
    Finished(Agent, Source),
}

#[derive(Default)]
pub enum Source {
    #[default]
    Idle,
    Reading,
    Ready,
    Partial(String),
    Failed(String),
}
impl Source {
    pub fn status(&self) -> &str {
        match self {
            Self::Idle => "Not loaded · change Agent in f",
            Self::Reading => "Loading...",
            Self::Ready => "Loaded",
            Self::Partial(_) => "Partial",
            Self::Failed(_) => "Unavailable",
        }
    }
    pub fn problem(&self) -> Option<&str> {
        match self {
            Self::Partial(msg) | Self::Failed(msg) => Some(msg),
            _ => None,
        }
    }
}

/// The three independent readers share one snapshot, including links from
/// notes belonging to another agent. Only requested native catalogs are opened.
#[derive(Default)]
pub struct Catalog(OnceLock<Index>);
impl Catalog {
    pub fn load(&self, agent: Agent, cfg: &Config, tx: Sender<Update>, stop: &AtomicBool) {
        let index = self.0.get_or_init(|| {
            let index = Index::load(cfg, stop);
            if !index.broken.is_empty() {
                let _ = tx.send(Update::Warning("Some notes could not be read".into()));
            }
            index
        });
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let mut partial = None;
        let mut any = false;
        let mut send = |rows: Vec<Row>| {
            let rows: Vec<_> = rows
                .into_iter()
                .take_while(|_| !stop.load(Ordering::Relaxed))
                .filter_map(|r| index.enrich(cfg, r))
                .collect();
            any |= !rows.is_empty();
            let _ = tx.send(Update::Rows(rows));
        };
        let result = match agent {
            Agent::Codex => codex::list(stop, &mut send, None),
            Agent::Agy => antigravity(index, |m| partial = Some(m.to_owned()))
                .map(send)
                .map_err(|_| anyhow::anyhow!("Cannot read the conversation index")),
            Agent::Claude => claude(stop, &mut partial)
                .map(send)
                .map_err(|_| anyhow::anyhow!("Cannot read the projects directory")),
        };
        let status = match result {
            Err(e) if any => Source::Partial(format!("{e:#}")),
            Err(e) => Source::Failed(format!("{e:#}")),
            Ok(()) => partial.map_or(Source::Ready, Source::Partial),
        };
        let _ = tx.send(Update::Finished(agent, status));
    }
}

fn history_files(dir: &Path) -> std::io::Result<impl Iterator<Item = PathBuf>> {
    let reader = match fs::read_dir(dir) {
        Ok(entries) => Some(entries),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    Ok(reader.into_iter().flatten().flatten().map(|entry| entry.path()))
}

fn local_uri(uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file://")?;
    if !path.starts_with('/') || path.contains(['#', '?']) {
        return None;
    }
    let decoded = percent_encoding::percent_decode_str(path).decode_utf8().ok()?;
    Some(PathBuf::from(decoded.as_ref()))
}

// Optional evidence only. Never use history to create a row or choose a cwd.
// The local 1.6.7 input log also includes slash commands and prompt text.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InputRecord {
    conversation_id: String,
    workspace: PathBuf,
    #[serde(rename = "timestamp")]
    _timestamp: u64,
    #[serde(rename = "type")]
    kind: Option<String>,
}

fn input_history(path: &Path) -> HashMap<String, HashSet<PathBuf>> {
    let mut inputs = HashMap::new();
    let Ok(data) = read_small(path, 16 << 20) else {
        return inputs;
    };
    for line in data.split(|b| *b == b'\n') {
        let Ok(input) = serde_json::from_slice::<InputRecord>(line) else {
            continue;
        };
        if input.kind.is_some() || !valid(&input.conversation_id) || !input.workspace.is_absolute() {
            continue;
        }
        inputs.entry(input.conversation_id).or_default().insert(input.workspace);
    }
    inputs
}

// Resolve aliases only for IDs that also have a usable CLI record. A single
// conflicting workspace makes the evidence inconclusive, in either order.
fn same_workspace(paths: &HashSet<PathBuf>, cwd: &Path) -> bool {
    if paths.len() == 1 && paths.contains(cwd) {
        return true;
    }
    let Ok(real) = cwd.canonicalize() else { return false };
    !paths.is_empty()
        && paths
            .iter()
            .all(|p| p == cwd || p.canonicalize().is_ok_and(|other| other == real))
}

fn antigravity(index: &Index, mut warn: impl FnMut(&str)) -> Result<Vec<Row>> {
    let home = paths::home().join(".gemini/antigravity-cli");
    let cache = home.join("cache/conversation_metadata.json");
    let data: Value = if cache.exists() {
        serde_json::from_slice(&read_small(&cache, 32 << 20)?)?
    } else {
        serde_json::json!({"conversations":{}})
    };
    let map = data["conversations"]
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("Missing conversations"))?;
    let inputs = input_history(&home.join("history.jsonl"));
    let mut rows = vec![];
    let mut incomplete = false;
    for db in history_files(&home.join("conversations"))? {
        let Some(id) = db
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix(".db"))
            .filter(|s| valid(s))
        else {
            continue;
        };
        if !nonempty(&db) {
            continue;
        }
        let key = store::key("agy", id);
        let state = index.sessions.get(&key);
        let entry = &data["conversations"][id];
        let info = &entry["summary"];
        if entry["is_internal"] == true
            || ["Archived", "Internal", "Cloud", "Bot"]
                .iter()
                .any(|f| info[*f] == true)
        {
            continue;
        }
        if map.contains_key(id) && (info["ID"] != id || info["AppDataDir"] != "antigravity-cli") {
            incomplete = true;
            continue;
        }
        let logs = home.join("brain").join(id).join(".system_generated/logs");
        if !["transcript_full.jsonl", "transcript.jsonl"]
            .iter()
            .map(|name| logs.join(name))
            .any(|p| agy::is_transcript(&p, id) && nonempty(&p))
        {
            continue;
        }
        let dirs: Vec<_> = info["WorkspaceURIs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| local_uri(v.as_str()?))
            .collect();
        let saved = state.map(|s| paths::expand(&s.cwd)).or_else(|| {
            let d = index.notes.get(&key)?.data()?;
            Some(paths::expand(d["cwd"].as_str()?))
        });
        let Some((cwd, blocked)) = workspace(&dirs, saved, info["WorkspaceURIs"].as_array().map_or(0, Vec::len)) else {
            incomplete = true;
            continue;
        };
        let when = chrono::DateTime::parse_from_rfc3339(&text(&info["UpdatedAt"]))
            .map(|t| t.timestamp())
            .unwrap_or_else(|_| db.metadata().map(|m| mtime(&m)).unwrap_or(0));
        let (kind, evidence) = if info["Headless"] == true {
            (Kind::Batch, "Headless launch")
        } else if state.is_none()
            && !index.notes.contains_key(&key)
            && !index.parents.contains_key(&key)
            && blocked.is_none()
            && inputs.get(id).is_some_and(|paths| same_workspace(paths, &cwd))
        {
            (Kind::Personal, "CLI input history · inferred")
        } else {
            (Kind::Unknown, "No matching CLI input or launch record")
        };
        rows.push(Row {
            key,
            cwd,
            title: text(&info["Title"]),
            workspaces: dirs,
            blocked,
            kind,
            evidence: evidence.into(),
            file: Some(db),
            when,
            ..Row::default()
        });
    }
    if incomplete {
        warn("Some conversations lack valid workspace metadata")
    }
    Ok(rows)
}

fn workspace(dirs: &[PathBuf], saved: Option<PathBuf>, count: usize) -> Option<(PathBuf, Option<&'static str>)> {
    if let Some(cwd) = saved.filter(|p| p.is_absolute()) {
        let real = cwd.canonicalize().unwrap_or(cwd);
        if count == 0
            || dirs
                .iter()
                .any(|dir| real.starts_with(dir.canonicalize().as_deref().unwrap_or(dir)))
        {
            return Some((real, None));
        }
        return Some((real, Some("Workspace changed · inspect in agy")));
    }
    let first = dirs.first()?.clone();
    Some((first, (count != 1).then_some("Multiple workspaces · choose in agy")))
}

// Only selected envelope fields are deserialized. Never collect prompts, tool I/O or thinking.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Envelope {
    session_id: String,
    cwd: String,
    entrypoint: String,
    is_sidechain: bool,
    #[serde(rename = "type")]
    tag: String,
    custom_title: String,
    ai_title: String,
}
fn claude_row(p: &Path, id: &str) -> Option<Row> {
    claude_window(regular(p).ok()?, p, id, 64 * 1024)
}
fn claude_window(mut f: File, p: &Path, id: &str, window: u64) -> Option<Row> {
    let meta = f.metadata().ok()?;
    let mut buf = Vec::new();
    let mut cwd = None;
    let mut entry = None;
    let mut title = String::new();
    let mut auto = String::new();
    for start in [0, meta.len().saturating_sub(window)]
        .into_iter()
        .take(if meta.len() > window { 2 } else { 1 })
    {
        buf.clear();
        // Include the preceding byte so a complete record starting exactly
        // at the tail boundary survives the partial-line skip.
        let prefix = u64::from(start != 0);
        f.seek(SeekFrom::Start(start - prefix)).ok()?;
        (&mut f).take(window + prefix).read_to_end(&mut buf).ok()?;
        for line in buf.split(|b| *b == b'\n').skip(usize::from(start != 0)) {
            let Ok(v) = serde_json::from_slice::<Envelope>(line) else {
                continue;
            };
            if v.session_id != id {
                continue;
            }
            if v.is_sidechain {
                return None;
            }
            if !v.cwd.is_empty() {
                cwd.get_or_insert_with(|| PathBuf::from(v.cwd));
            }
            if !v.entrypoint.is_empty() {
                entry.get_or_insert(v.entrypoint);
            }
            if v.tag == "custom-title" {
                title = v.custom_title.trim().to_owned()
            }
            if v.tag == "ai-title" {
                auto = v.ai_title.trim().to_owned()
            }
        }
    }
    if (cwd.is_none() || entry.is_none()) && window < 512 * 1024 && meta.len() > window {
        return claude_window(f, p, id, 512 * 1024);
    }
    let (kind, reason) = match entry.as_deref() {
        Some("cli") => (Kind::Personal, "Interactive CLI · inferred"),
        Some("sdk-cli" | "sdk-ts" | "sdk-py") => (Kind::Batch, "Print or SDK"),
        _ => (Kind::Unknown, "Unknown Claude entrypoint"),
    };
    Some(Row {
        key: store::key("claude", id),
        title: if title.is_empty() { auto } else { title },
        cwd: cwd?,
        when: mtime(&meta),
        kind,
        evidence: reason.into(),
        file: Some(p.to_owned()),
        ..Row::default()
    })
}
fn claude(stop: &AtomicBool, partial: &mut Option<String>) -> Result<Vec<Row>> {
    let base = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| paths::home().join(".claude"));
    let mut rows = Vec::<Row>::new();
    let mut seen = HashMap::new();
    for dir in history_files(&base.join("projects"))?.filter(|d| d.symlink_metadata().is_ok_and(|m| m.is_dir())) {
        let Ok(paths) = history_files(&dir) else {
            *partial = Some("Some project directories are unreadable".into());
            continue;
        };
        for p in paths {
            if stop.load(Ordering::Relaxed) {
                return Ok(rows);
            }
            let Some(id) = p
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_suffix(".jsonl"))
                .filter(|s| valid(s))
            else {
                continue;
            };
            let Ok(file) = regular(&p) else {
                if nonempty(&p) {
                    *partial = Some("Some session files are unreadable".into());
                }
                continue;
            };
            if let Some(r) = claude_window(file, &p, id, 64 * 1024) {
                if let Some(&i) = seen.get(&r.key) {
                    let prior: &mut Row = &mut rows[i];
                    prior.blocked = Some("Duplicate Claude session ID");
                } else {
                    seen.insert(r.key.clone(), rows.len());
                    rows.push(r);
                }
            }
        }
    }
    Ok(rows)
}

/// Re-resolve an explicit ID against the same account and root rules as the list.
pub(super) fn lookup(cfg: &Config, agent: Agent, id: &str, stop: &AtomicBool) -> Result<Row> {
    ensure!(valid(id), "Invalid session ID");
    let index = Index::load(cfg, stop);
    let rows = match agent {
        Agent::Codex => {
            let mut found = vec![];
            codex::list(stop, |rows| found.extend(rows), Some(id))?;
            found
        }
        Agent::Agy => antigravity(&index, |_| {})?,
        Agent::Claude => claude(stop, &mut None)?,
    };
    let mut matches = rows.into_iter().filter(|r| r.id() == id);
    let row = matches
        .next()
        .and_then(|r| index.enrich(cfg, r))
        .ok_or_else(|| anyhow::anyhow!("Session unavailable"))?;
    ensure!(
        matches.next().is_none() && row.blocked.is_none(),
        "Unavailable or nested session"
    );
    validate(&row, stop, true)?;
    Ok(row)
}

pub fn check(r: &Row, stop: &AtomicBool) -> Result<()> {
    validate(r, stop, false)
}

fn validate(r: &Row, stop: &AtomicBool, fresh: bool) -> Result<()> {
    ensure!(
        r.blocked.is_none() && valid_key(&r.key),
        "This session cannot be resumed"
    );
    ensure!(
        r.cwd.is_dir() && r.cwd.canonicalize()? == r.cwd,
        "Working directory changed"
    );
    if let Some(file) = &r.file {
        ensure!(nonempty(file), "Session no longer available")
    }
    let id = r.id();
    match r.agent() {
        "agy" => {
            if !fresh {
                let cfg = Config::load()?;
                let index = Index::load(&cfg, stop);
                let valid = antigravity(&index, |_| {})?
                    .into_iter()
                    .find(|v| v.key == r.key)
                    .and_then(|v| index.enrich(&cfg, v))
                    .is_some_and(|v| v.cwd == r.cwd && v.blocked.is_none());
                ensure!(valid, "Antigravity session changed");
            }
            let list = process::output("agy", &["conversations", "list", "--limit", "0"], stop)?;
            let mut entries = list.lines().filter_map(|l| {
                let mut words = l.split_whitespace();
                if words.next()? != id {
                    return None;
                }
                words.nth(4)
            });
            ensure!(
                entries.next() == Some("idle") && entries.next().is_none(),
                "Conversation missing or active in agy"
            );
        }
        "claude" => {
            ensure!(
                r.file
                    .as_ref()
                    .and_then(|p| claude_row(p, id))
                    .is_some_and(|v| v.cwd.canonicalize().ok().as_ref() == Some(&r.cwd)),
                "Claude session changed"
            );
            let s = process::output("claude", &["agents", "--json"], stop)?;
            let active = serde_json::from_str::<Vec<Value>>(&s)?;
            ensure!(
                !active.iter().any(|v| v["sessionId"] == id),
                "Claude is already running this session"
            );
        }
        "codex" => {
            if fresh {
                return Ok(());
            }
            let mut found = false;
            codex::list(
                stop,
                |rows| {
                    found |= rows.iter().any(|v| {
                        v.key == r.key
                            && v.blocked.is_none()
                            && v.parent.is_none()
                            && v.cwd.canonicalize().ok().as_ref() == Some(&r.cwd)
                    });
                },
                Some(id),
            )?;
            ensure!(found, "Codex session changed or unavailable");
        }
        _ => anyhow::bail!("Unknown agent"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const ID: &str = "11111111-2222-4333-8444-555555555555";

    #[test]
    fn an_external_reference_does_not_steal_a_personal_root() {
        let cfg = Config::default();
        let mut index = Index::default();
        let key = store::key("claude", ID);
        index.link("codex-parent", &json!({"ref":key,"kind":"session"}));
        let row = Row {
            key: key.clone(),
            kind: Kind::Personal,
            cwd: "/".into(),
            ..Row::default()
        };
        let shared = index.enrich(&cfg, row.clone()).unwrap();
        assert_eq!(shared.origin(), Kind::Personal);
        assert!(shared.blocked.is_none());
        index.sessions.insert(
            key.clone(),
            serde_json::from_value(json!({
                "key":key,"role":"thread","agent":"claude","id":ID,"started_at":"","cwd":"/","root":"codex-parent"
            }))
            .unwrap(),
        );
        let child = index.enrich(&cfg, row).unwrap();
        assert_eq!(child.origin(), Kind::Agent);
        assert!(child.blocked.is_some());
    }

    #[test]
    fn multi_workspace_requires_an_unambiguous_saved_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let repo = base.join("a b");
        fs::create_dir(&repo).unwrap();
        std::os::unix::fs::symlink(&repo, base.join("alias")).unwrap();
        let dirs = [base.join("other"), repo.clone()];
        assert_eq!(workspace(&dirs, Some(base.join("alias")), 2), Some((repo, None)));
        assert!(workspace(&dirs, None, 2).unwrap().1.is_some());
        assert!(workspace(&dirs, Some(base), 2).unwrap().1.is_some());
        assert_eq!(local_uri("file:///p%20q").unwrap(), Path::new("/p q"));
        assert!(local_uri("file://remote/secret").is_none());
    }

    #[test]
    fn input_history_ignores_commands_bad_rows_and_conflicting_workspaces() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("history.jsonl");
        assert!(input_history(&path).is_empty());
        let mut input = json!({"conversationId":ID,"workspace":"/repo","timestamp":1,"display":"private"});
        let line = input.to_string();
        input["type"] = json!("slash_command");
        fs::write(&path, format!("{input}\n{{\n")).unwrap();
        assert!(input_history(&path).is_empty());
        fs::write(&path, format!("{line}\n{line}\n{{")).unwrap();
        assert!(same_workspace(&input_history(&path)[ID], Path::new("/repo")));
        let other = line.replace("/repo", "/other");
        fs::write(&path, format!("{line}\n{other}\n{line}")).unwrap();
        assert!(!same_workspace(&input_history(&path)[ID], Path::new("/repo")));
        let alias = tmp.path().join("dir");
        let real = tmp.path().canonicalize().unwrap();
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let paths = HashSet::from([alias.clone(), real.clone()]);
        assert!(same_workspace(&paths, &real));
        assert!(same_workspace(&paths, &alias));
        let link = tmp.path().join("alias");
        std::os::unix::fs::symlink(path, &link).unwrap();
        assert!(input_history(&link).is_empty());
    }

    #[test]
    fn claude_reads_a_full_record_at_the_tail_boundary_and_recovers_a_buried_entrypoint() {
        let f = tempfile::NamedTempFile::new().unwrap();
        let cwd = json!({"sessionId":ID,"cwd":"/repo"});
        let cli = json!({"sessionId":ID,"entrypoint":"cli"});
        let title = json!({"sessionId":ID,"type":"custom-title","customTitle":"Changed"}).to_string();
        let pad = "x".repeat(2048);
        fs::write(f.path(), format!("{cwd}\n{pad}\n{cli}\n{pad}\n{title}")).unwrap();
        let r = claude_window(f.reopen().unwrap(), f.path(), ID, title.len() as u64).unwrap();
        assert_eq!(r.kind, Kind::Personal);
        assert_eq!(r.title, "Changed");
        let tail = format!("{title}\n{}", "x".repeat(256 - title.len() - 1));
        fs::write(f.path(), format!("{cwd}\n{cli}\n{pad}\n{tail}")).unwrap();
        let r = claude_window(f.reopen().unwrap(), f.path(), ID, 256).unwrap();
        assert_eq!(r.title, "Changed");
        fs::write(f.path(), cwd.to_string()).unwrap();
        let r = claude_row(f.path(), ID).unwrap();
        assert_eq!(r.kind, Kind::Unknown);
    }

    #[test]
    fn claude_uses_bound_metadata_and_never_uses_a_prompt_as_title() {
        let f = tempfile::NamedTempFile::new().unwrap();
        let entry = json!({"sessionId":ID,"cwd":"/","entrypoint":"sdk-cli","message":"private"});
        let auto = json!({"sessionId":ID,"type":"ai-title","aiTitle":"Auto"});
        let title = json!({"sessionId":ID,"type":"custom-title","customTitle":"Manual"});
        let unrelated = json!({"sessionId":"elsewhere","type":"custom-title","customTitle":"Unrelated"});
        fs::write(f.path(), format!("{entry}\n{auto}\n{title}\n{unrelated}\n")).unwrap();
        let r = claude_row(f.path(), ID).unwrap();
        assert_eq!(r.title, "Manual");
        assert_eq!(r.kind, Kind::Batch);
        let blank = json!({"sessionId":ID,"type":"custom-title","customTitle":"   "});
        fs::write(f.path(), format!("{entry}\n{auto}\n{blank}\n")).unwrap();
        assert_eq!(claude_row(f.path(), ID).unwrap().title, "Auto");
        fs::write(
            f.path(),
            format!("{entry}\n{}\n", json!({"sessionId":ID,"isSidechain":true})),
        )
        .unwrap();
        assert!(claude_row(f.path(), ID).is_none());
        assert!(claude_row(f.path(), "wrong").is_none());
    }
}
