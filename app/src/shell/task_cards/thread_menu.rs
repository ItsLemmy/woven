use gpui::{Context, Pixels, Point, SharedString, prelude::*};

use super::card::ARCHIVE_THREAD;
use crate::agents::task::{Card, TaskAction};
use crate::shell::menus::MenuAction;
use crate::shell::undo::{Edit, What};
use crate::shell::{MenuEntry, Naming, Renaming, Shell, field_opens};
use crate::text_input::TextInput;

pub(in crate::shell) const RENAME: &str = "Rename…";
pub(in crate::shell) const GENERATE_NAME: &str = "Generate Name";
pub(in crate::shell) const NAMING: &str = "Naming…";
pub(in crate::shell) const MOVE_TO: &str = "Move to";
pub(in crate::shell) const STOP: &str = "Stop";

impl Shell {
    pub(in crate::shell) fn thread_card(&self, agent: &str) -> Option<&Card> {
        self.task_cards.iter().find(|card| card.agent == agent)
    }

    pub(in crate::shell) fn thread_menu(
        &mut self,
        agent: SharedString,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.end_hovers(cx);
        let mut items: Vec<(MenuEntry, MenuAction)> = Vec::new();
        let named = agent.clone();
        items.push((
            MenuEntry::new(RENAME, true),
            Box::new(move |shell, cx| shell.rename_thread(named, cx)),
        ));
        let naming = self.thread_card(&agent).is_some_and(|card| card.naming);
        if !naming && self.browser.names_thread(&agent, cx) {
            let named = agent.clone();
            items.push((
                MenuEntry::new(GENERATE_NAME, true),
                Box::new(move |shell, cx| shell.generate_name(named, cx)),
            ));
        }
        let homes = self.thread_homes(&agent);
        if homes.len() > 1 {
            let parent = items.len();
            items.push((MenuEntry::new(MOVE_TO, true), Box::new(|_, _| {})));
            for (space, name, home) in homes {
                let agent = agent.clone();
                let entry = self.space_entry(space, name, true).checked(home);
                items.push((
                    entry.under(parent),
                    Box::new(move |shell, cx| {
                        if !home {
                            shell.move_thread(agent, space, cx)
                        }
                    }),
                ));
            }
        }
        if self.thread_runs(&agent) {
            let stopped = agent.clone();
            items.push((
                MenuEntry::new(STOP, true),
                Box::new(move |shell, cx| {
                    log!("browser: command stop-task via thread menu");
                    shell.browser.task(stopped, TaskAction::Stop, cx)
                }),
            ));
        }
        items.push((MenuEntry::line(), Box::new(|_, _| {})));
        items.push((
            MenuEntry::new(ARCHIVE_THREAD, true),
            Box::new(move |shell, cx| {
                log!("browser: command archive-thread via thread menu");
                shell.dismiss_task(agent, cx)
            }),
        ));
        self.show_menu(items, position, None, cx);
    }

    fn thread_homes(&self, agent: &str) -> Vec<(u64, SharedString, bool)> {
        let Some(card) = self.thread_card(agent).filter(|_| !self.one_space()) else {
            return Vec::new();
        };
        let profile_of =
            |id: u64| (self.spaces.iter().chain(&self.task_spaces)).find(|space| space.id == id);
        let Some(profile) =
            (profile_of(card.space).or_else(|| profile_of(card.home))).map(|space| space.profile)
        else {
            return Vec::new();
        };
        (self.spaces.iter())
            .filter(|space| space.agent.is_empty() && space.profile == profile)
            .map(|space| (space.id, space.name.clone(), space.id == card.home))
            .collect()
    }

    pub(in crate::shell) fn move_thread(
        &mut self,
        agent: SharedString,
        space: u64,
        cx: &mut Context<Self>,
    ) {
        let Some(home) = self.thread_card(&agent).map(|card| card.home) else {
            return;
        };
        if !self.moves_thread_to(&agent, space) {
            return;
        }
        log!("browser: command move-thread via thread menu");
        self.browser
            .task(agent.clone(), TaskAction::MoveTo(space), cx);
        self.keep(
            What::MOVE_THREAD,
            Some(Edit::MoveThread { agent, home }),
            cx,
        );
    }

    pub(in crate::shell) fn moves_thread_to(&self, agent: &str, space: u64) -> bool {
        (self.thread_homes(agent).into_iter()).any(|(each, _, home)| each == space && !home)
    }

    pub(in crate::shell) fn rename_thread(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        let Some(title) = self.thread_card(&agent).map(|card| card.title.clone()) else {
            return;
        };
        let n = super::number(&agent);
        log!("browser: rename thread {n}");
        let colors = Self::form_colors(cx);
        let name = cx.new(|cx| {
            TextInput::new("Thread name", cx)
                .follows(colors)
                .with_text(title)
        });
        self.renaming = Some(Renaming {
            opened: field_opens(),
            naming: Naming::Thread(n),
            name,
            in_library: false,
            _watches: Vec::new(),
        });
        self.dock(cx);
        self.take_keyboard(cx);
        self.focus_renaming = true;
        cx.notify();
    }

    pub(in crate::shell) fn name_thread(&mut self, n: u64, name: String, cx: &mut Context<Self>) {
        let card = (self.task_cards.iter()).find(|card| super::number(&card.agent) == n);
        let Some((agent, title, user_named)) =
            card.map(|card| (card.agent.clone(), card.title.clone(), card.user_named))
        else {
            return;
        };
        if name.is_empty() || *name == *title {
            return;
        }
        self.names_asked.remove(&agent);
        self.browser
            .task(agent.clone(), TaskAction::Rename(name.into()), cx);
        self.keep(
            What::RENAME_THREAD,
            Some(Edit::RenameThread {
                agent,
                title,
                user_named,
            }),
            cx,
        );
    }

    pub(in crate::shell) fn generate_name(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        let Some(card) = self.thread_card(&agent) else {
            return;
        };
        let (title, user_named) = (card.title.clone(), card.user_named);
        log!("browser: command generate-name via thread menu");
        self.names_asked.insert(agent.clone(), (title, user_named));
        self.browser.task(agent, TaskAction::GenerateName, cx);
    }

    pub(in crate::shell) fn names_landed(&mut self, cards: &[Card]) -> Vec<Edit> {
        let mut landed = Vec::new();
        self.names_asked.retain(|agent, (title, user_named)| {
            let Some(card) = cards.iter().find(|card| card.agent == *agent) else {
                return false;
            };
            if card.naming {
                return true;
            }
            if card.title != *title {
                landed.push(Edit::RenameThread {
                    agent: agent.clone(),
                    title: title.clone(),
                    user_named: *user_named,
                });
            }
            false
        });
        landed
    }

    pub(in crate::shell) fn thread_renaming(&self, n: u64) -> Option<&Renaming> {
        (self.renaming.as_ref()).filter(|renaming| renaming.naming == Naming::Thread(n))
    }
}
