use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Div, ElementId, Entity, Focusable, InteractiveElement,
    IntoElement, MouseButton, ParentElement, RenderOnce, Role, ScrollHandle, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::collections::WP_SEARCH_LIST;
use crate::collections::filter::{Filter, Hit};
use crate::collections::list_box::{
    ItemSnapshot, RenderItem, themed_group, themed_item, themed_separator,
};
use crate::collections::support::{
    RankCache, Subset, first_open, highlighted, keep_focus, last_open, part,
};
use crate::foundation::a11y::node;
use crate::foundation::actions::{MoveDown, MoveFirst, MoveLast, MoveUp, PageDown, PageUp};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::{Collection, CollectionNav, ItemKind, ItemMeta, Key, NavKey};
use crate::foundation::dismiss::{DismissOn, Escape, Why};
use crate::foundation::highlight::Highlight;
use crate::foundation::overlay::{AnchorSource, FocusPolicy};
use crate::foundation::popper::AnchorHandle;
use crate::foundation::popup::Popup;
use crate::foundation::styling::item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::foundation::typeahead::folded;
use crate::impl_primitive;
use crate::text::input::{TextEvent, TextInput};
use crate::text::keys::{Cancel, Submit};

pub type EmptyFn = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub const COMBOBOX_DISMISS: DismissOn = DismissOn {
    escape: Escape::Consume,
    press_outside: true,
    focus_outside: false,
    window_blur: true,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxPart {
    Field,
    Icon,
    Content,
    Item,
    Group,
    Separator,
    Empty,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComboboxSnapshot {
    pub open: bool,
    pub disabled: bool,
    pub focused: bool,
    pub composing: bool,
    pub value: Option<Key>,
    pub active: Option<Key>,
    pub query: SharedString,
    pub matches: usize,
}

pub struct ComboboxState {
    input: Entity<TextInput>,
    open: bool,
    open_on_focus: bool,
    highlight: Highlight,
    query: SharedString,
    quiet: Option<SharedString>,
    shown: Option<Option<Key>>,
    scroll: ScrollHandle,
    anchor: AnchorHandle,
    ranked: RankCache,
    dirty: bool,
    cleared: Option<Key>,
    link: Option<Link>,
    _events: Subscription,
}

#[derive(Clone)]
struct Link {
    value: Bound<Option<Key>>,
    items: Rc<[ItemMeta]>,
    allow_custom: bool,
}

impl Link {
    fn label(&self, key: &Key) -> SharedString {
        (self.items.iter())
            .find(|item| &item.key == key)
            .map_or_else(|| key.clone(), |item| item.text.clone())
    }

    fn labelled(&self, text: &str) -> Option<Key> {
        let text = folded(text.trim());
        (self.items.iter())
            .find(|item| item.navigable() && folded(&item.text) == text)
            .map(|item| item.key.clone())
    }

    fn defer_set(&self, value: Option<Key>, window: &mut Window, cx: &mut App) {
        let bound = self.value.clone();
        window.defer(cx, move |window, cx| bound.set(value, window, cx));
    }
}

impl ComboboxState {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(window, cx));
        let events = cx.subscribe_in(&input, window, Self::text_event);
        Self {
            input,
            open: false,
            open_on_focus: false,
            highlight: Highlight::new(),
            query: SharedString::default(),
            quiet: None,
            shown: None,
            scroll: ScrollHandle::new(),
            anchor: AnchorHandle::new(),
            ranked: RankCache::default(),
            dirty: false,
            cleared: None,
            link: None,
            _events: events,
        }
    }

    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.open != open {
            self.open = open;
            self.highlight.clear();
            cx.notify();
        }
    }

    pub fn query(&self) -> &SharedString {
        &self.query
    }

    pub fn active(&self) -> Option<&Key> {
        self.highlight.active()
    }

    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let quiet = SharedString::from(text.to_string());
        let written = (self.input).update(cx, |input, cx| input.set_text(text, window, cx));
        if written {
            self.quiet = Some(quiet);
            self.query = SharedString::default();
            cx.notify();
        }
        written
    }

    pub fn dismiss(&mut self, escape: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.set_open(false, cx);
        self.settle(escape, window, cx);
    }

    fn settle(&mut self, escape: bool, window: &mut Window, cx: &mut Context<Self>) {
        let cleared = self.cleared.take();
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let Some(link) = self.link.clone() else {
            return;
        };
        let text = self.input.read(cx).text().to_string();
        let current = link.value.latest(cx);
        if link.allow_custom && !text.trim().is_empty() {
            let key = link.labelled(&text).unwrap_or_else(|| Key::from(text));
            self.query = SharedString::default();
            self.shown = Some(Some(key.clone()));
            if current.as_ref() != Some(&key) {
                link.defer_set(Some(key), window, cx);
            }
            cx.notify();
            return;
        }
        let value = match (escape, current, cleared) {
            (true, None, Some(cleared)) => {
                link.defer_set(Some(cleared.clone()), window, cx);
                Some(cleared)
            }
            (_, current, _) => current,
        };
        let label = value
            .as_ref()
            .map(|key| link.label(key))
            .unwrap_or_default();
        self.set_text(&label, window, cx);
        self.shown = Some(value);
        cx.notify();
    }

    fn text_event(
        &mut self,
        input: &Entity<TextInput>,
        event: &TextEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TextEvent::Changed => {
                let (text, composing, focused) = {
                    let input = input.read(cx);
                    (
                        SharedString::from(input.text().to_string()),
                        input.composing(),
                        input.is_focused(window),
                    )
                };
                if composing {
                    return;
                }
                if self.quiet.as_ref() == Some(&text) {
                    self.quiet = None;
                    return;
                }
                self.quiet = None;
                self.dirty = true;
                if text.is_empty()
                    && let Some(link) = self.link.clone()
                    && let Some(value) = link.value.latest(cx)
                {
                    self.cleared = Some(value);
                    self.shown = Some(None);
                    link.defer_set(None, window, cx);
                }
                self.query = text;
                self.highlight.clear();
                self.open |= focused;
                cx.notify();
            }
            TextEvent::Focused if self.open_on_focus && !self.open => {
                self.open = true;
                cx.notify();
            }
            TextEvent::Blurred => self.dismiss(false, window, cx),
            _ => {}
        }
    }
}

#[derive(Clone)]
struct Ctl {
    state: Entity<ComboboxState>,
    items: Rc<[ItemMeta]>,
    rows: Rc<[usize]>,
    value: Bound<Option<Key>>,
    allow_custom: bool,
}

impl Ctl {
    fn composing(&self, cx: &App) -> bool {
        self.state.read(cx).input.read(cx).composing()
    }

    fn view(&self) -> Subset<'_> {
        Subset {
            items: &self.items,
            rows: &self.rows,
        }
    }

    fn active_pos(&self, cx: &App) -> Option<usize> {
        let active = self.state.read(cx).highlight.active()?;
        self.view().index_of(active)
    }

    fn highlight(&self, pos: usize, cx: &mut App) {
        let key = self.items[self.rows[pos]].key.clone();
        self.state.update(cx, |s, cx| {
            s.highlight.keyboard(&key);
            s.scroll.scroll_to_item(pos);
            cx.notify();
        });
    }

    fn open_at(&self, from_end: bool, cx: &mut App) {
        let view = self.view();
        let pos = match from_end {
            true => last_open(&view),
            false => first_open(&view),
        };
        self.state.update(cx, |s, cx| {
            s.open = true;
            cx.notify();
        });
        if let Some(pos) = pos {
            self.highlight(pos, cx);
        }
    }

    fn step(&self, to: NavKey, cx: &mut App) {
        if !self.state.read(cx).open {
            self.open_at(to == NavKey::Prev, cx);
            return;
        }
        let at = self.active_pos(cx);
        if let Some(pos) = CollectionNav::default().step(to, at, &self.view()) {
            self.highlight(pos, cx);
        }
    }

    fn choose(&self, key: &Key, window: &mut Window, cx: &mut App) {
        let text = (self.items.iter())
            .find(|item| &item.key == key)
            .map_or_else(|| key.clone(), |item| item.text.clone());
        let shown = Some(key.clone());
        self.state.update(cx, |s, cx| {
            s.set_text(&text, window, cx);
            s.open = false;
            s.highlight.clear();
            s.shown = Some(shown);
            s.dirty = false;
            s.cleared = None;
            cx.notify();
        });
        self.value.set(Some(key.clone()), window, cx);
    }

    fn submit(&self, window: &mut Window, cx: &mut App) -> bool {
        if self.composing(cx) {
            return false;
        }
        let state = self.state.read(cx);
        let active = state
            .open
            .then(|| state.highlight.active().cloned())
            .flatten();
        let text = state.input.read(cx).text().to_string();
        if let Some(key) = active
            .filter(|key| (self.items.iter()).any(|item| &item.key == key && item.navigable()))
        {
            self.choose(&key, window, cx);
            return true;
        }
        if !self.allow_custom || text.trim().is_empty() {
            return false;
        }
        let key = Key::from(text);
        self.state.update(cx, |s, cx| {
            s.open = false;
            s.highlight.clear();
            s.dirty = false;
            s.query = SharedString::default();
            s.shown = Some(Some(key.clone()));
            cx.notify();
        });
        self.value.set(Some(key), window, cx);
        true
    }

    fn cancel(&self, window: &mut Window, cx: &mut App) -> bool {
        if self.composing(cx) {
            return false;
        }
        let empty = self.state.read(cx).input.read(cx).text().is_empty();
        if empty && self.value.latest(cx).is_none() {
            return false;
        }
        self.state.update(cx, |s, cx| {
            s.set_text("", window, cx);
            s.open = false;
            s.highlight.clear();
            s.shown = Some(None);
            s.dirty = false;
            s.cleared = None;
        });
        self.value.set(None, window, cx);
        true
    }

    fn edge(&self, last: bool, cx: &mut App) -> bool {
        if !self.state.read(cx).open {
            return false;
        }
        let view = self.view();
        let pos = match last {
            true => last_open(&view),
            false => first_open(&view),
        };
        match pos {
            Some(pos) => {
                self.highlight(pos, cx);
                true
            }
            None => false,
        }
    }
}

#[derive(IntoElement)]
pub struct Combobox {
    id: ElementId,
    state: Option<Entity<ComboboxState>>,
    items: Rc<[ItemMeta]>,
    filter: Filter,
    value: Controlled<Option<Key>>,
    allow_custom: bool,
    open_on_focus: bool,
    placeholder: SharedString,
    disabled: bool,
    label: Option<SharedString>,
    empty: Option<EmptyFn>,
    render_item: Option<RenderItem>,
    max_height: gpui::Pixels,
    styling: Styling<ComboboxSnapshot, ComboboxPart>,
}

impl_primitive!(Combobox {
    snapshot: ComboboxSnapshot,
    part: ComboboxPart
});

impl Combobox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: None,
            items: Rc::from(Vec::new()),
            filter: Filter::Contains,
            value: Controlled::new(None),
            allow_custom: false,
            open_on_focus: false,
            placeholder: SharedString::default(),
            disabled: false,
            label: None,
            empty: None,
            render_item: None,
            max_height: px(280.),
            styling: Styling::new(),
        }
    }

    pub fn state(mut self, state: &Entity<ComboboxState>) -> Self {
        self.state = Some(state.clone());
        self
    }

    pub fn items(mut self, items: impl Into<Rc<[ItemMeta]>>) -> Self {
        self.items = items.into();
        self
    }

    pub fn filter(mut self, filter: Filter) -> Self {
        self.filter = filter;
        self
    }

    pub fn value(mut self, value: Option<Key>) -> Self {
        self.value = self.value.value(value);
        self
    }

    pub fn default_value(mut self, value: Option<Key>) -> Self {
        self.value = self.value.default_value(value);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Option<Key>, &mut Window, &mut App) + 'static) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    pub fn allow_custom(mut self, allow: bool) -> Self {
        self.allow_custom = allow;
        self
    }

    pub fn open_on_focus(mut self, open: bool) -> Self {
        self.open_on_focus = open;
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn max_height(mut self, height: gpui::Pixels) -> Self {
        self.max_height = height;
        self
    }

    pub fn empty(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.empty = Some(Rc::new(f));
        self
    }

    pub fn render_item(
        mut self,
        f: impl Fn(&ItemMeta, &ItemSnapshot, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(f));
        self
    }
}

struct Panel {
    id: ElementId,
    ctl: Ctl,
    hits: Rc<[Hit]>,
    styling: Styling<ComboboxSnapshot, ComboboxPart>,
    snap: ComboboxSnapshot,
    render_item: Option<RenderItem>,
    empty: Option<EmptyFn>,
    scroll: ScrollHandle,
    anchor: AnchorHandle,
    max_height: gpui::Pixels,
}

fn option(panel: &Panel, pos: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let hit = &panel.hits[pos];
    let item = &panel.ctl.items[hit.index];
    let id = item_id(&panel.id, &item.key);
    let snap = &panel.snap;
    match item.kind {
        ItemKind::Group => {
            return (panel.styling)
                .part(
                    ComboboxPart::Group,
                    node(id, Role::Label),
                    snap,
                    themed_group,
                    window,
                    cx,
                )
                .child(item.text.clone())
                .into_any_element();
        }
        ItemKind::Separator => {
            return (panel.styling)
                .part(
                    ComboboxPart::Separator,
                    div().id(id),
                    snap,
                    themed_separator,
                    window,
                    cx,
                )
                .into_any_element();
        }
        ItemKind::Item => {}
    }
    let shown = ItemSnapshot {
        key: item.key.clone(),
        index: hit.index,
        kind: item.kind,
        level: item.level,
        active: snap.active.as_ref() == Some(&item.key),
        selected: snap.value.as_ref() == Some(&item.key),
        disabled: item.disabled,
        focused: snap.focused,
    };
    let base = node(id, Role::ListBoxOption)
        .aria_label(item.text.clone())
        .aria_selected(shown.selected)
        .when(shown.active, |el| el.aria_active_descendant());
    let mut el = (panel.styling).part(
        ComboboxPart::Item,
        base,
        snap,
        |el, _, theme| themed_item(el, &shown, theme),
        window,
        cx,
    );
    if !item.disabled {
        let (moved, pressed) = (panel.ctl.clone(), panel.ctl.clone());
        let (hovered, chosen) = (item.key.clone(), item.key.clone());
        el = keep_focus(el)
            .on_mouse_move(move |event, _, cx| {
                let changed = (moved.state).update(cx, |s, _| {
                    s.highlight.pointer_moved(&hovered, event.position)
                });
                if changed {
                    moved.state.update(cx, |_, cx| cx.notify());
                }
            })
            .on_click(move |_, window, cx| pressed.choose(&chosen, window, cx));
    }
    let content = match &panel.render_item {
        Some(render) => render(item, &shown, window, cx),
        None => {
            let theme = Theme::of(window, cx);
            div()
                .flex_1()
                .overflow_hidden()
                .child(highlighted(
                    item.text.clone(),
                    &hit.matched.ranges,
                    theme.color.accent,
                ))
                .into_any_element()
        }
    };
    el.child(content).into_any_element()
}

fn panel(panel: &Panel, window: &mut Window, cx: &mut App) -> AnyElement {
    let rows: Vec<AnyElement> = (0..panel.hits.len())
        .map(|pos| option(panel, pos, window, cx))
        .collect();
    let empty = (panel.snap.matches == 0).then(|| {
        let body = match &panel.empty {
            Some(empty) => empty(window, cx),
            None => "No results".into_any_element(),
        };
        (panel.styling)
            .part(
                ComboboxPart::Empty,
                part(part_id(&panel.id, "empty"), "Empty"),
                &panel.snap,
                themed_empty,
                window,
                cx,
            )
            .child(body)
    });
    let width = panel.anchor.bounds().map(|bounds| bounds.size.width);
    let list = keep_focus(div().id(part_id(&panel.id, "content")))
        .when_some(width, |el, width| el.w(width))
        .max_h(panel.max_height)
        .overflow_y_scroll()
        .track_scroll(&panel.scroll)
        .children(rows)
        .children(empty);
    (panel.styling)
        .part(
            ComboboxPart::Content,
            list,
            &panel.snap,
            themed_content,
            window,
            cx,
        )
        .into_any_element()
}

fn wire(el: Stateful<Div>, ctl: &Ctl) -> Stateful<Div> {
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
    let (submit, cancel, first, last, focus) = (
        ctl.clone(),
        ctl.clone(),
        ctl.clone(),
        ctl.clone(),
        ctl.clone(),
    );
    el.key_context(WP_SEARCH_LIST)
        .on_action(move |_: &MoveUp, _, cx| up(cx))
        .on_action(move |_: &MoveDown, _, cx| down(cx))
        .on_action(move |_: &PageUp, _, cx| page_up(cx))
        .on_action(move |_: &PageDown, _, cx| page_down(cx))
        .capture_action(move |_: &Submit, window, cx| {
            if submit.submit(window, cx) {
                cx.stop_propagation();
            }
        })
        .capture_action(move |_: &Cancel, window, cx| {
            if cancel.cancel(window, cx) {
                cx.stop_propagation();
            }
        })
        .on_action(move |_: &MoveFirst, _, cx| {
            first.edge(false, cx);
        })
        .on_action(move |_: &MoveLast, _, cx| {
            last.edge(true, cx);
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            let input = focus.state.read(cx).input.clone();
            let handle = input.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        })
}

fn sync_input(
    input: &Entity<TextInput>,
    placeholder: &SharedString,
    label: &Option<SharedString>,
    disabled: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let stale = {
        let field = input.read(cx);
        field.placeholder() != placeholder
            || field.label() != label.as_ref()
            || field.disabled() != disabled
    };
    if !stale {
        return;
    }
    let (input, placeholder, label) = (input.clone(), placeholder.clone(), label.clone());
    window.defer(cx, move |_, cx| {
        input.update(cx, |field, cx| {
            field.set_placeholder(placeholder, cx);
            field.set_label(label, cx);
            field.set_disabled(disabled, cx);
        });
    });
}

impl RenderOnce for Combobox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = match self.state.clone() {
            Some(state) => state,
            None => keyed(&self.id, "combobox", window, cx, ComboboxState::new),
        };
        let value = self.value.bind(&self.id, window, cx);
        let current = value.get().clone();
        let items = self.items.clone();
        let (filter, open_on_focus) = (self.filter.clone(), self.open_on_focus);
        let allow_custom = self.allow_custom;
        let disabled = self.disabled;
        let (input, open, active, query, hits, rows, scroll, anchor, show) =
            state.update(cx, |s, _| {
                s.open_on_focus = open_on_focus;
                s.link = Some(Link {
                    value: value.clone(),
                    items: items.clone(),
                    allow_custom,
                });
                if disabled {
                    s.open = false;
                }
                let query = s.query.clone();
                s.ranked.sync(&query, &items, &filter);
                let rows = s.ranked.rows().clone();
                let view = Subset {
                    items: &items,
                    rows: &rows,
                };
                let valid = (s.highlight.active())
                    .and_then(|key| view.index_of(key))
                    .is_some_and(|pos| view.meta(pos).navigable());
                if !valid {
                    s.highlight.clear();
                    if !query.is_empty()
                        && let Some(pos) = first_open(&view)
                    {
                        s.highlight.keyboard(&items[rows[pos]].key);
                    }
                }
                let show = (s.shown.as_ref() != Some(&current)).then(|| {
                    s.shown = Some(current.clone());
                    current.clone()
                });
                (
                    s.input.clone(),
                    s.open,
                    s.highlight.active().cloned(),
                    query,
                    s.ranked.hits().clone(),
                    rows,
                    s.scroll.clone(),
                    s.anchor.clone(),
                    show,
                )
            });
        if let Some(Some(key)) = show {
            let text = (items.iter())
                .find(|item| item.key == key)
                .map_or_else(|| key.clone(), |item| item.text.clone());
            let written = state.clone();
            window.defer(cx, move |window, cx| {
                written.update(cx, |s, cx| {
                    if s.input.read(cx).text() != text.as_ref() {
                        s.set_text(&text, window, cx);
                    }
                });
            });
        }
        sync_input(&input, &self.placeholder, &self.label, disabled, window, cx);
        let (focused, composing) = {
            let field = input.read(cx);
            (field.is_focused(window), field.composing())
        };
        let matches = rows
            .iter()
            .filter(|&&ix| items[ix].kind == ItemKind::Item)
            .count();
        let snap = ComboboxSnapshot {
            open,
            disabled,
            focused,
            composing,
            value: current,
            active,
            query,
            matches,
        };
        let ctl = Ctl {
            state: state.clone(),
            items: items.clone(),
            rows,
            value,
            allow_custom: self.allow_custom,
        };
        let shared = Rc::new(Panel {
            id: self.id.clone(),
            ctl: ctl.clone(),
            hits,
            styling: self.styling.clone(),
            snap: snap.clone(),
            render_item: self.render_item.clone(),
            empty: self.empty.clone(),
            scroll,
            anchor: anchor.clone(),
            max_height: self.max_height,
        });
        let closed = state.clone();
        let popup = Popup::new(part_id(&self.id, "popup"))
            .open(open)
            .anchor(AnchorSource::Element(anchor.clone()))
            .dismiss_on(COMBOBOX_DISMISS)
            .focus(FocusPolicy::Stay)
            .role(Role::ListBox)
            .on_close(move |close, window, cx| {
                closed.update(cx, |s, cx| s.dismiss(close.why == Why::Escape, window, cx))
            })
            .content(move |_, window, cx| panel(&shared, window, cx));
        let toggled = state.clone();
        let icon = (self.styling)
            .part(
                ComboboxPart::Icon,
                part(part_id(&self.id, "icon"), "Icon"),
                &snap,
                themed_icon,
                window,
                cx,
            )
            .when(!disabled, |el| {
                keep_focus(el).on_click(move |_, window, cx| {
                    let input = toggled.update(cx, |s, cx| {
                        match s.open {
                            true => s.dismiss(false, window, cx),
                            false => s.set_open(true, cx),
                        }
                        s.input.clone()
                    });
                    let handle = input.read(cx).focus_handle(cx);
                    window.focus(&handle, cx);
                })
            })
            .child("▾");
        let field = (self.styling)
            .part(
                ComboboxPart::Field,
                part(part_id(&self.id, "field"), "Field"),
                &snap,
                themed_field,
                window,
                cx,
            )
            .child(input);
        let root = node(self.id.clone(), Role::ComboBox)
            .aria_expanded(open)
            .when_some(self.label.clone(), |el, label| el.aria_label(label))
            .when(!disabled, |el| wire(el, &ctl))
            .child(anchor.track())
            .child(field)
            .child(icon)
            .child(popup);
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

fn themed_root(el: Stateful<Div>, snap: &ComboboxSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .items_center()
        .gap(theme.space.sm)
        .h(theme.size.control)
        .min_w(theme.size.popup_min_width)
        .px(theme.space.md)
        .rounded(theme.radius.md)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.surface_raised)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
        .when(snap.focused, |el| el.shadow(vec![theme.ring_shadow(false)]))
        .when(snap.disabled, |el| el.opacity(0.6))
}

fn themed_field(el: Stateful<Div>, _: &ComboboxSnapshot, _: &Theme) -> Stateful<Div> {
    el.flex_1().min_w_0().overflow_hidden()
}

fn themed_icon(el: Stateful<Div>, _: &ComboboxSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex_none()
        .cursor_pointer()
        .text_color(theme.color.text_muted)
}

fn themed_content(el: Stateful<Div>, _: &ComboboxSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_col()
        .min_w(theme.size.popup_min_width)
        .p(theme.space.xxs)
        .rounded(theme.radius.md)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.overlay)
        .shadow(theme.shadow.popup.clone())
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
}

fn themed_empty(el: Stateful<Div>, _: &ComboboxSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .items_center()
        .min_h(theme.size.item)
        .px(theme.space.md)
        .text_color(theme.color.text_muted)
}
