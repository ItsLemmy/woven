//! Keep as My Tab (#4462 point 5): the user takes one of a thread's tabs out of it, into their own
//! tabs in the Space they're in. The thread's conversation says so in one quiet line, and from
//! then on a call of the thread's on that tab is refused with why. Only the user's press does it:
//! an assistant that asks to is refused. Dragging the tab back onto the thread's card gives it
//! back, the one way back.

use gpui::Context;
use serde_json::Value;

use super::lines::Happened;
use super::{Agents, Gone, ToolResult, site};

/// What an assistant's call on a tab the user kept is answered (KT3).
pub const KEPT_THEIRS: &str =
    "Not done: the user kept this tab as their own. Open a new tab if you still need the page.";
/// What an assistant that asks to take a tab out of its thread is answered (KT4).
pub const ONLY_THE_USER: &str = "Not done: only the user can take a tab out of a thread.";
/// The tool an assistant would take a tab out of its thread with, which only says it can't.
pub const GIVE_TO_USER: &str = "give_tab_to_user";
/// A tile's ⋯ menu's one item (KT1), which also names a keep the core refused in the log.
pub const KEEP_AS_MY_TAB: &str = "Keep as My Tab";
/// The activity log's actions for the user's keep and its way back, as its other entries for a
/// tab the user kept and one they gave name them.
pub const KEPT: &str = "kept";
pub const GIVEN: &str = "given";
/// Why the log has a keep or a private thread's give-back refused: the core left the tab where it
/// was. Its entry's title says it
/// (`tools::words`), so these words are the log's alone.
const NOT_MOVED: &str = "the core didn't move the tab";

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
    /// acts on it again unless the user gives it back. A private window's thread's goes into that
    /// window's Space, the one place the core lets a tab leave a private session for (#4465).
    pub(super) fn keep_as_mine(&mut self, key: &str, tab: u64, cx: &mut Context<Self>) {
        let Some(task) = self.task(key) else {
            return;
        };
        if !self.pages(task, cx).contains(&tab) {
            return;
        }
        let (space, private) = (task.space, task.private);
        // A private window shows its one Space alone, so the one it was asked from is the one in
        // view; once the window has gone, there's none to keep it in.
        let home = match private {
            true => (self.browser.private_space(task.home)).then_some(task.home),
            false => Some(self.browser.user_space(task.space)),
        };
        let Some((agent, connection)) = self.acting_as(key) else {
            return;
        };
        let page = self.browser.tab(tab, cx);
        let title = match page.title.is_empty() {
            true => site(&page.url),
            false => page.title.to_string(),
        };
        // Before it moves, so the move doesn't read as one to any Space of the user's.
        self.went(tab, &agent, Gone::Kept);
        if let Some(home) = home {
            self.browser.move_tab(tab, home, cx);
        }
        // The core refuses a private session's tab anywhere but a private window of it while the
        // session runs, and an engine before #4465 refuses it there too: then it's the thread's.
        let Some(home) = home.filter(|_| !self.browser.space_tab_ids(space, cx).contains(&tab))
        else {
            self.gone.remove(&tab);
            self.note_on(&agent, connection, KEPT, &site(&page.url), "", NOT_MOVED);
            log!("browser: task {key} keeps {tab}, refused");
            return;
        };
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
        self.note_on(&agent, connection, KEPT, &site(&page.url), "", "");
        log!("browser: task {key} keeps {tab} as the user's in space {home}");
        cx.notify();
    }

    /// The tab dragged onto the task `key`'s card goes back to it, if it's one the user kept
    /// from it: in its Space again, and its to act on. Its line stays, as what happened.
    pub(super) fn give_back(&mut self, key: &str, tab: u64, cx: &mut Context<Self>) {
        let Some(task) = self.task(key).filter(|task| task.kept_tabs.contains(&tab)) else {
            return;
        };
        let (space, private) = (task.space, task.private);
        let Some((agent, connection)) = self.acting_as(key) else {
            return;
        };
        // A private session's Space takes no given tab: the page goes back by the one move the
        // core lets into it, from a private window of its profile while the session runs (#4465).
        let back = match private {
            true => {
                self.browser.move_tab(tab, space, cx);
                self.browser.space_tab_ids(space, cx).contains(&tab)
            }
            false => self.browser.give_tab(tab, space, cx),
        };
        if !back {
            // Refused, as once the session has ended: the tab stays the user's, kept.
            if private {
                let url = self.browser.tab(tab, cx).url;
                self.note_on(&agent, connection, GIVEN, &site(&url), "", NOT_MOVED);
                log!("browser: task {key} takes {tab} back, refused");
            }
            return;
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
        let url = self.browser.tab(tab, cx).url;
        self.note_on(&agent, connection, GIVEN, &site(&url), "", "");
        log!("browser: task {key} takes {tab} back in space {space}");
        cx.notify();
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
