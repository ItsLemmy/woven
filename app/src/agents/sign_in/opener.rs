//! How a boxed sign-in's page comes to ilo (#4497). Claude Code opens its page with the program
//! `BROWSER` names (2.1.112's `cli.js`), which in its box is this opener: a script in the box's own
//! folder that writes the one address it's given to a pipe beside it, and does nothing else. ilo
//! reads that pipe once, takes the address only if it's the sign-in's own page, and shows it in a
//! private window. The address holds the sign-in's challenge and state, never its code: the code
//! comes back on the page's way back, from the browser to the program's own server, and never
//! through here.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The opener's and the pipe's names in the box's folder.
const PROGRAM: &str = "open-page";
const PIPE: &str = "page";

/// The opener. It refuses anything but one address on one line, and writes it beside itself.
const SCRIPT: &str = "#!/bin/sh\n\
[ \"$#\" = 1 ] && [ -n \"$1\" ] || exit 64\n\
case \"$1\" in *'\n'*) exit 65 ;; esac\n\
printf '%s\\n' \"$1\" > \"${0%/*}/page\"\n";

/// The longest address read.
const PAGE_MAX: usize = 8192;

/// Where Claude Code's sign-in pages are (2.1.112's `CLAUDE_AI_AUTHORIZE_URL` and
/// `CONSOLE_AUTHORIZE_URL`): no other page is opened.
const HOSTS: [&str; 2] = ["claude.com", "platform.claude.com"];

/// A boxed sign-in's opener, in its box's folder, and the pipe it writes to, held open both ways
/// so a read waits for a line and never sees an end.
pub(super) struct Opener {
    program: PathBuf,
    pipe: File,
}

impl Opener {
    /// The opener and its pipe in `folder`, the box's own, and the pipe's read side.
    pub(super) fn make(folder: &Path) -> io::Result<(Opener, File)> {
        let pipe = folder.join(PIPE);
        let named = std::ffi::CString::new(pipe.as_os_str().as_encoded_bytes())?;
        // SAFETY: a path the call reads and nothing else.
        if unsafe { libc::mkfifo(named.as_ptr(), 0o600) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let program = folder.join(PROGRAM);
        let mut script = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(&program)?;
        script.write_all(SCRIPT.as_bytes())?;
        drop(script);
        // Open for both, a pipe's open doesn't wait for the other side.
        let pipe = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&pipe)?;
        let read = pipe.try_clone()?;
        Ok((Opener { program, pipe }, read))
    }

    /// The opener, as `BROWSER` names it.
    pub(super) fn program(&self) -> &Path {
        &self.program
    }

    /// Ends a wait for its page that's still under way: an empty line, which the opener never
    /// writes.
    pub(super) fn close(&self) {
        _ = (&self.pipe).write_all(b"\n");
    }
}

/// How a wait for the page ended.
#[derive(Debug, PartialEq)]
pub(super) enum Waited {
    /// The line the opener wrote, unchecked.
    Page(String),
    /// The sign-in ended first.
    Closed,
    /// Nothing came in time, or what came was no line.
    Nothing,
}

/// Waits up to `wait` for the first line on `pipe`.
pub(super) fn wait(mut pipe: File, wait: Duration) -> Waited {
    let deadline = Instant::now() + wait;
    let mut line = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let mut ready = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let millis = left.as_millis().min(i32::MAX as u128) as i32;
        // SAFETY: one pollfd, which the call writes.
        let polled = unsafe { libc::poll(&mut ready, 1, millis) };
        if polled < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        if polled <= 0 {
            return Waited::Nothing;
        }
        let mut read = [0u8; 1024];
        let got = match pipe.read(&mut read) {
            Ok(0) | Err(_) => return Waited::Nothing,
            Ok(got) => got,
        };
        line.extend_from_slice(&read[..got]);
        if let Some(end) = line.iter().position(|byte| *byte == b'\n') {
            line.truncate(end);
            return match String::from_utf8(line) {
                Ok(line) if line.is_empty() => Waited::Closed,
                Ok(line) => Waited::Page(line),
                Err(_) => Waited::Nothing,
            };
        }
        if line.len() > PAGE_MAX {
            return Waited::Nothing;
        }
    }
}

/// Whether `line` is a sign-in page of Claude's, to open: an https address on one of its hosts,
/// with no account or port in it.
pub(super) fn page(line: &str) -> bool {
    let Ok(url) = url::Url::parse(line) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some_and(|host| HOSTS.contains(&host))
}

#[cfg(test)]
mod tests;
