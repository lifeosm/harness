//! How harness draws in the terminal: the site's colours in three tiers,
//! Unicode or ASCII marks, widths in terminal cells.
//!
//! Plain text keeps the terminal's own foreground; an accent sets both its
//! colours (dark text on the accent), so a light theme reads as well as a
//! dark one without detecting it. `NO_COLOR` drops every colour and keeps
//! the marks and the words.

use std::sync::OnceLock;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    None,
    Ansi16,
    Ansi256,
    TrueColor,
}

#[derive(Debug, Clone, Copy)]
pub struct Mode {
    pub tier: Tier,
    pub unicode: bool,
}

static MODE: OnceLock<Mode> = OnceLock::new();

/// The mode of this terminal, from the environment.
pub fn detect(env: impl Fn(&str) -> Option<String>) -> Mode {
    let term = env("TERM").unwrap_or_default();
    let dumb = term.is_empty() || term == "dumb";
    let no_color = env("NO_COLOR").is_some_and(|v| !v.is_empty());
    let colorterm = env("COLORTERM").unwrap_or_default();
    let tier = if no_color || dumb {
        Tier::None
    } else if matches!(colorterm.as_str(), "truecolor" | "24bit") {
        Tier::TrueColor
    } else if term.contains("256color") {
        Tier::Ansi256
    } else {
        Tier::Ansi16
    };
    let lang = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|k| env(k).filter(|v| !v.is_empty()))
        .unwrap_or_default()
        .to_lowercase();
    let unicode = !dumb && (lang.contains("utf-8") || lang.contains("utf8") || lang.is_empty());
    Mode { tier, unicode }
}

/// `m` for output that goes to `tty` or not: a pipe or a file gets the same
/// words and marks without styles.
pub fn for_output(m: Mode, tty: bool) -> Mode {
    if tty { m } else { Mode { tier: Tier::None, ..m } }
}

pub fn mode() -> Mode {
    *MODE.get_or_init(|| detect(|k| std::env::var(k).ok()))
}

/// Tests draw in ASCII without colours.
#[cfg(test)]
pub fn plain_for_tests() {
    let _ = MODE.set(Mode {
        tier: Tier::None,
        unicode: false,
    });
}

/// A colour of the site, with its 256 and 16 colour stand-ins.
#[derive(Debug, Clone, Copy)]
pub struct Accent {
    pub rgb: (u8, u8, u8),
    pub ansi256: u8,
    pub ansi16: u8,
}

pub const MAGENTA: Accent = Accent {
    rgb: (0xff, 0x2b, 0xd6),
    ansi256: 199,
    ansi16: 95,
};
pub const VIOLET: Accent = Accent {
    rgb: (0x7b, 0x5c, 0xff),
    ansi256: 99,
    ansi16: 94,
};
pub const ACID: Accent = Accent {
    rgb: (0xd4, 0xff, 0x3a),
    ansi256: 191,
    ansi16: 92,
};
pub const DANGER: Accent = Accent {
    rgb: (0xff, 0x4d, 0x6d),
    ansi256: 197,
    ansi16: 91,
};
pub const AGY: Accent = Accent {
    rgb: (0xbe, 0x98, 0xff),
    ansi256: 147,
    ansi16: 95,
};
pub const CLAUDE: Accent = Accent {
    rgb: (0xff, 0xa9, 0x4d),
    ansi256: 215,
    ansi16: 93,
};
pub const CODEX: Accent = Accent {
    rgb: (0x38, 0xe8, 0xff),
    ansi256: 81,
    ansi16: 96,
};
/// The site's background, used as the text on an accent.
const VOID: (u8, u8, u8) = (0x04, 0x02, 0x0c);

fn sgr_bg(a: Accent, tier: Tier) -> String {
    match tier {
        Tier::None => String::new(),
        Tier::Ansi16 => format!("\x1b[30;{}m", a.ansi16 + 10),
        Tier::Ansi256 => format!("\x1b[38;5;232;48;5;{}m", a.ansi256),
        Tier::TrueColor => format!(
            "\x1b[38;2;{};{};{};48;2;{};{};{}m",
            VOID.0, VOID.1, VOID.2, a.rgb.0, a.rgb.1, a.rgb.2
        ),
    }
}

/// `text` as a badge: dark text on the accent; brackets without colour.
pub fn badge(text: &str, a: Accent) -> String {
    badge_in(mode(), text, a)
}

/// `badge` in a given mode. Both forms take the same cells.
pub fn badge_in(m: Mode, text: &str, a: Accent) -> String {
    if m.tier == Tier::None {
        return format!("[{text}]");
    }
    format!("{} {text} \x1b[0m", sgr_bg(a, m.tier))
}

/// Dim text in the terminal's own colour.
pub fn dim(text: &str) -> String {
    dim_in(mode(), text)
}

pub fn dim_in(m: Mode, text: &str) -> String {
    if m.tier == Tier::None {
        text.to_string()
    } else {
        format!("\x1b[2m{text}\x1b[22m")
    }
}

/// `1 rule`, `3 rules`, `0 rules`.
pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn verdict_accent(result: &str) -> Accent {
    match result {
        "success" => ACID,
        "failure" => DANGER,
        _ => VIOLET,
    }
}

/// A verdict as the watch shows it.
pub fn verdict(result: &str) -> String {
    if mode().tier == Tier::None {
        return result.to_string();
    }
    let text = match result {
        "success" => format!("{} {result}", ok()),
        "failure" => format!("{} {result}", fail()),
        _ => result.to_string(),
    };
    badge(&text, verdict_accent(result))
}

fn pick(unicode: &'static str, ascii: &'static str) -> &'static str {
    mode().pick(unicode, ascii)
}

impl Mode {
    /// The Unicode form, or its ASCII stand-in.
    pub fn pick(self, unicode: &'static str, ascii: &'static str) -> &'static str {
        if self.unicode { unicode } else { ascii }
    }
}

/// The mark of harness, the corner of the site's logo.
pub fn mark() -> &'static str {
    pick("◢", "*")
}
pub fn bar() -> &'static str {
    pick("┃", "|")
}
pub fn corner() -> &'static str {
    pick("┗", "\\")
}
pub fn ok() -> &'static str {
    pick("✔", "+")
}
pub fn fail() -> &'static str {
    pick("✘", "x")
}

/// A spinner frame; a still mark for `None`.
pub fn spinner(frame: Option<usize>) -> &'static str {
    const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    match frame {
        Some(f) if mode().unicode => FRAMES[f % FRAMES.len()],
        _ => pick("…", "-"),
    }
}

/// `8.4 MB`, `181 KB`, `512 B`, in decimal units.
pub fn bytes(n: u64) -> String {
    match n {
        0..1_000 => format!("{n} B"),
        1_000..1_000_000 => format!("{} KB", (n as f64 / 1e3).round() as u64),
        _ => format!("{:.1} MB", n as f64 / 1e6),
    }
}

/// `61k`, `2.1k`, `950`.
pub fn tokens(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..10_000 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{}k", (n as f64 / 1e3).round() as u64),
    }
}

/// `1:15`, `12:03`, `1:02:03`.
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Text from a note or a model, made inert: control characters, escape
/// sequences included, become spaces, so nothing in a title can drive the
/// terminal.
pub fn clean(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// The width of text in terminal cells, escape sequences not counted.
pub fn width(s: &str) -> usize {
    strip_sgr(s).width()
}

pub fn strip_sgr(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Cuts a line to `max` cells, with `…` when cut; escape sequences pass and
/// the style is reset after a cut.
pub fn fit(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    let ell = pick("…", "~");
    let mut out = String::new();
    let mut used = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            out.push(c);
            for d in chars.by_ref() {
                out.push(d);
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        let w = c.width().unwrap_or(0);
        if used + w + 1 > max {
            break;
        }
        used += w;
        out.push(c);
    }
    out.push_str(ell);
    if mode().tier != Tier::None {
        out.push_str("\x1b[0m");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn tiers_follow_the_environment() {
        let m = detect(env(&[
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("LANG", "en_US.UTF-8"),
        ]));
        assert_eq!(m.tier, Tier::TrueColor);
        assert!(m.unicode);
        assert_eq!(detect(env(&[("TERM", "xterm-256color")])).tier, Tier::Ansi256);
        assert_eq!(detect(env(&[("TERM", "xterm")])).tier, Tier::Ansi16);
        assert_eq!(
            detect(env(&[("TERM", "xterm-256color"), ("NO_COLOR", "1")])).tier,
            Tier::None
        );
        let dumb = detect(env(&[("TERM", "dumb"), ("LANG", "en_US.UTF-8")]));
        assert_eq!(dumb.tier, Tier::None);
        assert!(!dumb.unicode);
        assert!(!detect(env(&[("TERM", "xterm"), ("LANG", "C")])).unicode);
        let piped = for_output(m, false);
        assert_eq!((piped.tier, piped.unicode), (Tier::None, true), "a pipe gets no styles");
        assert_eq!(for_output(m, true).tier, Tier::TrueColor);
    }

    #[test]
    fn numbers_read_at_a_glance() {
        assert_eq!(bytes(8_400_363), "8.4 MB");
        assert_eq!(bytes(181_034), "181 KB");
        assert_eq!(bytes(12), "12 B");
        assert_eq!(tokens(61_234), "61k");
        assert_eq!(tokens(2_104), "2.1k");
        assert_eq!(tokens(950), "950");
        assert_eq!(clock(75_000), "1:15");
        assert_eq!(clock(3_723_000), "1:02:03");
        assert_eq!(count(1, "alias", "aliases"), "1 alias");
        assert_eq!(count(0, "alias", "aliases"), "0 aliases");
        assert_eq!(count(142, "alias", "aliases"), "142 aliases");
    }

    #[test]
    fn widths_are_cells_and_titles_are_inert() {
        plain_for_tests();
        assert_eq!(width("Перенос 🦀"), 10);
        assert_eq!(width("\x1b[1mab\x1b[22m"), 2);
        assert_eq!(fit("Перенос Sandbox", 8), "Перенос~");
        assert_eq!(width(&fit("🦀🦀🦀🦀", 5)), 5);
        assert_eq!(clean("a\x1b]0;pwn\x07b\nc"), "a ]0;pwn b c");
    }
}
