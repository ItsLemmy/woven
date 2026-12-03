use gpui::Context;

use super::{Task, as_title};
use crate::agents::{Agents, kept};

impl Agents {
    pub(super) fn rename_task(
        &mut self,
        agent: &str,
        name: &str,
        by_user: bool,
        cx: &mut Context<Self>,
    ) {
        let name = name.trim();
        if !name.is_empty() {
            self.stop_naming(agent);
        }
        let Some(task) = self.task_mut(agent).filter(|_| !name.is_empty()) else {
            return;
        };
        task.title = as_title(name).into();
        task.user_named = by_user;
        match by_user {
            true => log!("browser: task {agent} renamed by the user"),
            false => log!("browser: task {agent} given back its agent's name"),
        }
        self.kept_named(agent);
        self.kept_placed(agent);
        cx.notify();
    }

    pub fn homes_for(&self, agent: &str) -> Vec<u64> {
        let Some(task) = self
            .task(agent)
            .filter(|task| !task.private && task.home != 0)
        else {
            return Vec::new();
        };
        let profile = self.profile_of(task);
        self.browser.user_spaces(&profile)
    }

    fn profile_of(&self, task: &Task) -> String {
        let kept = (self.tasks.kept.of(&task.agent)).filter(|record| !record.profile.is_empty());
        match (task.space, kept) {
            (0, Some(record)) => record.profile.clone(),
            (0, None) => self.browser.space_profile(task.home),
            (space, _) => self.browser.space_profile(space),
        }
    }

    pub(super) fn move_task(&mut self, agent: &str, space: u64, cx: &mut Context<Self>) {
        if !self.homes_for(agent).contains(&space) {
            return;
        }
        let Some(task) = self.task_mut(agent).filter(|task| task.home != space) else {
            return;
        };
        task.home = space;
        task.user_placed = true;
        log!("browser: task {agent} moved to space {space}");
        self.kept_placed(agent);
        cx.notify();
    }

    pub(super) fn kept_placed(&mut self, agent: &str) {
        if let Some(root) = self.kept_root()
            && self.placed_changed(agent)
        {
            self.tasks.kept.write(&root);
        }
    }

    pub(super) fn placed_changed(&mut self, agent: &str) -> bool {
        let Some(task) = self.task(agent) else {
            return false;
        };
        let space = kept::space_key(&self.browser.space_name(task.home));
        let named = task.user_named;
        let Some(record) = self.tasks.kept.of_mut(agent) else {
            return false;
        };
        if (record.space.as_str(), record.named) == (space.as_str(), named) {
            return false;
        }
        (record.space, record.named) = (space, named);
        true
    }

    pub(super) fn kept_home(&self, profile: &str, space: &str) -> Option<u64> {
        (self.browser.user_spaces(profile).into_iter()).find(|&each| {
            !space.is_empty() && kept::space_key(&self.browser.space_name(each)) == space
        })
    }

    pub(super) fn rehome_orphans(&mut self, cx: &mut Context<Self>) {
        let shown: Vec<String> = (self.tasks.tasks.iter())
            .filter(|task| !task.dismissed && !task.deleted)
            .map(|task| task.agent.clone())
            .collect();
        let mut rehomed = false;
        for agent in &shown {
            rehomed |= self.rehome(agent);
        }
        if rehomed {
            cx.notify();
        }
    }

    pub(super) fn rehome(&mut self, agent: &str) -> bool {
        let homes = self.homes_for(agent);
        let Some(&space) = homes.first() else {
            return false;
        };
        let Some(task) = self
            .task_mut(agent)
            .filter(|task| !homes.contains(&task.home))
        else {
            return false;
        };
        task.home = space;
        task.user_placed = false;
        log!("browser: task {agent} lost its space, now in {space}");
        self.kept_placed(agent);
        true
    }
}
