//! Signals around the agent. While the agent runs, Ctrl-C and Ctrl-\ are its
//! keys: harness ignores them, from before the agent starts, and the agent
//! gets them as harness found them. After the agent exits, a SIGTERM or
//! SIGHUP during the card or the watch restores the terminal and ends
//! harness with the agent's exit code.

use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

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

/// A handler of harness means nothing after exec: the child gets the default.
fn own(h: libc::sighandler_t) -> libc::sighandler_t {
    if h == libc::SIG_IGN { h } else { libc::SIG_DFL }
}

/// What the handler needs, set before it is installed.
static SAVED: OnceLock<Option<libc::termios>> = OnceLock::new();
static CODE: AtomicI32 = AtomicI32::new(0);
static TTY: AtomicBool = AtomicBool::new(false);
/// The row the card's viewport starts at, counted from 0; -1 without a card.
static CARD_TOP: AtomicI32 = AtomicI32::new(-1);

/// Where the card is drawn, so a signal can clear it; `None` once it is gone.
pub fn card_at(top: Option<u16>) {
    CARD_TOP.store(top.map_or(-1, i32::from), Ordering::Relaxed);
}

/// `ESC [ <row> ; 1 H ESC [ J` into `buf`, without allocating.
fn clear_from(row: u32, buf: &mut [u8; 24]) -> usize {
    let mut digits = [0u8; 10];
    let mut n = 0;
    let mut r = row;
    loop {
        digits[n] = b'0' + (r % 10) as u8;
        n += 1;
        r /= 10;
        if r == 0 {
            break;
        }
    }
    let mut len = 0;
    for &b in b"\x1b[" {
        buf[len] = b;
        len += 1;
    }
    for i in (0..n).rev() {
        buf[len] = digits[i];
        len += 1;
    }
    for &b in b";1H\x1b[J" {
        buf[len] = b;
        len += 1;
    }
    len
}

/// Bracketed paste off, the cursor shown, and a new line.
const RESET: &[u8] = b"\x1b[?2004l\x1b[?25h\r\n";

extern "C" fn on_terminate(_: libc::c_int) {
    // Only async-signal-safe calls: tcsetattr, write and _exit.
    // SAFETY: the termios was saved for stdin before the agent ran.
    unsafe {
        if let Some(Some(t)) = SAVED.get() {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, t);
        }
        if TTY.load(Ordering::Relaxed) {
            let top = CARD_TOP.load(Ordering::Relaxed);
            if top >= 0 {
                let mut buf = [0u8; 24];
                let n = clear_from(top as u32 + 1, &mut buf);
                libc::write(libc::STDERR_FILENO, buf.as_ptr().cast(), n);
            }
            libc::write(libc::STDERR_FILENO, RESET.as_ptr().cast(), RESET.len());
        }
        libc::_exit(CODE.load(Ordering::Relaxed));
    }
}

/// The handlers of SIGTERM and SIGHUP that `on_terminate` replaced.
pub struct Terminate([libc::sigaction; 2]);

/// From here until `restore_terminate`, SIGTERM and SIGHUP restore the
/// terminal to `termios` and end harness with `code`. A detached summary
/// worker is not harness's child in the terminal's sense and goes on.
pub fn on_terminate_exit(termios: Option<libc::termios>, code: i32) -> Terminate {
    let _ = SAVED.set(termios);
    CODE.store(code.clamp(0, 255), Ordering::Relaxed);
    TTY.store(std::io::IsTerminal::is_terminal(&std::io::stderr()), Ordering::Relaxed);
    // SAFETY: sigaction with a handler that only makes async-signal-safe calls.
    unsafe {
        let mut new: libc::sigaction = std::mem::zeroed();
        new.sa_sigaction = on_terminate as *const () as libc::sighandler_t;
        libc::sigemptyset(&mut new.sa_mask);
        let mut old: [libc::sigaction; 2] = std::mem::zeroed();
        libc::sigaction(libc::SIGTERM, &new, &mut old[0]);
        libc::sigaction(libc::SIGHUP, &new, &mut old[1]);
        Terminate(old)
    }
}

pub fn restore_terminate(old: Terminate) {
    // SAFETY: putting back the actions `on_terminate_exit` saved.
    unsafe {
        libc::sigaction(libc::SIGTERM, &old.0[0], std::ptr::null_mut());
        libc::sigaction(libc::SIGHUP, &old.0[1], std::ptr::null_mut());
    }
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
    fn the_card_is_cleared_from_its_first_row() {
        let mut buf = [0u8; 24];
        let n = clear_from(1, &mut buf);
        assert_eq!(&buf[..n], b"\x1b[1;1H\x1b[J");
        let n = clear_from(u16::MAX as u32 + 1, &mut buf);
        assert_eq!(&buf[..n], b"\x1b[65536;1H\x1b[J");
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
