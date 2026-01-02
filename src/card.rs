//! The card that asks for the verdict after the agent exits: inline under
//! the agent's output, on stderr, never in the alternate screen.
//!
//! `Card::update` and `Card::view` are pure, so the card is tested without
//! a terminal; `ask` runs them against the real one, and any error before
//! the verdict is chosen sends the launcher back to the line prompt.

use std::io::Write;
use std::time::Duration;

use anyhow::{Result, bail};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::{cursor, execute, terminal};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::{Frame, Terminal, TerminalOptions, Viewport};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::store::RESULTS;
use crate::ui::{self, Accent, Tier};

/// Rows of the card, the reason included.
pub const HEIGHT: u16 = 13;
/// The narrowest terminal the card is drawn in.
pub const MIN_WIDTH: u16 = 40;
const MAX_WIDTH: u16 = 72;

/// What the card shows of a session.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub title: String,
    pub agent: String,
    pub short_id: String,
    pub project: String,
    /// How long the agent ran in this launch.
    pub ran: Option<Duration>,
    /// The verdict the note has now; `wip` when none.
    pub current: String,
    /// The reason the note has now.
    pub why: Option<String>,
    /// A tag of Claude Code that the user set, not harness: the card
    /// offers to replace it with the verdict.
    pub users_tag: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Save {
        result: String,
        why: Option<String>,
        /// The verdict replaces the user's tag.
        replace_tag: bool,
    },
    /// Esc at the result: this note stays as it is.
    Skip,
    /// Ctrl-C: this note and the ones after it stay as they are.
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    Choose,
    Why,
}

#[derive(Debug, Clone)]
pub struct Card {
    pub facts: Facts,
    pub focus: usize,
    pub stage: Stage,
    pub why: LineEdit,
    /// `t` turned on: the verdict replaces the user's tag.
    pub replace_tag: bool,
    pub outcome: Option<Outcome>,
}

pub enum Msg {
    Key(KeyEvent),
    Paste(String),
}

impl Card {
    pub fn new(facts: Facts) -> Card {
        let focus = RESULTS.iter().position(|r| *r == facts.current).unwrap_or(2);
        let why = LineEdit::new(facts.why.as_deref().unwrap_or(""));
        Card {
            facts,
            focus,
            stage: Stage::Choose,
            why,
            replace_tag: false,
            outcome: None,
        }
    }

    pub fn update(&mut self, msg: Msg) {
        let key = match msg {
            Msg::Paste(text) => {
                if self.stage == Stage::Why {
                    self.why.insert(&text.replace(['\r', '\n'], " "));
                }
                return;
            }
            Msg::Key(k) if k.kind == KeyEventKind::Press => k,
            Msg::Key(_) => return,
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            self.outcome = Some(Outcome::Cancel);
            return;
        }
        match self.stage {
            Stage::Choose => match key.code {
                KeyCode::Left | KeyCode::Up | KeyCode::BackTab => self.focus = (self.focus + 2) % 3,
                KeyCode::Right | KeyCode::Down | KeyCode::Tab => self.focus = (self.focus + 1) % 3,
                KeyCode::Char(c) if !ctrl => {
                    // The same keys under a Russian layout: ы, а, ц, е.
                    let c = match c.to_lowercase().next().unwrap_or(c) {
                        'ы' => 's',
                        'а' => 'f',
                        'ц' => 'w',
                        'е' => 't',
                        c => c,
                    };
                    if c == 't' {
                        if self.facts.users_tag.is_some() {
                            self.replace_tag = !self.replace_tag;
                        }
                    } else if let Some(i) = RESULTS.iter().position(|r| r.starts_with(c.to_ascii_lowercase())) {
                        self.focus = i;
                    }
                }
                KeyCode::Enter => {
                    let result = RESULTS[self.focus].to_string();
                    if result == "failure" {
                        self.stage = Stage::Why;
                    } else {
                        self.outcome = Some(Outcome::Save {
                            result,
                            why: None,
                            replace_tag: self.replace_tag,
                        });
                    }
                }
                KeyCode::Esc => self.outcome = Some(Outcome::Skip),
                _ => {}
            },
            Stage::Why => match key.code {
                KeyCode::Enter => {
                    // The editor starts with the reason the note has: an
                    // empty one is a reason cleared, not a reason kept.
                    let why = Some(self.why.text.trim().to_string());
                    self.outcome = Some(Outcome::Save {
                        result: "failure".into(),
                        why,
                        replace_tag: self.replace_tag,
                    });
                }
                KeyCode::Esc => self.stage = Stage::Choose,
                KeyCode::Char('u') if ctrl => self.why.clear(),
                KeyCode::Char('a') if ctrl => self.why.home(),
                KeyCode::Char('e') if ctrl => self.why.end(),
                KeyCode::Char(c) if !ctrl => self.why.insert(&c.to_string()),
                KeyCode::Backspace => self.why.backspace(),
                KeyCode::Delete => self.why.delete(),
                KeyCode::Left => self.why.left(),
                KeyCode::Right => self.why.right(),
                KeyCode::Home => self.why.home(),
                KeyCode::End => self.why.end(),
                _ => {}
            },
        }
    }

    /// Draws the card in `area`; returns where the caret goes, if anywhere.
    pub fn view(&self, f: &mut Frame, area: Rect) -> Option<(u16, u16)> {
        let area = Rect {
            width: area.width.min(MAX_WIDTH),
            ..area
        };
        let unicode = ui::mode().unicode;
        let mut block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().add_modifier(Modifier::DIM))
            .title(Line::from(vec![
                Span::raw(" "),
                Span::styled(ui::mark(), accent_fg(ui::MAGENTA)),
                Span::styled(" harness ", Style::default().add_modifier(Modifier::BOLD)),
            ]));
        block = if unicode {
            block.border_type(BorderType::Rounded)
        } else {
            block.border_set(ratatui::symbols::border::Set {
                top_left: "+",
                top_right: "+",
                bottom_left: "+",
                bottom_right: "+",
                vertical_left: "|",
                vertical_right: "|",
                horizontal_top: "-",
                horizontal_bottom: "-",
            })
        };
        let inner = block.inner(area);
        f.render_widget(block, area);
        let width = inner.width.saturating_sub(4) as usize;
        let fx = &self.facts;

        let mut lines: Vec<Line> = vec![Line::raw("")];
        lines.push(Line::from(Span::styled(
            ui::fit(&ui::clean(&fx.title), width),
            Style::default().add_modifier(Modifier::BOLD),
        )));
        let agent_accent = match fx.agent.as_str() {
            "agy" => ui::AGY,
            "codex" => ui::CODEX,
            _ => ui::CLAUDE,
        };
        let mut meta = vec![badge(&fx.agent, agent_accent), Span::raw(format!(" {}", fx.short_id))];
        let mut used = UnicodeWidthStr::width(fx.agent.as_str()) + 2 + 1 + fx.short_id.width();
        if let Some(d) = fx.ran {
            let ran = format!("   {}", ran(d));
            if used + ran.width() <= width {
                used += ran.width();
                meta.push(dim(&ran));
            }
        }
        let room = width.saturating_sub(used + 3);
        if room > 3 && !fx.project.is_empty() {
            meta.push(dim(&format!("   {}", ui::fit(&ui::clean(&fx.project), room))));
        }
        lines.push(Line::from(meta));
        lines.push(Line::raw(""));
        lines.push(Line::from(Span::styled(
            "Your result",
            Style::default().add_modifier(Modifier::BOLD),
        )));
        let mut options = vec![Span::raw(" ")];
        for (i, r) in RESULTS.iter().enumerate() {
            options.push(Span::raw("  "));
            if i == self.focus {
                options.push(choice(r, true));
            } else {
                options.push(choice(r, false));
            }
        }
        lines.push(Line::from(options));
        lines.push(Line::raw(""));
        let mut caret = None;
        if self.stage == Stage::Why {
            lines.push(Line::from(vec![
                Span::styled("Why?", Style::default().add_modifier(Modifier::BOLD)),
                dim("  optional, one line"),
            ]));
            let (shown, at) = self.why.window(width.saturating_sub(2));
            lines.push(Line::from(vec![Span::raw("> "), Span::raw(shown)]));
            let y = inner.y + lines.len() as u16 - 1;
            caret = Some((inner.x + 2 + 2 + at as u16, y));
            lines.push(Line::raw(""));
            lines.push(dim_line("Enter save   Esc back   Ctrl-C cancel"));
        } else {
            let keys = if width >= 56 {
                "←→ or s f w choose   Enter save   Esc skip"
            } else {
                "s f w   Enter save   Esc skip"
            };
            lines.push(dim_line(if unicode {
                keys
            } else {
                "s f w choose   Enter save   Esc skip"
            }));
            lines.push(Line::raw(""));
            let next = if RESULTS[self.focus] == "wip" {
                "wip: no summary until success or failure."
            } else {
                "The summary is written next; Esc there lets it go on."
            };
            lines.push(dim_line(next));
            if let Some(tag) = &fx.users_tag {
                let tag = ui::clean(tag);
                // The key first: a long tag is cut, never the key.
                let line = if self.replace_tag {
                    format!("t: undo; the verdict replaces your tag #{tag}.")
                } else {
                    format!("t: replace your tag #{tag} with the verdict.")
                };
                lines.push(dim_line(&ui::fit(&line, width)));
            }
        }
        let text_area = Rect {
            x: inner.x + 2,
            width: inner.width.saturating_sub(4),
            ..inner
        };
        f.render_widget(Paragraph::new(lines), text_area);
        caret
    }
}

fn ran(d: Duration) -> String {
    let s = d.as_secs();
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", s / 60),
        _ => format!("{} h {:02} min", s / 3600, s / 60 % 60),
    }
}

fn color(a: Accent) -> Option<Color> {
    match ui::mode().tier {
        Tier::None => None,
        Tier::Ansi16 => Some(match a.ansi16 {
            91 => Color::LightRed,
            92 => Color::LightGreen,
            93 => Color::LightYellow,
            94 => Color::LightBlue,
            95 => Color::LightMagenta,
            _ => Color::LightCyan,
        }),
        Tier::Ansi256 => Some(Color::Indexed(a.ansi256)),
        Tier::TrueColor => Some(Color::Rgb(a.rgb.0, a.rgb.1, a.rgb.2)),
    }
}

fn void() -> Color {
    match ui::mode().tier {
        Tier::TrueColor => Color::Rgb(0x04, 0x02, 0x0c),
        Tier::Ansi256 => Color::Indexed(232),
        _ => Color::Black,
    }
}

/// An accent sets both colours: dark text on the accent.
fn accent_bg(a: Accent) -> Style {
    match color(a) {
        Some(c) => Style::default().fg(void()).bg(c),
        None => Style::default(),
    }
}

/// The mark alone: the accent on dark, so it reads on a light theme too.
fn accent_fg(a: Accent) -> Style {
    match color(a) {
        Some(c) => Style::default().fg(c).bg(void()),
        None => Style::default(),
    }
}

fn badge(text: &str, a: Accent) -> Span<'static> {
    if ui::mode().tier == Tier::None {
        Span::raw(format!("[{text}]"))
    } else {
        Span::styled(format!(" {text} "), accent_bg(a))
    }
}

fn choice(r: &str, focused: bool) -> Span<'static> {
    let plain = ui::mode().tier == Tier::None;
    match (focused, plain) {
        (true, true) => Span::styled(format!("[> {r} ]"), Style::default().add_modifier(Modifier::BOLD)),
        (true, false) => Span::styled(
            format!(" {} {r} ", if ui::mode().unicode { "›" } else { ">" }),
            accent_bg(ui::verdict_accent(r)).add_modifier(Modifier::BOLD),
        ),
        (false, _) => Span::raw(format!("  {r}  ")),
    }
}

fn dim(text: &str) -> Span<'static> {
    Span::styled(text.to_string(), Style::default().add_modifier(Modifier::DIM))
}

fn dim_line(text: &str) -> Line<'static> {
    Line::from(dim(text))
}

/// One line of text, edited by graphemes.
#[derive(Debug, Clone, Default)]
pub struct LineEdit {
    pub text: String,
    /// A byte offset on a grapheme boundary.
    pub at: usize,
}

impl LineEdit {
    pub fn new(text: &str) -> LineEdit {
        LineEdit {
            text: text.to_string(),
            at: text.len(),
        }
    }

    fn insert(&mut self, s: &str) {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        self.text.insert_str(self.at, &s);
        self.at += s.len();
    }

    fn prev(&self) -> Option<usize> {
        self.text[..self.at].grapheme_indices(true).next_back().map(|(i, _)| i)
    }

    fn next(&self) -> Option<usize> {
        self.text[self.at..].graphemes(true).next().map(|g| self.at + g.len())
    }

    fn backspace(&mut self) {
        if let Some(i) = self.prev() {
            self.text.replace_range(i..self.at, "");
            self.at = i;
        }
    }

    fn delete(&mut self) {
        if let Some(j) = self.next() {
            self.text.replace_range(self.at..j, "");
        }
    }

    fn left(&mut self) {
        if let Some(i) = self.prev() {
            self.at = i;
        }
    }

    fn right(&mut self) {
        if let Some(j) = self.next() {
            self.at = j;
        }
    }

    fn home(&mut self) {
        self.at = 0;
    }

    fn end(&mut self) {
        self.at = self.text.len();
    }

    fn clear(&mut self) {
        self.text.clear();
        self.at = 0;
    }

    /// The part of the text that fits `width` cells around the caret, and
    /// the caret's column in it.
    pub fn window(&self, width: usize) -> (String, usize) {
        let width = width.max(2);
        let before: Vec<&str> = self.text[..self.at].graphemes(true).collect();
        let after: Vec<&str> = self.text[self.at..].graphemes(true).collect();
        let mut left = Vec::new();
        let mut used = 0;
        for g in before.iter().rev() {
            let w = g.width();
            if used + w > width - 1 {
                break;
            }
            used += w;
            left.push(*g);
        }
        left.reverse();
        let caret = used;
        let mut shown: String = left.concat();
        for g in after {
            let w = g.width();
            if used + w > width {
                break;
            }
            used += w;
            shown.push_str(g);
        }
        (shown, caret)
    }
}

/// Raw mode and bracketed paste, undone on drop, panics included.
struct Guard;

impl Guard {
    fn enter() -> Result<Guard> {
        terminal::enable_raw_mode()?;
        crate::signals::raw(true);
        let g = Guard;
        execute!(std::io::stderr(), event::EnableBracketedPaste)?;
        Ok(g)
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let mut err = std::io::stderr();
        let _ = execute!(err, event::DisableBracketedPaste, cursor::Show);
        let _ = terminal::disable_raw_mode();
        crate::signals::raw(false);
        let _ = err.flush();
    }
}

/// Whether the card can be drawn here: a real terminal, wide and tall enough.
pub fn fits() -> bool {
    let term = std::env::var("TERM").unwrap_or_default();
    if term.is_empty() || term == "dumb" {
        return false;
    }
    // The cursor query goes to stdout: a redirected stdout would get it.
    if !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
        return false;
    }
    terminal::size().is_ok_and(|(w, h)| w >= MIN_WIDTH && h > HEIGHT)
}

/// Why the card gave up, and what the human had chosen and typed by then.
pub struct Fallback {
    pub error: anyhow::Error,
    pub focus: String,
    pub why: Option<String>,
}

/// Runs the card until the human chooses. A fallback means: ask by line.
pub fn ask(facts: Facts) -> std::result::Result<Outcome, Fallback> {
    let mut card = Card::new(facts);
    run(&mut card).map_err(|error| Fallback {
        error,
        focus: RESULTS[card.focus].to_string(),
        // An emptied reason the note had is a reason cleared: `Some("")`.
        why: Some(card.why.text.trim().to_string())
            .filter(|w| !w.is_empty() || card.facts.why.as_deref().is_some_and(|f| !f.trim().is_empty())),
    })
}

fn run(card: &mut Card) -> Result<Outcome> {
    let guard = Guard::enter()?;
    let mut t = Terminal::with_options(
        CrosstermBackend::new(std::io::stderr()),
        TerminalOptions {
            viewport: Viewport::Inline(HEIGHT),
        },
    )?;
    let outcome = loop {
        let mut caret = None;
        t.draw(|f| {
            caret = card.view(f, f.area());
            if let Some(c) = caret {
                f.set_cursor_position(c);
            }
        })?;
        if caret.is_none() {
            t.hide_cursor()?;
        }
        // Asked to stop by a signal: leave the card as Ctrl-C would.
        let Some(ev) = next_event()? else {
            clear(&mut t)?;
            drop(guard);
            return Ok(Outcome::Cancel);
        };
        match ev {
            Event::Key(k) => card.update(Msg::Key(k)),
            Event::Paste(s) => card.update(Msg::Paste(s)),
            Event::Resize(w, h) => {
                if w < MIN_WIDTH || h <= HEIGHT {
                    clear(&mut t)?;
                    bail!("the terminal is too small for the card");
                }
                t.autoresize()?;
            }
            _ => {}
        }
        if let Some(o) = card.outcome.take() {
            break o;
        }
    };
    clear(&mut t)?;
    drop(guard);
    Ok(outcome)
}

/// The next event, or `None` once harness is asked to stop.
fn next_event() -> Result<Option<Event>> {
    loop {
        if crate::signals::asked_to_stop() {
            return Ok(None);
        }
        match event::poll(std::time::Duration::from_millis(100)) {
            Ok(true) => return Ok(Some(event::read()?)),
            Ok(false) => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    }
}

/// Clears the card and leaves the cursor where it began, for the receipt.
fn clear(t: &mut Terminal<CrosstermBackend<std::io::Stderr>>) -> Result<()> {
    let top = t.get_frame().area().y;
    t.clear()?;
    t.set_cursor_position((0, top))?;
    t.show_cursor()?;
    Ok(())
}

/// The lines left in the scrollback once the verdict is saved.
pub fn receipt(facts: &Facts, result: &str, why: Option<&str>, saved: bool) -> Vec<String> {
    let mut head = format!(
        " {} harness · {} · {}",
        ui::mark(),
        ui::verdict(result),
        ui::clean(&facts.title)
    );
    head.push_str(if saved { " · saved" } else { " · kept" });
    let mut lines = vec![head];
    if let Some(w) = why.filter(|w| !w.trim().is_empty()) {
        lines.push(format!(" {} why: {}", ui::corner(), ui::clean(w)));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    fn facts() -> Facts {
        Facts {
            title: "Sandbox and Solver move".into(),
            agent: "claude".into(),
            short_id: "52a9bd98".into(),
            project: "@Development://harness".into(),
            ran: Some(Duration::from_secs(54 * 60)),
            current: "wip".into(),
            why: None,
            users_tag: None,
        }
    }

    fn key(code: KeyCode) -> Msg {
        Msg::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn snapshot(card: &Card, w: u16, h: u16) -> Vec<String> {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| {
            card.view(f, f.area());
        })
        .unwrap();
        let buf = t.backend().buffer().clone();
        (0..h)
            .map(|y| {
                let mut line = String::new();
                let mut skip = 0;
                for x in 0..w {
                    if skip > 0 {
                        skip -= 1;
                        continue;
                    }
                    let sym = buf[(x, y)].symbol();
                    skip = UnicodeWidthStr::width(sym).saturating_sub(1);
                    line.push_str(sym);
                }
                line.trim_end().to_string()
            })
            .collect()
    }

    #[test]
    fn enter_alone_and_letters_behave_as_the_line_prompt() {
        let mut c = Card::new(facts());
        c.update(key(KeyCode::Enter));
        assert_eq!(
            c.outcome,
            Some(Outcome::Save {
                result: "wip".into(),
                why: None,
                replace_tag: false
            })
        );
        let mut c = Card::new(facts());
        c.update(key(KeyCode::Char('s')));
        c.update(key(KeyCode::Enter));
        assert_eq!(
            c.outcome,
            Some(Outcome::Save {
                result: "success".into(),
                why: None,
                replace_tag: false
            })
        );
        let mut c = Card::new(Facts {
            current: "success".into(),
            ..facts()
        });
        assert_eq!(c.focus, 0, "the current result is the default");
        c.update(key(KeyCode::Right));
        c.update(key(KeyCode::Right));
        c.update(key(KeyCode::Right));
        assert_eq!(c.focus, 0);
        c.update(key(KeyCode::BackTab));
        assert_eq!(c.focus, 2);
        c.update(key(KeyCode::Char('ы')));
        assert_eq!(c.focus, 0, "a Russian layout chooses too");
    }

    #[test]
    fn failure_asks_why_and_a_paste_does_not_submit() {
        let mut c = Card::new(facts());
        c.update(key(KeyCode::Char('f')));
        c.update(key(KeyCode::Enter));
        assert_eq!(c.stage, Stage::Why);
        assert_eq!(c.outcome, None);
        c.update(Msg::Paste("tests\nwere not run\r\n".into()));
        assert_eq!(c.outcome, None);
        c.update(key(KeyCode::Char('s')));
        assert_eq!(c.why.text, "tests were not run  s", "letters are text here");
        c.update(key(KeyCode::Backspace));
        c.update(key(KeyCode::Esc));
        assert_eq!(c.stage, Stage::Choose, "Esc goes back and keeps the draft");
        c.update(key(KeyCode::Enter));
        c.update(key(KeyCode::Enter));
        assert_eq!(
            c.outcome,
            Some(Outcome::Save {
                result: "failure".into(),
                why: Some("tests were not run".into()),
                replace_tag: false
            })
        );
    }

    #[test]
    fn esc_and_ctrl_c_leave_the_note() {
        let mut c = Card::new(facts());
        c.update(key(KeyCode::Esc));
        assert_eq!(c.outcome, Some(Outcome::Skip));
        let mut c = Card::new(facts());
        c.update(key(KeyCode::Char('f')));
        c.update(key(KeyCode::Enter));
        c.update(Msg::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
        assert_eq!(c.outcome, Some(Outcome::Cancel));
    }

    #[test]
    fn t_offers_to_replace_the_users_tag() {
        ui::plain_for_tests();
        let mut c = Card::new(facts());
        c.update(key(KeyCode::Char('t')));
        assert!(!c.replace_tag, "no tag of the user's: t does nothing");
        let mut c = Card::new(Facts {
            users_tag: Some("review".into()),
            ..facts()
        });
        let s = snapshot(&c, 64, HEIGHT);
        assert_eq!(
            s[11],
            "|  t: replace your tag #review with the verdict.               |"
        );
        c.update(key(KeyCode::Char('е')));
        assert!(c.replace_tag, "a Russian layout toggles too");
        let s = snapshot(&c, 64, HEIGHT);
        assert_eq!(
            s[11],
            "|  t: undo; the verdict replaces your tag #review.             |"
        );
        assert_eq!(c.focus, 2, "t chooses no result");
        c.update(key(KeyCode::Char('s')));
        c.update(key(KeyCode::Enter));
        assert_eq!(
            c.outcome,
            Some(Outcome::Save {
                result: "success".into(),
                why: None,
                replace_tag: true
            })
        );
    }

    #[test]
    fn the_editor_moves_by_graphemes() {
        let mut e = LineEdit::new("");
        e.insert("Тест 👍🏽 é");
        e.left();
        e.left();
        e.backspace();
        assert_eq!(e.text, "Тест  é");
        e.home();
        e.delete();
        assert_eq!(e.text, "ест  é");
        let long = LineEdit::new(&"абв".repeat(20));
        let (shown, at) = long.window(10);
        assert_eq!(shown.chars().count(), 9);
        assert_eq!(at, 9);
    }

    #[test]
    fn the_card_snapshot() {
        ui::plain_for_tests();
        let c = Card::new(facts());
        let s = snapshot(&c, 64, HEIGHT);
        let expected = [
            "+ * harness ---------------------------------------------------+",
            "|                                                              |",
            "|  Sandbox and Solver move                                     |",
            "|  [claude] 52a9bd98   54 min   @Development://harness         |",
            "|                                                              |",
            "|  Your result                                                 |",
            "|       success      failure    [> wip ]                       |",
            "|                                                              |",
            "|  s f w choose   Enter save   Esc skip                        |",
            "|                                                              |",
            "|  wip: no summary until success or failure.                   |",
            "|                                                              |",
            "+--------------------------------------------------------------+",
        ];
        assert_eq!(s, expected);

        let mut c = Card::new(Facts {
            title: "Перенос 🦀 ".repeat(9),
            ..facts()
        });
        c.update(key(KeyCode::Char('f')));
        c.update(key(KeyCode::Enter));
        c.update(Msg::Paste("the tests were not run".into()));
        let s = snapshot(&c, 44, HEIGHT);
        assert!(s.iter().all(|l| UnicodeWidthStr::width(l.as_str()) <= 44), "{s:#?}");
        assert!(s[2].ends_with("~  |"), "a long title is cut: {}", s[2]);
        assert!(s[6].contains("[> failure ]"));
        assert_eq!(
            s[8].trim_end_matches(' ').trim_end_matches('|').trim_end(),
            "|  Why?  optional, one line"
        );
        assert!(s[9].contains("> the tests were not run"));
        assert!(s[11].contains("Enter save   Esc back   Ctrl-C cancel"));
    }

    #[test]
    fn the_receipt_says_saved_only_when_saved() {
        ui::plain_for_tests();
        let r = receipt(&facts(), "failure", Some("tests"), true);
        assert_eq!(
            r,
            [
                " * harness · failure · Sandbox and Solver move · saved",
                " \\ why: tests"
            ]
        );
        assert!(receipt(&facts(), "wip", None, false)[0].ends_with("· kept"));
    }
}
