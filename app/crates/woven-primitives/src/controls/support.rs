use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, EntityId, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyboardButton, Pixels, SharedString, Stateful, Subscription,
    Window,
};

use crate::foundation::bind::{Bound, keyed};
use crate::foundation::collection::Key;
use crate::foundation::roving::RovingFocus;
use crate::foundation::theme::Theme;
use crate::text::{TextEvent, TextInput};

pub type RenderFn<S> = Rc<dyn Fn(&S, &mut Window, &mut App) -> AnyElement>;
pub type Callback<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl ControlSize {
    pub fn height(self, theme: &Theme) -> Pixels {
        match self {
            ControlSize::Sm => theme.size.control_sm,
            ControlSize::Md => theme.size.control,
            ControlSize::Lg => theme.size.control_lg,
        }
    }

    pub fn text(self, theme: &Theme) -> Pixels {
        match self {
            ControlSize::Sm => theme.text.sm,
            ControlSize::Md => theme.text.ui,
            ControlSize::Lg => theme.text.lg,
        }
    }

    pub fn pad(self, theme: &Theme) -> Pixels {
        match self {
            ControlSize::Sm => theme.space.md,
            ControlSize::Md => theme.space.lg,
            ControlSize::Lg => theme.space.xl,
        }
    }
}

pub fn render_fn<S: 'static, E: IntoElement>(
    f: impl Fn(&S, &mut Window, &mut App) -> E + 'static,
) -> RenderFn<S> {
    Rc::new(move |snap, window, cx| f(snap, window, cx).into_any_element())
}

pub fn focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    keyed(id, "focus", window, cx, |_, cx| {
        cx.focus_handle().tab_stop(true)
    })
    .read(cx)
    .clone()
}

pub fn focusable(el: Stateful<Div>, focus: &FocusHandle, disabled: bool) -> Stateful<Div> {
    match disabled {
        true => el,
        false => el.track_focus(focus),
    }
}

pub fn latest<T: Clone + PartialEq + 'static>(bound: &Bound<T>, cx: &App) -> T {
    match bound.is_controlled() {
        true => bound.get().clone(),
        false => bound.slot().read(cx).clone(),
    }
}

pub fn by_enter(click: &ClickEvent) -> bool {
    matches!(click, ClickEvent::Keyboard(key) if key.button == KeyboardButton::Enter)
}

pub fn snap_step(value: f64, min: f64, max: f64, step: f64) -> f64 {
    let value = value.clamp(min, max);
    if step <= 0. {
        return value;
    }
    let steps = ((value - min) / step).round();
    let snapped = min + steps * step;
    let decimals = decimals(step);
    let scale = 10f64.powi(decimals as i32);
    ((snapped * scale).round() / scale).clamp(min, max)
}

pub fn decimals(step: f64) -> usize {
    let mut scaled = step.abs();
    let mut places = 0;
    while places < 10 && (scaled - scaled.round()).abs() > 1e-9 {
        scaled *= 10.;
        places += 1;
    }
    places
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub key: Key,
    pub label: SharedString,
    pub disabled: bool,
}

impl Choice {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>, disabled: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled,
        }
    }
}

pub fn child_id(root: &ElementId, key: &Key) -> ElementId {
    ElementId::NamedChild(Arc::new(root.clone()), key.clone())
}

pub fn roving(
    id: &ElementId,
    choices: &[Choice],
    disabled: bool,
    current: Option<&Key>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<RovingFocus> {
    let roving = keyed(id, "roving", window, cx, |_, _| RovingFocus::new());
    roving.update(cx, |roving, _| {
        let same = roving.keys().len() == choices.len()
            && (roving.keys().iter().zip(choices)).all(|(key, choice)| {
                *key == choice.key && roving.is_disabled(key) == (disabled || choice.disabled)
            });
        if !same {
            roving.set_items(
                (choices.iter()).map(|choice| (choice.key.clone(), disabled || choice.disabled)),
            );
        }
        roving.sync_focus(window);
        if let Some(current) = current
            && !roving.contains_focused(window)
            && roving.current() != Some(current)
        {
            roving.set_current(current);
        }
    });
    roving
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rove {
    Step(isize),
    First,
    Last,
}

pub fn rove(
    roving: &Entity<RovingFocus>,
    to: Rove,
    window: &mut Window,
    cx: &mut App,
) -> Option<Key> {
    let next = roving.read_with(cx, |roving, _| match to {
        Rove::Step(delta) => roving.step(delta, true),
        Rove::First => roving.first(),
        Rove::Last => roving.last(),
    })?;
    roving.update(cx, |roving, cx| {
        roving.go(&next, window, cx);
        cx.notify();
    });
    Some(next)
}

pub fn rove_on<A: gpui::Action>(
    el: Stateful<Div>,
    roving: &Entity<RovingFocus>,
    to: Rove,
) -> Stateful<Div> {
    let roving = roving.clone();
    el.on_action(move |_: &A, window, cx| {
        rove(&roving, to, window, cx);
    })
}

pub fn focus_input(input: &Entity<TextInput>, window: &mut Window, cx: &mut App) {
    let (handle, disabled) = {
        let input = input.read(cx);
        (input.focus_handle(cx), input.disabled())
    };
    if !disabled {
        window.focus(&handle, cx);
    }
}

pub fn roving_handle(roving: &Entity<RovingFocus>, key: &Key, cx: &mut App) -> FocusHandle {
    roving.update(cx, |roving, cx| roving.handle(key, cx))
}

pub fn go(roving: &Entity<RovingFocus>, key: &Key, window: &mut Window, cx: &mut App) {
    roving.update(cx, |roving, cx| {
        roving.go(key, window, cx);
        cx.notify();
    });
}

pub fn ordered(order: &[Choice], keep: impl Fn(&Key) -> bool) -> Vec<Key> {
    (order.iter())
        .filter(|choice| keep(&choice.key))
        .map(|choice| choice.key.clone())
        .collect()
}

#[derive(Default)]
pub struct TextHooks {
    pub on_change: Option<Callback<SharedString>>,
    pub on_submit: Option<Callback<SharedString>>,
    pub on_cancel: Option<Callback<SharedString>>,
    pub on_blur: Option<Callback<SharedString>>,
}

#[derive(Default)]
struct TextWiring {
    hooks: Rc<RefCell<TextHooks>>,
    input: Option<EntityId>,
    _subscription: Option<Subscription>,
}

pub fn text_input(
    id: &ElementId,
    hoisted: Option<&Entity<TextInput>>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<TextInput> {
    match hoisted {
        Some(input) => input.clone(),
        None => keyed(id, "input", window, cx, TextInput::new),
    }
}

pub fn wire_text(
    id: &ElementId,
    input: &Entity<TextInput>,
    hooks: TextHooks,
    window: &mut Window,
    cx: &mut App,
) {
    let wiring = keyed(id, "text-wiring", window, cx, |_, _| TextWiring::default());
    let (shared, wired) = wiring.read_with(cx, |wiring, _| {
        (
            wiring.hooks.clone(),
            wiring.input == Some(input.entity_id()),
        )
    });
    *shared.borrow_mut() = hooks;
    if wired {
        return;
    }
    let subscription = window.subscribe(input, cx, move |input, event: &TextEvent, window, cx| {
        if matches!(event, TextEvent::Focused | TextEvent::Blurred) {
            window.refresh();
        }
        let hook = {
            let hooks = shared.borrow();
            match event {
                TextEvent::Changed => hooks.on_change.clone(),
                TextEvent::Submitted => hooks.on_submit.clone(),
                TextEvent::Cancelled => hooks.on_cancel.clone(),
                TextEvent::Blurred => hooks.on_blur.clone(),
                TextEvent::Focused => None,
            }
        };
        if let Some(hook) = hook {
            let text = SharedString::from(input.read(cx).text().to_string());
            hook(&text, window, cx);
        }
    });
    let entity = input.entity_id();
    wiring.update(cx, |wiring, _| {
        wiring.input = Some(entity);
        wiring._subscription = Some(subscription);
    });
}
