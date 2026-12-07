use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, Div, ElementId, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, canvas, px,
};

use crate::collections::{CancelDrag, ShiftBack, ShiftFirst, ShiftForward, ShiftLast};
use crate::foundation::a11y::{in_set, node, orientation, shortcut};
use crate::foundation::actions::{MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp};
use crate::foundation::bind::{Callback, keyed};
use crate::foundation::collection::Key;
use crate::foundation::drag::{DragSession, OnDelta, OnDragEnd, scrub_with_end};
use crate::foundation::roving::{RovingFocus, focus_key, focused_key, rove};
use crate::foundation::styling::{Styling, part_id, part_item_id};
use crate::foundation::theme::Theme;
use crate::foundation::window_ui::{KeyCapture, WindowUi};
use crate::impl_primitive;

pub const SORT_THRESHOLD: Pixels = px(4.);

pub type RenderItem =
    Rc<dyn Fn(&SortableItem, &SortableItemSnapshot, &mut Window, &mut App) -> AnyElement>;
pub type ItemStyle =
    Rc<dyn Fn(Stateful<Div>, &SortableItemSnapshot, &Theme, &App) -> Stateful<Div>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortableItem {
    pub key: Key,
    pub label: SharedString,
    pub disabled: bool,
}

impl SortableItem {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorderEvent {
    pub key: Key,
    pub from: usize,
    pub to: usize,
}

impl ReorderEvent {
    pub fn apply<T>(&self, items: &mut Vec<T>) {
        if self.from >= items.len() {
            return;
        }
        let item = items.remove(self.from);
        items.insert(self.to.min(items.len()), item);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortableListPart {
    Item,
    Indicator,
}

#[derive(Clone, Debug)]
pub struct SortableListSnapshot {
    pub len: usize,
    pub vertical: bool,
    pub dragging: Option<Key>,
    pub insert: Option<usize>,
    pub disabled: bool,
}

#[derive(Clone, Debug)]
pub struct SortableItemSnapshot {
    pub key: Key,
    pub index: usize,
    pub dragging: bool,
    pub drag_offset: Point<Pixels>,
    pub focused: bool,
    pub disabled: bool,
}

pub fn target(
    rects: &[Option<Bounds<Pixels>>],
    from: usize,
    at: Point<Pixels>,
    vertical: bool,
) -> Option<usize> {
    if from >= rects.len() {
        return None;
    }
    let along = |point: Point<Pixels>| match vertical {
        true => point.y,
        false => point.x,
    };
    let mut to = 0;
    for (ix, rect) in rects.iter().enumerate() {
        if ix == from {
            continue;
        }
        if along(rect.as_ref()?.center()) < along(at) {
            to += 1;
        }
    }
    Some(to)
}

pub fn slot_for(from: usize, to: usize) -> Option<usize> {
    match to.cmp(&from) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Less => Some(to),
        std::cmp::Ordering::Greater => Some(to + 1),
    }
}

type Rects = Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>;

#[derive(Default)]
struct Sorting {
    press: Option<Key>,
    dragging: Option<Key>,
    to: Option<usize>,
    suppress_click: bool,
    rects: Rects,
    capture: Option<KeyCapture>,
}

impl Sorting {
    fn clear(&mut self) {
        self.press = None;
        self.dragging = None;
        self.to = None;
        self.capture = None;
    }

    fn stale(&self) -> bool {
        self.press.is_some()
            || self.dragging.is_some()
            || self.to.is_some()
            || self.capture.is_some()
    }
}

#[derive(IntoElement)]
pub struct SortableList {
    id: ElementId,
    items: Rc<[SortableItem]>,
    vertical: bool,
    on_reorder: Option<Callback<ReorderEvent>>,
    on_activate: Option<Callback<Key>>,
    render_item: Option<RenderItem>,
    item_styles: Vec<ItemStyle>,
    disabled: bool,
    label: Option<SharedString>,
    styling: Styling<SortableListSnapshot, SortableListPart>,
}

impl_primitive!(SortableList {
    snapshot: SortableListSnapshot,
    part: SortableListPart
});

impl SortableList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Rc::from(Vec::new()),
            vertical: true,
            on_reorder: None,
            on_activate: None,
            render_item: None,
            item_styles: Vec::new(),
            disabled: false,
            label: None,
            styling: Styling::new(),
        }
    }

    pub fn items(mut self, items: impl Into<Rc<[SortableItem]>>) -> Self {
        self.items = items.into();
        self
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    pub fn on_reorder(
        mut self,
        f: impl Fn(&ReorderEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(f));
        self
    }

    pub fn on_activate(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }

    pub fn render_item(
        mut self,
        f: impl Fn(&SortableItem, &SortableItemSnapshot, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(f));
        self
    }

    pub fn style_item(
        mut self,
        f: impl Fn(Stateful<Div>, &SortableItemSnapshot, &Theme, &App) -> Stateful<Div> + 'static,
    ) -> Self {
        self.item_styles.push(Rc::new(f));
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
}

#[derive(Clone)]
struct Ctl {
    items: Rc<[SortableItem]>,
    vertical: bool,
    sorting: Entity<Sorting>,
    session: Entity<DragSession>,
    roving: Entity<RovingFocus>,
    on_reorder: Option<Callback<ReorderEvent>>,
    on_activate: Option<Callback<Key>>,
}

impl Ctl {
    fn index(&self, key: &Key) -> Option<usize> {
        self.items.iter().position(|item| &item.key == key)
    }

    fn reorder(&self, key: &Key, from: usize, to: usize, window: &mut Window, cx: &mut App) {
        if from == to {
            return;
        }
        if let Some(on_reorder) = self.on_reorder.clone() {
            let event = ReorderEvent {
                key: key.clone(),
                from,
                to,
            };
            on_reorder(&event, window, cx);
        }
    }

    fn shift(&self, pick: fn(usize, usize) -> usize, window: &mut Window, cx: &mut App) {
        let Some(key) = focused_key(&self.roving, window, cx) else {
            return;
        };
        let Some(from) = self.index(&key).filter(|&ix| !self.items[ix].disabled) else {
            return;
        };
        let to = pick(from, self.items.len());
        self.reorder(&key, from, to, window, cx);
    }

    fn pressed(&self, key: &Key, window: &mut Window, cx: &mut App) {
        focus_key(&self.roving, key, window, cx);
        let len = self.items.len();
        self.sorting.update(cx, |s, cx| {
            s.clear();
            s.press = Some(key.clone());
            *s.rects.borrow_mut() = vec![None; len];
            cx.notify();
        });
    }

    fn moved(&self, window: &mut Window, cx: &mut App) {
        let Some(at) = self.session.read(cx).last() else {
            return;
        };
        let (press, rects, has_capture) = {
            let s = self.sorting.read(cx);
            (s.press.clone(), s.rects.clone(), s.capture.is_some())
        };
        let Some((key, from)) = press.and_then(|key| Some((key.clone(), self.index(&key)?))) else {
            return;
        };
        let to = target(&rects.borrow(), from, at, self.vertical).unwrap_or(from);
        let capture = (!has_capture).then(|| {
            let ui = WindowUi::of(window, cx);
            ui.update(cx, |ui, _| ui.capture_keys())
        });
        self.sorting.update(cx, |s, cx| {
            s.dragging = Some(key);
            s.to = Some(to);
            s.suppress_click = true;
            if let Some(capture) = capture {
                s.capture = Some(capture);
            }
            cx.notify();
        });
    }

    fn ended(&self, dragged: bool, window: &mut Window, cx: &mut App) {
        let (key, to) = self.sorting.update(cx, |s, cx| {
            let ended = (s.dragging.take(), s.to.take());
            s.press = None;
            s.capture = None;
            s.suppress_click |= dragged;
            cx.notify();
            ended
        });
        if let (true, Some(key), Some(to)) = (dragged, key, to)
            && let Some(from) = self.index(&key)
        {
            self.reorder(&key, from, to, window, cx);
        }
    }

    fn cancel(&self, cx: &mut App) -> bool {
        let active = self.session.read(cx).pressed() && self.sorting.read(cx).press.is_some();
        if !active {
            return false;
        }
        self.session.update(cx, |session, cx| {
            session.cancel();
            cx.notify();
        });
        self.sorting.update(cx, |s, cx| {
            s.clear();
            s.suppress_click = true;
            cx.notify();
        });
        true
    }

    fn click(&self, key: &Key, keyboard: bool, window: &mut Window, cx: &mut App) {
        focus_key(&self.roving, key, window, cx);
        if !keyboard && self.sorting.read(cx).suppress_click {
            return;
        }
        if let Some(on_activate) = self.on_activate.clone() {
            on_activate(key, window, cx);
        }
    }
}

fn wire(el: Stateful<Div>, ctl: &Ctl) -> Stateful<Div> {
    let step = |delta: isize| {
        let roving = ctl.roving.clone();
        move |window: &mut Window, cx: &mut App| {
            rove(&roving, |r| r.step(delta, false), window, cx);
        }
    };
    let (back, forward) = (step(-1), step(1));
    let (first, last) = (ctl.roving.clone(), ctl.roving.clone());
    let shift = |pick: fn(usize, usize) -> usize| {
        let ctl = ctl.clone();
        move |window: &mut Window, cx: &mut App| ctl.shift(pick, window, cx)
    };
    let (shift_back, shift_forward, shift_first, shift_last) = (
        shift(|from, _| from.saturating_sub(1)),
        shift(|from, len| (from + 1).min(len - 1)),
        shift(|_, _| 0),
        shift(|_, len| len - 1),
    );
    let (escape, right) = (ctl.clone(), ctl.clone());
    let el = match ctl.vertical {
        true => el
            .on_action(move |_: &MoveUp, w, cx| back(w, cx))
            .on_action(move |_: &MoveDown, w, cx| forward(w, cx)),
        false => el
            .on_action(move |_: &MoveLeft, w, cx| back(w, cx))
            .on_action(move |_: &MoveRight, w, cx| forward(w, cx)),
    };
    let el = el
        .on_action(move |_: &MoveFirst, w, cx| {
            rove(&first, |r| r.first(), w, cx);
        })
        .on_action(move |_: &MoveLast, w, cx| {
            rove(&last, |r| r.last(), w, cx);
        })
        .on_action(move |_: &ShiftBack, w, cx| shift_back(w, cx))
        .on_action(move |_: &ShiftForward, w, cx| shift_forward(w, cx))
        .on_action(move |_: &ShiftFirst, w, cx| shift_first(w, cx))
        .on_action(move |_: &ShiftLast, w, cx| shift_last(w, cx))
        .on_action(move |_: &CancelDrag, _, cx| {
            if !escape.cancel(cx) {
                cx.propagate();
            }
        })
        .capture_any_mouse_down(move |event, _, cx| {
            if event.button == MouseButton::Left {
                right.sorting.update(cx, |s, _| {
                    s.suppress_click = false;
                    s.press = None;
                });
            } else if right.cancel(cx) {
                cx.stop_propagation();
            }
        });
    let (moves, ends) = (ctl.clone(), ctl.clone());
    let on_delta: OnDelta = Rc::new(move |_, window, cx| moves.moved(window, cx));
    let on_end: OnDragEnd = Rc::new(move |dragged, window, cx| ends.ended(dragged, window, cx));
    scrub_with_end(el, ctl.session.clone(), on_delta, Some(on_end))
}

fn tracker(rects: &Rects, ix: usize) -> impl IntoElement + use<> {
    let rects = rects.clone();
    canvas(
        move |bounds, _, _| {
            if let Some(slot) = rects.borrow_mut().get_mut(ix) {
                *slot = Some(bounds);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

impl RenderOnce for SortableList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let items = self.items.clone();
        let count = items.len();
        let (vertical, disabled) = (self.vertical, self.disabled);
        let sorting = keyed(&id, "sorting", window, cx, |_, _| Sorting::default());
        let session = keyed(&id, "drag", window, cx, |_, _| {
            DragSession::with_threshold(SORT_THRESHOLD)
        });
        let roving = keyed(&id, "roving", window, cx, |_, _| RovingFocus::new());
        roving.update(cx, |r, _| {
            r.set_items((items.iter()).map(|item| (item.key.clone(), disabled || item.disabled)))
        });
        let (pressed, delta) = {
            let session = session.read(cx);
            let delta = session.active().then(|| session.delta()).flatten();
            (session.pressed(), delta)
        };
        if !pressed && sorting.read(cx).stale() {
            sorting.update(cx, |s, _| s.clear());
        }
        let (press, dragging, to, rects) = {
            let s = sorting.read(cx);
            (s.press.clone(), s.dragging.clone(), s.to, s.rects.clone())
        };
        let ctl = Ctl {
            items: items.clone(),
            vertical,
            sorting,
            session: session.clone(),
            roving: roving.clone(),
            on_reorder: self.on_reorder.clone(),
            on_activate: self.on_activate.clone(),
        };
        let tracking = pressed && press.is_some() && !disabled;
        let from = dragging.as_ref().and_then(|key| ctl.index(key));
        let insert = from.zip(to).and_then(|(from, to)| slot_for(from, to));
        let focused = roving.read(cx).focused(window).cloned();
        let snap = SortableListSnapshot {
            len: count,
            vertical,
            dragging: dragging.clone(),
            insert,
            disabled,
        };
        let keys: SharedString = match vertical {
            true => "Alt+ArrowUp Alt+ArrowDown".into(),
            false => "Alt+ArrowLeft Alt+ArrowRight".into(),
        };
        let theme = (!self.item_styles.is_empty()).then(|| Theme::of(window, cx));
        let mut rows = Vec::with_capacity(count);
        for (ix, item) in items.iter().enumerate() {
            let off = disabled || item.disabled;
            let held = dragging.as_ref() == Some(&item.key);
            let item_snap = SortableItemSnapshot {
                key: item.key.clone(),
                index: ix,
                dragging: held,
                drag_offset: match held {
                    true => delta.unwrap_or_default(),
                    false => Point::default(),
                },
                focused: focused.as_ref() == Some(&item.key),
                disabled: off,
            };
            let base = in_set(
                node(part_item_id(&id, "item", &item.key), Role::ListBoxOption),
                ix,
                count,
            )
            .aria_label(item.label.clone())
            .when(!off, |el| shortcut(el, Some(keys.clone())));
            let mut el = self.styling.part(
                SortableListPart::Item,
                base,
                &snap,
                |el, _, theme| themed_item(el, &item_snap, vertical, theme),
                window,
                cx,
            );
            if let Some(theme) = theme.as_ref() {
                for style in &self.item_styles {
                    el = style(el, &item_snap, theme, cx);
                }
            }
            let edge = match insert {
                Some(slot) if slot == ix => Some(false),
                Some(slot) if slot == count && ix + 1 == count => Some(true),
                _ => None,
            };
            let indicator = edge.map(|after| {
                let el = node(part_id(&id, "indicator"), Role::GenericContainer).absolute();
                let el = match (vertical, after) {
                    (true, false) => el.left_0().right_0().top_0(),
                    (true, true) => el.left_0().right_0().bottom_0(),
                    (false, false) => el.top_0().bottom_0().left_0(),
                    (false, true) => el.top_0().bottom_0().right_0(),
                };
                self.styling.part(
                    SortableListPart::Indicator,
                    el,
                    &snap,
                    |el, _, theme| themed_indicator(el, vertical, after, theme),
                    window,
                    cx,
                )
            });
            let content = match &self.render_item {
                Some(render) => render(item, &item_snap, window, cx),
                None => item.label.clone().into_any_element(),
            };
            let el = el
                .child(content)
                .children(indicator)
                .children(tracking.then(|| tracker(&rects, ix)));
            if off {
                rows.push(el);
                continue;
            }
            let (down, click) = (ctl.clone(), ctl.clone());
            let (pressed_key, clicked_key) = (item.key.clone(), item.key.clone());
            let el = el
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    down.pressed(&pressed_key, window, cx)
                })
                .on_click(move |event, window, cx| {
                    click.click(&clicked_key, event.is_keyboard(), window, cx)
                });
            rows.push(roving.update(cx, |r, cx| r.item(&item.key, el, cx)));
        }
        let context = match vertical {
            true => "WpRoving WpSortableList axis=vertical",
            false => "WpRoving WpSortableList axis=horizontal",
        };
        let root = orientation(node(id, Role::ListBox), vertical)
            .key_context(context)
            .when_some(self.label, |el, label| el.aria_label(label))
            .children(rows);
        let root = match disabled {
            true => root,
            false => wire(root, &ctl),
        };
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

fn themed_root(el: Stateful<Div>, snap: &SortableListSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .when(snap.vertical, |el| el.flex_col())
        .gap(theme.space.xs)
}

fn themed_item(
    el: Stateful<Div>,
    snap: &SortableItemSnapshot,
    vertical: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let hover = theme.color.hover;
    el.flex()
        .items_center()
        .gap(theme.space.md)
        .h(theme.size.item)
        .px(theme.space.md)
        .rounded(theme.radius.md)
        .border_1()
        .border_color(match snap.dragging {
            true => theme.color.accent,
            false => theme.color.border,
        })
        .bg(match snap.dragging {
            true => theme.color.accent_soft,
            false => theme.color.surface_raised,
        })
        .text_size(theme.text.ui)
        .text_color(match snap.disabled {
            true => theme.color.text_disabled,
            false => theme.color.text,
        })
        .when(!snap.disabled, |el| {
            el.cursor_grab().hover(move |s| s.bg(hover))
        })
        .when(snap.dragging, |el| {
            let el = el.opacity(0.8).shadow(theme.shadow.popup.clone());
            match vertical {
                true => el.top(snap.drag_offset.y),
                false => el.left(snap.drag_offset.x),
            }
        })
        .focus_visible(theme.focus_ring())
}

fn themed_indicator(
    el: Stateful<Div>,
    vertical: bool,
    after: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let (thickness, offset) = (px(2.), px(-3.));
    let el = el.rounded(theme.radius.full).bg(theme.color.accent);
    match (vertical, after) {
        (true, false) => el.h(thickness).top(offset),
        (true, true) => el.h(thickness).bottom(offset),
        (false, false) => el.w(thickness).left(offset),
        (false, true) => el.w(thickness).right(offset),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{
        Bounds, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, div, point, size,
    };

    use super::*;
    use crate::foundation::probe;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{Harness, activate, advance, keys, mark, mount, press, tap};

    type Order = Rc<RefCell<Vec<SortableItem>>>;
    type Log = Rc<RefCell<Vec<ReorderEvent>>>;
    type Activated = Rc<RefCell<Vec<Key>>>;

    struct Rig {
        order: Order,
        log: Log,
        activated: Activated,
        focused: Rc<RefCell<Option<Key>>>,
        right: Rc<Cell<usize>>,
    }

    fn abc() -> Vec<SortableItem> {
        vec![
            SortableItem::new("a", "Alpha"),
            SortableItem::new("b", "Bravo"),
            SortableItem::new("c", "Charlie"),
        ]
    }

    fn rig(
        cx: &mut TestAppContext,
        items: Vec<SortableItem>,
        apply: bool,
        tweak: fn(SortableList) -> SortableList,
    ) -> (Rig, Entity<Harness>, &mut VisualTestContext) {
        let rig = Rig {
            order: Rc::new(RefCell::new(items)),
            log: Rc::default(),
            activated: Rc::default(),
            focused: Rc::default(),
            right: Rc::default(),
        };
        let (order, log, activated, focused, right) = (
            rig.order.clone(),
            rig.log.clone(),
            rig.activated.clone(),
            rig.focused.clone(),
            rig.right.clone(),
        );
        let (view, cx) = mount(cx, move |_, _| {
            let (order_in, log, activated, focused, right) = (
                order.clone(),
                log.clone(),
                activated.clone(),
                focused.clone(),
                right.clone(),
            );
            let list = SortableList::new("list")
                .aria_label("Priorities")
                .items(order.borrow().clone())
                .on_reorder(move |event, window, _| {
                    log.borrow_mut().push(event.clone());
                    if apply {
                        event.apply(&mut order_in.borrow_mut());
                        window.refresh();
                    }
                })
                .on_activate(move |key, _, _| activated.borrow_mut().push(key.clone()))
                .style_item(move |el, snap, _, _| {
                    if snap.focused {
                        *focused.borrow_mut() = Some(snap.key.clone());
                    }
                    el
                });
            div()
                .w(px(200.))
                .p(px(20.))
                .on_mouse_down(MouseButton::Right, move |_, _, _| {
                    right.set(right.get() + 1)
                })
                .child(tweak(list))
        });
        (rig, view, cx)
    }

    fn plain(list: SortableList) -> SortableList {
        list
    }

    fn rendered() -> Vec<&'static str> {
        let mut rows: Vec<(Pixels, &'static str)> = ["a", "b", "c"]
            .into_iter()
            .map(|name| (mark(&format!("list-item-{name}")).bounds.origin.y, name))
            .collect();
        rows.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
        rows.into_iter().map(|(_, name)| name).collect()
    }

    fn event(key: &'static str, from: usize, to: usize) -> ReorderEvent {
        ReorderEvent {
            key: key.into(),
            from,
            to,
        }
    }

    fn grab(cx: &mut VisualTestContext, id: &str) -> Point<Pixels> {
        let from = mark(id).center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(from + point(px(0.), px(6.)), MouseButton::Left, none);
        cx.run_until_parked();
        from
    }

    fn drag_to(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    fn drop_at(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    fn below(id: &str) -> Point<Pixels> {
        let rect = mark(id).bounds;
        point(rect.center().x, rect.bottom() - px(2.))
    }

    fn rect(y: f32) -> Option<Bounds<Pixels>> {
        Some(Bounds::new(point(px(y), px(y)), size(px(20.), px(20.))))
    }

    #[test]
    fn target_counts_the_other_items_whose_middle_the_pointer_passed() {
        let rects = [rect(0.), rect(20.), rect(40.)];
        let at = |v: f32| point(px(v), px(v));
        assert_eq!(target(&rects, 0, at(35.), true), Some(1));
        assert_eq!(target(&rects, 0, at(55.), true), Some(2));
        assert_eq!(target(&rects, 2, at(5.), true), Some(0));
        assert_eq!(target(&rects, 1, at(1.), false), Some(0));
        assert_eq!(target(&rects, 1, at(100.), false), Some(2));
        assert_eq!(target(&rects, 1, at(30.), true), Some(1));
        assert_eq!(target(&rects, 3, at(30.), true), None);
        assert_eq!(target(&[rect(0.), None], 0, at(30.), true), None);
        assert_eq!(target(&[rect(0.)], 0, at(90.), true), Some(0));
    }

    #[test]
    fn slot_for_places_the_line_on_the_side_the_item_lands() {
        assert_eq!(slot_for(1, 1), None);
        assert_eq!(slot_for(0, 2), Some(3));
        assert_eq!(slot_for(2, 0), Some(0));
        assert_eq!(slot_for(2, 1), Some(1));
        assert_eq!(slot_for(0, 1), Some(2));
    }

    #[test]
    fn a_reorder_event_moves_the_item_to_its_final_index() {
        let mut items = vec!["a", "b", "c", "d"];
        event("a", 0, 2).apply(&mut items);
        assert_eq!(items, ["b", "c", "a", "d"]);
        event("d", 3, 0).apply(&mut items);
        assert_eq!(items, ["d", "b", "c", "a"]);
        event("x", 9, 0).apply(&mut items);
        assert_eq!(items, ["d", "b", "c", "a"]);
        event("a", 3, 9).apply(&mut items);
        assert_eq!(items, ["d", "b", "c", "a"]);
    }

    #[gpui::test]
    fn alt_arrows_move_the_focused_item_and_focus_follows_it(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), true, plain);
        tab(cx);
        keys(cx, "alt-up");
        assert!(rig.log.borrow().is_empty(), "the first item cannot move up");
        keys(cx, "alt-down");
        assert_eq!(rendered(), ["b", "a", "c"]);
        keys(cx, "alt-down");
        assert_eq!(rendered(), ["b", "c", "a"]);
        assert_eq!(rig.focused.borrow().as_deref(), Some("a"));
        keys(cx, "alt-home");
        assert_eq!(rendered(), ["a", "b", "c"]);
        keys(cx, "alt-end");
        assert_eq!(rendered(), ["b", "c", "a"]);
        keys(cx, "alt-left alt-right");
        assert_eq!(
            *rig.log.borrow(),
            [
                event("a", 0, 1),
                event("a", 1, 2),
                event("a", 2, 0),
                event("a", 0, 2)
            ],
            "a vertical list ignores horizontal shifts"
        );
        keys(cx, "up");
        keys(cx, "alt-up");
        assert_eq!(rig.log.borrow().last(), Some(&event("c", 1, 0)));
        assert_eq!(rig.focused.borrow().as_deref(), Some("c"));
    }

    #[gpui::test]
    fn a_horizontal_list_shifts_with_alt_left_and_right(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), true, |list| list.vertical(false));
        tab(cx);
        keys(cx, "alt-down alt-right");
        assert_eq!(*rig.log.borrow(), [event("a", 0, 1)]);
        assert_eq!(mark("list").label, "ListBox");
    }

    #[gpui::test]
    fn space_and_enter_activate_without_moving(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), true, plain);
        tab(cx);
        keys(cx, "down");
        tap(cx, "space");
        tap(cx, "enter");
        assert_eq!(*rig.activated.borrow(), [Key::from("b"), Key::from("b")]);
        assert!(rig.log.borrow().is_empty());
    }

    #[gpui::test]
    fn a_pointer_drag_shows_the_line_and_reorders_on_release(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), true, plain);
        grab(cx, "list-item-a");
        let to = below("list-item-c");
        drag_to(cx, to);
        assert!(probe::find("list-indicator").is_some());
        drop_at(cx, to);
        assert_eq!(*rig.log.borrow(), [event("a", 0, 2)]);
        assert!(rig.activated.borrow().is_empty(), "a drag never activates");
        assert_eq!(rendered(), ["b", "c", "a"]);
        assert!(probe::find("list-indicator").is_none());
        let back = mark("list-item-b").center();
        grab(cx, "list-item-a");
        drag_to(cx, back);
        drop_at(cx, back);
        assert_eq!(rig.log.borrow().last(), Some(&event("a", 2, 0)));
    }

    #[gpui::test]
    fn a_move_inside_the_threshold_activates_instead_of_reordering(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), true, plain);
        let from = mark("list-item-b").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(from + point(px(2.), px(2.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert!(probe::find("list-indicator").is_none());
        drop_at(cx, from + point(px(2.), px(2.)));
        assert!(rig.log.borrow().is_empty());
        assert_eq!(*rig.activated.borrow(), [Key::from("b")]);
    }

    #[gpui::test]
    fn escape_cancels_a_drag_without_reordering(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), true, plain);
        activate(cx);
        grab(cx, "list-item-a");
        let to = below("list-item-c");
        drag_to(cx, to);
        assert!(probe::find("list-indicator").is_some());
        keys(cx, "escape");
        assert!(probe::find("list-indicator").is_none());
        drag_to(cx, to + point(px(0.), px(1.)));
        drop_at(cx, to);
        assert!(rig.log.borrow().is_empty());
        assert!(rig.activated.borrow().is_empty());
        assert_eq!(rendered(), ["a", "b", "c"]);
        press(cx, "list-item-b");
        assert_eq!(
            *rig.activated.borrow(),
            [Key::from("b")],
            "the next press clicks again"
        );
    }

    #[gpui::test]
    fn a_right_press_cancels_a_drag_and_never_reaches_a_menu(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), true, plain);
        grab(cx, "list-item-a");
        let to = below("list-item-c");
        drag_to(cx, to);
        cx.simulate_mouse_down(to, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        assert!(probe::find("list-indicator").is_none());
        assert_eq!(rig.right.get(), 0, "the right press was swallowed");
        drop_at(cx, to);
        assert!(rig.log.borrow().is_empty());
        cx.simulate_mouse_up(to, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_down(to, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(rig.right.get(), 1, "an idle right press passes through");
    }

    #[gpui::test]
    fn an_owner_that_ignores_reorders_keeps_its_order(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), false, plain);
        tab(cx);
        keys(cx, "alt-down");
        grab(cx, "list-item-a");
        let to = below("list-item-c");
        drag_to(cx, to);
        drop_at(cx, to);
        assert_eq!(*rig.log.borrow(), [event("a", 0, 1), event("a", 0, 2)]);
        assert_eq!(rendered(), ["a", "b", "c"]);
        assert_eq!(*rig.order.borrow(), abc());
    }

    #[gpui::test]
    fn disabled_lists_and_items_stay_put_expose_roles_and_idle(cx: &mut TestAppContext) {
        let items = vec![
            SortableItem::new("a", "Alpha"),
            SortableItem::new("b", "Bravo").disabled(true),
            SortableItem::new("c", "Charlie"),
        ];
        let (rig, view, cx) = rig(cx, items, true, plain);
        grab(cx, "list-item-b");
        let to = below("list-item-c");
        drag_to(cx, to);
        drop_at(cx, to);
        press(cx, "list-item-b");
        assert!(rig.log.borrow().is_empty() && rig.activated.borrow().is_empty());
        assert_eq!(mark("list").label, "ListBox");
        assert_eq!(mark("list-item-a").label, "ListBoxOption");
        let renders = cx.read(|cx| view.read(cx).renders().clone());
        advance(cx, 5_000);
        let before = renders.count();
        advance(cx, 60 * 60 * 1_000);
        assert_eq!(
            renders.count(),
            before,
            "a settled list rendered while idle"
        );
    }

    #[gpui::test]
    fn a_disabled_list_ignores_keys_and_pointer(cx: &mut TestAppContext) {
        let (rig, _, cx) = rig(cx, abc(), true, |list| list.disabled(true));
        tab(cx);
        keys(cx, "alt-down");
        grab(cx, "list-item-a");
        let to = below("list-item-c");
        drag_to(cx, to);
        drop_at(cx, to);
        press(cx, "list-item-a");
        assert!(rig.log.borrow().is_empty() && rig.activated.borrow().is_empty());
        assert_eq!(rendered(), ["a", "b", "c"]);
        assert_eq!(mark("list-item-c").label, "ListBoxOption");
    }
}
