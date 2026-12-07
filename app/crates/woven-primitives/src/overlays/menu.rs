use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, ElementId, Entity, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, Point, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::foundation::a11y::{node, toggled};
use crate::foundation::actions::{
    Activate, MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, PageDown, PageUp, WP_LIST,
};
use crate::foundation::bind::Callback;
use crate::foundation::bind::keyed;
use crate::foundation::collection::{CollectionNav, ItemKind, ItemMeta, Key, NavKey};
use crate::foundation::dismiss::{By, Close, DismissOn, Why};
use crate::foundation::highlight::Highlight;
use crate::foundation::hover::{Hovering, OnHoverChange, hoverable, hoverable_with_ancestors};
use crate::foundation::hover_intent::Intent;
use crate::foundation::motion::now;
use crate::foundation::overlay::{AnchorSource, Closer, FocusPolicy, OverlayCx};
use crate::foundation::placement::Placement;
use crate::foundation::popper::{AnchorHandle, PopperOptions};
use crate::foundation::popup::Popup;
use crate::foundation::styling::Styling;
use crate::foundation::styling::item_id;
use crate::foundation::theme::{CORRIDOR, Theme};
use crate::foundation::typeahead::TypeAhead;
use crate::overlays::support::{aria_shortcut, shortcut_text, surface};
use crate::overlays::{TypeSpace, WP_MENU};

pub const SUBMENU_OPEN: Duration = Duration::from_millis(100);

pub type MenuBuild = Rc<dyn Fn(Menu, &mut Window, &mut App) -> Menu>;
pub type EdgeFn = Rc<dyn Fn(bool, &mut Window, &mut App)>;

pub fn menu_build(f: impl Fn(Menu, &mut Window, &mut App) -> Menu + 'static) -> MenuBuild {
    Rc::new(f)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPart {
    Item,
    Indicator,
    Shortcut,
    SubmenuArrow,
    Separator,
    Label,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuSnapshot {
    pub open: bool,
    pub highlighted: bool,
    pub disabled: bool,
    pub destructive: bool,
    pub checked: Option<bool>,
    pub radio: bool,
    pub expanded: bool,
    pub depth: usize,
}

pub type MenuStyling = Styling<MenuSnapshot, MenuPart>;

pub struct MenuItem {
    key: Key,
    label: SharedString,
    shortcut: Option<SharedString>,
    destructive: bool,
    disabled: bool,
    close_on_select: bool,
    on_select: Option<Callback<Key>>,
}

impl MenuItem {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            shortcut: None,
            destructive: false,
            disabled: false,
            close_on_select: true,
            on_select: None,
        }
    }

    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }

    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_select(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

pub struct MenuCheckbox {
    key: Key,
    label: SharedString,
    shortcut: Option<SharedString>,
    checked: Option<bool>,
    default_checked: bool,
    disabled: bool,
    close_on_select: bool,
    on_change: Option<Callback<bool>>,
}

impl MenuCheckbox {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            shortcut: None,
            checked: None,
            default_checked: false,
            disabled: false,
            close_on_select: false,
            on_change: None,
        }
    }

    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn default_checked(mut self, checked: bool) -> Self {
        self.default_checked = checked;
        self
    }

    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

pub struct MenuRadioGroup {
    key: Key,
    value: Option<Key>,
    default_value: Option<Key>,
    items: Vec<(Key, SharedString, bool)>,
    close_on_select: bool,
    on_change: Option<Callback<Key>>,
}

impl MenuRadioGroup {
    pub fn new(key: impl Into<Key>) -> Self {
        Self {
            key: key.into(),
            value: None,
            default_value: None,
            items: Vec::new(),
            close_on_select: false,
            on_change: None,
        }
    }

    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }

    pub fn value(mut self, value: impl Into<Key>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn default_value(mut self, value: impl Into<Key>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    pub fn item(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.items.push((key.into(), label.into(), false));
        self
    }

    pub fn disabled_item(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.items.push((key.into(), label.into(), true));
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

pub struct MenuSubmenu {
    key: Key,
    label: SharedString,
    disabled: bool,
    build: Option<MenuBuild>,
}

impl MenuSubmenu {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
            build: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn menu(mut self, f: impl Fn(Menu, &mut Window, &mut App) -> Menu + 'static) -> Self {
        self.build = Some(Rc::new(f));
        self
    }
}

enum Entry {
    Item(MenuItem),
    Checkbox(MenuCheckbox),
    Radio(MenuRadioGroup),
    Separator,
    Label(SharedString),
    Submenu(MenuSubmenu),
}

#[derive(Default)]
pub struct Menu {
    entries: Vec<Entry>,
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    pub fn checkbox(mut self, item: MenuCheckbox) -> Self {
        self.entries.push(Entry::Checkbox(item));
        self
    }

    pub fn radio_group(mut self, group: MenuRadioGroup) -> Self {
        self.entries.push(Entry::Radio(group));
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    pub fn label(mut self, text: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Label(text.into()));
        self
    }

    pub fn submenu(mut self, submenu: MenuSubmenu) -> Self {
        self.entries.push(Entry::Submenu(submenu));
        self
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Default)]
pub struct MenuValues {
    checks: HashMap<Key, bool>,
    radios: HashMap<Key, Key>,
}

impl MenuValues {
    pub fn checked(&self, key: &Key) -> Option<bool> {
        self.checks.get(key).copied()
    }

    pub fn radio(&self, group: &Key) -> Option<&Key> {
        self.radios.get(group)
    }
}

#[derive(Clone)]
enum Act {
    Select(Option<Callback<Key>>),
    Check {
        next: bool,
        controlled: bool,
        on_change: Option<Callback<bool>>,
    },
    Radio {
        group: Key,
        controlled: bool,
        on_change: Option<Callback<Key>>,
    },
    Open(MenuBuild),
    None,
}

#[derive(Clone)]
struct Row {
    meta: ItemMeta,
    shortcut: Option<SharedString>,
    destructive: bool,
    checked: Option<bool>,
    radio: bool,
    closes: bool,
    act: Act,
}

impl Row {
    fn plain(key: Key, kind: ItemKind, text: SharedString) -> Self {
        Self {
            meta: ItemMeta::new(key, text).kind(kind),
            shortcut: None,
            destructive: false,
            checked: None,
            radio: false,
            closes: false,
            act: Act::None,
        }
    }

    fn role(&self) -> Role {
        match (&self.act, self.radio) {
            (_, true) => Role::MenuItemRadio,
            (Act::Check { .. }, _) => Role::MenuItemCheckBox,
            _ => Role::MenuItem,
        }
    }

    fn submenu(&self) -> Option<&MenuBuild> {
        match &self.act {
            Act::Open(build) => Some(build),
            _ => None,
        }
    }
}

fn rows(menu: Menu, values: &MenuValues) -> Vec<Row> {
    let mut rows = Vec::with_capacity(menu.entries.len());
    for (ix, entry) in menu.entries.into_iter().enumerate() {
        match entry {
            Entry::Item(item) => rows.push(Row {
                meta: ItemMeta::new(item.key, item.label).disabled(item.disabled),
                shortcut: item.shortcut,
                destructive: item.destructive,
                checked: None,
                radio: false,
                closes: item.close_on_select,
                act: Act::Select(item.on_select),
            }),
            Entry::Checkbox(item) => {
                let checked = (item.checked)
                    .or_else(|| values.checked(&item.key))
                    .unwrap_or(item.default_checked);
                rows.push(Row {
                    meta: ItemMeta::new(item.key, item.label).disabled(item.disabled),
                    shortcut: item.shortcut,
                    destructive: false,
                    checked: Some(checked),
                    radio: false,
                    closes: item.close_on_select,
                    act: Act::Check {
                        next: !checked,
                        controlled: item.checked.is_some(),
                        on_change: item.on_change,
                    },
                });
            }
            Entry::Radio(group) => {
                let value = (group.value.clone())
                    .or_else(|| values.radio(&group.key).cloned())
                    .or(group.default_value.clone());
                for (key, label, disabled) in group.items {
                    rows.push(Row {
                        checked: Some(value.as_ref() == Some(&key)),
                        meta: ItemMeta::new(key, label).disabled(disabled),
                        shortcut: None,
                        destructive: false,
                        radio: true,
                        closes: group.close_on_select,
                        act: Act::Radio {
                            group: group.key.clone(),
                            controlled: group.value.is_some(),
                            on_change: group.on_change.clone(),
                        },
                    });
                }
            }
            Entry::Separator => rows.push(Row::plain(
                SharedString::from(format!("wp-separator-{ix}")),
                ItemKind::Separator,
                SharedString::default(),
            )),
            Entry::Label(text) => rows.push(Row::plain(
                SharedString::from(format!("wp-label-{ix}")),
                ItemKind::Group,
                text,
            )),
            Entry::Submenu(sub) => rows.push(Row {
                meta: ItemMeta::new(sub.key, sub.label)
                    .disabled(sub.disabled || sub.build.is_none()),
                shortcut: None,
                destructive: false,
                checked: None,
                radio: false,
                closes: false,
                act: sub.build.map_or(Act::None, Act::Open),
            }),
        }
    }
    rows
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    None,
    First,
    Last,
}

struct SubSlot {
    anchor: AnchorHandle,
    surface: AnchorHandle,
    child_open: Rc<Cell<bool>>,
    hovering: Entity<Hovering>,
    focus: FocusHandle,
    _watch: Subscription,
}

pub struct MenuLevel {
    highlight: Highlight,
    typeahead: TypeAhead,
    sub: Option<(Key, By)>,
    slots: HashMap<Key, SubSlot>,
    started: bool,
    rest: Option<(Key, Point<Pixels>)>,
}

impl MenuLevel {
    fn new() -> Self {
        Self {
            highlight: Highlight::new(),
            typeahead: TypeAhead::default(),
            sub: None,
            slots: HashMap::new(),
            started: false,
            rest: None,
        }
    }

    pub fn highlighted(&self) -> Option<&Key> {
        self.highlight.active()
    }

    pub fn open_submenu(&self) -> Option<&Key> {
        self.sub.as_ref().map(|(key, _)| key)
    }

    fn slot(
        &mut self,
        key: &Key,
        cx: &mut Context<Self>,
    ) -> (
        AnchorHandle,
        AnchorHandle,
        Rc<Cell<bool>>,
        Entity<Hovering>,
        FocusHandle,
    ) {
        let slot = self.slots.entry(key.clone()).or_insert_with(|| {
            let anchor = AnchorHandle::new();
            let surface = AnchorHandle::new();
            let child_open = Rc::new(Cell::new(false));
            let held = child_open.clone();
            let hovering = cx.new(|_| {
                Hovering::new(Intent::new(SUBMENU_OPEN))
                    .corridor(surface.clone(), CORRIDOR)
                    .also_inside(anchor.clone())
                    .keep_open_while(move |_| held.get())
            });
            let watch = cx.observe(&hovering, |_, _, cx| cx.notify());
            SubSlot {
                anchor,
                surface,
                child_open,
                hovering,
                focus: cx.focus_handle(),
                _watch: watch,
            }
        });
        (
            slot.anchor.clone(),
            slot.surface.clone(),
            slot.child_open.clone(),
            slot.hovering.clone(),
            slot.focus.clone(),
        )
    }

    fn corridor_held(&self, cx: &App) -> bool {
        let Some((key, _)) = &self.sub else {
            return false;
        };
        (self.slots.get(key)).is_some_and(|slot| slot.hovering.read(cx).is_closing())
    }
}

#[derive(Clone)]
pub struct Parent {
    state: Entity<MenuLevel>,
    key: Key,
}

#[derive(Clone)]
pub struct Level {
    pub id: ElementId,
    pub focus: FocusHandle,
    pub chain: Closer,
    pub chain_open: Rc<Cell<bool>>,
    pub values: Entity<MenuValues>,
    pub styling: Rc<MenuStyling>,
    pub start: Start,
    pub depth: usize,
    pub surface: AnchorHandle,
    pub parent: Option<Parent>,
    pub edge: Option<EdgeFn>,
    parent_child_open: Option<Rc<Cell<bool>>>,
    ancestors: Vec<(Entity<Hovering>, OnHoverChange)>,
}

pub fn level_state(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<MenuLevel> {
    keyed(id, "menu-level", window, cx, |_, _| MenuLevel::new())
}

struct Ctx {
    level: Level,
    state: Entity<MenuLevel>,
    rows: Rc<Vec<Row>>,
    metas: Rc<Vec<ItemMeta>>,
}

impl Ctx {
    fn index(&self, cx: &App) -> Option<usize> {
        let state = self.state.read(cx);
        let key = state.highlight.active()?;
        self.metas.iter().position(|meta| &meta.key == key)
    }

    fn highlight(&self, ix: Option<usize>, cx: &mut App) {
        let Some(ix) = ix else {
            return;
        };
        let key = self.metas[ix].key.clone();
        self.state.update(cx, |state, cx| {
            state.highlight.keyboard(&key);
            if state.sub.as_ref().is_some_and(|(open, _)| *open != key) {
                state.sub = None;
            }
            cx.notify();
        });
    }

    fn step(&self, key: NavKey, cx: &mut App) {
        let at = self.index(cx);
        let ix = CollectionNav::default().step(key, at, &*self.metas);
        self.highlight(ix, cx);
    }

    fn open_sub(&self, key: &Key, by: By, cx: &mut App) {
        let key = key.clone();
        self.state.update(cx, |state, cx| {
            state.highlight.keyboard(&key);
            state.sub = Some((key, by));
            cx.notify();
        });
    }

    fn activate(&self, ix: usize, by: By, window: &mut Window, cx: &mut App) {
        let row = &self.rows[ix];
        if !row.meta.navigable() {
            return;
        }
        let key = row.meta.key.clone();
        match row.act.clone() {
            Act::Select(on_select) => {
                if let Some(on_select) = on_select {
                    on_select(&key, window, cx);
                }
            }
            Act::Check {
                next,
                controlled,
                on_change,
            } => {
                if !controlled {
                    let stored = key.clone();
                    self.level.values.update(cx, |values, cx| {
                        values.checks.insert(stored, next);
                        cx.notify();
                    });
                }
                if let Some(on_change) = on_change {
                    on_change(&next, window, cx);
                }
            }
            Act::Radio { .. } if row.checked == Some(true) => {}
            Act::Radio {
                group,
                controlled,
                on_change,
            } => {
                if !controlled {
                    let stored = key.clone();
                    self.level.values.update(cx, |values, cx| {
                        values.radios.insert(group, stored);
                        cx.notify();
                    });
                }
                if let Some(on_change) = on_change {
                    on_change(&key, window, cx);
                }
            }
            Act::Open(_) => {
                self.open_sub(&key, by, cx);
                return;
            }
            Act::None => return,
        }
        if row.closes {
            self.level
                .chain
                .close(Close::new(Why::Chosen, by), window, cx);
        }
    }

    fn right(&self, window: &mut Window, cx: &mut App) {
        let Some(ix) = self.index(cx) else {
            if let Some(edge) = self.level.edge.clone() {
                edge(true, window, cx);
            }
            return;
        };
        let row = &self.rows[ix];
        if row.submenu().is_some() && row.meta.navigable() {
            self.open_sub(&row.meta.key, By::Keyboard, cx);
        } else if let Some(edge) = self.level.edge.clone() {
            edge(true, window, cx);
        }
    }

    fn left(&self, window: &mut Window, cx: &mut App) {
        match (&self.level.parent, self.level.edge.clone()) {
            (Some(parent), _) => {
                let key = parent.key.clone();
                parent.state.update(cx, |state, cx| {
                    state.highlight.keyboard(&key);
                    if state.sub.as_ref().is_some_and(|(open, _)| *open == key) {
                        state.sub = None;
                    }
                    cx.notify();
                });
            }
            (None, Some(edge)) => edge(false, window, cx),
            (None, None) => {}
        }
    }

    fn space(&self, window: &mut Window, cx: &mut App) {
        let (at, time) = (self.index(cx), now(cx));
        let found = self.state.update(cx, |state, _| {
            if !state.typeahead.typing(time) {
                return None;
            }
            let found = state.typeahead.find(" ", time, at, &*self.metas);
            if found.is_none() {
                state.typeahead.reset();
            }
            found
        });
        match (found, at) {
            (Some(ix), _) => self.highlight(Some(ix), cx),
            (None, Some(ix)) => self.activate(ix, By::Keyboard, window, cx),
            (None, None) => {}
        }
    }

    fn typed(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        let modifiers = stroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt || modifiers.function {
            return;
        }
        let Some(typed) = stroke.key_char.as_deref() else {
            return;
        };
        if typed.trim().is_empty() {
            return;
        }
        let (at, time) = (self.index(cx), now(cx));
        let found = self.state.update(cx, |state, _| {
            state.typeahead.find(typed, time, at, &*self.metas)
        });
        if found.is_some() {
            self.highlight(found, cx);
            window.prevent_default();
            cx.stop_propagation();
        }
    }

    fn pointer(&self, ix: usize, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let row = &self.rows[ix];
        if !row.meta.navigable() {
            return;
        }
        let key = row.meta.key.clone();
        if self.state.read(cx).corridor_held(cx) {
            self.state
                .update(cx, |state, _| state.rest = Some((key, at)));
            return;
        }
        let is_sub = row.submenu().is_some();
        let changed = self.state.update(cx, |state, cx| {
            state.rest = None;
            let changed = state.highlight.pointer_moved(&key, at);
            let leave = !is_sub && state.sub.as_ref().is_some_and(|(open, _)| *open != key);
            if leave {
                state.sub = None;
            }
            if changed || leave {
                cx.notify();
            }
            changed
        });
        if changed && self.level.chain_open.get() && !self.level.focus.is_focused(window) {
            let active = self.level.parent.as_ref().is_none_or(|parent| {
                parent
                    .state
                    .read(cx)
                    .sub
                    .as_ref()
                    .is_some_and(|(open, _)| *open == parent.key)
            });
            if active {
                window.focus(&self.level.focus, cx);
            }
        }
    }

    fn pointer_left(&self, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.rest = None;
            if state.sub.is_none() && state.highlight.pointer_left() {
                cx.notify();
            }
        });
    }
}

pub fn render_level(menu: Menu, level: Level, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = level_state(&level.id, window, cx);
    if let Some(child_open) = &level.parent_child_open {
        child_open.set(state.read(cx).sub.is_some());
    }
    let rows = rows(menu, level.values.read(cx));
    let metas: Rc<Vec<ItemMeta>> = Rc::new(rows.iter().map(|row| row.meta.clone()).collect());
    let ctx = Rc::new(Ctx {
        level: level.clone(),
        state: state.clone(),
        rows: Rc::new(rows),
        metas,
    });
    if !state.read(cx).started {
        let ix = match level.start {
            Start::None => None,
            Start::First => CollectionNav::default().step(NavKey::First, None, &*ctx.metas),
            Start::Last => CollectionNav::default().step(NavKey::Last, None, &*ctx.metas),
        };
        state.update(cx, |state, _| {
            state.started = true;
            if let Some(ix) = ix {
                state.highlight.keyboard(&ctx.metas[ix].key);
            }
        });
    }
    let mut subs = Vec::new();
    let mut children = Vec::with_capacity(ctx.rows.len());
    for ix in 0..ctx.rows.len() {
        let (row, sub) = render_row(&ctx, ix, window, cx);
        children.push(row);
        subs.extend(sub);
    }
    let (down, up, first, last) = (ctx.clone(), ctx.clone(), ctx.clone(), ctx.clone());
    let (page_up, page_down, space) = (ctx.clone(), ctx.clone(), ctx.clone());
    let (go, right, left, typed, out) = (
        ctx.clone(),
        ctx.clone(),
        ctx.clone(),
        ctx.clone(),
        ctx.clone(),
    );
    let level_el = node(level.id.clone(), Role::Menu)
        .track_focus(&level.focus)
        .key_context(WP_MENU)
        .flex()
        .flex_col()
        .child(level.surface.track())
        .on_action(move |_: &MoveDown, _, cx| down.step(NavKey::Next, cx))
        .on_action(move |_: &MoveUp, _, cx| up.step(NavKey::Prev, cx))
        .on_action(move |_: &MoveFirst, _, cx| first.step(NavKey::First, cx))
        .on_action(move |_: &MoveLast, _, cx| last.step(NavKey::Last, cx))
        .on_action(move |_: &PageUp, _, cx| page_up.step(NavKey::First, cx))
        .on_action(move |_: &PageDown, _, cx| page_down.step(NavKey::Last, cx))
        .on_action(move |_: &TypeSpace, window, cx| space.space(window, cx))
        .on_action(move |_: &Activate, window, cx| {
            if let Some(ix) = go.index(cx) {
                go.activate(ix, By::Keyboard, window, cx);
            }
        })
        .on_action(move |_: &MoveRight, window, cx| right.right(window, cx))
        .on_action(move |_: &MoveLeft, window, cx| left.left(window, cx))
        .on_key_down(move |event, window, cx| typed.typed(event, window, cx))
        .on_hover(move |inside, _, cx| {
            if !inside {
                out.pointer_left(cx);
            }
        })
        .children(children)
        .children(subs);
    div()
        .key_context(WP_LIST)
        .flex()
        .flex_col()
        .child(level_el)
        .into_any_element()
}

fn render_row(
    ctx: &Rc<Ctx>,
    ix: usize,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, Option<AnyElement>) {
    let row = &ctx.rows[ix];
    let level = &ctx.level;
    let styling = &level.styling;
    let id = item_id(&level.id, row.meta.key.clone());
    let base = MenuSnapshot {
        open: true,
        depth: level.depth,
        ..MenuSnapshot::default()
    };
    match row.meta.kind {
        ItemKind::Separator => {
            let el = div().id(id);
            let el = styling.part(MenuPart::Separator, el, &base, themed_separator, window, cx);
            return (el.into_any_element(), None);
        }
        ItemKind::Group => {
            let el = div().id(id).child(row.meta.text.clone());
            let el = styling.part(MenuPart::Label, el, &base, themed_label, window, cx);
            return (el.into_any_element(), None);
        }
        ItemKind::Item => {}
    }
    let state = ctx.state.read(cx);
    let highlighted = state.highlight.is_active(&row.meta.key);
    let expanded = state
        .sub
        .as_ref()
        .is_some_and(|(key, _)| *key == row.meta.key);
    let sub_by = state.sub.as_ref().map(|(_, by)| *by);
    let snap = MenuSnapshot {
        highlighted,
        disabled: row.meta.disabled,
        destructive: row.destructive,
        checked: row.checked,
        radio: row.radio,
        expanded,
        ..base
    };
    let indicator = row.checked.map(|checked| {
        let mark = match (checked, row.radio) {
            (true, true) => "●",
            (true, false) => "✓",
            (false, _) => "",
        };
        let el = div().id(item_id(&id, "indicator")).child(mark);
        styling.part(MenuPart::Indicator, el, &snap, themed_indicator, window, cx)
    });
    let keys = row.shortcut.as_ref().map(|keys| {
        let el = div()
            .id(item_id(&id, "shortcut"))
            .child(shortcut_text(keys));
        styling.part(MenuPart::Shortcut, el, &snap, themed_shortcut, window, cx)
    });
    let arrow = row.submenu().map(|_| {
        let el = div().id(item_id(&id, "arrow")).child("›");
        styling.part(MenuPart::SubmenuArrow, el, &snap, themed_arrow, window, cx)
    });
    let mut el = node(id.clone(), row.role())
        .flex()
        .items_center()
        .children(indicator)
        .child(div().flex_1().child(row.meta.text.clone()))
        .children(keys)
        .children(arrow)
        .when(highlighted, |el| el.aria_active_descendant())
        .when_some(row.checked, |el, on| el.aria_toggled(toggled(Some(on))))
        .when_some(row.shortcut.as_ref(), |el, keys| {
            el.aria_keyshortcuts(aria_shortcut(keys))
        });
    if !row.meta.disabled {
        let (moved, pressed) = (ctx.clone(), ctx.clone());
        el = el
            .on_mouse_move(move |event, window, cx| {
                let (moved, at) = (moved.clone(), event.position);
                window.defer(cx, move |window, cx| moved.pointer(ix, at, window, cx));
            })
            .on_click(move |click: &ClickEvent, window, cx| {
                pressed.activate(ix, By::of(click), window, cx)
            });
    }
    let mut sub = None;
    if let Some(build) = row.submenu().filter(|_| !row.meta.disabled) {
        let key = row.meta.key.clone();
        let (anchor, surface_anchor, child_open, hovering, focus) =
            ctx.state.update(cx, |state, cx| state.slot(&key, cx));
        if !expanded {
            child_open.set(false);
        }
        el = el.aria_expanded(expanded).child(anchor.track());
        let on_change = hover_change(&ctx.state, &key);
        el = hoverable(el, &hovering, on_change.clone());
        sub = Some(render_submenu(
            ctx,
            SubParts {
                id: id.clone(),
                key,
                build: build.clone(),
                anchor,
                surface: surface_anchor,
                child_open,
                hovering,
                focus,
                on_change,
                open: expanded && level.chain_open.get(),
                by: sub_by.unwrap_or(By::Pointer),
            },
        ));
    }
    let el = styling.part(MenuPart::Item, el, &snap, themed_item, window, cx);
    (el.into_any_element(), sub)
}

fn hover_change(state: &Entity<MenuLevel>, key: &Key) -> OnHoverChange {
    let (state, key) = (state.clone(), key.clone());
    Rc::new(move |open, _, cx| {
        let key = key.clone();
        state.update(cx, |state, cx| {
            match (*open, &state.sub) {
                (true, Some((current, _))) if *current == key => return,
                (true, _) => {
                    state.highlight.keyboard(&key);
                    state.sub = Some((key, By::Pointer));
                }
                (false, Some((current, By::Pointer))) if *current == key => {
                    state.sub = None;
                    if let Some((rest, at)) = state.rest.take() {
                        state.highlight.pointer_moved(&rest, at);
                    }
                }
                (false, _) => return,
            }
            cx.notify();
        });
    })
}

struct SubParts {
    id: ElementId,
    key: Key,
    build: MenuBuild,
    anchor: AnchorHandle,
    surface: AnchorHandle,
    child_open: Rc<Cell<bool>>,
    hovering: Entity<Hovering>,
    focus: FocusHandle,
    on_change: OnHoverChange,
    open: bool,
    by: By,
}

fn render_submenu(ctx: &Rc<Ctx>, parts: SubParts) -> AnyElement {
    let level = &ctx.level;
    let keyboard = parts.by == By::Keyboard;
    let mut ancestors = level.ancestors.clone();
    ancestors.push((parts.hovering.clone(), parts.on_change.clone()));
    let surface_ancestors = level.ancestors.clone();
    let sub_level = Level {
        id: item_id(&parts.id, "menu"),
        focus: parts.focus.clone(),
        chain: level.chain.clone(),
        chain_open: level.chain_open.clone(),
        values: level.values.clone(),
        styling: level.styling.clone(),
        start: match keyboard {
            true => Start::First,
            false => Start::None,
        },
        depth: level.depth + 1,
        surface: parts.surface.clone(),
        parent: Some(Parent {
            state: ctx.state.clone(),
            key: parts.key.clone(),
        }),
        edge: None,
        parent_child_open: Some(parts.child_open.clone()),
        ancestors,
    };
    let (closed, closed_key, clear_child) = (
        ctx.state.clone(),
        parts.key.clone(),
        parts.child_open.clone(),
    );
    let (chain_open, parent_focus) = (level.chain_open.clone(), level.focus.clone());
    let (hovering, on_change, styling) = (parts.hovering, parts.on_change, level.styling.clone());
    let build = parts.build;
    let depth = level.depth + 1;
    Popup::new(item_id(&parts.id, "submenu"))
        .open(parts.open)
        .anchor(AnchorSource::Element(parts.anchor))
        .options(PopperOptions {
            placement: Placement::RIGHT_START,
            side_offset: px(2.),
            align_offset: px(-5.),
            ..PopperOptions::default()
        })
        .role(Role::Group)
        .dismiss_on(DismissOn {
            focus_outside: false,
            ..DismissOn::MENU
        })
        .focus(match keyboard {
            true => FocusPolicy::Take,
            false => FocusPolicy::Stay,
        })
        .initial_focus(&parts.focus)
        .also_inside(level.surface.clone())
        .return_focus(move |window, cx| {
            if chain_open.get() {
                window.focus(&parent_focus, cx);
            }
        })
        .on_close(move |_, _, cx| {
            clear_child.set(false);
            let key = closed_key.clone();
            closed.update(cx, |state, cx| {
                if state.sub.as_ref().is_some_and(|(open, _)| *open == key) {
                    state.sub = None;
                    cx.notify();
                }
            });
        })
        .surface(move |el, window, cx| {
            let el = hoverable_with_ancestors(
                el,
                &hovering,
                on_change.clone(),
                surface_ancestors.clone(),
            );
            let snap = MenuSnapshot {
                open: true,
                depth,
                ..MenuSnapshot::default()
            };
            styling.root(el, &snap, themed_surface, window, cx)
        })
        .content(move |_, window, cx| {
            let menu = build(Menu::new(), window, cx);
            render_level(menu, sub_level.clone(), window, cx)
        })
        .into_any_element()
}

pub fn root_level(
    id: ElementId,
    ocx: &OverlayCx,
    root: &MenuRoot,
    start: Start,
    edge: Option<EdgeFn>,
) -> Level {
    Level {
        id,
        focus: root.focus.clone(),
        chain: ocx.close.clone(),
        chain_open: root.chain_open.clone(),
        values: root.values.clone(),
        styling: root.styling.clone(),
        start,
        depth: 0,
        surface: root.surface.clone(),
        parent: None,
        edge,
        parent_child_open: None,
        ancestors: Vec::new(),
    }
}

#[derive(Clone)]
pub struct MenuRoot {
    pub focus: FocusHandle,
    pub chain_open: Rc<Cell<bool>>,
    pub values: Entity<MenuValues>,
    pub surface: AnchorHandle,
    pub styling: Rc<MenuStyling>,
}

struct RootSlots {
    focus: FocusHandle,
    chain_open: Rc<Cell<bool>>,
    values: Entity<MenuValues>,
    surface: AnchorHandle,
}

impl MenuRoot {
    pub fn of(
        id: &ElementId,
        open: bool,
        styling: MenuStyling,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let slots = keyed(id, "menu-root", window, cx, |_, cx| RootSlots {
            focus: cx.focus_handle(),
            chain_open: Rc::new(Cell::new(false)),
            values: cx.new(|_| MenuValues::default()),
            surface: AnchorHandle::new(),
        });
        let slots = slots.read(cx);
        slots.chain_open.set(open);
        Self {
            focus: slots.focus.clone(),
            chain_open: slots.chain_open.clone(),
            values: slots.values.clone(),
            surface: slots.surface.clone(),
            styling: Rc::new(styling),
        }
    }

    pub fn values(&self) -> &Entity<MenuValues> {
        &self.values
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn surface(&self, window: &mut Window, cx: &mut App, el: Stateful<Div>) -> Stateful<Div> {
        let snap = MenuSnapshot {
            open: true,
            ..MenuSnapshot::default()
        };
        self.styling.root(el, &snap, themed_surface, window, cx)
    }
}

pub fn themed_surface(el: Stateful<Div>, _: &MenuSnapshot, theme: &Theme) -> Stateful<Div> {
    surface(el, theme)
        .min_w(theme.size.popup_min_width)
        .p(theme.space.xs)
}

fn themed_item(el: Stateful<Div>, snap: &MenuSnapshot, theme: &Theme) -> Stateful<Div> {
    let text = match (snap.disabled, snap.destructive) {
        (true, _) => theme.color.text_disabled,
        (false, true) => theme.color.danger,
        (false, false) => theme.color.text,
    };
    el.h(theme.size.item)
        .px(theme.space.md)
        .gap(theme.space.md)
        .rounded(theme.radius.md)
        .text_color(text)
        .when(snap.highlighted || snap.expanded, |el| {
            el.bg(match snap.destructive {
                true => theme.color.danger.opacity(0.12),
                false => theme.color.accent_soft,
            })
        })
        .when(!snap.disabled, |el| el.cursor_pointer())
}

fn themed_indicator(el: Stateful<Div>, _: &MenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.w(theme.size.icon).flex().justify_center()
}

fn themed_shortcut(el: Stateful<Div>, _: &MenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.ml(theme.space.lg)
        .text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
}

fn themed_arrow(el: Stateful<Div>, _: &MenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.ml(theme.space.md).text_color(theme.color.text_muted)
}

fn themed_separator(el: Stateful<Div>, _: &MenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.h(theme.size.hairline)
        .my(theme.space.xs)
        .mx(theme.space.xs)
        .bg(theme.color.border)
}

fn themed_label(el: Stateful<Div>, _: &MenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.px(theme.space.md)
        .py(theme.space.xs)
        .text_size(theme.text.xs)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text_muted)
}
