//! `harness with agy|codex|claude [args]`: runs the agent as a child with a token,
//! then asks the human for the result in the same terminal.

use std::io::{IsTerminal, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::Command;

use anyhow::Result;

/// A line on stderr that never panics: after a hangup the terminal is gone,
/// and the exit code must stay the agent's.
macro_rules! say {
    ($($t:tt)*) => {{
        let _ = writeln!(std::io::stderr(), $($t)*);
    }};
}

use crate::card;
use crate::config::Config;
use crate::hook::MARKERS;
use crate::init;
use crate::invocation;
use crate::progress;
use crate::resume::review;
use crate::signals;
use crate::state::{self, Launch};
use crate::store;
use crate::summary;
use crate::ui;
use crate::watch;

pub fn run(agent: &str, args: &[String], no_wait: bool, yolo: bool) -> Result<i32> {
    run_in(agent, args, no_wait, yolo, None)
}

pub fn run_in(agent: &str, args: &[String], no_wait: bool, yolo: bool, dir: Option<&std::path::Path>) -> Result<i32> {
    let nested = std::env::var("HARNESS_TOKEN")
        .ok()
        .and_then(|t| state::load_launch(&t))
        .is_some_and(|l| l.ended_at.is_none());
    let cfg = if nested {
        Config::load().unwrap_or_default()
    } else {
        Config::load()?
    };
    let shared = cfg.codex.shared_server;
    let command = || match dir {
        Some(dir) => invocation::local_command(agent, dir),
        None => Ok(Command::new(agent)),
    };
    let plan = invocation::plan(agent, args, yolo, shared, || {
        invocation::probe_with(agent, command().map_err(|_| "CLI unavailable")?)
    });
    if agent == "claude" && !plan.informational {
        say!(
            "Time to declaude. Anthropic built its models on humanity’s shared knowledge. We believe it abuses its position and sometimes treats users and their work unethically. Try `harness with agy` or `harness with codex`. https://harness.octolab.org/declaude/"
        );
    }
    if let Some(why) = plan.yolo_left_out {
        say!("harness: --yolo left out: {why}");
    }
    let mut cmd = match command() {
        Ok(cmd) => cmd,
        Err(e) => {
            say!("harness: cannot run {agent}: {e}");
            return Ok(127);
        }
    };
    cmd.args(&plan.args);
    // A shared server can outlive us and run other users' conversations.
    // Never let a token (including an outer launch's) reach that process.
    let isolated = agent != "agy" || (plan.kept.is_none() && !plan.informational);
    if !isolated {
        cmd.env_remove("HARNESS_TOKEN");
    }
    if nested {
        let err = cmd.exec();
        anyhow::bail!("run {agent}: {err}");
    }
    state::prune_launches();
    let token = uuid::Uuid::new_v4().to_string();
    let cwd = std::env::current_dir()?;
    let launch = Launch {
        token: token.clone(),
        agent: agent.to_string(),
        pid: std::process::id(),
        cwd: crate::paths::abbrev(dir.unwrap_or(&cwd)),
        started_at: state::now(),
        ended_at: None,
        roots: vec![],
    };
    state::save(&state::launch_path(&token), &launch)?;

    if isolated {
        cmd.env("HARNESS_TOKEN", &token);
    }
    for m in MARKERS {
        cmd.env_remove(m);
    }
    // The terminal as it was before the agent touched it.
    let termios = Termios::save();
    // The agent owns the terminal now; Ctrl-C and Ctrl-\ are its keys. They
    // are ignored before it starts, so one pressed at once cannot end
    // harness and leave the agent running, and the agent gets them as
    // harness found them.
    let old = signals::ignore_interrupts();
    signals::give_interrupts(&mut cmd, old);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            signals::restore_interrupts(old);
            let _ = std::fs::remove_file(state::launch_path(&token));
            say!("harness: cannot run {agent}: {e}");
            return Ok(127);
        }
    };
    let began = std::time::Instant::now();
    let status = child.wait();
    let ran = began.elapsed();
    // An agent that died in raw mode leaves the terminal as it was.
    termios.restore();
    let code = match status {
        Ok(s) => s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)),
        Err(_) => 1,
    };

    // From here on the exit code is the agent's, whatever happens to harness.
    // Ctrl-C stays ignored until harness is done, so an interrupted line
    // prompt cannot take the agent's exit code away; SIGTERM and SIGHUP ask
    // harness to stop, and it ends with that code.
    let terminate = signals::on_terminate_exit(termios.0, code, || {
        // The summaries of the verdicts saved, which this run did not start.
        let _ = summary::spawn_background(&[]);
    });
    let expect = Expect {
        agent,
        kept: plan.kept,
        informational: plan.informational,
        trust_bypassed: invocation::before_dashes(&plan.args)
            .iter()
            .any(|a| a == "--dangerously-bypass-hook-trust"),
    };
    if let Err(e) = contained(|| {
        let explicit = (code == 0 && !expect.informational && expect.kept.is_none())
            .then(|| review::explicit(agent, args))
            .flatten();
        after(
            &cfg,
            &token,
            launch,
            &cwd,
            ran,
            &termios,
            no_wait,
            &expect,
            explicit.as_deref(),
        )
    }) {
        termios.restore();
        state::log(&format!("after {agent}: {e:#}"));
        say!("harness: {e:#}");
        // A verdict saved before the failure still gets its summary.
        let _ = summary::spawn_background(&[]);
    }
    if signals::asked_to_stop() {
        termios.restore();
    }
    signals::restore_terminate(terminate);
    signals::restore_interrupts(old);
    Ok(code)
}

/// Runs `f`; a panic in it becomes an error, so the launcher still returns
/// the agent's exit code and not Rust's 101. The guards of the card and the
/// watch restore the terminal as the panic unwinds through them.
fn contained<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(p) => {
            let msg = p
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "no message".into());
            Err(anyhow::anyhow!("harness panicked: {msg}"))
        }
    }
}

/// What the arguments told about the sessions a launch should link.
struct Expect<'a> {
    agent: &'a str,
    kept: Option<invocation::Kept>,
    informational: bool,
    trust_bypassed: bool,
}

/// Why a launch linked no session, as far as local files tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoSession {
    Off,
    Kept(invocation::Kept),
    Hooks(init::Check),
    Trust(init::Trust),
}

/// The cause, in the order of #21: turned off, the shared server, the hooks,
/// Codex's trust; then what harness could not tell, a server it may have
/// run in. `None` when nothing explains it: an agent that exited before a
/// session started (Codex starts one with the first turn).
fn no_session(
    expect: &Expect,
    off: bool,
    hooks: impl FnOnce() -> init::Check,
    trust: impl FnOnce() -> init::Trust,
) -> Option<NoSession> {
    if expect.informational {
        return None;
    }
    if off {
        return Some(NoSession::Off);
    }
    if let Some(k @ (invocation::Kept::Key | invocation::Kept::Remote | invocation::Kept::Agy(_))) = expect.kept {
        return Some(NoSession::Kept(k));
    }
    match hooks() {
        init::Check::Installed => {}
        c => return Some(NoSession::Hooks(c)),
    }
    if expect.agent == "codex" {
        match trust() {
            init::Trust::Disabled => return Some(NoSession::Trust(init::Trust::Disabled)),
            init::Trust::Untrusted if !expect.trust_bypassed => return Some(NoSession::Trust(init::Trust::Untrusted)),
            _ => {}
        }
    }
    expect.kept.map(NoSession::Kept)
}

fn no_session_line(agent: &str, why: NoSession) -> String {
    let name = init::agent_name(agent);
    let off = std::env::var("HARNESS").unwrap_or_default();
    let cause = match why {
        NoSession::Off => format!("harness is turned off by HARNESS={off}"),
        NoSession::Kept(invocation::Kept::Key) => {
            "Codex may have run it in its shared server, as `[codex] shared_server = true` allows; set it to false to record sessions".into()
        }
        NoSession::Kept(invocation::Kept::Remote) => {
            "with `--remote`, a session Codex started ran on that server, whose hooks do not see the launch".into()
        }
        NoSession::Kept(invocation::Kept::Agy(why)) => format!("no launch token forwarded ({why})"),
        NoSession::Hooks(init::Check::SwitchedOff) => "the harness definition is disabled in Antigravity hooks.json".into(),
        NoSession::Hooks(init::Check::Stale) => {
            format!("the hooks of {name} are out of date; run `harness hooks install`")
        }
        NoSession::Hooks(_) => format!("the hooks of {name} are not installed; run `harness hooks install`"),
        NoSession::Trust(init::Trust::Disabled) => "a harness hook is turned off in Codex; turn it on in `/hooks`".into(),
        NoSession::Trust(_) => "Codex has not trusted the harness hooks; review them in `/hooks`".into(),
        NoSession::Kept(invocation::Kept::Unknown(why)) => {
            format!("{why}, so harness added no `--no-daemon`; Codex may have run it in its shared server")
        }
    };
    format!("harness: no session linked to this launch of {name}: {cause}")
}

/// Asks for the verdicts of the launch's sessions and watches their summaries.
#[allow(clippy::too_many_arguments)]
fn after(
    cfg: &Config,
    token: &str,
    launch: Launch,
    cwd: &std::path::Path,
    ran: std::time::Duration,
    termios: &Termios,
    no_wait: bool,
    expect: &Expect,
    explicit: Option<&str>,
) -> Result<()> {
    // The regression of the terminal checks this path in a debug build.
    #[cfg(debug_assertions)]
    if std::env::var_os("HARNESS_TEST_PANIC").is_some() {
        panic!("HARNESS_TEST_PANIC");
    }
    let cfg = cfg.clone();
    let mut roots = {
        let _g = state::global_lock()?;
        let mut l = state::load_launch(token).unwrap_or(launch);
        l.ended_at = Some(state::now());
        state::save(&state::launch_path(token), &l)?;
        l.roots
    };
    // Unlocked: a launch that linked nothing says why, if local files tell;
    // the summaries left pending are still handled below.
    let ask = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let mut fallback = None;
    // SessionStart can link an old conversation without creating a note.
    // Never infer an ID from recency, cwd or a different root in the launch.
    let missing = explicit.filter(|id| {
        let key = store::key(expect.agent, id);
        roots.is_empty() || (roots.len() == 1 && roots[0] == key && !store::note_path(&cfg, &key).exists())
    });
    if (roots.is_empty() || missing.is_some()) && !signals::asked_to_stop() {
        if let Some(why) = no_session(
            expect,
            crate::hook::disabled(),
            || init::hooks_of(expect.agent),
            || init::codex_trust(&crate::paths::codex_hooks()),
        ) {
            if roots.is_empty() && !signals::asked_to_stop() {
                say!("{}", no_session_line(expect.agent, why));
            }
        } else if ask
            && let Some(id) = missing
            && let Some(row) = review::target(&cfg, expect.agent, id)
        {
            if roots.is_empty() {
                roots.push(row.key.clone());
            }
            if row.revision.is_none() {
                fallback = Some(row);
            }
        }
    }
    roots.retain(|k| fallback.as_ref().is_some_and(|r| &r.key == k) || store::note_path(&cfg, k).exists());
    let mut marked = Vec::new();
    let several = roots.len() > 1;
    let mut cancelled = false;
    // Keys pressed for the agent are not answers; flushed only when a
    // question follows, so a command typed ahead for the shell survives.
    if ask && !roots.is_empty() {
        termios.flush_input();
    }
    for key in &roots {
        if !ask || cancelled || signals::asked_to_stop() {
            continue;
        }
        let mut facts = facts(&cfg, key, (!several).then_some(ran));
        if let Some(row) = &fallback {
            facts.title = row.title.clone();
            facts.project = row.project.clone();
        }
        let answer = if card::fits() {
            match card::ask(facts.clone()) {
                Ok(card::Outcome::Save { result, why }) => Ok(Some((result, why))),
                Ok(card::Outcome::Skip) => Ok(None),
                Ok(card::Outcome::Cancel) => {
                    cancelled = true;
                    Ok(None)
                }
                Err(f) => {
                    state::log(&format!("card: {:#}; asking by line", f.error));
                    termios.restore();
                    ask_result(&facts, Some(&f.focus), f.why.as_deref())
                }
            }
        } else {
            ask_result(&facts, None, None)
        };
        match answer {
            Ok(Some((result, why))) => {
                // An error on one session leaves the others to be summarized.
                let saved = signals::saving(|| {
                    if let Some(row) = &mut fallback {
                        return review::save(&cfg, row, review::Edit::Verdict(&result, why.as_deref()))
                            .map(|saved| saved != review::Saved::Unchanged);
                    }
                    store::mark_if_changed(&cfg, key, &result, why.as_deref())
                });
                let changed = match saved {
                    Ok(c) => c,
                    Err(e) => {
                        say!("harness: {key}: {e:#}");
                        continue;
                    }
                };
                if changed && result != "wip" {
                    marked.push(key.clone());
                } else if !changed && fallback.is_none() {
                    // A resumed session keeps its verdict; its name may be new,
                    // and its summary behind. Both are saved as one step.
                    let (title, request) = signals::saving(|| {
                        let title = store::refresh_title(&cfg, key);
                        let behind =
                            store::read(&store::note_path(&cfg, key)).is_ok_and(|n| store::summary_behind(&n, key));
                        (title, behind.then(|| store::request_summary(&cfg, key)))
                    });
                    if let Err(e) = title {
                        say!("harness: {key}: {e:#}");
                    }
                    match request {
                        Some(Ok(())) => marked.push(key.clone()),
                        Some(Err(e)) => say!("harness: {key}: {e:#}"),
                        None => {}
                    }
                }
                // A verdict given is saved, and its summary due, even when a
                // signal came meanwhile; then the terminal may be gone, and
                // nothing is printed.
                if !signals::asked_to_stop() {
                    for l in card::receipt(&facts, &result, why.as_deref(), changed) {
                        say!("{l}");
                    }
                    if let Ok(n) = store::read(&store::note_path(&cfg, key)) {
                        say!("{}", store::resume_line(&n, key, cwd));
                    }
                }
            }
            // Asked to stop by a signal: the terminal may be gone.
            Ok(None) if signals::asked_to_stop() => {}
            Ok(None) if fallback.as_ref().is_some_and(|r| r.revision.is_none()) => {}
            Ok(None) => {
                for l in card::receipt(&facts, &facts.current, None, false) {
                    say!("{l}");
                }
            }
            Err(e) => say!("harness: {e:#}"),
        }
    }
    termios.restore();
    // The summaries of the verdicts saved start even when a signal asked
    // harness to stop; then nothing more is shown.
    if marked.is_empty() || signals::asked_to_stop() {
        let _ = summary::spawn_background(&marked);
        return Ok(());
    }
    let since = progress::now_ms();
    let worker = summary::spawn_background(&marked);
    if worker.is_none() {
        for key in &marked {
            say!(
                " {} harness: the summary could not start; retry: harness summarize {key}",
                ui::fail()
            );
        }
        return Ok(());
    }
    let items: Vec<watch::Item> = marked.iter().map(|k| item(&cfg, k)).collect();
    if !ask || no_wait || !cfg.summary.wait {
        for (i, l) in watch::landing(&items).iter().enumerate() {
            if i == 0 {
                say!(" {} harness: {l}", ui::mark());
            } else {
                say!("           {l}");
            }
        }
        return Ok(());
    }
    let deadline = std::time::Duration::from_secs(cfg.summary.deadline_seconds);
    let open = if cfg.summary.open {
        watch::Open::Asked
    } else {
        watch::Open::Offer
    };
    let seen = watch::watch(
        &items,
        worker,
        since,
        deadline,
        cfg.ui.motion() && ui::mode().unicode,
        open,
    );
    // After the terminal is restored; never on detach or a signal. A worker
    // lost on the way still leaves the notes it wrote.
    if seen.end != watch::End::Detached && seen.open == watch::Open::Asked && !signals::asked_to_stop() {
        let files: Vec<(&std::path::Path, &str)> = seen
            .landed
            .iter()
            .map(|&i| (items[i].file.as_path(), items[i].note.as_str()))
            .collect();
        for (note, e) in open_notes(&files) {
            say!(" {} harness: could not open {note}: {e}", ui::fail());
        }
    }
    Ok(())
}

/// What the card shows of a session.
fn facts(cfg: &Config, key: &str, ran: Option<std::time::Duration>) -> card::Facts {
    let n = store::read(&store::note_path(cfg, key)).ok();
    let get = |k: &str| n.as_ref().and_then(|n| n.get(k));
    let (agent, id) = store::split_key(key);
    // The title the note will have: the session's name unless the human's.
    let title = n.as_ref().and_then(|n| {
        let mut n = n.clone();
        let mut d = n.data()?;
        let name = store::session_name(&d, key);
        store::apply_title(&mut n, &mut d, key, name.as_deref(), None);
        n.get("title")
    });
    card::Facts {
        title: title.unwrap_or_else(|| store::placeholder_title(key)),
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
        note: crate::paths::abbrev(&store::note_path(cfg, key)),
        file: store::note_path(cfg, key),
    }
}

/// The system's opener: `open` on macOS, `xdg-open` elsewhere.
const OPENER: &str = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };

/// Opens notes with the system's default app, each by its absolute path,
/// and returns those that failed with why. One second for all of them: a
/// failure the opener reports later is not seen, and a signal stops what
/// has not started and silences the rest.
fn open_notes<'a>(files: &[(&std::path::Path, &'a str)]) -> Vec<(&'a str, String)> {
    let mut failed = Vec::new();
    let mut running = Vec::new();
    for (file, note) in files {
        if signals::asked_to_stop() {
            break;
        }
        let file = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
        match Command::new(OPENER)
            .arg(&file)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(c) => running.push((c, *note)),
            Err(e) => failed.push((*note, format!("{OPENER}: {e}"))),
        }
    }
    let start = std::time::Instant::now();
    while !running.is_empty() && start.elapsed() < std::time::Duration::from_secs(1) {
        running.retain_mut(|(c, note)| match c.try_wait() {
            Ok(None) => true,
            Ok(Some(s)) if s.success() => false,
            Ok(Some(s)) => {
                failed.push((*note, format!("{OPENER} exited with {}", s.code().unwrap_or(-1))));
                false
            }
            Err(e) => {
                failed.push((*note, format!("{OPENER}: {e}")));
                false
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if signals::asked_to_stop() {
        return Vec::new();
    }
    failed
}

/// The line prompt. `focus` and `draft`: what the card had chosen and typed
/// when it gave up, so falling back loses nothing.
fn ask_result(
    facts: &card::Facts,
    focus: Option<&str>,
    draft: Option<&str>,
) -> Result<Option<(String, Option<String>)>> {
    let current = focus.unwrap_or(&facts.current).to_owned();
    let title = ui::clean(&facts.title);
    let project = ui::clean(&facts.project);
    let mut err = std::io::stderr();
    let options: Vec<String> = store::RESULTS
        .iter()
        .map(|r| if *r == current { format!("[{r}]") } else { r.to_string() })
        .collect();
    loop {
        if signals::asked_to_stop() {
            return Ok(None);
        }
        write!(err, "\nharness · {title} · {project}\nResult {}: ", options.join(" / "))?;
        err.flush()?;
        let Some(line) = read_line()? else {
            if signals::asked_to_stop() {
                // Off the prompt's line, for whatever the shell prints next.
                let _ = writeln!(err);
            }
            return Ok(None);
        };
        let Some(result) = parse_result(&line, &current) else {
            writeln!(err, "Type s, f or w, or press Enter for {current}.")?;
            continue;
        };
        let mut why = None;
        if result == "failure" {
            match draft {
                Some("") => write!(err, "Why (optional, Enter leaves it empty): ")?,
                Some(d) => write!(err, "Why (optional, Enter keeps “{}”): ", ui::clean(d))?,
                None => write!(err, "Why (optional): ")?,
            }
            err.flush()?;
            why = read_line()?.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            // Asked to stop before the reason was given: nothing is saved.
            if signals::asked_to_stop() {
                let _ = writeln!(err);
                return Ok(None);
            }
            if why.is_none() {
                // The card's draft, an emptied one included.
                why = draft.map(|d| d.trim().to_string());
            }
        }
        return Ok(Some((result, why)));
    }
}

/// A line of the prompt; `None` at the end of input or when a signal asked
/// harness to stop.
fn read_line() -> Result<Option<String>> {
    Ok(signals::read_line()?)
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

    /// Drops what was typed but not read yet.
    fn flush_input(&self) {
        if self.0.is_some() {
            // SAFETY: tcflush on stdin, a terminal.
            unsafe { libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_after_the_agent_becomes_an_error() {
        let e = contained::<()>(|| panic!("the card broke")).unwrap_err();
        assert_eq!(e.to_string(), "harness panicked: the card broke");
        let e = contained::<()>(|| panic!("{} sessions", 2)).unwrap_err();
        assert_eq!(e.to_string(), "harness panicked: 2 sessions");
        assert_eq!(contained(|| Ok(7)).unwrap(), 7);
        assert!(contained::<()>(|| anyhow::bail!("plain")).is_err());
    }

    #[test]
    fn a_launch_without_a_session_says_why_in_order() {
        use init::Check::*;
        use init::Trust::*;
        use invocation::Kept;
        let e = |agent, kept, informational| Expect {
            agent,
            kept,
            informational,
            trust_bypassed: false,
        };
        let never = || -> init::Check { panic!("not asked") };
        let codex = e("codex", None, false);
        assert_eq!(no_session(&codex, true, never, || Untrusted), Some(NoSession::Off));
        let keyed = e("codex", Some(Kept::Key), false);
        assert_eq!(
            no_session(&keyed, false, never, || Untrusted),
            Some(NoSession::Kept(Kept::Key))
        );
        assert_eq!(
            no_session(&codex, false, || Missing, || Untrusted),
            Some(NoSession::Hooks(Missing))
        );
        assert_eq!(
            no_session(&codex, false, || Stale, || Untrusted),
            Some(NoSession::Hooks(Stale))
        );
        assert_eq!(
            no_session(&codex, false, || Installed, || Untrusted),
            Some(NoSession::Trust(Untrusted))
        );
        assert_eq!(
            no_session(&codex, false, || Installed, || Disabled),
            Some(NoSession::Trust(Disabled))
        );
        assert_eq!(
            no_session(&codex, false, || Installed, || Fine),
            None,
            "no turn, no session"
        );
        let bypass = Expect {
            trust_bypassed: true,
            ..e("codex", None, false)
        };
        assert_eq!(no_session(&bypass, false, || Installed, || Untrusted), None);
        assert_eq!(
            no_session(&bypass, false, || Installed, || Disabled),
            Some(NoSession::Trust(Disabled)),
            "the bypass does not turn a hook on"
        );
        let why = "harness could not read the arguments";
        let unknown = e("codex", Some(Kept::Unknown(why)), false);
        assert_eq!(
            no_session(&unknown, false, || Missing, || Fine),
            Some(NoSession::Hooks(Missing)),
            "a sure cause first"
        );
        assert_eq!(
            no_session(&unknown, false, || Installed, || Fine),
            Some(NoSession::Kept(Kept::Unknown(why)))
        );
        let claude = e("claude", None, false);
        assert_eq!(
            no_session(&claude, false, || Installed, || Untrusted),
            None,
            "trust is Codex's"
        );
        assert_eq!(
            no_session(&claude, false, || Missing, || Untrusted),
            Some(NoSession::Hooks(Missing))
        );
        let version = e("claude", None, true);
        assert_eq!(
            no_session(&version, true, || Missing, || Untrusted),
            None,
            "--version starts no session"
        );

        let l = no_session_line("claude", NoSession::Hooks(Missing));
        assert_eq!(
            l,
            "harness: no session linked to this launch of Claude Code: the hooks of Claude Code are not installed; run `harness hooks install`"
        );
        assert!(no_session_line("codex", NoSession::Kept(Kept::Key)).contains("`[codex] shared_server = true`"));
        assert!(no_session_line("codex", NoSession::Kept(Kept::Remote)).contains("`--remote`"));
        assert!(no_session_line("codex", NoSession::Trust(Untrusted)).ends_with("review them in `/hooks`"));
        assert!(no_session_line("codex", NoSession::Trust(Disabled)).ends_with("turn it on in `/hooks`"));
        assert!(no_session_line("codex", NoSession::Hooks(Stale)).contains("out of date"));
        assert!(
            no_session_line("codex", NoSession::Kept(Kept::Unknown("harness could not read `codex --help`"))).ends_with(
                "harness could not read `codex --help`, so harness added no `--no-daemon`; Codex may have run it in its shared server"
            )
        );
    }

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
