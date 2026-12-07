use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Div, ElementId, Entity, Focusable, InteractiveElement,
    IntoElement, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::collections::WP_SEARCH_LIST;
use crate::collections::combobox::EmptyFn;
use crate::collections::filter::{Filter, Match};
use crate::collections::support::{Slice, first_open, highlighted, keep_focus, last_open, part};
use crate::foundation::a11y::{node, shortcut};
use crate::foundation::actions::{MoveDown, MoveFirst, MoveLast, MoveUp, PageDown, PageUp};
use crate::foundation::bind::Callback;
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::{Collection, CollectionNav, ItemKind, ItemMeta, Key, NavKey};
use crate::foundation::dismiss::Why;
use crate::foundation::highlight::Highlight;
use crate::foundation::modal::Modal;
use crate::foundation::press::{TriggerElement, TriggerWiring};
use crate::foundation::styling::item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::text::input::{TextEvent, TextInput};
use crate::text::keys::Submit;

#[derive(Clone, Debug, PartialEq)]
pub struct CommandItem {
    pub key: Key,
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub keywords: Rc<[SharedString]>,
    pub shortcut: Option<SharedString>,
    pub group: Option<Key>,
    pub disabled: bool,
}

impl CommandItem {
    pub fn new(key: impl Into<Key>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            keywords: Rc::from(Vec::new()),
            shortcut: None,
            group: None,
            disabled: false,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn keywords(mut self, words: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.keywords = words.into_iter().map(Into::into).collect();
        self
    }

    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    pub fn group(mut self, group: impl Into<Key>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommandGroup {
    pub key: Key,
    pub title: SharedString,
}

impl CommandGroup {
    pub fn new(key: impl Into<Key>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandRow {
    Header(usize),
    Command { index: usize, matched: Match },
}

pub fn score(filter: &Filter, query: &str, command: &CommandItem) -> Option<Match> {
    if query.trim().is_empty() {
        return Some(Match::default());
    }
    let title = filter.matches(query, &command.title);
    let other = (command.keywords.iter())
        .chain(command.subtitle.as_ref())
        .filter_map(|text| filter.matches(query, text))
        .map(|found| found.score - 8)
        .max();
    match (title, other) {
        (Some(title), Some(other)) if other > title.score => Some(Match {
            score: other,
            ranges: title.ranges,
        }),
        (Some(title), _) => Some(title),
        (None, Some(other)) => Some(Match {
            score: other,
            ranges: Vec::new(),
        }),
        (None, None) => None,
    }
}

type Bucket = (Option<usize>, Vec<(usize, Match)>);

pub fn rank(
    filter: &Filter,
    query: &str,
    groups: &[CommandGroup],
    commands: &[CommandItem],
) -> Vec<CommandRow> {
    let searching = !query.trim().is_empty();
    let mut buckets: Vec<Bucket> = std::iter::once(None)
        .chain((0..groups.len()).map(Some))
        .map(|group| (group, Vec::new()))
        .collect();
    for (index, command) in commands.iter().enumerate() {
        let Some(matched) = score(filter, query, command) else {
            continue;
        };
        let group = (command.group.as_ref())
            .and_then(|key| groups.iter().position(|group| &group.key == key));
        let slot = group.map_or(0, |group| group + 1);
        buckets[slot].1.push((index, matched));
    }
    buckets.retain(|(_, rows)| !rows.is_empty());
    if searching {
        for (_, rows) in buckets.iter_mut() {
            rows.sort_by(|a, b| b.1.score.cmp(&a.1.score).then(a.0.cmp(&b.0)));
        }
        buckets.sort_by_key(|(_, rows)| std::cmp::Reverse(rows[0].1.score));
    }
    let mut out = Vec::new();
    for (group, rows) in buckets {
        if let Some(group) = group {
            out.push(CommandRow::Header(group));
        }
        out.extend(
            (rows.into_iter()).map(|(index, matched)| CommandRow::Command { index, matched }),
        );
    }
    out
}

#[derive(Clone, Default)]
struct Ranked {
    query: SharedString,
    commands: Option<Rc<[CommandItem]>>,
    groups: Option<Rc<[CommandGroup]>>,
    filter: Option<Filter>,
    rows: Rc<[CommandRow]>,
    metas: Rc<[ItemMeta]>,
}

impl Ranked {
    fn sync(
        &mut self,
        query: &SharedString,
        groups: &Rc<[CommandGroup]>,
        commands: &Rc<[CommandItem]>,
        filter: &Filter,
    ) {
        let fresh = &self.query == query
            && (self.commands.as_ref()).is_some_and(|seen| Rc::ptr_eq(seen, commands))
            && (self.groups.as_ref()).is_some_and(|seen| Rc::ptr_eq(seen, groups))
            && (self.filter.as_ref()).is_some_and(|seen| seen.same(filter));
        if fresh {
            return;
        }
        let rows = rank(filter, query, groups, commands);
        self.metas = (rows.iter())
            .map(|row| match row {
                CommandRow::Header(group) => {
                    let group = &groups[*group];
                    ItemMeta::new(header_key(&group.key), group.title.clone()).kind(ItemKind::Group)
                }
                CommandRow::Command { index, .. } => {
                    let command = &commands[*index];
                    ItemMeta::new(command.key.clone(), command.title.clone())
                        .disabled(command.disabled)
                }
            })
            .collect();
        self.rows = rows.into();
        self.query = query.clone();
        self.commands = Some(commands.clone());
        self.groups = Some(groups.clone());
        self.filter = Some(filter.clone());
    }
}

fn header_key(key: &Key) -> Key {
    Key::from(format!("group-{key}"))
}

pub struct CommandState {
    input: Entity<TextInput>,
    highlight: Highlight,
    query: SharedString,
    scroll: ScrollHandle,
    ranked: Ranked,
    was_open: bool,
    _events: Subscription,
}

impl CommandState {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(window, cx));
        let events = cx.subscribe_in(&input, window, Self::text_event);
        Self {
            input,
            highlight: Highlight::new(),
            query: SharedString::default(),
            scroll: ScrollHandle::new(),
            ranked: Ranked::default(),
            was_open: false,
            _events: events,
        }
    }

    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    pub fn query(&self) -> &SharedString {
        &self.query
    }

    pub fn active(&self) -> Option<&Key> {
        self.highlight.active()
    }

    pub fn rows(&self) -> &Rc<[CommandRow]> {
        &self.ranked.rows
    }

    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        (self.input).update(cx, |input, cx| input.set_text(text, window, cx))
    }

    fn text_event(
        &mut self,
        input: &Entity<TextInput>,
        event: &TextEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *event != TextEvent::Changed {
            return;
        }
        let input = input.read(cx);
        if input.composing() || input.text() == self.query.as_ref() {
            return;
        }
        self.query = SharedString::from(input.text().to_string());
        self.highlight.clear();
        cx.notify();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPart {
    Panel,
    Search,
    List,
    Group,
    Item,
    Title,
    Subtitle,
    Shortcut,
    Empty,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommandSnapshot {
    pub open: bool,
    pub query: SharedString,
    pub active: Option<Key>,
    pub matches: usize,
    pub composing: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommandRowSnapshot {
    pub key: Key,
    pub active: bool,
    pub disabled: bool,
}

type TriggerFn = Box<dyn FnOnce(TriggerWiring) -> AnyElement>;

#[derive(IntoElement)]
pub struct CommandPalette {
    id: ElementId,
    state: Option<Entity<CommandState>>,
    groups: Rc<[CommandGroup]>,
    commands: Rc<[CommandItem]>,
    filter: Filter,
    open: Controlled<bool>,
    on_select: Option<Callback<Key>>,
    trigger: Option<TriggerFn>,
    placeholder: SharedString,
    label: SharedString,
    empty: Option<EmptyFn>,
    width: Pixels,
    max_height: Pixels,
    styling: Styling<CommandSnapshot, CommandPart>,
}

impl_primitive!(CommandPalette {
    snapshot: CommandSnapshot,
    part: CommandPart
});

impl CommandPalette {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: None,
            groups: Rc::from(Vec::new()),
            commands: Rc::from(Vec::new()),
            filter: Filter::Fuzzy,
            open: Controlled::new(false),
            on_select: None,
            trigger: None,
            placeholder: "Search commands".into(),
            label: "Command palette".into(),
            empty: None,
            width: px(560.),
            max_height: px(360.),
            styling: Styling::new(),
        }
    }

    pub fn state(mut self, state: &Entity<CommandState>) -> Self {
        self.state = Some(state.clone());
        self
    }

    pub fn groups(mut self, groups: impl Into<Rc<[CommandGroup]>>) -> Self {
        self.groups = groups.into();
        self
    }

    pub fn commands(mut self, commands: impl Into<Rc<[CommandItem]>>) -> Self {
        self.commands = commands.into();
        self
    }

    pub fn filter(mut self, filter: Filter) -> Self {
        self.filter = filter;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = self.open.value(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.default_value(open);
        self
    }

    pub fn on_open_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    pub fn on_select(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    pub fn trigger(mut self, trigger: impl TriggerElement + 'static) -> Self {
        self.trigger = Some(Box::new(move |wiring| trigger.wire(wiring)));
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn empty(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.empty = Some(Rc::new(f));
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = height;
        self
    }
}

#[derive(Clone)]
struct Ctl {
    state: Entity<CommandState>,
    metas: Rc<[ItemMeta]>,
    open: Bound<bool>,
    on_select: Option<Callback<Key>>,
}

impl Ctl {
    fn active_pos(&self, cx: &App) -> Option<usize> {
        let active = self.state.read(cx).highlight.active()?;
        self.metas.index_of(active)
    }

    fn highlight(&self, pos: usize, cx: &mut App) {
        let key = self.metas[pos].key.clone();
        self.state.update(cx, |s, cx| {
            s.highlight.keyboard(&key);
            s.scroll.scroll_to_item(pos);
            cx.notify();
        });
    }

    fn step(&self, to: NavKey, cx: &mut App) {
        let at = self.active_pos(cx);
        if let Some(pos) = CollectionNav::default().step(to, at, &Slice(&self.metas)) {
            self.highlight(pos, cx);
        }
    }

    fn edge(&self, last: bool, cx: &mut App) -> bool {
        let pos = match last {
            true => last_open(&Slice(&self.metas)),
            false => first_open(&Slice(&self.metas)),
        };
        pos.inspect(|&pos| self.highlight(pos, cx)).is_some()
    }

    fn run(&self, key: &Key, window: &mut Window, cx: &mut App) {
        self.open.set(false, window, cx);
        if let Some(on_select) = self.on_select.clone() {
            on_select(key, window, cx);
        }
    }

    fn submit(&self, window: &mut Window, cx: &mut App) -> bool {
        let state = self.state.read(cx);
        if state.input.read(cx).composing() {
            return false;
        }
        let active = (state.highlight.active())
            .and_then(|key| self.metas.index_of(key))
            .filter(|&pos| self.metas[pos].navigable())
            .map(|pos| self.metas[pos].key.clone());
        match active {
            Some(key) => {
                self.run(&key, window, cx);
                true
            }
            None => false,
        }
    }
}

struct Panel {
    id: ElementId,
    ctl: Ctl,
    rows: Rc<[CommandRow]>,
    groups: Rc<[CommandGroup]>,
    commands: Rc<[CommandItem]>,
    input: Entity<TextInput>,
    styling: Styling<CommandSnapshot, CommandPart>,
    snap: CommandSnapshot,
    empty: Option<EmptyFn>,
    scroll: ScrollHandle,
    width: Pixels,
    max_height: Pixels,
}

fn command_row(panel: &Panel, pos: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let snap = &panel.snap;
    let styling = &panel.styling;
    let meta = &panel.ctl.metas[pos];
    let id = item_id(&panel.id, &meta.key);
    let (index, ranges) = match &panel.rows[pos] {
        CommandRow::Header(group) => {
            return styling
                .part(
                    CommandPart::Group,
                    node(id, Role::Label),
                    snap,
                    themed_group,
                    window,
                    cx,
                )
                .child(panel.groups[*group].title.clone())
                .into_any_element();
        }
        CommandRow::Command { index, matched } => (*index, &matched.ranges),
    };
    let command = &panel.commands[index];
    let row = CommandRowSnapshot {
        key: command.key.clone(),
        active: snap.active.as_ref() == Some(&command.key),
        disabled: command.disabled,
    };
    let theme = Theme::of(window, cx);
    let base = shortcut(
        node(id.clone(), Role::ListBoxOption)
            .aria_label(command.title.clone())
            .aria_selected(row.active)
            .when(row.active, |el| el.aria_active_descendant()),
        command.shortcut.clone(),
    );
    let mut el = styling.part(
        CommandPart::Item,
        base,
        snap,
        |el, _, theme| themed_item(el, &row, theme),
        window,
        cx,
    );
    if !command.disabled {
        let (moved, pressed) = (panel.ctl.clone(), panel.ctl.clone());
        let (hovered, chosen) = (command.key.clone(), command.key.clone());
        el = keep_focus(el)
            .on_mouse_move(move |event, _, cx| {
                let changed = (moved.state).update(cx, |s, _| {
                    s.highlight.pointer_moved(&hovered, event.position)
                });
                if changed {
                    moved.state.update(cx, |_, cx| cx.notify());
                }
            })
            .on_click(move |_, window, cx| pressed.run(&chosen, window, cx));
    }
    let title = styling
        .part(
            CommandPart::Title,
            part(part_id(&id, "title"), "Title"),
            snap,
            themed_title,
            window,
            cx,
        )
        .child(highlighted(
            command.title.clone(),
            ranges,
            theme.color.accent,
        ));
    let subtitle = command.subtitle.clone().map(|text| {
        styling
            .part(
                CommandPart::Subtitle,
                part(part_id(&id, "subtitle"), "Subtitle"),
                snap,
                themed_subtitle,
                window,
                cx,
            )
            .child(text)
    });
    let keys = command.shortcut.clone().map(|keys| {
        styling
            .part(
                CommandPart::Shortcut,
                part(part_id(&id, "shortcut"), "Shortcut"),
                snap,
                themed_shortcut,
                window,
                cx,
            )
            .child(keys)
    });
    el.child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(title)
            .children(subtitle),
    )
    .children(keys)
    .into_any_element()
}

fn panel(panel: &Panel, window: &mut Window, cx: &mut App) -> AnyElement {
    let styling = &panel.styling;
    let snap = &panel.snap;
    let rows: Vec<AnyElement> = (0..panel.rows.len())
        .map(|pos| command_row(panel, pos, window, cx))
        .collect();
    let empty = (snap.matches == 0).then(|| {
        let body = match &panel.empty {
            Some(empty) => empty(window, cx),
            None => "No matching commands".into_any_element(),
        };
        styling
            .part(
                CommandPart::Empty,
                part(part_id(&panel.id, "empty"), "Empty"),
                snap,
                themed_empty,
                window,
                cx,
            )
            .child(body)
    });
    let search = styling
        .part(
            CommandPart::Search,
            part(part_id(&panel.id, "search"), "Search"),
            snap,
            themed_search,
            window,
            cx,
        )
        .child(panel.input.clone());
    let list = styling
        .part(
            CommandPart::List,
            div()
                .id(part_id(&panel.id, "list"))
                .role(Role::ListBox)
                .max_h(panel.max_height)
                .overflow_y_scroll()
                .track_scroll(&panel.scroll),
            snap,
            themed_list,
            window,
            cx,
        )
        .children(rows)
        .children(empty);
    let ctl = &panel.ctl;
    let on = |to: NavKey| {
        let ctl = ctl.clone();
        move |cx: &mut App| ctl.step(to, cx)
    };
    let (up, down, page_up, page_down) = (
        on(NavKey::Prev),
        on(NavKey::Next),
        on(NavKey::PageUp),
        on(NavKey::PageDown),
    );
    let (submit, first, last) = (ctl.clone(), ctl.clone(), ctl.clone());
    let body = keep_focus(div().id(part_id(&panel.id, "panel")))
        .w(panel.width)
        .key_context(WP_SEARCH_LIST)
        .on_action(move |_: &MoveUp, _, cx| up(cx))
        .on_action(move |_: &MoveDown, _, cx| down(cx))
        .on_action(move |_: &PageUp, _, cx| page_up(cx))
        .on_action(move |_: &PageDown, _, cx| page_down(cx))
        .capture_action(move |_: &Submit, window, cx| {
            if submit.submit(window, cx) {
                cx.stop_propagation();
            }
        })
        .on_action(move |_: &MoveFirst, _, cx| {
            first.edge(false, cx);
        })
        .on_action(move |_: &MoveLast, _, cx| {
            last.edge(true, cx);
        });
    styling
        .part(CommandPart::Panel, body, snap, themed_panel, window, cx)
        .child(search)
        .child(list)
        .into_any_element()
}

impl RenderOnce for CommandPalette {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = match self.state.clone() {
            Some(state) => state,
            None => keyed(&self.id, "palette", window, cx, CommandState::new),
        };
        let open = self.open.bind(&self.id, window, cx);
        let is_open = *open.get();
        let (groups, commands, filter) = (
            self.groups.clone(),
            self.commands.clone(),
            self.filter.clone(),
        );
        let (input, closing, active, query, rows, metas, scroll) = state.update(cx, |s, _| {
            let closing = s.was_open && !is_open;
            if s.was_open != is_open {
                s.was_open = is_open;
                s.highlight.clear();
            }
            let query = s.query.clone();
            s.ranked.sync(&query, &groups, &commands, &filter);
            let metas = s.ranked.metas.clone();
            let valid = (s.highlight.active())
                .and_then(|key| metas.index_of(key))
                .is_some_and(|pos| metas[pos].navigable());
            if !valid {
                s.highlight.clear();
                if let Some(pos) = first_open(&Slice(&metas)) {
                    s.highlight.keyboard(&metas[pos].key);
                }
            }
            (
                s.input.clone(),
                closing,
                s.highlight.active().cloned(),
                query,
                s.ranked.rows.clone(),
                metas,
                s.scroll.clone(),
            )
        });
        if closing {
            let cleared = state.clone();
            window.defer(cx, move |window, cx| {
                cleared.update(cx, |s, cx| {
                    s.set_query("", window, cx);
                });
            });
        }
        let field = input.read(cx);
        let composing = field.composing();
        let stale = field.placeholder() != &self.placeholder || field.label() != Some(&self.label);
        let input_focus = field.focus_handle(cx);
        if stale {
            let (synced, placeholder, label) =
                (input.clone(), self.placeholder.clone(), self.label.clone());
            window.defer(cx, move |_, cx| {
                synced.update(cx, |field, cx| {
                    field.set_placeholder(placeholder, cx);
                    field.set_label(Some(label), cx);
                });
            });
        }
        let snap = CommandSnapshot {
            open: is_open,
            query,
            active,
            matches: metas
                .iter()
                .filter(|meta| meta.kind == ItemKind::Item)
                .count(),
            composing,
        };
        let ctl = Ctl {
            state: state.clone(),
            metas,
            open: open.clone(),
            on_select: self.on_select.clone(),
        };
        let shared = Rc::new(Panel {
            id: self.id.clone(),
            ctl,
            rows,
            groups,
            commands,
            input,
            styling: self.styling.clone(),
            snap: snap.clone(),
            empty: self.empty.clone(),
            scroll,
            width: self.width,
            max_height: self.max_height,
        });
        let (closed, emptied) = (open.clone(), state.clone());
        let label = self.label.clone();
        let modal = Modal::new(part_id(&self.id, "dialog"))
            .open(is_open)
            .initial_focus(&input_focus)
            .role(Role::Dialog)
            .surface(move |el, _, _| el.aria_label(label.clone()))
            .on_close(move |close, window, cx| {
                let typed = !emptied.read(cx).query.is_empty();
                if close.why == Why::Escape && typed {
                    emptied.update(cx, |s, cx| {
                        s.set_query("", window, cx);
                    });
                    return;
                }
                closed.set(false, window, cx)
            })
            .content(move |_, window, cx| panel(&shared, window, cx));
        let trigger = self.trigger.map(|trigger| {
            let opened = open.clone();
            trigger(
                TriggerWiring::new(move |_, window, cx| opened.set(true, window, cx))
                    .expanded(is_open),
            )
        });
        let root = div().id(self.id.clone()).children(trigger).child(modal);
        self.styling.root(root, &snap, |el, _, _| el, window, cx)
    }
}

fn themed_panel(el: Stateful<Div>, _: &CommandSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_col()
        .overflow_hidden()
        .rounded(theme.radius.lg)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.overlay)
        .shadow(theme.shadow.modal.clone())
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
}

fn themed_search(el: Stateful<Div>, _: &CommandSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .items_center()
        .h(theme.size.control_lg)
        .px(theme.space.lg)
        .border_b_1()
        .border_color(theme.color.border)
        .text_size(theme.text.lg)
}

fn themed_list(el: Stateful<Div>, _: &CommandSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex().flex_col().p(theme.space.xs)
}

fn themed_group(el: Stateful<Div>, _: &CommandSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .min_h(theme.size.item)
        .px(theme.space.md)
        .pt(theme.space.sm)
        .text_size(theme.text.xs)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text_muted)
}

fn themed_item(el: Stateful<Div>, row: &CommandRowSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .gap(theme.space.md)
        .min_h(theme.size.control)
        .px(theme.space.md)
        .py(theme.space.xs)
        .rounded(theme.radius.sm)
        .when(!row.disabled, |el| el.cursor_pointer())
        .when(row.active, |el| el.bg(theme.color.hover))
        .when(row.disabled, |el| el.text_color(theme.color.text_disabled))
}

fn themed_title(el: Stateful<Div>, _: &CommandSnapshot, _: &Theme) -> Stateful<Div> {
    el.overflow_hidden()
}

fn themed_subtitle(el: Stateful<Div>, _: &CommandSnapshot, theme: &Theme) -> Stateful<Div> {
    el.overflow_hidden()
        .text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
}

fn themed_shortcut(el: Stateful<Div>, _: &CommandSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex_none()
        .px(theme.space.xs)
        .rounded(theme.radius.sm)
        .border_1()
        .border_color(theme.color.border)
        .text_size(theme.text.xs)
        .text_color(theme.color.text_muted)
}

fn themed_empty(el: Stateful<Div>, _: &CommandSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .items_center()
        .justify_center()
        .min_h(theme.size.control_lg)
        .text_color(theme.color.text_muted)
}
