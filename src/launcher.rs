//! `harness with claude|codex [args]`: runs the agent as a child with a token,
//! then asks the human for the result in the same terminal.

use std::io::{BufRead, IsTerminal, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::Command;

use anyhow::Result;

use crate::card;
use crate::config::Config;
use crate::hook::MARKERS;
use crate::progress;
use crate::state::{self, Launch};
use crate::store;
use crate::summary;
use crate::ui;
use crate::watch;

pub fn run(agent: &str, args: &[String], no_wait: bool) -> Result<i32> {
    let mut cmd = Command::new(agent);
    cmd.args(args);

    // Inside a tracked session: hand over to the agent, the hooks link it.
    if let Ok(tok) = std::env::var("HARNESS_TOKEN")
        && state::load_launch(&tok).is_some_and(|l| l.ended_at.is_none())
    {
        let err = cmd.exec();
        anyhow::bail!("run {agent}: {err}");
    }

    let cfg = Config::load()?;
    state::prune_launches();
    let token = uuid::Uuid::new_v4().to_string();
    let cwd = std::env::current_dir()?;
    let launch = Launch {
        token: token.clone(),
        agent: agent.to_string(),
        pid: std::process::id(),
        cwd: crate::paths::abbrev(&cwd),
        started_at: state::now(),
        ended_at: None,
        roots: vec![],
    };
    state::save(&state::launch_path(&token), &launch)?;

    cmd.env("HARNESS_TOKEN", &token);
    for m in MARKERS {
        cmd.env_remove(m);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_file(state::launch_path(&token));
            eprintln!("harness: cannot run {agent}: {e}");
            return Ok(127);
        }
    };
    // The agent owns the terminal now; Ctrl-C and Ctrl-\ are its keys.
    let old = ignore_signals();
    let termios = Termios::save();
    let began = std::time::Instant::now();
    let status = child.wait();
    let ran = began.elapsed();
    restore_signals(old);
    // An agent that died in raw mode leaves the terminal as it was.
    termios.restore();
    let code = match status {
        Ok(s) => s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)),
        Err(_) => 1,
    };

    let roots = {
        let _g = state::global_lock()?;
        let mut l = state::load_launch(&token).unwrap_or(launch);
        l.ended_at = Some(state::now());
        state::save(&state::launch_path(&token), &l)?;
        l.roots
    };

    let ask = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let mut marked = Vec::new();
    let several = roots.len() > 1;
    let mut cancelled = false;
    for key in roots.iter().filter(|k| store::note_path(&cfg, k).exists()) {
        if !ask || cancelled {
            continue;
        }
        let facts = facts(&cfg, key, (!several).then_some(ran));
        let answer = if card::fits() {
            match card::ask(facts.clone()) {
                Ok(card::Outcome::Save { result, why }) => Ok(Some((result, why))),
                Ok(card::Outcome::Skip) => Ok(None),
                Ok(card::Outcome::Cancel) => {
                    cancelled = true;
                    Ok(None)
                }
                Err(e) => {
                    state::log(&format!("card: {e:#}; asking by line"));
                    termios.restore();
                    ask_result(&cfg, key)
                }
            }
        } else {
            ask_result(&cfg, key)
        };
        match answer {
            Ok(Some((result, why))) => {
                let changed = store::mark_if_changed(&cfg, key, &result, why.as_deref())?;
                for l in card::receipt(&facts, &result, why.as_deref(), changed) {
                    eprintln!("{l}");
                }
                if let Ok(n) = store::read(&store::note_path(&cfg, key)) {
                    eprintln!("{}", store::resume_line(&n, key, &cwd));
                }
                if changed && result != "wip" {
                    marked.push(key.clone());
                } else if !changed && store::read(&store::note_path(&cfg, key)).is_ok_and(|n| store::summary_behind(&n))
                {
                    // A resumed session keeps its verdict, but its summary is behind.
                    store::request_summary(&cfg, key)?;
                    marked.push(key.clone());
                }
            }
            Ok(None) => {
                for l in card::receipt(&facts, &facts.current, None, false) {
                    eprintln!("{l}");
                }
            }
            Err(e) => eprintln!("harness: {e:#}"),
        }
    }
    termios.restore();
    if marked.is_empty() {
        let _ = summary::spawn_background(&marked);
        return Ok(code);
    }
    let since = progress::now_ms();
    let worker = summary::spawn_background(&marked);
    if worker.is_none() {
        for key in &marked {
            eprintln!(
                " {} harness: the summary could not start; retry: harness summarize {key}",
                ui::fail()
            );
        }
        return Ok(code);
    }
    if !ask || no_wait || !cfg.summary.wait {
        eprintln!(
            " {} harness: the summary is written in the background and lands in the note",
            ui::mark()
        );
        return Ok(code);
    }
    let items: Vec<watch::Item> = marked.iter().map(|k| item(&cfg, k)).collect();
    let deadline = std::time::Duration::from_secs(cfg.summary.deadline_seconds);
    watch::watch(&items, worker, since, deadline, cfg.ui.motion() && ui::mode().unicode);
    Ok(code)
}

/// What the card shows of a session.
fn facts(cfg: &Config, key: &str, ran: Option<std::time::Duration>) -> card::Facts {
    let n = store::read(&store::note_path(cfg, key)).ok();
    let get = |k: &str| n.as_ref().and_then(|n| n.get(k));
    let (agent, id) = store::split_key(key);
    let name = n
        .as_ref()
        .and_then(|n| n.data())
        .and_then(|d| store::session_name(&d, key));
    card::Facts {
        title: get("title").or(name).unwrap_or_else(|| store::placeholder_title(key)),
        agent: agent.to_string(),
        short_id: id.get(..8).unwrap_or(id).to_string(),
        project: get("project").unwrap_or_default(),
        ran,
        current: get("result").unwrap_or_else(|| "wip".into()),
        why: n
            .as_ref()
            .and_then(|n| n.data())
            .and_then(|d| d["why"].as_str().map(String::from)),
    }
}

/// What the watch shows of a session, and how long its summary usually takes.
fn item(cfg: &Config, key: &str) -> watch::Item {
    let n = store::read(&store::note_path(cfg, key)).ok();
    let get = |k: &str| n.as_ref().and_then(|n| n.get(k));
    watch::Item {
        key: key.to_string(),
        title: get("title").unwrap_or_else(|| store::placeholder_title(key)),
        result: get("result").unwrap_or_default(),
        usually_ms: summary::usual_duration(cfg),
    }
}

fn ask_result(cfg: &Config, key: &str) -> Result<Option<(String, Option<String>)>> {
    let n = store::read(&store::note_path(cfg, key))?;
    let current = n.get("result").unwrap_or_else(|| "wip".into());
    let title = n.get("title").unwrap_or_else(|| store::placeholder_title(key));
    let project = n.get("project").unwrap_or_default();
    let mut err = std::io::stderr();
    let options: Vec<String> = store::RESULTS
        .iter()
        .map(|r| if *r == current { format!("[{r}]") } else { r.to_string() })
        .collect();
    loop {
        write!(err, "\nharness · {title} · {project}\nResult {}: ", options.join(" / "))?;
        err.flush()?;
        let Some(line) = read_line()? else { return Ok(None) };
        let Some(result) = parse_result(&line, &current) else {
            writeln!(err, "Type s, f or w, or press Enter for {current}.")?;
            continue;
        };
        let mut why = None;
        if result == "failure" {
            write!(err, "Why (optional): ")?;
            err.flush()?;
            why = read_line()?.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        }
        return Ok(Some((result, why)));
    }
}

fn read_line() -> Result<Option<String>> {
    let mut s = String::new();
    if std::io::stdin().lock().read_line(&mut s)? == 0 {
        return Ok(None);
    }
    Ok(Some(s))
}

/// Enter keeps the current result; a prefix picks one.
pub fn parse_result(input: &str, current: &str) -> Option<String> {
    let s = input.trim().to_lowercase();
    if s.is_empty() {
        return Some(current.to_string());
    }
    store::RESULTS.iter().find(|r| r.starts_with(&s)).map(|r| r.to_string())
}

/// The terminal modes of stdin, saved before the agent runs.
struct Termios(Option<libc::termios>);

impl Termios {
    fn save() -> Termios {
        // SAFETY: tcgetattr fills a zeroed struct for a descriptor we own.
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        let ok = std::io::stdin().is_terminal() && unsafe { libc::tcgetattr(libc::STDIN_FILENO, &mut t) } == 0;
        Termios(ok.then_some(t))
    }

    fn restore(&self) {
        if let Some(t) = &self.0 {
            // SAFETY: the modes tcgetattr returned for the same descriptor.
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, t) };
        }
    }
}

type Handlers = [libc::sighandler_t; 2];

fn ignore_signals() -> Handlers {
    // SAFETY: replacing the handlers of two signals in a single-threaded process.
    unsafe {
        [
            libc::signal(libc::SIGINT, libc::SIG_IGN),
            libc::signal(libc::SIGQUIT, libc::SIG_IGN),
        ]
    }
}

fn restore_signals(old: Handlers) {
    // SAFETY: restoring the handlers saved by `ignore_signals`.
    unsafe {
        libc::signal(libc::SIGINT, old[0]);
        libc::signal(libc::SIGQUIT, old[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        assert_eq!(parse_result("\n", "wip").as_deref(), Some("wip"));
        assert_eq!(parse_result("", "success").as_deref(), Some("success"));
        assert_eq!(parse_result("s", "wip").as_deref(), Some("success"));
        assert_eq!(parse_result("F\n", "wip").as_deref(), Some("failure"));
        assert_eq!(parse_result("wip", "success").as_deref(), Some("wip"));
        assert_eq!(parse_result("x", "wip"), None);
    }
}
