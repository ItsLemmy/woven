use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::controls::support::{ControlSize, RenderFn, focusable, press_scale, render_fn};
use crate::foundation::a11y::{node, toggled};
use crate::foundation::bind::Controlled;
use crate::foundation::focus::focus_handle;
use crate::foundation::modality::focus_ring;
use crate::foundation::motion::{PRESS_SCALE, scaled};
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TogglePart {
    Icon,
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToggleSnapshot {
    pub pressed: bool,
    pub disabled: bool,
    pub size: ControlSize,
}

#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    pressed: Controlled<bool>,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    icon: Option<AnyElement>,
    size: ControlSize,
    disabled: bool,
    press_scale: f32,
    render: Option<RenderFn<ToggleSnapshot>>,
    styling: Styling<ToggleSnapshot, TogglePart>,
}

impl_primitive!(Toggle {
    snapshot: ToggleSnapshot,
    part: TogglePart
});

impl Toggle {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            pressed: Controlled::new(false),
            label: None,
            aria_label: None,
            icon: None,
            size: ControlSize::default(),
            disabled: false,
            press_scale: PRESS_SCALE,
            render: None,
            styling: Styling::new(),
        }
    }

    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = self.pressed.value(pressed);
        self
    }

    pub fn default_pressed(mut self, pressed: bool) -> Self {
        self.pressed = self.pressed.default_value(pressed);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.pressed = self.pressed.on_change(f);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn press_scale(mut self, scale: f32) -> Self {
        self.press_scale = scale;
        self
    }

    pub fn render<E: IntoElement>(
        mut self,
        f: impl Fn(&ToggleSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render = Some(render_fn(f));
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bound = self.pressed.bind(&self.id, window, cx);
        let snap = ToggleSnapshot {
            pressed: *bound.get(),
            disabled: self.disabled,
            size: self.size,
        };
        let focus = focus_handle(&self.id, window, cx);
        let flip: OnPress = Rc::new(move |_, window, cx| {
            let next = !bound.latest(cx);
            bound.set(next, window, cx);
        });
        let name = self.aria_label.or_else(|| self.label.clone());
        let root = node(self.id.clone(), Role::Button)
            .aria_toggled(toggled(Some(snap.pressed)))
            .when_some(name, |el, name| el.aria_label(name));
        let root = focusable(root, &focus, self.disabled);
        let root = pressable(root, self.disabled, None, flip, cx);
        let (root, scale) =
            press_scale(root, &self.id, self.press_scale, self.disabled, window, cx);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        if let Some(render) = self.render {
            return scaled(root.child(render(&snap, window, cx)), scale);
        }
        let icon = self.icon.map(|icon| {
            self.styling
                .part(
                    TogglePart::Icon,
                    div().id(part_id(&self.id, "icon")),
                    &snap,
                    themed_icon,
                    window,
                    cx,
                )
                .child(icon)
        });
        let label = self.label.map(|label| {
            self.styling
                .part(
                    TogglePart::Label,
                    div().id(part_id(&self.id, "label")),
                    &snap,
                    |el, _, _| el,
                    window,
                    cx,
                )
                .child(label)
        });
        scaled(root.children(icon).children(label), scale)
    }
}

pub(crate) fn themed_root(
    el: Stateful<Div>,
    snap: &ToggleSnapshot,
    theme: &Theme,
) -> Stateful<Div> {
    let (hover, pressed) = (theme.color.hover, theme.color.pressed);
    focus_ring(el, theme)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(theme.space.sm)
        .h(snap.size.height(theme))
        .min_w(snap.size.height(theme))
        .px(theme.space.md)
        .rounded(theme.radius.md)
        .text_size(snap.size.text(theme))
        .font_weight(theme.text.medium)
        .text_color(theme.color.text_muted)
        .when(snap.pressed, |el| {
            el.bg(theme.color.accent_soft)
                .text_color(theme.color.accent)
        })
        .when(snap.disabled, |el| el.opacity(0.45))
        .when(!snap.disabled && !snap.pressed, |el| {
            el.hover(move |el| el.bg(hover))
                .active(move |el| el.bg(pressed))
        })
}

fn themed_icon(el: Stateful<Div>, _: &ToggleSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .items_center()
        .justify_center()
        .size(theme.size.icon)
}
