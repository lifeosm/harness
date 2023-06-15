//! What a step of `harness init` and `harness hooks` did, as its code saw it.

use std::path::PathBuf;

/// The outcome of one step, from a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Created,
    Changed,
    Updated,
    Removed,
    Unchanged,
    Skipped,
}

/// What a write of a file did: whether it was made or changed, and where
/// the copy of its old content went.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub state: State,
    pub backup: Option<PathBuf>,
}
