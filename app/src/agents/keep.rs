//! Keep as My Tab (#4462 point 5): the user takes one of a thread's tabs out of it, into their own
//! tabs in the Space they're in. The thread's conversation says so in one quiet line, and from
//! then on a call of the thread's on that tab is refused with why. Only the user's press does it:
//! an assistant that asks to is refused. Two ways give it back (#4520): dragging the tab onto the
//! thread's card, and Allow on the line of the thread's ask_for_tab for it.

use gpui::Context;
use serde_json::Value;

use super::lines::Happened;
use super::{Agents, Gone, ToolResult, held, site};

/// What an assistant's call on a tab the user kept is answered (KT3).
pub const KEPT_THEIRS: &str =
    "Not done: the user kept this tab as their own. Open a new tab if you still need the page.";
/// What an assistant that asks to take a tab out of its thread is answered (KT4).
pub const ONLY_THE_USER: &str = "Not done: only the user can take a tab out of a thread.";
/// The tool an assistant would take a tab out of its thread with, which only says it can't.
pub const GIVE_TO_USER: &str = "give_tab_to_user";
/// The activity log's actions for the user's keep and its way back, as its other entries for a
/// tab the user kept and one they gave name them.
const KEPT: &str = "kept";
const GIVEN: &str = "given";

impl Agents {
    /// Who acts in the task `key`'s tabs, as the core knows it, and on which connection.
    fn acting_as(&self, key: &str) -> Option<(String, u64)> {
        let task = self.task(key)?;
        Some(match &task.session {
            Some(session) => (session.agent.clone(), session.connection),
            None => (task.agent.clone(), 0),
        })
    }

    /// Keep as My Tab on `tab`, one of the task `key`'s pages: it moves to the top of the Today
    /// tabs of the user's Space in view, the user's now, with its sound on, and the task never
    /// acts on it again unless the user gives it back.
    pub(super) fn keep_as_mine(&mut self, key: &str, tab: u64, cx: &mut Context<Self>) {
        let Some(task) = self.task(key) else {
            return;
        };
        if self.pages(task, cx).contains(&tab) {
            self.keep(key, tab, true, cx);
        }
    }

    /// Takes `tab`, the task `key`'s, into the user's tabs as Keep as My Tab does: the user's
    /// Not Now on a step or an ask leaves them a tab they could otherwise not find (#4520).
    /// `note` is whether the log has no entry of the keep yet. Where the core refuses the move,
    /// as out of a private thread's Space, the tab stays the task's. Whether it moved.
    pub(super) fn keep(&mut self, key: &str, tab: u64, note: bool, cx: &mut Context<Self>) -> bool {
        let Some(task) = self.task(key) else {
            return false;
        };
        let home = self.browser.user_space(task.space);
        let Some((agent, connection)) = self.acting_as(key) else {
            return false;
        };
        let page = self.browser.tab(tab, cx);
        let title = match page.title.is_empty() {
            true => site(&page.url),
            false => page.title.to_string(),
        };
        // Before it moves, so the move doesn't read as one to any Space of the user's.
        let before = self.gone.insert(tab, (agent.clone(), Gone::Kept));
        self.browser.move_tab(tab, home, cx);
        if self.browser.space_of(tab, cx) != home {
            match before {
                Some(before) => _ = self.gone.insert(tab, before),
                None => _ = self.gone.remove(&tab),
            }
            log!("browser: task {key} keeps {tab} as the user's, refused: it didn't move");
            return false;
        }
        self.went(tab, &agent, Gone::Kept);
        if let Some(task) = self.task_mut(key) {
            task.kept_tabs.retain(|each| *each != tab);
            task.kept_tabs.push(tab);
        }
        self.browser.set_muted(tab, false);
        self.place_in(
            key,
            Happened::KeptTab {
                title: title.into(),
            },
        );
        if note {
            self.note_on(&agent, connection, KEPT, &site(&page.url), "", "");
        }
        log!("browser: task {key} keeps {tab} as the user's in space {home}");
        cx.notify();
        true
    }

    /// The task, by its key, whose tab `tab` the user kept from `agent`, which acts in it.
    pub(super) fn kept_tab_of(&self, agent: &str, tab: u64) -> Option<String> {
        (self.tasks.tasks.iter())
            .filter(|task| task.kept_tabs.contains(&tab))
            .map(|task| task.agent.to_string())
            .find(|key| {
                self.acting_as(key)
                    .is_some_and(|(acting, _)| acting == agent)
            })
    }

    /// The tab dragged onto the task `key`'s card goes back to it, if it's one the user kept
    /// from it: in its Space again, and its to act on. Its line stays, as what happened. An ask
    /// for it that waits is answered, as Allow would.
    pub(super) fn give_back(&mut self, key: &str, tab: u64, cx: &mut Context<Self>) {
        if (self.held.get(&tab)).is_some_and(|held| held.kept.as_deref() == Some(key)) {
            return self.let_go(tab, held::Event::Give, cx);
        }
        let Some((agent, connection)) = self.acting_as(key) else {
            return;
        };
        if !self.take_back(key, tab, cx) {
            return;
        }
        let url = self.browser.tab(tab, cx).url;
        self.note_on(&agent, connection, GIVEN, &site(&url), "", "");
    }

    /// Moves `tab`, which the user kept from the task `key`, back into its Space, its to act on
    /// again. Whether it went.
    pub(super) fn take_back(&mut self, key: &str, tab: u64, cx: &mut Context<Self>) -> bool {
        let Some(task) = self.task(key).filter(|task| task.kept_tabs.contains(&tab)) else {
            return false;
        };
        let space = task.space;
        if !self.browser.give_tab(tab, space, cx) {
            return false;
        }
        self.gone.remove(&tab);
        if let Some(task) = self.task_mut(key) {
            task.kept_tabs.retain(|each| *each != tab);
            if let Some(session) = &mut task.session
                && !session.tabs.contains(&tab)
            {
                session.tabs.push(tab);
            }
        }
        log!("browser: task {key} takes {tab} back in space {space}");
        cx.notify();
        true
    }

    /// An assistant's give_tab_to_user: refused whatever it names, as only the user takes a tab
    /// out of a thread, and logged.
    pub(super) fn refuse_give(
        &mut self,
        agent: &str,
        connection: u64,
        _: &Value,
        reply: &std::sync::mpsc::Sender<ToolResult>,
    ) {
        self.note_on(agent, connection, GIVE_TO_USER, "", "", ONLY_THE_USER);
        _ = reply.send(ToolResult::error(ONLY_THE_USER));
    }
}
