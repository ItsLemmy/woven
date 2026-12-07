use std::rc::Rc;

use gpui::{
    Action, AnyElement, App, ClickEvent, Div, ElementId, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyboardButton, MouseButton, Pixels, SharedString, Stateful, Window,
};

use crate::foundation::bind::{Bound, keyed};
use crate::foundation::collection::Key;
use crate::foundation::motion::{Glide, glide};
use crate::foundation::roving::{Rove, RovingFocus, rove};
use crate::foundation::theme::Theme;

pub type RenderFn<S> = Rc<dyn Fn(&S, &mut Window, &mut App) -> AnyElement>;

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

pub fn focusable(el: Stateful<Div>, focus: &FocusHandle, disabled: bool) -> Stateful<Div> {
    match disabled {
        true => el,
        false => el.track_focus(focus),
    }
}

pub fn by_enter(click: &ClickEvent) -> bool {
    matches!(click, ClickEvent::Keyboard(key) if key.button == KeyboardButton::Enter)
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

pub fn roving_handle(roving: &Entity<RovingFocus>, key: &Key, cx: &mut App) -> FocusHandle {
    roving.update(cx, |roving, cx| roving.handle(key, cx))
}

pub fn ordered(order: &[Choice], keep: impl Fn(&Key) -> bool) -> Vec<Key> {
    (order.iter())
        .filter(|choice| keep(&choice.key))
        .map(|choice| choice.key.clone())
        .collect()
}

pub fn select_to(
    roving: &Entity<RovingFocus>,
    bound: Option<&Bound<Option<Key>>>,
    to: Rove,
    window: &mut Window,
    cx: &mut App,
) {
    if let (Some(key), Some(bound)) = (rove(roving, |roving| to.pick(roving), window, cx), bound) {
        bound.set(Some(key), window, cx);
    }
}

pub fn arrow<A: Action>(
    el: Stateful<Div>,
    roving: &Entity<RovingFocus>,
    bound: Option<&Bound<Option<Key>>>,
    to: Rove,
) -> Stateful<Div> {
    let (roving, bound) = (roving.clone(), bound.cloned());
    el.on_action(move |_: &A, window, cx| select_to(&roving, bound.as_ref(), to, window, cx))
}

struct Held(bool);

pub(crate) fn press_scale(
    root: Stateful<Div>,
    id: &ElementId,
    rest: f32,
    inert: bool,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, f32) {
    if inert || (rest - 1.).abs() < 1e-4 {
        return (root, 1.);
    }
    let held = keyed(id, "held", window, cx, |_, _| Held(false));
    let motion = keyed(id, "scale", window, cx, |_, _| Glide::new());
    let pressed = held.read(cx).0;
    let scale = glide(&motion, if pressed { rest } else { 1. }, window, cx);
    let (down, up, out) = (held.clone(), held.clone(), held);
    let set = |held: &Entity<Held>, value: bool, window: &mut Window, cx: &mut App| {
        if held.update(cx, |held, _| std::mem::replace(&mut held.0, value)) != value {
            window.refresh();
        }
    };
    let root = root
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            set(&down, true, window, cx)
        })
        .on_mouse_up(MouseButton::Left, move |_, window, cx| {
            set(&up, false, window, cx)
        })
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
            set(&out, false, window, cx)
        });
    (root, scale)
}
