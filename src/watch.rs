//! Watching the summary being written, from the launcher. The worker is a
//! detached process; this only reads its state file and draws what it sees.
//! Esc and Ctrl-C let it go on in the background.

use std::io::Write;
use std::process::Child;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{cursor, queue, terminal};

use crate::progress::{self, Phase, Progress};
use crate::ui;

/// One session whose summary the launcher waits for.
#[derive(Clone)]
pub struct Item {
    pub key: String,
    pub title: String,
    pub result: String,
    /// The median time of earlier summaries with the same model and effort.
    pub usually_ms: Option<u64>,
    /// Where the note is, as the human reads it: the summary lands there.
    pub note: String,
    /// The note's absolute path, for the app that opens it.
    pub file: std::path::PathBuf,
}

/// Whether the notes open once their summaries are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    /// Not yet: `o` asks for it.
    Offer,
    /// Asked with `o`, or by `[summary] open = true`.
    Asked,
}

/// What the watch saw, for the launcher.
#[derive(Debug, PartialEq)]
pub struct Watched {
    pub end: End,
    pub open: Open,
    /// The items whose summary was written or found up to date.
    pub landed: Vec<usize>,
}

/// How the watch ended.
#[derive(Debug, PartialEq)]
pub enum End {
    /// Every summary is done or failed.
    Finished,
    /// The human let them go on in the background.
    Detached,
    /// The worker is gone and did not finish them.
    Lost,
}

/// What the watcher knows of one item: the worker's last state, if fresh:
/// written after its own worker started, or by another worker that is still
/// at it (its own then finds the lock busy and leaves the job to it).
fn fresh(key: &str, since_ms: u64) -> Option<Progress> {
    progress::load(key).filter(|p| p.updated_ms >= since_ms || (!p.finished() && alive(p.pid)))
}

fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    pid != 0 && unsafe { libc::kill(pid as libc::pid_t, 0) } == 0
}

/// Waits for the summaries of `items`, drawing their progress on stderr.
/// `since_ms` is when the worker was started; older states are not its.
pub fn watch(
    items: &[Item],
    mut worker: Option<Child>,
    since_ms: u64,
    deadline: Duration,
    motion: bool,
    mut open: Open,
) -> Watched {
    let raw = RawGuard::enter(motion);
    let mut out = std::io::stderr();
    let start = Instant::now();
    let mut drawn = 0usize;
    let mut last_text: Vec<String> = Vec::new();
    let mut frame = 0usize;
    let end = loop {
        let states: Vec<Option<Progress>> = items.iter().map(|i| fresh(&i.key, since_ms)).collect();
        let all_done = states.iter().all(|s| s.as_ref().is_some_and(Progress::finished));
        let gone = worker
            .as_mut()
            .is_none_or(|c| c.try_wait().map(|s| s.is_some()).unwrap_or(true));
        let end = if crate::signals::asked_to_stop() {
            Some(End::Detached)
        } else if all_done {
            Some(End::Finished)
        } else if gone
            && start.elapsed() > Duration::from_millis(300)
            && !states.iter().flatten().any(|p| !p.finished() && alive(p.pid))
        {
            // One last look: the worker may have finished as it exited.
            let states: Vec<Option<Progress>> = items.iter().map(|i| fresh(&i.key, since_ms)).collect();
            if states.iter().all(|s| s.as_ref().is_some_and(Progress::finished)) {
                Some(End::Finished)
            } else {
                Some(End::Lost)
            }
        } else if start.elapsed() > deadline * items.len().max(1) as u32 + Duration::from_secs(30) {
            Some(End::Detached)
        } else {
            None
        };
        if let Some(e) = end {
            break e;
        }
        let spin = motion.then_some(frame);
        let hint = Footer::Hint(raw.is_some().then_some(open));
        let lines = render(items, &states, spin, motion, &hint, progress::now_ms());
        if motion {
            redraw(&mut out, &mut drawn, &lines);
        } else {
            append(&mut out, &mut last_text, &lines);
        }
        frame += 1;
        if raw.is_some() {
            match pressed(Duration::from_millis(100)) {
                Some(Press::Detach) => break End::Detached,
                Some(Press::Open) => open = Open::Asked,
                None => {}
            }
        }
        if raw.is_none() {
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let states: Vec<Option<Progress>> = items.iter().map(|i| fresh(&i.key, since_ms)).collect();
    let finished = states.iter().all(|s| s.as_ref().is_some_and(Progress::finished));
    let footer = match end {
        _ if finished => Footer::Nothing,
        End::Lost => Footer::Note(vec![format!(
            "the summary worker stopped; see {} and retry with `harness summarize --pending`",
            crate::paths::abbrev(&crate::paths::state_dir().join("harness.log"))
        )]),
        _ => Footer::Note(landing(items)),
    };
    // Asked to stop by a signal, the terminal may be gone: nothing more is drawn.
    if !crate::signals::asked_to_stop() {
        let lines = render(items, &states, None, motion, &footer, progress::now_ms());
        if motion {
            redraw(&mut out, &mut drawn, &lines);
        } else {
            append(&mut out, &mut last_text, &lines);
        }
    }
    drop(raw);
    let landed = states
        .iter()
        .enumerate()
        .filter(|(_, s)| s.as_ref().is_some_and(landed))
        .map(|(i, _)| i)
        .collect();
    Watched { end, open, landed }
}

/// A key the watch acts on.
#[derive(Debug, PartialEq)]
enum Press {
    /// Esc or Ctrl-C: the summaries go on in the background.
    Detach,
    /// `o`: open the notes once written.
    Open,
}

/// A key pressed within `wait`.
fn pressed(wait: Duration) -> Option<Press> {
    let deadline = Instant::now() + wait;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match event::poll(left) {
            Ok(true) => {}
            Ok(false) => return None,
            Err(_) => {
                std::thread::sleep(left);
                return None;
            }
        }
        if let Ok(Event::Key(k)) = event::read()
            && k.kind == KeyEventKind::Press
        {
            let ctrl_c = k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL);
            if k.code == KeyCode::Esc || ctrl_c {
                return Some(Press::Detach);
            }
            if matches!(k.code, KeyCode::Char('o' | 'O')) && k.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
                return Some(Press::Open);
            }
        }
    }
    None
}

/// Whether a summary was written, or found up to date: its note is worth
/// naming and opening. Skipped, queued or another worker's is not.
fn landed(p: &Progress) -> bool {
    let m = p.message.as_deref().unwrap_or("done");
    p.phase == Some(Phase::Done)
        && !(m.starts_with("skipped") || m.starts_with("already running") || m.starts_with("queued"))
}

/// What closes the watch: the hint while waiting, a last word, or nothing.
pub enum Footer {
    /// The keys, and whether the notes open when written; `None` when no
    /// key can be read, so `o` is not offered.
    Hint(Option<Open>),
    /// Lines under the last item, the last one closing the block.
    Note(Vec<String>),
    Nothing,
}

/// Where the summaries left behind land: the note, or each of them.
pub fn landing(items: &[Item]) -> Vec<String> {
    match items {
        [one] => vec![format!(
            "the summary goes on in the background and lands in {}",
            one.note
        )],
        _ => std::iter::once("the summaries go on in the background and land in their notes:".to_string())
            .chain(items.iter().map(|i| format!("  {}", i.note)))
            .collect(),
    }
}

/// The lines of the watch. `spin`: the spinner's frame, `None` for a still
/// mark; `clock`: the time waited and the usual time.
pub fn render(
    items: &[Item],
    states: &[Option<Progress>],
    spin: Option<usize>,
    clock: bool,
    footer: &Footer,
    now_ms: u64,
) -> Vec<String> {
    let live = !matches!(footer, Footer::Nothing);
    let mut lines = Vec::new();
    for (item, state) in items.iter().zip(states) {
        lines.push(format!(
            " {} harness · {} · {}",
            ui::mark(),
            ui::verdict(&item.result),
            ui::clean(&item.title)
        ));
        let mut body = Vec::new();
        match state {
            None => body.push(format!("{} starting the summary", ui::spinner(spin))),
            Some(p) => {
                if let Some(b) = p.transcript_bytes {
                    let mut facts = format!("{} read {}", ui::ok(), ui::bytes(b));
                    if let (Some(t), Some(sent), Some(cut)) = (p.turns, p.sent_bytes, p.cut) {
                        let cut = if cut { "cut to the limit" } else { "not cut" };
                        facts.push_str(&format!(" · {} {t} turns, {}, {cut}", ui::ok(), ui::bytes(sent as u64)));
                    }
                    body.push(facts);
                }
                let elapsed = now_ms.max(p.updated_ms).saturating_sub(p.started_ms);
                match p.phase {
                    Some(Phase::Done) => {
                        body.push(done_line(p));
                        if landed(p) {
                            body.push(item.note.clone());
                        }
                    }
                    Some(Phase::Failed) => {
                        let why = p.message.as_deref().unwrap_or("failed");
                        let why = why.strip_prefix("failed: ").unwrap_or(why);
                        body.push(format!("{} summary failed: {}", ui::fail(), ui::clean(why)));
                        body.push(format!("  retry: harness summarize {}", item.key));
                    }
                    Some(Phase::Waiting) => {
                        let mut l = format!("{} {}", ui::spinner(spin), p.model);
                        if let Some(e) = &p.effort {
                            l.push_str(&format!(" · effort {e}"));
                        }
                        if clock {
                            l.push_str(&format!(" · {}", ui::clock(elapsed)));
                            if let Some(u) = item.usually_ms {
                                l.push_str(&format!(" (usually about {})", ui::clock(u)));
                            }
                        }
                        if p.attempt > 1 {
                            l.push_str(&format!(" · attempt {}", p.attempt));
                            if let Some(r) = &p.retry {
                                l.push_str(&format!(" after {}", ui::clean(r)));
                            }
                        }
                        body.push(l);
                    }
                    Some(Phase::Writing) => body.push(format!("{} writing the note", ui::spinner(spin))),
                    _ => body.push(format!("{} reading the transcript", ui::spinner(spin))),
                }
            }
        }
        let last = body.len().saturating_sub(1);
        for (i, b) in body.into_iter().enumerate() {
            let edge = if i == last && !live { ui::corner() } else { ui::bar() };
            lines.push(format!(" {edge} {b}"));
        }
    }
    match footer {
        Footer::Hint(open) => {
            let notes = if items.len() > 1 { "notes" } else { "note" };
            let keys = match open {
                Some(Open::Offer) => format!("o open the {notes} when written · esc continue in the background"),
                Some(Open::Asked) => format!("the {notes} open when written · esc continue in the background"),
                None => "esc continue in the background".to_string(),
            };
            let keys = if items.len() > 1 {
                keys
            } else {
                keys.replace("note open ", "note opens ")
            };
            lines.push(format!(" {} {}", ui::corner(), ui::dim(&keys)));
        }
        Footer::Note(ts) => {
            for (i, t) in ts.iter().enumerate() {
                let edge = if i + 1 == ts.len() { ui::corner() } else { ui::bar() };
                lines.push(format!(" {edge} {t}"));
            }
        }
        Footer::Nothing => {}
    }
    lines
}

fn done_line(p: &Progress) -> String {
    let m = p.message.as_deref().unwrap_or("done");
    if m.starts_with("up to date") {
        return "summary up to date".into();
    }
    if m.starts_with("skipped") || m.starts_with("already running") || m.starts_with("queued") {
        return ui::clean(m);
    }
    let mut l = format!(
        "summary written in {}",
        ui::clock(p.updated_ms.saturating_sub(p.started_ms))
    );
    if let (Some(i), Some(o)) = (p.input_tokens, p.output_tokens) {
        l.push_str(&format!(" · {} in, {} out", ui::tokens(i), ui::tokens(o)));
    }
    if m.contains("edited by hand") {
        l.push_str(" · your sections kept");
    }
    l
}

/// Draws over the previous frame: up, clear, the new lines.
fn redraw(out: &mut impl Write, drawn: &mut usize, lines: &[String]) {
    let width = terminal::size().map(|(w, _)| w as usize).unwrap_or(80);
    if *drawn > 0 {
        let _ = queue!(out, cursor::MoveUp(*drawn as u16), cursor::MoveToColumn(0));
    }
    let _ = queue!(out, terminal::Clear(terminal::ClearType::FromCursorDown));
    let mut rows = 0;
    for l in lines {
        // A command is never shortened: it wraps, and its rows are counted.
        let shown = if is_command(l) {
            l.clone()
        } else {
            ui::fit(l, width.saturating_sub(1))
        };
        rows += ui::width(&shown).max(1).div_ceil(width.max(1));
        let _ = write!(out, "{shown}\r\n");
    }
    let _ = out.flush();
    *drawn = rows;
}

/// A command or the path of a note: never shortened.
fn is_command(line: &str) -> bool {
    line.contains("harness summarize") || line.ends_with(".md")
}

/// Prints only the lines that are new or changed, never moving the cursor:
/// the hint once, and again when `o` changes it.
fn append(out: &mut impl Write, seen: &mut Vec<String>, lines: &[String]) {
    for l in lines {
        if seen.contains(l) {
            continue;
        }
        let _ = write!(out, "{l}\r\n");
        seen.push(l.clone());
    }
    let _ = out.flush();
}

/// Raw mode for the keys, undone on drop, panics included. The cursor is
/// hidden only while frames are redrawn.
struct RawGuard(bool);

impl RawGuard {
    fn enter(hide: bool) -> Option<RawGuard> {
        terminal::enable_raw_mode().ok()?;
        crate::signals::raw(true);
        if hide {
            let _ = queue!(std::io::stderr(), cursor::Hide);
        }
        Some(RawGuard(hide))
    }
}

impl Drop for RawGuard {
    fn drop(&mut self) {
        if self.0 {
            let _ = queue!(std::io::stderr(), cursor::Show);
        }
        let _ = std::io::stderr().flush();
        let _ = terminal::disable_raw_mode();
        crate::signals::raw(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> Item {
        Item {
            key: "claude-52a9bd98".into(),
            title: "Sandbox and Solver move".into(),
            result: "success".into(),
            usually_ms: Some(70_000),
            note: "~/Reflection/Logbook/1. Stream/claude-52a9bd98.md".into(),
            file: "/Users/someone/Reflection/Logbook/1. Stream/claude-52a9bd98.md".into(),
        }
    }

    fn state(phase: Phase) -> Progress {
        Progress {
            key: "claude-52a9bd98".into(),
            phase: Some(phase),
            started_ms: 1_000,
            updated_ms: 43_000,
            transcript_bytes: Some(8_400_363),
            turns: Some(137),
            sent_bytes: Some(181_034),
            cut: Some(false),
            model: "gpt-6-luna".into(),
            effort: Some("max".into()),
            attempt: 1,
            ..Progress::default()
        }
    }

    #[test]
    fn a_summary_left_behind_names_its_note() {
        ui::plain_for_tests();
        let one = item();
        let l = render(&[item()], &[None], None, false, &Footer::Note(landing(&[one])), 0);
        assert_eq!(
            l.last().unwrap(),
            " \\ the summary goes on in the background and lands in ~/Reflection/Logbook/1. Stream/claude-52a9bd98.md"
        );
        let mut two = item();
        two.note = "~/Reflection/Logbook/1. Stream/codex-01a2.md".into();
        let l = render(
            &[item(), two.clone()],
            &[None, None],
            None,
            false,
            &Footer::Note(landing(&[item(), two])),
            0,
        );
        assert_eq!(
            l[l.len() - 3..],
            [
                " | the summaries go on in the background and land in their notes:",
                " |   ~/Reflection/Logbook/1. Stream/claude-52a9bd98.md",
                " \\   ~/Reflection/Logbook/1. Stream/codex-01a2.md",
            ]
        );
        assert!(is_command(&l[l.len() - 1]), "a path is never cut");
    }

    #[test]
    fn the_watch_shows_what_the_worker_observed() {
        ui::plain_for_tests();
        let l = render(
            &[item()],
            &[Some(state(Phase::Extracted))],
            None,
            false,
            &Footer::Hint(Some(Open::Offer)),
            43_000,
        );
        assert_eq!(l[0], " * harness · success · Sandbox and Solver move");
        assert_eq!(l[1], " | + read 8.4 MB · + 137 turns, 181 KB, not cut");
        assert_eq!(
            l.last().unwrap(),
            " \\ o open the note when written · esc continue in the background"
        );

        let mut w = state(Phase::Waiting);
        w.attempt = 2;
        w.retry = Some("HTTP 503".into());
        let l = render(
            &[item()],
            &[Some(w)],
            None,
            false,
            &Footer::Hint(Some(Open::Asked)),
            43_000,
        );
        assert_eq!(
            l.last().unwrap(),
            " \\ the note opens when written · esc continue in the background"
        );
        assert_eq!(l[2], " | - gpt-6-luna · effort max · attempt 2 after HTTP 503");

        let mut d = state(Phase::Done);
        d.updated_ms = 76_000;
        d.message = Some("done".into());
        d.input_tokens = Some(61_234);
        d.output_tokens = Some(2_104);
        let l = render(&[item()], &[Some(d)], None, false, &Footer::Nothing, 76_000);
        assert_eq!(l[l.len() - 2], " | summary written in 1:15 · 61k in, 2.1k out");
        assert_eq!(
            l.last().unwrap(),
            " \\ ~/Reflection/Logbook/1. Stream/claude-52a9bd98.md"
        );

        let mut f = state(Phase::Failed);
        f.message = Some("failed: no openai key".into());
        let l = render(&[item()], &[Some(f)], None, false, &Footer::Nothing, 43_000);
        assert!(l.iter().any(|x| x.contains("x summary failed: no openai key")));
        assert_eq!(l.last().unwrap(), " \\   retry: harness summarize claude-52a9bd98");
    }

    #[test]
    fn a_written_or_current_summary_ends_with_its_note_and_a_failure_with_its_retry() {
        ui::plain_for_tests();
        let mut up = state(Phase::Done);
        up.message = Some("up to date".into());
        let l = render(&[item()], &[Some(up.clone())], None, false, &Footer::Nothing, 43_000);
        assert_eq!(
            l[l.len() - 2..],
            [
                " | summary up to date",
                " \\ ~/Reflection/Logbook/1. Stream/claude-52a9bd98.md"
            ]
        );
        assert!(landed(&up));

        let mut queued = state(Phase::Done);
        queued.message = Some("queued behind another worker".into());
        assert!(!landed(&queued));
        let l = render(&[item()], &[Some(queued)], None, false, &Footer::Nothing, 43_000);
        assert!(!l.iter().any(|x| x.ends_with(".md")), "nothing written, no note named");

        let mut second = item();
        second.key = "codex-01a2".into();
        second.note = "~/Reflection/Logbook/1. Stream/codex-01a2.md".into();
        let mut written = state(Phase::Done);
        written.message = Some("done".into());
        let mut failed = state(Phase::Failed);
        failed.message = Some("failed: HTTP 500".into());
        let l = render(
            &[item(), second.clone()],
            &[Some(written.clone()), Some(failed.clone())],
            None,
            false,
            &Footer::Nothing,
            43_000,
        );
        let first_end = l.iter().position(|x| x.ends_with("claude-52a9bd98.md")).unwrap();
        assert_eq!(
            l[first_end], " \\ ~/Reflection/Logbook/1. Stream/claude-52a9bd98.md",
            "each block ends"
        );
        assert_eq!(
            l.last().unwrap(),
            " \\   retry: harness summarize codex-01a2",
            "the retry stays last"
        );
        let l = render(
            &[second.clone(), item()],
            &[Some(written.clone()), Some(written)],
            None,
            false,
            &Footer::Hint(Some(Open::Offer)),
            43_000,
        );
        assert!(l.iter().any(|x| x == " | ~/Reflection/Logbook/1. Stream/codex-01a2.md"));
        assert!(
            l.iter()
                .any(|x| x == " | ~/Reflection/Logbook/1. Stream/claude-52a9bd98.md")
        );
        assert_eq!(
            l.last().unwrap(),
            " \\ o open the notes when written · esc continue in the background"
        );
        assert!(
            is_command(" | ~/Reflection/Logbook/1. Stream/codex-01a2.md"),
            "never cut"
        );
    }

    #[test]
    fn without_motion_the_hint_is_printed_once_and_again_when_it_changes() {
        ui::plain_for_tests();
        let mut out = Vec::new();
        let mut seen = Vec::new();
        let frame = |open| render(&[item()], &[None], None, false, &Footer::Hint(open), 0);
        append(&mut out, &mut seen, &frame(Some(Open::Offer)));
        append(&mut out, &mut seen, &frame(Some(Open::Offer)));
        append(&mut out, &mut seen, &frame(Some(Open::Asked)));
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.matches("o open the note when written").count(), 1, "{text}");
        assert_eq!(text.matches("the note opens when written").count(), 1, "{text}");
        let l = frame(None);
        assert_eq!(l.last().unwrap(), " \\ esc continue in the background", "no keys, no o");
    }

    #[test]
    fn motion_adds_the_clock_and_the_estimate() {
        ui::plain_for_tests();
        let l = render(
            &[item()],
            &[Some(state(Phase::Waiting))],
            Some(0),
            true,
            &Footer::Hint(Some(Open::Offer)),
            43_000,
        );
        assert!(l[2].contains("· 0:42 (usually about 1:10)"), "{}", l[2]);
    }
}
