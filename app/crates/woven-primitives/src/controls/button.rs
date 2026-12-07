use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Hsla, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Window, div, transparent_black,
};

use crate::controls::support::{ControlSize, RenderFn, focusable, press_scale, render_fn};
use crate::foundation::a11y::node;
use crate::foundation::focus::focus_handle;
use crate::foundation::modality::focus_ring;
use crate::foundation::motion::{PRESS_SCALE, scaled};
use crate::foundation::press::{
    OnPress, TriggerElement, TriggerWiring, admits, hit_slop_layer, pressable,
};
use crate::foundation::settling::Settling;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Solid,
    Soft,
    Outline,
    Ghost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonPart {
    Icon,
    Label,
    Spinner,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ButtonSnapshot {
    pub variant: ButtonVariant,
    pub size: ControlSize,
    pub disabled: bool,
    pub loading: bool,
    pub settling: bool,
    pub square: bool,
    pub expanded: Option<bool>,
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    icon: Option<AnyElement>,
    variant: ButtonVariant,
    size: ControlSize,
    disabled: bool,
    focusable_when_disabled: bool,
    loading: bool,
    square: bool,
    hit_slop: Pixels,
    press_scale: f32,
    settling: Option<Settling>,
    on_press: Option<OnPress>,
    wiring: Option<TriggerWiring>,
    render: Option<RenderFn<ButtonSnapshot>>,
    styling: Styling<ButtonSnapshot, ButtonPart>,
}

impl_primitive!(Button {
    snapshot: ButtonSnapshot,
    part: ButtonPart
});

impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            aria_label: None,
            icon: None,
            variant: ButtonVariant::default(),
            size: ControlSize::default(),
            disabled: false,
            focusable_when_disabled: false,
            loading: false,
            square: false,
            hit_slop: Pixels::ZERO,
            press_scale: PRESS_SCALE,
            settling: None,
            on_press: None,
            wiring: None,
            render: None,
            styling: Styling::new(),
        }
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

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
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

    pub fn focusable_when_disabled(mut self, focusable: bool) -> Self {
        self.focusable_when_disabled = focusable;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn hit_slop(mut self, slop: Pixels) -> Self {
        self.hit_slop = slop;
        self
    }

    pub fn press_scale(mut self, scale: f32) -> Self {
        self.press_scale = scale;
        self
    }

    pub fn settling(mut self, settling: &Settling) -> Self {
        self.settling = Some(settling.clone());
        self
    }

    pub fn on_press(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    pub fn render<E: IntoElement>(
        mut self,
        f: impl Fn(&ButtonSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render = Some(render_fn(f));
        self
    }

    pub(crate) fn square(mut self, square: bool) -> Self {
        self.square = square;
        self
    }

    pub(crate) fn with_styling(mut self, styling: Styling<ButtonSnapshot, ButtonPart>) -> Self {
        self.styling = styling;
        self
    }

    pub(crate) fn set_parts(
        &mut self,
        aria_label: Option<SharedString>,
        icon: Option<AnyElement>,
        settling: Option<Settling>,
        on_press: Option<OnPress>,
        wiring: Option<TriggerWiring>,
        render: Option<RenderFn<ButtonSnapshot>>,
    ) {
        self.aria_label = aria_label;
        self.icon = icon;
        self.settling = settling;
        self.on_press = on_press;
        self.wiring = wiring;
        self.render = render;
    }
}

impl TriggerElement for Button {
    fn wire(mut self, wiring: TriggerWiring) -> AnyElement {
        self.wiring = Some(wiring);
        self.into_any_element()
    }
}

pub(crate) fn wire_press(own: Option<OnPress>, wiring: Option<&TriggerWiring>) -> OnPress {
    let trigger = wiring.map(|wiring| wiring.on_press.clone());
    Rc::new(move |click, window, cx| {
        if let Some(own) = own.as_ref() {
            own(click, window, cx);
        }
        if let Some(trigger) = trigger.as_ref() {
            trigger(click, window, cx);
        }
    })
}

pub(crate) fn wire_rest(el: Stateful<Div>, wiring: Option<TriggerWiring>) -> Stateful<Div> {
    let Some(wiring) = wiring else {
        return el;
    };
    el.when_some(wiring.on_hover, |el, hover| {
        el.on_hover(move |hovered, window, cx| hover(hovered, window, cx))
    })
    .child(wiring.anchor.track())
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let blocked = !admits(false, self.settling.as_ref(), cx);
        let expanded = self.wiring.as_ref().and_then(|wiring| wiring.expanded);
        let snap = ButtonSnapshot {
            variant: self.variant,
            size: self.size,
            disabled: self.disabled,
            loading: self.loading,
            settling: blocked,
            square: self.square,
            expanded,
        };
        let focus = focus_handle(&self.id, window, cx);
        let press = wire_press(self.on_press, self.wiring.as_ref());
        let inert = self.disabled || self.loading;
        let name = self.aria_label.or_else(|| self.label.clone());
        let root = node(self.id.clone(), Role::Button)
            .when_some(name, |el, name| el.aria_label(name))
            .when_some(expanded, |el, expanded| el.aria_expanded(expanded));
        let root = focusable(root, &focus, self.disabled && !self.focusable_when_disabled);
        let root = pressable(root, inert, self.settling.as_ref(), press.clone(), cx);
        let root = match inert {
            true => root,
            false => hit_slop_layer(
                root,
                part_id(&self.id, "slop"),
                self.hit_slop,
                self.settling.as_ref(),
                press,
            ),
        };
        let root = wire_rest(root, self.wiring);
        let (root, scale) = press_scale(root, &self.id, self.press_scale, inert, window, cx);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        if let Some(render) = self.render {
            return scaled(root.child(render(&snap, window, cx)), scale);
        }
        let spinner = self.loading.then(|| {
            self.styling.part(
                ButtonPart::Spinner,
                div().id(part_id(&self.id, "spinner")),
                &snap,
                themed_spinner,
                window,
                cx,
            )
        });
        let icon = self.icon.filter(|_| !self.loading).map(|icon| {
            self.styling
                .part(
                    ButtonPart::Icon,
                    div().id(part_id(&self.id, "icon")),
                    &snap,
                    themed_icon,
                    window,
                    cx,
                )
                .child(icon)
        });
        let label = self.label.filter(|_| !self.square).map(|label| {
            self.styling
                .part(
                    ButtonPart::Label,
                    div().id(part_id(&self.id, "label")),
                    &snap,
                    themed_label,
                    window,
                    cx,
                )
                .child(label)
        });
        scaled(root.children(spinner).children(icon).children(label), scale)
    }
}

fn colors(variant: ButtonVariant, theme: &Theme) -> (Hsla, Hsla, Hsla) {
    let c = &theme.color;
    match variant {
        ButtonVariant::Solid => (c.accent, c.on_accent, c.accent),
        ButtonVariant::Soft => (c.accent_soft, c.accent, transparent_black()),
        ButtonVariant::Outline => (transparent_black(), c.text, c.border_strong),
        ButtonVariant::Ghost => (transparent_black(), c.text, transparent_black()),
    }
}

fn themed_root(el: Stateful<Div>, snap: &ButtonSnapshot, theme: &Theme) -> Stateful<Div> {
    let (bg, fg, border) = colors(snap.variant, theme);
    let height = snap.size.height(theme);
    let solid = snap.variant == ButtonVariant::Solid;
    let (hover, pressed) = (theme.color.hover, theme.color.pressed);
    let el = el
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(theme.space.sm)
        .h(height)
        .rounded(theme.radius.md)
        .border(theme.size.hairline)
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .text_size(snap.size.text(theme))
        .font_weight(theme.text.medium)
        .when(snap.square, |el| el.w(height))
        .when(!snap.square, |el| el.px(snap.size.pad(theme)));
    let live = !snap.disabled && !snap.loading && !snap.settling;
    focus_ring(el, theme)
        .when(snap.disabled, |el| el.opacity(0.45))
        .when(snap.loading || snap.settling, |el| el.opacity(0.7))
        .when(live && solid, |el| {
            el.hover(|el| el.opacity(0.92))
                .active(|el| el.opacity(0.82))
        })
        .when(live && !solid, |el| {
            el.hover(move |el| el.bg(hover))
                .active(move |el| el.bg(pressed))
        })
        .when(snap.expanded == Some(true) && !solid, |el| el.bg(pressed))
}

fn themed_icon(el: Stateful<Div>, _: &ButtonSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .items_center()
        .justify_center()
        .size(theme.size.icon)
}

fn themed_label(el: Stateful<Div>, _: &ButtonSnapshot, _: &Theme) -> Stateful<Div> {
    el.flex().items_center().whitespace_nowrap()
}

fn themed_spinner(el: Stateful<Div>, _: &ButtonSnapshot, theme: &Theme) -> Stateful<Div> {
    el.size(theme.size.icon_sm)
        .rounded_full()
        .border_2()
        .border_color(theme.color.text_muted)
        .opacity(0.8)
}
