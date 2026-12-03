use std::time::Instant;

use gpui::Context;

use super::{Task, as_title};
use crate::agents::Agents;

impl Agents {
    pub(super) fn rename_task(&mut self, agent: &str, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        let Some(task) = self.task_mut(agent).filter(|_| !name.is_empty()) else {
            return;
        };
        task.title = as_title(name).into();
        task.user_named = true;
        task.named = Some(Instant::now());
        log!("browser: task {agent} renamed by the user");
        self.kept_named(agent);
        self.kept_placed(agent);
        cx.notify();
    }

    pub fn homes_for(&self, agent: &str) -> Vec<u64> {
        let Some(task) = self.task(agent).filter(|task| !task.private) else {
            return Vec::new();
        };
        let profile = self.browser.space_profile(own_space(task));
        self.browser.user_spaces(&profile)
    }

    pub(super) fn move_task(&mut self, agent: &str, space: u64, cx: &mut Context<Self>) {
        if !self.homes_for(agent).contains(&space) {
            return;
        }
        let Some(task) = self.task_mut(agent).filter(|task| task.home != space) else {
            return;
        };
        task.home = space;
        log!("browser: task {agent} moved to space {space}");
        self.kept_placed(agent);
        cx.notify();
    }

    pub(super) fn kept_placed(&mut self, agent: &str) {
        let (Some(root), Some(task)) = (self.kept_root(), self.task(agent)) else {
            return;
        };
        let (space, named) = (self.browser.space_name(task.home), task.user_named);
        let Some(record) = self.tasks.kept.of_mut(agent) else {
            return;
        };
        if (record.space.as_str(), record.named) == (space.as_str(), named) {
            return;
        }
        (record.space, record.named) = (space, named);
        self.tasks.kept.write(&root);
    }

    pub(super) fn kept_home(&self, profile: &str, space: &str) -> Option<u64> {
        (self.browser.user_spaces(profile).into_iter())
            .find(|&each| !space.is_empty() && self.browser.space_name(each) == space)
    }
}

fn own_space(task: &Task) -> u64 {
    match task.space {
        0 => task.home,
        space => space,
    }
}
