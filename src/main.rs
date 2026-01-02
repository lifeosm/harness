//! harness: a human marks Antigravity, Codex and Claude Code sessions, and every marked
//! session becomes a note in the Logbook.

mod agy;
mod card;
mod config;
mod context;
mod hook;
mod init;
mod invocation;
mod keys;
mod launcher;
mod note;
mod paths;
mod progress;
mod prompt;
mod provider;
mod report;
mod signals;
mod state;
mod store;
mod summary;
mod tag;
mod template;
#[cfg(test)]
mod testkit;
mod transcript;
mod ui;
mod watch;

use std::io::{IsTerminal, Read};
use std::process::ExitCode;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};

use config::Config;

#[derive(Parser)]
#[command(
    name = "harness",
    version,
    about = "Mark Antigravity, Codex and Claude Code sessions; keep them as notes in the Logbook"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Create the config and the Logbook, and install the hooks.
    Init {
        /// Accept the proposed project aliases without asking.
        #[arg(long)]
        yes: bool,
        /// Do not touch the settings of Antigravity, Codex and Claude Code.
        #[arg(long)]
        no_hooks: bool,
    },
    /// Run an agent as a tracked session and ask for the result after it exits.
    ///
    /// The options of harness go before the agent; everything after it goes
    /// to the agent as is. Antigravity CLI runs with `--no-server` to keep
    /// its hooks with this launch. An explicit `--server` opts out. An interactive Codex session runs with
    /// `--no-daemon`, outside Codex's shared background server, so that its
    /// hooks see the launch; `[codex] shared_server = true` keeps the server,
    /// and the session is not recorded.
    #[command(trailing_var_arg = true)]
    With {
        /// Return when the agent exits; the summary is written in the background.
        #[arg(long)]
        no_wait: bool,
        /// Run the agent without its safety checks: Antigravity and Claude Code with
        /// --dangerously-skip-permissions (no permission prompts), Codex with
        /// --dangerously-bypass-approvals-and-sandbox (no approvals and no
        /// sandbox). Only where something else contains the agent.
        #[arg(long)]
        yolo: bool,
        /// agy, codex or claude.
        #[arg(value_parser = ["agy", "codex", "claude"])]
        agent: String,
        /// Arguments for the agent, as is.
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Set the result of a session: success, failure or wip.
    Mark {
        #[arg(value_parser = ["success", "failure", "wip", "s", "f", "w"])]
        result: String,
        /// Session key, id or its prefix. Default: the current session.
        session: Option<String>,
        /// Why it failed, in one line.
        #[arg(long)]
        why: Option<String>,
    },
    /// List sessions still in progress.
    Wip,
    /// Set the tag of Claude sessions to their verdicts, as `claude --resume`
    /// shows it (#success). harness does it after the card; this is for
    /// sessions noted before. A tag of your own stays.
    Tag {
        /// Session keys, ids or prefixes.
        sessions: Vec<String>,
        /// Every Claude session with a note.
        #[arg(long)]
        all: bool,
        /// Show what would be written; write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Write the summary of marked sessions now.
    Summarize {
        /// Session keys, ids or prefixes.
        sessions: Vec<String>,
        /// Also every marked session whose summary is missing or failed.
        #[arg(long)]
        pending: bool,
        /// Redo a finished summary, even over sections edited by hand.
        #[arg(long)]
        force: bool,
        /// The worker's: each result goes to harness.log, stamped.
        #[arg(long, hide = true)]
        log: bool,
    },
    /// Check the config: the `[[projects]]` rules, and directories they name alike.
    Config {
        #[arg(value_parser = ["check"])]
        action: String,
    },
    /// Show, write or check the instructions of the summary in the Logbook.
    Prompt {
        /// show: the text that would be sent; init: write the built-in one,
        /// never over a file; check: every prompt file of the Logbook.
        #[arg(value_parser = ["show", "init", "check"])]
        action: String,
    },
    /// Entry point of the hooks; reads the event on stdin.
    #[command(hide = true)]
    Hook {
        #[arg(value_parser = ["agy", "codex", "claude"])]
        agent: String,
    },
    /// Install, remove or show the hooks in Antigravity, Codex and Claude Code.
    Hooks {
        #[arg(value_parser = ["install", "uninstall", "status"])]
        action: String,
    },
    /// Store an API key for the summary in the macOS keychain, or show which exist.
    Key {
        #[arg(value_parser = ["set", "status"])]
        action: String,
        #[arg(value_parser = ["openai", "anthropic"])]
        provider: Option<String>,
    },
}

/// `harness with [options] <agent> [args]`: the options of harness are read
/// before the agent only. A `--` after the agent makes clap take what
/// follows as the agent's, `--help` and `--no-wait` included; a `--` of the
/// user's own stays among them.
fn agent_args_as_is(mut argv: Vec<std::ffi::OsString>) -> Vec<std::ffi::OsString> {
    if argv.get(1).is_none_or(|a| a != "with") {
        return argv;
    }
    let agent = argv
        .iter()
        .skip(2)
        .position(|a| !a.to_string_lossy().starts_with('-'))
        .map(|i| i + 2);
    if let Some(i) = agent
        && matches!(argv[i].to_str(), Some("agy" | "claude" | "codex"))
        && i + 1 < argv.len()
        && !argv[2..i].iter().any(|a| a == "--")
    {
        argv.insert(i + 1, "--".into());
    }
    argv
}

fn main() -> ExitCode {
    let cli = Cli::parse_from(agent_args_as_is(std::env::args_os().collect()));
    if let Cmd::Hook { agent } = &cli.command {
        return ExitCode::from(hook::run(agent) as u8);
    }
    // A command that only prints ends quietly when its reader goes, as
    // `head` expects, instead of a panic. Not a hook (exit 0 always), not
    // `with` (the agent's exit code), not the worker, and not `key set`,
    // whose pipe to `security` must report an error, not end harness.
    let quiet_pipe = !matches!(cli.command, Cmd::With { .. } | Cmd::Summarize { log: true, .. })
        && !matches!(&cli.command, Cmd::Key { action, .. } if action == "set");
    if quiet_pipe {
        // SAFETY: restoring the default of one signal before any thread starts.
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    }
    match run(cli.command) {
        Ok(code) => ExitCode::from(code.clamp(0, 255) as u8),
        Err(e) => {
            eprintln!("harness: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// `harness tag`: one line per session; 1 when a session failed.
fn tag_cmd(cfg: &Config, sessions: &[String], all: bool, dry: bool) -> Result<i32> {
    if all == !sessions.is_empty() {
        bail!("name sessions or pass --all");
    }
    if !cfg.claude.tag {
        bail!("tagging is off: `[claude] tag = false` in the config");
    }
    let keys: Vec<String> = if all {
        store::list(cfg)
            .into_iter()
            .map(|(k, _)| k)
            .filter(|k| store::split_key(k).0 == "claude")
            .collect()
    } else {
        sessions.iter().map(|q| store::find(cfg, q)).collect::<Result<_>>()?
    };
    let mut code = 0;
    for key in keys {
        let line = match tag::sync_with(cfg, &key, false, dry) {
            Ok(tag::Done::Written(t)) if dry => format!("#{t}: would be written"),
            Ok(tag::Done::Written(t)) => format!("#{t}: written"),
            Ok(tag::Done::Same(t)) => format!("#{t}: already"),
            Ok(tag::Done::Kept { users, wanted }) => format!("#{users}: yours, stays (the verdict is {wanted})"),
            Ok(tag::Done::Live) => "a running Claude holds the session; not tagged".into(),
            Ok(tag::Done::Gone) => "the transcript is gone; skipped".into(),
            Ok(tag::Done::Skipped) => "not a Claude session with a note; skipped".into(),
            Err(e) => {
                code = 1;
                format!("{e:#}")
            }
        };
        println!("{key}: {line}");
    }
    Ok(code)
}

fn run(cmd: Cmd) -> Result<i32> {
    match cmd {
        Cmd::Init { yes, no_hooks } => init::run(yes, no_hooks)?,
        Cmd::With {
            no_wait,
            yolo,
            agent,
            args,
        } => return launcher::run(&agent, &args, no_wait, yolo),
        Cmd::Mark { result, session, why } => {
            let cfg = Config::load()?;
            let result = launcher::parse_result(&result, "wip").unwrap_or(result);
            let key = match session {
                Some(q) => store::find(&cfg, &q)?,
                None => current(&cfg)?,
            };
            tag::mark(&cfg, &key, &result, why.as_deref())?;
            println!("{key}: {result}");
            if result != "wip" {
                summary::spawn_background(std::slice::from_ref(&key));
            }
        }
        Cmd::Wip => wip(&Config::load()?),
        Cmd::Tag { sessions, all, dry_run } => return tag_cmd(&Config::load()?, &sessions, all, dry_run),
        Cmd::Summarize {
            sessions,
            pending,
            force,
            log,
        } => {
            let say = |line: String| {
                if log {
                    state::log(&format!("summarize {line}"));
                } else {
                    println!("{line}");
                }
            };
            return match summarize(&sessions, pending, force, &say) {
                // The worker's stderr is the log too, but unstamped.
                Err(e) if log => {
                    state::log(&format!("summarize: {e:#}"));
                    Ok(1)
                }
                r => r,
            };
        }
        Cmd::Prompt { action } => return prompt_cmd(&Config::load()?, &action),
        Cmd::Config { .. } => {
            let cfg = Config::load()?;
            let problems = cfg.check();
            for p in &problems {
                println!("{p}");
            }
            if problems.is_empty() {
                println!(
                    "ok: {} rules, {} aliases in {}",
                    cfg.projects.len(),
                    cfg.aliases.len(),
                    paths::abbrev(&paths::config_file())
                );
            }
            return Ok(!problems.is_empty() as i32);
        }
        Cmd::Hook { .. } => unreachable!(),
        Cmd::Hooks { action } => match action.as_str() {
            "install" => init::install()?,
            "uninstall" => init::uninstall()?,
            _ => init::status()?,
        },
        Cmd::Key { action, provider } => match (action.as_str(), provider) {
            ("set", Some(p)) => {
                let key = read_secret(&p)?;
                keys::set(&p, &key)?;
                println!("{p}: stored in the keychain, service {}", keys::SERVICE);
            }
            ("set", None) => bail!("name the provider: openai or anthropic"),
            _ => {
                for p in keys::PROVIDERS {
                    println!("{p}: {}", keys::source(p).unwrap_or("none"));
                }
            }
        },
    }
    Ok(0)
}

/// `harness summarize`: each session's result goes to `say`.
fn summarize(sessions: &[String], pending: bool, force: bool, say: &dyn Fn(String)) -> Result<i32> {
    let cfg = Config::load()?;
    let mut keys = Vec::new();
    for q in sessions {
        keys.push(store::find(&cfg, q)?);
    }
    if pending {
        for k in summary::pending(&cfg) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    if keys.is_empty() && !pending {
        bail!("name a session or pass --pending");
    }
    let mut failed = false;
    for k in keys {
        match summary::summarize(&cfg, &k, force) {
            Ok(m) => {
                failed |= m.starts_with("failed");
                say(format!("{k}: {m}"));
            }
            Err(e) => {
                failed = true;
                say(format!("{k}: {e:#}"));
            }
        }
    }
    Ok(failed as i32)
}

/// The session `harness mark` runs in: the launcher's, or the agent's.
fn current(cfg: &Config) -> Result<String> {
    let env = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
    if let Some(tok) = env("HARNESS_TOKEN")
        && let Some(root) = state::load_launch(&tok).and_then(|l| l.roots.last().cloned())
        && store::note_path(cfg, &root).exists()
    {
        return Ok(root);
    }
    let guesses = [
        env("HARNESS_PARENT"),
        env("ANTIGRAVITY_ROOT_CONVERSATION_ID")
            .or_else(|| env("ANTIGRAVITY_CONVERSATION_ID"))
            .map(|id| store::key("agy", &id)),
        env("CLAUDE_CODE_SESSION_ID").map(|id| store::key("claude", &id)),
        env("CODEX_THREAD_ID").map(|id| store::key("codex", &id)),
    ];
    for k in guesses.into_iter().flatten() {
        let root = state::root_of(&k).unwrap_or(k);
        if store::note_path(cfg, &root).exists() {
            return Ok(root);
        }
    }
    bail!("not inside a tracked session: name one, see `harness wip`")
}

fn wip(cfg: &Config) {
    let rows: Vec<_> = store::list(cfg)
        .into_iter()
        .filter(|(_, n)| n.get("result").as_deref().unwrap_or("wip") == "wip")
        .collect();
    if rows.is_empty() {
        println!("No sessions in progress.");
        return;
    }
    for (key, n) in rows {
        let d = n.data().unwrap_or_default();
        let started = d["started_at"].as_str().unwrap_or("").replace('T', " ");
        let started = started.get(..16).unwrap_or(&started).to_string();
        let asked = if d["marked_at"].is_null() { " " } else { "·" };
        let title = n.get("title").unwrap_or_default();
        let project = n.get("project").unwrap_or_default();
        let (agent, id) = store::split_key(&key);
        let short = format!("{agent}-{}", id.get(..8).unwrap_or(id));
        println!("{started}  {asked} {short:<15}  {project:<32}  {title}");
    }
}

fn prompt_cmd(cfg: &Config, action: &str) -> Result<i32> {
    let memory = cfg.memory_dir();
    let s = &cfg.summary;
    let headings = template::Template::load(&memory).headings;
    match action {
        "show" => {
            let p = prompt::load(&memory, &s.provider, &s.model(), &headings)?;
            println!("source    {}", p.source);
            println!("sha256    {}", p.sha256());
            println!("contract  {}", summary::CONTRACT);
            println!("for       {} {}\n", s.provider, s.model());
            println!("{}", p.text);
        }
        "init" => {
            let path = memory.join(prompt::DIR).join("Session summary.md");
            if path.exists() {
                println!("prompt   {} (kept)", paths::abbrev(&path));
            } else {
                paths::write_atomic(&path, prompt::BUILTIN)?;
                println!("prompt   {} (written)", paths::abbrev(&path));
            }
        }
        _ => {
            let mut failed = false;
            let dir = memory.join(prompt::DIR);
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    n.starts_with("Session summary") && n.ends_with(".md")
                })
                .collect();
            files.sort();
            for f in &files {
                let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
                match prompt::read_file(f).and_then(|t| prompt::fill(&t, &headings)) {
                    Ok(_) => println!("ok       {name}"),
                    Err(e) => {
                        failed = true;
                        println!("error    {name}: {e:#}");
                    }
                }
            }
            match prompt::load(&memory, &s.provider, &s.model(), &headings) {
                Ok(p) => println!("used     {} for {} {}", p.source, s.provider, s.model()),
                Err(e) => {
                    failed = true;
                    println!("error    {e:#}");
                }
            }
            return Ok(failed as i32);
        }
    }
    Ok(0)
}

fn read_secret(provider: &str) -> Result<String> {
    let mut s = String::new();
    if std::io::stdin().is_terminal() {
        eprint!("{provider} API key: ");
        let fd = libc::STDIN_FILENO;
        // SAFETY: plain termios calls on stdin to turn echo off and back on.
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        let saved = unsafe { libc::tcgetattr(fd, &mut t) } == 0;
        let orig = t;
        if saved {
            t.c_lflag &= !libc::ECHO;
            unsafe { libc::tcsetattr(fd, libc::TCSANOW, &t) };
        }
        let r = std::io::stdin().read_line(&mut s);
        if saved {
            unsafe { libc::tcsetattr(fd, libc::TCSANOW, &orig) };
        }
        eprintln!();
        r?;
    } else {
        std::io::stdin().read_to_string(&mut s)?;
    }
    Ok(s.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(argv: &str) -> std::result::Result<(bool, bool, String, Vec<String>), clap::Error> {
        let argv: Vec<std::ffi::OsString> = argv.split_whitespace().map(Into::into).collect();
        match Cli::try_parse_from(agent_args_as_is(argv))?.command {
            Cmd::With {
                no_wait,
                yolo,
                agent,
                args,
            } => Ok((no_wait, yolo, agent, args)),
            _ => panic!("not with"),
        }
    }

    #[test]
    fn the_options_of_harness_with_go_before_the_agent_only() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            with("harness with codex").unwrap(),
            (false, false, "codex".into(), vec![])
        );
        assert_eq!(
            with("harness with --no-wait --yolo claude -c").unwrap(),
            (true, true, "claude".into(), s(&["-c"]))
        );
        assert_eq!(
            with("harness with codex --help").unwrap(),
            (false, false, "codex".into(), s(&["--help"])),
            "the agent's help, not harness's"
        );
        assert_eq!(
            with("harness with codex --no-wait --yolo resume").unwrap(),
            (false, false, "codex".into(), s(&["--no-wait", "--yolo", "resume"]))
        );
        assert_eq!(
            with("harness with codex -- exec").unwrap().3,
            s(&["--", "exec"]),
            "the user's -- reaches the agent"
        );
        assert_eq!(with("harness with claude -p -- -x").unwrap().3, s(&["-p", "--", "-x"]));
        assert_eq!(
            with("harness with -- codex --help").unwrap().3,
            s(&["--help"]),
            "a -- before the agent ends harness's options already"
        );
        assert_eq!(with("harness with --yolo -- codex -- x").unwrap().3, s(&["--", "x"]));
        let help = with("harness with --help").unwrap_err();
        assert_eq!(help.kind(), clap::error::ErrorKind::DisplayHelp);
        assert!(help.to_string().contains("--yolo"));
        assert!(with("harness with gemini --help").is_err());
        assert!(with("harness with").is_err());
    }
}
