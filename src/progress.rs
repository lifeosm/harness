//! The phases of a summary job, as the worker really observes them, in a
//! state file the launcher watches: `summaries/<key>.json` in the state
//! directory. Only the worker writes it; anyone may read it.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::paths;
use crate::state;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Reading the transcript.
    Reading,
    /// The dialogue is taken and cut to the limit.
    Extracted,
    /// The request is sent; waiting for the model.
    Waiting,
    /// Writing the note.
    Writing,
    Done,
    Failed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Progress {
    pub key: String,
    pub pid: u32,
    pub phase: Option<Phase>,
    /// Unix milliseconds.
    pub started_ms: u64,
    pub updated_ms: u64,
    #[serde(default)]
    pub transcript_bytes: Option<u64>,
    #[serde(default)]
    pub turns: Option<usize>,
    #[serde(default)]
    pub sent_bytes: Option<usize>,
    #[serde(default)]
    pub cut: Option<bool>,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub attempt: u32,
    /// Why the last attempt is being retried.
    #[serde(default)]
    pub retry: Option<String>,
    /// The outcome: `done`, `up to date`, the error of a failure.
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub input_tokens: Option<u64>,
    #[serde(default)]
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn path(key: &str) -> PathBuf {
    paths::state_dir().join("summaries").join(format!("{key}.json"))
}

pub fn load(key: &str) -> Option<Progress> {
    state::load(&path(key))
}

impl Progress {
    pub fn start(key: &str) -> Progress {
        let now = now_ms();
        let p = Progress {
            key: key.to_string(),
            pid: std::process::id(),
            started_ms: now,
            ..Progress::default()
        };
        p.with(Phase::Reading)
    }

    /// Moves to a phase and writes the file; a failure to write is ignored,
    /// the note stays the source of truth.
    pub fn with(mut self, phase: Phase) -> Progress {
        self.phase = Some(phase);
        self.save();
        self
    }

    pub fn save(&mut self) {
        self.updated_ms = now_ms();
        let _ = state::save(&path(&self.key), self);
    }

    pub fn finished(&self) -> bool {
        matches!(self.phase, Some(Phase::Done | Phase::Failed))
    }
}
