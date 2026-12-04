use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, FontWeight, HighlightStyle, SharedString, StyledText, UnderlineStyle, Window,
    div, prelude::*, px, rgba,
};

use crate::cell::{Cell, Look, monogram};
use crate::earlier::{Day, Earlier};
use crate::model::{self, AgentState, Snapshot};
use crate::tokens::{Theme, radius, size, space, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    New,
    Location,
    Find,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Go,
    Ask,
    Find,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Runner {
    #[default]
    Claude,
    Codex,
}

impl Runner {
    pub fn name(self) -> &'static str {
        match self {
            Runner::Claude => "Claude",
            Runner::Codex => "Codex",
        }
    }

    fn other(self) -> Runner {
        match self {
            Runner::Claude => Runner::Codex,
            Runner::Codex => Runner::Claude,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Enter,
    ShiftEnter,
    Escape,
    Tab,
    Backspace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Fresh,
    Next,
    Previous,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Select(u64),
    Navigate(Arc<str>),
    Search(Arc<str>),
    Reopen(u64),
    Agent(Arc<str>),
    Find { query: Arc<str>, step: Step },
    StopFind,
    Ask { prompt: Arc<str>, runner: Runner },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Go(Arc<str>),
    Tab { id: u64, kept: bool },
    Earlier { id: u64, day: Day },
    Agent(Arc<str>),
    Find,
    Ask,
    Search,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub icon: String,
    pub label: String,
    pub cue: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Matches {
    pub current: u32,
    pub total: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub action: Option<Action>,
    pub close: bool,
}

impl Reply {
    fn stay(action: Option<Action>) -> Reply {
        Reply {
            action,
            close: false,
        }
    }

    fn close(action: Option<Action>) -> Reply {
        Reply {
            action,
            close: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    text: String,
    marked: Option<Range<usize>>,
    all: bool,
}

impl Query {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn all_selected(&self) -> bool {
        self.all
    }

    pub fn len16(&self) -> usize {
        self.text.encode_utf16().count()
    }

    fn byte(&self, utf16: usize) -> usize {
        let mut counted = 0;
        for (at, c) in self.text.char_indices() {
            if counted >= utf16 {
                return at;
            }
            counted += c.len_utf16();
        }
        self.text.len()
    }

    fn utf16(&self, byte: usize) -> usize {
        self.text[..byte].encode_utf16().count()
    }

    pub fn selected16(&self) -> Range<usize> {
        match self.all {
            true => 0..self.len16(),
            false => self.len16()..self.len16(),
        }
    }

    pub fn marked16(&self) -> Option<Range<usize>> {
        (self.marked.clone()).map(|marked| self.utf16(marked.start)..self.utf16(marked.end))
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    fn target(&self, range16: Option<Range<usize>>) -> Range<usize> {
        match (range16, self.marked.clone(), self.all) {
            (Some(range), _, _) => self.byte(range.start)..self.byte(range.end),
            (None, Some(marked), _) => marked,
            (None, None, true) => 0..self.text.len(),
            (None, None, false) => self.text.len()..self.text.len(),
        }
    }

    pub fn replace(&mut self, range16: Option<Range<usize>>, new: &str) {
        let target = self.target(range16);
        self.text.replace_range(target, new);
        self.marked = None;
        self.all = false;
    }

    pub fn mark(&mut self, range16: Option<Range<usize>>, new: &str) {
        let target = self.target(range16);
        let start = target.start;
        self.text.replace_range(target, new);
        self.marked = (!new.is_empty()).then(|| start..start + new.len());
        self.all = false;
    }

    pub fn unmark(&mut self) {
        self.marked = None;
    }

    pub fn backspace(&mut self) {
        match (self.all, self.marked.take()) {
            (true, _) => self.text.clear(),
            (false, Some(marked)) => self.text.replace_range(marked, ""),
            (false, None) => {
                self.text.pop();
            }
        }
        self.all = false;
    }

    fn set(&mut self, text: &str, all: bool) {
        self.text = text.to_string();
        self.marked = None;
        self.all = all && !text.is_empty();
    }
}

pub fn looks_like_url(query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() || query.contains(char::is_whitespace) {
        return false;
    }
    if query.contains("://") || query.starts_with("about:") {
        return true;
    }
    let host = model::host(query);
    if host == "localhost" || host.starts_with('[') {
        return true;
    }
    let labels: Vec<&str> = host.split('.').collect();
    let ip = labels.len() == 4
        && (labels.iter())
            .all(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_digit()));
    let tld = labels.len() >= 2
        && labels.iter().all(|label| !label.is_empty())
        && (labels.last())
            .is_some_and(|tld| tld.len() >= 2 && tld.chars().all(char::is_alphabetic));
    ip || tld
}

pub fn normalize_url(query: &str) -> String {
    let query = query.trim();
    let host = model::host(query);
    let plain = host == "localhost"
        || host.starts_with('[')
        || host.chars().all(|c| c.is_ascii_digit() || c == '.');
    match query.contains("://") || query.starts_with("about:") {
        true => query.to_string(),
        false if plain => format!("http://{query}"),
        false => format!("https://{query}"),
    }
}

fn score(query: &str, title: &str, url: &str) -> Option<u32> {
    let title = title.to_lowercase();
    let host = model::host(url).to_lowercase();
    let word_start = (title.split(|c: char| !c.is_alphanumeric()))
        .chain(host.split('.'))
        .any(|word| word.starts_with(query));
    if host.starts_with(query) {
        Some(100)
    } else if title.starts_with(query) {
        Some(90)
    } else if word_start {
        Some(70)
    } else if title.contains(query) || url.to_lowercase().contains(query) {
        Some(50)
    } else if (query.split_whitespace()).all(|word| title.contains(word) || host.contains(word)) {
        Some(40)
    } else {
        None
    }
}

pub fn rank(query: &str, snapshot: &Snapshot, earlier: &Earlier, runner: Runner) -> Vec<Row> {
    let raw = query.trim();
    if raw.is_empty() {
        return Vec::new();
    }
    let query = raw.to_lowercase();
    let mut lead = Vec::new();
    if looks_like_url(raw) {
        lead.push(Row {
            kind: Kind::Go(normalize_url(raw).into()),
            icon: "→".into(),
            label: raw.to_string(),
            cue: "Go".into(),
        });
    }
    let mut found: Vec<(u32, Row)> = Vec::new();
    for tab in &snapshot.tabs {
        let Some(score) = score(&query, &tab.title, &tab.url) else {
            continue;
        };
        let (bias, cue) = match tab.pinned {
            true => (6, "Kept"),
            false => (8, "Open tab"),
        };
        found.push((
            score + bias,
            Row {
                kind: Kind::Tab {
                    id: tab.id,
                    kept: tab.pinned,
                },
                icon: model::monogram(&tab.title),
                label: tab.title.to_string(),
                cue: cue.into(),
            },
        ));
    }
    for entry in earlier.entries() {
        let open = (snapshot.tabs.iter()).any(|tab| tab.url == entry.url);
        let Some(score) = score(&query, &entry.title, &entry.url).filter(|_| !open) else {
            continue;
        };
        let day = earlier.day(entry.at);
        let cue = match day {
            Day::Older => "Earlier".to_string(),
            day => format!("Earlier · {}", day.label()),
        };
        found.push((
            score,
            Row {
                kind: Kind::Earlier { id: entry.id, day },
                icon: model::monogram(&entry.title),
                label: entry.title.to_string(),
                cue,
            },
        ));
    }
    for agent in (snapshot.agents.iter()).filter(|agent| agent.state != AgentState::Idle) {
        let Some(score) = score(&query, &agent.name, "") else {
            continue;
        };
        found.push((
            score + 4,
            Row {
                kind: Kind::Agent(agent.name.clone()),
                icon: "✦".into(),
                label: agent.name.to_string(),
                cue: "Agent".into(),
            },
        ));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let mut tail = Vec::new();
    if snapshot.page_shown() {
        tail.push(Row {
            kind: Kind::Find,
            icon: "⌕".into(),
            label: format!("Find “{raw}” on this page"),
            cue: "⌘F".into(),
        });
    }
    if raw.split_whitespace().count() >= 3 {
        tail.push(Row {
            kind: Kind::Ask,
            icon: "✦".into(),
            label: raw.to_string(),
            cue: format!("Ask {}", runner.name()),
        });
    }
    tail.push(Row {
        kind: Kind::Search,
        icon: "⌕".into(),
        label: format!("Search the web for “{raw}”"),
        cue: "Web".into(),
    });
    let room = size::FIELD_ROWS.saturating_sub(lead.len() + tail.len());
    (lead.into_iter())
        .chain(found.into_iter().take(room).map(|(_, row)| row))
        .chain(tail)
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    open: Open,
    shape: Shape,
    query: Query,
    rows: Vec<Row>,
    picked: usize,
    runner: Runner,
    matches: Option<Matches>,
}

fn stack(count: usize) -> f32 {
    match count {
        0 => 0.,
        count => count as f32 * size::CELL + (count - 1) as f32 * space::LIST_GAP,
    }
}

impl Field {
    pub fn open(open: Open, snapshot: &Snapshot) -> Field {
        let mut query = Query::default();
        if open == Open::Location {
            let url = (snapshot.tabs.iter())
                .find(|tab| tab.id == snapshot.selected)
                .map_or("", |tab| &tab.url);
            query.set(url, true);
        }
        Field {
            open,
            shape: match open {
                Open::Find => Shape::Find,
                Open::New | Open::Location => Shape::Go,
            },
            query,
            rows: Vec::new(),
            picked: 0,
            runner: Runner::default(),
            matches: None,
        }
    }

    pub fn opened_as(&self) -> Open {
        self.open
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    pub fn query(&self) -> &Query {
        &self.query
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn picked(&self) -> usize {
        self.picked
    }

    pub fn runner(&self) -> Runner {
        self.runner
    }

    pub fn matches(&self) -> Option<Matches> {
        self.matches
    }

    pub fn controls(&self) -> bool {
        self.open == Open::Location && self.shape == Shape::Go && self.query.all_selected()
    }

    pub fn set_matches(&mut self, current: u32, total: u32) {
        self.matches = Some(Matches { current, total });
    }

    fn text(&self) -> Arc<str> {
        self.query.text().trim().into()
    }

    fn edited(&mut self, snapshot: &Snapshot, earlier: &Earlier) -> Reply {
        match self.shape {
            Shape::Go => {
                self.rows = rank(self.query.text(), snapshot, earlier, self.runner);
                self.picked = 0;
                Reply::default()
            }
            Shape::Ask => Reply::default(),
            Shape::Find => {
                self.matches = None;
                Reply::stay(Some(Action::Find {
                    query: self.text(),
                    step: Step::Fresh,
                }))
            }
        }
    }

    pub fn replace(
        &mut self,
        range16: Option<Range<usize>>,
        new: &str,
        snapshot: &Snapshot,
        earlier: &Earlier,
    ) -> Reply {
        self.query.replace(range16, new);
        self.edited(snapshot, earlier)
    }

    pub fn mark(
        &mut self,
        range16: Option<Range<usize>>,
        new: &str,
        snapshot: &Snapshot,
        earlier: &Earlier,
    ) -> Reply {
        self.query.mark(range16, new);
        self.edited(snapshot, earlier)
    }

    pub fn unmark(&mut self) {
        self.query.unmark();
    }

    pub fn pick(&mut self, row: usize, snapshot: &Snapshot, earlier: &Earlier) -> Reply {
        match row < self.rows.len() {
            true => {
                self.picked = row;
                self.key(Key::Enter, snapshot, earlier)
            }
            false => Reply::default(),
        }
    }

    fn enter(&mut self, snapshot: &Snapshot, earlier: &Earlier) -> Reply {
        let query = self.text();
        let Some(row) = self.rows.get(self.picked) else {
            return match (query.is_empty(), looks_like_url(&query)) {
                (true, _) => Reply::default(),
                (false, true) => Reply::close(Some(Action::Navigate(normalize_url(&query).into()))),
                (false, false) => Reply::close(Some(Action::Search(query))),
            };
        };
        match row.kind.clone() {
            Kind::Go(url) => Reply::close(Some(Action::Navigate(url))),
            Kind::Tab { id, .. } => Reply::close(Some(Action::Select(id))),
            Kind::Earlier { id, .. } => Reply::close(Some(Action::Reopen(id))),
            Kind::Agent(name) => Reply::close(Some(Action::Agent(name))),
            Kind::Search => Reply::close(Some(Action::Search(query))),
            Kind::Ask => {
                self.shape = Shape::Ask;
                Reply::default()
            }
            Kind::Find => {
                self.shape = Shape::Find;
                self.edited(snapshot, earlier)
            }
        }
    }

    pub fn key(&mut self, key: Key, snapshot: &Snapshot, earlier: &Earlier) -> Reply {
        if key == Key::Backspace {
            self.query.backspace();
            return self.edited(snapshot, earlier);
        }
        let query = self.text();
        let find = |step| {
            Reply::stay((!query.is_empty()).then(|| Action::Find {
                query: query.clone(),
                step,
            }))
        };
        match (self.shape, key) {
            (Shape::Go, Key::Up | Key::Down) if !self.rows.is_empty() => {
                let count = self.rows.len();
                self.picked = match key {
                    Key::Up => (self.picked + count - 1) % count,
                    _ => (self.picked + 1) % count,
                };
                Reply::default()
            }
            (Shape::Go, Key::Enter | Key::ShiftEnter) => self.enter(snapshot, earlier),
            (Shape::Go, Key::Tab) => {
                self.shape = Shape::Ask;
                Reply::default()
            }
            (Shape::Go, Key::Escape) => Reply::close(None),
            (Shape::Ask, Key::Enter | Key::ShiftEnter) => match self.text() {
                prompt if prompt.is_empty() => Reply::default(),
                prompt => Reply::close(Some(Action::Ask {
                    prompt,
                    runner: self.runner,
                })),
            },
            (Shape::Ask, Key::Tab) => {
                self.runner = self.runner.other();
                Reply::default()
            }
            (Shape::Ask, Key::Escape) => {
                self.shape = Shape::Go;
                self.edited(snapshot, earlier)
            }
            (Shape::Find, Key::Enter | Key::Down) => find(Step::Next),
            (Shape::Find, Key::ShiftEnter | Key::Up) => find(Step::Previous),
            (Shape::Find, Key::Escape) => Reply::close(Some(Action::StopFind)),
            _ => Reply::default(),
        }
    }

    pub fn frame(&self, controls: f32, agents: usize) -> Frame {
        let chrome = 2. * space::FIELD_PAD + size::FIELD_LINE;
        let section = |body: f32| match body > 0. {
            true => space::RULE + space::FOOT + body,
            false => 0.,
        };
        let bar = |width| Frame {
            width,
            height: size::BAR,
            radius: radius::BAR,
        };
        let tall = |height| Frame {
            width: size::FIELD,
            height,
            radius: radius::FIELD,
        };
        match self.shape {
            Shape::Find => bar(size::FIND),
            Shape::Go if self.controls() => tall(chrome + section(controls)),
            Shape::Go if self.rows.is_empty() => bar(size::BLANK),
            Shape::Go => tall(chrome + section(stack(self.rows.len()))),
            Shape::Ask => tall(chrome + space::LIST_GAP + size::CELL + section(stack(agents))),
        }
    }
}

pub type OnKey = Rc<dyn Fn(Key, &mut Window, &mut App)>;
pub type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

fn press(on: &OnKey, key: Key) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let on = on.clone();
    move |_, window, cx| {
        cx.stop_propagation();
        on(key, window, cx)
    }
}

fn query_line(field: &Field, theme: &'static Theme, size_px: f32, hint: &str) -> impl IntoElement {
    let query = field.query();
    let typed = query.text().to_string();
    let empty = typed.is_empty();
    let styled = match query.marked() {
        Some(marked) => StyledText::new(typed).with_highlights(vec![(
            marked,
            HighlightStyle {
                underline: Some(UnderlineStyle {
                    thickness: px(1.),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )]),
        None => StyledText::new(typed),
    };
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .text_size(px(size_px))
        .text_color(rgba(theme.ink))
        .child(
            div()
                .flex_none()
                .rounded(px(3.))
                .when(query.all_selected(), |text| text.bg(rgba(theme.fill2)))
                .child(styled),
        )
        .child(
            div()
                .flex_none()
                .w(px(1.5))
                .h(px(size_px + 3.))
                .mx(px(1.))
                .rounded(px(1.))
                .bg(rgba(theme.ink)),
        )
        .when(empty, |line| {
            line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgba(theme.ink3))
                    .child(SharedString::from(hint.to_string())),
            )
        })
}

fn nav(
    id: &'static str,
    theme: &'static Theme,
    glyph: &'static str,
    on: &OnKey,
    key: Key,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .size(px(size::SEGMENT))
        .rounded(px(size::SEGMENT / 2.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(text::LABEL))
        .text_color(rgba(theme.ink2))
        .hover(|nav| nav.bg(rgba(theme.fill)))
        .child(glyph)
        .on_click(press(on, key))
}

fn find_bar(field: &Field, theme: &'static Theme, on: &OnKey) -> AnyElement {
    let count = match (field.query().text().is_empty(), field.matches()) {
        (true, _) | (false, None) => String::new(),
        (false, Some(Matches { total: 0, .. })) => "No matches".into(),
        (false, Some(Matches { current, total })) => format!("{current} of {total}"),
    };
    div()
        .size_full()
        .pl(px(13.))
        .pr(px(5.))
        .flex()
        .items_center()
        .gap(px(space::CELL_GAP))
        .child(monogram(theme, size::ICON, "⌕"))
        .child(query_line(field, theme, text::BAR, "Find on this page"))
        .child(
            div()
                .flex_none()
                .text_size(px(text::CUE))
                .text_color(rgba(theme.ink3))
                .child(SharedString::from(count)),
        )
        .child(div().flex_none().w(px(0.5)).h(px(14.)).bg(rgba(theme.hair)))
        .child(nav("find-previous", theme, "‹", on, Key::ShiftEnter))
        .child(nav("find-next", theme, "›", on, Key::Enter))
        .child(nav("find-close", theme, "×", on, Key::Escape))
        .into_any_element()
}

fn rule(theme: &'static Theme) -> impl IntoElement {
    div()
        .flex_none()
        .mt(px(space::RULE))
        .mb(px(space::FOOT))
        .mx(px(space::CELL_PAD))
        .h(px(0.5))
        .bg(rgba(theme.hair))
}

fn segment(field: &Field, theme: &'static Theme, on: &OnKey) -> impl IntoElement {
    let runner = field.runner();
    div()
        .flex_none()
        .h(px(size::SEGMENT))
        .p(px(2.))
        .rounded(px(radius::SEGMENT))
        .bg(rgba(theme.fill))
        .flex()
        .children([Runner::Claude, Runner::Codex].map(|each| {
            let on_it = each == runner;
            div()
                .id(("runner", each as usize))
                .h(px(size::SEGMENT - 4.))
                .px(px(11.))
                .rounded(px(radius::SEGMENT - 2.))
                .flex()
                .items_center()
                .text_size(px(text::CUE))
                .text_color(rgba(match on_it {
                    true => theme.ink,
                    false => theme.ink2,
                }))
                .when(on_it, |seg| {
                    seg.bg(rgba(theme.lift)).font_weight(FontWeight::MEDIUM)
                })
                .child(each.name())
                .when(!on_it, |seg| seg.on_click(press(on, Key::Tab)))
        }))
}

pub struct Parts {
    pub controls: Vec<AnyElement>,
    pub agents: Vec<AnyElement>,
}

pub fn view(
    field: &Field,
    theme: &'static Theme,
    on_key: &OnKey,
    on_pick: &OnPick,
    parts: Parts,
) -> AnyElement {
    let width = size::FIELD - 2. * space::FIELD_PAD;
    match field.shape() {
        Shape::Find => return find_bar(field, theme, on_key),
        Shape::Go if !field.controls() && field.rows().is_empty() => {
            return div()
                .size_full()
                .pl(px(14.))
                .pr(px(15.))
                .flex()
                .items_center()
                .gap(px(7.))
                .child(query_line(field, theme, text::BAR, "Search, go, or ask"))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(text::CUE))
                        .text_color(rgba(theme.ink3))
                        .child("⌘T"),
                )
                .into_any_element();
        }
        _ => {}
    }
    let (lead, hint) = match field.shape() {
        Shape::Ask => ("✦", "Describe a task"),
        _ => ("⌕", "Search, go, or ask"),
    };
    let line = div()
        .flex_none()
        .h(px(size::FIELD_LINE))
        .px(px(space::CELL_PAD))
        .flex()
        .items_center()
        .gap(px(space::CELL_GAP))
        .child(monogram(theme, size::ICON, lead))
        .child(query_line(field, theme, text::QUERY, hint));
    let body = div()
        .size_full()
        .p(px(space::FIELD_PAD))
        .flex()
        .flex_col()
        .child(line);
    match field.shape() {
        Shape::Ask => body
            .child(
                div()
                    .flex_none()
                    .mt(px(space::LIST_GAP))
                    .h(px(size::CELL))
                    .pl(px(space::CELL_PAD))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().flex_1())
                    .child(segment(field, theme, on_key))
                    .child(
                        div()
                            .id("ask-run")
                            .flex_none()
                            .h(px(30.))
                            .px(px(14.))
                            .rounded(px(15.))
                            .flex()
                            .items_center()
                            .bg(rgba(theme.ink))
                            .text_color(rgba(theme.glass_solid))
                            .text_size(px(text::HOST))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Run ↩")
                            .on_click(press(on_key, Key::Enter)),
                    ),
            )
            .when(!parts.agents.is_empty(), |body| {
                body.child(rule(theme)).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::LIST_GAP))
                        .children(parts.agents),
                )
            })
            .into_any_element(),
        _ if field.controls() => body
            .child(rule(theme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::LIST_GAP))
                    .children(parts.controls),
            )
            .into_any_element(),
        _ => {
            let picked = field.picked();
            let rows = (field.rows().iter().enumerate()).map(|(at, row)| {
                let on_pick = on_pick.clone();
                let cue = match at == picked {
                    true => format!("{}  ↩", row.cue),
                    false => row.cue.clone(),
                };
                Cell::new(
                    ("field-row", at),
                    theme,
                    width,
                    row.icon.clone(),
                    row.label.clone(),
                )
                .cue(cue, theme.ink3)
                .look(match at == picked {
                    true => Look::Lifted,
                    false => Look::Plain,
                })
                .on_click(move |_, window, cx| on_pick(at, window, cx))
            });
            body.child(rule(theme))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::LIST_GAP))
                        .children(rows),
                )
                .into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::earlier::Entry;
    use crate::model::{Agent, TabInfo};

    fn tab(id: u64, title: &str, url: &str, pinned: bool) -> TabInfo {
        TabInfo {
            id,
            title: title.into(),
            url: url.into(),
            pinned,
        }
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            space: "Work".into(),
            tabs: vec![
                tab(
                    1,
                    "Lisbon to Madrid by rail",
                    "https://maps.example/route",
                    false,
                ),
                tab(2, "Mail", "https://mail.example", true),
                tab(3, "Pull request", "https://github.com/woven/pull/1", false),
            ],
            selected: 3,
            agents: vec![Agent {
                name: "Claude Code".into(),
                state: AgentState::Working,
            }],
        }
    }

    fn earlier() -> Earlier {
        let mut earlier = Earlier::default();
        earlier.set(
            vec![
                Entry {
                    id: 10,
                    title: "36 Hours in Lisbon".into(),
                    url: "https://travel.example/lisbon".into(),
                    at: 100,
                    closed: false,
                },
                Entry {
                    id: 11,
                    title: "Mail".into(),
                    url: "https://mail.example".into(),
                    at: 90,
                    closed: true,
                },
            ],
            0,
        );
        earlier
    }

    fn typed(open: Open, text: &str) -> Field {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = Field::open(open, &snapshot);
        field.replace(None, text, &snapshot, &earlier);
        field
    }

    fn kinds(field: &Field) -> Vec<Kind> {
        field.rows().iter().map(|row| row.kind.clone()).collect()
    }

    #[test]
    fn urls_are_told_from_searches() {
        for url in [
            "github.com",
            "https://a.b/c",
            "localhost:3000",
            "192.168.1.1",
            "about:blank",
            "docs.rs/gpui",
        ] {
            assert!(looks_like_url(url), "{url}");
        }
        for query in [
            "lisbon",
            "lisbon to madrid",
            "v1.2",
            "a.",
            "",
            "what is rust.lang?",
        ] {
            assert!(!looks_like_url(query), "{query}");
        }
        assert_eq!(normalize_url("github.com"), "https://github.com");
        assert_eq!(normalize_url("localhost:3000"), "http://localhost:3000");
        assert_eq!(normalize_url("http://a.b"), "http://a.b");
    }

    #[test]
    fn cmd_t_opens_empty_as_a_single_bar() {
        let field = Field::open(Open::New, &snapshot());
        assert_eq!(field.shape(), Shape::Go);
        assert!(field.rows().is_empty() && !field.controls());
        assert_eq!(
            field.frame(0., 0),
            Frame {
                width: size::BLANK,
                height: size::BAR,
                radius: radius::BAR
            }
        );
    }

    #[test]
    fn cmd_l_holds_the_page_url_selected_with_site_controls_until_typing() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = Field::open(Open::Location, &snapshot);
        assert_eq!(field.query().text(), "https://github.com/woven/pull/1");
        assert!(field.query().all_selected() && field.controls());
        assert_eq!(field.frame(100., 0).height, 2. * 10. + 38. + 7. + 9. + 100.);
        field.replace(None, "l", &snapshot, &earlier);
        assert_eq!(
            field.query().text(),
            "l",
            "typing replaces the selected url"
        );
        assert!(!field.controls());
        assert!(!field.rows().is_empty());
    }

    #[test]
    fn cmd_l_then_enter_reloads_the_url_as_typed() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = Field::open(Open::Location, &snapshot);
        assert_eq!(
            field.key(Key::Enter, &snapshot, &earlier),
            Reply::close(Some(Action::Navigate(
                "https://github.com/woven/pull/1".into()
            )))
        );
    }

    #[test]
    fn go_ranks_open_tabs_then_earlier_then_find_and_the_web() {
        let field = typed(Open::New, "lisbon");
        assert_eq!(
            kinds(&field),
            [
                Kind::Tab { id: 1, kept: false },
                Kind::Earlier {
                    id: 10,
                    day: Day::Today
                },
                Kind::Find,
                Kind::Search,
            ]
        );
        assert_eq!(field.rows()[1].cue, "Earlier · Today");
        assert_eq!(field.rows()[2].label, "Find “lisbon” on this page");
        assert_eq!(
            field.frame(0., 0).height,
            2. * 10. + 38. + 7. + 9. + 4. * 34. + 3. * 2.
        );
    }

    #[test]
    fn six_rows_fill_the_blueprint_height_and_no_more_are_drawn() {
        let snapshot = Snapshot {
            tabs: (1..=9)
                .map(|id| tab(id, &format!("Lisbon {id}"), "https://x.example", false))
                .collect(),
            selected: 1,
            ..Default::default()
        };
        let mut field = Field::open(Open::New, &snapshot);
        field.replace(None, "lisbon", &snapshot, &Earlier::default());
        assert_eq!(field.rows().len(), size::FIELD_ROWS);
        assert_eq!(field.frame(0., 0).height, 288.);
        assert_eq!(
            field.rows().last().map(|row| &row.kind),
            Some(&Kind::Search)
        );
    }

    #[test]
    fn an_earlier_page_already_open_is_not_offered_twice_and_agents_match_by_name() {
        let field = typed(Open::New, "mail");
        assert_eq!(kinds(&field)[0], Kind::Tab { id: 2, kept: true });
        assert!(!kinds(&field).contains(&Kind::Earlier {
            id: 11,
            day: Day::Today
        }));
        let field = typed(Open::New, "claude");
        assert_eq!(kinds(&field)[0], Kind::Agent("Claude Code".into()));
    }

    #[test]
    fn a_typed_address_leads_and_enter_goes_there() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = typed(Open::New, "github.com");
        assert_eq!(kinds(&field)[0], Kind::Go("https://github.com".into()));
        assert_eq!(kinds(&field)[1], Kind::Tab { id: 3, kept: false });
        assert_eq!(
            field.key(Key::Enter, &snapshot, &earlier),
            Reply::close(Some(Action::Navigate("https://github.com".into())))
        );
    }

    #[test]
    fn arrows_move_the_lifted_row_and_wrap() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = typed(Open::New, "lisbon");
        assert_eq!(field.picked(), 0);
        field.key(Key::Up, &snapshot, &earlier);
        assert_eq!(field.picked(), 3);
        field.key(Key::Down, &snapshot, &earlier);
        field.key(Key::Down, &snapshot, &earlier);
        assert_eq!(field.picked(), 1);
        assert_eq!(
            field.key(Key::Enter, &snapshot, &earlier),
            Reply::close(Some(Action::Reopen(10)))
        );
        field.key(Key::Down, &snapshot, &earlier);
        field.key(Key::Down, &snapshot, &earlier);
        assert_eq!(
            field.key(Key::Enter, &snapshot, &earlier),
            Reply::close(Some(Action::Search("lisbon".into())))
        );
    }

    #[test]
    fn typing_again_reranks_and_lifts_the_first_row() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = typed(Open::New, "lisbon");
        field.key(Key::Down, &snapshot, &earlier);
        field.replace(None, " to", &snapshot, &earlier);
        assert_eq!(field.query().text(), "lisbon to");
        assert_eq!(field.picked(), 0);
        field.key(Key::Backspace, &snapshot, &earlier);
        assert_eq!(field.query().text(), "lisbon t");
    }

    #[test]
    fn escape_closes_go_and_backs_out_of_ask() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = typed(Open::New, "check the dwell timer");
        assert!(kinds(&field).contains(&Kind::Ask));
        field.key(Key::Tab, &snapshot, &earlier);
        assert_eq!(field.shape(), Shape::Ask);
        assert_eq!(
            field.key(Key::Escape, &snapshot, &earlier),
            Reply::default()
        );
        assert_eq!(
            field.shape(),
            Shape::Go,
            "escape steps back before it closes"
        );
        assert!(!field.rows().is_empty());
        assert_eq!(
            field.key(Key::Escape, &snapshot, &earlier),
            Reply::close(None)
        );
    }

    #[test]
    fn ask_hands_the_sentence_to_the_chosen_runner() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = typed(Open::New, "check the dwell timer");
        let ask = kinds(&field).iter().position(|kind| *kind == Kind::Ask);
        assert_eq!(
            field.pick(
                ask.expect("a sentence offers an agent"),
                &snapshot,
                &earlier
            ),
            Reply::default()
        );
        assert_eq!(field.shape(), Shape::Ask);
        field.key(Key::Tab, &snapshot, &earlier);
        assert_eq!(field.runner(), Runner::Codex);
        assert_eq!(
            field.key(Key::Enter, &snapshot, &earlier),
            Reply::close(Some(Action::Ask {
                prompt: "check the dwell timer".into(),
                runner: Runner::Codex
            }))
        );
        assert_eq!(field.frame(0., 2).height, 20. + 38. + 2. + 34. + 16. + 70.);
    }

    #[test]
    fn an_empty_ask_runs_nothing() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = Field::open(Open::New, &snapshot);
        field.key(Key::Tab, &snapshot, &earlier);
        assert_eq!(field.key(Key::Enter, &snapshot, &earlier), Reply::default());
    }

    #[test]
    fn cmd_f_finds_as_you_type_steps_both_ways_and_escape_stops() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = Field::open(Open::Find, &snapshot);
        assert_eq!(field.shape(), Shape::Find);
        assert_eq!(
            field.frame(0., 0),
            Frame {
                width: size::FIND,
                height: size::BAR,
                radius: radius::BAR
            }
        );
        assert_eq!(field.key(Key::Enter, &snapshot, &earlier), Reply::default());
        assert_eq!(
            field.replace(None, "snapshot", &snapshot, &earlier),
            Reply::stay(Some(Action::Find {
                query: "snapshot".into(),
                step: Step::Fresh
            }))
        );
        field.set_matches(3, 14);
        assert_eq!(
            field.matches(),
            Some(Matches {
                current: 3,
                total: 14
            })
        );
        let step = |step| {
            Reply::stay(Some(Action::Find {
                query: "snapshot".into(),
                step,
            }))
        };
        assert_eq!(field.key(Key::Enter, &snapshot, &earlier), step(Step::Next));
        assert_eq!(
            field.key(Key::ShiftEnter, &snapshot, &earlier),
            step(Step::Previous)
        );
        assert_eq!(field.key(Key::Down, &snapshot, &earlier), step(Step::Next));
        assert_eq!(
            field.key(Key::Up, &snapshot, &earlier),
            step(Step::Previous)
        );
        field.key(Key::Backspace, &snapshot, &earlier);
        assert_eq!(field.matches(), None, "a new query forgets the old count");
        assert_eq!(
            field.key(Key::Escape, &snapshot, &earlier),
            Reply::close(Some(Action::StopFind))
        );
    }

    #[test]
    fn find_on_this_page_from_go_turns_the_field_into_find() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = typed(Open::New, "lisbon");
        assert_eq!(
            field.pick(2, &snapshot, &earlier),
            Reply::stay(Some(Action::Find {
                query: "lisbon".into(),
                step: Step::Fresh
            }))
        );
        assert_eq!(field.shape(), Shape::Find);
    }

    #[test]
    fn ime_composition_marks_text_until_it_commits() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = Field::open(Open::New, &snapshot);
        field.mark(None, "とう", &snapshot, &earlier);
        assert_eq!(field.query().marked16(), Some(0..2));
        field.mark(None, "東京", &snapshot, &earlier);
        assert_eq!(field.query().text(), "東京");
        field.replace(None, "東京", &snapshot, &earlier);
        assert_eq!(field.query().marked16(), None);
        field.replace(Some(0..1), "南", &snapshot, &earlier);
        assert_eq!(field.query().text(), "南京");
        assert_eq!(field.query().selected16(), 2..2);
    }

    #[test]
    fn utf16_ranges_survive_characters_outside_the_basic_plane() {
        let mut query = Query::default();
        query.replace(None, "a😀b");
        assert_eq!(query.len16(), 4);
        query.replace(Some(1..3), "-");
        assert_eq!(query.text(), "a-b");
        query.mark(Some(3..3), "😀");
        assert_eq!(query.marked16(), Some(3..5));
        query.backspace();
        assert_eq!(query.text(), "a-b");
    }

    #[test]
    fn picking_past_the_rows_does_nothing() {
        let (snapshot, earlier) = (snapshot(), earlier());
        let mut field = typed(Open::New, "lisbon");
        assert_eq!(field.pick(40, &snapshot, &earlier), Reply::default());
    }
}
