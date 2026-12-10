use std::path::PathBuf;

use super::dia_live::{self, Answer};
use super::found::{Found, FromProfile, Note};
use super::read::{self, ReadError};
use super::sources::Source;

pub const TABS: &str = "tabs.db";
pub const ENCRYPTED: &str = "Dia encrypts its Spaces, so they can't be imported.";

const LIVE: bool = cfg!(all(target_os = "macos", not(test)));

pub fn files(source: &Source) -> Vec<PathBuf> {
    files_for(source, LIVE)
}

fn files_for(source: &Source, live: bool) -> Vec<PathBuf> {
    if !live {
        return Vec::new();
    }
    (source.profiles.iter())
        .map(|profile| profile.path.join(TABS))
        .filter(|path| path.is_file())
        .collect()
}

pub fn read(source: &Source) -> Result<Option<Found>, ReadError> {
    if !LIVE || files_for(source, true).is_empty() {
        return Ok(None);
    }
    Ok(Some(asked(source, &ask())))
}

fn asked(source: &Source, answer: &Answer) -> Found {
    dia_live::found(answer, |name, index| {
        let profile = (source.profiles.iter())
            .find(|profile| profile.name == name)
            .or_else(|| source.profiles.get(index));
        profile.map_or(FromProfile::Default, read::from)
    })
}

pub fn note(source: &Source) -> Option<Note> {
    note_for(source, LIVE)
}

fn note_for(source: &Source, live: bool) -> Option<Note> {
    (!live && (source.profiles.iter()).any(|profile| profile.path.join(TABS).is_file())).then_some(
        Note {
            said: ENCRYPTED,
            action: None,
        },
    )
}

#[cfg(all(target_os = "macos", not(test)))]
fn ask() -> Answer {
    osascript::ask()
}

#[cfg(not(all(target_os = "macos", not(test))))]
fn ask() -> Answer {
    Answer::Failed
}

#[cfg(all(target_os = "macos", not(test)))]
mod osascript {
    use std::io::Read;
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::Answer;
    use crate::child::command;

    const TIMEOUT: Duration = Duration::from_secs(8);
    const LARGEST: u64 = 16 << 20;

    const SCRIPT: &str = r#"
const app = Application("Dia");
if (!app.running()) {
  JSON.stringify({ running: false });
} else {
  JSON.stringify({
    running: true,
    windows: app.windows().map(window => ({
      profiles: window.profiles().map(profile => ({
        name: profile.name(),
        index: profile.index(),
        tabs: profile.tabs().map(tab => ({
          id: String(tab.id()),
          title: tab.title(),
          url: tab.url(),
          isPinned: tab.isPinned(),
          isFocused: tab.isFocused(),
        })),
      })),
    })),
  });
}
"#;

    pub fn ask() -> Answer {
        let Ok(mut child) = command("/usr/bin/osascript")
            .args(["-l", "JavaScript", "-e", SCRIPT])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        else {
            return Answer::Failed;
        };
        let (sender, receiver) = mpsc::channel();
        if let Some(pipe) = child.stdout.take() {
            drain(pipe, 0, sender.clone());
        }
        if let Some(pipe) = child.stderr.take() {
            drain(pipe, 1, sender.clone());
        }
        drop(sender);
        let mut text = [String::new(), String::new()];
        for _ in 0..2 {
            match receiver.recv_timeout(TIMEOUT) {
                Ok((which, bytes)) => text[which] = String::from_utf8_lossy(&bytes).into_owned(),
                Err(_) => {
                    child.kill().ok();
                    child.wait().ok();
                    return Answer::Failed;
                }
            }
        }
        let status = child.wait();
        let [out, err] = text;
        if status.is_ok_and(|status| status.success()) {
            return reply(out.trim());
        }
        match err.contains("-1743") || err.to_lowercase().contains("not authorized") {
            true => Answer::Denied,
            false => Answer::Failed,
        }
    }

    fn drain(
        pipe: impl Read + Send + 'static,
        which: usize,
        sender: mpsc::Sender<(usize, Vec<u8>)>,
    ) {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.take(LARGEST).read_to_end(&mut bytes).ok();
            sender.send((which, bytes)).ok();
        });
    }

    fn reply(out: &str) -> Answer {
        match serde_json::from_str::<serde_json::Value>(out) {
            Ok(root)
                if root.get("running").and_then(|running| running.as_bool()) == Some(false) =>
            {
                Answer::NotRunning
            }
            Ok(_) => Answer::Tabs(out.to_string()),
            Err(_) => Answer::Failed,
        }
    }
}

#[cfg(test)]
#[path = "dia_tests.rs"]
mod tests;
