use serde_json::Value;

use super::found::{
    Found, FromProfile, NOT_WEB_PAGE, Node, Note, Space, SpaceFrom, Tab, opens_here, quiet,
};

pub const OPEN_DIA: &str = "Open Dia to import its Spaces and pinned tabs.";
pub const DENIED: &str = "macOS didn't allow reading Dia's tabs, so its Spaces and pinned tabs weren't imported. Allow it in System Settings › Privacy & Security › Automation.";
pub const UNREADABLE: &str = "Dia didn't answer, so its Spaces and pinned tabs weren't imported.";
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Tabs(String),
    NotRunning,
    Denied,
    Failed,
}

fn note(said: &'static str) -> Option<Note> {
    Some(Note { said, action: None })
}
pub fn found(answer: &Answer, from: impl Fn(&str, usize) -> FromProfile) -> Found {
    let mut found = Found::default();
    match answer {
        Answer::NotRunning => found.note = note(OPEN_DIA),
        Answer::Denied => found.note = note(DENIED),
        Answer::Failed => found.note = note(UNREADABLE),
        Answer::Tabs(json) => match serde_json::from_str::<Value>(json) {
            Ok(root) => spaces(&root, &from, &mut found),
            Err(_) => found.note = note(UNREADABLE),
        },
    }
    found
}

struct Gathered {
    name: String,
    index: usize,
    pinned: Vec<Tab>,
    today: Vec<Tab>,
}

fn spaces(root: &Value, from: &impl Fn(&str, usize) -> FromProfile, found: &mut Found) {
    let mut all: Vec<Gathered> = Vec::new();
    let mut skipped = 0;
    let windows = list(root.get("windows"));
    for window in windows {
        for (at, profile) in list(window.get("profiles")).iter().enumerate() {
            let name = text(profile.get("name"));
            let index = profile
                .get("index")
                .and_then(Value::as_u64)
                .map_or(at, |index| index as usize);
            let space = match all
                .iter()
                .position(|each| each.name == name && each.index == index)
            {
                Some(at) => &mut all[at],
                None => {
                    all.push(Gathered {
                        name,
                        index,
                        pinned: Vec::new(),
                        today: Vec::new(),
                    });
                    all.last_mut().expect("just pushed")
                }
            };
            for tab in list(profile.get("tabs")) {
                let url = text(tab.get("url"));
                if quiet(&url) {
                    continue;
                }
                if !web(&url) {
                    skipped += 1;
                    continue;
                }
                let title = text(tab.get("title"));
                let made = Tab {
                    name: if title.is_empty() { url.clone() } else { title },
                    url,
                };
                let held = |tabs: &[Tab]| tabs.iter().any(|each| each.url == made.url);
                if tab.get("isPinned").and_then(Value::as_bool) == Some(true) {
                    space.today.retain(|each| each.url != made.url);
                    if !held(&space.pinned) {
                        space.pinned.push(made);
                    }
                } else if !held(&space.pinned) && !held(&space.today) {
                    space.today.push(made);
                }
            }
        }
    }
    for space in all {
        if space.pinned.is_empty() && space.today.is_empty() {
            continue;
        }
        found.spaces.push(Space {
            from: SpaceFrom::Sidebar,
            name: if space.name.is_empty() {
                "Dia".into()
            } else {
                space.name.clone()
            },
            profile: from(&space.name, space.index),
            icon: String::new(),
            theme: None,
            pinned: space.pinned.into_iter().map(Node::Tab).collect(),
            today: space.today,
        });
    }
    found.leave_out(NOT_WEB_PAGE, skipped);
}

fn web(url: &str) -> bool {
    opens_here(url) && !url.trim_start().to_ascii_lowercase().starts_with("file:")
}

fn list(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn text(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .map_or_else(String::new, |text| text.trim().to_string())
}

#[cfg(test)]
#[path = "dia_live_tests.rs"]
mod tests;
