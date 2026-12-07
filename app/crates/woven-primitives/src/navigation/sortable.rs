use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Div, DragMoveEvent, ElementId, Entity, InteractiveElement,
    IntoElement, ParentElement, Render, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::foundation::a11y::{in_set, node};
use crate::foundation::actions::{MoveDown, MoveFirst, MoveLast, MoveUp};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::Key;
use crate::foundation::roving::RovingFocus;
use crate::foundation::roving::focus_key;
use crate::foundation::roving::rove;
use crate::foundation::styling::part_item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::navigation::CancelGrab;

pub const GRABBED: &str = "Grabbed. Arrows move it, Space drops it, Escape cancels.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortablePart {
    Item,
    Indicator,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SortableSnapshot {
    pub key: Option<Key>,
    pub grabbed: bool,
    pub dragging: bool,
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Grab {
    key: Key,
    live: Vec<Key>,
}

#[derive(Default)]
pub struct Sorting {
    grab: Option<Grab>,
    insert: Option<usize>,
    dragging: Option<Key>,
}

impl Sorting {
    pub fn grabbed(&self) -> Option<&Key> {
        self.grab.as_ref().map(|grab| &grab.key)
    }

    pub fn insert(&self) -> Option<usize> {
        self.insert
    }
}

#[derive(Clone)]
pub struct SortDrag {
    list: ElementId,
    key: Key,
}

struct Ghost {
    label: SharedString,
}

impl Render for Ghost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(window, cx);
        div()
            .px(theme.space.md)
            .py(theme.space.xs)
            .rounded(theme.radius.md)
            .bg(theme.color.overlay)
            .border_1()
            .border_color(theme.color.accent)
            .shadow(theme.shadow.popup.clone())
            .text_size(theme.text.ui)
            .text_color(theme.color.text)
            .child(self.label.clone())
    }
}

pub fn resolve(order: &[Key], items: &[Key]) -> Vec<Key> {
    let mut out: Vec<Key> = order
        .iter()
        .filter(|key| items.contains(key))
        .cloned()
        .collect();
    out.dedup();
    out.extend(items.iter().filter(|key| !order.contains(key)).cloned());
    out
}

pub fn moved(order: &[Key], key: &Key, to: usize) -> Vec<Key> {
    let mut out = order.to_vec();
    let Some(from) = out.iter().position(|k| k == key) else {
        return out;
    };
    let item = out.remove(from);
    let to = if from < to { to - 1 } else { to };
    out.insert(to.min(out.len()), item);
    out
}

#[derive(IntoElement)]
pub struct Sortable {
    id: ElementId,
    items: Vec<(Key, SharedString)>,
    order: Controlled<Vec<Key>>,
    disabled: bool,
    label: Option<SharedString>,
    styling: Styling<SortableSnapshot, SortablePart>,
}

impl_primitive!(Sortable {
    snapshot: SortableSnapshot,
    part: SortablePart
});

impl Sortable {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            order: Controlled::new(Vec::new()),
            disabled: false,
            label: None,
            styling: Styling::new(),
        }
    }

    pub fn item(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.items.push((key.into(), label.into()));
        self
    }

    pub fn order(mut self, order: Vec<Key>) -> Self {
        self.order = self.order.value(order);
        self
    }

    pub fn default_order(mut self, order: Vec<Key>) -> Self {
        self.order = self.order.default_value(order);
        self
    }

    pub fn on_reorder(mut self, f: impl Fn(&Vec<Key>, &mut Window, &mut App) + 'static) -> Self {
        self.order = self.order.on_change(f);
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

fn themed_root(el: Stateful<Div>, _: &SortableSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex().flex_col().gap(theme.space.xs)
}

fn themed_item(el: Stateful<Div>, snap: &SortableSnapshot, theme: &Theme) -> Stateful<Div> {
    let hover = theme.color.hover;
    el.flex()
        .items_center()
        .gap(theme.space.md)
        .h(theme.size.item)
        .px(theme.space.md)
        .rounded(theme.radius.md)
        .border_1()
        .border_color(match snap.grabbed {
            true => theme.color.accent,
            false => theme.color.border,
        })
        .bg(match snap.grabbed {
            true => theme.color.accent_soft,
            false => theme.color.surface_raised,
        })
        .text_size(theme.text.ui)
        .text_color(match snap.disabled {
            true => theme.color.text_disabled,
            false => theme.color.text,
        })
        .when(snap.dragging, |el| el.opacity(0.4))
        .when(!snap.disabled, |el| {
            el.cursor_grab().hover(move |s| s.bg(hover))
        })
        .focus_visible(theme.focus_ring())
}

fn themed_indicator(el: Stateful<Div>, _: &SortableSnapshot, theme: &Theme) -> Stateful<Div> {
    el.h(px(2.))
        .rounded(theme.radius.full)
        .bg(theme.color.accent)
}

#[derive(Clone)]
struct List {
    id: ElementId,
    bound: Bound<Vec<Key>>,
    sorting: Entity<Sorting>,
    roving: Entity<RovingFocus>,
    shown: Rc<[Key]>,
}

impl List {
    fn shift(&self, by: isize, window: &mut Window, cx: &mut App) -> bool {
        let moved = self.sorting.update(cx, |s, cx| {
            let Some(grab) = s.grab.as_mut() else {
                return false;
            };
            let Some(at) = grab.live.iter().position(|k| *k == grab.key) else {
                return false;
            };
            let to = match by {
                isize::MIN => 0,
                isize::MAX => grab.live.len() - 1,
                by => (at as isize + by).clamp(0, grab.live.len() as isize - 1) as usize,
            };
            let key = grab.live.remove(at);
            grab.live.insert(to, key);
            cx.notify();
            true
        });
        if moved {
            window.refresh();
        }
        moved
    }

    fn step(&self, by: isize, window: &mut Window, cx: &mut App) {
        if self.shift(by, window, cx) {
            return;
        }
        rove(
            &self.roving,
            |r| match by {
                isize::MIN => r.first(),
                isize::MAX => r.last(),
                by => r.step(by, false),
            },
            window,
            cx,
        );
    }

    fn press(&self, key: &Key, window: &mut Window, cx: &mut App) {
        let grabbed = self.sorting.read(cx).grab.clone();
        match grabbed {
            Some(grab) => {
                self.sorting.update(cx, |s, cx| {
                    s.grab = None;
                    cx.notify();
                });
                self.bound.set(grab.live, window, cx);
            }
            None => self.sorting.update(cx, |s, cx| {
                s.grab = Some(Grab {
                    key: key.clone(),
                    live: self.shown.to_vec(),
                });
                cx.notify();
            }),
        }
    }

    fn cancel(&self, cx: &mut App) -> bool {
        self.sorting.update(cx, |s, cx| {
            let had = s.grab.take().is_some();
            if had {
                cx.notify();
            }
            had
        })
    }

    fn hover(&self, ix: usize, event: &DragMoveEvent<SortDrag>, cx: &mut App) {
        if event.drag(cx).list != self.id || !event.bounds.contains(&event.event.position) {
            return;
        }
        let after = event.event.position.y > event.bounds.center().y;
        let insert = ix + after as usize;
        self.sorting.update(cx, |s, cx| {
            if s.insert != Some(insert) {
                s.insert = Some(insert);
                cx.notify();
            }
        });
    }

    fn dropped(&self, drag: &SortDrag, window: &mut Window, cx: &mut App) {
        if drag.list != self.id {
            return;
        }
        let insert = self.sorting.update(cx, |s, cx| {
            s.dragging = None;
            cx.notify();
            s.insert.take()
        });
        if let Some(insert) = insert {
            self.bound
                .set(moved(&self.shown, &drag.key, insert), window, cx);
        }
    }
}

impl RenderOnce for Sortable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let keys: Vec<Key> = self.items.iter().map(|(key, _)| key.clone()).collect();
        let bound = self.order.default_value(keys.clone()).bind(&id, window, cx);
        let committed = resolve(bound.get(), &keys);
        let sorting = keyed(&id, "sorting", window, cx, |_, _| Sorting::default());
        if !cx.has_active_drag()
            && (sorting.read(cx).insert.is_some() || sorting.read(cx).dragging.is_some())
        {
            sorting.update(cx, |s, _| {
                s.insert = None;
                s.dragging = None;
            });
        }
        let shown: Vec<Key> = match &sorting.read(cx).grab {
            Some(grab) => resolve(&grab.live, &keys),
            None => committed.clone(),
        };
        let roving = keyed(&id, "roving", window, cx, |_, _| RovingFocus::new());
        let disabled = self.disabled;
        roving.update(cx, |r, _| {
            r.set_items(shown.iter().map(|key| (key.clone(), disabled)))
        });
        let list = List {
            id: id.clone(),
            bound,
            sorting: sorting.clone(),
            roving: roving.clone(),
            shown: committed.into(),
        };
        let (grabbed, insert, dragging) = {
            let s = sorting.read(cx);
            (s.grabbed().cloned(), s.insert, s.dragging.clone())
        };
        let count = shown.len();
        let mut rows = Vec::with_capacity(count);
        for (ix, key) in shown.iter().enumerate() {
            let label = (self.items.iter())
                .find(|(item, _)| item == key)
                .map(|(_, label)| label.clone())
                .unwrap_or_default();
            let snap = SortableSnapshot {
                key: Some(key.clone()),
                grabbed: grabbed.as_ref() == Some(key),
                dragging: dragging.as_ref() == Some(key),
                disabled,
            };
            let mut indicator = |at: usize, bottom: bool| {
                (insert == Some(at) && dragging.as_ref() != Some(key)).then(|| {
                    let el = node(part_id(&id, "indicator"), Role::GenericContainer)
                        .absolute()
                        .left_0()
                        .right_0()
                        .map(|el| {
                            if bottom {
                                el.bottom(px(-4.))
                            } else {
                                el.top(px(-4.))
                            }
                        });
                    self.styling.part(
                        SortablePart::Indicator,
                        el,
                        &snap,
                        themed_indicator,
                        window,
                        cx,
                    )
                })
            };
            let before = indicator(ix, false);
            let after = match ix + 1 == count {
                true => indicator(count, true),
                false => None,
            };
            let el = in_set(
                node(part_item_id(&id, "item", key), Role::ListBoxOption),
                ix,
                count,
            )
            .aria_label(label.clone())
            .aria_selected(snap.grabbed)
            .when(snap.grabbed, |el| el.aria_description(GRABBED))
            .child(label.clone())
            .children(before)
            .children(after)
            .when(!disabled, |el| {
                let (press, hover, key) = (list.clone(), list.clone(), key.clone());
                let drag = SortDrag {
                    list: id.clone(),
                    key: key.clone(),
                };
                let (ghost_label, ghost_state) = (label.clone(), sorting.clone());
                el.on_click(move |click, window, cx| {
                    focus_key(&press.roving, &key, window, cx);
                    if click.is_keyboard() {
                        press.press(&key, window, cx);
                    }
                })
                .on_drag(drag, move |drag: &SortDrag, _, _, cx| {
                    let key = drag.key.clone();
                    ghost_state.update(cx, |s, _| s.dragging = Some(key));
                    let label = ghost_label.clone();
                    cx.new(|_| Ghost { label })
                })
                .on_drag_move::<SortDrag>(move |event, _, cx| hover.hover(ix, event, cx))
            });
            let el = self
                .styling
                .part(SortablePart::Item, el, &snap, themed_item, window, cx);
            rows.push(roving.update(cx, |r, cx| r.item(key, el, cx)));
        }
        let snap = SortableSnapshot {
            key: None,
            grabbed: grabbed.is_some(),
            dragging: dragging.is_some(),
            disabled,
        };
        let wire = |f: fn(&List, &mut Window, &mut App)| {
            let list = list.clone();
            move |window: &mut Window, cx: &mut App| f(&list, window, cx)
        };
        let (up, down, home, end) = (
            wire(|l, w, cx| l.step(-1, w, cx)),
            wire(|l, w, cx| l.step(1, w, cx)),
            wire(|l, w, cx| l.step(isize::MIN, w, cx)),
            wire(|l, w, cx| l.step(isize::MAX, w, cx)),
        );
        let (escape, drop) = (list.clone(), list);
        let root = node(id, Role::ListBox)
            .key_context("WpRoving WpSortable")
            .when_some(self.label, |el, label| el.aria_label(label))
            .on_action(move |_: &MoveUp, w, cx| up(w, cx))
            .on_action(move |_: &MoveDown, w, cx| down(w, cx))
            .on_action(move |_: &MoveFirst, w, cx| home(w, cx))
            .on_action(move |_: &MoveLast, w, cx| end(w, cx))
            .on_action(move |_: &CancelGrab, _, cx| {
                if !escape.cancel(cx) {
                    cx.propagate();
                }
            })
            .when(!disabled, |el| {
                el.on_drop::<SortDrag>(move |drag, window, cx| drop.dropped(drag, window, cx))
            })
            .children(rows);
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::foundation::probe;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{harness, keys, mark, press, tap};

    type Log = Rc<RefCell<Vec<Vec<Key>>>>;

    fn keys_of(names: &[&'static str]) -> Vec<Key> {
        names.iter().map(|name| Key::from(*name)).collect()
    }

    #[test]
    fn moving_a_key_lands_it_before_the_insertion_index() {
        let order = keys_of(&["a", "b", "c", "d"]);
        assert_eq!(
            moved(&order, &"a".into(), 3),
            keys_of(&["b", "c", "a", "d"])
        );
        assert_eq!(
            moved(&order, &"d".into(), 0),
            keys_of(&["d", "a", "b", "c"])
        );
        assert_eq!(
            moved(&order, &"b".into(), 4),
            keys_of(&["a", "c", "d", "b"])
        );
        assert_eq!(
            resolve(&keys_of(&["c", "x", "a"]), &keys_of(&["a", "b", "c"])),
            keys_of(&["c", "a", "b"])
        );
    }

    fn list(log: &Log) -> Sortable {
        let log = log.clone();
        Sortable::new("list")
            .aria_label("Priorities")
            .item("a", "Alpha")
            .item("b", "Bravo")
            .item("c", "Charlie")
            .on_reorder(move |order, _, _| log.borrow_mut().push(order.clone()))
    }

    fn with(
        cx: &mut TestAppContext,
        make: impl Fn(&Log) -> Sortable + 'static,
    ) -> (Log, &mut VisualTestContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| {
            gpui::div().w(px(200.)).p(px(20.)).child(make(&held))
        });
        (log, cx)
    }

    fn rendered() -> Vec<&'static str> {
        let mut rows: Vec<(gpui::Pixels, &'static str)> = ["a", "b", "c"]
            .into_iter()
            .map(|name| (mark(&format!("list-item-{name}")).bounds.origin.y, name))
            .collect();
        rows.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
        rows.into_iter().map(|(_, name)| name).collect()
    }

    #[gpui::test]
    fn space_lifts_arrows_move_and_space_drops_and_commits(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, list);
        tab(cx);
        tap(cx, "space");
        keys(cx, "down down");
        assert_eq!(rendered(), ["b", "c", "a"], "the item moves live");
        assert!(log.borrow().is_empty());
        tap(cx, "space");
        assert_eq!(*log.borrow(), [keys_of(&["b", "c", "a"])]);
        assert_eq!(rendered(), ["b", "c", "a"]);
        keys(cx, "up");
        tap(cx, "enter");
        keys(cx, "home");
        tap(cx, "enter");
        assert_eq!(log.borrow().last().unwrap(), &keys_of(&["c", "b", "a"]));
    }

    #[gpui::test]
    fn escape_cancels_a_lift_and_restores_the_order(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, list);
        tab(cx);
        tap(cx, "space");
        keys(cx, "end");
        assert_eq!(rendered(), ["b", "c", "a"]);
        keys(cx, "escape");
        assert_eq!(rendered(), ["a", "b", "c"]);
        assert!(log.borrow().is_empty());
        keys(cx, "down");
        tap(cx, "space");
        keys(cx, "up");
        tap(cx, "space");
        assert_eq!(
            *log.borrow(),
            [keys_of(&["b", "a", "c"])],
            "focus stayed on the item after cancel"
        );
    }

    #[gpui::test]
    fn dragging_with_the_pointer_shows_an_insertion_line_and_reorders(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, list);
        let from = mark("list-item-a").center();
        let target = mark("list-item-c").bounds;
        let below = point(target.center().x, target.bottom() - px(2.));
        let none = Modifiers::none();
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.simulate_mouse_move(from + point(px(0.), px(6.)), MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(below, MouseButton::Left, none);
        cx.run_until_parked();
        assert!(probe::find("list-indicator").is_some());
        cx.simulate_mouse_up(below, MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(*log.borrow(), [keys_of(&["b", "c", "a"])]);
        assert_eq!(rendered(), ["b", "c", "a"]);
        assert!(probe::find("list-indicator").is_none());
    }

    #[gpui::test]
    fn a_controlled_order_reports_but_keeps_the_owner_order(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, |log| list(log).order(keys_of(&["c", "a", "b"])));
        assert_eq!(rendered(), ["c", "a", "b"]);
        tab(cx);
        tap(cx, "space");
        keys(cx, "down");
        tap(cx, "space");
        assert_eq!(*log.borrow(), [keys_of(&["a", "c", "b"])]);
        assert_eq!(rendered(), ["c", "a", "b"]);
    }

    #[gpui::test]
    fn a_disabled_list_cannot_be_lifted_or_dragged_and_exposes_listbox_roles(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, |log| list(log).disabled(true));
        press(cx, "list-item-a");
        tab(cx);
        tap(cx, "space");
        keys(cx, "down");
        assert_eq!(rendered(), ["a", "b", "c"]);
        assert!(log.borrow().is_empty());
        assert_eq!(mark("list").label, "ListBox");
        assert_eq!(mark("list-item-a").label, "ListBoxOption");
    }
}
