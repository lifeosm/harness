//! What `harness with` adds: `--no-server` for agy, `--no-daemon` for an
//! interactive Codex session, so that its hooks run in the TUI's own process
//! and see the launch, and the agent's own flag for `--yolo`.
//!
//! The rule is an allowlist read from one `codex --help` of the binary that
//! will run: harness never reimplements Codex's command line, and when it
//! cannot tell, it adds nothing. See docs/specs/20261130-codex-shared-server.md.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

/// Codex: skip approvals and the sandbox. `--yolo` is its hidden alias.
pub const CODEX_YOLO: &str = "--dangerously-bypass-approvals-and-sandbox";
/// Claude Code and Antigravity CLI: skip permission prompts.
pub const SKIP_PERMISSIONS: &str = "--dangerously-skip-permissions";
/// Run the session in the TUI's process, not in the shared server.
pub const NO_DAEMON: &str = "--no-daemon";

/// Subcommands and aliases of Codex 0.172.0 that its help does not list.
const HIDDEN: [&str; 5] = [
    "tcp-tunnel",
    "git-credential",
    "execpolicy",
    "responses-api-proxy",
    "cloud-tasks",
];
/// Root flags of Codex 0.172.0 that its help does not list: the aliases of
/// `--dangerously-bypass-approvals-and-sandbox` and `--approve-for-me`.
const HIDDEN_FLAGS: [&str; 2] = ["--yolo", "--not-so-yolo"];
/// Subcommands that run an interactive session and take the root flag.
const INTERACTIVE: [&str; 2] = ["resume", "fork"];
/// Subcommands that run a session without the TUI.
const RUNS: [&str; 3] = ["exec", "e", "review"];
/// How long the help may take: it answers in milliseconds.
const PROBE: Duration = Duration::from_secs(1);

/// Commands and known options from the installed agent’s help.
#[derive(Debug, Default)]
pub struct Help {
    /// Subcommands and their visible aliases, the hidden ones included.
    commands: BTreeSet<String>,
    /// `-m`, `--model`, …: whether each takes a value.
    options: BTreeMap<String, Arity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arity {
    Flag,
    One,
    /// `<FILE>...`: one or more values.
    Many,
    /// `[<VALUE>]`: a value or none.
    Optional,
}

impl Help {
    /// `None` for a text that does not look like Codex's help.
    pub fn parse(text: &str) -> Option<Help> {
        let mut help = Help::default();
        let mut section = "";
        let mut command: Option<String> = None;
        for line in text.lines() {
            if !line.starts_with(' ') && line.ends_with(':') {
                section = line.trim_end_matches(':');
                command = None;
                continue;
            }
            let body = line.trim_start();
            let indent = line.len() - body.len();
            match section {
                "Commands" if !body.is_empty() => {
                    if indent == 2 {
                        let name = body.split_whitespace().next().unwrap_or_default().to_string();
                        help.commands.insert(name.clone());
                        command = Some(name);
                    }
                    if command.is_some()
                        && let Some(rest) = body.split("[aliases: ").nth(1)
                    {
                        for a in rest.trim_end_matches(']').split(',') {
                            help.commands.insert(a.trim().to_string());
                        }
                    }
                }
                "Options" if body.starts_with('-') && indent <= 6 => {
                    // `-c, --config <key=value>`, then the description after
                    // two spaces or on the next lines.
                    let spec = body.split("  ").next().unwrap_or_default();
                    let arity = if spec.contains("[<") {
                        Arity::Optional
                    } else if spec.contains(">...") {
                        Arity::Many
                    } else if spec.contains('<') {
                        Arity::One
                    } else {
                        Arity::Flag
                    };
                    for name in spec.split(", ") {
                        let name = name.split([' ', '=']).next().unwrap_or_default();
                        if name.starts_with('-') {
                            help.options.insert(name.to_string(), arity);
                        }
                    }
                }
                _ => {}
            }
        }
        if help.commands.is_empty() || !help.options.contains_key("--help") {
            return None;
        }
        help.commands.extend(HIDDEN.iter().map(|s| s.to_string()));
        for f in HIDDEN_FLAGS {
            help.options.entry(f.to_string()).or_insert(Arity::Flag);
        }
        help.commands.insert("help".into());
        Some(help)
    }

    /// A subcommand other than `resume` and `fork`: an operand equal to it
    /// could be read either way, and only one of the ways is interactive.
    fn names_other(&self, word: &str) -> bool {
        self.commands.contains(word) && !INTERACTIVE.contains(&word)
    }

    fn has_no_daemon(&self) -> bool {
        self.options.contains_key(NO_DAEMON)
    }
}

/// Metadata comes from other worktrees. Resolve the CLI only on absolute
/// PATH entries before changing directories, including for the help probe.
pub fn local_command(agent: &str, dir: &std::path::Path) -> std::io::Result<Command> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let bin = std::env::split_paths(&path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(agent))
        .find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, format!("No {agent} on absolute PATH")))?;
    let mut cmd = Command::new(bin);
    cmd.current_dir(dir);
    Ok(cmd)
}

/// One bounded help probe. Antigravity writes its help to stderr.
#[cfg(test)]
fn probe(bin: &str) -> Result<Help, &'static str> {
    probe_with(bin, Command::new(bin))
}

pub fn probe_with(bin: &str, mut program: Command) -> Result<Help, &'static str> {
    // Allow a cold agy startup without changing the Codex launch budget.
    let (limit, timeout) = if bin == "agy" {
        (Duration::from_secs(3), "`agy --help` timed out after 3s")
    } else {
        (PROBE, "`codex --help` timed out after 1s")
    };
    let io_error = "could not read CLI help";
    let (mut out, writer) = std::io::pipe().map_err(|_| io_error)?;
    let mut child = program
        .arg("--help")
        .stdin(Stdio::null())
        .env_remove("HARNESS_TOKEN")
        .stderr(if bin == "agy" {
            writer.try_clone().map_err(|_| io_error)?.into()
        } else {
            Stdio::null()
        })
        .stdout(writer)
        .spawn()
        .map_err(|_| "could not start the CLI for --help")?;
    drop(program); // Close our copies of the pipe writers before reading to EOF.
    // One bound for the exit and the output: a wrapper that leaves a child
    // holding the pipe must not hold the launch.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut s = String::new();
        let result = (&mut out).take(1 << 20).read_to_string(&mut s);
        let _ = tx.send(result.map(|_| s));
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break,
            Ok(Some(_)) => return Err("the --help command exited unsuccessfully"),
            Err(_) => return Err("could not wait for CLI --help"),
            Ok(None) if start.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(timeout);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    let text = rx
        .recv_timeout(limit.saturating_sub(start.elapsed()))
        .map_err(|err| match err {
            RecvTimeoutError::Timeout => timeout,
            RecvTimeoutError::Disconnected => io_error,
        })?
        .map_err(|_| io_error)?;
    if bin == "agy" {
        agy_help(&text).ok_or("unrecognized `agy --help` output")
    } else {
        Help::parse(&text).ok_or("unrecognized `codex --help` output")
    }
}

// agy 1.6.5 lists the flags without their arities. Read capabilities
// from the installed binary and only walk options whose arity we know.
pub fn agy_operand(name: &str) -> bool {
    matches!(
        name,
        "--add-dir"
            | "--agent"
            | "--conversation"
            | "--effort"
            | "-i"
            | "--input-format"
            | "--json-schema"
            | "--log-file"
            | "--mode"
            | "--model"
            | "--output-format"
            | "-p"
            | "--print"
            | "--print-timeout"
            | "--project"
            | "--prompt"
            | "--prompt-interactive"
            | "-r"
            | "--resume"
            | "--settings"
            | "--hub-port"
    )
}

fn agy_help(text: &str) -> Option<Help> {
    let (flags, commands) = text.split_once("Available subcommands:")?;
    let mut help = Help::default();
    for name in flags.lines().filter_map(|l| l.split_whitespace().next()) {
        let arity = match name {
            _ if agy_operand(name) => Arity::One,
            "-c"
            | "--continue"
            | SKIP_PERMISSIONS
            | "--disable-slash-commands"
            | "--new-project"
            | "--no-server"
            | "--server"
            | "--remote-agent"
            | "--remote-control"
            | "--sandbox"
            | "--hub" => Arity::Flag,
            _ => continue,
        };
        help.options.insert(name.into(), arity);
    }
    help.commands.extend(
        commands
            .lines()
            .filter_map(|l| l.split_whitespace().next().map(String::from)),
    );
    Some(help)
}

fn agy_plan(args: &[String], yolo: bool, probe: Result<Help, &'static str>) -> Plan {
    const NO_SERVER_MISSING: &str = "`agy --help` does not list --no-server";
    let (help, reason) = match probe {
        Ok(help) => (Some(help), "unrecognized or incomplete agy arguments"),
        Err(reason) => (None, reason),
    };
    let mut plan = Plan {
        args: args.to_vec(),
        kept: None,
        informational: false,
        yolo_left_out: None,
    };
    let mut embedded = false;
    let mut permissions = None;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word == "--" {
            break;
        }
        if matches!(word.as_str(), "-h" | "--help" | "-v" | "--version" | "help") {
            plan.informational = true;
            plan.kept = None;
            return plan;
        }
        if help.as_ref().is_some_and(|h| h.commands.contains(word)) {
            plan.informational = true;
            plan.kept = None;
            if !informational(args, &["--help", "-h", "--version"]) {
                plan.yolo_left_out = yolo.then_some("this agy command does not start a tracked session");
                if word == "agentview" {
                    plan.informational = false;
                    plan.kept = Some(Kept::Agy(
                        "Agent View manages multiple conversations; start `harness with agy` to track one",
                    ));
                }
            }
            return plan;
        }
        let (name, value) = word
            .split_once('=')
            .map_or((word.as_str(), None), |(n, v)| (n, Some(v)));
        match help.as_ref().and_then(|h| h.options.get(name)) {
            Some(Arity::One) => {
                if value.is_none() && words.next().is_none() {
                    return plan.unlinked(yolo, reason);
                }
                continue;
            }
            Some(Arity::Flag) => {}
            None if name == "--no-server" && help.is_some() => return plan.unlinked(yolo, NO_SERVER_MISSING),
            _ => return plan.unlinked(yolo, reason),
        }
        // agy uses Go's strconv.ParseBool. A false --no-server must
        // never be mistaken for permission to pass the token.
        let on = match value {
            None | Some("1" | "t" | "T" | "true" | "TRUE" | "True") => true,
            Some("0" | "f" | "F" | "false" | "FALSE" | "False") => false,
            _ => return plan.unlinked(yolo, reason),
        };
        match name {
            "--server" if on => {
                plan.kept = Some(Kept::Agy(
                    "shared server requested; omit `--server` to track a local session",
                ))
            }
            "--no-server" if !on => {
                plan.kept = Some(Kept::Agy(
                    "embedded server disabled; omit the server option to track a local session",
                ))
            }
            "--no-server" => embedded = true,
            "--hub" | "--remote-agent" | "--remote-control" if on => {
                plan.kept = Some(Kept::Agy("harness tracks local CLI sessions only"))
            }
            SKIP_PERMISSIONS => permissions = Some(on),
            _ => {}
        }
    }
    if plan.kept.is_some() {
        plan.yolo_left_out = yolo.then_some("harness could not isolate this session");
        return plan;
    }
    let Some(help) = help else {
        return plan.unlinked(yolo, reason);
    };
    if !embedded {
        if !help.options.contains_key("--no-server") {
            return plan.unlinked(yolo, NO_SERVER_MISSING);
        }
        plan.args.insert(0, "--no-server".into());
    }
    if yolo && permissions == Some(false) {
        plan.yolo_left_out = Some("the agent arguments explicitly keep permission checks");
    } else if yolo && permissions.is_none() {
        if help.options.contains_key(SKIP_PERMISSIONS) {
            plan.args.insert(0, SKIP_PERMISSIONS.into());
        } else {
            plan.yolo_left_out = Some("this agy has no permission bypass flag");
        }
    }
    plan
}

/// How Codex reads an invocation, as far as harness can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// The TUI: no subcommand, a prompt, `resume` or `fork`.
    Interactive,
    /// A subcommand that runs a session without the TUI: `exec`, `review`.
    Run,
    /// Another subcommand.
    Other,
    /// `--help` or `--version`: no session.
    Informational,
    /// An option harness does not know, or an operand equal to a
    /// subcommand's name: nothing is added.
    Ambiguous,
}

/// The arguments before `--`, where options are.
pub fn before_dashes(args: &[String]) -> &[String] {
    let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
    &args[..end]
}

fn informational(args: &[String], flags: &[&str]) -> bool {
    before_dashes(args).iter().any(|a| flags.contains(&a.as_str()))
}

/// Walks the root options of `args`. A positional after the prompt names a
/// subcommand (`codex hi exec` runs `exec`) or is an error: ambiguous.
pub fn codex_form(args: &[String], help: &Help) -> Form {
    if informational(args, &["-h", "--help", "-V", "--version"]) {
        return Form::Informational;
    }
    let operand = |v: Option<&String>| match v {
        Some(v) if !help.names_other(v) => Ok(()),
        _ => Err(Form::Ambiguous),
    };
    let mut prompt = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            // What follows is the prompt.
            return Form::Interactive;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (long, None),
            };
            match (help.options.get(&format!("--{name}")), inline) {
                (Some(Arity::Flag), None) => {}
                (Some(Arity::One | Arity::Many | Arity::Optional), Some(_)) => {}
                (Some(Arity::One), None) => {
                    if let Err(f) = operand(args.get(i + 1)) {
                        return f;
                    }
                    i += 1;
                }
                (Some(Arity::Many), None) => match many(args, i + 1, help) {
                    Ok(n) => i = n - 1,
                    Err(f) => return f,
                },
                _ => return Form::Ambiguous,
            }
        } else if a.len() > 1 && a.starts_with('-') {
            // `-m`, `-mo3`, `-c x=y`, or a cluster of flags.
            let chars: Vec<char> = a[1..].chars().collect();
            for (k, c) in chars.iter().enumerate() {
                match help.options.get(&format!("-{c}")) {
                    Some(Arity::Flag) => continue,
                    Some(Arity::One) if k + 1 < chars.len() => break,
                    Some(Arity::One) => {
                        if let Err(f) = operand(args.get(i + 1)) {
                            return f;
                        }
                        i += 1;
                    }
                    Some(Arity::Many) if k + 1 == chars.len() => match many(args, i + 1, help) {
                        Ok(n) => i = n - 1,
                        Err(f) => return f,
                    },
                    _ => return Form::Ambiguous,
                }
                break;
            }
        } else if prompt {
            return Form::Ambiguous;
        } else if INTERACTIVE.contains(&a.as_str()) {
            return Form::Interactive;
        } else if RUNS.contains(&a.as_str()) {
            return Form::Run;
        } else if help.commands.contains(a) {
            return Form::Other;
        } else {
            // A prompt; options may follow it.
            prompt = true;
        }
        i += 1;
    }
    Form::Interactive
}

/// The values of an option that takes several: every argument up to the
/// next option. Returns the index after them.
fn many(args: &[String], from: usize, help: &Help) -> Result<usize, Form> {
    let mut j = from;
    while j < args.len() && !args[j].starts_with('-') {
        if help.names_other(&args[j]) {
            return Err(Form::Ambiguous);
        }
        j += 1;
    }
    if j == from {
        return Err(Form::Ambiguous);
    }
    Ok(j)
}

/// Why a Codex session may run in a server whose hooks cannot see the
/// launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// `[codex] shared_server = true`.
    Key,
    /// `--remote` or `--remote=…`.
    Remote,
    Agy(&'static str),
    /// harness could not add `--no-daemon`, for the reason given.
    Unknown(&'static str),
}

/// Whether Codex would run this invocation in its shared server, as
/// `tui/src/daemon_startup.rs` (`exclusion`) decides in 0.172.0: not with
/// `--oss`, `--profile`, `--strict-config`, `--dangerously-bypass-hook-trust`,
/// `--search`, `--approve-for-me` (`--not-so-yolo`), `CODEX_EXEC_SERVER_URL`,
/// or a `-c` other than a boolean `features.<name>` or
/// `tui.fullscreen_transcript`, or a `features` or `tui` table.
fn uses_server(args: &[String], exec_server: bool) -> bool {
    if exec_server {
        return false;
    }
    let before = before_dashes(args);
    let compatible = |kv: &str| {
        let Some((k, v)) = kv.split_once('=') else {
            return false;
        };
        // Codex trims the key and reads `use_legacy_landlock` as a feature,
        // as `config_override.rs` does.
        let k = match k.trim() {
            "use_legacy_landlock" => "features.use_legacy_landlock",
            k => k,
        };
        // The value as TOML, as Codex parses it; `config_exclusion` keeps
        // booleans of `features.<name>`, `tui.fullscreen_transcript` and
        // `suppress_unstable_features_warning`, a non-empty `features` table
        // of booleans, and a `tui` table of `fullscreen_transcript` alone.
        let Ok(t) = toml::from_str::<toml::Table>(&format!("v = {}", v.trim())) else {
            return false;
        };
        let v = &t["v"];
        match k {
            "suppress_unstable_features_warning" | "tui.fullscreen_transcript" => v.is_bool(),
            "tui" => v
                .as_table()
                .is_some_and(|t| t.len() == 1 && t.get("fullscreen_transcript").is_some_and(toml::Value::is_bool)),
            "features" => v
                .as_table()
                .is_some_and(|t| !t.is_empty() && t.values().all(toml::Value::is_bool)),
            _ => {
                k.strip_prefix("features.")
                    .is_some_and(|n| !n.is_empty() && !n.contains('.'))
                    && v.is_bool()
            }
        }
    };
    let mut i = 0;
    while i < before.len() {
        let a = before[i].as_str();
        let excluded = match a {
            "--oss"
            | "--profile"
            | "-p"
            | "--strict-config"
            | "--dangerously-bypass-hook-trust"
            | "--search"
            | "--approve-for-me"
            | "--not-so-yolo" => true,
            "-c" | "--config" => {
                i += 1;
                !before.get(i).is_some_and(|kv| compatible(kv))
            }
            _ if a.starts_with("--profile=") || (a.starts_with("-p") && a.len() > 2 && !a.starts_with("--")) => true,
            _ if a.starts_with("--config=") => !compatible(&a["--config=".len()..]),
            // `-cKEY=V` or `-c=KEY=V`: clap takes the `=` after a short option.
            _ if a.starts_with("-c") && !a.starts_with("--") && a.len() > 2 => {
                !compatible(a[2..].strip_prefix('=').unwrap_or(&a[2..]))
            }
            _ => false,
        };
        if excluded {
            return false;
        }
        i += 1;
    }
    true
}

/// The arguments the agent gets, and what harness knows of the launch.
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub args: Vec<String>,
    /// Codex, an interactive form or one harness could not read: why a
    /// server may run the session where its hooks cannot see the launch.
    pub kept: Option<Kept>,
    /// `--help` or `--version`: no session is expected.
    pub informational: bool,
    /// Why `--yolo` was asked for and not added.
    pub yolo_left_out: Option<&'static str>,
}

impl Plan {
    fn unlinked(mut self, yolo: bool, reason: &'static str) -> Self {
        self.kept = Some(Kept::Agy(reason));
        self.yolo_left_out = yolo.then_some(reason);
        self
    }
}

/// The plan for `harness with [--yolo] <agent> <args>`.
pub fn plan(
    agent: &str,
    args: &[String],
    yolo: bool,
    shared_server: bool,
    help: impl FnOnce() -> Result<Help, &'static str>,
) -> Plan {
    let before = before_dashes(args);
    let has = |names: &[&str]| before.iter().any(|a| names.contains(&a.as_str()));
    let mut add: Vec<&str> = Vec::new();
    if agent == "agy" {
        return agy_plan(args, yolo, help());
    }
    if agent != "codex" {
        let info =
            informational(args, &["-h", "--help", "-v", "--version"]) || before.first().is_some_and(|a| a == "help");
        if yolo && !info && !has(&[SKIP_PERMISSIONS]) {
            add.push(SKIP_PERMISSIONS);
        }
        return Plan {
            args: add.iter().map(|s| s.to_string()).chain(args.iter().cloned()).collect(),
            kept: None,
            informational: info,
            yolo_left_out: None,
        };
    }
    let remote = before.iter().any(|a| a == "--remote" || a.starts_with("--remote="));
    let help = help().ok();
    let form = help.as_ref().map(|h| codex_form(args, h));
    let informational = form == Some(Form::Informational) || informational(args, &["-h", "--help", "-V", "--version"]);
    // The TUI, or what harness cannot tell from it.
    let maybe_tui = matches!(form, None | Some(Form::Interactive | Form::Ambiguous)) && !informational;
    let mut kept = None;
    // The subcommand, as the walk found it.
    let named = help
        .as_ref()
        .and_then(|h| before.iter().find(|a| h.commands.contains(a.as_str())))
        .map(String::as_str);
    // `exec --remote` and `agents --remote` run sessions on that server;
    // `review` refuses `--remote` (`cli/src/main.rs`, the dispatch).
    let remote_runs = remote
        && match form {
            Some(Form::Run) => named != Some("review"),
            Some(Form::Other) => named == Some("agents"),
            _ => false,
        };
    if remote_runs {
        kept = Some(Kept::Remote);
    } else if maybe_tui && !has(&[NO_DAEMON]) {
        let can_add = form == Some(Form::Interactive) && help.as_ref().is_some_and(Help::has_no_daemon);
        if remote {
            kept = Some(Kept::Remote);
        } else if can_add && !shared_server {
            add.push(NO_DAEMON);
        } else if !uses_server(args, !cfg!(test) && std::env::var_os("CODEX_EXEC_SERVER_URL").is_some()) {
            // Codex runs it in its own process anyway.
        } else if shared_server && form == Some(Form::Interactive) {
            kept = Some(Kept::Key);
        } else {
            // What harness could not read is named last, after the hooks.
            kept = Some(Kept::Unknown(match form {
                _ if shared_server => "`[codex] shared_server = true` keeps the server",
                None => "harness could not read `codex --help`",
                Some(Form::Ambiguous) => "harness could not read the arguments",
                _ => "this Codex has no `--no-daemon`",
            }));
        }
    }
    // Codex refuses the flag with an approval choice of the user's own
    // (`conflicts_with` in `tui/src/cli.rs`, `shared_options.rs`), and a
    // command that runs no session has no use for it (`queue` refuses it).
    let approvals = before.iter().any(|a| {
        matches!(
            a.as_str(),
            "-a" | "--ask-for-approval" | "--approve-for-me" | "--not-so-yolo"
        ) || a.starts_with("--ask-for-approval=")
            || (a.starts_with("-a") && !a.starts_with("--"))
    });
    let mut yolo_left_out = None;
    if yolo && !has(&[CODEX_YOLO, "--yolo"]) && !informational {
        yolo_left_out = match form {
            _ if approvals => Some("the arguments choose the approvals"),
            // `exec --remote` refuses it; the server configures the agent.
            _ if remote => Some("with `--remote` the server configures the agent"),
            Some(Form::Interactive | Form::Run) => None,
            Some(Form::Other) => Some("this Codex command runs no session"),
            _ => Some("harness could not tell which Codex command this is"),
        };
        if yolo_left_out.is_none() {
            add.push(CODEX_YOLO);
        }
    }
    Plan {
        args: add.iter().map(|s| s.to_string()).chain(args.iter().cloned()).collect(),
        kept,
        informational,
        yolo_left_out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP: &str = include_str!("../tests/fixtures/codex-0.172.0-help.txt");

    fn help() -> Result<Help, &'static str> {
        Help::parse(HELP).ok_or("invalid fixture")
    }

    fn v(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    fn codex(args: &[String]) -> Vec<String> {
        plan("codex", args, false, false, help).args
    }

    fn added(args: &str) -> bool {
        let a = v(args);
        codex(&a).first().map(String::as_str) == Some(NO_DAEMON) && codex(&a)[1..] == a[..]
    }

    fn same(args: &str) -> bool {
        let a = v(args);
        codex(&a) == a
    }

    #[test]
    fn the_help_of_0_172_reads() {
        let h = help().unwrap();
        for c in [
            "exec",
            "e",
            "a",
            "resume",
            "fork",
            "queue",
            "remote-control",
            "agents",
            "help",
            "tcp-tunnel",
        ] {
            assert!(h.commands.contains(c), "{c}");
        }
        assert_eq!(h.options["-m"], Arity::One);
        assert_eq!(h.options["--config"], Arity::One);
        assert_eq!(h.options["-i"], Arity::Many);
        assert_eq!(h.options["--no-daemon"], Arity::Flag);
        assert_eq!(h.options["--search"], Arity::Flag);
        assert!(h.has_no_daemon());
        assert!(Help::parse("").is_none());
        assert!(Help::parse("zsh: command not found: codex").is_none());
    }

    #[test]
    fn interactive_forms_take_no_daemon_first() {
        assert!(added(""));
        assert!(added("resume 01a2"));
        assert!(added("resume --last"));
        assert!(added("fork --last"));
        assert!(added("-m resume"), "either reading is interactive");
        assert!(added("-m gpt-6 resume"));
        assert!(added("-c model=\"o3\" -s read-only"));
        assert!(added("--model=gpt-6 resume"));
        assert!(added("-mgpt-6"));
        assert!(added("-i a.png b.png"));
        assert!(added("--search --no-alt-screen"));
        assert!(added("--yolo"), "a hidden alias harness knows");
        assert!(added("--not-so-yolo resume --last"));
        let prompt = vec!["fix the exec path".to_string()];
        assert_eq!(codex(&prompt), [NO_DAEMON, "fix the exec path"]);
        let dashes = v("-- exec");
        assert_eq!(codex(&dashes), [NO_DAEMON, "--", "exec"], "a prompt after --");
    }

    #[test]
    fn everything_else_goes_as_given() {
        for s in [
            "exec fix",
            "e fix",
            "review",
            "queue hi",
            "remote-control",
            "archive 01a2",
            "agents",
            "mcp list",
            "help",
            "tcp-tunnel",
            "cloud-tasks",
            "--no-daemon",
            "--no-daemon resume 01a2",
            "resume --no-daemon 01a2",
            "--remote unix://",
            "--remote=unix://",
            "--remote unix:// resume 01a2",
            "resume --remote unix:// 01a2",
            "resume --remote=ws://h:1 01a2",
            "-C exec",
            "-m exec",
            "-i a.png exec",
            "-i",
            "--unknown-flag",
            "-Z",
            "--search=yes",
            "--help",
            "resume --help",
            "-V",
            "placeholder remote-control pair",
            "hi exec",
            "hi resume",
            "-m gpt hi -s read-only queue x",
        ] {
            assert!(same(s), "{s}: {:?}", codex(&v(s)));
        }
        // `--remote` after `--` is a prompt.
        assert!(added("-- --remote unix://"));
        assert!(added("hi -m gpt-6 --search"), "options after the prompt");
    }

    #[test]
    fn a_help_without_the_flag_or_none_adds_nothing_and_says_so() {
        let old = HELP.replace("--no-daemon", "--something-else");
        let p = plan("codex", &v("resume 01a2"), false, false, || {
            Help::parse(&old).ok_or("invalid fixture")
        });
        assert_eq!(p.args, v("resume 01a2"));
        assert_eq!(p.kept, Some(Kept::Unknown("this Codex has no `--no-daemon`")));
        let p = plan("codex", &[], false, false, || Err("no help"));
        assert!(p.args.is_empty());
        assert_eq!(p.kept, Some(Kept::Unknown("harness could not read `codex --help`")));
        let p = plan("codex", &v("--brand-new-flag"), false, false, help);
        assert_eq!(p.kept, Some(Kept::Unknown("harness could not read the arguments")));
        let p = plan("codex", &v("--brand-new-flag --oss"), false, false, help);
        assert_eq!(p.kept, None, "--oss keeps it off the server anyway");
        assert_eq!(
            plan("codex", &v("exec x"), false, false, || Err("no help")).kept,
            Some(Kept::Unknown("harness could not read `codex --help`"))
        );
        assert_eq!(plan("codex", &v("exec x"), false, false, help).kept, None, "not a TUI");
        assert_eq!(
            plan("codex", &v("--version"), false, false, || Err("no help")).kept,
            None
        );
    }

    #[test]
    fn the_key_and_remote_keep_the_server_and_say_so() {
        let p = plan("codex", &[], false, true, help);
        assert!(p.args.is_empty());
        assert_eq!(p.kept, Some(Kept::Key));
        for own in [
            "--oss",
            "-p work",
            "--profile=work",
            "--strict-config",
            "--search",
            "--dangerously-bypass-hook-trust",
            "-c model=o3",
            "--config=model=o3",
            "-c tui={notifications=false}",
            "-c features={foo=1}",
            "-c features={}",
            "-c features.foo=yes",
        ] {
            let p = plan("codex", &v(own), false, true, help);
            assert_eq!(p.kept, None, "{own}: Codex runs it in its own process");
            assert_eq!(p.args, v(own), "{own}: the key adds nothing");
        }
        for shared in [
            "-c features.foo=true",
            "--enable foo",
            "-c tui.fullscreen_transcript=false",
            "-c features={foo=true}",
            "-c tui={fullscreen_transcript=true}",
        ] {
            assert_eq!(
                plan("codex", &v(shared), false, true, help).kept,
                Some(Kept::Key),
                "{shared}"
            );
        }
        assert!(!uses_server(&[], true), "CODEX_EXEC_SERVER_URL picks another executor");
        assert!(uses_server(&[], false));
        for own in ["--approve-for-me", "--not-so-yolo"] {
            assert_eq!(
                plan("codex", &v(own), false, true, help).kept,
                None,
                "{own} runs in process"
            );
        }
        let p = plan("codex", &v("-C exec e fix"), false, true, help);
        assert_eq!(
            p.kept,
            Some(Kept::Unknown("`[codex] shared_server = true` keeps the server")),
            "ambiguous: named after the hooks"
        );
        for spelled in [
            "-c=tui.fullscreen_transcript=true",
            "-ctui.fullscreen_transcript=true",
            "-c use_legacy_landlock=true",
        ] {
            assert_eq!(
                plan("codex", &v(spelled), false, true, help).kept,
                Some(Kept::Key),
                "{spelled}"
            );
        }
        let quoted = vec!["-c".to_string(), "tui.fullscreen_transcript = true".to_string()];
        assert_eq!(
            plan("codex", &quoted, false, true, help).kept,
            Some(Kept::Key),
            "a key with spaces"
        );
        let p = plan("codex", &v("-- --oss"), false, true, help);
        assert_eq!(p.kept, Some(Kept::Key), "after -- it is a prompt");
        let p = plan("codex", &v("--remote unix://"), false, false, help);
        assert_eq!(p.kept, Some(Kept::Remote));
        let p = plan("codex", &v("exec x"), false, true, help);
        assert_eq!(p.kept, None, "only interactive forms");
        let p = plan("codex", &v("--no-daemon"), false, true, help);
        assert_eq!(p.kept, None, "the user's own flag wins over the key");
    }

    #[test]
    fn yolo_adds_the_documented_flag_once() {
        let p = plan("codex", &[], true, false, help);
        assert_eq!(p.args, [NO_DAEMON, CODEX_YOLO]);
        let p = plan("codex", &v("exec fix"), true, false, help);
        assert_eq!(p.args, [CODEX_YOLO, "exec", "fix"], "a root flag that exec inherits");
        for given in ["--yolo", CODEX_YOLO] {
            let a = v(&format!("resume {given} 01a2"));
            let p = plan("codex", &a, true, false, help);
            assert_eq!(p.args[1..], a[..], "{given}: never a repeat");
        }
        let a = v("-- --yolo");
        let p = plan("codex", &a, true, false, help);
        assert_eq!(
            p.args,
            [NO_DAEMON, CODEX_YOLO, "--", "--yolo"],
            "after -- it is a prompt"
        );
        let p = plan("codex", &[], false, false, help);
        assert_eq!(p.args, [NO_DAEMON], "no --yolo, no flag");
        // An approval choice of the user's own wins; Codex refuses the pair.
        for own in [
            "--approve-for-me",
            "--not-so-yolo",
            "-a never",
            "--ask-for-approval=never",
            "-anever",
        ] {
            let p = plan("codex", &v(own), true, false, help);
            assert_eq!(p.args[1..], v(own)[..], "{own}");
            assert_eq!(p.yolo_left_out, Some("the arguments choose the approvals"), "{own}");
        }
        let p = plan("codex", &v("queue --thread t --message m"), true, false, help);
        assert_eq!(p.args, v("queue --thread t --message m"), "queue refuses it");
        assert_eq!(p.yolo_left_out, Some("this Codex command runs no session"));
        for unread in ["-C exec queue --thread t --message m", "--brand-new-flag"] {
            let p = plan("codex", &v(unread), true, false, help);
            assert!(!p.args.contains(&CODEX_YOLO.to_string()), "{unread}");
            assert_eq!(
                p.yolo_left_out,
                Some("harness could not tell which Codex command this is")
            );
        }
        let p = plan("codex", &v("queue --thread t --message m"), true, false, || {
            Err("no help")
        });
        assert_eq!(p.args, v("queue --thread t --message m"), "no help, no flag");
        for remote in [
            "exec --remote unix:// fix",
            "--remote unix:// exec fix",
            "e --remote=unix:// fix",
            "--remote unix://",
        ] {
            let p = plan("codex", &v(remote), true, false, help);
            assert!(!p.args.contains(&CODEX_YOLO.to_string()), "{remote}");
            assert_eq!(p.yolo_left_out, Some("with `--remote` the server configures the agent"));
        }
        for remote in [
            "exec --remote unix:// fix",
            "--remote unix:// e fix",
            "exec fix --remote=ws://h:1",
        ] {
            assert_eq!(
                plan("codex", &v(remote), false, false, help).kept,
                Some(Kept::Remote),
                "{remote}"
            );
        }
        assert_eq!(plan("codex", &v("exec fix"), false, false, help).kept, None);
        assert_eq!(
            plan("codex", &v("agents --remote unix://"), false, false, help).kept,
            Some(Kept::Remote)
        );
        assert_eq!(
            plan("codex", &v("--remote unix:// review --uncommitted"), false, false, help).kept,
            None,
            "review refuses --remote"
        );
        let p = plan("codex", &v("review"), true, false, help);
        assert_eq!(p.args, [CODEX_YOLO, "review"]);
        assert_eq!(p.yolo_left_out, None);

        let p = plan("claude", &v("--resume 1f2e"), true, false, || {
            panic!("no probe for claude")
        });
        assert_eq!(p.args, [SKIP_PERMISSIONS, "--resume", "1f2e"]);
        let a = v("--dangerously-skip-permissions -c");
        assert_eq!(plan("claude", &a, true, false, || Err("no help")).args, a);
        assert_eq!(plan("claude", &a, false, false, || Err("no help")).args, a);
        assert_eq!(
            plan("claude", &v("-- x"), true, false, || Err("no help")).args,
            [SKIP_PERMISSIONS, "--", "x"]
        );
    }

    #[test]
    fn help_and_version_expect_no_session() {
        assert!(plan("claude", &v("--version"), false, false, || Err("no help")).informational);
        assert!(plan("claude", &v("-v"), false, false, || Err("no help")).informational);
        assert!(!plan("claude", &v("-- -v"), false, false, || Err("no help")).informational);
        assert!(plan("codex", &v("--help"), false, false, help).informational);
        assert!(plan("codex", &v("-V"), false, false, || Err("no help")).informational);
        assert!(!plan("codex", &[], false, false, help).informational);
    }

    #[test]
    fn the_probe_reads_a_binary_and_gives_up_on_a_bad_one() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("codex");
        std::fs::write(&good, format!("#!/bin/sh\ncat <<'EOF'\n{HELP}EOF\n")).unwrap();
        let bad = dir.path().join("broken");
        std::fs::write(&bad, "#!/bin/sh\nexit 3\n").unwrap();
        for f in [&good, &bad] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // A bounded retry for a script just written: under the parallel suite
        // it sometimes fails to start (probably ETXTBSY, another test thread
        // forking while its write descriptor is open). A wrong answer is not
        // retried, and a lasting failure still fails here.
        let probe_written = |p: &std::path::Path| {
            (0..20).find_map(|_| {
                probe(p.to_str().unwrap()).ok().or_else(|| {
                    std::thread::sleep(Duration::from_millis(25));
                    None
                })
            })
        };
        assert!(probe_written(&good).is_some_and(|h| h.has_no_daemon()));
        assert!(probe(bad.to_str().unwrap()).is_err());
        assert!(probe(dir.path().join("missing").to_str().unwrap()).is_err());
        // A wrapper that exits and leaves a child holding the pipe.
        let held = dir.path().join("held");
        std::fs::write(
            &held,
            format!("#!/bin/sh\ncat <<'EOF'\n{HELP}EOF\nsleep 30 &\nexit 0\n"),
        )
        .unwrap();
        let slow = dir.path().join("slow");
        std::fs::write(&slow, "#!/bin/sh\nsleep 30\n").unwrap();
        for f in [&held, &slow] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let start = Instant::now();
        assert!(matches!(
            probe(held.to_str().unwrap()),
            Err("`codex --help` timed out after 1s")
        ));
        assert!(probe(slow.to_str().unwrap()).is_err());
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "bounded: {:?}",
            start.elapsed()
        );
    }
    #[test]
    fn agy_isolates_only_session_commands_and_keeps_option_values() {
        let help = || agy_help(include_str!("../tests/fixtures/agy-1.6.5-help.txt")).ok_or("invalid fixture");
        let agy = |s: &str, yolo| plan("agy", &v(s), yolo, false, help);
        for a in [
            "",
            "-c",
            "-p server",
            "--prompt --help",
            "-i models",
            "--resume id",
            "-r id",
            "--conversation=id",
            "--settings {} --model m",
            "-- --server",
        ] {
            let p = agy(a, false);
            assert_eq!(p.args[0], "--no-server", "{a}");
            assert_eq!(p.args[1..], v(a));
            assert_eq!(p.kept, None);
        }
        for a in [
            "--help",
            "--version",
            "help",
            "models",
            "--model m plugin install x",
            "server start",
            "acp",
            "login",
            "conversations list",
        ] {
            let p = agy(a, true);
            assert!(p.informational, "{a}");
            assert_eq!(p.args, v(a));
        }
        for a in [
            "--server",
            "agentview",
            "--no-server=false",
            "--remote-agent",
            "--hub",
            "--unknown",
            "--model",
        ] {
            let p = agy(a, true);
            assert!(matches!(p.kept, Some(Kept::Agy(_))), "{a}");
            assert!(p.yolo_left_out.is_some());
            assert_eq!(p.args, v(a));
        }
        assert_eq!(
            agy("--no-server -r id", true).args,
            [SKIP_PERMISSIONS, "--no-server", "-r", "id"]
        );
        assert_eq!(agy(SKIP_PERMISSIONS, true).args, ["--no-server", SKIP_PERMISSIONS]);
        for value in ["0", "f", "F", "false", "False", "FALSE", "bogus"] {
            let p = agy(&format!("--no-server={value}"), true);
            assert!(matches!(p.kept, Some(Kept::Agy(_))));
            assert!(
                agy(&format!("{SKIP_PERMISSIONS}={value}"), true)
                    .yolo_left_out
                    .is_some()
            );
        }
        assert!(agy("models", true).yolo_left_out.is_some());
        assert!(agy("--help", true).yolo_left_out.is_none());
        assert_eq!(agy_plan(&[], true, Err("no help")).yolo_left_out, Some("no help"));
        let mut missing = help().unwrap();
        missing.options.remove("--no-server");
        assert_eq!(
            agy_plan(&v("--no-server"), true, Ok(missing)).yolo_left_out,
            Some("`agy --help` does not list --no-server")
        );
        let mut old = help().unwrap();
        old.options.remove(SKIP_PERMISSIONS);
        assert_eq!(agy_plan(&[], true, Ok(old)).args, ["--no-server"]);
    }
}
