use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
};

use crate::controls::support::{RenderFn, focusable, render_fn};
use crate::foundation::a11y::node;
use crate::foundation::focus::focus_handle;
use crate::foundation::modality::focus_ring;
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::styling::Styling;
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkPart {}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkSnapshot {
    pub disabled: bool,
    pub underline: bool,
    pub href: Option<SharedString>,
}

#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    label: Option<SharedString>,
    href: Option<SharedString>,
    disabled: bool,
    underline: bool,
    on_press: Option<OnPress>,
    render: Option<RenderFn<LinkSnapshot>>,
    styling: Styling<LinkSnapshot, LinkPart>,
}

impl_primitive!(Link {
    snapshot: LinkSnapshot,
    part: LinkPart
});

impl Link {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            href: None,
            disabled: false,
            underline: false,
            on_press: None,
            render: None,
            styling: Styling::new(),
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn underline(mut self, underline: bool) -> Self {
        self.underline = underline;
        self
    }

    pub fn on_press(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    pub fn render<E: IntoElement>(
        mut self,
        f: impl Fn(&LinkSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render = Some(render_fn(f));
        self
    }
}

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let snap = LinkSnapshot {
            disabled: self.disabled,
            underline: self.underline,
            href: self.href.clone(),
        };
        let focus = focus_handle(&self.id, window, cx);
        let press = self.on_press.unwrap_or_else(|| Rc::new(|_, _, _| {}));
        let root = node(self.id.clone(), Role::Link)
            .when_some(self.label.clone(), |el, label| el.aria_label(label))
            .when_some(self.href, |el, href| el.aria_value(href));
        let root = focusable(root, &focus, self.disabled);
        let root = pressable(root, self.disabled, None, press, cx);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        match self.render {
            Some(render) => root.child(render(&snap, window, cx)),
            None => root.children(self.label),
        }
    }
}

fn themed_root(el: Stateful<Div>, snap: &LinkSnapshot, theme: &Theme) -> Stateful<Div> {
    let color = match snap.disabled {
        true => theme.color.text_disabled,
        false => theme.color.accent,
    };
    focus_ring(el, theme)
        .flex_none()
        .rounded(theme.radius.sm)
        .text_size(theme.text.ui)
        .text_color(color)
        .when(snap.underline, |el| el.underline())
        .when(!snap.disabled && !snap.underline, |el| {
            el.hover(|el| el.underline())
        })
}
