//! Signals around the agent. While the agent runs, Ctrl-C and Ctrl-\ are its
//! keys: harness ignores them, from before the agent starts, and the agent
//! gets them as harness found them. After the agent exits, a SIGTERM or
//! SIGHUP asks harness to stop: the card, the line prompt and the watch
//! notice it within a tenth of a second and end as if left, so the terminal
//! is restored by their own guards, a verdict being saved is saved, and the
//! summary of a saved verdict still starts; harness then exits with the
//! agent's exit code. A second signal more than a second after the first
//! does not wait: it restores the terminal and exits at once, and so does a
//! watchdog when harness has not ended a few seconds after the first. A
//! terminal that hangs up with SIGHUP ignored is a request too.

use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};

/// The dispositions of SIGINT and SIGQUIT harness found.
#[derive(Clone, Copy)]
pub struct Interrupts([libc::sighandler_t; 2]);

/// Ignores SIGINT and SIGQUIT in harness.
pub fn ignore_interrupts() -> Interrupts {
    // SAFETY: replacing the handlers of two signals before any thread starts.
    unsafe {
        Interrupts([
            libc::signal(libc::SIGINT, libc::SIG_IGN),
            libc::signal(libc::SIGQUIT, libc::SIG_IGN),
        ])
    }
}

/// Puts back what `ignore_interrupts` replaced.
pub fn restore_interrupts(old: Interrupts) {
    // SAFETY: restoring the handlers `ignore_interrupts` saved.
    unsafe {
        libc::signal(libc::SIGINT, old.0[0]);
        libc::signal(libc::SIGQUIT, old.0[1]);
    }
}

/// The child gets SIGINT and SIGQUIT as they were before harness ignored
/// them: an ignored disposition would pass through exec.
pub fn give_interrupts(cmd: &mut Command, old: Interrupts) {
    // SAFETY: signal is async-signal-safe, and the closure only copies.
    unsafe {
        cmd.pre_exec(move || {
            libc::signal(libc::SIGINT, own(old.0[0]));
            libc::signal(libc::SIGQUIT, own(old.0[1]));
            Ok(())
        });
    }
}

/// The summary worker leaves the terminal's session and gets every signal
/// back: SIGINT and SIGQUIT at their defaults (the launcher ignores them, and
/// an ignored signal passes through exec, so `kill -INT` of a stuck worker
/// would do nothing) and an empty mask (the watchdog that may start it blocks
/// SIGTERM and SIGHUP, and a mask passes through exec too).
pub fn detach_worker(cmd: &mut Command) {
    // SAFETY: setsid, signal and sigprocmask are async-signal-safe.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            libc::signal(libc::SIGQUIT, libc::SIG_DFL);
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            Ok(())
        });
    }
}

/// A handler of harness means nothing after exec: the child gets the default.
fn own(h: libc::sighandler_t) -> libc::sighandler_t {
    if h == libc::SIG_IGN { h } else { libc::SIG_DFL }
}

/// When harness was asked to stop, by the first SIGTERM or SIGHUP after the
/// agent or a hangup seen, in milliseconds of the monotonic clock; 0 while
/// it was not. One value, so the request and its time are set together.
static ASKED_AT: AtomicI64 = AtomicI64::new(0);

/// A second signal within this ends nothing: closing a terminal can send
/// two hangups at once (zsh passes the kernel's on).
const SECOND_AFTER_MS: i64 = 1000;

/// The monotonic clock in milliseconds; `clock_gettime` is async-signal-safe.
fn now_ms() -> i64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime fills a timespec we own.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec * 1000 + ts.tv_nsec / 1_000_000
}

/// Cancellation flag shared with catalog subprocesses.
pub(crate) static STOP: AtomicBool = AtomicBool::new(false);

/// Asks harness to stop, as a signal does; whether this was the first ask.
fn ask_to_stop() -> bool {
    STOP.store(true, Ordering::Relaxed);
    ASKED_AT
        .compare_exchange(0, now_ms().max(1), Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
}
/// Whether the card or the watch holds the terminal in raw mode.
static RAW: AtomicBool = AtomicBool::new(false);
/// What the handler needs for a second signal, set before it is installed.
static SAVED: OnceLock<Option<libc::termios>> = OnceLock::new();
static CODE: AtomicI32 = AtomicI32::new(0);
static TTY: AtomicBool = AtomicBool::new(false);
/// Set once harness is past the card, the prompt and the watch.
static DONE: AtomicBool = AtomicBool::new(false);
/// Set while a verdict given is being saved, its summary requested.
static SAVING: AtomicBool = AtomicBool::new(false);

/// How long harness has to end on its own once asked to stop.
const GRACE: std::time::Duration = std::time::Duration::from_secs(3);
/// How long a save may still take then: it takes the state lock up to
/// twice, and each wait lasts up to 5 s.
const SAVE_GRACE: std::time::Duration = std::time::Duration::from_secs(12);

/// Runs `f`, a save of what the human gave, so that the watchdog lets it
/// finish (within `SAVE_GRACE`) rather than lose it.
pub fn saving<T>(f: impl FnOnce() -> T) -> T {
    SAVING.store(true, Ordering::SeqCst);
    let r = f();
    SAVING.store(false, Ordering::SeqCst);
    r
}

/// Bracketed paste off, the cursor shown, and a new line.
const RESET: &[u8] = b"\x1b[?2004l\x1b[?25h\r\n";

/// Whether harness was asked to stop: the card, the prompt and the watch
/// end, and nothing more is asked.
pub fn asked_to_stop() -> bool {
    ASKED_AT.load(Ordering::SeqCst) != 0
}

/// The card and the watch say when they hold the terminal raw.
pub fn raw(on: bool) {
    RAW.store(on, Ordering::SeqCst);
}

extern "C" fn on_terminate(_: libc::c_int) {
    if ask_to_stop() {
        return;
    }
    // A second signal, a while after the first: no more waiting.
    if now_ms() - ASKED_AT.load(Ordering::SeqCst) > SECOND_AFTER_MS {
        restore_and_exit();
    }
}

/// Whether stdin, a terminal before the agent, has hung up.
fn hung_up() -> bool {
    if !matches!(SAVED.get(), Some(Some(_))) {
        return false;
    }
    let mut fd = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: poll on one descriptor, without waiting.
    unsafe { libc::poll(&mut fd, 1, 0) > 0 && fd.revents & libc::POLLHUP != 0 }
}

/// Restores the terminal as it was before the agent and exits with the
/// agent's code. Only async-signal-safe calls: tcsetattr, write, _exit.
fn restore_and_exit() -> ! {
    // SAFETY: the termios was saved for stdin before the agent ran.
    unsafe {
        if let Some(Some(t)) = SAVED.get() {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, t);
        }
        if TTY.load(Ordering::Relaxed) {
            let s: &[u8] = if RAW.load(Ordering::SeqCst) { RESET } else { b"\r\n" };
            libc::write(libc::STDERR_FILENO, s.as_ptr().cast(), s.len());
        }
        libc::_exit(CODE.load(Ordering::Relaxed));
    }
}

/// The actions of SIGTERM and SIGHUP that `on_terminate` replaced; `None`
/// for one left alone.
pub struct Terminate([Option<libc::sigaction>; 2]);

const SIGNALS: [libc::c_int; 2] = [libc::SIGTERM, libc::SIGHUP];

/// From here until `restore_terminate`, SIGTERM and SIGHUP ask harness to
/// stop; a second one, more than a second later, ends it with `code` after
/// restoring `termios`. A signal harness was started with ignored, under
/// `nohup` say, stays ignored, and a hangup of stdin then asks instead.
///
/// A watchdog bounds the wait: a terminal that hung up can keep a read spinning
/// where no flag is looked at (crossterm 0.29 retries a read that returns
/// nothing). If harness has not ended `GRACE` after the request, the watchdog
/// calls `give_up`, which starts the summaries of the verdicts saved, then
/// restores the terminal and exits with `code`; a save under way gets up to
/// `SAVE_GRACE` to finish.
pub fn on_terminate_exit(termios: Option<libc::termios>, code: i32, give_up: fn()) -> Terminate {
    let _ = SAVED.set(termios);
    CODE.store(code.clamp(0, 255), Ordering::Relaxed);
    TTY.store(std::io::IsTerminal::is_terminal(&std::io::stderr()), Ordering::Relaxed);
    // The watchdog never takes the signals: they go to the main thread, where
    // they interrupt a read.
    // SAFETY: blocking two signals in this thread for the spawn, then back.
    let mut mask: libc::sigset_t = unsafe { std::mem::zeroed() };
    let mut was: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut mask);
        libc::sigaddset(&mut mask, libc::SIGTERM);
        libc::sigaddset(&mut mask, libc::SIGHUP);
        libc::pthread_sigmask(libc::SIG_BLOCK, &mask, &mut was);
    }
    std::thread::spawn(move || {
        let tick = std::time::Duration::from_millis(50);
        while !asked_to_stop() {
            if DONE.load(Ordering::SeqCst) {
                return;
            }
            // A terminal that closes with SIGHUP ignored (nohup) sends nothing:
            // its hangup on stdin is the request then.
            if hung_up() {
                ask_to_stop();
                break;
            }
            std::thread::sleep(tick);
        }
        let asked = std::time::Instant::now();
        while asked.elapsed() < GRACE || (SAVING.load(Ordering::SeqCst) && asked.elapsed() < SAVE_GRACE) {
            if DONE.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(tick);
        }
        give_up();
        restore_and_exit();
    });
    // SAFETY: the mask this thread had.
    unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, &was, std::ptr::null_mut()) };
    let mut old: [Option<libc::sigaction>; 2] = [None, None];
    // SAFETY: sigaction with a handler that only makes async-signal-safe calls.
    unsafe {
        let mut new: libc::sigaction = std::mem::zeroed();
        new.sa_sigaction = on_terminate as *const () as libc::sighandler_t;
        // One handler at a time: a SIGHUP during a SIGTERM's waits for it.
        libc::sigemptyset(&mut new.sa_mask);
        libc::sigaddset(&mut new.sa_mask, libc::SIGTERM);
        libc::sigaddset(&mut new.sa_mask, libc::SIGHUP);
        for (i, sig) in SIGNALS.into_iter().enumerate() {
            let mut was: libc::sigaction = std::mem::zeroed();
            libc::sigaction(sig, std::ptr::null(), &mut was);
            if was.sa_sigaction == libc::SIG_IGN {
                continue;
            }
            libc::sigaction(sig, &new, std::ptr::null_mut());
            old[i] = Some(was);
        }
    }
    Terminate(old)
}

pub fn restore_terminate(old: Terminate) {
    DONE.store(true, Ordering::SeqCst);
    // SAFETY: putting back the actions `on_terminate_exit` saved.
    unsafe {
        for (sig, was) in SIGNALS.into_iter().zip(old.0) {
            if let Some(was) = was {
                libc::sigaction(sig, &was, std::ptr::null_mut());
            }
        }
    }
}

/// A line from stdin that a request to stop interrupts: `None` at the end of
/// input or when harness was asked to stop. Each wait for a byte lasts a
/// tenth of a second at most, so a request is seen whenever it comes; bytes
/// are read one by one from the descriptor, so nothing typed after the line
/// is kept in a buffer away from the shell.
pub fn read_line() -> std::io::Result<Option<String>> {
    read_line_until(asked_to_stop)
}

pub fn read_line_until(stop: impl Fn() -> bool) -> std::io::Result<Option<String>> {
    let mut bytes = Vec::new();
    loop {
        if stop() {
            return Ok(None);
        }
        let mut fd = libc::pollfd {
            fd: libc::STDIN_FILENO,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: poll on one descriptor, with a timeout.
        let ready = unsafe { libc::poll(&mut fd, 1, 100) };
        if ready < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        if ready == 0 {
            continue;
        }
        let mut b = [0u8; 1];
        // SAFETY: a read of one byte into a buffer of one byte.
        let n = unsafe { libc::read(libc::STDIN_FILENO, b.as_mut_ptr().cast(), 1) };
        match n {
            1 => {
                bytes.push(b[0]);
                if b[0] == b'\n' {
                    break;
                }
            }
            // The terminal hung up, maybe before its signal came: a request to
            // stop. Ctrl-D is an end of input without a hangup.
            0 if fd.revents & libc::POLLHUP != 0 => {
                ask_to_stop();
                return Ok(None);
            }
            0 if bytes.is_empty() => return Ok(None),
            0 => break,
            _ => {
                let e = std::io::Error::last_os_error();
                if e.kind() != std::io::ErrorKind::Interrupted {
                    return Err(e);
                }
            }
        }
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    /// A shell that interrupts itself: killed by the default, alive if ignored.
    fn self_interrupt() -> Command {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "kill -INT $$; exit 0"]);
        c
    }

    #[test]
    fn a_worker_started_with_signals_blocked_can_still_be_killed() {
        let status = std::thread::spawn(|| {
            // SAFETY: blocking two signals in this thread only, as the watchdog does.
            unsafe {
                let mut mask: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut mask);
                libc::sigaddset(&mut mask, libc::SIGTERM);
                libc::sigaddset(&mut mask, libc::SIGHUP);
                libc::pthread_sigmask(libc::SIG_BLOCK, &mask, std::ptr::null_mut());
            }
            let mut c = Command::new("/bin/sh");
            c.args(["-c", "kill -TERM $$; kill -INT $$; exit 0"]);
            detach_worker(&mut c);
            c.status().unwrap()
        })
        .join()
        .unwrap();
        assert_eq!(status.signal(), Some(libc::SIGTERM));
    }

    #[test]
    fn a_child_gets_the_interrupts_as_harness_found_them() {
        // Harness found them at their defaults: the child can be interrupted.
        let mut c = self_interrupt();
        give_interrupts(&mut c, Interrupts([libc::SIG_DFL, libc::SIG_DFL]));
        assert_eq!(c.status().unwrap().signal(), Some(libc::SIGINT));
        // Harness was started with them ignored, under nohup say: so is the child.
        let mut c = self_interrupt();
        give_interrupts(&mut c, Interrupts([libc::SIG_IGN, libc::SIG_IGN]));
        assert_eq!(c.status().unwrap().code(), Some(0));
    }
}
