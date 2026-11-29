//! Finished tasks the user can reply to (#4105). A program keeps a task's conversation in its
//! own store, as it keeps one started in a terminal, and ilo holds the conversation's id beside
//! the task and nothing else of it: no transcript, no page text. A thread in ilo's own loop has
//! no program to keep it, so its card keeps it (transcript.rs) and its row here names its model. This is the one place that decides
//! whether a run is kept (`decide`), what the runner starts it with (`claude_args`), the access a
//! task comes back at (`comes_back`) and how a kept conversation is removed (`remove`).
//!
//! The id is ilo's own making and goes to the assistant on its command line, into the file below
//! and nowhere else: no log line, no crash key, not Library › Agents' file, and nothing an agent
//! or an outside client is told. Its `Debug` prints none of it, so a line written by mistake holds
//! none either.
//!
//! A task that has ended is there to reply to after a quit too, so the file says of it what
//! finds it again (`Past`, the owner's call): its title, how and when it ended, and its profile.
//! Never what was asked, a page's address, a step, a file's name or the access it had. A row
//! with an id alone is a conversation held only to be removed.
//!
//! A kept task runs in a folder of its own, `Kept tasks/<id>` under the profile's, which the
//! assistant files the conversation by. Nothing is ever put in it: it outlives the task's run only
//! so the conversation can be found again, and removed.
//!
//! A boxed run writes nothing of its assistant's home but its own folder under `projects`, which
//! its box names (wall.rs): the thread records that folder as the run starts, and when the thread
//! goes ilo removes the folders it recorded, and nothing it would find by looking in `projects`
//! (#4437). The file of ids names those folders, its only paths. Nothing keeps a run outside a
//! box, as on Windows, to its folder, so the assistant's own removing takes out what it left:
//! Claude Code's `purge <folder> --yes` (the conversation, the folder's lines in its prompt
//! history and its entry in its config), and Codex's app-server deleting each thread it ran in
//! that folder, in the home it has of ilo's (codex.rs). ilo reads and writes nothing else of the
//! assistant's.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::runner::Cli;
use super::task::Road;
use super::tier::Tier;

pub mod cards;
pub mod log;
pub mod transcript;
pub mod unkept;

use cards::CardId;

/// The folder under the profile's that holds each kept task's own, and the file of their ids.
pub const FOLDER: &str = "Kept tasks";
/// The file of ids, in `FOLDER`: each kept conversation's id and its assistant.
const INDEX: &str = "index.json";
/// Where a file of ids that won't read is set aside, as it was (`Kept::read`).
const SET_ASIDE: &str = "index.json.unreadable";
/// What starts a Claude Code run that keeps nothing, which a kept run's id takes the place of.
const KEEP_NOTHING: &str = "--no-session-persistence";
/// How long the assistant gets to remove one conversation before it counts as not removed.
const REMOVING: Duration = Duration::from_secs(30);
/// How many of the assistant's runs remove conversations at once. A launch can have hundreds to
/// remove, each a run of its own, and one at a time took over a minute for 990 (#4446); a few at
/// once, each at a low priority, take a fraction of that without taking the machine from the
/// browser.
pub const AT_ONCE: usize = 4;

/// A kept conversation's id: a UUID ilo makes, which the assistant files the conversation under.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Id(String);

impl Id {
    /// A new one: a random UUID (version 4), as Claude Code's `--session-id` takes.
    pub fn new() -> Self {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).expect("the system has no random numbers");
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        Id(format!(
            "{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        ))
    }

    /// `text` as an id, if it has a UUID's shape: nothing else names a folder or reaches a command
    /// line, so a file someone changed can't point either elsewhere.
    pub fn parse(text: &str) -> Option<Self> {
        let shaped = text.len() == 36
            && text.bytes().enumerate().all(|(at, byte)| match at {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
            });
        shaped.then(|| Id(text.to_string()))
    }

    /// The id itself, for the assistant's command line and the file of ids alone.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for Id {
    fn default() -> Self {
        Self::new()
    }
}

/// None of it, so nothing that prints a value prints an id.
impl std::fmt::Debug for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Id(…)")
    }
}

/// What a run keeps of its conversation, which the runner starts it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Keep {
    /// Nothing: the conversation lives as long as the run.
    Nothing,
    /// The assistant keeps it under this id, new with this run.
    New(Id),
    /// The run goes on with the conversation the assistant kept under this id.
    Resume(Id),
}

/// Why a task a run before left has nowhere to work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nowhere {
    /// Its profile was deleted.
    Deleted,
    /// Its profile is there, with no Space of the user's left in it.
    NoSpace,
}

/// What a new run keeps: its conversation, whichever assistant it's on, under an id of its own.
/// Nothing the user sets decides it. The runner is told only what comes of it, never the reason.
pub fn decide() -> Keep {
    Keep::New(Id::new())
}

/// The longest name Claude Code files a folder's conversations under as it is: a longer one it
/// shortens with a hash ilo doesn't make, so a run in such a folder keeps nothing.
const PROJECT_NAME_MAX: usize = 200;

/// The name of the folder Claude Code keeps the conversations of a run in `dir` in, as it makes
/// it: `dir`'s real path, each character that isn't an ASCII letter or digit made a dash for each
/// of its UTF-16 units, as JavaScript counts them. None where it would shorten it, so the box
/// gives a kept run the one folder its conversation goes in.
pub fn project_name(dir: &Path) -> Option<String> {
    let mut name = String::new();
    for each in dir.to_str()?.chars() {
        match each.is_ascii_alphanumeric() {
            true => name.push(each),
            false => name.extend(std::iter::repeat_n('-', each.len_utf16())),
        }
    }
    (name.len() <= PROJECT_NAME_MAX).then_some(name)
}

/// Claude Code's arguments for a run that keeps what `keep` says, from a run's that keeps nothing.
/// A run going on with a conversation takes every other argument again, as Claude Code restores
/// none of them itself: its tools, its permissions and its settings are this run's own.
pub fn claude_args(mut args: Vec<String>, keep: &Keep) -> Vec<String> {
    let (flag, id) = match keep {
        Keep::Nothing => return args,
        Keep::New(id) => ("--session-id", id),
        Keep::Resume(id) => ("--resume", id),
    };
    let kept = [flag.to_string(), id.as_str().to_string()];
    match args.iter().position(|arg| arg == KEEP_NOTHING) {
        Some(at) => _ = args.splice(at..=at, kept),
        None => args.extend(kept),
    }
    args
}

/// The access a task comes back at when the user replies after it ended at `ended`: the one it
/// ended at, Full access too, which the user set and its chip shows. Only the app decides it, from
/// what it kept itself.
pub fn comes_back(ended: Tier) -> Tier {
    ended
}

/// What Claude Code says finding no conversation under the id it was to go on with, and what a
/// Codex run says in its place finding no thread in the task's folder (codex.rs).
pub const NO_CONVERSATION: &str = "No conversation found";

/// Whether what a run that went said, on its way out, is its assistant finding no conversation
/// to go on with: the assistant cleared it, was signed out or reinstalled.
pub fn gone(said: &str) -> bool {
    said.contains(NO_CONVERSATION)
}

/// `said` without `id`, for a log line: a run's last words may name the conversation.
pub fn without(said: &str, id: &Id) -> String {
    said.replace(id.as_str(), "…")
}

/// What a task says when `agent` no longer has the conversation it kept: ilo's line in its reply
/// field's place, and why a task that was to go on with it couldn't.
pub fn gone_words(agent: &str) -> String {
    format!("{agent} no longer has this conversation.")
}

/// How a task ended, as the file says it: the four its word tells apart (`task::Word`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    /// The user stopped it, or quit while it worked.
    Stopped,
    Failed,
    /// At its assistant's limit. When that resets isn't kept.
    Limit,
}

impl End {
    pub(crate) const ALL: [End; 4] = [End::Done, End::Stopped, End::Failed, End::Limit];

    /// Its state's word, as its card says it (`task::Word::of`).
    pub fn word(self) -> super::task::Word {
        use super::task::Word;
        match self {
            End::Done => Word::Done,
            End::Stopped => Word::Stopped,
            End::Failed => Word::Interrupted,
            End::Limit => Word::AtLimit,
        }
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            End::Done => "done",
            End::Stopped => "stopped",
            End::Failed => "failed",
            End::Limit => "limit",
        }
    }
}

/// The most of a title the file gives back, in characters: a name an agent gave is shorter, so
/// only a file someone changed has more.
const TITLE: usize = 80;

/// What the file says of a task, beside its conversation's id: all a task is after a quit, until
/// a reply takes it up. Of one that has ended, how and when. Of one under way (`Past::under_way`),
/// what the next launch is to find if the browser goes without another word, as when it's killed.
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    /// The name its agent gave it (#3690), or empty if it gave none: what the user asked, which
    /// names a task until then, is never kept.
    pub title: String,
    pub end: End,
    /// When it ended, in seconds since 1970.
    pub at: u64,
}

impl Past {
    /// A task under way since `at`, by `title`: if no end is ever written over it, its
    /// assistant's run broke off with the browser, which is a task that failed, and reads
    /// Interrupted. Its time is its start's, as when the browser went isn't known.
    pub fn under_way(title: String, at: u64) -> Past {
        let end = End::Failed;
        Past { title, end, at }
    }
}

/// A kept conversation, beside its task.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// Its task, or None once the task went and the conversation couldn't be removed with it, or
    /// for one an earlier run of the browser left, until `give` makes it a task again.
    pub task: Option<String>,
    /// What its task runs on: a program, which keeps the conversation itself under `id`, or a
    /// model in ilo's own loop, whose conversation is its card's (transcript.rs) and `id` names
    /// nothing outside this file.
    pub road: Road,
    pub id: Id,
    /// Its card's own id, which names the card's folder (cards.rs): never the conversation's.
    pub card: CardId,
    /// What the file says of its task, from its start and while it's listed: none for one
    /// deleted from the Archive, which a quit then leaves to be removed.
    pub past: Option<Past>,
    /// The profile its task was asked in, by the name of the profile's own folder, which names
    /// it from one run to the next where the core's number for it doesn't. Its task works in
    /// that profile's sessions and comes back in no other.
    pub profile: String,
    /// Why its task has nowhere to work, if it hasn't, so it takes no reply.
    pub nowhere: Option<Nowhere>,
    /// The assistant no longer has it: a reply found none.
    pub gone: bool,
    /// The user's replies that took the task up again, each by how many messages of theirs came
    /// before it and the access it came back at: ilo's line goes over each.
    pub resumed: Vec<(usize, Tier)>,
    /// The names of the places its runs left something running in, each until a later launch's
    /// sweep of it comes clean: a place's name alone, never its mark, a process or a path.
    pub left: Vec<String>,
    /// The folders under its assistant's `projects` its boxed runs wrote, each recorded as the
    /// run started, which go with it: none for a thread whose runs had no box.
    projects: Vec<PathBuf>,
    /// Its removal is under way.
    removing: bool,
    /// Its removal failed: it's still there, for the user to try again.
    stuck: bool,
}

/// The conversations ilo holds an id for.
#[derive(Debug, Default)]
pub struct Kept {
    records: Vec<Record>,
    /// The tasks whose conversation was removed from under them, as Remove All does: each had
    /// one, where a task with files never did, and the two say so apart.
    removed_from: Vec<String>,
    /// The file of ids wouldn't read and couldn't be set aside: it's never written over.
    unreadable: bool,
}

impl Kept {
    /// How many it holds an id for: not a promise each still takes a reply.
    pub fn count(&self) -> usize {
        self.records.len()
    }

    /// Whether a Remove All (Settings) or Clear (Library › Threads, of one `profile`) removes
    /// `record`: not one whose task is still at work, which keeps its own as its assistant is
    /// writing it. The question and the removal both ask this, so what's counted is what goes
    /// (#4537).
    pub fn goes(record: &Record, working: &[String], profile: Option<&str>) -> bool {
        let at_work = (record.task.as_ref()).is_some_and(|task| working.contains(task));
        !at_work && profile.is_none_or(|profile| record.profile == profile)
    }

    /// How many `goes` takes, for the question before it.
    pub fn removable(&self, working: &[String], profile: Option<&str>) -> usize {
        (self.records.iter())
            .filter(|record| Self::goes(record, working, profile))
            .count()
    }

    /// How many of them the last try couldn't remove.
    pub fn stuck(&self) -> usize {
        (self.records.iter()).filter(|record| record.stuck).count()
    }

    /// `task`'s, while it isn't being removed.
    pub fn of(&self, task: &str) -> Option<&Record> {
        (self.records.iter())
            .find(|record| record.task.as_deref() == Some(task) && !record.removing)
    }

    /// Whether `task` had a conversation kept that has since been removed from under it.
    pub fn had(&self, task: &str) -> bool {
        self.removed_from.iter().any(|each| each == task)
    }

    /// `task` goes for good, so nothing is said of it again.
    pub fn forget(&mut self, task: &str) {
        self.removed_from.retain(|each| each != task);
    }

    pub fn of_mut(&mut self, task: &str) -> Option<&mut Record> {
        (self.records.iter_mut())
            .find(|record| record.task.as_deref() == Some(task) && !record.removing)
    }

    /// Holds `id` for `task`, new, or with no task for one an earlier run left, of which the
    /// file says `past`.
    fn hold_for(
        &mut self,
        task: Option<&str>,
        road: Road,
        id: Id,
        card: CardId,
        profile: &str,
        past: Option<Past>,
    ) {
        self.records.push(Record {
            task: task.map(String::from),
            road,
            id,
            card,
            past,
            profile: profile.to_string(),
            nowhere: None,
            gone: false,
            resumed: Vec::new(),
            left: Vec::new(),
            projects: Vec::new(),
            removing: false,
            stuck: false,
        });
    }

    /// Holds `id` for `task`, new, asked in `profile` and under way since `at`.
    pub fn hold(&mut self, task: &str, road: impl Into<Road>, id: Id, profile: &str, at: u64) {
        let under_way = Past::under_way(String::new(), at);
        self.hold_for(
            Some(task),
            road.into(),
            id,
            CardId::new(),
            profile,
            Some(under_way),
        );
    }

    /// The tasks an earlier run of the browser left that ended, each by its conversation's id,
    /// the last to end first: those `read` took that the file says more of than an id.
    pub fn left(&self) -> Vec<(Id, Road, Past)> {
        // The last held first, so of two that ended in one second the later is the newer.
        let mut left: Vec<_> = (self.records.iter().rev())
            .filter(|record| record.task.is_none() && !record.removing)
            .filter_map(|record| {
                Some((record.id.clone(), record.road.clone(), record.past.clone()?))
            })
            .collect();
        left.sort_by_key(|(.., past)| std::cmp::Reverse(past.at));
        left
    }

    /// The conversation under `id`, which an earlier run left, is `task`'s from now: a task of
    /// this run's.
    pub fn give(&mut self, id: &Id, task: &str) {
        for record in self.records.iter_mut().filter(|record| record.id == *id) {
            record.task = Some(task.to_string());
        }
    }

    /// The tasks the file has a row for, whose conversation takes a reply once the task has
    /// ended: one under way is among them.
    pub fn listed(&self) -> impl Iterator<Item = &str> {
        (self.records.iter())
            .filter(|record| record.past.is_some() && !record.gone && !record.removing)
            .filter_map(|record| record.task.as_deref())
    }

    /// The ids to remove of those `which` picks, each with its assistant, now marked as under way
    /// so none is taken up or removed twice meanwhile.
    pub fn removing(&mut self, which: impl Fn(&Record) -> bool) -> Vec<(Id, Road)> {
        let removed_from = &mut self.removed_from;
        (self.records.iter_mut())
            .filter(|record| !record.removing && which(record))
            .map(|record| {
                record.removing = true;
                record.stuck = false;
                // Its task has gone, or is left with none.
                removed_from.extend(record.task.take());
                (record.id.clone(), record.road.clone())
            })
            .collect()
    }

    /// `task`'s run started in a box that lets it write `project`, its own folder under its
    /// assistant's `projects`: the folder goes with the task from now. One not shaped as a kept
    /// run's is never recorded.
    pub fn made(&mut self, task: &str, project: &Path) {
        let Some(record) = self.of_mut(task).filter(|_| is_project(project)) else {
            return;
        };
        if !record.projects.iter().any(|each| each == project) {
            record.projects.push(project.to_path_buf());
        }
    }

    /// The folders under the assistant's `projects` recorded for the conversation under `id`.
    pub fn projects_of(&self, id: &Id) -> Vec<PathBuf> {
        (self.records.iter())
            .find(|record| record.id == *id)
            .map(|record| record.projects.clone())
            .unwrap_or_default()
    }

    /// The card of the conversation under `id`, while the browser holds it.
    pub fn card_of(&self, id: &Id) -> Option<CardId> {
        (self.records.iter())
            .find(|record| record.id == *id)
            .map(|record| record.card.clone())
    }

    /// The cards of the tasks the file lists: those a launch's sweep leaves (cards.rs).
    pub fn cards(&self) -> Vec<CardId> {
        (self.records.iter())
            .filter(|record| record.past.is_some() && !record.removing)
            .map(|record| record.card.clone())
            .collect()
    }

    /// The sweep of `place` came clean: the row that carried its name no longer does. None if no
    /// row did; else that row's task, if it has one.
    pub fn came_clean(&mut self, place: &str) -> Option<Option<String>> {
        let record = (self.records.iter_mut())
            .find(|record| record.left.iter().any(|each| each == place))?;
        record.left.retain(|each| each != place);
        Some(record.task.clone())
    }

    /// A removal ended: the id goes if the conversation did, else it stays, marked.
    pub fn removed(&mut self, id: &Id, removed: bool) {
        match removed {
            true => self.records.retain(|record| record.id != *id),
            false => {
                for record in self.records.iter_mut().filter(|record| record.id == *id) {
                    record.removing = false;
                    record.stuck = true;
                }
            }
        }
    }

    /// Takes what an earlier run of the browser left in `root`'s file, each with no task: one
    /// that ended, with what the file says of it, for `left` and `give` to make a task of again,
    /// and one with an id alone, held only to be removed. Whether it read a file: with none,
    /// the look for it is all this does. One that won't read, as a crash in a write before they
    /// were made in one step could leave, is never taken as one holding none, whose cards a sweep
    /// would take (#4537): it's set aside as it was, or else never written over.
    pub fn read(&mut self, root: &Path) -> bool {
        let Ok(saved) = std::fs::read(root.join(INDEX)) else {
            return false;
        };
        let Ok(Value::Array(saved)) = serde_json::from_slice::<Value>(&saved) else {
            let aside = root.join(SET_ASIDE);
            let set = !aside.exists() && std::fs::rename(root.join(INDEX), aside).is_ok();
            self.unreadable = !set;
            log!("browser: the file of kept threads won't read, and is kept as it was");
            return false;
        };
        for each in &saved {
            let text = |key: &str| each.get(key).and_then(Value::as_str);
            let id = text("id").and_then(Id::parse);
            let cli =
                text("cli").and_then(|cli| Cli::ALL.into_iter().find(|each| each.id() == cli));
            // A thread in the loop, by its account's and model's ids, one line each.
            let looped = (text("account").zip(text("model")))
                .filter(|(account, model)| !format!("{account}{model}").contains(char::is_control))
                .map(|(account, model)| Road::Loop {
                    account: account.into(),
                    model: model.into(),
                });
            let (Some(id), Some(road)) = (id, cli.map(Road::Program).or(looped)) else {
                continue;
            };
            if self.records.iter().any(|record| record.id == id) {
                continue;
            }
            // A folder's own name and nothing more: one with a path in it names no profile.
            let profile = text("profile").filter(|name| !name.contains(['/', '\\']));
            // A row with no card of its own gets a new id, which names no card there is.
            let card = text("card").and_then(CardId::parse).unwrap_or_default();
            self.hold_for(None, road, id, card, profile.unwrap_or_default(), None);
            // Only folders shaped as a kept run's own, so a file someone changed names no other.
            if let Some(record) = self.records.last_mut() {
                record.projects = (each.get("projects").and_then(Value::as_array).into_iter())
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(PathBuf::from)
                    .filter(|path| is_project(path))
                    .collect();
            }
            let end =
                text("state").and_then(|end| End::ALL.into_iter().find(|each| each.id() == end));
            let at = each.get("ended").and_then(Value::as_u64);
            if let (Some(end), Some(at), Some(record)) = (end, at, self.records.last_mut()) {
                // One line of a title's length, as the app wrote it.
                let title: String = (text("title").unwrap_or_default().chars())
                    .filter(|each| !each.is_control())
                    .take(TITLE)
                    .collect();
                record.past = Some(Past { title, end, at });
                // Names a place is made with, and nothing else.
                let left = (each
                    .get("left")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten())
                .filter_map(Value::as_str)
                .filter(|name| super::wall::leftovers::is_name(name));
                record.left = left.map(String::from).collect();
            }
        }
        true
    }

    /// Whether a launch's sweep may take the cards no row names: never while a file of ids that
    /// wouldn't read is kept, as they may be its rows'.
    pub fn sweeps(&self, root: &Path) -> bool {
        !self.unreadable && !root.join(SET_ASIDE).exists()
    }

    /// Writes what's held to `root`'s file, which only its owner can read, or removes the file
    /// and the folder with none left: each conversation's id and assistant, and of a task that
    /// is listed, what `Past` holds and its profile.
    pub fn write(&self, root: &Path) {
        if self.unreadable {
            return;
        }
        if self.records.is_empty() {
            _ = std::fs::remove_file(root.join(INDEX));
            // Only if it's empty.
            _ = std::fs::remove_dir(root);
            return;
        }
        let saved: Vec<Value> = (self.records.iter())
            .map(|record| {
                let mut row = match &record.road {
                    Road::Program(cli) => json!({ "id": record.id.as_str(), "cli": cli.id() }),
                    Road::Loop { account, model } => {
                        json!({ "id": record.id.as_str(), "account": account, "model": model })
                    }
                };
                // On every row, one held only to be removed too: its folders go with it.
                let projects: Vec<_> = (record.projects.iter())
                    .filter_map(|path| path.to_str())
                    .collect();
                if !projects.is_empty() {
                    row["projects"] = json!(projects);
                }
                let listed = record.task.is_some() && !record.gone && !record.removing;
                if let Some(past) = record.past.as_ref().filter(|_| listed) {
                    row["title"] = json!(past.title);
                    row["state"] = json!(past.end.id());
                    row["ended"] = json!(past.at);
                    row["profile"] = json!(record.profile);
                    row["card"] = json!(record.card.as_str());
                    if !record.left.is_empty() {
                        row["left"] = json!(record.left);
                    }
                }
                row
            })
            .collect();
        _ = std::fs::create_dir_all(root);
        _ = super::clients::write_private(
            &root.join(INDEX),
            Value::from(saved).to_string().as_bytes(),
        );
    }
}

/// The folder a kept task runs in, in `root`: its id's, which is a UUID and so no path elsewhere.
pub fn folder(root: &Path, id: &Id) -> PathBuf {
    root.join(id.as_str())
}

/// `id`'s folder as the system resolves it, if it's one of `root`'s own: directly inside it, by
/// its real path, whatever links stand in the way. Made if it's missing, as the assistant files
/// the conversation by its path whether or not it's still there.
fn own_folder(root: &Path, id: &Id) -> Option<PathBuf> {
    let id = Id::parse(id.as_str())?;
    let folder = folder(root, &id);
    _ = std::fs::create_dir_all(&folder);
    let (root, folder) = (root.canonicalize().ok()?, folder.canonicalize().ok()?);
    (folder.parent() == Some(root.as_path()) && folder.is_dir()).then_some(folder)
}

/// Whether `path` has the shape of a kept run's own folder under its assistant's `projects`: whole,
/// in a folder named `projects`, and named as `project_name` names a folder in `FOLDER` by an id.
/// The one check on a folder ilo removes of the assistant's, which only a record names to it.
pub fn is_project(path: &Path) -> bool {
    let (Some(projects), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
    else {
        return false;
    };
    let kept = project_name(Path::new(FOLDER)).unwrap_or_default();
    let named = (name.len().checked_sub(36)).is_some_and(|at| {
        name.is_char_boundary(at)
            && Id::parse(&name[at..]).is_some()
            && name[..at].ends_with(&format!("-{kept}-"))
    });
    path.is_absolute()
        && named
        && projects
            .file_name()
            .is_some_and(|each| each == super::wall::rules::PROJECTS_NAME)
        // By its text, as Windows reads `..` in a `\\?\` path as a name.
        && !(path.to_str().unwrap_or_default().split(['/', '\\']))
            .any(|each| each == ".." || each == ".")
}

/// Removes what boxed runs kept under `id` in `root`: each of `projects` the thread recorded, then
/// the task's own folder. A box let those runs write nothing else of the assistant's, so nothing
/// is left for `remove`'s purge, which isn't run. A folder that's a link is never followed. True
/// once all are gone, or were already; false if one may still be there, to try again.
pub fn remove_projects(projects: &[PathBuf], root: &Path, id: &Id) -> bool {
    let mut gone = true;
    for project in projects.iter().filter(|project| is_project(project)) {
        let removed = match std::fs::symlink_metadata(project) {
            Ok(found) if found.is_dir() => std::fs::remove_dir_all(project).is_ok(),
            // A link or a file in its place is the box's refusal at work: never followed.
            Ok(_) => std::fs::remove_file(project).is_ok(),
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        };
        gone &= removed;
    }
    if !gone {
        return false;
    }
    let Some(folder) = own_folder(root, id) else {
        return false;
    };
    std::fs::remove_dir_all(&folder).is_ok() || !folder.exists()
}

/// Removes the conversation kept under `id` in `root`, for a thread whose runs had no box: `cli`'s
/// program removes what its run in the task's folder left, then the folder goes. Still
/// needed: nothing keeps a run outside a box (Claude Code on Windows, a record from before #4437)
/// to its folder, so it may have written its prompt history and its config too, which no folder
/// ilo recorded holds. True once it's gone, or was already; false if it may still be there, when
/// nothing of ilo's is removed either, so it can be tried again. Only a folder ilo made is ever
/// named to the assistant, checked right before it's asked. It waits on the assistant, so it's
/// never run on the UI's thread.
pub fn remove(cli: Cli, program: &Path, path: Option<&str>, root: &Path, id: &Id) -> bool {
    let Some(folder) = own_folder(root, id) else {
        return false;
    };
    let removed = match cli {
        Cli::Claude => claude_remove(program, path, root, &folder),
        // Codex files a thread by its folder as the run was given it: that, and its real path.
        Cli::Codex => codex_remove(program, path, &[self::folder(root, id), folder.clone()]),
    };
    removed && (std::fs::remove_dir_all(&folder).is_ok() || !folder.exists())
}

/// Claude Code's `purge` of what its run in `folder` left.
fn claude_remove(program: &Path, path: Option<&str>, root: &Path, folder: &Path) -> bool {
    let mut command = crate::child::command(program);
    // The whole command: remove what's kept for this one folder, without asking.
    command
        .arg("purge")
        .arg(folder)
        .arg("--yes")
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let Ok(mut child) = crate::child::spawn_low(&mut command) else {
        return false;
    };
    // The standard library waits with no limit, so this looks again until it ends or its time is
    // up: on a thread of the removal's own, for as long as the removal takes.
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < REMOVING => {
                std::thread::sleep(Duration::from_millis(20))
            }
            _ => {
                _ = child.kill();
                _ = child.wait();
                return false;
            }
        }
    };
    // Removed, or 1: it had nothing for the folder, which is as good as removed.
    matches!(status.code(), Some(0 | 1))
}

/// Codex's app-server, in its home of ilo's, deleting each thread run in one of `folders`: true
/// once it has deleted them all, or found none. Its time is REMOVING, as Claude Code's is.
fn codex_remove(program: &Path, path: Option<&str>, folders: &[PathBuf]) -> bool {
    use std::io::{BufRead, Write};
    let Ok(home) = super::codex::made_home() else {
        return false;
    };
    let mut command = crate::child::command(program);
    command
        .arg("app-server")
        .env(super::codex::HOME_VAR, &home)
        .current_dir(&home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let Ok(mut child) = crate::child::spawn_low(&mut command) else {
        return false;
    };
    let mut input = child.stdin.take().expect("piped");
    let output = child.stdout.take().expect("piped");
    let (send, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(output)
            .lines()
            .map_while(Result::ok)
        {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + REMOVING;
    let cwd: Vec<String> = (folders.iter())
        .map(|f| f.to_string_lossy().into_owned())
        .collect();
    const LIST: u64 = 2;
    const DELETE: u64 = 100;
    let removed = (|| {
        let mut say = |message: Value| writeln!(input, "{message}").and_then(|_| input.flush());
        say(json!({
            "id": 1,
            "method": "initialize",
            "params": {
                "clientInfo": { "name": env!("APP_NAME").to_lowercase(), "title": env!("APP_NAME"), "version": env!("CARGO_PKG_VERSION") },
                "capabilities": { "experimentalApi": true },
            },
        }))
        .ok()?;
        let mut deleting = 0;
        loop {
            let line = lines.recv_timeout(deadline.saturating_duration_since(Instant::now()));
            let Ok(message) = serde_json::from_str::<Value>(&line.ok()?) else {
                continue;
            };
            let Some(id) = message.get("id").and_then(Value::as_u64) else {
                continue;
            };
            if message.get("error").is_some() {
                return Some(false);
            }
            match id {
                1 => {
                    say(json!({ "method": "initialized" })).ok()?;
                    let params = json!({ "cwd": cwd, "limit": 100 });
                    say(json!({ "id": LIST, "method": "thread/list", "params": params })).ok()?;
                }
                LIST => {
                    let threads = message.pointer("/result/data").and_then(Value::as_array);
                    let threads = threads.into_iter().flatten();
                    for thread in threads.filter_map(|thread| thread.get("id")?.as_str()) {
                        let params = json!({ "threadId": thread });
                        let delete = json!({ "id": DELETE + deleting, "method": "thread/delete", "params": params });
                        say(delete).ok()?;
                        deleting += 1;
                    }
                    if deleting == 0 {
                        return Some(true);
                    }
                }
                id if id >= DELETE => {
                    deleting -= 1;
                    if deleting == 0 {
                        return Some(true);
                    }
                }
                _ => {}
            }
        }
    })();
    // Its input closes first, as an npm shim's node ends with it.
    drop(input);
    _ = child.kill();
    _ = child.wait();
    removed == Some(true)
}

/// Runs `remove` on each of `all`, no more than `at_once` at a time, on threads of the removal's
/// own, and gives each back with whether it was removed, in the order they ended. It waits for
/// every one, so it's never run on the UI's thread.
pub fn remove_each<T: Send>(
    all: Vec<T>,
    at_once: usize,
    remove: impl Fn(&T) -> bool + Sync,
) -> Vec<(T, bool)> {
    let threads = at_once.clamp(1, all.len().max(1));
    let next = std::sync::Mutex::new(all.into_iter());
    let ended = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            // The next is taken with the lock held for that alone, never across a removal.
            let work = || loop {
                let Some(each) = next.lock().unwrap().next() else {
                    break;
                };
                let removed = remove(&each);
                ended.lock().unwrap().push((each, removed));
            };
            // A thread that can't be made leaves its share to those that were.
            _ = (std::thread::Builder::new().name("kept removal".into())).spawn_scoped(scope, work);
        }
    });
    // None was made: this thread does them all.
    let mut ended = ended.into_inner().unwrap();
    for each in next.into_inner().unwrap() {
        let removed = remove(&each);
        ended.push((each, removed));
    }
    ended
}

#[cfg(test)]
mod tests;
