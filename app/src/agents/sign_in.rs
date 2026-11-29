//! Signing in to a task CLI and out of it, from Settings › Agents and first run (#4100). ilo starts
//! the CLI's own sign-in, as its maker ships it, and waits for the CLI to say it's done: it never
//! reads, receives or keeps a password, a token or a code. Claude Code's `claude auth login` gets
//! no input, so it can't be handed a code. Where its runs are boxed it runs in a box of its own
//! (#4497), whose one connection in is its own server on this computer, where its page comes back
//! with the code from the browser, and whose page comes to ilo by its opener (opener.rs); it keeps
//! its sign-in in its home's one file a boxed run reads. Elsewhere it opens its page in the
//! default browser itself. Codex's app-server gives the page's address. Either page opens in a tab
//! of a private window, which keeps nothing of it, and no log names it. A failure's words show in
//! the row only where `said` keeps them, and no line either CLI writes is kept whole or logged.
//!
//! Each ends on its own: Claude's command as it exits, which a thread waits on, and Codex's as its
//! app-server says the sign-in completed. The one wait with an end of its own is a boxed sign-in's
//! for its page, once, as it starts (`OPEN_WAIT`).

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use futures::channel::mpsc::UnboundedSender;
use gpui::{AppContext, Context};
use serde_json::{Value, json};

use super::Agents;
use super::runner::Cli;
use super::wall::Runs;
use crate::child::command;

#[cfg(unix)]
mod opener;

/// What a sign-in under way tells the Agents.
#[derive(Debug, PartialEq)]
pub enum Heard {
    /// Codex's page, for a sign-in window of its own. Its address is the CLI's: never logged, and
    /// not kept once opened.
    Page(String),
    Ended(Ended),
}

/// How a sign-in ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    /// The CLI says it's done; whether it's signed in is asked again.
    Done,
    /// It ended without, in its words where `said` keeps them.
    Failed(Option<String>),
    /// The user cancelled it.
    Cancelled,
}

/// A sign-in under way. Dropping it ends it, as quitting does.
pub trait Session: Send {
    fn cancel(&mut self);
    /// Whether its page opens in a private window here, where it says it's waiting (FR19).
    fn opens_here(&self) -> bool {
        false
    }
}

/// Starts `cli`'s own sign-in with `program` on `path`, where its runs start as `runs` says
/// (wall.rs), which tells `heard` what it hears. Claude Code signs in inside a box of its own where
/// its runs are boxed, and where they don't run it doesn't: never outside a box that could be
/// (#4497).
pub fn start(
    cli: Cli,
    program: &Path,
    path: Option<&str>,
    runs: Runs,
    heard: UnboundedSender<Heard>,
) -> std::io::Result<Box<dyn Session>> {
    match (cli, runs) {
        #[cfg(unix)]
        (Cli::Claude, Runs::Boxed) => Ok(Box::new(Claude::boxed(program, path, heard)?)),
        (Cli::Claude, Runs::Unboxed) => Ok(Box::new(Claude::start(program, path, heard)?)),
        (Cli::Claude, _) => Err(std::io::ErrorKind::Unsupported.into()),
        (Cli::Codex, _) => Ok(Box::new(Codex::start(program, path, heard)?)),
    }
}

/// Signs `cli` out, everywhere it's used, as its own command does. Blocks: runs the CLI.
///
/// A sign-in from its box (`kept`, its file) is woven's alone: Sign Out removes that file and runs
/// no program, so a sign-in of the user's own elsewhere stays (AP6, #4497).
pub fn sign_out(
    cli: Cli,
    program: &Path,
    path: Option<&str>,
    kept: Option<&Path>,
) -> Result<(), Option<String>> {
    if let Some(file) = kept {
        return match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(said(&error.to_string()))
            }
            _ => Ok(()),
        };
    }
    match cli {
        Cli::Claude => {
            let mut logout = cli_command(program, path);
            logout
                .args(["auth", "logout"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            let output = spawn(&mut logout)
                .and_then(|child| child.wait_with_output())
                .map_err(|_| None)?;
            match output.status.success() {
                true => Ok(()),
                false => Err(last_said(&output.stderr[..])),
            }
        }
        Cli::Codex => codex_sign_out(program, path),
    }
}

/// The words of a CLI's line, for the row: its sentences up to the first that might hold what a
/// sign-in carries, None if that's the first. An address can hold a code or a sign-in's state, and
/// anything token-shaped, such as a path, or a word mixing letters and digits, as a one-time code
/// is, might be one. Never logged, and kept only while the row shows it.
pub fn said(line: &str) -> Option<String> {
    let line: String = line.chars().filter(|c| !c.is_control()).collect();
    let mut kept = String::new();
    for sentence in line.trim().split_inclusive(". ") {
        if !plain(sentence) {
            break;
        }
        kept.push_str(sentence);
    }
    let line = kept.trim();
    if line.is_empty() {
        return None;
    }
    const MOST: usize = 160;
    Some(match line.char_indices().nth(MOST) {
        Some((cut, _)) => format!("{}…", line[..cut].trim_end()),
        None => line.to_string(),
    })
}

/// Whether `words` hold none of what `said` keeps out.
fn plain(words: &str) -> bool {
    if words.contains("://") || words.contains("www.") {
        return false;
    }
    let token_char = |c: char| c.is_ascii_alphanumeric() || "-_.~+/=".contains(c);
    let mut run = 0;
    for c in words.chars() {
        run = if token_char(c) { run + 1 } else { 0 };
        if run >= 24 {
            return false;
        }
    }
    !words.split_whitespace().any(|word| {
        let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        word.len() >= 6
            && word.chars().any(|c| c.is_ascii_digit())
            && word.chars().any(|c| c.is_ascii_alphabetic())
    })
}

/// The last line of `output` that `said` keeps.
fn last_said(output: impl Read) -> Option<String> {
    let lines = BufReader::new(output).lines().map_while(Result::ok);
    lines
        .filter(|line| !line.trim().is_empty())
        .last()
        .and_then(|line| said(&line))
}

/// The tabs a sign-in's page is in, whose addresses no log line names (`quiet`).
static QUIET: Mutex<Option<HashMap<u64, String>>> = Mutex::new(None);

/// Whether `tab` shows a sign-in's page: what it loads isn't logged, as a sign-in's addresses can
/// hold its code or a token.
pub fn quiet(tab: u64) -> bool {
    OPENING.get() || (QUIET.lock().unwrap().as_ref()).is_some_and(|tabs| tabs.contains_key(&tab))
}

thread_local! {
    /// Whether a sign-in's page is opening on this thread, before its tab is known: every tab is
    /// quiet meanwhile, so what the core reports of it as it opens names none of its address.
    static OPENING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Opens a sign-in's page with `open`, quiet from before its tab is known (`OPENING`) and after,
/// its tab titled `title`.
fn open_quietly(title: String, open: impl FnOnce() -> Option<(u64, u64)>) -> Option<(u64, u64)> {
    OPENING.set(true);
    let page = open();
    if let Some((tab, _)) = page {
        set_quiet(tab, Some(title));
    }
    OPENING.set(false);
    page
}

/// The title `tab` shows while it shows a sign-in's page, in place of the page's own.
pub fn quiet_title(tab: u64) -> Option<String> {
    (QUIET.lock().unwrap().as_ref()).and_then(|tabs| tabs.get(&tab).cloned())
}

/// What a log line says of `text`, an address, a title or a link from `tab`'s page: nothing of it
/// while the tab shows a sign-in's page, whose title can be its address and whose links its host.
pub fn logged(tab: u64, text: &str) -> &str {
    match quiet(tab) {
        true => "(a sign-in's page)",
        false => text,
    }
}

/// set_quiet, for the shell's tests of a sign-in window, which no Agents open: on, titled as
/// Claude's is.
#[cfg(test)]
pub fn set_quiet_for_test(tab: u64, on: bool) {
    set_quiet(tab, on.then(|| sign_in_title(Cli::Claude)));
}

/// Makes `tab` a sign-in's, with `title` as its title, or with None no longer one.
pub(super) fn set_quiet(tab: u64, title: Option<String>) {
    let mut tabs = QUIET.lock().unwrap();
    let tabs = tabs.get_or_insert_default();
    match title {
        Some(title) => tabs.insert(tab, title),
        None => tabs.remove(&tab),
    };
}

/// `program`, on `path` if given, as the look runs it.
fn cli_command(program: &Path, path: Option<&str>) -> Command {
    let mut cli = command(program);
    if let Some(path) = path {
        cli.env("PATH", path);
    }
    cli
}

/// Starts `cli`. In the tests, only a stand-in in the test's own folder: no test may start this
/// computer's Claude Code or Codex, whose sign-in the computer's own agents run on.
pub(super) fn spawn(cli: &mut Command) -> std::io::Result<Child> {
    #[cfg(test)]
    {
        let program = Path::new(cli.get_program());
        assert!(
            program.starts_with(std::env::temp_dir()),
            "a test may start only a stand-in in its folder, not {}",
            program.display()
        );
        // A stand-in written a moment ago can still be open in a child another test forked and
        // hasn't yet exec'd, and Linux won't run a file open for writing (#4180).
        for _ in 0..100 {
            match cli.spawn() {
                Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(10))
                }
                spawned => return spawned,
            }
        }
    }
    cli.spawn()
}

/// Claude Code's sign-in: `claude auth login`, its input closed, its output unread, and its errors'
/// last line kept, through `said`, for the row if it fails. Boxed, it's in a box of its own until
/// it ends, and its page comes to ilo by its opener.
struct Claude {
    process: Arc<Process>,
    cancelled: Arc<AtomicBool>,
    end: Report,
}

/// The sign-in's program, until it's reaped.
struct Process {
    pid: u32,
    /// Whether it's a box's, whose group is ended whole.
    boxed: bool,
    /// Set as the command ends, after which its id may be another program's.
    ended: Mutex<bool>,
}

impl Process {
    /// Ends it if it hasn't ended, first doing `before`, and says whether it had.
    fn stop(&self, before: impl FnOnce()) -> bool {
        let ended = self.ended.lock().unwrap();
        if !*ended {
            before();
            #[cfg(unix)]
            if self.boxed {
                use super::wall::leftovers::System;
                super::wall::leftovers::Os.end_group(self.pid);
            }
            end_process(self.pid);
        }
        *ended
    }
}

/// Tells the Agents how a sign-in ended, once: the first to know does.
#[derive(Clone)]
struct Report {
    heard: UnboundedSender<Heard>,
    told: Arc<AtomicBool>,
}

impl Report {
    fn new(heard: UnboundedSender<Heard>) -> Report {
        let told = Arc::new(AtomicBool::new(false));
        Report { heard, told }
    }

    fn ended(&self, end: Ended) {
        if !self.told.swap(true, Ordering::SeqCst) {
            _ = self.heard.unbounded_send(Heard::Ended(end));
        }
    }

    /// Its page, unless it has ended.
    fn page(&self, page: String) {
        if !self.told.load(Ordering::SeqCst) {
            _ = self.heard.unbounded_send(Heard::Page(page));
        }
    }
}

/// What a boxed sign-in holds until its program ends: its box, the folder it was made in, the
/// system's word to come that the program rose inside it, the program's input, which the
/// launcher's rules went into and which closes once it has, and the opener its page comes by.
#[cfg(unix)]
struct Boxed {
    wall: super::wall::Wall,
    folder: std::path::PathBuf,
    rising: Option<super::wall::launch::Rising>,
    input: Option<std::process::ChildStdin>,
    opener: opener::Opener,
}

#[cfg(unix)]
impl Boxed {
    /// Waits for the program to rise inside the box, then closes its input, as an unboxed one's
    /// is closed from the start.
    fn rise(&mut self, pid: u32) -> Result<(), super::wall::WallRefused> {
        let risen = self.rising.take().map_or(Ok(()), |rising| rising.risen());
        risen.and_then(|()| self.wall.control(pid))?;
        self.input.take();
        Ok(())
    }

    /// After its program is reaped: its opener's wait ends, what it left running is ended, and
    /// the box goes with its folder.
    fn close(self) {
        self.opener.close();
        _ = self.wall.sweep_after();
        drop(self.wall);
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// What a boxed sign-in that can't open its page says on its row, beside Try Again (SI4, #4497).
pub(crate) const COULDNT_OPEN: &str = "Sign-in page didn't load";

/// How long a boxed sign-in's page may take to come by its opener before it ends with
/// `COULDNT_OPEN`: a program that opens it another way, which the box refuses, would wait for it
/// for good. Once, as it starts.
const OPEN_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

impl Claude {
    fn start(
        program: &Path,
        path: Option<&str>,
        heard: UnboundedSender<Heard>,
    ) -> std::io::Result<Claude> {
        let mut login = cli_command(program, path);
        login
            .args(["auth", "login"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let child = spawn(&mut login)?;
        Ok(Claude::over(child, None, heard))
    }

    /// The sign-in in its own box (#4497): `claude auth login` in a box with none of ilo's tools,
    /// in a folder of its own that goes with it. Its server for the page's way back is the one
    /// connection the box takes, and the page it opens comes to ilo by its opener, for a private
    /// window. It writes its sign-in in its home as a boxed run reads it, and nothing else there.
    #[cfg(unix)]
    fn boxed(
        program: &Path,
        path: Option<&str>,
        heard: UnboundedSender<Heard>,
    ) -> std::io::Result<Claude> {
        use super::runner::{CLAUDE_TMP, CLAUDE_WALLED, PROXY};
        use super::wall;
        static STARTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let at = STARTS.fetch_add(1, Ordering::Relaxed);
        let name = format!("ilo-sign-in-{}-{at}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let mut builder = std::fs::DirBuilder::new();
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&folder)?;
        let made = (|| {
            let folder = std::fs::canonicalize(&folder)?;
            let refused = |_| std::io::Error::other("the sign-in's box wasn't put up");
            let wall = wall::for_sign_in(Cli::Claude, program, &folder).map_err(refused)?;
            let tmp = (wall.tmp().map(Path::to_path_buf)).ok_or(std::io::ErrorKind::NotFound)?;
            let (opener, page) = opener::Opener::make(&tmp)?;
            let mut login = wall.command(program);
            login.current_dir(&folder).env(CLAUDE_TMP, &tmp);
            if let Some(port) = wall.port() {
                let proxy = format!("http://127.0.0.1:{port}");
                login.envs(PROXY.map(|name| (name, proxy.clone())));
            }
            login
                .envs(CLAUDE_WALLED.map(|name| (name, "1")))
                .envs(wall::claude_sets())
                .env(wall::OPENER, opener.program())
                .args(["auth", "login"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            if let Some(path) = path {
                login.env("PATH", path);
            }
            let (mut child, rising) = wall.start(&mut login)?;
            let input = child.stdin.take();
            let boxed = Boxed {
                wall,
                folder: folder.clone(),
                rising,
                input,
                opener,
            };
            Ok((child, boxed, page))
        })();
        let (child, boxed, page) = match made {
            Ok(made) => made,
            Err(error) => {
                _ = std::fs::remove_dir_all(&folder);
                return Err(error);
            }
        };
        let claude = Claude::over(child, Some(boxed), heard);
        // Its page, once, from its opener alone, and only where its sign-in is.
        std::thread::spawn({
            let (process, end) = (claude.process.clone(), claude.end.clone());
            move || match opener::wait(page, OPEN_WAIT) {
                opener::Waited::Page(line) if opener::page(&line) => end.page(line),
                // Ended first, as it says.
                opener::Waited::Closed => {}
                _ => {
                    end.ended(Ended::Failed(Some(COULDNT_OPEN.into())));
                    process.stop(|| {});
                }
            }
        });
        Ok(claude)
    }

    /// The sign-in by `child`, started, whose errors are piped, and boxed in `boxed` if given.
    fn over(
        mut child: Child,
        #[cfg(unix)] boxed: Option<Boxed>,
        #[cfg(not(unix))] boxed: Option<std::convert::Infallible>,
        heard: UnboundedSender<Heard>,
    ) -> Claude {
        let process = Arc::new(Process {
            pid: child.id(),
            boxed: boxed.is_some(),
            ended: Mutex::new(false),
        });
        let errors = child.stderr.take().expect("piped");
        // The last kept line, read as it comes, and the end of its errors, which a program the
        // command started, such as a browser, may hold open past the command's own end.
        let last = Arc::new(Mutex::new(None));
        let (read, all_read) = std::sync::mpsc::channel::<()>();
        std::thread::spawn({
            let last = last.clone();
            move || {
                let _read = read;
                for line in BufReader::new(errors).lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        *last.lock().unwrap() = said(&line);
                    }
                }
            }
        });
        let cancelled = Arc::new(AtomicBool::new(false));
        let end = Report::new(heard);
        std::thread::spawn({
            let (process, cancelled, end) = (process.clone(), cancelled.clone(), end.clone());
            move || {
                #[cfg(unix)]
                let boxed = boxed.map(|mut boxed| {
                    // Not inside its box, it's ended, and fails as any that can't start.
                    if boxed.rise(process.pid).is_err() {
                        _ = child.kill();
                    }
                    boxed
                });
                let status = child.wait();
                *process.ended.lock().unwrap() = true;
                #[cfg(unix)]
                if let Some(boxed) = boxed {
                    boxed.close();
                }
                #[cfg(not(unix))]
                drop(boxed);
                match status {
                    _ if cancelled.load(Ordering::SeqCst) => end.ended(Ended::Cancelled),
                    Ok(status) if status.success() => end.ended(Ended::Done),
                    _ => {
                        // Its words come once its errors are all read. Cancel ends the wait.
                        _ = all_read.recv();
                        end.ended(Ended::Failed(last.lock().unwrap().take()));
                    }
                }
            }
        });
        Claude {
            process,
            cancelled,
            end,
        }
    }

    fn end(&self) {
        let ended = self
            .process
            .stop(|| self.cancelled.store(true, Ordering::SeqCst));
        // It failed, and its words are still coming.
        if ended {
            self.end.ended(Ended::Cancelled);
        }
    }
}

impl Session for Claude {
    fn cancel(&mut self) {
        self.end();
    }

    fn opens_here(&self) -> bool {
        self.process.boxed
    }
}

impl Drop for Claude {
    fn drop(&mut self) {
        self.end();
    }
}

/// Ends the program `pid`, which hasn't been waited for: on Windows with the programs an npm shim
/// started for it, but not theirs, as the browser the sign-in opened may be one.
pub(super) fn end_process(pid: u32) {
    #[cfg(unix)]
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
    #[cfg(windows)]
    windows_end(pid);
}

#[cfg(windows)]
fn windows_end(pid: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    let terminate = |pid: u32| unsafe {
        let process = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !process.is_null() {
            TerminateProcess(process, 1);
            CloseHandle(process);
        }
    };
    let mut children = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot != INVALID_HANDLE_VALUE {
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snapshot, &mut entry) != 0;
            while more {
                if entry.th32ParentProcessID == pid {
                    children.push(entry.th32ProcessID);
                }
                more = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
    }
    terminate(pid);
    children.into_iter().for_each(terminate);
}

/// The ids of Codex's requests.
const INITIALIZE: u64 = 1;
const LOGIN: u64 = 2;
const CANCEL: u64 = 3;
const LOGOUT: u64 = 4;

/// Codex's input, which closing ends it.
type Input = Arc<Mutex<Option<Box<dyn Write + Send>>>>;

/// Codex's sign-in, on an app-server of its own: initialize, then `account/login/start`, whose
/// answer has the page's address, then `account/login/completed`. Closing its input ends the
/// server, and with it the sign-in and the listener its page comes back to.
struct Codex {
    input: Input,
    login: Arc<Mutex<Option<String>>>,
    cancelled: Arc<AtomicBool>,
    /// The server's id, while it may still run.
    pid: Option<u32>,
    ended: Arc<Mutex<bool>>,
}

/// Writes `message` to Codex, unless its input has closed.
fn say(input: &Mutex<Option<Box<dyn Write + Send>>>, message: &Value) -> bool {
    let mut input = input.lock().unwrap();
    let Some(input) = input.as_mut() else {
        return false;
    };
    writeln!(input, "{message}")
        .and_then(|_| input.flush())
        .is_ok()
}

fn initialize() -> Value {
    json!({
        "id": INITIALIZE,
        "method": "initialize",
        "params": {
            "clientInfo": { "name": env!("APP_NAME").to_lowercase(), "title": env!("APP_NAME"), "version": env!("CARGO_PKG_VERSION") },
            "capabilities": { "experimentalApi": true },
        },
    })
}

/// Codex's app-server with its input and output piped and its errors dropped, in its home of
/// ilo's: it signs in and out there, never in the user's (codex.rs `home`).
fn app_server(program: &Path, path: Option<&str>) -> std::io::Result<Child> {
    let home = super::codex::made_home()?;
    let mut server = cli_command(program, path);
    server
        .arg("app-server")
        .env(super::codex::HOME_VAR, home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    spawn(&mut server)
}

/// What one line from Codex says to a sign-in: the line is read for these and dropped.
#[derive(Debug, PartialEq)]
enum Line {
    Initialized,
    /// login/start's answer: its id and the page.
    Started {
        login: String,
        page: String,
    },
    /// login/start refused, in its words.
    Refused(Option<String>),
    Completed {
        login: Option<String>,
        ok: bool,
        said: Option<String>,
    },
    Other,
}

fn https(page: &str) -> bool {
    url::Url::parse(page).is_ok_and(|url| url.scheme() == "https" && url.host().is_some())
}

fn read_line(line: &str) -> Line {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Line::Other;
    };
    let text = |value: Option<&Value>| value.and_then(Value::as_str).map(String::from);
    let id = message.get("id").and_then(Value::as_u64);
    match (id, message.get("method").and_then(Value::as_str)) {
        (Some(INITIALIZE), None) => Line::Initialized,
        (Some(LOGIN), None) => match (
            text(message.pointer("/result/loginId")),
            text(message.pointer("/result/authUrl")),
        ) {
            // Only a web page of its own, which the sign-in window shows as any.
            (Some(login), Some(page)) if https(&page) => Line::Started { login, page },
            _ => Line::Refused(text(message.pointer("/error/message")).and_then(|m| said(&m))),
        },
        (None, Some("account/login/completed")) => Line::Completed {
            login: text(message.pointer("/params/loginId")),
            ok: message.pointer("/params/success").and_then(Value::as_bool) == Some(true),
            said: text(message.pointer("/params/error")).and_then(|error| said(&error)),
        },
        _ => Line::Other,
    }
}

impl Codex {
    fn start(
        program: &Path,
        path: Option<&str>,
        heard: UnboundedSender<Heard>,
    ) -> std::io::Result<Codex> {
        let mut child = app_server(program, path)?;
        let output = child.stdout.take().expect("piped");
        let input: Box<dyn Write + Send> = Box::new(child.stdin.take().expect("piped"));
        Ok(Codex::over(output, input, Some(child), heard))
    }

    /// The sign-in on the server whose output is `output` and input `input`: `child`, or in the
    /// tests, a stand-in on this computer's every system.
    fn over(
        output: impl Read + Send + 'static,
        input: Box<dyn Write + Send>,
        child: Option<Child>,
        heard: UnboundedSender<Heard>,
    ) -> Codex {
        let pid = child.as_ref().map(Child::id);
        let input: Input = Arc::new(Mutex::new(Some(input)));
        let login = Arc::new(Mutex::new(None::<String>));
        let cancelled = Arc::new(AtomicBool::new(false));
        let ended = Arc::new(Mutex::new(false));
        say(&input, &initialize());
        std::thread::spawn({
            let (input, login, cancelled, ended) = (
                input.clone(),
                login.clone(),
                cancelled.clone(),
                ended.clone(),
            );
            move || {
                let mut end = None;
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    match read_line(&line) {
                        Line::Initialized => {
                            say(&input, &json!({ "method": "initialized" }));
                            say(&input, &login_start());
                        }
                        Line::Started { login: id, page } => {
                            *login.lock().unwrap() = Some(id);
                            _ = heard.unbounded_send(Heard::Page(page));
                        }
                        Line::Refused(said) => {
                            end = Some(Ended::Failed(said));
                            break;
                        }
                        Line::Completed {
                            login: id,
                            ok,
                            said,
                        } => {
                            if id.is_some() && id != *login.lock().unwrap() {
                                continue;
                            }
                            end = Some(match ok {
                                true => Ended::Done,
                                false => Ended::Failed(said),
                            });
                            break;
                        }
                        Line::Other => {}
                    }
                }
                // Its input closing ends it, and its listener with it.
                input.lock().unwrap().take();
                if let Some(mut child) = child {
                    _ = child.wait();
                }
                *ended.lock().unwrap() = true;
                let end = match end {
                    _ if cancelled.load(Ordering::SeqCst) => Ended::Cancelled,
                    Some(end) => end,
                    None => Ended::Failed(None),
                };
                _ = heard.unbounded_send(Heard::Ended(end));
            }
        });
        Codex {
            input,
            login,
            cancelled,
            pid,
            ended,
        }
    }
}

impl Session for Codex {
    fn opens_here(&self) -> bool {
        true
    }

    fn cancel(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(login) = self.login.lock().unwrap().clone() {
            say(
                &self.input,
                &json!({ "id": CANCEL, "method": "account/login/cancel", "params": { "loginId": login } }),
            );
        }
        self.input.lock().unwrap().take();
    }
}

impl Drop for Codex {
    fn drop(&mut self) {
        self.cancel();
        // A server that doesn't end as its input closes ends with ilo all the same.
        let ended = self.ended.lock().unwrap();
        if let Some(pid) = self.pid
            && !*ended
        {
            end_process(pid);
        }
    }
}

/// Codex's `account/login/start`, asking it to end on OpenAI's page, whose address holds no token,
/// where its own would hold the account's identity token. Codex since 0.144.0 takes it; an older
/// one leaves it out, and its page, in its sign-in window, is kept nowhere either way (#4497).
fn login_start() -> Value {
    json!({
        "id": LOGIN,
        "method": "account/login/start",
        "params": { "type": "chatgpt", "useHostedLoginSuccessPage": true, "appBrand": "codex" },
    })
}

/// The longest Codex's sign-out may take to answer before its server is ended.
const SIGN_OUT_MOST: std::time::Duration = if cfg!(test) {
    std::time::Duration::from_secs(2)
} else {
    std::time::Duration::from_secs(30)
};

/// Codex's `account/logout`, on an app-server of its own, which ends once it answers.
fn codex_sign_out(program: &Path, path: Option<&str>) -> Result<(), Option<String>> {
    let mut child = app_server(program, path).map_err(|_| None)?;
    let output = child.stdout.take().expect("piped");
    let input: Box<dyn Write + Send> = Box::new(child.stdin.take().expect("piped"));
    let (answered, answer) = std::sync::mpsc::channel();
    let asked = std::thread::Builder::new()
        .name("codex-sign-out".into())
        .spawn(move || _ = answered.send(log_out_over(output, input)));
    // One that doesn't answer in time is ended, before it's reaped, and didn't sign out.
    let answer = match asked
        .ok()
        .and_then(|_| answer.recv_timeout(SIGN_OUT_MOST).ok())
    {
        Some(answer) => answer,
        None => {
            _ = child.kill();
            Err(None)
        }
    };
    _ = child.wait();
    answer
}

/// `account/logout` on the server whose output is `output` and input `input`, whose input closes
/// once it answers.
fn log_out_over(output: impl Read, input: Box<dyn Write + Send>) -> Result<(), Option<String>> {
    let input = Mutex::new(Some(input));
    say(&input, &initialize());
    let mut answer = Err(None);
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match message.get("id").and_then(Value::as_u64) {
            Some(INITIALIZE) => {
                say(&input, &json!({ "method": "initialized" }));
                say(&input, &json!({ "id": LOGOUT, "method": "account/logout" }));
            }
            Some(LOGOUT) => {
                answer = match message.get("error") {
                    None => Ok(()),
                    Some(error) => {
                        Err((error.get("message").and_then(Value::as_str)).and_then(said))
                    }
                };
                break;
            }
            _ => {}
        }
    }
    input.lock().unwrap().take();
    answer
}

/// What an assistant's row says of its sign-in, beside what was last found of it (`Agents::found`).
/// Held for the window only: never saved, sent or logged.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Row {
    #[default]
    Idle,
    /// Its program is being installed, its sign-in to start once it's found (install.rs).
    Installing,
    /// The install ended without it, for the reason its line gives where one is known.
    InstallFailed(Option<String>),
    SigningIn,
    SigningOut,
    /// The last sign-in or sign-out ended without, in the CLI's words where `said` kept them.
    Failed(Option<String>),
    /// The user closed the last sign-in's window, which cancelled it.
    Closed,
}

/// A sign-in under way.
struct Running {
    session: Box<dyn Session>,
    /// Whether its page opens in a private window here (`Session::opens_here`).
    here: bool,
    /// Codex's page's tab and window, once open.
    page: Option<(u64, u64)>,
    /// Whether the user closed its window, which ends it.
    closed: bool,
    _heard: gpui::Task<()>,
}

/// An install under way, which the sign-in follows.
struct Installing {
    session: Box<dyn Session>,
    _ended: gpui::Task<()>,
}

/// The sign-ins under way and what each row says, by CLI.
#[derive(Default)]
pub struct SignIns {
    running: HashMap<Cli, Running>,
    rows: HashMap<Cli, Row>,
    installing: HashMap<Cli, Installing>,
    /// Installed, waiting on the look that finds the program to sign in with.
    looking_after_install: HashSet<Cli>,
    /// The programs ilo installed, as it noted at the time: saved, so Settings › Models says so
    /// for as long as each is there (AS6).
    pub(super) installed: HashSet<Cli>,
    /// The sign-ins whose page opens as a tab here, the browser being the computer's default as
    /// each started (FR19).
    in_a_tab: HashSet<Cli>,
}

impl Agents {
    /// What `cli`'s row says of its sign-in.
    pub fn sign_in_row(&self, cli: Cli) -> Row {
        let rows = &self.tasks.sign_ins.rows;
        rows.get(&cli).cloned().unwrap_or_default()
    }

    /// Starts `cli`'s own sign-in, from its row: Claude Code's opens its page in the default
    /// browser itself, and Codex's in a sign-in window here. One at a time for each.
    /// Where its program isn't on the computer and its maker's installer is known, the press is
    /// Install and Sign In: the install, then the sign-in at once.
    pub fn sign_in(&mut self, cli: Cli, cx: &mut Context<Self>) {
        let sign_ins = &self.tasks.sign_ins;
        if sign_ins.running.contains_key(&cli)
            || sign_ins.installing.contains_key(&cli)
            || sign_ins.looking_after_install.contains(&cli)
        {
            return;
        }
        let found = self.tasks.found.get(&cli).cloned().unwrap_or_default();
        if found.ready == super::ready::Ready::NotFound && cli.installs() {
            return self.install(cli, cx);
        }
        let (heard, mut hearing) = futures::channel::mpsc::unbounded();
        let row = match self.clients.start_sign_in(cli, &found, heard) {
            Ok(session) => {
                let listen = cx.spawn(async move |agents, cx| {
                    while let Some(heard) = hearing.next().await {
                        let hear = |agents: &mut Agents, cx: &mut Context<Agents>| {
                            agents.sign_in_heard(cli, heard, cx)
                        };
                        if agents.update(cx, hear).is_err() {
                            break;
                        }
                    }
                });
                let here = session.opens_here();
                let running = Running {
                    session,
                    here,
                    page: None,
                    closed: false,
                    _heard: listen,
                };
                self.tasks.sign_ins.running.insert(cli, running);
                // Claude Code outside a box opens its page in the computer's default browser;
                // Codex's, and Claude's from its box, open in a window of the browser's own.
                let in_a_tab = &mut self.tasks.sign_ins.in_a_tab;
                if cli == Cli::Claude && !here && self.browser.is_default_browser() {
                    in_a_tab.insert(cli);
                } else {
                    in_a_tab.remove(&cli);
                }
                log!("browser: task agent {} sign-in started", cli.id());
                Row::SigningIn
            }
            Err(_) => {
                log!("browser: task agent {} sign-in couldn't start", cli.id());
                Row::Failed(None)
            }
        };
        self.tasks.sign_ins.rows.insert(cli, row);
        cx.notify();
    }

    /// Starts `cli`'s install, the user's press alone, then its sign-in once its program is found.
    fn install(&mut self, cli: Cli, cx: &mut Context<Self>) {
        let (ended, mut ending) = futures::channel::mpsc::unbounded();
        let row = match self.clients.start_install(cli, ended) {
            Ok(session) => {
                let listen = cx.spawn(async move |agents, cx| {
                    if let Some(end) = ending.next().await {
                        _ = agents.update(cx, |agents, cx| agents.install_ended(cli, end, cx));
                    }
                });
                let installing = Installing {
                    session,
                    _ended: listen,
                };
                self.tasks.sign_ins.installing.insert(cli, installing);
                log!("browser: task agent {} install started", cli.id());
                Row::Installing
            }
            Err(_) => {
                log!("browser: task agent {} install couldn't start", cli.id());
                Row::InstallFailed(None)
            }
        };
        self.tasks.sign_ins.rows.insert(cli, row);
        cx.notify();
    }

    fn install_ended(&mut self, cli: Cli, end: Ended, cx: &mut Context<Self>) {
        if self.tasks.sign_ins.installing.remove(&cli).is_none() {
            return;
        }
        let (row, ended) = match end {
            // Looked for again, where its installer put it, then signed in to.
            Ended::Done => {
                self.tasks.sign_ins.installed.insert(cli);
                self.tasks.sign_ins.looking_after_install.insert(cli);
                self.look_up_assistant(cli, cx);
                (Row::Installing, "ended")
            }
            // As it was before the press.
            Ended::Cancelled => (Row::Idle, "cancelled"),
            Ended::Failed(reason) => (Row::InstallFailed(reason), "failed"),
        };
        log!("browser: task agent {} install {ended}", cli.id());
        self.tasks.sign_ins.rows.insert(cli, row);
        self.save();
        cx.notify();
    }

    /// The look after `cli`'s install ended: its sign-in starts with the program it found, unless
    /// it's signed in already. Not found where its installer said it put it, the install failed.
    pub(super) fn looked_after_install(&mut self, cli: Cli, cx: &mut Context<Self>) {
        // A look that began before the install ended can't have found it: the one queued after
        // it does.
        let queued = (self.tasks.look_again.iter()).any(|(each, _)| *each == cli);
        if queued || !self.tasks.sign_ins.looking_after_install.remove(&cli) {
            return;
        }
        use super::ready::Ready;
        let row = match self.found(cli) {
            Ready::SignedOut => {
                self.tasks.sign_ins.rows.insert(cli, Row::Idle);
                return self.sign_in(cli, cx);
            }
            // An older one than the browser runs: the row says it needs an update (AP27).
            Ready::SignedIn | Ready::NeedsUpdate => Row::Idle,
            Ready::NotFound | Ready::Unknown => {
                log!(
                    "browser: task agent {} not found after its install",
                    cli.id()
                );
                Row::InstallFailed(None)
            }
        };
        self.tasks.sign_ins.rows.insert(cli, row);
        cx.notify();
    }

    /// Whether ilo installed `cli`'s program and it's still there, for Settings › Models' line
    /// (AS6): signing out leaves it (AS7).
    pub fn installed_here(&self, cli: Cli) -> bool {
        use super::ready::Ready;
        self.tasks.sign_ins.installed.contains(&cli)
            && matches!(
                self.found(cli),
                Ready::SignedIn | Ready::SignedOut | Ready::NeedsUpdate
            )
    }

    /// Ends `cli`'s install or sign-in under way, as its row's Cancel does. Its end comes as any
    /// other.
    pub fn cancel_sign_in(&mut self, cli: Cli) {
        if let Some(installing) = self.tasks.sign_ins.installing.get_mut(&cli) {
            installing.session.cancel();
        }
        if let Some(running) = self.tasks.sign_ins.running.get_mut(&cli) {
            running.session.cancel();
        }
    }

    /// Signs `cli` out, everywhere it's used, as its row's Sign Out does once the user confirms.
    pub fn sign_out(&mut self, cli: Cli, cx: &mut Context<Self>) {
        if self.sign_in_row(cli) == Row::SigningOut
            || self.tasks.sign_ins.running.contains_key(&cli)
        {
            return;
        }
        let found = self.tasks.found.get(&cli).cloned().unwrap_or_default();
        let clients = self.clients.clone();
        let out = cx.background_spawn(async move { clients.sign_out(cli, &found) });
        self.tasks.sign_ins.rows.insert(cli, Row::SigningOut);
        cx.notify();
        cx.spawn(async move |agents, cx| {
            let out = out.await;
            _ = agents.update(cx, |agents, cx| {
                let row = match out {
                    Ok(()) => Row::Idle,
                    Err(said) => Row::Failed(said),
                };
                log!(
                    "browser: task agent {} sign-out {}",
                    cli.id(),
                    if row == Row::Idle { "ended" } else { "failed" },
                );
                agents.tasks.sign_ins.rows.insert(cli, row);
                agents.look_after_click(cli, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn sign_in_heard(&mut self, cli: Cli, heard: Heard, cx: &mut Context<Self>) {
        match heard {
            Heard::Page(url) => {
                let running = self.tasks.sign_ins.running.get(&cli);
                if !running.is_some_and(|running| running.page.is_none()) {
                    return;
                }
                let browser = &self.browser;
                let title = sign_in_title(cli);
                let page = open_quietly(title.clone(), || browser.open_sign_in(&url, &title, cx));
                let Some(running) = self.tasks.sign_ins.running.get_mut(&cli) else {
                    return;
                };
                running.page = page;
                // With nowhere to finish it, it ends.
                if page.is_none() {
                    running.session.cancel();
                }
            }
            Heard::Ended(end) => {
                let Some(running) = self.tasks.sign_ins.running.remove(&cli) else {
                    return;
                };
                if let Some((tab, window)) = running.page {
                    set_quiet(tab, None);
                    self.browser.close_sign_in(tab, window, cx);
                }
                let (row, ended) = match end {
                    Ended::Done => (Row::Idle, "ended"),
                    // Its window closed by the user: the row says it didn't finish.
                    Ended::Cancelled if running.closed => (Row::Closed, "closed"),
                    Ended::Cancelled => (Row::Idle, "cancelled"),
                    Ended::Failed(said) => (Row::Failed(said), "failed"),
                };
                log!("browser: task agent {} sign-in {ended}", cli.id());
                self.tasks.sign_ins.rows.insert(cli, row);
                // check.sh reads a failure's words as the row shows them, said's plain ones alone.
                if ended == "failed" {
                    let says = self.assistant_row(cli).line;
                    log!("browser: task agent {} sign-in row says {says}", cli.id());
                }
                self.look_after_click(cli, cx);
                cx.notify();
            }
        }
    }

    /// `tab` closed, as the user's close of its sign-in window closes it: a sign-in whose page it
    /// showed can't finish there, so it ends, and its row says so.
    pub(super) fn sign_in_tab_closed(&mut self, tab: u64, _: &mut Context<Self>) {
        let running = self.tasks.sign_ins.running.values_mut();
        for running in running.filter(|running| running.page.is_some_and(|(at, _)| at == tab)) {
            // Closed already.
            running.page = None;
            running.closed = true;
            set_quiet(tab, None);
            running.session.cancel();
        }
    }
}

/// What an assistant's row offers, at its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Offer {
    /// Nothing, while it's looked for or signing out.
    Nothing,
    /// Get Codex: its maker's install page, where no install of its own is known yet.
    Get,
    /// Install and Sign In: its maker's installer, then its sign-in (AS1).
    Install,
    /// Sign In to Claude Code or Sign In to Codex.
    SignIn,
    /// Cancel, while it signs in.
    Cancel,
    /// Try Again, once a sign-in failed.
    TryAgain,
    /// Try Again, once an install failed: the install again, then the sign-in (AS4).
    TryInstall,
    /// How to Update: its maker's page on updating it, for one older than the browser runs
    /// (AP27). The browser never updates it itself.
    Update,
    /// Its ⋯ menu, with Model and Sign Out, and the mark that has tasks run on it.
    SignedIn,
}

impl Offer {
    /// Its one button's words, on the assistant's row and a task's card; None where it has none.
    pub fn label(self, cli: Cli) -> Option<String> {
        let name = cli.assistant();
        match self {
            Offer::Get => Some(format!("Get {name}")),
            Offer::Install => Some(INSTALL_AND_SIGN_IN.into()),
            Offer::SignIn => Some(format!("Sign In to {name}")),
            Offer::TryAgain | Offer::TryInstall => Some("Try Again".into()),
            Offer::Update => Some("How to Update".into()),
            Offer::Cancel => Some("Cancel".into()),
            Offer::Nothing | Offer::SignedIn => None,
        }
    }
}

/// An assistant's row, the same in Settings › Agents and first run: its line and what it offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub line: String,
    pub offer: Offer,
}

/// Claude's line while its sign-in waits, in the computer's browser (FR19). One line in first run's
/// column, so the row keeps its height.
pub(crate) const CLAUDE_WAITING: &str = "Finish in your browser.";
/// A sign-in's line while it waits in a window the browser opens (FR19): ChatGPT's, and Claude's
/// from its box (#4497).
pub(crate) const CHATGPT_WAITING: &str = "Finish in the new window.";
/// Claude's line while its sign-in waits where the browser is the computer's default, which
/// opens its page as a new tab (FR19).
pub(crate) const CLAUDE_WAITING_IN_A_TAB: &str = "Finish in the new tab.";

/// The button of a row whose program isn't on the computer (AS1).
pub const INSTALL_AND_SIGN_IN: &str = "Install and Sign In";

/// The title of the window a sign-in's page opens in, whatever the page calls itself (SI3, as
/// AP11b).
pub fn sign_in_title(cli: Cli) -> String {
    format!("Sign in to {}", cli.caps().provider)
}
/// What Settings › Models' button beside the line of a program ilo installed says (AS6).
pub const HOW_TO_UNINSTALL: &str = "How to Uninstall";

/// The line of a row signed in through woven's own sign-in, from its box (SI1, #4497).
pub fn for_woven_only() -> String {
    format!("Signed in for {} only", crate::product::PRODUCT)
}

/// The title of the ask before Sign Out of a sign-in from its box (SI5).
pub fn sign_woven_out(cli: Cli) -> String {
    format!(
        "Sign {} out of {}?",
        crate::product::PRODUCT,
        cli.caps().provider
    )
}

/// The ask before Sign Out of a sign-in from its box (SI2, as AP6).
pub fn signs_woven_out(cli: Cli) -> String {
    let provider = cli.caps().provider;
    format!(
        "This signs {} out of {provider}. Your {provider} account and other apps stay signed in.",
        crate::product::PRODUCT
    )
}

/// The file a sign-in from `cli`'s box keeps in its home, where its sign-in is woven's own.
pub fn box_file(cli: Cli) -> Option<PathBuf> {
    let name = super::wall::rules::sign_in(cli).first()?;
    cli.signs_in_boxed()
        .then(|| super::wall::cli_home(cli).0.join(name))
}

impl Cli {
    /// Whether its sign-in is woven's own, from a box of its own: Claude Code's where its runs
    /// are boxed.
    pub fn signs_in_boxed(self) -> bool {
        use super::wall;
        wall::runs(self, wall::available()) == Runs::Boxed
            && !super::wall::rules::sign_in(self).is_empty()
    }
}

/// What Claude Code's line says to run where its sign-in needs a terminal.
pub const CLAUDE_SIGN_IN: &str = "claude auth login";

impl Shown {
    /// Where in its line a command to type is, set in the face a terminal shows it in.
    pub fn command(&self) -> Option<std::ops::Range<usize>> {
        let at = self.line.find(CLAUDE_SIGN_IN)?;
        Some(at..at + CLAUDE_SIGN_IN.len())
    }
}

impl Cli {
    /// Its maker's name for it, as its row says it, in text only (provider.rs).
    pub fn assistant(self) -> &'static str {
        self.caps().assistant
    }

    /// Its maker's name, as the row's line says whose program an install brings (AS2).
    pub fn maker(self) -> &'static str {
        match self {
            Cli::Claude => "Anthropic's",
            Cli::Codex => "OpenAI's",
        }
    }

    /// The quiet line of Settings › Models' row whose program ilo installed (AS6).
    pub fn installed_line(self) -> String {
        format!(
            "{} installed {}. Other apps on this computer can use it too.",
            crate::product::PRODUCT,
            self.assistant()
        )
    }

    /// Its maker's page that says how to install it, which Get opens.
    pub fn install_page(self) -> &'static str {
        match self {
            Cli::Claude => "https://code.claude.com/docs/en/setup",
            Cli::Codex => "https://developers.openai.com/codex/cli",
        }
    }
}

/// What `cli`'s row shows, found `ready` with `plan` and its sign-in at `row`.
pub fn shown(cli: Cli, ready: super::ready::Ready, plan: Option<&str>, row: &Row) -> Shown {
    use super::ready::Ready;
    let shown = |line: &str, offer| Shown {
        line: line.to_string(),
        offer,
    };
    let name = cli.assistant();
    match (row, ready) {
        (Row::Installing, _) => shown(&format!("Installing {name}"), Offer::Cancel),
        (Row::InstallFailed(Some(reason)), _) if reason == super::install::OFFLINE => {
            shown(reason, Offer::TryInstall)
        }
        (Row::InstallFailed(Some(reason)), _) => shown(
            &format!("Couldn't install {name}: {reason}."),
            Offer::TryInstall,
        ),
        (Row::InstallFailed(None), _) => {
            shown(&format!("Couldn't install {name}."), Offer::TryInstall)
        }
        (Row::SigningIn, _) => match cli {
            Cli::Claude => shown(CLAUDE_WAITING, Offer::Cancel),
            Cli::Codex => shown(CHATGPT_WAITING, Offer::Cancel),
        },
        (Row::SigningOut, _) => shown("Signing out…", Offer::Nothing),
        // Its Sign Out failed: still signed in, and the ⋯ menu has Sign Out again.
        (Row::Failed(said), Ready::SignedIn) => Shown {
            line: said.clone().unwrap_or_else(|| "Couldn't sign out".into()),
            offer: Offer::SignedIn,
        },
        (Row::Failed(Some(said)), _) => shown(said, Offer::TryAgain),
        // Claude Code's command ends this way when it asks for a code in a terminal, which ilo
        // never gives it.
        (Row::Failed(None), _) if cli == Cli::Claude => shown(
            &format!("Run {CLAUDE_SIGN_IN} in a terminal"),
            Offer::TryAgain,
        ),
        (Row::Failed(None) | Row::Closed, _) => shown("The sign-in didn't finish", Offer::TryAgain),
        (Row::Idle, Ready::Unknown) => shown("Checking…", Offer::Nothing),
        (Row::Idle, Ready::NotFound) if cli.installs() => {
            shown(&format!("Installs {} {name}", cli.maker()), Offer::Install)
        }
        (Row::Idle, Ready::NotFound) => shown("Not installed", Offer::Get),
        (Row::Idle, Ready::NeedsUpdate) => shown("Needs an update", Offer::Update),
        (Row::Idle, Ready::SignedOut) => shown("Not signed in", Offer::SignIn),
        (Row::Idle, Ready::SignedIn) => match plan {
            Some(plan) => shown(&format!("Signed in · {plan} plan"), Offer::SignedIn),
            None => shown("Signed in", Offer::SignedIn),
        },
    }
}

impl Agents {
    /// What `cli`'s row shows now.
    pub fn assistant_row(&self, cli: Cli) -> Shown {
        let found = self.tasks.found.get(&cli);
        let plan = found.and_then(|found| found.plan.as_deref());
        let row = self.sign_in_row(cli);
        let mut shown = shown(cli, self.found(cli), plan, &row);
        let sign_ins = &self.tasks.sign_ins;
        if row == Row::SigningIn && sign_ins.running.get(&cli).is_some_and(|run| run.here) {
            shown.line = CHATGPT_WAITING.into();
        } else if row == Row::SigningIn && sign_ins.in_a_tab.contains(&cli) {
            shown.line = CLAUDE_WAITING_IN_A_TAB.into();
        } else if row == Row::Idle && shown.offer == Offer::SignedIn && self.signs_in_boxed(cli) {
            shown.line = for_woven_only();
        }
        shown
    }

    /// Whether `cli`'s sign-in is woven's own, from a box of its own (#4497).
    pub fn signs_in_boxed(&self, cli: Cli) -> bool {
        self.clients.signs_in_boxed(cli)
    }

    /// Settings › Models' assistants: every one the app can run, in its state, whether agents
    /// and tasks are on or not, so the page is never only its title; each with whether its model
    /// for a new thread is drawn under it, which is once it's signed in.
    pub fn providers(&self) -> Vec<(Cli, Shown, bool)> {
        Cli::ALL
            .into_iter()
            .map(|cli| {
                let row = self.assistant_row(cli);
                let signed_in = row.offer == Offer::SignedIn;
                (cli, row, signed_in)
            })
            .collect()
    }

    /// What the card of a task that failed for want of `cli`'s sign-in or install offers: its
    /// row's own button, so the two never differ. Try Again reads as Sign in there, as on a card it
    /// would read as trying the task again.
    pub(super) fn card_offer(&self, cli: Cli) -> Option<Offer> {
        match self.assistant_row(cli).offer {
            Offer::TryAgain => Some(Offer::SignIn),
            Offer::TryInstall => Some(Offer::Install),
            offer @ (Offer::Get
            | Offer::Install
            | Offer::Update
            | Offer::SignIn
            | Offer::Cancel) => Some(offer),
            Offer::Nothing | Offer::SignedIn => None,
        }
    }

    /// The Sign in to … on the card of `agent`'s task, which starts its assistant's own sign-in,
    /// as the row's does. The user's alone: only a card's press sends it.
    pub(super) fn sign_in_for_task(&mut self, agent: &str, cx: &mut Context<Self>) {
        if let Some(cli) = self.task(agent).and_then(|task| task.cli()) {
            log!("browser: assistant sign-in from task {agent}");
            self.sign_in(cli, cx);
        }
    }

    /// The Cancel on the card of `agent`'s task while its assistant signs in, as the row's.
    pub(super) fn cancel_sign_in_for_task(&mut self, agent: &str) {
        if let Some(cli) = self.task(agent).and_then(|task| task.cli()) {
            self.cancel_sign_in(cli);
        }
    }
}

#[cfg(test)]
mod tests;
