//! Pure selection and navigation. The driver performs writes and launches.
use super::{
    catalog::{Kind, Preferences, Row, Source, Update},
    cli::Agent,
};
use crate::card::LineEdit;
use crossterm::event::{KeyCode as Key, KeyEvent, KeyModifiers as Mods};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Browse,
    Search,
    Filters(usize),
    Help,
    Details,
    Actions(usize),
    Confirm,
    Preview,
    Rename,
    Verdict(usize),
    Reason,
}

pub enum Effect {
    None,
    Quit,
    Launch,
    Save(Preferences),
    Inspect,
    Commit,
}

pub const FILTERS: [(&str, &[&str]); 6] = [
    ("Project", &["Here", "Anywhere"]),
    (
        "Agent",
        &[
            "All agents",
            Agent::Agy.name(),
            Agent::Codex.name(),
            Agent::Claude.name(),
        ],
    ),
    ("Origin", &["Personal", "All origins", "Agent work", "Batch", "Unknown"]),
    (
        "Verdict",
        &["Any verdict", "wip", "success", "failure", "No note", "Unreadable"],
    ),
    ("Updated", &["Any time", "24 hours", "7 days", "30 days"]),
    ("Archive", &["Active", "Archived", "Both"]),
];

pub struct Picker {
    pub here: PathBuf,
    pub now: i64,
    pub yolo: bool,
    pub rows: Vec<Row>,
    pub visible: Vec<usize>,
    // Extra matches when cycling Personal → All origins.
    pub hidden: [usize; 3],
    pub pos: usize,
    pub scroll: u16,
    pub filters: [usize; 6],
    pub query: LineEdit,
    pub edit: LineEdit,
    pub preview: super::review::Preview,
    pub mode: Mode,
    pub notice: String,
    pub warnings: Vec<String>,
    pub sources: [Source; 3],
    preset: Option<Agent>,
    pending_parent: Option<Agent>,
}

impl Picker {
    pub fn new(here: PathBuf, now: i64, yolo: bool, preset: Option<Agent>) -> Self {
        Self {
            here,
            now,
            yolo,
            rows: vec![],
            visible: vec![],
            hidden: [0; 3],
            pos: 0,
            scroll: 0,
            filters: [0, preset.map_or(0, Agent::filter), 0, 0, 0, 0],
            query: LineEdit::default(),
            edit: LineEdit::default(),
            preview: Default::default(),
            mode: Mode::Browse,
            notice: String::new(),
            warnings: vec![],
            sources: Default::default(),
            preset,
            pending_parent: None,
        }
    }
    fn reset(&mut self) {
        self.filters = [0, self.preset.map_or(0, Agent::filter), 0, 0, 0, 0];
        self.query.clear();
        self.apply();
    }
    pub fn filter(&self) -> Option<Agent> {
        Agent::named(self.option(1))
    }
    fn requested(&self, a: Agent) -> bool {
        self.filter().is_none_or(|f| f == a) || self.pending_parent == Some(a)
    }
    pub fn needed(&mut self) -> Vec<Agent> {
        let mut needs = vec![];
        for a in Agent::ALL {
            if self.requested(a) && matches!(self.sources[a as usize], Source::Idle) {
                self.sources[a as usize] = Source::Reading;
                needs.push(a)
            }
        }
        needs
    }
    pub fn reading(&self) -> bool {
        Agent::ALL
            .into_iter()
            .any(|a| self.requested(a) && matches!(self.sources[a as usize], Source::Reading))
    }
    pub fn problem(&self) -> Option<String> {
        Agent::ALL
            .into_iter()
            .filter(|a| self.filter().is_none_or(|f| f == *a))
            .find_map(|a| {
                self.sources[a as usize]
                    .problem()
                    .map(|msg| format!("{} · {}", a.name(), msg))
            })
    }
    pub fn receive(&mut self, update: Update) {
        match update {
            Update::Rows(rows) => self.extend(rows),
            Update::Warning(msg) => self.warnings.push(msg),
            Update::Finished(a, status) => {
                self.sources[a as usize] = status;
                if self.pending_parent == Some(a) {
                    self.pending_parent = None;
                    self.parent()
                }
            }
        }
    }
    pub fn current(&self) -> Option<&Row> {
        self.visible.get(self.pos).map(|&i| &self.rows[i])
    }
    pub fn option(&self, i: usize) -> &'static str {
        FILTERS[i].1[self.filters[i]]
    }
    pub fn extend(&mut self, mut rows: Vec<Row>) {
        let key = self.current().map(|r| r.key.clone());
        // An active session can move between cursor pages. Keep local changes
        // and the identity of an open confirmation while merging fresher rows.
        let prior: std::collections::HashMap<_, _> = self.rows.iter().map(|r| (&r.key, r)).collect();
        for r in &mut rows {
            if let Some(old) = prior.get(&r.key) {
                r.prefs = old.prefs.clone();
                if old.revision != r.revision {
                    r.revision = old.revision;
                    r.title.clone_from(&old.title);
                    r.result.clone_from(&old.result);
                    r.reindex();
                }
            }
        }
        if !matches!(self.mode, Mode::Browse | Mode::Search | Mode::Filters(_)) {
            rows.retain(|r| Some(&r.key) != key.as_ref());
        }
        self.rows.append(&mut rows);
        self.rows
            .sort_unstable_by(|a, b| b.when.cmp(&a.when).then_with(|| a.key.cmp(&b.key)));
        let mut seen = std::collections::HashSet::new();
        self.rows.retain(|r| seen.insert(r.key.clone()));
        self.apply();
        if let Some(key) = key
            && let Some(pos) = self.visible.iter().position(|&i| self.rows[i].key == key)
        {
            self.pos = pos;
        }
    }
    fn matches_except_origin(&self, r: &Row, words: &str) -> bool {
        let [project, agent, _, result, age, archive] = self.filters;
        (project != 0 || r.root == self.here)
            && (agent == 0 || r.agent() == self.option(1))
            && (result == 0 || r.result == ["", "wip", "success", "failure", "—", "?"][result])
            && (age == 0 || r.when >= self.now - 86400 * [0, 1, 7, 30][age])
            && (archive == 2 || r.prefs.archived == (archive == 1))
            && words.split_whitespace().all(|w| r.search.contains(w))
    }
    pub fn hidden_count(&self) -> usize {
        self.hidden.iter().sum()
    }
    fn apply(&mut self) {
        let words = self.query.text.to_lowercase();
        self.hidden = [0; 3];
        self.visible.clear();
        for (i, row) in self.rows.iter().enumerate() {
            if !self.matches_except_origin(row, &words) {
                continue;
            }
            let origin = row.origin();
            if self.filters[2] == 1 || origin.label() == self.option(2) {
                self.visible.push(i);
            } else if self.filters[2] == 0 {
                match origin {
                    Kind::Agent => self.hidden[0] += 1,
                    Kind::Batch => self.hidden[1] += 1,
                    Kind::Unknown => self.hidden[2] += 1,
                    Kind::Personal => unreachable!(),
                }
            }
        }
        self.pos = 0;
    }
    pub fn saved(&mut self, notice: &str) {
        let pos = self.pos;
        self.apply();
        self.pos = pos.min(self.visible.len().saturating_sub(1));
        self.notice = notice.to_owned();
    }
    fn cycle(&mut self, i: usize, step: isize) {
        self.filters[i] = rotate(self.filters[i], step, FILTERS[i].1.len());
        self.apply();
    }
    pub fn actions(&self) -> Vec<&'static str> {
        let Some(r) = self.current() else { return vec![] };
        let mut actions = vec![
            "Resume",
            if r.prefs.archived {
                "Restore here"
            } else {
                "Archive here"
            },
        ];
        if r.blocked.is_none() {
            actions.extend(["Mark as personal", "Mark as agent work", "Use detected origin"])
        }
        actions.push("Preview               o");
        if super::review::eligible(r) {
            actions.extend(["Rename                n", "Set verdict           m"]);
        }
        actions
    }
    fn review(&mut self, action: char) -> Effect {
        let Some(r) = self.current() else { return Effect::None };
        if action != 'o' && !super::review::eligible(r) {
            self.mode = Mode::Browse;
            self.notice = "Cannot edit a blocked, nested or unreadable session".into();
            return Effect::None;
        }
        let mode = match action {
            'n' => Mode::Rename,
            'm' => Mode::Verdict(crate::store::RESULTS.iter().position(|s| *s == r.result).unwrap_or(2)),
            _ => Mode::Preview,
        };
        self.edit = LineEdit::new(if action == 'n' { &r.title } else { "" });
        self.mode = mode;
        self.scroll = 0;
        if action == 'n' { Effect::None } else { Effect::Inspect }
    }
    fn parent(&mut self) {
        let Some(key) = self.current().and_then(|r| r.parent.clone()) else {
            self.notice = "No known parent".into();
            return;
        };
        let Some(parent) = self.rows.iter().find(|r| r.key == key) else {
            if let Some(agent) = Agent::named(crate::store::split_key(&key).0)
                && matches!(self.sources[agent as usize], Source::Idle | Source::Reading)
            {
                self.notice = format!("Loading {} to find the parent...", agent.name());
                self.pending_parent = Some(agent);
                return;
            }
            self.notice = "Parent unavailable · ? for sources".into();
            return;
        };
        self.filters = [
            usize::from(parent.root != self.here),
            Agent::named(parent.agent()).map_or(0, Agent::filter),
            1,
            0,
            0,
            usize::from(parent.prefs.archived),
        ];
        self.query.clear();
        self.apply();
        self.pos = self.visible.iter().position(|&i| self.rows[i].key == key).unwrap_or(0);
        self.notice = "Parent selected · r resets filters".into();
    }
    fn launch(&mut self) -> Effect {
        if let Some(r) = self.current() {
            if let Some(msg) = r.blocked {
                self.notice = msg.into();
            } else if self.mode != Mode::Confirm && (r.root != self.here || self.yolo) {
                self.mode = Mode::Confirm;
            } else {
                return Effect::Launch;
            }
        }
        Effect::None
    }
    fn action(&mut self, i: usize) -> Effect {
        self.mode = Mode::Browse;
        let Some(r) = self.current() else { return Effect::None };
        let preview = if r.blocked.is_some() { 2 } else { 5 };
        if i >= preview {
            return match i - preview {
                0 => self.review('o'),
                1 => self.review('n'),
                2 => self.review('m'),
                _ => Effect::None,
            };
        }
        let mut p = r.prefs.clone();
        match i {
            0 => return self.launch(),
            1 => p.archived = !p.archived,
            2 => p.kind = Some(Kind::Personal),
            3 => p.kind = Some(Kind::Agent),
            _ => p.kind = None,
        }
        Effect::Save(p)
    }
    pub fn paste(&mut self, text: &str) {
        if matches!(self.mode, Mode::Rename | Mode::Reason) && self.edit.text.len() < 2048 {
            self.edit.insert(
                &text
                    .chars()
                    .take(512)
                    .collect::<String>()
                    .lines()
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
        if self.mode == Mode::Search && self.query.text.len() < 2048 {
            self.query.insert(&text.chars().take(512).collect::<String>());
            self.apply();
        }
    }
    pub fn update(&mut self, event: KeyEvent, page: usize) -> Effect {
        self.pending_parent = None;
        self.notice.clear();
        if !matches!(self.mode, Mode::Preview | Mode::Details | Mode::Help | Mode::Confirm) {
            self.scroll = 0;
        }
        let key = event.code;
        if event.modifiers.contains(Mods::CONTROL) {
            match key {
                Key::Char('c') => return Effect::Quit,
                Key::Char('u') if matches!(self.mode, Mode::Rename | Mode::Reason) => self.edit.clear(),
                Key::Char('u') if self.mode == Mode::Search => {
                    self.query.clear();
                    self.apply();
                }
                _ => (),
            }
            return Effect::None;
        }
        if key == Key::Esc {
            if self.mode == Mode::Browse {
                return Effect::Quit;
            }
            self.mode = if self.mode == Mode::Reason {
                Mode::Verdict(1)
            } else {
                Mode::Browse
            };
            return Effect::None;
        }
        match self.mode {
            Mode::Preview => match key {
                Key::Down | Key::Char('j') => self.scroll = self.scroll.saturating_add(1),
                Key::Up | Key::Char('k') => self.scroll = self.scroll.saturating_sub(1),
                Key::PageDown => self.scroll = self.scroll.saturating_add(page as u16),
                Key::PageUp => self.scroll = self.scroll.saturating_sub(page as u16),
                Key::Char(c @ ('n' | 'm')) => return self.review(c),
                Key::Char('q' | 'o') => self.mode = Mode::Browse,
                _ => (),
            },
            Mode::Rename | Mode::Reason => match key {
                Key::Enter if self.mode == Mode::Rename && self.edit.text.trim().is_empty() => {
                    self.notice = "Title required".into()
                }
                Key::Enter => return Effect::Commit,
                Key::Left => self.edit.left(),
                Key::Right => self.edit.right(),
                Key::Home => self.edit.home(),
                Key::End => self.edit.end(),
                Key::Backspace => self.edit.backspace(),
                Key::Delete => self.edit.delete(),
                Key::Char(c) if self.edit.text.len() < 2048 => self.edit.insert(&c.to_string()),
                _ => (),
            },
            Mode::Verdict(i) => match key {
                Key::Down | Key::Right | Key::Tab | Key::Char('j') => self.mode = Mode::Verdict(rotate(i, 1, 3)),
                Key::Up | Key::Left | Key::BackTab | Key::Char('k') => self.mode = Mode::Verdict(rotate(i, -1, 3)),
                Key::Char('s' | 'ы') => self.mode = Mode::Verdict(0),
                Key::Char('f' | 'а') => self.mode = Mode::Verdict(1),
                Key::Char('w' | 'ц') => self.mode = Mode::Verdict(2),
                Key::Enter if i == 1 => {
                    self.edit = LineEdit::new(&self.preview.why);
                    self.mode = Mode::Reason;
                }
                Key::Enter => return Effect::Commit,
                _ => (),
            },
            Mode::Search => {
                match key {
                    Key::Tab => {
                        self.mode = Mode::Browse;
                        self.cycle(2, 1);
                        return Effect::None;
                    }
                    Key::Enter | Key::Down => {
                        self.mode = Mode::Browse;
                        return Effect::None;
                    }
                    Key::Left => self.query.left(),
                    Key::Right => self.query.right(),
                    Key::Home => self.query.home(),
                    Key::End => self.query.end(),
                    Key::Backspace => self.query.backspace(),
                    Key::Delete => self.query.delete(),
                    Key::Char(c) if self.query.text.len() < 2048 => self.query.insert(&c.to_string()),
                    _ => return Effect::None,
                }
                self.apply();
            }
            Mode::Filters(i) => match key {
                Key::Down | Key::Char('j') | Key::Tab => self.mode = Mode::Filters(rotate(i, 1, FILTERS.len())),
                Key::Up | Key::Char('k') | Key::BackTab => self.mode = Mode::Filters(rotate(i, -1, FILTERS.len())),
                Key::Right | Key::Char('l' | ' ') => self.cycle(i, 1),
                Key::Left | Key::Char('h') => self.cycle(i, -1),
                Key::Enter | Key::Char('f' | 'q') => self.mode = Mode::Browse,
                Key::Char('r') => self.reset(),
                _ => (),
            },
            Mode::Actions(i) => match key {
                Key::Down | Key::Char('j') | Key::Tab => self.mode = Mode::Actions(rotate(i, 1, self.actions().len())),
                Key::Up | Key::Char('k') | Key::BackTab => {
                    self.mode = Mode::Actions(rotate(i, -1, self.actions().len()))
                }
                Key::Enter => return self.action(i),
                Key::Char('q' | ' ') => self.mode = Mode::Browse,
                _ => (),
            },
            Mode::Help | Mode::Details | Mode::Confirm => match key {
                Key::Char('y') if self.mode == Mode::Confirm => return self.launch(),
                Key::Down | Key::Char('j') => self.scroll = self.scroll.saturating_add(1).min(128),
                Key::Up | Key::Char('k') => self.scroll = self.scroll.saturating_sub(1),
                _ => self.mode = Mode::Browse,
            },
            Mode::Browse => {
                let end = self.visible.len().saturating_sub(1);
                match key {
                    Key::Char('q') => return Effect::Quit,
                    Key::Down | Key::Char('j') => self.pos = (self.pos + 1).min(end),
                    Key::Up | Key::Char('k') => self.pos = self.pos.saturating_sub(1),
                    Key::PageUp => self.pos = self.pos.saturating_sub(page),
                    Key::PageDown => self.pos = (self.pos + page).min(end),
                    Key::Home | Key::Char('g') => self.pos = 0,
                    Key::End | Key::Char('G') => self.pos = end,
                    Key::Char('/') => self.mode = Mode::Search,
                    Key::Char('f') => self.mode = Mode::Filters(0),
                    Key::Char('p') => self.cycle(0, 1),
                    Key::Char('v') => self.cycle(5, 1),
                    Key::Char('r') => self.reset(),
                    Key::Char('?') => self.mode = Mode::Help,
                    Key::Tab => self.cycle(2, 1),
                    Key::BackTab => self.cycle(2, -1),
                    Key::Char('b') => self.parent(),
                    Key::Char(c @ 'm'..='o') => return self.review(c),
                    Key::Char('i') if self.current().is_some() => self.mode = Mode::Details,
                    Key::Char(' ') if self.current().is_some() => self.mode = Mode::Actions(0),
                    Key::Char('a') if self.current().is_some() => return self.action(1),
                    Key::Enter => return self.launch(),
                    _ => (),
                }
            }
        }
        Effect::None
    }
}

fn rotate(i: usize, step: isize, len: usize) -> usize {
    (i as isize + step).rem_euclid(len as isize) as usize
}
