//! One entry point for resuming a local CLI conversation.
mod catalog;
pub mod cli;
mod codex;
mod picker;
mod process;
pub(crate) mod review;
mod view;

use anyhow::{Result, ensure};
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind},
    execute, terminal,
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use crate::{config::Config, launcher, ui};
use catalog::{Row, Source, Update};
use cli::Agent;
use picker::{Effect, Mode, Picker};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);
extern "C" fn interrupt(_: libc::c_int) {
    INTERRUPTED.store(true, Ordering::Relaxed);
}

struct Handlers(Vec<(libc::c_int, libc::sigaction)>);
impl Handlers {
    fn open() -> Result<Self> {
        let mut guard = Self(vec![]);
        for sig in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT] {
            // SAFETY: the handler only sets an atomic. Save and restore each disposition.
            unsafe {
                let mut handler: libc::sigaction = std::mem::zeroed();
                handler.sa_sigaction = interrupt as *const () as libc::sighandler_t;
                libc::sigemptyset(&mut handler.sa_mask);
                let mut old = std::mem::zeroed();
                if libc::sigaction(sig, &handler, &mut old) != 0 {
                    return Err(io::Error::last_os_error().into());
                }
                guard.0.push((sig, old));
            }
        }
        Ok(guard)
    }
}

struct Screen;
impl Screen {
    fn open() -> Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self;
        execute!(
            io::stderr(),
            terminal::EnterAlternateScreen,
            event::EnableBracketedPaste,
            cursor::Hide
        )?;
        Ok(guard)
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(
            io::stderr(),
            event::DisableBracketedPaste,
            terminal::LeaveAlternateScreen,
            cursor::Show
        );
        let _ = terminal::disable_raw_mode();
    }
}
impl Drop for Handlers {
    fn drop(&mut self) {
        for (sig, old) in &self.0 {
            // SAFETY: disposition returned by sigaction for this signal.
            unsafe {
                libc::sigaction(*sig, old, std::ptr::null_mut());
            }
        }
    }
}

pub fn run(preset: Option<Agent>, yolo: bool) -> Result<i32> {
    ensure!(
        io::stdin().is_terminal() && io::stderr().is_terminal(),
        "resume requires an interactive terminal"
    );
    let cfg = Config::load()?;
    let root = catalog::project_root(&cfg, &std::env::current_dir()?.canonicalize()?);
    let mut p = Picker::new(root, chrono::Utc::now().timestamp(), yolo, preset);
    let dumb = matches!(std::env::var("TERM").as_deref(), Err(_) | Ok("" | "dumb"));
    INTERRUPTED.store(false, Ordering::Relaxed);
    let handlers = Handlers::open()?;
    let screen = if dumb { None } else { Some(Screen::open()?) };
    let chosen = {
        let (tx, rx) = mpsc::channel();
        let stop = AtomicBool::new(false);
        let catalog = catalog::Catalog::default();
        std::thread::scope(|worker| {
            let load = |agent| {
                let tx = tx.clone();
                let (catalog, cfg, stop) = (&catalog, &cfg, &stop);
                worker.spawn(move || catalog.load(agent, cfg, tx, stop));
            };
            let result = if dumb {
                for a in p.needed() {
                    load(a)
                }
                plain(&mut p, rx)
            } else {
                browse(&cfg, &mut p, rx, load)
            };
            stop.store(true, Ordering::Relaxed);
            result
        })
    }?;
    drop(screen);
    let Some(r) = chosen else { return Ok(0) };
    if dumb {
        eprintln!("Checking {} {}...", r.agent(), r.id());
        let check = catalog::check(&r, &INTERRUPTED);
        if INTERRUPTED.load(Ordering::Relaxed) {
            return Ok(0);
        }
        check?;
    }
    drop(handlers);
    if INTERRUPTED.load(Ordering::Relaxed) {
        return Ok(0);
    }
    let opt = match r.agent() {
        "codex" => "resume",
        "agy" => "--conversation",
        _ => "--resume",
    };
    launcher::run_in(r.agent(), &[opt.into(), r.id().into()], false, yolo, Some(&r.cwd))
}

fn plain(p: &mut Picker, rx: Receiver<Update>) -> Result<Option<Row>> {
    while p.reading() {
        if INTERRUPTED.load(Ordering::Relaxed) {
            return Ok(None);
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(update) => p.receive(update),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    for msg in &p.warnings {
        eprintln!("{}", ui::clean(msg))
    }
    for a in Agent::ALL {
        let state = &p.sources[a as usize];
        if let Some(msg) = state.problem() {
            if p.filter() == Some(a) && matches!(state, Source::Failed(_)) {
                anyhow::bail!("{} · {}", a.name(), ui::clean(msg));
            }
            eprintln!("{} · {}", a.name(), ui::clean(msg));
        }
    }
    ensure!(
        !p.sources.iter().all(|s| matches!(s, Source::Failed(_))),
        "All session catalogs are unavailable"
    );
    if p.visible.is_empty() {
        let prefix = p.filter().map_or(String::new(), |a| format!("{} ", a.name()));
        eprintln!("No personal {prefix}sessions in this project.");
    }
    for (i, &n) in p.visible.iter().enumerate() {
        let r = &p.rows[n];
        eprintln!(
            "{:>3}  {:<7} {:<7}  {}  {}",
            i + 1,
            r.agent(),
            r.result,
            r.title,
            r.id()
        );
    }
    if p.hidden_count() > 0 {
        let count = ui::count(p.hidden_count(), "other match", "other matches");
        eprintln!("{count} · use Tab in the full-screen browser to see all origins.");
    }
    if p.visible.is_empty() {
        return Ok(None);
    }
    eprint!(
        "Resume{} by number (blank to cancel) > ",
        if p.yolo { " with --yolo" } else { "" }
    );
    io::stderr().flush()?;
    let Some(line) = crate::signals::read_line_until(|| INTERRUPTED.load(Ordering::Relaxed))? else {
        return Ok(None);
    };
    if line.trim().is_empty() {
        return Ok(None);
    }
    let i = line.trim().parse::<usize>()?;
    ensure!((1..=p.visible.len()).contains(&i), "Invalid session number");
    Ok(Some(p.rows[p.visible[i - 1]].clone()))
}

fn next_event() -> io::Result<Option<Event>> {
    let result =
        event::poll(Duration::from_millis(40)).and_then(|ready| if ready { event::read().map(Some) } else { Ok(None) });
    match result {
        Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(None),
        other => other,
    }
}

// Leave the selection and filters in place if the agent reports a busy or
// missing session. Never forward keystrokes typed during a check to the CLI.
fn preflight(row: &Row) -> Result<Option<Result<()>>> {
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        let handle = s.spawn(|| catalog::check(row, &stop));
        while !handle.is_finished() {
            let input = next_event();
            let cancel = matches!(&input,Ok(Some(Event::Key(k))) if k.kind==KeyEventKind::Press
                && (k.code==KeyCode::Esc || (k.code==KeyCode::Char('c') && k.modifiers.contains(event::KeyModifiers::CONTROL))));
            if INTERRUPTED.load(Ordering::Relaxed) || cancel {
                stop.store(true, Ordering::Relaxed);
                return Ok(None);
            }
            if let Err(e) = input {
                stop.store(true, Ordering::Relaxed);
                return Err(e.into());
            }
        }
        Ok(Some(
            handle.join().map_err(|_| anyhow::anyhow!("Session check failed"))?,
        ))
    })
}

fn browse(cfg: &Config, p: &mut Picker, rx: Receiver<Update>, load: impl Fn(Agent)) -> Result<Option<Row>> {
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stderr()))?;
    let mut dirty = true;
    let mut moved = false;
    while !INTERRUPTED.load(Ordering::Relaxed) {
        for update in rx.try_iter() {
            let rows = matches!(update, Update::Rows(_));
            p.receive(update);
            if rows && !moved {
                p.pos = 0
            }
            dirty = true;
        }
        for a in p.needed() {
            load(a);
            dirty = true
        }
        if dirty {
            terminal.draw(|f| p.scroll = view::draw(f, p))?;
            dirty = false;
        }
        let Some(input) = next_event()? else { continue };
        if INTERRUPTED.load(Ordering::Relaxed) {
            return Ok(None);
        }
        dirty = true;
        match input {
            Event::Paste(s) => p.paste(&s),
            Event::Key(k) if k.kind == KeyEventKind::Press => {
                let size = terminal.size()?;
                if size.width < 38 || size.height < 12 {
                    if matches!(k.code, KeyCode::Esc | KeyCode::Char('q' | 'c')) {
                        return Ok(None);
                    }
                    continue;
                }
                moved = true;
                match p.update(k, size.height.saturating_sub(8) as usize) {
                    Effect::Quit => return Ok(None),
                    Effect::Launch => {
                        let Some(row) = p.current().cloned() else { continue };
                        p.mode = Mode::Browse;
                        p.notice = format!("Checking {} · Esc cancels", row.agent());
                        terminal.draw(|f| {
                            view::draw(f, p);
                        })?;
                        match preflight(&row)? {
                            Some(Ok(())) => return Ok(Some(row)),
                            Some(Err(e)) => p.notice = format!("Cannot resume · {e}"),
                            None => p.notice = "Cancelled".into(),
                        }
                    }
                    Effect::Inspect => {
                        if let Some(row) = p.current() {
                            p.preview = review::Preview::load(cfg, row, p.mode == Mode::Preview)
                        }
                    }
                    Effect::Commit => {
                        let Some(row) = p.current().cloned() else { continue };
                        let edit = match p.mode {
                            Mode::Rename => review::Edit::Title(&p.edit.text),
                            Mode::Reason => review::Edit::Verdict("failure", Some(&p.edit.text)),
                            Mode::Verdict(i) => review::Edit::Verdict(crate::store::RESULTS[i], None),
                            _ => continue,
                        };
                        let rename = p.mode == Mode::Rename;
                        p.mode = Mode::Browse;
                        p.notice = "Checking session · Esc cancels".into();
                        terminal.draw(|f| {
                            view::draw(f, p);
                        })?;
                        match preflight(&row)? {
                            None => p.notice = "Cancelled".into(),
                            Some(Err(e)) => p.notice = format!("Cannot save · {e}"),
                            Some(Ok(())) => {
                                let row = &mut p.rows[p.visible[p.pos]];
                                match review::save(cfg, row, edit) {
                                    Ok(saved) => {
                                        let start = saved == review::Saved::Summary;
                                        let worker = start
                                            .then(|| crate::summary::spawn_background(std::slice::from_ref(&row.key)))
                                            .flatten();
                                        let failed = start && worker.is_none();
                                        if let Some(mut worker) = worker {
                                            // The browser can stay open across many verdicts.
                                            std::thread::spawn(move || {
                                                let _ = worker.wait();
                                            });
                                        }
                                        p.saved(if saved == review::Saved::Unchanged {
                                            "Verdict unchanged"
                                        } else if failed {
                                            "Saved · retry with harness summarize"
                                        } else if rename {
                                            "Title saved in Logbook"
                                        } else if start {
                                            "Verdict saved · summary queued"
                                        } else {
                                            "Verdict saved"
                                        })
                                    }
                                    Err(e) => p.notice = format!("Cannot save · {e}"),
                                }
                            }
                        }
                    }
                    Effect::Save(prefs) => {
                        let row = &mut p.rows[p.visible[p.pos]];
                        let message = if row.prefs.archived == prefs.archived {
                            "Origin updated"
                        } else if prefs.archived {
                            "Archived here · v to see archived sessions"
                        } else {
                            "Restored to active sessions"
                        };
                        match row.save(prefs) {
                            Ok(()) => p.saved(message),
                            Err(e) => p.notice = format!("Could not save · {e}"),
                        }
                    }
                    Effect::None => (),
                }
            }
            _ => (),
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
