use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px, rgba};

use crate::cell::{Cell, LIST_WIDTH, Look, link};
use crate::model;
use crate::tokens::{Theme, size, space, text};

pub const DAY: i64 = 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub title: Arc<str>,
    pub url: Arc<str>,
    pub at: i64,
    pub closed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day {
    Today,
    Yesterday,
    Older,
}

impl Day {
    pub fn label(self) -> &'static str {
        match self {
            Day::Today => "Today",
            Day::Yesterday => "Yesterday",
            Day::Older => "Older",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Reopen(u64),
    Forget(u64),
    ForgetSince(i64),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Earlier {
    entries: Vec<Entry>,
    today: i64,
    filter: String,
}

pub fn matches(query: &str, title: &str, url: &str) -> bool {
    let title = title.to_lowercase();
    let host = model::host(url).to_lowercase();
    (query.to_lowercase().split_whitespace())
        .all(|word| title.contains(word) || host.contains(word))
}

impl Earlier {
    pub fn set(&mut self, mut entries: Vec<Entry>, today: i64) {
        entries.sort_by(|a, b| b.at.cmp(&a.at));
        self.entries = entries;
        self.today = today;
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn filter(&mut self, filter: &str) {
        self.filter = filter.to_string();
    }

    pub fn filter_text(&self) -> &str {
        &self.filter
    }

    pub fn day(&self, at: i64) -> Day {
        match at - self.today {
            since if since >= 0 => Day::Today,
            since if since >= -DAY => Day::Yesterday,
            _ => Day::Older,
        }
    }

    pub fn clock(&self, at: i64) -> String {
        let seconds = (at - self.today).rem_euclid(DAY);
        format!("{:02}:{:02}", seconds / 3600, seconds % 3600 / 60)
    }

    pub fn shown(&self) -> Vec<(Day, Vec<&Entry>)> {
        let mut days: Vec<(Day, Vec<&Entry>)> = Vec::new();
        let shown =
            (self.entries.iter()).filter(|entry| matches(&self.filter, &entry.title, &entry.url));
        for entry in shown {
            let day = self.day(entry.at);
            match days.last_mut() {
                Some((last, entries)) if *last == day => entries.push(entry),
                _ => days.push((day, vec![entry])),
            }
        }
        days
    }

    pub fn act(&mut self, action: Action) -> Action {
        match action {
            Action::Reopen(id) => self
                .entries
                .retain(|entry| !(entry.id == id && entry.closed)),
            Action::Forget(id) => self.entries.retain(|entry| entry.id != id),
            Action::ForgetSince(since) => self.entries.retain(|entry| entry.at < since),
        }
        action
    }
}

pub type OnAct = Rc<dyn Fn(Action, &mut Window, &mut App)>;

fn send(on: &OnAct, action: Action) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let on = on.clone();
    move |_, window, cx| on(action, window, cx)
}

pub fn rows(earlier: &Earlier, theme: &'static Theme, on: &OnAct) -> Vec<AnyElement> {
    let filter = earlier.filter_text();
    let mut rows = vec![
        Cell::new(
            "earlier-filter",
            theme,
            LIST_WIDTH,
            "⌕",
            match filter.is_empty() {
                true => SharedString::from("Filter"),
                false => SharedString::from(filter.to_string()),
            },
        )
        .look(match filter.is_empty() {
            true => Look::Well,
            false => Look::Lifted,
        })
        .into_any_element(),
    ];
    let shown = earlier.shown();
    let today = shown.iter().any(|(day, _)| *day == Day::Today);
    for (day, entries) in shown {
        rows.push(
            div()
                .flex_none()
                .h(px(size::DAY))
                .px(px(space::CELL_PAD))
                .pb(px(space::RULE))
                .flex()
                .items_end()
                .text_size(px(text::DAY))
                .text_color(rgba(theme.ink3))
                .child(day.label())
                .into_any_element(),
        );
        rows.extend(entries.into_iter().map(|entry| {
            let clock = earlier.clock(entry.at);
            let cue = match entry.closed {
                true => format!("Closed {clock}"),
                false => clock,
            };
            Cell::new(
                ("earlier-row", entry.id),
                theme,
                LIST_WIDTH,
                model::monogram(&entry.title),
                SharedString::from(entry.title.to_string()),
            )
            .cue(cue, theme.ink3)
            .reveal(link(
                ("earlier-forget", entry.id),
                theme,
                "Forget",
                send(on, Action::Forget(entry.id)),
            ))
            .on_click(send(on, Action::Reopen(entry.id)))
            .into_any_element()
        }));
    }
    if today {
        rows.push(
            Cell::new("earlier-clear", theme, LIST_WIDTH, "⌫", "Clear today")
                .look(Look::Quiet)
                .on_click(send(on, Action::ForgetSince(earlier.today)))
                .into_any_element(),
        );
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: i64 = 1_764_806_400;

    fn entry(id: u64, title: &str, at: i64, closed: bool) -> Entry {
        Entry {
            id,
            title: title.into(),
            url: format!("https://{}.example/page", title.to_lowercase()).into(),
            at,
            closed,
        }
    }

    fn earlier() -> Earlier {
        let mut earlier = Earlier::default();
        earlier.set(
            vec![
                entry(1, "Atlas", TODAY - 3 * DAY, false),
                entry(2, "Docs", TODAY + 11 * 3600 + 20 * 60, false),
                entry(3, "Maps", TODAY - 2 * 3600, true),
                entry(4, "Agenda", TODAY + 12 * 3600, true),
            ],
            TODAY,
        );
        earlier
    }

    fn ids(earlier: &Earlier) -> Vec<(Day, Vec<u64>)> {
        (earlier.shown().into_iter())
            .map(|(day, entries)| (day, entries.iter().map(|entry| entry.id).collect()))
            .collect()
    }

    #[test]
    fn history_and_closed_tabs_share_one_line_of_time_newest_first() {
        assert_eq!(
            ids(&earlier()),
            [
                (Day::Today, vec![4, 2]),
                (Day::Yesterday, vec![3]),
                (Day::Older, vec![1])
            ]
        );
    }

    #[test]
    fn the_clock_reads_local_time_of_day() {
        let earlier = earlier();
        assert_eq!(earlier.clock(TODAY + 11 * 3600 + 20 * 60), "11:20");
        assert_eq!(earlier.clock(TODAY - 2 * 3600), "22:00");
        assert_eq!(earlier.clock(TODAY), "00:00");
    }

    #[test]
    fn the_filter_narrows_instantly_by_title_or_host_and_clears_back() {
        let mut earlier = earlier();
        earlier.filter("MAP");
        assert_eq!(ids(&earlier), [(Day::Yesterday, vec![3])]);
        earlier.filter("docs.example");
        assert_eq!(ids(&earlier), [(Day::Today, vec![2])]);
        earlier.filter("agenda nothing");
        assert!(earlier.shown().is_empty());
        earlier.filter("");
        assert_eq!(earlier.shown().len(), 3);
    }

    #[test]
    fn reopening_a_closed_tab_takes_it_out_and_history_stays() {
        let mut earlier = earlier();
        assert_eq!(earlier.act(Action::Reopen(4)), Action::Reopen(4));
        assert_eq!(earlier.act(Action::Reopen(2)), Action::Reopen(2));
        assert_eq!(
            ids(&earlier),
            [
                (Day::Today, vec![2]),
                (Day::Yesterday, vec![3]),
                (Day::Older, vec![1])
            ]
        );
    }

    #[test]
    fn forgetting_takes_one_entry_or_everything_since_a_time() {
        let mut earlier = earlier();
        earlier.act(Action::Forget(3));
        assert_eq!(
            ids(&earlier),
            [(Day::Today, vec![4, 2]), (Day::Older, vec![1])]
        );
        earlier.act(Action::ForgetSince(TODAY));
        assert_eq!(ids(&earlier), [(Day::Older, vec![1])]);
    }
}
