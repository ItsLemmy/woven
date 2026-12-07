use std::rc::Rc;

use gpui::{App, AppContext, Context, ElementId, Entity, Window};

pub type Callback<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;
pub type OnChange<T> = Callback<T>;

pub struct Controlled<T> {
    value: Option<T>,
    default: T,
    on_change: Option<Callback<T>>,
}

impl<T: Clone + PartialEq + 'static> Controlled<T> {
    pub fn new(default: T) -> Self {
        Self {
            value: None,
            default,
            on_change: None,
        }
    }

    pub fn value(mut self, value: T) -> Self {
        self.value = Some(value);
        self
    }

    pub fn maybe_value(mut self, value: Option<T>) -> Self {
        self.value = value;
        self
    }

    pub fn default_value(mut self, default: T) -> Self {
        self.default = default;
        self
    }

    pub fn on_change(mut self, f: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn is_controlled(&self) -> bool {
        self.value.is_some()
    }

    pub fn bind(self, id: &ElementId, window: &mut Window, cx: &mut App) -> Bound<T> {
        let default = self.default;
        let slot = keyed(id, "value", window, cx, move |_, _| default);
        let (current, controlled) = match self.value {
            Some(value) => (value, true),
            None => (slot.read(cx).clone(), false),
        };
        Bound {
            current,
            slot,
            controlled,
            on_change: self.on_change,
        }
    }
}

impl<T: Clone + PartialEq + Default + 'static> Default for Controlled<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

#[derive(Clone)]
pub struct Bound<T> {
    current: T,
    slot: Entity<T>,
    controlled: bool,
    on_change: Option<Callback<T>>,
}

impl<T: Clone + PartialEq + 'static> Bound<T> {
    pub fn get(&self) -> &T {
        &self.current
    }

    pub fn is_controlled(&self) -> bool {
        self.controlled
    }

    pub fn slot(&self) -> &Entity<T> {
        &self.slot
    }

    pub fn latest(&self, cx: &App) -> T {
        match self.controlled {
            true => self.current.clone(),
            false => self.slot.read(cx).clone(),
        }
    }

    pub fn set(&self, next: T, window: &mut Window, cx: &mut App) {
        if self.controlled {
            if next == self.current {
                return;
            }
        } else {
            if *self.slot.read(cx) == next {
                return;
            }
            let stored = next.clone();
            self.slot.update(cx, |value, cx| {
                *value = stored;
                cx.notify();
            });
        }
        if let Some(on_change) = self.on_change.clone() {
            on_change(&next, window, cx);
        }
    }
}

pub fn keyed<S: 'static>(
    id: &ElementId,
    slot: &'static str,
    window: &mut Window,
    cx: &mut App,
    init: impl FnOnce(&mut Window, &mut Context<S>) -> S,
) -> Entity<S> {
    window.with_element_namespace(id.clone(), |window| {
        window.use_keyed_state(slot, cx, |window, cx| {
            created();
            init(window, cx)
        })
    })
}

fn created() {
    if crate::foundation::probe::enabled() {
        KEYED_CREATIONS.set(KEYED_CREATIONS.get() + 1);
    }
}

thread_local! {
    static KEYED_CREATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn keyed_creations() -> usize {
    KEYED_CREATIONS.get()
}

pub fn keyed_when<S: 'static>(
    id: &ElementId,
    slot: &'static str,
    want: bool,
    keep: impl FnOnce(&S, &App) -> bool,
    window: &mut Window,
    cx: &mut App,
    init: impl FnOnce(&mut Window, &mut Context<S>) -> S,
) -> Option<Entity<S>> {
    let view = window.current_view();
    window.with_element_namespace(id.clone(), |window| {
        window.with_global_id(slot.into(), |global_id, window| {
            window.with_element_state(global_id, |held: Option<Option<Entity<S>>>, window| {
                let held = held
                    .flatten()
                    .filter(|state| want || keep(state.read(cx), cx));
                let state = match (held, want) {
                    (Some(state), _) => Some(state),
                    (None, false) => None,
                    (None, true) => {
                        let state = cx.new(|cx| init(window, cx));
                        cx.observe(&state, move |_, cx| cx.notify(view)).detach();
                        created();
                        Some(state)
                    }
                };
                (state.clone(), state)
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui::{
        App, Context, ElementId, InteractiveElement, IntoElement, ParentElement, Render,
        RenderOnce, StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window,
        div, px,
    };

    use super::*;
    use crate::test_support::RenderCounter;

    #[derive(IntoElement)]
    struct Counter {
        id: ElementId,
        count: Controlled<u32>,
        bound: Rc<RefCell<Option<Bound<u32>>>>,
    }

    impl RenderOnce for Counter {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let bound = self.count.bind(&self.id, window, cx);
            *self.bound.borrow_mut() = Some(bound.clone());
            div()
                .id(self.id)
                .size(px(40.))
                .on_click(move |_, window, cx| bound.set(bound.get() + 1, window, cx))
        }
    }

    struct Host {
        controlled: Option<u32>,
        seen: Rc<RefCell<Vec<u32>>>,
        bound: Rc<RefCell<Option<Bound<u32>>>>,
        renders: RenderCounter,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.tick();
            let seen = self.seen.clone();
            let count = Controlled::new(3)
                .maybe_value(self.controlled)
                .on_change(move |value, _, _| seen.borrow_mut().push(*value));
            div().size_full().child(Counter {
                id: "counter".into(),
                count,
                bound: self.bound.clone(),
            })
        }
    }

    fn host(
        controlled: Option<u32>,
        cx: &mut TestAppContext,
    ) -> (gpui::Entity<Host>, &mut VisualTestContext) {
        cx.add_window_view(move |_, _| Host {
            controlled,
            seen: Rc::default(),
            bound: Rc::default(),
            renders: RenderCounter::default(),
        })
    }

    fn current(view: &gpui::Entity<Host>, cx: &mut VisualTestContext) -> u32 {
        cx.read(|cx| *view.read(cx).bound.borrow().as_ref().unwrap().get())
    }

    fn set(view: &gpui::Entity<Host>, value: u32, cx: &mut VisualTestContext) {
        let bound = cx.read(|cx| view.read(cx).bound.borrow().clone().unwrap());
        cx.update(|window, cx| bound.set(value, window, cx));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn uncontrolled_value_starts_at_default_and_keeps_what_was_set(cx: &mut TestAppContext) {
        let (view, cx) = host(None, cx);
        assert_eq!(current(&view, cx), 3);
        set(&view, 7, cx);
        assert_eq!(current(&view, cx), 7);
        assert_eq!(*cx.read(|cx| view.read(cx).seen.clone()).borrow(), [7]);
    }

    #[gpui::test]
    fn uncontrolled_value_survives_unrelated_rerenders(cx: &mut TestAppContext) {
        let (view, cx) = host(None, cx);
        set(&view, 9, cx);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(current(&view, cx), 9);
    }

    #[gpui::test]
    fn setting_an_uncontrolled_value_rerenders_the_owning_view(cx: &mut TestAppContext) {
        let (view, cx) = host(None, cx);
        let before = cx.read(|cx| view.read(cx).renders.count());
        set(&view, 4, cx);
        assert!(cx.read(|cx| view.read(cx).renders.count()) > before);
    }

    #[gpui::test]
    fn controlled_value_ignores_set_but_reports_the_change(cx: &mut TestAppContext) {
        let (view, cx) = host(Some(1), cx);
        set(&view, 2, cx);
        assert_eq!(current(&view, cx), 1);
        assert_eq!(*cx.read(|cx| view.read(cx).seen.clone()).borrow(), [2]);
    }

    #[gpui::test]
    fn controlled_value_follows_the_owner(cx: &mut TestAppContext) {
        let (view, cx) = host(Some(1), cx);
        view.update(cx, |host, cx| {
            host.controlled = Some(5);
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(current(&view, cx), 5);
    }

    #[gpui::test]
    fn setting_the_same_value_reports_nothing(cx: &mut TestAppContext) {
        let (view, cx) = host(None, cx);
        set(&view, 3, cx);
        let (controlled, cx) = host(Some(6), cx);
        set(&controlled, 6, cx);
        assert!(cx.read(|cx| view.read(cx).seen.borrow().is_empty()));
        assert!(cx.read(|cx| controlled.read(cx).seen.borrow().is_empty()));
    }

    #[gpui::test]
    fn on_change_runs_outside_the_slot_update(cx: &mut TestAppContext) {
        let read_inside = Rc::new(Cell::new(None));
        let (view, cx) = host(None, cx);
        let bound = cx.read(|cx| view.read(cx).bound.borrow().clone().unwrap());
        let slot = bound.slot().clone();
        let observed = read_inside.clone();
        let bound = Bound {
            on_change: Some(Rc::new(move |_: &u32, _: &mut Window, cx: &mut App| {
                observed.set(Some(*slot.read(cx)));
            })),
            ..bound
        };
        cx.update(|window, cx| bound.set(8, window, cx));
        assert_eq!(read_inside.get(), Some(8));
    }

    #[gpui::test]
    fn latest_reads_a_fresh_uncontrolled_write_before_the_next_frame(cx: &mut TestAppContext) {
        let (view, cx) = host(None, cx);
        let bound = cx.read(|cx| view.read(cx).bound.borrow().clone().unwrap());
        cx.update(|window, cx| {
            bound.set(bound.latest(cx) + 1, window, cx);
            bound.set(bound.latest(cx) + 1, window, cx);
            assert_eq!(*bound.get(), 3);
            assert_eq!(bound.latest(cx), 5);
        });
        let (controlled, cx) = host(Some(6), cx);
        let bound = cx.read(|cx| controlled.read(cx).bound.borrow().clone().unwrap());
        cx.update(|window, cx| {
            bound.set(9, window, cx);
            assert_eq!(bound.latest(cx), 6);
        });
    }

    #[gpui::test]
    fn clicking_drives_the_uncontrolled_value(cx: &mut TestAppContext) {
        let (view, cx) = host(None, cx);
        cx.simulate_click(gpui::point(px(10.), px(10.)), gpui::Modifiers::none());
        cx.simulate_click(gpui::point(px(10.), px(10.)), gpui::Modifiers::none());
        assert_eq!(current(&view, cx), 5);
    }

    #[derive(IntoElement)]
    struct TwoSlots {
        seen: Rc<RefCell<Vec<gpui::EntityId>>>,
    }

    impl RenderOnce for TwoSlots {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let a: ElementId = "a".into();
            let b: ElementId = "b".into();
            let first = keyed(&a, "open", window, cx, |_, _| false);
            let second = keyed(&a, "value", window, cx, |_, _| false);
            let third = keyed(&b, "open", window, cx, |_, _| false);
            self.seen.borrow_mut().extend([
                first.entity_id(),
                second.entity_id(),
                third.entity_id(),
            ]);
            div()
        }
    }

    struct SlotHost(Rc<RefCell<Vec<gpui::EntityId>>>);

    impl Render for SlotHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            TwoSlots {
                seen: self.0.clone(),
            }
        }
    }

    #[gpui::test]
    fn keyed_slots_are_distinct_per_id_and_name_and_stable_across_frames(cx: &mut TestAppContext) {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let recorded = seen.clone();
        let (view, cx) = cx.add_window_view(move |_, _| SlotHost(recorded));
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let seen = seen.borrow();
        assert_eq!(seen.len(), 6);
        let (first, second) = seen.split_at(3);
        assert_eq!(first, second);
        assert_ne!(first[0], first[1]);
        assert_ne!(first[0], first[2]);
        assert_ne!(first[1], first[2]);
    }

    struct Lazy {
        want: Rc<Cell<bool>>,
        busy: Rc<Cell<bool>>,
        seen: Rc<RefCell<Vec<Option<gpui::EntityId>>>>,
    }

    impl Render for Lazy {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let busy = self.busy.clone();
            let id: ElementId = "lazy".into();
            let state = keyed_when(
                &id,
                "state",
                self.want.get(),
                move |_: &u32, _| busy.get(),
                window,
                cx,
                |_, _| 0u32,
            );
            self.seen
                .borrow_mut()
                .push(state.map(|state| state.entity_id()));
            div()
        }
    }

    #[gpui::test]
    fn keyed_when_creates_only_when_wanted_and_drops_once_idle(cx: &mut TestAppContext) {
        let (want, busy) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let lazy = Lazy {
            want: want.clone(),
            busy: busy.clone(),
            seen: seen.clone(),
        };
        let (view, cx) = cx.add_window_view(move |_, _| lazy);
        let frame = |cx: &mut VisualTestContext| {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            *seen.borrow().last().unwrap()
        };
        assert_eq!(frame(cx), None);
        want.set(true);
        let made = frame(cx).expect("a wanted state");
        assert_eq!(frame(cx), Some(made));
        want.set(false);
        busy.set(true);
        assert_eq!(frame(cx), Some(made), "a busy state was dropped");
        busy.set(false);
        assert_eq!(frame(cx), None);
        want.set(true);
        assert_ne!(frame(cx), Some(made), "a dropped state came back");
    }
}
