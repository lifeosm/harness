//! Bounded, cancellable metadata queries. No inherited terminal or launcher token.
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};

pub struct Query<'a> {
    child: Child,
    reader: BufReader<ChildStdout>,
    deadline: Instant,
    stop: &'a AtomicBool,
}

impl<'a> Query<'a> {
    pub fn new(bin: &str, args: &[&str], stop: &'a AtomicBool) -> Result<Self> {
        let mut cmd = crate::invocation::local_command(bin, std::path::Path::new("/"))?;
        cmd.args(args)
            .env_remove("HARNESS_TOKEN")
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for key in crate::hook::MARKERS {
            cmd.env_remove(key);
        }
        let mut child = cmd.spawn().context("CLI unavailable")?;
        let reader = BufReader::new(child.stdout.take().unwrap());
        let query = Self {
            reader,
            child,
            deadline: Instant::now() + Duration::from_secs(8),
            stop,
        };
        let fd = query.reader.get_ref().as_raw_fd();
        // SAFETY: this is our pipe's live read descriptor, owned for the duration of the query.
        if unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) } == -1 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(query)
    }
    pub fn restart_budget(&mut self) {
        self.deadline = Instant::now() + Duration::from_secs(8);
    }
    fn check(&self) -> Result<()> {
        ensure!(!self.stop.load(Ordering::Relaxed), "Cancelled");
        ensure!(Instant::now() < self.deadline, "Metadata request timed out");
        Ok(())
    }
    pub fn send(&mut self, v: serde_json::Value) -> Result<()> {
        self.check()?;
        let request = format!("{v}\n");
        ensure!(request.len() <= 4096, "Unexpected cursor length");
        self.child.stdin.as_mut().unwrap().write_all(request.as_bytes())?;
        Ok(())
    }
    pub fn line(&mut self) -> Result<Option<Vec<u8>>> {
        const MAX: usize = 8 << 20;
        let mut line = Vec::new();
        loop {
            self.check()?;
            let n = MAX + 1 - line.len();
            match self.reader.by_ref().take(n as u64).read_until(b'\n', &mut line) {
                Ok(_) => {
                    ensure!(line.len() <= MAX, "Metadata response too large");
                    return Ok((!line.is_empty()).then_some(line));
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(8)),
                Err(e) => return Err(e.into()),
            }
        }
    }
}

impl Drop for Query<'_> {
    fn drop(&mut self) {
        self.child.stdin.take();
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub fn output(bin: &str, args: &[&str], stop: &AtomicBool) -> Result<String> {
    let mut query = Query::new(bin, args, stop)?;
    query.child.stdin.take();
    let mut bytes = Vec::new();
    while let Some(line) = query.line()? {
        ensure!(bytes.len() + line.len() <= 8 << 20, "Metadata response too large");
        bytes.extend(line);
    }
    loop {
        query.check()?;
        if let Some(status) = query.child.try_wait()? {
            ensure!(status.success(), "{bin} could not check active sessions");
            return Ok(String::from_utf8(bytes)?);
        }
        std::thread::sleep(Duration::from_millis(8))
    }
}
