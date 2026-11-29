//! A boxed run's rules (#4101), in the order the system reads them: Codex's base (base.sb),
//! which refuses what nothing after it allows; the system's own reads (system.rs); the run's own
//! folder and files; the assistant's program, ilo's bridge and the sign-in; the folders above
//! each of those, for their names alone; the writes; the network; and last the mark. They are the
//! same at every level and hold nothing of the user's: no folder they picked and no file they
//! attached, which reach the model through ilo's own tools alone. A path is only ever a
//! parameter, never in the text, so the text holds no name of the user's.
//!
//! In the system's rules a later line wins over an earlier one, so each deny below comes after the
//! allows it narrows.

use std::io;
use std::path::{Path, PathBuf};

use super::launch::{PARAMETERS_MAX, Rules};
use super::leftovers::{Mark, PREFIX};
use crate::agents::runner::Cli;

pub mod developer;
pub mod system;

/// The assistant's own home, `CODEX_HOME` or `~/.claude`.
pub const CLI_HOME: &str = "CLI_HOME";
/// Claude Code's `~/.claude.json`, beside its home and not in it.
pub const CLAUDE_CONFIG: &str = "CLAUDE_CONFIG";
pub const MARK: &str = "MARK";
/// Where Claude Code files the conversations it keeps, `projects` in its home, and the one folder
/// in it of a kept run's, named for the run's folder (kept.rs): the one place in its home a run
/// writes but its sign-in.
pub const PROJECTS: &str = "PROJECTS";
pub const PROJECT: &str = "PROJECT";
pub(crate) const PROJECTS_NAME: &str = "projects";
/// Where Codex files its kept threads in its home.
pub(super) const SESSIONS_NAME: &str = "sessions";
/// The task's own of ilo's: its folder, its MCP config and the instructions beside it (ilo_reads).
pub const TASK_DIR: &str = "TASK_DIR";
pub const CONFIG: &str = "CONFIG";
pub const CONFIG_MD: &str = "CONFIG_MD";
/// The task's own temporary folder, and ilo's MCP socket.
pub const TMP: &str = "TMP";
pub const SOCKET: &str = "SOCKET";
/// The folder the assistant's program is in, where its folder may be read whole (wall.rs,
/// `program_folder_whole`).
pub const PROGRAM_DIR: &str = "PROGRAM_DIR";
/// The assistant's program alone, where its folder may not.
pub const PROGRAM: &str = "PROGRAM";
/// ilo's MCP bridge, beside ilo's own executable, which the assistant runs to reach the socket.
pub const BRIDGE: &str = "BRIDGE";
/// An app's own Developer folder, when the system's link picks one an administrator installed
/// (developer.rs).
pub const DEVELOPER: &str = "DEVELOPER";

/// Every folder above every path the text names, in one parameter however many there are: a
/// regex that matches each of them exactly and nothing else (`above`), so a deeper folder costs
/// none of the launcher's few parameters (#4509).
pub const ABOVE: &str = "ABOVE";
/// The longest `ABOVE` may be: the room 32 parameters of 80 bytes took in the launcher's hand-off,
/// beside the text and every other parameter. Past it the folders are too deep, and nothing starts.
pub const ABOVE_MAX: usize = 32 * 80;

const BASE: &str = include_str!("base.sb");

/// What the assistant writes in its home to keep its sign-in: Codex replaces `auth.json` by a
/// rename from a `.auth-` file beside it and takes the two locks; Claude Code keeps its sign-in in
/// the Keychain, which no box reaches, and falls back to the one file, which it replaces by a
/// rename too. A refused sign-in save signs the user out.
pub(crate) fn sign_in(cli: Cli) -> &'static [&'static str] {
    match cli {
        Cli::Codex => &["auth.json", "auth.lock", "auth.json.lock"],
        Cli::Claude => &[".credentials.json"],
    }
}

/// The start of the temporary file a sign-in save renames into place, if the assistant has one:
/// Codex's, and Claude Code's file store's, made new each save (2.1.332, #4497).
fn sign_in_temp(cli: Cli) -> Option<&'static str> {
    match cli {
        Cli::Codex => Some(".auth-"),
        Cli::Claude => Some(".credentials.json.tmp."),
    }
}

/// The folder an assistant makes in its home as the lock of each sign-in save, if it has one:
/// Claude Code's file store makes it, keeps its times fresh while it saves and removes it, and
/// saves nothing without it (2.1.332, #4497). Nothing is ever made inside it.
fn sign_in_lock(cli: Cli) -> Option<String> {
    let name = match cli {
        Cli::Codex => return None,
        Cli::Claude => ".storage-write.lock",
    };
    Some(format!("(literal {})", under_home(name)))
}

/// What a later start reads or runs, refused by name after every allow, so no allow added later
/// reaches one. A name ending in `/` is a folder, one ending in `*` every name it starts.
pub fn kept_out(cli: Cli) -> &'static [&'static str] {
    match cli {
        Cli::Codex => &[
            "config.toml",
            "managed_config.toml",
            "work.config.toml",
            ".env",
            "AGENTS.md",
            "rules/",
            "skills/",
            "prompts/",
            "plugins/",
            "hooks/",
            "hook_outputs/",
            "bin/",
            "codex-path/",
            "codex-resources/",
            "memories/",
            "shell_snapshots/",
            "tmp/",
            ".tmp/",
            "sessions/",
            "archived_sessions/",
            "state_5.sqlite*",
            "secrets/",
            "editor/",
            "worktrees/",
        ],
        Cli::Claude => &[
            "CLAUDE.md",
            "settings.json",
            "settings.local.json",
            "keybindings.json",
            "themes/",
            "rules/",
            "skills/",
            "commands/",
            "output-styles/",
            "agents/",
            "workflows/",
            "agent-memory/",
            "plugins/",
            "projects/",
            "remote-settings.json",
            "policy-limits.json",
            "jobs/",
            "daemon/",
            "shell-snapshots/",
            "backups/",
        ],
    }
}

/// A path under the home, as the text names it: the home's parameter and a name joined to it.
fn under_home(name: &str) -> String {
    format!("(string-append (param \"{CLI_HOME}\") \"/{name}\")")
}

/// A regex on a path under the home: the home's parameter quoted, as a regex can't take a
/// parameter's value as it is without reading its dots and brackets.
fn home_regex(tail: &str) -> String {
    format!("(regex (string-append \"^\" (regex-quote (param \"{CLI_HOME}\")) \"{tail}\"))")
}

/// Escapes `name` for a regex inside the text's string, where the backslash is itself escaped.
fn regex_escaped(name: &str) -> String {
    let mut escaped = String::new();
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-' | '/') {
            escaped.push_str("\\\\");
        }
        escaped.push(c);
    }
    escaped
}

/// The filters of the home's write allows: the sign-in's names, and its temporary files as direct
/// children of the home.
fn sign_in_filters(cli: Cli) -> Vec<String> {
    let temp =
        sign_in_temp(cli).map(|start| home_regex(&format!("/{}[^/]+$", regex_escaped(start))));
    let names = sign_in(cli)
        .iter()
        .map(|name| format!("(literal {})", under_home(name)));
    temp.into_iter().chain(names).collect()
}

fn kept_out_filter(name: &str) -> String {
    if let Some(folder) = name.strip_suffix('/') {
        format!("(subpath {})", under_home(folder))
    } else if let Some(start) = name.strip_suffix('*') {
        home_regex(&format!("/{}", regex_escaped(start)))
    } else {
        format!("(literal {})", under_home(name))
    }
}

/// What `cli` may write in its own home, in order: the sign-in's allows and its lock's, the names a
/// later start reads denied, then nothing but a folder made as the lock and a plain file under
/// every other allowed name, so no link or pipe there leads the user's own later start somewhere
/// else.
pub fn home(cli: Cli) -> String {
    let allows = sign_in_filters(cli);
    let lock = sign_in_lock(cli);
    let mut text = String::new();
    for filter in allows.iter().chain(&lock) {
        text.push_str(&format!("(allow file-write* {filter})\n"));
    }
    let denied: Vec<String> = kept_out(cli)
        .iter()
        .map(|name| kept_out_filter(name))
        .collect();
    text.push_str(&format!("(deny file-write* {})\n", denied.join(" ")));
    if cli == Cli::Claude {
        text.push_str(&format!(
            "(deny file-write* (literal (param \"{CLAUDE_CONFIG}\")))\n"
        ));
    }
    if let Some(lock) = &lock {
        text.push_str(&format!(
            "(deny file-write-create (require-all {lock} (require-not (vnode-type DIRECTORY))))\n"
        ));
    }
    text.push_str(&format!(
        "(deny file-write-create (require-all (require-any {}) (require-not (vnode-type REGULAR-FILE))))\n",
        allows.join(" ")
    ));
    text
}

/// The wall's mark, which the system answers is allowed for what is inside and no other wall's:
/// the last of the text's lookup rules, every name of ilo's refused and then this wall's own
/// allowed, so the mark holds whatever lookup a later line allows above it. The control is one of
/// the names refused.
pub fn mark() -> String {
    format!(
        "(deny mach-lookup (global-name-prefix \"{PREFIX}\"))\n\
         (allow mach-lookup (global-name (param \"{MARK}\")))\n"
    )
}

/// The parameters the text names, each path resolved, since the system matches a rule on where a
/// path leads and the launcher resolves nothing. The mark is a name, not a path.
pub fn params(
    paths: Vec<(&'static str, PathBuf)>,
    mark: &Mark,
) -> io::Result<Vec<(&'static str, PathBuf)>> {
    let mut params = Vec::with_capacity(paths.len() + 1);
    for (key, path) in paths {
        params.push((key, resolved(&path)?));
    }
    let name = mark.as_cstr().to_str().expect("a mark is hex");
    params.push((MARK, PathBuf::from(name)));
    Ok(params)
}

/// `path` with every link in it followed. A file not made yet, such as a sign-in a first save
/// makes, is its folder resolved and its own name.
pub(super) fn resolved(path: &std::path::Path) -> io::Result<PathBuf> {
    match std::fs::canonicalize(path) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => {
            let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
                return Err(why);
            };
            Ok(std::fs::canonicalize(folder)?.join(name))
        }
        answer => answer,
    }
}

/// What the system does for an assistant that verifies its own service's certificates, from
/// Codex's seatbelt_network_policy.sbpl at the commit base.sb names, none of its network allows:
/// the platform's own sockets and the lookups for trust and the network's configuration. Not its
/// DNS configuration: the box reaches no resolver, as the program reaches its hosts by the
/// listener's address alone, so no name is looked up from inside and none leaves as a lookup.
const TRUST: &str = "\
(allow system-socket (require-all (socket-domain AF_SYSTEM) (socket-protocol 2)))
(allow mach-lookup (global-name \"com.apple.bsd.dirhelper\") \
(global-name \"com.apple.system.opendirectoryd.membership\") \
(global-name \"com.apple.SecurityServer\") (global-name \"com.apple.networkd\") \
(global-name \"com.apple.ocspd\") (global-name \"com.apple.trustd.agent\") \
(global-name \"com.apple.SystemConfiguration.configd\"))
";

/// What a sign-in's box adds to the network, and nothing else does: a server of the program's own
/// on this computer's own addresses, at the port it picks, which the browser's page of its sign-in
/// comes back to with the code. Nothing outside the computer reaches it, and it reaches nothing
/// more than any box does (#4497).
const SIGN_IN_SERVER: &str = "\
(allow network-bind (local ip \"localhost:*\"))
(allow network-inbound (local ip \"localhost:*\"))
";

/// The ioctl that types into a terminal's input, `TIOCSTI` on the Mac.
const TIOCSTI: u64 = 0x8001_7472;

/// Codex's own hardening at the commit base.sb names (seatbelt.rs): no service looked up by its
/// XPC name, no change to a file through a handle opened to read it (F_MAKECOMPRESSED and
/// F_TRANSFEREXTENTS), and nothing typed into a terminal the assistant has.
fn hardening() -> String {
    format!(
        "(deny mach-lookup (xpc-service-name-prefix \"\"))\n\
         (deny system-fcntl (fcntl-command 80 110))\n\
         (deny file-ioctl (ioctl-command {TIOCSTI}))\n"
    )
}

/// What a boxed run's text depends on: never a path, so it holds no name of the user's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub cli: Cli,
    /// Whether the run keeps its conversation, where its assistant files it in its home.
    pub project: bool,
    /// Whether the program's folder is named whole, or the program alone.
    pub program_folder: bool,
    /// The task's listener's port.
    pub port: u16,
    /// Whether any folder is above the named paths, its name allowed by `ABOVE`.
    pub above: bool,
    /// Whether an app's Developer folder is read, as the Command Line Tools' folder is.
    pub developer: bool,
    /// Whether it's a sign-in's box, whose program takes its sign-in's code back on a server of
    /// its own at a port of its own pick on this computer (#4497).
    pub sign_in: bool,
}

/// The whole text of a boxed run's rules.
pub fn text(shape: &Shape) -> String {
    let mut text = String::from(BASE);
    text.push_str(&system::text());
    // Read and mapped as the system's part has the Command Line Tools' folder, by its parameter.
    if shape.developer {
        text.push_str(&format!(
            "(allow file-read* file-test-existence file-map-executable \
             (subpath (param \"{DEVELOPER}\")))\n"
        ));
    }
    text.push_str(&format!(
        "(allow file-read* file-test-existence (subpath (param \"{TASK_DIR}\")))\n\
         (allow file-read* file-test-existence (literal (param \"{CONFIG}\")) \
         (literal (param \"{CONFIG_MD}\")))\n\
         (allow file-read* file-test-existence file-write* (subpath (param \"{TMP}\")))\n\
         {}\
         (allow file-read-data file-read-metadata file-test-existence \
         (literal (param \"{BRIDGE}\")))\n\
         (allow file-read* file-test-existence {})\n",
        program(shape.program_folder),
        (sign_in_filters(shape.cli).into_iter())
            .chain(sign_in_lock(shape.cli))
            .collect::<Vec<_>>()
            .join(" ")
    ));
    if shape.cli == Cli::Claude {
        text.push_str(&format!(
            "(allow file-read* file-test-existence (literal (param \"{CLAUDE_CONFIG}\")))\n"
        ));
    }
    if shape.above {
        text.push_str(&format!(
            "(allow file-read-metadata file-test-existence (regex (param \"{ABOVE}\")))\n"
        ));
    }
    // After every other write allow, so its denies win over any of them under the home.
    text.push_str(&home(shape.cli));
    if shape.project {
        text.push_str(&project());
    }
    text.push_str(&format!(
        "(deny network*)\n\
         (allow network-outbound (remote ip \"localhost:{}\"))\n\
         (allow system-socket (socket-domain AF_UNIX))\n\
         (allow network-outbound (remote unix-socket (path-literal (param \"{SOCKET}\"))))\n\
         (allow network-bind (local unix-socket (subpath (param \"{TMP}\"))))\n\
         (allow network-outbound (remote unix-socket (subpath (param \"{TMP}\"))))\n",
        shape.port
    ));
    if shape.sign_in {
        text.push_str(SIGN_IN_SERVER);
    }
    text.push_str(TRUST);
    text.push_str(&hardening());
    text.push_str(PROCESSES);
    text.push_str(&mark());
    text
}

/// What a kept run reads and writes of where its assistant files kept conversations, after the
/// home's denies, which refuse that whole: Claude Code's own folder in its home's `projects`, or
/// Codex's home's `sessions`, plain files and folders alone, so no link or pipe there leads a
/// later start somewhere else; and the folder above it made as a folder where it isn't yet, and
/// nothing else of it.
fn project() -> String {
    format!(
        "(allow file-read* file-test-existence file-write* (subpath (param \"{PROJECT}\")))\n\
         (deny file-write-create (require-all (subpath (param \"{PROJECT}\")) \
         (require-not (vnode-type REGULAR-FILE)) (require-not (vnode-type DIRECTORY))))\n\
         (allow file-write-create (require-all (literal (param \"{PROJECTS}\")) \
         (vnode-type DIRECTORY)))\n"
    )
}

/// A walled command reads by pid only itself and what its own start made, which is in its wall:
/// every other process's read is refused outright, and the base's allow for its own wall comes
/// again after it.
const PROCESSES: &str = "\
(deny process-info* (target others))
(allow process-info* (target same-sandbox))
";

/// The allow on the assistant's program: its folder whole, or the one file, as the bridge is named.
fn program(folder: bool) -> String {
    match folder {
        true => format!(
            "(allow file-read* file-test-existence file-map-executable \
             (subpath (param \"{PROGRAM_DIR}\")))\n"
        ),
        false => format!(
            "(allow file-read-data file-read-metadata file-test-existence file-map-executable \
             (literal (param \"{PROGRAM}\")))\n"
        ),
    }
}

/// How the rules name the assistant's program, resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program<'a> {
    /// The folder it's in, read whole.
    Folder(&'a Path),
    /// The program's one file.
    File(&'a Path),
}

/// The paths a boxed run's rules name, as put_up has them.
pub struct Paths<'a> {
    pub task_dir: &'a Path,
    pub config: &'a Path,
    pub tmp: &'a Path,
    pub socket: &'a Path,
    pub program: Program<'a>,
    pub bridge: &'a Path,
    pub cli_home: &'a Path,
    /// Claude Code's `~/.claude.json`, which Codex has none of.
    pub claude_config: Option<&'a Path>,
    /// Where a kept run's conversation is filed, resolved, which the rules name with the folder
    /// above it: its own under Claude Code's home's `projects`, or Codex's home's `sessions`.
    pub project: Option<&'a Path>,
    /// An app's Developer folder, as developer.rs takes it.
    pub developer: Option<&'a Path>,
}

/// Why rules weren't made for a folder above whose name the system's regexes can't take whole.
pub const NOT_UTF8: &str = "a folder above the task's isn't named in UTF-8";

/// Why rules weren't made for paths this deep, a sentence that names none of them.
pub const TOO_DEEP: &str = "the task's folders are too deep for the launcher's parameters";

/// How the sentence starts for folders above whose regex is past `ABOVE_MAX`: its byte count
/// follows, and no path.
pub const ABOVE_TOO_LONG: &str =
    "the folders above the task's take more bytes than the launcher has";

/// Whether `why` is one of the sentences above, which name no path, so the dev log may say it.
pub fn says_why(why: &str) -> bool {
    why == TOO_DEEP || why == NOT_UTF8 || why.starts_with(ABOVE_TOO_LONG)
}

/// The rules for a boxed run, or with `sign_in` a sign-in's box: its text and every parameter it
/// names, each resolved.
pub fn rules(cli: Cli, port: u16, paths: &Paths, mark: &Mark, sign_in: bool) -> io::Result<Rules> {
    let mut named = Vec::new();
    named.extend([
        (TASK_DIR, paths.task_dir.to_path_buf()),
        (CONFIG, paths.config.to_path_buf()),
        (CONFIG_MD, paths.config.with_extension("md")),
        (TMP, paths.tmp.to_path_buf()),
        (SOCKET, paths.socket.to_path_buf()),
        match paths.program {
            Program::Folder(folder) => (PROGRAM_DIR, folder.to_path_buf()),
            Program::File(file) => (PROGRAM, file.to_path_buf()),
        },
        (BRIDGE, paths.bridge.to_path_buf()),
        (CLI_HOME, paths.cli_home.to_path_buf()),
    ]);
    if let Some(config) = paths.claude_config {
        named.push((CLAUDE_CONFIG, config.to_path_buf()));
    }
    let mut params = params(named, mark)?;
    // Neither may be there before the run's first start, which the program makes: `projects` is
    // resolved by its home, and the run's own folder, not there either, by `projects`.
    if let Some(project) = paths.project {
        let (Some(projects), Some(name)) = (project.parent(), project.file_name()) else {
            return Err(io::Error::other("a kept run's folder has no name"));
        };
        let projects = resolved(projects)?;
        let project = resolved(project).unwrap_or_else(|_| projects.join(name));
        params.extend([(PROJECTS, projects), (PROJECT, project)]);
    }
    // The Developer folder joins only if it still fits, so it never makes a task that fits
    // without it too deep; one that doesn't fit starts without the app's tools.
    if let Some(folder) = (paths.developer).and_then(|folder| resolved(folder).ok())
        && params.len() + 2 <= PARAMETERS_MAX
    {
        params.push((DEVELOPER, folder));
    }
    let ups = ancestors(
        (params.iter())
            .filter(|(key, _)| *key != MARK)
            .map(|(_, path)| path.as_path()),
    );
    let above = !ups.is_empty();
    if params.len() + usize::from(above) > PARAMETERS_MAX {
        return Err(io::Error::other(TOO_DEEP));
    }
    let shape = Shape {
        cli,
        project: paths.project.is_some(),
        program_folder: matches!(paths.program, Program::Folder(_)),
        port,
        above,
        developer: params.iter().any(|(key, _)| *key == DEVELOPER),
        sign_in,
    };
    if above {
        params.push((ABOVE, PathBuf::from(above_of(&ups)?)));
    }
    Ok(Rules {
        text: text(&shape),
        params,
    })
}

/// What `ABOVE` holds for `folders`, or why the box isn't put up: a name the regexes can't take
/// whole, or more bytes than the launcher has room for, which the sentence counts.
pub fn above_of(folders: &[PathBuf]) -> io::Result<String> {
    let matching = matching(folders).ok_or_else(|| io::Error::other(NOT_UTF8))?;
    match matching.len() {
        0..=ABOVE_MAX => Ok(matching),
        bytes => Err(io::Error::other(format!(
            "{ABOVE_TOO_LONG}: {bytes} of {ABOVE_MAX}"
        ))),
    }
}

/// The regex `ABOVE` holds: each of `folders` whole, from start to end, every character the
/// system's regexes read as more than itself quoted, so none of them matches anything but itself.
/// The folders are written as the tree they make, each name once with the names inside it after
/// it, so a folder deeper costs its own name and not again every name above it, as each folder
/// whole did (#4509): `/a/b` and `/a/b/c` are `/a/b(/c)?`, where `/a` alone, not one of them,
/// doesn't match. None if a name isn't UTF-8, which the Mac's disks never hold: the box isn't put
/// up.
pub(super) fn matching(folders: &[PathBuf]) -> Option<String> {
    #[derive(Default)]
    struct Name {
        named: bool,
        inside: Vec<(String, Name)>,
    }
    let mut tree = Name::default();
    for folder in folders {
        let mut at = &mut tree;
        for part in folder.components() {
            let std::path::Component::Normal(name) = part else {
                continue;
            };
            let mut one = String::new();
            for c in name.to_str()?.chars() {
                if ".[]()*+?{}|^$\\".contains(c) {
                    one.push('\\');
                }
                one.push(c);
            }
            let found = at.inside.iter().position(|(known, _)| *known == one);
            let index = found.unwrap_or_else(|| {
                at.inside.push((one, Name::default()));
                at.inside.len() - 1
            });
            at = &mut at.inside[index].1;
        }
        at.named = true;
    }
    fn written(inside: &[(String, Name)]) -> String {
        let each = inside
            .iter()
            .map(|(name, at)| match (at.inside.is_empty(), at.named) {
                (true, _) => format!("/{name}"),
                (false, true) => format!("/{name}({})?", written(&at.inside)),
                (false, false) => format!("/{name}({})", written(&at.inside)),
            });
        each.collect::<Vec<_>>().join("|")
    }
    Some(format!("^({})$", written(&tree.inside)))
}

/// Every folder above `paths`, each once and in the order met, but the root, which the system's
/// part reads, and those paths themselves.
fn ancestors<'a>(paths: impl Iterator<Item = &'a Path>) -> Vec<PathBuf> {
    let mut ups: Vec<PathBuf> = Vec::new();
    for path in paths {
        for up in path.ancestors().skip(1) {
            if up.parent().is_some() && !ups.iter().any(|known| known == up) {
                ups.push(up.to_path_buf());
            }
        }
    }
    ups
}

#[cfg(test)]
mod tests;
