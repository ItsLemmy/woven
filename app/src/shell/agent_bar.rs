//! What the strip under an agent's page watched says (#365): while the agent is at work there,
//! what it did last, with Stop; on a tab it handed the user, what it asked of them. A thread's tabs
//! stay its own, so nothing on the strip takes one over or hands it back (#4462). ⌘. is Stop while
//! the agent is at work, with focus in the page too. The strip is the task area's (task_area.rs).

use gpui::{App, Context, SharedString};

use super::{Shell, commands::keystroke_label, extensions::keystroke_text};
use crate::agents::Status;

/// What the bar shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Bar {
    /// The agent with the id `agent` is at work in `tab`, having last done `doing`.
    Working {
        agent: SharedString,
        name: SharedString,
        doing: SharedString,
        tab: u64,
    },
    /// The user holds the tab shown from the agent, handed to them for `why`.
    Held {
        name: SharedString,
        why: SharedString,
        tab: u64,
    },
}

impl Bar {
    /// The agent's name, as its card has it.
    pub(super) fn name(&self) -> SharedString {
        match self {
            Bar::Working { name, .. } | Bar::Held { name, .. } => name.clone(),
        }
    }
}

/// The bar's Stop, which is Stop Loading's key elsewhere, so the bar takes it only while it shows
/// Stop. Escape, Stop Loading's other key, stays the page's, as an agent stopped by a stray escape
/// would lose its work.
const STOP_KEY: &str = "cmd-.";

/// ⌘. for Stop while the UI has the keyboard, before it's Stop Loading. The page hands it over
/// before it sees it (`run_agent_key`).
pub(super) fn bind(cx: &mut App) {
    cx.intercept_keystrokes(|event, _, cx| {
        if crate::dialog::awaits_answer(cx) {
            return;
        }
        let Some(shell) = super::commands::key_shell(cx) else {
            return;
        };
        let keystroke = keystroke_text(&event.keystroke);
        if shell
            .update(cx, |shell, cx| shell.run_agent_key(&keystroke, cx))
            .unwrap_or(false)
        {
            cx.stop_propagation();
        }
    })
    .detach();
}

impl Shell {
    /// Stops the agent at work in the Space shown if `keystroke` is the bar's Stop, and says
    /// whether it did.
    pub fn run_agent_key(&mut self, keystroke: &str, cx: &mut Context<Self>) -> bool {
        if keystroke == STOP_KEY && self.stop_talk(cx) {
            return true;
        }
        let Some(Bar::Working { agent, .. }) = self.agent_bar().filter(|_| keystroke == STOP_KEY)
        else {
            return false;
        };
        self.browser.stop_agent(agent, cx);
        true
    }

    /// As `run_agent_key`, for a key the agent's page would get first. Every other key, ⌘↩ too, is
    /// the page's: typing in a thread's page is using it, not taking it (#4462).
    pub fn run_agent_page_key(&mut self, keystroke: &str, cx: &mut Context<Self>) -> bool {
        self.run_agent_key(keystroke, cx)
    }

    /// What the agents do and what the user holds from them, as the Agents tell every window.
    pub fn set_agent_status(&mut self, status: Vec<Status>, cx: &mut Context<Self>) {
        if self.agent_status != status {
            self.agent_status = status;
            cx.notify();
        }
    }

    /// A press on the page of the agent's tab `tab`, which a window shows, or on its dialog
    /// (tab_page_pressed). In a page of the task the window watches, the one watched or one beside
    /// it in its split view, typing follows the press, whether or not the press itself reached the
    /// page (#4518). The tab stays the thread's: a press is using it, not taking it (#4462).
    pub fn page_pressed(&mut self, tab: u64, cx: &mut Context<Self>) {
        // The core keeps a task's split views: what the window shows of the task watched is the
        // page watched and those beside it.
        let Some((space, shown)) = self.agent_page() else {
            return;
        };
        if !space.pinned.contains(&tab) && !space.today.contains(&tab) {
            return;
        }
        let space = space.id;
        if !self.agent_status.iter().any(|each| each.space == space) {
            return;
        }
        // check.sh reads this line.
        log!("browser: agent page pressed in {tab}");
        // Not under a dialog of ilo's over it, which keeps the keys it was pressed for. A press on
        // Chrome's own dialog over the page comes the same way, and that dialog takes the keyboard
        // back as its page takes it (dialog_keys::PageFocused).
        if self.page_dialogs.contains_key(&tab) {
            return;
        }
        // The page beside the one watched shows focused first, as a click there focuses it.
        if tab != shown {
            self.task_select(tab, cx);
        }
        self.browser.focus_page(cx);
    }

    /// The bar of the agent's page the window shows (`agent_page`), if the agent is at work in its
    /// Space or the user holds that page.
    pub(super) fn agent_bar(&self) -> Option<Bar> {
        let (space, shown) = self.agent_page()?;
        let status = self
            .agent_status
            .iter()
            .find(|status| status.space == space.id)?;
        let name = status.name.clone();
        if let Some((tab, why)) = status.held.iter().find(|(tab, _)| *tab == shown) {
            return Some(Bar::Held {
                name,
                why: why.clone(),
                tab: *tab,
            });
        }
        let tab = self.agents_at.get(&status.agent).copied()?;
        let doing = status.doing.clone();
        Some(Bar::Working {
            agent: status.agent.clone(),
            name,
            doing,
            tab,
        })
    }

    /// Why the user holds `tab` from its agent, if they do: what the agent asked of them.
    pub(super) fn held_why(&self, tab: u64) -> Option<SharedString> {
        (self.agent_status.iter())
            .flat_map(|status| status.held.iter())
            .find(|(each, _)| *each == tab)
            .map(|(_, why)| why.clone())
    }
}

/// Stop's key as a chip after its words shows it: ⌘. on the Mac, and off it Ctrl+., as a menu
/// spells it.
pub(super) fn stop_keys() -> String {
    keystroke_label(STOP_KEY)
}
