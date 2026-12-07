use std::collections::BTreeSet;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Context, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div,
};

use crate::collections::support::{Slice, Subset, part, typed};
use crate::collections::{CollapseDeep, ExpandDeep, Space};
use crate::foundation::a11y::node;
use crate::foundation::actions::{
    Activate, Collapse, Expand, ExtendDown, ExtendFirst, ExtendLast, ExtendUp, MoveDown, MoveFirst,
    MoveLast, MoveUp, PageDown, PageUp, SelectAll, WP_LIST, WP_TREE,
};
use crate::foundation::bind::Callback;
use crate::foundation::bind::keyed;
use crate::foundation::collection::{
    Collection, CollectionNav, ItemMeta, Key, NavKey, TreeMove, has_children, parent_of,
    visible_rows,
};
use crate::foundation::highlight::Highlight;
use crate::foundation::modality::focus_ring;
use crate::foundation::motion;
use crate::foundation::selection::{SelectionMode, SelectionModel};
use crate::foundation::styling::item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::foundation::typeahead::TypeAhead;
use crate::impl_primitive;

pub type RenderTreeItem =
    Rc<dyn Fn(&ItemMeta, &TreeItemSnapshot, &mut Window, &mut App) -> AnyElement>;

pub struct TreeState {
    focus: FocusHandle,
    expanded: BTreeSet<Key>,
    model: SelectionModel,
    highlight: Highlight,
    typeahead: TypeAhead,
    scroll: ScrollHandle,
}

impl TreeState {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            expanded: BTreeSet::new(),
            model: SelectionModel::new(SelectionMode::Single),
            highlight: Highlight::new(),
            typeahead: TypeAhead::default(),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn is_expanded(&self, key: &Key) -> bool {
        self.expanded.contains(key)
    }

    pub fn expanded(&self) -> impl Iterator<Item = &Key> {
        self.expanded.iter()
    }

    pub fn set_expanded(&mut self, keys: impl IntoIterator<Item = Key>, cx: &mut Context<Self>) {
        self.expanded = keys.into_iter().collect();
        cx.notify();
    }

    pub fn expand(&mut self, key: &Key, cx: &mut Context<Self>) -> bool {
        let changed = self.expanded.insert(key.clone());
        if changed {
            cx.notify();
        }
        changed
    }

    pub fn collapse(&mut self, key: &Key, cx: &mut Context<Self>) -> bool {
        let changed = self.expanded.remove(key);
        if changed {
            cx.notify();
        }
        changed
    }

    pub fn toggle(&mut self, key: &Key, cx: &mut Context<Self>) {
        if !self.collapse(key, cx) {
            self.expand(key, cx);
        }
    }

    pub fn selected(&self) -> impl Iterator<Item = &Key> {
        self.model.selected()
    }

    pub fn is_selected(&self, key: &Key) -> bool {
        self.model.is_selected(key)
    }

    pub fn set_selected(&mut self, keys: impl IntoIterator<Item = Key>, cx: &mut Context<Self>) {
        self.model.set(keys);
        cx.notify();
    }

    pub fn active(&self) -> Option<&Key> {
        self.highlight.active()
    }

    pub fn set_active(&mut self, key: &Key, cx: &mut Context<Self>) {
        self.highlight.keyboard(key);
        cx.notify();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreePart {
    Item,
    Chevron,
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TreeSnapshot {
    pub disabled: bool,
    pub focused: bool,
    pub mode: SelectionMode,
    pub active: Option<Key>,
    pub visible: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TreeItemSnapshot {
    pub key: Key,
    pub level: u16,
    pub expanded: Option<bool>,
    pub active: bool,
    pub selected: bool,
    pub disabled: bool,
    pub focused: bool,
}

#[derive(IntoElement)]
pub struct Tree {
    id: ElementId,
    state: Option<Entity<TreeState>>,
    items: Rc<[ItemMeta]>,
    mode: SelectionMode,
    default_expanded: Vec<Key>,
    on_activate: Option<Callback<Key>>,
    on_expanded_change: Option<Callback<[Key]>>,
    on_selection_change: Option<Callback<[Key]>>,
    render_item: Option<RenderTreeItem>,
    disabled: bool,
    expand_on_press: bool,
    label: Option<SharedString>,
    indent: Option<Pixels>,
    styling: Styling<TreeSnapshot, TreePart>,
}

impl_primitive!(Tree {
    snapshot: TreeSnapshot,
    part: TreePart
});

impl Tree {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: None,
            items: Rc::from(Vec::new()),
            mode: SelectionMode::Single,
            default_expanded: Vec::new(),
            on_activate: None,
            on_expanded_change: None,
            on_selection_change: None,
            render_item: None,
            disabled: false,
            expand_on_press: true,
            label: None,
            indent: None,
            styling: Styling::new(),
        }
    }

    pub fn state(mut self, state: &Entity<TreeState>) -> Self {
        self.state = Some(state.clone());
        self
    }

    pub fn items(mut self, items: impl Into<Rc<[ItemMeta]>>) -> Self {
        self.items = items.into();
        self
    }

    pub fn selection(mut self, mode: SelectionMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn default_expanded(mut self, keys: impl IntoIterator<Item = impl Into<Key>>) -> Self {
        self.default_expanded = keys.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_activate(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }

    pub fn on_expanded_change(
        mut self,
        f: impl Fn(&[Key], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_expanded_change = Some(Rc::new(f));
        self
    }

    pub fn on_selection_change(
        mut self,
        f: impl Fn(&[Key], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(f));
        self
    }

    pub fn render_item(
        mut self,
        f: impl Fn(&ItemMeta, &TreeItemSnapshot, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(f));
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

    pub fn expand_on_press(mut self, expand: bool) -> Self {
        self.expand_on_press = expand;
        self
    }

    pub fn indent(mut self, indent: Pixels) -> Self {
        self.indent = Some(indent);
        self
    }
}

#[derive(Clone)]
struct Ctl {
    state: Entity<TreeState>,
    items: Rc<[ItemMeta]>,
    focusable: Rc<[ItemMeta]>,
    rows: Rc<[usize]>,
    expand_on_press: bool,
    on_activate: Option<Callback<Key>>,
    on_expanded: Option<Callback<[Key]>>,
    on_selection: Option<Callback<[Key]>>,
}

impl Ctl {
    fn active_ix(&self, cx: &App) -> Option<usize> {
        let active = self.state.read(cx).highlight.active()?;
        self.items.index_of(active)
    }

    fn go(&self, ix: usize, extend: bool, window: &mut Window, cx: &mut App) {
        let key = self.items[ix].key.clone();
        let pos = self.rows.iter().position(|&row| row == ix);
        self.state.update(cx, |s, cx| {
            s.highlight.keyboard(&key);
            if let Some(pos) = pos {
                s.scroll.scroll_to_item(pos);
            }
            cx.notify();
        });
        if extend {
            self.commit(window, cx, |model, view| model.extend_to(&key, view));
        }
    }

    fn current_ix(&self, cx: &App) -> Option<usize> {
        self.active_ix(cx).or_else(|| {
            let state = self.state.read(cx);
            (self.rows.iter().copied())
                .find(|&ix| {
                    self.items[ix].navigable() && state.model.is_selected(&self.items[ix].key)
                })
                .or_else(|| self.rows.first().copied())
        })
    }

    fn walk(&self, to: NavKey, extend: bool, window: &mut Window, cx: &mut App) {
        let at = self.current_ix(cx);
        let found = {
            let state = self.state.read(cx);
            let open = |key: &Key| state.expanded.contains(key);
            CollectionNav::tree().tree_step(to, at, &Slice(&self.focusable), &open)
        };
        let up = |ix: usize| parent_of(&Slice(&self.items), ix);
        match found {
            Some(TreeMove::Focus(ix)) => self.go(ix, extend, window, cx),
            Some(TreeMove::Expand(ix)) if !self.items[ix].disabled => {
                self.set_open(&[ix], true, window, cx)
            }
            Some(TreeMove::Collapse(ix)) if !self.items[ix].disabled => {
                self.set_open(&[ix], false, window, cx)
            }
            Some(TreeMove::Collapse(ix)) => {
                if let Some(parent) = up(ix) {
                    self.go(parent, false, window, cx);
                }
            }
            _ => {}
        }
    }

    fn deep(&self, open: bool, window: &mut Window, cx: &mut App) {
        let Some(at) = self.active_ix(cx) else {
            return;
        };
        let view = Slice(&self.items);
        if self.items[at].disabled || !has_children(&view, at) {
            return;
        }
        let level = self.items[at].level;
        let branches: Vec<usize> = std::iter::once(at)
            .chain((at + 1..self.items.len()).take_while(|&ix| self.items[ix].level > level))
            .filter(|&ix| has_children(&view, ix) && !self.items[ix].disabled)
            .collect();
        self.set_open(&branches, open, window, cx);
    }

    fn toggle_all(&self, window: &mut Window, cx: &mut App) {
        self.commit(window, cx, |model, view| model.toggle_select_all(view));
    }

    fn press(&self, ix: usize, toggle: bool, range: bool, window: &mut Window, cx: &mut App) {
        let key = self.items[ix].key.clone();
        let focus = self.state.update(cx, |s, cx| {
            s.highlight.keyboard(&key);
            cx.notify();
            s.focus.clone()
        });
        window.focus(&focus, cx);
        if self.items[ix].disabled {
            return;
        }
        let multiple = self.state.read(cx).model.mode() == SelectionMode::Multiple;
        self.commit(window, cx, |model, view| {
            model.press(&key, toggle || multiple, range, view)
        });
        if range {
            return;
        }
        if self.expand_on_press && has_children(&Slice(&self.items), ix) {
            self.toggle(ix, window, cx);
        }
        if let Some(on_activate) = self.on_activate.clone() {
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
        let Some(ix) = self.current_ix(cx).filter(|&ix| !self.items[ix].disabled) else {
            return;
        };
        let key = self.items[ix].key.clone();
        self.go(ix, false, window, cx);
        self.commit(window, cx, |model, view| {
            model.press(&key, true, false, view)
        });
    }

    fn set_open(&self, ixs: &[usize], open: bool, window: &mut Window, cx: &mut App) {
        let keys: Vec<Key> = ixs.iter().map(|&ix| self.items[ix].key.clone()).collect();
        let changed = self.state.update(cx, |s, cx| {
            let mut changed = false;
            for key in &keys {
                changed |= match open {
                    true => s.expanded.insert(key.clone()),
                    false => s.expanded.remove(key),
                };
            }
            if changed {
                cx.notify();
            }
            changed.then(|| s.expanded.iter().cloned().collect::<Vec<_>>())
        });
        if let (Some(keys), Some(on_expanded)) = (changed, self.on_expanded.clone()) {
            on_expanded(&keys, window, cx);
        }
    }

    fn toggle(&self, ix: usize, window: &mut Window, cx: &mut App) {
        let open = self.state.read(cx).expanded.contains(&self.items[ix].key);
        self.set_open(&[ix], !open, window, cx);
    }

    fn expand_siblings(&self, window: &mut Window, cx: &mut App) {
        let Some(at) = self.active_ix(cx) else {
            return;
        };
        let (level, parent) = (self.items[at].level, parent_of(&Slice(&self.items), at));
        let siblings: Vec<usize> = (0..self.items.len())
            .filter(|&ix| {
                self.items[ix].level == level && parent_of(&Slice(&self.items), ix) == parent
            })
            .filter(|&ix| has_children(&Slice(&self.items), ix))
            .collect();
        self.set_open(&siblings, true, window, cx);
    }

    fn commit(
        &self,
        window: &mut Window,
        cx: &mut App,
        f: impl FnOnce(&mut SelectionModel, &Subset<'_>) -> bool,
    ) {
        let view = Subset {
            items: &self.items,
            rows: &self.rows,
        };
        let changed = self.state.update(cx, |s, cx| {
            let changed = f(&mut s.model, &view);
            cx.notify();
            changed.then(|| s.model.selected().cloned().collect::<Vec<_>>())
        });
        if let (Some(keys), Some(on_selection)) = (changed, self.on_selection.clone()) {
            on_selection(&keys, window, cx);
        }
    }

    fn type_ahead(&self, text: &str, window: &mut Window, cx: &mut App) -> bool {
        let now = motion::now(cx);
        let at = (self.current_ix(cx)).and_then(|ix| self.rows.iter().position(|&row| row == ix));
        let rows = self.rows.clone();
        let items = self.focusable.clone();
        let found = self.state.update(cx, |s, _| {
            let view = Subset {
                items: &items,
                rows: &rows,
            };
            s.typeahead.find(text, now, at, &view)
        });
        if let Some(pos) = found {
            self.go(self.rows[pos], false, window, cx);
        }
        found.is_some()
    }
}

fn wire(el: Stateful<Div>, ctl: &Ctl, focus: &FocusHandle) -> Stateful<Div> {
    let on = |to: NavKey, extend: bool| {
        let ctl = ctl.clone();
        move |window: &mut Window, cx: &mut App| ctl.walk(to, extend, window, cx)
    };
    let (up, down, first, last) = (
        on(NavKey::Prev, false),
        on(NavKey::Next, false),
        on(NavKey::First, false),
        on(NavKey::Last, false),
    );
    let (page_up, page_down, inward, outward) = (
        on(NavKey::PageUp, false),
        on(NavKey::PageDown, false),
        on(NavKey::Right, false),
        on(NavKey::Left, false),
    );
    let (grow_up, grow_down, grow_first, grow_last) = (
        on(NavKey::Prev, true),
        on(NavKey::Next, true),
        on(NavKey::First, true),
        on(NavKey::Last, true),
    );
    let (all, activate, typing) = (ctl.clone(), ctl.clone(), ctl.clone());
    let (space, deeper, shallower) = (ctl.clone(), ctl.clone(), ctl.clone());
    el.track_focus(focus)
        .key_context(format!("{WP_LIST} {WP_TREE}").as_str())
        .on_action(move |_: &MoveUp, window, cx| up(window, cx))
        .on_action(move |_: &MoveDown, window, cx| down(window, cx))
        .on_action(move |_: &MoveFirst, window, cx| first(window, cx))
        .on_action(move |_: &MoveLast, window, cx| last(window, cx))
        .on_action(move |_: &PageUp, window, cx| page_up(window, cx))
        .on_action(move |_: &PageDown, window, cx| page_down(window, cx))
        .on_action(move |_: &Expand, window, cx| inward(window, cx))
        .on_action(move |_: &Collapse, window, cx| outward(window, cx))
        .on_action(move |_: &ExtendUp, window, cx| grow_up(window, cx))
        .on_action(move |_: &ExtendDown, window, cx| grow_down(window, cx))
        .on_action(move |_: &ExtendFirst, window, cx| grow_first(window, cx))
        .on_action(move |_: &ExtendLast, window, cx| grow_last(window, cx))
        .on_action(move |_: &SelectAll, window, cx| all.toggle_all(window, cx))
        .on_action(move |_: &Activate, window, cx| {
            if let Some(ix) = activate.current_ix(cx) {
                activate.press(ix, false, false, window, cx);
            }
        })
        .on_action(move |_: &Space, window, cx| space.space(window, cx))
        .on_action(move |_: &ExpandDeep, window, cx| deeper.deep(true, window, cx))
        .on_action(move |_: &CollapseDeep, window, cx| shallower.deep(false, window, cx))
        .on_key_down(move |event, window, cx| {
            let Some(text) = typed(event) else {
                return;
            };
            if text == "*" {
                typing.expand_siblings(window, cx);
                cx.stop_propagation();
            } else if typing.type_ahead(text, window, cx) {
                cx.stop_propagation();
            }
        })
}

struct Rows {
    id: ElementId,
    ctl: Ctl,
    styling: Styling<TreeSnapshot, TreePart>,
    snap: TreeSnapshot,
    render_item: Option<RenderTreeItem>,
    indent: Option<Pixels>,
}

fn tree_row(rows: &Rows, ix: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let ctl = &rows.ctl;
    let item = &ctl.items[ix];
    let id = item_id(&rows.id, &item.key);
    let state = ctl.state.read(cx);
    let parent = has_children(&Slice(&ctl.items), ix);
    let shown = TreeItemSnapshot {
        key: item.key.clone(),
        level: item.level,
        expanded: parent.then(|| state.expanded.contains(&item.key)),
        active: rows.snap.active.as_ref() == Some(&item.key),
        selected: state.model.is_selected(&item.key),
        disabled: item.disabled || rows.snap.disabled,
        focused: rows.snap.focused,
    };
    let theme = Theme::of(window, cx);
    let indent = rows.indent.unwrap_or(theme.space.lg) * item.level as f32;
    let base = node(id.clone(), Role::TreeItem)
        .aria_label(item.text.clone())
        .aria_level(item.level as usize + 1)
        .when_some(shown.expanded, |el, open| el.aria_expanded(open))
        .when(rows.snap.mode != SelectionMode::None, |el| {
            el.aria_selected(shown.selected)
        })
        .when(shown.active, |el| el.aria_active_descendant());
    let mut el = rows.styling.part(
        TreePart::Item,
        base,
        &rows.snap,
        |el, _, theme| themed_item(el, &shown, theme),
        window,
        cx,
    );
    el = el.pl(indent + theme.space.sm);
    if !rows.snap.disabled {
        let pressed = ctl.clone();
        el = el.on_click(move |click, window, cx| {
            let held = click.modifiers();
            pressed.press(ix, held.secondary(cx), held.shift, window, cx);
        });
    }
    if !shown.disabled {
        let moved = ctl.clone();
        let hovered = item.key.clone();
        el = el.on_mouse_move(move |event, _, cx| {
            let changed = (moved.state).update(cx, |s, _| {
                s.highlight.pointer_moved(&hovered, event.position)
            });
            if changed {
                moved.state.update(cx, |_, cx| cx.notify());
            }
        });
    }
    let chevron = rows
        .styling
        .part(
            TreePart::Chevron,
            part(part_id(&id, "chevron"), "Chevron"),
            &rows.snap,
            |el, _, theme| themed_chevron(el, &shown, theme),
            window,
            cx,
        )
        .when(parent && !shown.disabled, |el| {
            let toggled = ctl.clone();
            el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let key = toggled.items[ix].key.clone();
                    let focus = toggled.state.update(cx, |s, cx| {
                        s.highlight.keyboard(&key);
                        cx.notify();
                        s.focus.clone()
                    });
                    window.focus(&focus, cx);
                    toggled.toggle(ix, window, cx);
                })
        })
        .when_some(shown.expanded, |el, open| {
            el.child(if open { "▾" } else { "▸" })
        });
    let content = match &rows.render_item {
        Some(render) => render(item, &shown, window, cx),
        None => rows
            .styling
            .part(
                TreePart::Label,
                part(part_id(&id, "label"), "Label"),
                &rows.snap,
                |el, _, _| el.flex_1().overflow_hidden(),
                window,
                cx,
            )
            .child(item.text.clone())
            .into_any_element(),
    };
    el.child(chevron).child(content).into_any_element()
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = match self.state.clone() {
            Some(state) => state,
            None => {
                let expanded = self.default_expanded.clone();
                keyed(&self.id, "tree", window, cx, move |window, cx| {
                    let mut state = TreeState::new(window, cx);
                    state.expanded = expanded.into_iter().collect();
                    state
                })
            }
        };
        let (mode, items) = (self.mode, self.items.clone());
        let (focus, rows, active, scroll) = state.update(cx, |s, _| {
            if s.model.mode() != mode {
                let kept: Vec<Key> = s.model.selected().cloned().collect();
                s.model = SelectionModel::new(mode);
                if mode != SelectionMode::None {
                    s.model.set(kept.into_iter().take(match mode {
                        SelectionMode::Single => 1,
                        _ => usize::MAX,
                    }));
                }
            }
            let rows: Rc<[usize]> =
                visible_rows(&Slice(&items), &|key| s.expanded.contains(key)).into();
            let hidden = (s.highlight.active())
                .and_then(|key| items.index_of(key))
                .filter(|ix| !rows.contains(ix));
            if let Some(ix) = hidden {
                let up = std::iter::successors(parent_of(&Slice(&items), ix), |&up| {
                    parent_of(&Slice(&items), up)
                })
                .find(|up| rows.contains(up));
                match up {
                    Some(up) => s.highlight.keyboard(&items[up].key),
                    None => s.highlight.clear(),
                }
            }
            (
                s.focus.clone(),
                rows,
                s.highlight.active().cloned(),
                s.scroll.clone(),
            )
        });
        let focused = focus.is_focused(window);
        let active = match (active, focused && !self.disabled) {
            (None, true) => state.update(cx, |s, _| {
                let ix = (rows.iter().copied())
                    .find(|&ix| items[ix].navigable() && s.model.is_selected(&items[ix].key))
                    .or_else(|| rows.first().copied())?;
                s.highlight.keyboard(&items[ix].key);
                Some(items[ix].key.clone())
            }),
            (active, _) => active,
        };
        let snap = TreeSnapshot {
            disabled: self.disabled,
            focused,
            mode,
            active,
            visible: rows.len(),
        };
        let focusable: Rc<[ItemMeta]> = match items.iter().any(|item| item.disabled) {
            true => (items.iter())
                .map(|item| item.clone().disabled(false))
                .collect(),
            false => items.clone(),
        };
        let ctl = Ctl {
            state,
            items,
            focusable,
            rows: rows.clone(),
            expand_on_press: self.expand_on_press,
            on_activate: self.on_activate.clone(),
            on_expanded: self.on_expanded_change.clone(),
            on_selection: self.on_selection_change.clone(),
        };
        let shared = Rows {
            id: self.id.clone(),
            ctl: ctl.clone(),
            styling: self.styling.clone(),
            snap: snap.clone(),
            render_item: self.render_item.clone(),
            indent: self.indent,
        };
        let body = div()
            .id(part_id(&self.id, "rows"))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .children(rows.iter().map(|&ix| tree_row(&shared, ix, window, cx)));
        let root = node(self.id.clone(), Role::Tree)
            .when_some(self.label.clone(), |el, label| el.aria_label(label))
            .when(!self.disabled, |el| wire(el, &ctl, &focus))
            .child(body);
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

fn themed_root(el: Stateful<Div>, snap: &TreeSnapshot, theme: &Theme) -> Stateful<Div> {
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

fn themed_item(el: Stateful<Div>, snap: &TreeItemSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .gap(theme.space.xs)
        .min_h(theme.size.item)
        .pr(theme.space.md)
        .rounded(theme.radius.sm)
        .when(!snap.disabled, |el| el.cursor_pointer())
        .when(snap.selected, |el| el.bg(theme.color.accent_soft))
        .when(snap.active, |el| el.bg(theme.color.hover))
        .when(snap.active && snap.selected, |el| {
            el.bg(theme.color.selection)
        })
        .when(snap.disabled, |el| el.text_color(theme.color.text_disabled))
}

fn themed_chevron(el: Stateful<Div>, _: &TreeItemSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(theme.size.icon)
        .text_color(theme.color.text_muted)
}
