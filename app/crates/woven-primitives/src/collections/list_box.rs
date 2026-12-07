use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, ScrollStrategy, SharedString, Stateful,
    StatefulInteractiveElement, Styled, UniformListScrollHandle, Window, div, uniform_list,
};

use crate::collections::support::{
    KeySelection, SetIndex, Slice, first_open, part, same_keys, typed,
};
use crate::collections::{ExtendHere, Space};
use crate::foundation::a11y::{in_set, node};
use crate::foundation::actions::{
    Activate, ExtendDown, ExtendFirst, ExtendLast, ExtendUp, MoveDown, MoveFirst, MoveLast, MoveUp,
    PageDown, PageUp, SelectAll, WP_LIST,
};
use crate::foundation::bind::Callback;
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::{
    Collection, CollectionNav, Ends, ItemKind, ItemMeta, Key, NavKey,
};
use crate::foundation::highlight::Highlight;
use crate::foundation::modality::focus_ring;
use crate::foundation::motion;
use crate::foundation::selection::SelectionMode;
use crate::foundation::styling::item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::foundation::typeahead::TypeAhead;
use crate::impl_primitive;

pub type Keys = Rc<[Key]>;
pub type RenderItem = Rc<dyn Fn(&ItemMeta, &ItemSnapshot, &mut Window, &mut App) -> AnyElement>;
pub type ItemFn = Rc<dyn Fn(Stateful<Div>, &ItemSnapshot, &mut Window, &mut App) -> Stateful<Div>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListBoxPart {
    Viewport,
    Item,
    Group,
    Separator,
    Check,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListBoxSnapshot {
    pub mode: SelectionMode,
    pub disabled: bool,
    pub focused: bool,
    pub len: usize,
    pub selected: usize,
    pub active: Option<Key>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemSnapshot {
    pub key: Key,
    pub index: usize,
    pub kind: ItemKind,
    pub level: u16,
    pub active: bool,
    pub selected: bool,
    pub disabled: bool,
    pub focused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    Automatic,
    Manual,
}

impl Activation {
    pub fn default_for(mode: SelectionMode) -> Self {
        match mode {
            SelectionMode::Single => Activation::Automatic,
            _ => Activation::Manual,
        }
    }
}

pub(crate) struct ListState {
    focus: FocusHandle,
    highlight: Highlight,
    typeahead: TypeAhead,
    picks: KeySelection,
    scroll: ScrollHandle,
    rows: UniformListScrollHandle,
    index: SetIndex,
}

impl ListState {
    fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            highlight: Highlight::new(),
            typeahead: TypeAhead::default(),
            picks: KeySelection::default(),
            scroll: ScrollHandle::new(),
            rows: UniformListScrollHandle::new(),
            index: SetIndex::default(),
        }
    }

    fn reveal(&self, ix: usize, virtualized: bool) {
        match virtualized {
            true => self.rows.scroll_to_item(ix, ScrollStrategy::Nearest),
            false => self.scroll.scroll_to_item(ix),
        }
    }
}

pub(crate) fn tab_stop(items: &dyn Collection, selected: &[Key]) -> Option<usize> {
    (0..items.len())
        .find(|&ix| items.meta(ix).navigable() && selected.contains(&items.meta(ix).key))
        .or_else(|| first_open(items))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Choose,
    Toggle,
    Replace,
    Extend,
}

#[derive(Clone)]
struct Ctl {
    state: Entity<ListState>,
    items: Rc<[ItemMeta]>,
    selected: Bound<Keys>,
    mode: SelectionMode,
    activation: Activation,
    nav: CollectionNav,
    on_activate: Option<Callback<Key>>,
    virtualized: bool,
}

impl Ctl {
    fn active_ix(&self, cx: &App) -> Option<usize> {
        let active = self.state.read(cx).highlight.active()?;
        self.items.index_of(active)
    }

    fn current_ix(&self, cx: &App) -> Option<usize> {
        self.active_ix(cx)
            .or_else(|| tab_stop(&Slice(&self.items), &self.selected.latest(cx)))
    }

    fn go(&self, ix: usize, cx: &mut App) {
        let key = self.items[ix].key.clone();
        let virtualized = self.virtualized;
        self.state.update(cx, |s, cx| {
            s.highlight.keyboard(&key);
            s.reveal(ix, virtualized);
            cx.notify();
        });
    }

    fn pick(&self, how: Pick, key: &Key, window: &mut Window, cx: &mut App) {
        let mode = self.mode;
        if mode == SelectionMode::None {
            return;
        }
        let current = self.selected.latest(cx);
        let items = self.items.clone();
        let manual = self.activation == Activation::Manual;
        let from = self.active_ix(cx).map(|ix| items[ix].key.clone());
        let next = self.state.update(cx, |s, cx| {
            let view = Slice(&items);
            cx.notify();
            match (mode, how) {
                (SelectionMode::Single, Pick::Toggle) if current.contains(key) => Vec::new(),
                (SelectionMode::Single, _) => s.picks.replace(&current, key, &view),
                (_, Pick::Choose | Pick::Replace) => s.picks.replace(&current, key, &view),
                (_, Pick::Toggle) => s.picks.toggle(&current, key, &view),
                (_, Pick::Extend) => s.picks.extend(&current, key, from.as_ref(), manual, &view),
            }
        });
        if !same_keys(&next, &current) {
            self.selected.set(next.into(), window, cx);
        }
    }

    fn follow(&self, ix: usize, window: &mut Window, cx: &mut App) {
        if self.activation == Activation::Automatic {
            let key = self.items[ix].key.clone();
            self.pick(Pick::Replace, &key, window, cx);
        }
    }

    fn step(&self, to: NavKey, extend: bool, window: &mut Window, cx: &mut App) {
        let at = self.current_ix(cx);
        let extending = extend && self.mode == SelectionMode::Multiple;
        let nav = match extending {
            true => CollectionNav {
                ends: Ends::Stop,
                ..self.nav
            },
            false => self.nav,
        };
        let Some(ix) = nav.step(to, at, &Slice(&self.items)) else {
            return;
        };
        if extending {
            let from = at.map(|at| self.items[at].key.clone());
            self.go(ix, cx);
            let key = self.items[ix].key.clone();
            let items = self.items.clone();
            let current = self.selected.latest(cx);
            let additive = self.activation == Activation::Manual;
            let next = self.state.update(cx, |s, _| {
                s.picks
                    .extend(&current, &key, from.as_ref(), additive, &Slice(&items))
            });
            if !same_keys(&next, &current) {
                self.selected.set(next.into(), window, cx);
            }
            return;
        }
        self.go(ix, cx);
        self.follow(ix, window, cx);
    }

    fn toggle_all(&self, window: &mut Window, cx: &mut App) {
        if self.mode != SelectionMode::Multiple {
            return;
        }
        let current = self.selected.latest(cx);
        let items = self.items.clone();
        let next = (self.state).update(cx, |s, _| s.picks.toggle_all(&current, &Slice(&items)));
        if !same_keys(&next, &current) {
            self.selected.set(next.into(), window, cx);
        }
    }

    fn activate(&self, extend: bool, window: &mut Window, cx: &mut App) {
        let Some(ix) = self.current_ix(cx) else {
            return;
        };
        self.go(ix, cx);
        let key = self.items[ix].key.clone();
        let how = match (self.mode, extend, self.activation) {
            (SelectionMode::Multiple, true, _) => Pick::Extend,
            (SelectionMode::Multiple, false, Activation::Manual) => Pick::Toggle,
            (SelectionMode::Multiple, false, Activation::Automatic) => Pick::Replace,
            _ => Pick::Choose,
        };
        self.pick(how, &key, window, cx);
        if !extend && let Some(on_activate) = self.on_activate.clone() {
            on_activate(&key, window, cx);
        }
    }

    fn space(&self, window: &mut Window, cx: &mut App) {
        let now = motion::now(cx);
        if self.state.read(cx).typeahead.typing(now) {
            if self.type_ahead(" ", window, cx) {
                return;
            }
            self.state.update(cx, |s, _| s.typeahead.reset());
        }
        self.activate(false, window, cx);
    }

    fn click(&self, key: &Key, toggle: bool, range: bool, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.highlight.keyboard(key);
            cx.notify();
        });
        let how = match (self.mode, range, toggle, self.activation) {
            (SelectionMode::Multiple, true, _, _) => Pick::Extend,
            (SelectionMode::Multiple, _, true, _) => Pick::Toggle,
            (SelectionMode::Multiple, _, _, Activation::Manual) => Pick::Toggle,
            (SelectionMode::Multiple, _, _, Activation::Automatic) => Pick::Replace,
            (_, _, true, _) => Pick::Toggle,
            _ => Pick::Choose,
        };
        if how == Pick::Extend {
            let items = self.items.clone();
            let current = self.selected.latest(cx);
            let additive = self.activation == Activation::Manual || toggle;
            let next = self.state.update(cx, |s, _| {
                s.picks
                    .extend(&current, key, None, additive, &Slice(&items))
            });
            if !same_keys(&next, &current) {
                self.selected.set(next.into(), window, cx);
            }
            return;
        }
        self.pick(how, key, window, cx);
        if !toggle
            && !range
            && let Some(on_activate) = self.on_activate.clone()
        {
            on_activate(key, window, cx);
        }
    }

    fn type_ahead(&self, text: &str, window: &mut Window, cx: &mut App) -> bool {
        let now = motion::now(cx);
        let at = self.current_ix(cx);
        let items = self.items.clone();
        let found = (self.state).update(cx, |s, _| s.typeahead.find(text, now, at, &Slice(&items)));
        if let Some(ix) = found {
            self.go(ix, cx);
            self.follow(ix, window, cx);
        }
        found.is_some()
    }

    fn land(&self, window: &Window, cx: &mut App) {
        let state = self.state.read(cx);
        if !state.focus.is_focused(window) || state.highlight.active().is_some() {
            return;
        }
        let Some(ix) = tab_stop(&Slice(&self.items), &self.selected.latest(cx)) else {
            return;
        };
        let key = self.items[ix].key.clone();
        self.state.update(cx, |s, _| s.highlight.keyboard(&key));
    }
}

struct Rows {
    id: ElementId,
    ctl: Ctl,
    styling: Styling<ListBoxSnapshot, ListBoxPart>,
    item_styles: Rc<[ItemFn]>,
    render_item: Option<RenderItem>,
    snap: ListBoxSnapshot,
    selected: Keys,
    index: SetIndex,
    height: Option<Pixels>,
}

fn row(rows: &Rows, ix: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let item = &rows.ctl.items[ix];
    let id = item_id(&rows.id, &item.key);
    let snap = ItemSnapshot {
        key: item.key.clone(),
        index: ix,
        kind: item.kind,
        level: item.level,
        active: rows.snap.active.as_ref() == Some(&item.key),
        selected: rows.selected.contains(&item.key),
        disabled: item.disabled || rows.snap.disabled,
        focused: rows.snap.focused,
    };
    let sized = |el: Stateful<Div>| match rows.height {
        Some(height) => el.h(height).flex_none(),
        None => el,
    };
    let styling = &rows.styling;
    let el = match item.kind {
        ItemKind::Group => styling
            .part(
                ListBoxPart::Group,
                node(id, Role::Label),
                &rows.snap,
                themed_group,
                window,
                cx,
            )
            .child(item.text.clone()),
        ItemKind::Separator => styling.part(
            ListBoxPart::Separator,
            div().id(id),
            &rows.snap,
            themed_separator,
            window,
            cx,
        ),
        ItemKind::Item => item_row(rows, item, id, &snap, window, cx),
    };
    sized(el).into_any_element()
}

fn item_row(
    rows: &Rows,
    item: &ItemMeta,
    id: ElementId,
    snap: &ItemSnapshot,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let base = in_set(
        node(id.clone(), Role::ListBoxOption)
            .aria_label(item.text.clone())
            .aria_selected(snap.selected)
            .when(snap.active, |el| el.aria_active_descendant()),
        rows.index.position(snap.index),
        rows.index.size(),
    );
    let mut el = rows.styling.part(
        ListBoxPart::Item,
        base,
        &rows.snap,
        |el, _, theme| themed_item(el, snap, theme),
        window,
        cx,
    );
    for style in rows.item_styles.iter() {
        el = style(el, snap, window, cx);
    }
    if !snap.disabled {
        let (moved, pressed) = (rows.ctl.clone(), rows.ctl.clone());
        let (hovered, clicked) = (item.key.clone(), item.key.clone());
        el = el
            .on_mouse_move(move |event, _, cx| {
                let changed = (moved.state).update(cx, |s, _| {
                    s.highlight.pointer_moved(&hovered, event.position)
                });
                if changed {
                    moved.state.update(cx, |_, cx| cx.notify());
                }
            })
            .on_click(move |click, window, cx| {
                let held = click.modifiers();
                pressed.click(&clicked, held.secondary(cx), held.shift, window, cx);
            });
    }
    let content = match &rows.render_item {
        Some(render) => render(item, snap, window, cx),
        None => div()
            .flex_1()
            .overflow_hidden()
            .child(item.text.clone())
            .into_any_element(),
    };
    let check = (snap.selected && rows.snap.mode == SelectionMode::Multiple).then(|| {
        rows.styling
            .part(
                ListBoxPart::Check,
                part(part_id(&id, "check"), "Check"),
                &rows.snap,
                themed_check,
                window,
                cx,
            )
            .child("✓")
    });
    el.child(content).children(check)
}

#[derive(IntoElement)]
pub struct ListBox {
    id: ElementId,
    items: Rc<[ItemMeta]>,
    mode: SelectionMode,
    activation: Option<Activation>,
    selected: Controlled<Keys>,
    on_activate: Option<Callback<Key>>,
    render_item: Option<RenderItem>,
    item_styles: Vec<ItemFn>,
    row_height: Option<Pixels>,
    disabled: bool,
    label: Option<SharedString>,
    nav: CollectionNav,
    styling: Styling<ListBoxSnapshot, ListBoxPart>,
}

impl_primitive!(ListBox {
    snapshot: ListBoxSnapshot,
    part: ListBoxPart
});

impl ListBox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Rc::from(Vec::new()),
            mode: SelectionMode::Single,
            activation: None,
            selected: Controlled::new(Rc::from(Vec::new())),
            on_activate: None,
            render_item: None,
            item_styles: Vec::new(),
            row_height: None,
            disabled: false,
            label: None,
            nav: CollectionNav::linear(gpui::Axis::Vertical, Ends::Wrap),
            styling: Styling::new(),
        }
    }

    pub fn items(mut self, items: impl Into<Rc<[ItemMeta]>>) -> Self {
        self.items = items.into();
        self
    }

    pub fn selection(mut self, mode: SelectionMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn activation(mut self, activation: Activation) -> Self {
        self.activation = Some(activation);
        self
    }

    pub fn selected(mut self, keys: impl Into<Keys>) -> Self {
        self.selected = self.selected.value(keys.into());
        self
    }

    pub fn default_selected(mut self, keys: impl Into<Keys>) -> Self {
        self.selected = self.selected.default_value(keys.into());
        self
    }

    pub fn on_selection_change(
        mut self,
        f: impl Fn(&[Key], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.selected = self
            .selected
            .on_change(move |keys: &Keys, window, cx| f(keys, window, cx));
        self
    }

    pub fn on_activate(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }

    pub fn render_item(
        mut self,
        f: impl Fn(&ItemMeta, &ItemSnapshot, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(f));
        self
    }

    pub fn style_item(
        mut self,
        f: impl Fn(Stateful<Div>, &ItemSnapshot, &mut Window, &mut App) -> Stateful<Div> + 'static,
    ) -> Self {
        self.item_styles.push(Rc::new(f));
        self
    }

    pub fn virtualized(mut self, row_height: Pixels) -> Self {
        self.row_height = Some(row_height);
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

    pub fn wrap(mut self, wrap: bool) -> Self {
        self.nav.ends = match wrap {
            true => Ends::Wrap,
            false => Ends::Stop,
        };
        self
    }
}

fn wire(el: Stateful<Div>, ctl: &Ctl, focus: &FocusHandle) -> Stateful<Div> {
    let on = |to: NavKey, extend: bool| {
        let ctl = ctl.clone();
        move |window: &mut Window, cx: &mut App| ctl.step(to, extend, window, cx)
    };
    let (up, down, first, last) = (
        on(NavKey::Prev, false),
        on(NavKey::Next, false),
        on(NavKey::First, false),
        on(NavKey::Last, false),
    );
    let (page_up, page_down) = (on(NavKey::PageUp, false), on(NavKey::PageDown, false));
    let (grow_up, grow_down, grow_first, grow_last) = (
        on(NavKey::Prev, true),
        on(NavKey::Next, true),
        on(NavKey::First, true),
        on(NavKey::Last, true),
    );
    let (all, activate, typing, left) = (ctl.clone(), ctl.clone(), ctl.clone(), ctl.clone());
    let (space, here) = (ctl.clone(), ctl.clone());
    el.track_focus(focus)
        .key_context(WP_LIST)
        .on_action(move |_: &MoveUp, window, cx| up(window, cx))
        .on_action(move |_: &MoveDown, window, cx| down(window, cx))
        .on_action(move |_: &MoveFirst, window, cx| first(window, cx))
        .on_action(move |_: &MoveLast, window, cx| last(window, cx))
        .on_action(move |_: &PageUp, window, cx| page_up(window, cx))
        .on_action(move |_: &PageDown, window, cx| page_down(window, cx))
        .on_action(move |_: &ExtendUp, window, cx| grow_up(window, cx))
        .on_action(move |_: &ExtendDown, window, cx| grow_down(window, cx))
        .on_action(move |_: &ExtendFirst, window, cx| grow_first(window, cx))
        .on_action(move |_: &ExtendLast, window, cx| grow_last(window, cx))
        .on_action(move |_: &SelectAll, window, cx| all.toggle_all(window, cx))
        .on_action(move |_: &Activate, window, cx| activate.activate(false, window, cx))
        .on_action(move |_: &Space, window, cx| space.space(window, cx))
        .on_action(move |_: &ExtendHere, window, cx| here.activate(true, window, cx))
        .on_key_down(move |event, window, cx| {
            if let Some(text) = typed(event)
                && typing.type_ahead(text, window, cx)
            {
                cx.stop_propagation();
            }
        })
        .on_hover(move |hovered, _, cx| {
            if !hovered {
                left.state.update(cx, |s, cx| {
                    if s.highlight.pointer_left() {
                        cx.notify();
                    }
                });
            }
        })
}

impl RenderOnce for ListBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = keyed(&self.id, "list", window, cx, |_, cx| ListState::new(cx));
        let selected = self.selected.bind(&self.id, window, cx);
        let mode = self.mode;
        let items = self.items.clone();
        let activation = self.activation.unwrap_or(Activation::default_for(mode));
        let ctl = Ctl {
            state: state.clone(),
            items: items.clone(),
            selected: selected.clone(),
            mode,
            activation,
            nav: self.nav,
            on_activate: self.on_activate.clone(),
            virtualized: self.row_height.is_some(),
        };
        if !self.disabled {
            ctl.land(window, cx);
        }
        let (focus, active, index, scroll, list_scroll) = state.update(cx, |s, _| {
            s.index.sync(&items);
            (
                s.focus.clone(),
                s.highlight.active().cloned(),
                s.index.clone(),
                s.scroll.clone(),
                s.rows.clone(),
            )
        });
        let current = selected.get().clone();
        let snap = ListBoxSnapshot {
            mode,
            disabled: self.disabled,
            focused: focus.is_focused(window),
            len: items.len(),
            selected: current.len(),
            active,
        };
        let rows = Rc::new(Rows {
            id: self.id.clone(),
            ctl: ctl.clone(),
            styling: self.styling.clone(),
            item_styles: self.item_styles.into(),
            render_item: self.render_item.clone(),
            snap: snap.clone(),
            selected: current,
            index,
            height: self.row_height,
        });
        let viewport = self.styling.part(
            ListBoxPart::Viewport,
            div().id(part_id(&self.id, "viewport")),
            &snap,
            themed_viewport,
            window,
            cx,
        );
        let viewport = match self.row_height {
            Some(_) => {
                let shared = rows.clone();
                viewport.child(
                    uniform_list(
                        part_id(&self.id, "rows"),
                        items.len(),
                        move |range, window, cx| {
                            range
                                .map(|ix| row(&shared, ix, window, cx))
                                .collect::<Vec<_>>()
                        },
                    )
                    .track_scroll(&list_scroll)
                    .size_full(),
                )
            }
            None => viewport
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .children((0..items.len()).map(|ix| row(&rows, ix, window, cx))),
        };
        let root = node(self.id.clone(), Role::ListBox)
            .when_some(self.label.clone(), |el, label| el.aria_label(label))
            .when(!self.disabled, |el| wire(el, &ctl, &focus))
            .child(viewport);
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

fn themed_root(el: Stateful<Div>, snap: &ListBoxSnapshot, theme: &Theme) -> Stateful<Div> {
    focus_ring(el, theme)
        .flex()
        .flex_col()
        .overflow_hidden()
        .p(theme.space.xxs)
        .rounded(theme.radius.md)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.surface)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
        .when(snap.disabled, |el| el.opacity(0.6))
}

fn themed_viewport(el: Stateful<Div>, _: &ListBoxSnapshot, _: &Theme) -> Stateful<Div> {
    el.flex().flex_col().flex_1().min_h_0().size_full()
}

pub(crate) fn themed_item(el: Stateful<Div>, snap: &ItemSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .gap(theme.space.sm)
        .min_h(theme.size.item)
        .px(theme.space.md)
        .rounded(theme.radius.sm)
        .when(!snap.disabled, |el| el.cursor_pointer())
        .when(snap.selected, |el| el.bg(theme.color.accent_soft))
        .when(snap.active, |el| el.bg(theme.color.hover))
        .when(snap.active && snap.selected, |el| {
            el.bg(theme.color.selection)
        })
        .when(snap.disabled, |el| el.text_color(theme.color.text_disabled))
}

pub(crate) fn themed_group<S>(el: Stateful<Div>, _: &S, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .min_h(theme.size.item)
        .px(theme.space.md)
        .text_size(theme.text.xs)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text_muted)
}

pub(crate) fn themed_separator<S>(el: Stateful<Div>, _: &S, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .h(theme.space.md)
        .child(div().h(theme.size.hairline).w_full().bg(theme.color.border))
}

fn themed_check(el: Stateful<Div>, _: &ListBoxSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex_none().text_color(theme.color.accent)
}
