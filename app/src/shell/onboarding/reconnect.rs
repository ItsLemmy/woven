//! The move's Other apps (#4510): each app that was connected under ilo's name, which no longer
//! reaches the browser, as a row with its Connect Again (the command's Install Again). Only the
//! user's press connects one; the step itself connects nothing.

use gpui::{Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px};

use super::card::{self, Inks};
use super::other_apps::Progress;
use super::{Shell, Step};
use crate::agents::{Agents, Client};
use crate::settings_rows::{self, named_button};

/// The apps connected under ilo's name as the card began, in Settings' order: the rows stay as
/// each connects again.
pub(super) fn stale(agents: &Agents) -> Vec<Client> {
    (Client::ALL.into_iter())
        .filter(|&client| agents.is_stale(client))
        .collect()
}

/// Where `client`'s row is.
pub(super) fn progress(agents: &Agents, client: Client) -> Progress {
    match (agents.is_pending(client), agents.is_connected(client)) {
        (true, _) => Progress::Working,
        (false, true) => Progress::Done,
        (false, false) => Progress::Off,
    }
}

/// The words for `client` at `progress`: its button's, or what shows in the button's place.
pub(super) fn label(client: Client, progress: Progress) -> &'static str {
    match (client, progress) {
        (Client::Command, Progress::Off) => "Install Again",
        (Client::Command, Progress::Working) => "Installing…",
        (Client::Command, Progress::Done) => "Installed",
        (_, Progress::Off) => "Connect Again",
        (_, Progress::Working) => "Connecting…",
        (_, Progress::Done) => "Connected",
    }
}

/// The button's id, one a row.
fn id(client: Client) -> &'static str {
    match client {
        Client::ClaudeCode => "onboarding-reconnect-claude-code",
        Client::Codex => "onboarding-reconnect-codex",
        Client::Other => "onboarding-reconnect-other",
        Client::Command => "onboarding-reconnect-command",
    }
}

impl Shell {
    /// The step's rows and its quiet note under them.
    pub(super) fn reconnect_rows(&self, inks: Inks, cx: &mut Context<Self>) -> gpui::AnyElement {
        let look = super::switch_look(inks);
        let a11y = self.a11y;
        let clients = (self.onboarding.as_ref()).map_or(&[][..], |o| &o.reconnect[..]);
        // The preview has no Agents: its rows are as nothing has connected them yet.
        let agents = crate::agents::global(cx);
        let rows: Vec<gpui::Div> = (clients.iter().copied())
            .map(|client| {
                let at = (agents.as_ref())
                    .map_or(Progress::Off, |agents| progress(agents.read(cx), client));
                let words = label(client, at);
                let control = match at {
                    Progress::Off => {
                        let agents = agents.clone();
                        card::small(id(client), words.into(), inks)
                            .when(a11y, |control| named_button(control, words))
                            // Nothing says which: the card logs no pick (#4093's floor).
                            .on_click(move |_, _, cx| {
                                if let Some(agents) = &agents {
                                    agents.update(cx, |agents, cx| agents.connect(client, cx))
                                }
                            })
                            .relative()
                            .children(self.place(Step::Reconnect, client.id()))
                            .into_any_element()
                    }
                    Progress::Working => div()
                        .text_color(inks.text_2())
                        .child(words)
                        .into_any_element(),
                    Progress::Done => div()
                        .flex()
                        .items_center()
                        .gap(px(crate::tokens::shell::onboarding::card::FOOT_GAP / 2.))
                        .child(card::check_disc(inks))
                        .child(words)
                        .into_any_element(),
                };
                let line: SharedString = "Set up for ilo".into();
                settings_rows::detailed_row(&look, client.name(), line, Some(control))
            })
            .collect();
        let rows = (!rows.is_empty()).then(|| settings_rows::group(&look, rows));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(crate::tokens::shell::onboarding::card::FOOT_GAP))
            .children(rows)
            .child(
                div()
                    .text_color(inks.text_2())
                    .child("You can do this later in Settings › Other apps."),
            )
            .into_any_element()
    }
}
