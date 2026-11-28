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

/// What the bar says, its title and the line under it, and the tab it's about.
pub(super) fn bar_words(bar: &Bar) -> (String, String, u64) {
    match bar {
        Bar::Working {
            name, doing, tab, ..
        } => (format!("{name} is at work"), doing.to_string(), *tab),
        Bar::Held { name, why, tab } => (format!("{name} needs you"), why.to_string(), *tab),
    }
}
