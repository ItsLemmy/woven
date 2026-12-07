use std::any::TypeId;
use std::collections::{HashMap, VecDeque};
use std::rc::{Rc, Weak};

use gpui::{AnyEntity, App, AppContext, Context, Entity, EntityId, Global, Window, WindowId};

use crate::foundation::dismiss::{By, Close, DismissStack, Escape, LayerId, Why};
use crate::foundation::hover_intent::HoverGroup;
use crate::foundation::overlay::{InWindowHost, OverlayHost};
use crate::foundation::theme::Theme;

#[derive(Default)]
struct Registry {
    windows: HashMap<WindowId, Entity<WindowUi>>,
}

impl Global for Registry {}

pub(crate) fn install(cx: &mut App) {
    if cx.has_global::<Registry>() {
        return;
    }
    cx.set_global(Registry::default());
    cx.on_window_closed(|cx, closed| forget(closed, cx))
        .detach();
}

fn forget(closed: WindowId, cx: &mut App) {
    let Some(ui) = cx.global_mut::<Registry>().windows.remove(&closed) else {
        return;
    };
    let home = ui.read(cx).home == Some(closed);
    let children = ui.update(cx, |ui, _| match home {
        true => std::mem::take(&mut ui.adopted),
        false => {
            ui.adopted.retain(|child| *child != closed);
            Vec::new()
        }
    });
    let registry = cx.global_mut::<Registry>();
    for child in children {
        if registry.windows.get(&child) == Some(&ui) {
            registry.windows.remove(&child);
        }
    }
}

pub fn defer_update<T: 'static>(
    entity: &Entity<T>,
    window: &mut Window,
    cx: &mut App,
    f: impl FnOnce(&mut T, &mut Context<T>) + 'static,
) {
    let entity = entity.clone();
    window.defer(cx, move |_, cx| entity.update(cx, f));
}

pub fn defer_notify<T: 'static>(entity: &Entity<T>, window: &mut Window, cx: &mut App) {
    defer_update(entity, window, cx, |_, cx| cx.notify());
}

pub struct KeyCapture {
    _alive: Rc<()>,
}

pub struct WindowUi {
    home: Option<WindowId>,
    adopted: Vec<WindowId>,
    layers: DismissStack,
    host: Rc<dyn OverlayHost>,
    tooltips: HoverGroup,
    composing: Option<EntityId>,
    theme: Option<Rc<Theme>>,
    slots: HashMap<TypeId, AnyEntity>,
    closes: VecDeque<(LayerId, Close)>,
    captures: Vec<Weak<()>>,
}

pub const CLOSE_LOG: usize = 32;

impl WindowUi {
    fn new() -> Self {
        Self {
            home: None,
            adopted: Vec::new(),
            layers: DismissStack::default(),
            host: Rc::new(InWindowHost),
            tooltips: HoverGroup::default(),
            composing: None,
            theme: None,
            slots: HashMap::new(),
            closes: VecDeque::new(),
            captures: Vec::new(),
        }
    }

    pub fn of(window: &Window, cx: &mut App) -> Entity<WindowUi> {
        install(cx);
        let id = window.window_handle().window_id();
        if let Some(ui) = cx.global::<Registry>().windows.get(&id) {
            return ui.clone();
        }
        let ui = cx.new(|_| WindowUi {
            home: Some(id),
            ..WindowUi::new()
        });
        cx.global_mut::<Registry>().windows.insert(id, ui.clone());
        ui
    }

    pub fn try_of(window: &Window, cx: &App) -> Option<Entity<WindowUi>> {
        Self::for_id(window.window_handle().window_id(), cx)
    }

    pub fn for_id(id: WindowId, cx: &App) -> Option<Entity<WindowUi>> {
        cx.try_global::<Registry>()?.windows.get(&id).cloned()
    }

    pub fn adopt(child: WindowId, parent: &Entity<WindowUi>, cx: &mut App) {
        install(cx);
        if parent.read(cx).home == Some(child) {
            return;
        }
        Self::release(child, cx);
        parent.update(cx, |ui, _| ui.adopted.push(child));
        cx.global_mut::<Registry>()
            .windows
            .insert(child, parent.clone());
    }

    pub fn release(child: WindowId, cx: &mut App) {
        let Some(ui) = Self::for_id(child, cx) else {
            return;
        };
        if ui.read(cx).home == Some(child) {
            return;
        }
        ui.update(cx, |ui, _| ui.adopted.retain(|each| *each != child));
        cx.global_mut::<Registry>().windows.remove(&child);
    }

    pub fn adopted(&self) -> &[WindowId] {
        &self.adopted
    }

    pub fn family_active(ui: &Entity<WindowUi>, cx: &App) -> bool {
        cx.active_window()
            .is_some_and(|active| Self::for_id(active.window_id(), cx).as_ref() == Some(ui))
    }

    pub fn escape(ui: &Entity<Self>, window: &mut Window, cx: &mut App) -> bool {
        let target = ui.update(cx, |ui, _| {
            if ui.composing() || ui.keys_captured() || ui.layers.is_empty() {
                return None;
            }
            let (layer, policy) = ui.layers.escape_target()?;
            Some((ui.layers.closer(layer)?, policy))
        });
        let Some((close, policy)) = target else {
            return false;
        };
        close(Close::new(Why::Escape, By::Keyboard), window, cx);
        matches!(policy, Escape::Consume)
    }

    pub fn capture_keys(&mut self) -> KeyCapture {
        self.captures.retain(|each| each.strong_count() > 0);
        let alive = Rc::new(());
        self.captures.push(Rc::downgrade(&alive));
        KeyCapture { _alive: alive }
    }

    pub fn keys_captured(&self) -> bool {
        self.captures.iter().any(|each| each.strong_count() > 0)
    }

    pub fn set_host(&mut self, host: Rc<dyn OverlayHost>) {
        self.host = host;
    }

    pub fn host(&self) -> Rc<dyn OverlayHost> {
        self.host.clone()
    }

    pub fn slot<T: 'static>(
        &mut self,
        cx: &mut Context<Self>,
        init: impl FnOnce(&mut Context<T>) -> T,
    ) -> Entity<T> {
        let key = TypeId::of::<T>();
        if let Some(found) = self
            .slots
            .get(&key)
            .and_then(|any| any.clone().downcast::<T>().ok())
        {
            return found;
        }
        let made = cx.new(init);
        self.slots.insert(key, made.clone().into_any());
        made
    }

    pub fn set_composing(&mut self, input: EntityId, composing: bool) {
        if composing {
            self.composing = Some(input);
        } else if self.composing == Some(input) {
            self.composing = None;
        }
    }

    pub fn clear_composing(input: EntityId, cx: &mut App) {
        let Some(registry) = cx.try_global::<Registry>() else {
            return;
        };
        let uis: Vec<_> = registry.windows.values().cloned().collect();
        for ui in uis {
            ui.update(cx, |ui, _| ui.set_composing(input, false));
        }
    }

    pub fn composing(&self) -> bool {
        self.composing.is_some()
    }

    pub fn layers(&mut self) -> &mut DismissStack {
        &mut self.layers
    }

    pub fn tooltips(&mut self) -> &mut HoverGroup {
        &mut self.tooltips
    }

    pub fn record_close(&mut self, layer: LayerId, close: Close) {
        if self.closes.len() == CLOSE_LOG {
            self.closes.pop_front();
        }
        self.closes.push_back((layer, close));
    }

    pub fn recent_closes(&self) -> impl Iterator<Item = &(LayerId, Close)> {
        self.closes.iter()
    }

    pub fn last_close(&self) -> Option<(LayerId, Close)> {
        self.closes.back().copied()
    }

    pub fn theme(&self) -> Option<Rc<Theme>> {
        self.theme.clone()
    }

    pub fn set_theme(&mut self, theme: Option<Rc<Theme>>) {
        self.theme = theme;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{
        Context, EntityId, IntoElement, Render, TestAppContext, VisualTestContext, Window, div,
    };

    use super::*;
    use crate::foundation::dismiss::{DismissOn, LayerBounds, LayerOptions};

    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    fn window(cx: &mut TestAppContext) -> VisualTestContext {
        let (_, window) = cx.add_window_view(|_, _| Blank);
        window.clone()
    }

    fn window_id(cx: &mut VisualTestContext) -> WindowId {
        cx.update(|window, _| window.window_handle().window_id())
    }

    #[gpui::test]
    fn window_ui_is_created_once_per_window_and_only_on_demand(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut first = window(cx);
        let mut second = window(cx);
        assert!(
            first
                .update(|window, cx| WindowUi::try_of(window, cx))
                .is_none()
        );
        let a = first.update(|window, cx| WindowUi::of(window, cx));
        let again = first.update(|window, cx| WindowUi::of(window, cx));
        let b = second.update(|window, cx| WindowUi::of(window, cx));
        assert_eq!(a.entity_id(), again.entity_id());
        assert_ne!(a.entity_id(), b.entity_id());
    }

    #[gpui::test]
    fn closing_a_window_forgets_its_window_ui(cx: &mut TestAppContext) {
        let mut first = window(cx);
        let id = window_id(&mut first);
        first.update(|window, cx| WindowUi::of(window, cx));
        assert!(cx.read(|cx| WindowUi::for_id(id, cx)).is_some());
        first.update(|window, _| window.remove_window());
        first.run_until_parked();
        assert!(cx.read(|cx| WindowUi::for_id(id, cx)).is_none());
    }

    #[gpui::test]
    fn an_adopted_window_shares_its_owners_window_ui(cx: &mut TestAppContext) {
        let mut owner = window(cx);
        let mut child = window(cx);
        let ui = owner.update(|window, cx| WindowUi::of(window, cx));
        let child_id = window_id(&mut child);
        cx.update(|cx| WindowUi::adopt(child_id, &ui, cx));
        let shared = child.update(|window, cx| WindowUi::of(window, cx));
        assert_eq!(shared.entity_id(), ui.entity_id());
    }

    #[gpui::test]
    fn deferred_updates_run_after_the_current_effect_and_notify_their_entity(
        cx: &mut TestAppContext,
    ) {
        let mut win = window(cx);
        let counter = win.update(|_, cx| cx.new(|_| 0u32));
        let notified = Rc::new(Cell::new(0));
        let seen = notified.clone();
        let _watch = win.update(|_, cx| cx.observe(&counter, move |_, _| seen.set(seen.get() + 1)));
        win.update(|window, cx| {
            defer_update(&counter, window, cx, |count, _| *count += 1);
            assert_eq!(*counter.read(cx), 0, "the update waits for the deferral");
            defer_notify(&counter, window, cx);
        });
        win.run_until_parked();
        assert_eq!(win.read(|cx| *counter.read(cx)), 1);
        assert_eq!(notified.get(), 1);
    }

    #[gpui::test]
    fn slots_hold_one_service_per_type(cx: &mut TestAppContext) {
        struct Toasts(u32);
        let made = Cell::new(0);
        let mut win = window(cx);
        let ui = win.update(|window, cx| WindowUi::of(window, cx));
        let (first, second) = win.update(|_, cx| {
            ui.update(cx, |ui, cx| {
                let first = ui.slot(cx, |_: &mut Context<Toasts>| {
                    made.set(made.get() + 1);
                    Toasts(made.get())
                });
                let second = ui.slot(cx, |_: &mut Context<Toasts>| {
                    made.set(made.get() + 1);
                    Toasts(made.get())
                });
                (first, second)
            })
        });
        assert_eq!(first.entity_id(), second.entity_id());
        assert_eq!(made.get(), 1);
        assert_eq!(win.read(|cx| first.read(cx).0), 1);
    }

    #[test]
    fn composing_belongs_to_the_input_that_started_it() {
        let mut ui = WindowUi::new();
        let one = EntityId::from(1u64);
        let two = EntityId::from(2u64);
        ui.set_composing(one, true);
        ui.set_composing(two, false);
        assert!(ui.composing());
        ui.set_composing(one, false);
        assert!(!ui.composing());
    }

    #[gpui::test]
    fn escape_with_no_layers_is_not_consumed(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut win = window(cx);
        let ui = win.update(|window, cx| WindowUi::of(window, cx));
        assert!(!win.update(|window, cx| WindowUi::escape(&ui, window, cx)));
        win.simulate_keystrokes("escape");
    }

    fn layer(closed: &Rc<Cell<u32>>) -> LayerOptions {
        let closed = closed.clone();
        LayerOptions {
            modal: false,
            dismiss_on: DismissOn::POPOVER,
            bounds: LayerBounds::default(),
            also_inside: Vec::new(),
            close: Rc::new(move |_, _, _| closed.set(closed.get() + 1)),
        }
    }

    #[gpui::test]
    fn two_windows_keep_separate_layer_stacks(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut first = window(cx);
        let mut second = window(cx);
        let a = first.update(|window, cx| WindowUi::of(window, cx));
        let b = second.update(|window, cx| WindowUi::of(window, cx));
        let closed = Rc::new(Cell::new(0));
        let _token = cx.update(|cx| a.update(cx, |ui, _| ui.layers().push(layer(&closed))));
        assert_eq!(cx.update(|cx| b.update(cx, |ui, _| ui.layers().len())), 0);
        second.simulate_keystrokes("escape");
        assert_eq!(closed.get(), 0);
        first.simulate_keystrokes("escape");
        assert_eq!(closed.get(), 1);
    }

    #[gpui::test]
    fn an_adopted_window_shares_its_owners_layer_stack(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut owner = window(cx);
        let mut child = window(cx);
        let ui = owner.update(|window, cx| WindowUi::of(window, cx));
        let child_id = window_id(&mut child);
        cx.update(|cx| WindowUi::adopt(child_id, &ui, cx));
        let closed = Rc::new(Cell::new(0));
        let _token = cx.update(|cx| ui.update(cx, |ui, _| ui.layers().push(layer(&closed))));
        let seen = child
            .update(|window, cx| WindowUi::of(window, cx).update(cx, |ui, _| ui.layers().len()));
        assert_eq!(seen, 1);
        child.simulate_keystrokes("escape");
        assert_eq!(closed.get(), 1);
    }

    #[gpui::test]
    fn a_live_key_capture_holds_escape_back_from_the_layers(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut win = window(cx);
        let ui = win.update(|window, cx| WindowUi::of(window, cx));
        let closed = Rc::new(Cell::new(0));
        let _token = cx.update(|cx| ui.update(cx, |ui, _| ui.layers().push(layer(&closed))));
        let capture = cx.update(|cx| ui.update(cx, |ui, _| ui.capture_keys()));
        assert!(cx.read(|cx| ui.read(cx).keys_captured()));
        win.simulate_keystrokes("escape");
        assert_eq!(closed.get(), 0);
        drop(capture);
        assert!(!cx.read(|cx| ui.read(cx).keys_captured()));
        win.simulate_keystrokes("escape");
        assert_eq!(closed.get(), 1);
    }

    #[test]
    fn the_close_log_keeps_only_the_latest_closes() {
        let mut ui = WindowUi::new();
        for n in 0..(CLOSE_LOG as u64 + 8) {
            ui.record_close(LayerId(n), Close::new(Why::Chosen, By::Pointer));
        }
        assert_eq!(ui.recent_closes().count(), CLOSE_LOG);
        assert_eq!(
            ui.recent_closes().next().map(|each| each.0),
            Some(LayerId(8))
        );
        assert_eq!(
            ui.last_close().map(|each| each.0),
            Some(LayerId(CLOSE_LOG as u64 + 7))
        );
    }
}
