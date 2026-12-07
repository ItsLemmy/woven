use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, Stateful, Styled, Window, div, px,
};

use crate::foundation::a11y::{labelled, node};
use crate::foundation::bind::keyed;
use crate::foundation::motion::{Shake, shake};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShakeProps {
    pub on_error: bool,
    pub nonce: u64,
}

impl Default for ShakeProps {
    fn default() -> Self {
        Self {
            on_error: true,
            nonce: 0,
        }
    }
}

struct Failures {
    error: Option<SharedString>,
    nonce: u64,
    count: u64,
}

pub(crate) fn error_shake(
    id: &ElementId,
    props: &FieldProps,
    shake_props: ShakeProps,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let error = props.error.clone().filter(|_| props.invalid);
    let seen = keyed(id, "failures", window, cx, |_, _| Failures {
        error: error.clone(),
        nonce: shake_props.nonce,
        count: 0,
    });
    let trigger = seen.update(cx, |seen, _| {
        let appeared = shake_props.on_error && error.is_some() && seen.error != error;
        let bumped = seen.nonce != shake_props.nonce;
        seen.count += u64::from(appeared || bumped);
        seen.error = error;
        seen.nonce = shake_props.nonce;
        seen.count
    });
    let state = keyed(id, "shake", window, cx, |_, _| Shake::new());
    shake(&state, trigger, window, cx)
}

pub(crate) fn nudge(el: Stateful<Div>, offset: Pixels) -> Stateful<Div> {
    match offset == px(0.) {
        true => el,
        false => el.relative().left(offset),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldProps {
    pub label: Option<SharedString>,
    pub description: Option<SharedString>,
    pub error: Option<SharedString>,
    pub required: bool,
    pub invalid: bool,
    pub disabled: bool,
}

impl FieldProps {
    pub fn aria_label(&self) -> Option<SharedString> {
        let label = self.label.as_ref()?;
        Some(match self.required {
            true => format!("{label}, required").into(),
            false => label.clone(),
        })
    }

    pub fn aria_description(&self) -> Option<SharedString> {
        let error = self.error.as_ref().filter(|_| self.invalid);
        match (error, &self.description) {
            (Some(error), Some(description)) => Some(format!("{error}. {description}").into()),
            (Some(error), None) => Some(error.clone()),
            (None, description) => description.clone(),
        }
    }

    pub fn shows_error(&self) -> bool {
        self.invalid && self.error.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldPart {
    Label,
    Control,
    Description,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSnapshot {
    pub required: bool,
    pub invalid: bool,
    pub disabled: bool,
    pub focused: bool,
}

pub(crate) type Recipe<S> = fn(Stateful<Div>, &S, &Theme) -> Stateful<Div>;

type ControlFn = Rc<dyn Fn(&FieldProps, &mut Window, &mut App) -> AnyElement>;

#[derive(IntoElement)]
pub struct Field {
    id: ElementId,
    props: FieldProps,
    control: Option<ControlFn>,
    styling: Styling<FieldSnapshot, FieldPart>,
}

impl_primitive!(Field {
    snapshot: FieldSnapshot,
    part: FieldPart
});

impl Field {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            props: FieldProps::default(),
            control: None,
            styling: Styling::new(),
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.props.description = Some(description.into());
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.props.error = Some(error.into());
        self.props.invalid = true;
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.props.required = required;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.props.invalid = invalid;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.props.disabled = disabled;
        self
    }

    pub fn control<E: IntoElement>(
        mut self,
        f: impl Fn(&FieldProps, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.control = Some(Rc::new(move |props, window, cx| {
            f(props, window, cx).into_any_element()
        }));
        self
    }
}

pub(crate) struct Chrome<'a, S, P> {
    pub id: &'a ElementId,
    pub styling: &'a Styling<S, P>,
    pub snap: &'a S,
    pub props: &'a FieldProps,
}

pub(crate) fn label_part<S, P: Copy + PartialEq>(
    chrome: &Chrome<S, P>,
    part: P,
    recipe: Recipe<S>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Stateful<Div>> {
    let label = chrome.props.label.clone()?;
    let required = chrome.props.required.then_some(" *");
    let el = div().id(part_id(chrome.id, "label"));
    Some(
        chrome
            .styling
            .part(part, el, chrome.snap, recipe, window, cx)
            .child(label)
            .children(required),
    )
}

pub(crate) fn note_parts<S, P: Copy + PartialEq>(
    chrome: &Chrome<S, P>,
    parts: (P, P),
    recipes: (Recipe<S>, Recipe<S>),
    window: &mut Window,
    cx: &mut App,
) -> (Option<Stateful<Div>>, Option<Stateful<Div>>) {
    let description = chrome.props.description.clone().map(|text| {
        let el = div().id(part_id(chrome.id, "description"));
        (chrome.styling)
            .part(parts.0, el, chrome.snap, recipes.0, window, cx)
            .child(text)
    });
    let error = (chrome.props.error.clone())
        .filter(|_| chrome.props.invalid)
        .map(|text| {
            let el = div().id(part_id(chrome.id, "error"));
            (chrome.styling)
                .part(parts.1, el, chrome.snap, recipes.1, window, cx)
                .child(text)
        });
    (description, error)
}

impl RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let snap = FieldSnapshot {
            required: self.props.required,
            invalid: self.props.invalid,
            disabled: self.props.disabled,
            focused: false,
        };
        let root = labelled(
            node(self.id.clone(), Role::Group),
            self.props.aria_label(),
            self.props.aria_description(),
        );
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let chrome = Chrome {
            id: &self.id,
            styling: &self.styling,
            snap: &snap,
            props: &self.props,
        };
        let label = label_part(&chrome, FieldPart::Label, themed_label, window, cx);
        let (description, error) = note_parts(
            &chrome,
            (FieldPart::Description, FieldPart::Error),
            (themed_description, themed_error),
            window,
            cx,
        );
        let control = self.control.map(|control| {
            let el = div().id(part_id(&self.id, "control"));
            self.styling
                .part(FieldPart::Control, el, &snap, |el, _, _| el, window, cx)
                .child(control(&self.props, window, cx))
        });
        root.children(label)
            .children(control)
            .children(description)
            .children(error)
    }
}

pub(crate) fn themed_root<S>(el: Stateful<Div>, _: &S, theme: &Theme) -> Stateful<Div> {
    el.flex().flex_col().gap(theme.space.xs)
}

pub(crate) fn themed_label<S>(el: Stateful<Div>, _: &S, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .text_size(theme.text.sm)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text)
}

pub(crate) fn themed_description<S>(el: Stateful<Div>, _: &S, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
}

pub(crate) fn themed_error<S>(el: Stateful<Div>, _: &S, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.sm).text_color(theme.color.danger)
}

pub(crate) fn dimmed(el: Stateful<Div>, disabled: bool) -> Stateful<Div> {
    el.when(disabled, |el| el.opacity(0.45))
}
