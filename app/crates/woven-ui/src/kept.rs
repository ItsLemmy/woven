use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window, prelude::*};

use crate::cell::{Cell, LIST_WIDTH, Look, link};
use crate::model::{self, Snapshot, TabInfo};
use crate::tokens::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Select(u64),
    Keep(u64),
    Unkeep(u64),
    Close(u64),
    Reopen(u64),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    closed: Vec<u64>,
}

impl Kept {
    pub fn is_closed(&self, tab: u64) -> bool {
        self.closed.contains(&tab)
    }

    pub fn act(&mut self, action: Action) -> Action {
        match action {
            Action::Close(tab) => {
                self.closed.retain(|&each| each != tab);
                self.closed.push(tab);
            }
            Action::Select(tab) | Action::Reopen(tab) | Action::Unkeep(tab) => {
                self.closed.retain(|&each| each != tab)
            }
            Action::Keep(_) => {}
        }
        action
    }

    pub fn undo(&mut self) -> Option<Action> {
        self.closed.pop().map(Action::Reopen)
    }

    pub fn reconcile(&mut self, snapshot: &Snapshot) {
        self.closed
            .retain(|&tab| snapshot.kept().any(|kept| kept.id == tab));
    }
}

pub type OnAct = Rc<dyn Fn(Action, &mut Window, &mut App)>;

fn send(on: &OnAct, action: Action) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let on = on.clone();
    move |_, window, cx| on(action, window, cx)
}

pub fn rows(
    kept: &Kept,
    snapshot: &Snapshot,
    theme: &'static Theme,
    on: &OnAct,
) -> Vec<AnyElement> {
    let selected = snapshot.selected;
    let mut rows: Vec<AnyElement> = (snapshot.kept())
        .map(|tab: &TabInfo| {
            let closed = kept.is_closed(tab.id);
            let cell = Cell::new(
                ("kept-row", tab.id),
                theme,
                LIST_WIDTH,
                model::monogram(&tab.title),
                SharedString::from(tab.title.to_string()),
            );
            let cell = match (closed, tab.id == selected) {
                (true, _) => cell
                    .look(Look::Quiet)
                    .cue("Closed", theme.ink3)
                    .on_click(send(on, Action::Reopen(tab.id))),
                (false, true) => cell
                    .look(Look::Lifted)
                    .on_click(send(on, Action::Select(tab.id))),
                (false, false) => cell.on_click(send(on, Action::Select(tab.id))),
            };
            let cell = match closed {
                true => cell,
                false => cell.reveal(link(
                    ("kept-close", tab.id),
                    theme,
                    "Close",
                    send(on, Action::Close(tab.id)),
                )),
            };
            cell.reveal(link(
                ("kept-unkeep", tab.id),
                theme,
                "Un-keep",
                send(on, Action::Unkeep(tab.id)),
            ))
            .into_any_element()
        })
        .collect();
    let selected_open = snapshot.open().find(|tab| tab.id == selected);
    if let Some(tab) = selected_open {
        rows.push(
            Cell::new("kept-this", theme, LIST_WIDTH, "☆", "Keep this tab")
                .look(Look::Quiet)
                .cue(
                    SharedString::from(model::host(&tab.url).to_string()),
                    theme.ink3,
                )
                .on_click(send(on, Action::Keep(tab.id)))
                .into_any_element(),
        );
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: u64, pinned: bool) -> TabInfo {
        TabInfo {
            id,
            title: "Tab".into(),
            url: "https://example.com".into(),
            pinned,
        }
    }

    #[test]
    fn closing_a_kept_tab_keeps_it_and_undo_reopens_the_last_one_first() {
        let mut kept = Kept::default();
        assert_eq!(kept.act(Action::Close(1)), Action::Close(1));
        kept.act(Action::Close(2));
        assert!(kept.is_closed(1) && kept.is_closed(2));
        assert_eq!(kept.undo(), Some(Action::Reopen(2)));
        assert!(!kept.is_closed(2));
        assert_eq!(kept.undo(), Some(Action::Reopen(1)));
        assert_eq!(kept.undo(), None);
    }

    #[test]
    fn closing_twice_undoes_once_and_selecting_a_closed_tab_reopens_it() {
        let mut kept = Kept::default();
        kept.act(Action::Close(1));
        kept.act(Action::Close(1));
        kept.act(Action::Close(3));
        kept.act(Action::Select(3));
        assert!(!kept.is_closed(3));
        assert_eq!(kept.undo(), Some(Action::Reopen(1)));
        assert_eq!(kept.undo(), None);
    }

    #[test]
    fn unkeeping_forgets_the_close_and_keep_is_its_reverse() {
        let mut kept = Kept::default();
        kept.act(Action::Close(4));
        assert_eq!(kept.act(Action::Unkeep(4)), Action::Unkeep(4));
        assert!(!kept.is_closed(4));
        assert_eq!(kept.act(Action::Keep(4)), Action::Keep(4));
        assert!(!kept.is_closed(4), "a kept tab comes back open");
        assert_eq!(kept.undo(), None);
    }

    #[test]
    fn a_tab_unkept_elsewhere_drops_out_of_the_undo_stack() {
        let mut kept = Kept::default();
        kept.act(Action::Close(1));
        kept.act(Action::Close(2));
        let snapshot = Snapshot {
            tabs: vec![tab(1, false), tab(2, true)],
            ..Default::default()
        };
        kept.reconcile(&snapshot);
        assert!(!kept.is_closed(1) && kept.is_closed(2));
    }
}
