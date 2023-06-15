//! What a step of `harness init` and `harness hooks` did, as its code saw
//! it, and how it is shown: an ask block, a result block and a next block.

use std::path::PathBuf;

use crate::ui::{self, Mode};

/// The outcome of one step, from a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Created,
    Changed,
    Updated,
    Removed,
    Unchanged,
    Skipped,
    Failed,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Created => "created",
            State::Changed => "changed",
            State::Updated => "updated",
            State::Removed => "removed",
            State::Unchanged => "unchanged",
            State::Skipped => "skipped",
            State::Failed => "failed",
        }
    }

    /// Whether the step changed something on disk.
    pub fn done(self) -> bool {
        matches!(self, State::Created | State::Changed | State::Updated | State::Removed)
    }
}

/// What a write of a file did: whether it was made or changed, and where
/// the copy of its old content went.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub state: State,
    pub backup: Option<PathBuf>,
}

/// A line under a row: a label and its text, such as the backup a step made.
#[derive(Debug, Clone, PartialEq)]
pub struct Sub {
    pub label: &'static str,
    pub text: String,
    /// Shown at normal weight: an error, a problem to act on.
    pub loud: bool,
}

/// One step as the result block shows it: `mark  noun  state  detail`.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub noun: &'static str,
    pub state: State,
    pub detail: String,
    pub subs: Vec<Sub>,
}

impl Row {
    pub fn new(noun: &'static str, state: State, detail: impl Into<String>) -> Row {
        Row {
            noun,
            state,
            detail: detail.into(),
            subs: vec![],
        }
    }

    pub fn sub(mut self, label: &'static str, text: impl Into<String>) -> Row {
        self.subs.push(Sub {
            label,
            text: text.into(),
            loud: false,
        });
        self
    }

    pub fn loud(mut self, label: &'static str, text: impl Into<String>) -> Row {
        self.subs.push(Sub {
            label,
            text: text.into(),
            loud: true,
        });
        self
    }
}

/// A step left to the human: a command and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub command: String,
    pub why: String,
}

/// The first line of a command's output: `◢ harness init`.
pub fn header(m: Mode, command: &str) -> String {
    format!("{} harness {command}", m.pick("◢", "*"))
}

/// The ask block without its question: a badge with what is asked about,
/// then its items on a bar.
pub fn ask(m: Mode, title: &str, items: &[String]) -> Vec<String> {
    let mut out = vec![format!("  {} {title}", ui::badge_in(m, "ASK", ui::VIOLET))];
    let bar = m.pick("┃", "|");
    out.extend(items.iter().map(|i| format!("  {bar} {i}")));
    out
}

/// The last line of the ask block, the question, waiting for the answer.
pub fn question(m: Mode, q: &str, default: bool) -> String {
    let choice = if default { "[Y/n]" } else { "[y/N]" };
    format!("  {} {q} {choice} ", m.pick("┗", "\\"))
}

/// The result block. Only a row that changed something gets the mark and
/// normal weight; the rest are dim, a failure is marked as one.
pub fn rows(m: Mode, rows: &[Row]) -> Vec<String> {
    let mut out = Vec::new();
    for r in rows {
        let mark = match r.state {
            State::Failed => m.pick("✘", "x"),
            s if s.done() => m.pick("✔", "+"),
            _ => " ",
        };
        let text = format!("{:<8} {:<10} {}", r.noun, r.state.word(), r.detail);
        let text = text.trim_end();
        if r.state.done() || r.state == State::Failed {
            out.push(format!("  {mark} {text}"));
        } else {
            out.push(format!("  {mark} {}", ui::dim_in(m, text)));
        }
        for s in &r.subs {
            // Under the state column: four cells of mark, nine of noun.
            let text = format!("{:<10} {}", s.label, s.text);
            let text = if s.loud { text } else { ui::dim_in(m, &text) };
            out.push(format!("{:13}{text}", ""));
        }
    }
    out
}

/// The next block: the commands left to run, aligned, each with why.
pub fn next(m: Mode, steps: &[Step]) -> Vec<String> {
    let width = steps.iter().map(|s| s.command.chars().count()).max().unwrap_or(0);
    steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let lead = if i == 0 {
                ui::badge_in(m, "NEXT", ui::MAGENTA)
            } else {
                " ".repeat(6)
            };
            let pad = " ".repeat(width - s.command.chars().count());
            format!("  {lead} {}{pad}   {}", s.command, ui::dim_in(m, &s.why))
        })
        .collect()
}
