use std::sync::mpsc;

use gpui::Context;

use super::{State, as_title};
use crate::agents::{Agents, ToolResult};

pub const FILED: &str = "filed";
pub const USER_PLACED: &str = "The user moved this task to a Space, so it stays there.";
const NO_SPACE: &str = "This task can't move to another Space: it's in a private window.";

struct Choice {
    space: u64,
    name: String,
    shown: String,
}

impl Agents {
    fn choices(&self, spaces: Vec<u64>) -> Vec<Choice> {
        (spaces.into_iter())
            .map(|space| {
                let name = self.browser.space_name(space);
                let shown = as_title(&name);
                Choice { space, name, shown }
            })
            .collect()
    }

    fn live_key(&self, agent: &str, connection: u64) -> Option<String> {
        (self.tasks.tasks.iter())
            .find(|task| {
                task.state == State::Working
                    && (task.session.as_ref()).is_some_and(|session| {
                        session.agent == agent && session.connection == connection
                    })
            })
            .map(|task| task.agent.clone())
    }

    pub(in crate::agents) fn list_spaces(
        &mut self,
        agent: &str,
        connection: u64,
        reply: mpsc::Sender<ToolResult>,
        cx: &mut Context<Self>,
    ) {
        let key = self.live_key(agent, connection);
        let (home, choices) = match key.as_deref().and_then(|key| self.task(key)) {
            Some(task) => (task.home, self.thread_choices(&task.agent)),
            None => {
                let (profile, home) = match self.browser.agent_space(agent) {
                    0 => {
                        let allowed = self.allowed_profiles(agent).into_iter().next();
                        let profile = allowed.map(|profile| profile.folder).unwrap_or_default();
                        let home = self.browser.profile_space(&profile);
                        (profile, home)
                    }
                    space => (self.browser.space_profile(space), self.session_home(space)),
                };
                let spaces = match profile.is_empty() {
                    true => Vec::new(),
                    false => self.browser.user_spaces(&profile),
                };
                let home = match spaces.contains(&home) {
                    true => home,
                    false => spaces.first().copied().unwrap_or_default(),
                };
                (home, self.choices(spaces))
            }
        };
        match (key.as_deref())
            .and_then(|key| self.task_mut(key))
            .and_then(|task| task.session.as_mut())
        {
            Some(session) => session.spaces_told = true,
            None => _ = (self.tasks.spaces_told).insert((agent.to_string(), connection)),
        }
        self.note(agent, connection, "list_spaces", "", "");
        cx.notify();
        _ = reply.send(match choices.is_empty() {
            true => ToolResult::text(NO_SPACE),
            false => ToolResult::text(
                (choices.iter())
                    .map(|choice| match choice.space == home {
                        true => format!("* {}", choice.shown),
                        false => choice.shown.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        });
    }

    fn thread_choices(&self, key: &str) -> Vec<Choice> {
        self.choices(self.homes_for(key))
    }

    pub(super) fn spaces_untold(&mut self, key: &str) -> Option<String> {
        let told = (self.task(key)?.session.as_ref())?.spaces_told;
        let choices = self.thread_choices(key);
        if told || choices.len() < 2 {
            return None;
        }
        let session = self.task_mut(key)?.session.as_mut()?;
        session.spaces_told = true;
        let home = self.task(key)?.home;
        let here = choices.iter().find(|choice| choice.space == home)?;
        let others: Vec<&str> = (choices.iter())
            .filter(|choice| choice.space != home)
            .map(|choice| choice.shown.as_str())
            .collect();
        Some(format!(
            "Your card is in the user's Space “{}”; their others are {}. If the task fits one of \
             those better, call title again with its name as space.",
            here.shown,
            others.join(", ")
        ))
    }

    pub(super) fn file_in_space(
        &mut self,
        key: &str,
        agent: &str,
        connection: u64,
        asked: &str,
    ) -> Result<String, String> {
        let choices = self.thread_choices(key);
        if choices.is_empty() {
            self.note(agent, connection, FILED, "", NO_SPACE);
            return Err(NO_SPACE.to_string());
        }
        let wanted = asked.to_lowercase();
        let found = (choices.iter()).find(|choice| {
            [&choice.name, &choice.shown]
                .iter()
                .any(|name| name.trim().to_lowercase() == wanted)
        });
        let Some(found) = found else {
            let names: Vec<&str> = choices.iter().map(|choice| choice.shown.as_str()).collect();
            let why = format!(
                "There's no Space “{}”. The user's Spaces are {}.",
                as_title(asked),
                names.join(", ")
            );
            self.note(
                agent,
                connection,
                FILED,
                "",
                "There's no Space by that name.",
            );
            return Err(why);
        };
        let (space, shown) = (found.space, found.shown.clone());
        if let Some(session) = self.task_mut(key).and_then(|task| task.session.as_mut()) {
            session.spaces_told = true;
        }
        let task = self.task_mut(key).expect("a task, as found");
        let home = task.home;
        let placed = (choices.iter().find(|choice| choice.space == home))
            .filter(|_| task.user_placed && home != space);
        if let Some(here) = placed {
            let here = here.shown.clone();
            self.note(agent, connection, FILED, "", USER_PLACED);
            return Ok(format!(
                "The user moved this task to “{here}”, so it stays there."
            ));
        }
        if home == space {
            return Ok(format!("Your card is in the Space “{shown}”."));
        }
        task.home = space;
        task.user_placed = false;
        log!("browser: task {key} filed in space {space} by its agent");
        self.kept_placed(key);
        self.note_on(agent, connection, FILED, "", &shown, "");
        Ok(format!("Your card is in the Space “{shown}”."))
    }
}
