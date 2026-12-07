use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyboardButton, Pixels, SharedString, Stateful, Window,
};

use crate::foundation::bind::keyed;
use crate::foundation::collection::Key;
use crate::foundation::roving::RovingFocus;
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
