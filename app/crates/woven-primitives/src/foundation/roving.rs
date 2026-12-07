use std::collections::HashMap;

use gpui::{Action, App, Div, Entity, FocusHandle, InteractiveElement, Stateful, Window};

use crate::foundation::collection::Key;

#[derive(Default)]
pub struct RovingFocus {
    handles: HashMap<Key, FocusHandle>,
    order: Vec<Key>,
    disabled: Vec<Key>,
    current: Option<Key>,
}

impl RovingFocus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn current(&self) -> Option<&Key> {
        self.current.as_ref()
    }

    pub fn keys(&self) -> &[Key] {
        &self.order
    }

    pub fn is_disabled(&self, key: &Key) -> bool {
        self.disabled.contains(key)
    }

    fn enabled(&self, key: &Key) -> bool {
        self.order.contains(key) && !self.is_disabled(key)
    }

    pub fn stop(&self) -> Option<&Key> {
        (self.current.as_ref())
            .filter(|key| self.enabled(key))
            .or_else(|| self.order.iter().find(|key| !self.is_disabled(key)))
    }

    pub fn is_stop(&self, key: &Key) -> bool {
        self.stop() == Some(key)
    }

    pub fn set_items(&mut self, items: impl IntoIterator<Item = (Key, bool)>) {
        let before = self.current.as_ref().and_then(|key| self.position(key));
        let (order, disabled): (Vec<_>, Vec<_>) = items
            .into_iter()
            .map(|(key, off)| (key.clone(), off.then_some(key)))
            .unzip();
        self.order = order;
        self.disabled = disabled.into_iter().flatten().collect();
        self.handles.retain(|key, _| self.order.contains(key));
        if self.current.as_ref().is_some_and(|key| !self.enabled(key)) {
            self.current = self.fallback(before);
        }
        self.sync_stops();
    }

    pub fn retain(&mut self, keep: &[Key]) {
        let items: Vec<(Key, bool)> = (self.order.iter())
            .filter(|key| keep.contains(key))
            .map(|key| (key.clone(), self.is_disabled(key)))
            .collect();
        self.set_items(items);
    }

    pub fn prune(&mut self, gone: &Key) {
        let keep: Vec<Key> = self
            .order
            .iter()
            .filter(|key| *key != gone)
            .cloned()
            .collect();
        self.retain(&keep);
    }

    fn position(&self, key: &Key) -> Option<usize> {
        self.order.iter().position(|item| item == key)
    }

    fn fallback(&self, before: Option<usize>) -> Option<Key> {
        let from = before.unwrap_or(0).min(self.order.len());
        (self.order[from..].iter())
            .chain(self.order[..from].iter().rev())
            .find(|key| !self.is_disabled(key))
            .cloned()
    }

    pub fn set_current(&mut self, key: &Key) -> bool {
        if self.is_disabled(key) {
            return false;
        }
        if !self.order.contains(key) {
            self.order.push(key.clone());
        }
        self.current = Some(key.clone());
        self.sync_stops();
        true
    }

    pub fn step(&self, delta: isize, wrap: bool) -> Option<Key> {
        let len = self.order.len() as isize;
        if len == 0 {
            return None;
        }
        let mut at = self.stop().and_then(|key| self.position(key))? as isize;
        for _ in 0..len {
            at += delta.signum();
            if wrap {
                at = at.rem_euclid(len);
            } else if !(0..len).contains(&at) {
                return None;
            }
            let key = &self.order[at as usize];
            if !self.is_disabled(key) {
                return Some(key.clone());
            }
        }
        None
    }

    pub fn first(&self) -> Option<Key> {
        self.order
            .iter()
            .find(|key| !self.is_disabled(key))
            .cloned()
    }

    pub fn last(&self) -> Option<Key> {
        self.order
            .iter()
            .rev()
            .find(|key| !self.is_disabled(key))
            .cloned()
    }

    fn sync_stops(&mut self) {
        let stop = self.stop().cloned();
        for (key, handle) in self.handles.iter_mut() {
            let on = stop.as_ref() == Some(key);
            if handle.tab_stop != on {
                *handle = handle.clone().tab_stop(on);
            }
        }
    }

    pub fn handle(&mut self, key: &Key, cx: &mut App) -> FocusHandle {
        if !self.order.contains(key) {
            self.order.push(key.clone());
        }
        let on = self.is_stop(key);
        let handle =
            (self.handles.entry(key.clone())).or_insert_with(|| cx.focus_handle().tab_stop(on));
        if handle.tab_stop != on {
            *handle = handle.clone().tab_stop(on);
        }
        handle.clone()
    }

    pub fn item(&mut self, key: &Key, el: Stateful<Div>, cx: &mut App) -> Stateful<Div> {
        let handle = self.handle(key, cx);
        el.track_focus(&handle)
    }

    pub fn focused(&self, window: &Window) -> Option<&Key> {
        (self.handles.iter())
            .find(|(_, handle)| handle.is_focused(window))
            .map(|(key, _)| key)
    }

    pub fn sync_focus(&mut self, window: &Window) -> bool {
        let Some(key) = self.focused(window).cloned() else {
            return false;
        };
        if self.current.as_ref() == Some(&key) {
            return false;
        }
        self.set_current(&key)
    }

    pub fn contains_focused(&self, window: &Window) -> bool {
        self.focused(window).is_some()
    }

    pub fn go(&mut self, to: &Key, window: &mut Window, cx: &mut App) {
        if !self.set_current(to) {
            return;
        }
        let handle = self.handle(to, cx);
        window.focus(&handle, cx);
    }

    pub fn tab_stops(&self) -> usize {
        self.handles
            .values()
            .filter(|handle| handle.tab_stop)
            .count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rove {
    Step(isize),
    Clamp(isize),
    First,
    Last,
}

impl Rove {
    pub fn pick(self, roving: &RovingFocus) -> Option<Key> {
        match self {
            Rove::Step(delta) => roving.step(delta, true),
            Rove::Clamp(delta) => roving.step(delta, false),
            Rove::First => roving.first(),
            Rove::Last => roving.last(),
        }
    }
}

pub fn rove(
    roving: &Entity<RovingFocus>,
    pick: impl FnOnce(&RovingFocus) -> Option<Key>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Key> {
    roving.update(cx, |roving, _| roving.sync_focus(window));
    let next = pick(roving.read(cx))?;
    focus_key(roving, &next, window, cx);
    Some(next)
}

pub fn rove_on<A: Action>(
    el: Stateful<Div>,
    roving: &Entity<RovingFocus>,
    to: Rove,
) -> Stateful<Div> {
    let roving = roving.clone();
    el.on_action(move |_: &A, window, cx| {
        rove(&roving, |roving| to.pick(roving), window, cx);
    })
}

pub fn focus_key(roving: &Entity<RovingFocus>, key: &Key, window: &mut Window, cx: &mut App) {
    roving.update(cx, |roving, cx| {
        roving.go(key, window, cx);
        cx.notify();
    });
}

pub fn focused_key(roving: &Entity<RovingFocus>, window: &mut Window, cx: &mut App) -> Option<Key> {
    roving.update(cx, |roving, _| {
        roving.sync_focus(window);
        roving.focused(window).cloned()
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{
        AppContext, InteractiveElement, ParentElement, Role, Styled, TestAppContext, div, px,
    };

    use super::*;
    use crate::foundation::a11y::node;
    use crate::test_support::{focused_in, harness};

    fn tab(cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
    }

    fn key(name: &'static str) -> Key {
        Key::from(name)
    }

    fn items(names: &[(&'static str, bool)]) -> Vec<(Key, bool)> {
        names.iter().map(|(name, off)| (key(name), *off)).collect()
    }

    fn stops(roving: &mut RovingFocus, cx: &mut App) -> Vec<Key> {
        let keys = roving.keys().to_vec();
        keys.into_iter()
            .filter(|key| roving.handle(key, cx).tab_stop)
            .collect()
    }

    #[gpui::test]
    fn exactly_one_item_is_a_tab_stop_and_it_starts_at_the_first_enabled(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut roving = RovingFocus::new();
            roving.set_items(items(&[("a", true), ("b", false), ("c", false)]));
            assert_eq!(stops(&mut roving, cx), vec![key("b")]);
            assert_eq!(roving.tab_stops(), 1);
            assert!(roving.set_current(&key("c")));
            assert_eq!(stops(&mut roving, cx), vec![key("c")]);
            assert!(
                !roving.set_current(&key("a")),
                "a disabled key never takes the stop"
            );
            assert_eq!(stops(&mut roving, cx), vec![key("c")]);
        });
    }

    #[gpui::test]
    fn a_removed_current_key_hands_the_stop_to_its_neighbour(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut roving = RovingFocus::new();
            roving.set_items(items(&[("a", false), ("b", false), ("c", false)]));
            roving.set_current(&key("b"));
            stops(&mut roving, cx);
            roving.prune(&key("b"));
            assert_eq!(roving.current(), Some(&key("c")));
            assert_eq!(stops(&mut roving, cx), vec![key("c")]);
            roving.retain(&[key("a")]);
            assert_eq!(roving.current(), Some(&key("a")));
            assert_eq!(roving.tab_stops(), 1);
        });
    }

    #[gpui::test]
    fn a_current_key_that_becomes_disabled_falls_back_cleanly(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut roving = RovingFocus::new();
            roving.set_items(items(&[("a", false), ("b", false), ("c", false)]));
            roving.set_current(&key("c"));
            stops(&mut roving, cx);
            roving.set_items(items(&[("a", false), ("b", false), ("c", true)]));
            assert_eq!(roving.current(), Some(&key("b")));
            assert_eq!(stops(&mut roving, cx), vec![key("b")]);
            roving.set_items(items(&[("a", true), ("b", true), ("c", true)]));
            assert_eq!(roving.current(), None);
            assert_eq!(roving.tab_stops(), 0, "a fully disabled group has no stop");
        });
    }

    #[test]
    fn stepping_skips_disabled_items_and_wraps_only_when_asked() {
        let mut roving = RovingFocus::new();
        roving.set_items(items(&[("a", false), ("b", true), ("c", false)]));
        assert_eq!(roving.step(1, false), Some(key("c")));
        roving.set_current(&key("c"));
        assert_eq!(roving.step(1, false), None);
        assert_eq!(roving.step(1, true), Some(key("a")));
        assert_eq!(roving.step(-1, false), Some(key("a")));
        assert_eq!(roving.first(), Some(key("a")));
        assert_eq!(roving.last(), Some(key("c")));
    }

    #[gpui::test]
    fn tab_enters_the_group_at_its_current_item_and_leaves_after_one_stop(cx: &mut TestAppContext) {
        let roving = Rc::new(RefCell::new(RovingFocus::new()));
        roving
            .borrow_mut()
            .set_items(items(&[("a", false), ("b", false), ("c", false)]));
        roving.borrow_mut().set_current(&key("b"));
        let after = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let (group, outside) = (roving.clone(), after.clone());
        let cx = harness(cx, move |_, cx| {
            let mut group = group.borrow_mut();
            let row = ["a", "b", "c"]
                .map(|name| group.item(&key(name), node(name, Role::Button).size(px(20.)), cx));
            div().flex().children(row).child(
                node("after", Role::Button)
                    .track_focus(&outside)
                    .size(px(20.)),
            )
        });
        tab(cx);
        cx.update(|window, _| {
            assert_eq!(roving.borrow().focused(window), Some(&key("b")));
        });
        tab(cx);
        assert!(focused_in(cx, &after), "the group was a single tab stop");
        cx.update(|window, cx| roving.borrow_mut().go(&key("c"), window, cx));
        cx.run_until_parked();
        cx.update(|window, _| {
            let mut roving = roving.borrow_mut();
            assert_eq!(roving.focused(window), Some(&key("c")));
            assert!(!roving.sync_focus(window));
            assert_eq!(roving.tab_stops(), 1);
        });
    }

    #[gpui::test]
    fn focus_key_moves_focus_and_focused_key_syncs_the_stop_to_it(cx: &mut TestAppContext) {
        let roving = cx.update(|cx| cx.new(|_| RovingFocus::new()));
        roving.update(cx, |roving, _| {
            roving.set_items(items(&[("a", false), ("b", false), ("c", false)]))
        });
        let group = roving.clone();
        let cx = harness(cx, move |_, cx| {
            let row = ["a", "b", "c"].map(|name| {
                group.update(cx, |group, cx| {
                    group.item(&key(name), node(name, Role::Button).size(px(20.)), cx)
                })
            });
            div().flex().children(row)
        });
        assert_eq!(
            cx.update(|window, cx| focused_key(&roving, window, cx)),
            None
        );
        cx.update(|window, cx| focus_key(&roving, &key("c"), window, cx));
        cx.run_until_parked();
        assert_eq!(
            cx.update(|window, cx| focused_key(&roving, window, cx)),
            Some(key("c"))
        );
        cx.update(|window, cx| {
            let handle = roving.update(cx, |roving, cx| roving.handle(&key("a"), cx));
            window.focus(&handle, cx);
        });
        cx.run_until_parked();
        assert_eq!(
            cx.update(|window, cx| focused_key(&roving, window, cx)),
            Some(key("a"))
        );
        assert_eq!(
            cx.read(|cx| roving.read(cx).current().cloned()),
            Some(key("a"))
        );
        assert_eq!(cx.read(|cx| roving.read(cx).tab_stops()), 1);
    }
}
