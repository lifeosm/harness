//! The browser owns session selection. Only top-level "with" forwards arguments.
use clap::{Args, Subcommand, ValueEnum, error::ErrorKind};
use std::ffi::OsString;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum Agent {
    Agy,
    Codex,
    Claude,
}
impl Agent {
    pub const ALL: [Self; 3] = [Self::Agy, Self::Codex, Self::Claude];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Agy => "agy",
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }
    pub fn filter(self) -> usize {
        match self {
            Self::Agy => 1,
            Self::Codex => 2,
            Self::Claude => 3,
        }
    }
}

#[derive(Args)]
#[command(
    args_conflicts_with_subcommands = true,
    override_usage = "harness resume [--yolo]\n       harness resume with [--yolo] <AGENT>"
)]
pub struct Resume {
    /// Request a permission bypass for the selected session. Confirm before launch.
    #[arg(long)]
    yolo: bool,
    #[command(subcommand)]
    filter: Option<Filter>,
}

#[derive(Subcommand)]
enum Filter {
    /// Start with one agent. Change the filter with f, restore it with r.
    ///
    /// End the command at the agent name. Use "harness with" for native flags or a session ID.
    With {
        /// Request a permission bypass for the selected session. Confirm before launch.
        #[arg(long)]
        yolo: bool,
        #[arg(value_enum)]
        agent: Agent,
    },
}

impl Resume {
    pub fn run(self) -> anyhow::Result<i32> {
        match self.filter {
            Some(Filter::With { agent, yolo }) => super::run(Some(agent), yolo),
            None => super::run(None, self.yolo),
        }
    }
}

fn usage(reason: &str, hint: &str) -> clap::Error {
    clap::Error::raw(ErrorKind::InvalidValue, format!("{reason}\n\n{hint}\n"))
}
const FORMS: &str = "  harness resume [--yolo]\n  harness resume with [--yolo] <agy|codex|claude>";

// clap accepts a trailing "--" and recognizes --help and --yolo even after a
// positional. Check the boundary on OsStrings first, without echoing a prompt,
// token, arbitrary terminal escapes or even invalid UTF-8 from the user's argv.
pub fn check(argv: &[OsString]) -> Result<(), clap::Error> {
    let [_, cmd, rest @ ..] = argv else { return Ok(()) };
    let help_only = |valid: bool| {
        valid.then_some(()).ok_or_else(|| {
            usage(
                "Unexpected argument after help.",
                "  harness resume --help\n  harness resume with --help",
            )
        })
    };
    let help_path = |args: &[OsString]| args.is_empty() || matches!(args, [s] if s == "with");
    if cmd == "help" && rest.first().is_some_and(|v| v == "resume") {
        return help_only(help_path(&rest[1..]));
    }
    if cmd != "resume" {
        return Ok(());
    }
    let Some(first) = rest.first() else { return Ok(()) };
    if first == "help" {
        return help_only(help_path(&rest[1..]));
    }
    let yolo = first == "--yolo";
    let rest = &rest[usize::from(yolo)..];
    let Some((verb, args)) = rest.split_first() else {
        return Ok(());
    };
    if verb == "--help" || verb == "-h" {
        return help_only(args.is_empty());
    }
    if verb != "with" {
        if let Some(agent) = verb.to_str().and_then(Agent::named) {
            return Err(usage(
                "Use 'with' to choose an agent.",
                &format!(
                    "  harness resume with {}{}",
                    if yolo { "--yolo " } else { "" },
                    agent.name()
                ),
            ));
        }
        return Err(usage(
            if yolo && verb == "--yolo" {
                "Pass --yolo only once."
            } else {
                "Unexpected option or argument for resume."
            },
            FORMS,
        ));
    }
    let local = args.first().is_some_and(|a| a == "--yolo");
    let args = &args[usize::from(local)..];
    let agent = args.first().and_then(|x| x.to_str()).and_then(Agent::named);
    let name = agent.map_or("<agy|codex|claude>", Agent::name);
    let misplaced = || {
        usage(
            "Pass --yolo once, after 'with' and before the agent.",
            &format!("  harness resume with --yolo {name}"),
        )
    };
    if yolo || args.first().is_some_and(|x| x == "--yolo") {
        return Err(misplaced());
    }
    if args.first().is_some_and(|x| x == "--help" || x == "-h") {
        return help_only(args.len() == 1);
    }
    let Some(agent) = agent else {
        return Err(usage(
            if args.is_empty() {
                "Missing agent after 'with'."
            } else {
                "Expected agy, codex or claude."
            },
            FORMS,
        ));
    };
    let Some(extra) = args.get(1) else { return Ok(()) };
    if args.len() == 2 && extra == "--yolo" {
        return Err(misplaced());
    }
    if args.len() == 2 && (extra == "--help" || extra == "-h") {
        return Err(usage(
            "Choose which help to open.",
            &format!("  Browser    harness resume with --help\n  Agent      harness with {name} --help"),
        ));
    }
    let flag = if local { "--yolo " } else { "" };
    let native = match agent {
        Agent::Codex => "resume",
        Agent::Claude => "--resume",
        Agent::Agy => "--conversation <id>",
    };
    Err(usage(
        "The browser selects the session. End the command at the agent name.",
        &format!(
            "  Browse     harness resume with {flag}{name}\n  Native     harness with {flag}{name} {native}\n  Flags      harness with {flag}{name} [agent arguments]"
        ),
    ))
}
