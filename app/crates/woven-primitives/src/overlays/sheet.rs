use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
    div, px,
};

use crate::foundation::a11y::node;
use crate::foundation::bind::Callback;
use crate::foundation::dismiss::{By, Close, DismissOn, Why};
use crate::foundation::modal::Modal;
use crate::foundation::overlay::{FocusPolicy, OverlayCx};
use crate::foundation::placement::Side;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::press::{TriggerElement, TriggerWiring};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::overlays::support::{
    Content, Tone, TriggerFn, button, closer, content_fn, modal_surface, open_state, trigger_fn,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetPart {
    Title,
    Description,
    Body,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SheetSnapshot {
    pub open: bool,
    pub side: Side,
}

#[derive(IntoElement)]
pub struct Sheet {
    id: ElementId,
    trigger: Option<TriggerFn>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<Callback<bool>>,
    on_close: Option<Callback<Close>>,
    side: Side,
    size: Pixels,
    modal: bool,
    title: Option<SharedString>,
    description: Option<SharedString>,
    content: Option<Content>,
    styling: Styling<SheetSnapshot, SheetPart>,
}

impl_primitive!(Sheet {
    snapshot: SheetSnapshot,
    part: SheetPart
});

impl Sheet {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            open: None,
            default_open: false,
            on_open_change: None,
            on_close: None,
            side: Side::Right,
            size: px(320.),
            modal: true,
            title: None,
            description: None,
            content: None,
            styling: Styling::new(),
        }
    }

    pub fn trigger(mut self, trigger: impl TriggerElement + 'static) -> Self {
        self.trigger = Some(trigger_fn(trigger));
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_open_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(&Close, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn content<E: IntoElement>(
        mut self,
        f: impl Fn(&OverlayCx, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(content_fn(f));
        self
    }
}

struct Body {
    id: ElementId,
    title: Option<SharedString>,
    description: Option<SharedString>,
    content: Option<Content>,
    size: Pixels,
    snap: SheetSnapshot,
    styling: Styling<SheetSnapshot, SheetPart>,
}

impl RenderOnce for Sheet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = open_state(
            &self.id,
            self.open,
            self.default_open,
            self.on_open_change.clone(),
            window,
            cx,
        );
        let is_open = *open.get();
        let trigger = self.trigger.map(|trigger| {
            let show = open.clone();
            let wiring = TriggerWiring::new(move |_, window, cx| show.set(true, window, cx))
                .expanded(is_open)
                .anchor(AnchorHandle::keyed(&self.id, "trigger", window, cx));
            trigger(wiring)
        });
        let body = Rc::new(Body {
            id: self.id.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            content: self.content,
            size: self.size,
            snap: SheetSnapshot {
                open: is_open,
                side: self.side,
            },
            styling: self.styling,
        });
        let surface = body.clone();
        let (focus, dismiss_on) = match self.modal {
            true => (FocusPolicy::Trap, DismissOn::MODAL),
            false => (FocusPolicy::Take, DismissOn::POPOVER),
        };
        let modal = Modal::new(self.id.clone())
            .open(is_open)
            .role(Role::Dialog)
            .side(Some(self.side))
            .modal(self.modal)
            .scrim(self.modal)
            .focus(focus)
            .dismiss_on(dismiss_on)
            .on_close(closer(open, self.on_close))
            .surface(move |el, window, cx| {
                let el = el
                    .when_some(surface.title.clone(), |el, t| el.aria_label(t))
                    .when_some(surface.description.clone(), |el, d| el.aria_description(d));
                let el = match surface.snap.side {
                    Side::Left | Side::Right => el.w(surface.size),
                    Side::Top | Side::Bottom => el.h(surface.size),
                };
                surface
                    .styling
                    .root(el, &surface.snap, themed_surface, window, cx)
            })
            .content(move |ocx, window, cx| body.render(ocx, window, cx));
        div().children(trigger).child(modal)
    }
}

impl Body {
    fn render(&self, ocx: &OverlayCx, window: &mut Window, cx: &mut App) -> AnyElement {
        let (snap, styling) = (&self.snap, &self.styling);
        let title = self.title.clone().map(|title| {
            let el = node(part_id(&self.id, "title"), Role::Heading).child(title);
            styling.part(SheetPart::Title, el, snap, themed_title, window, cx)
        });
        let description = self.description.clone().map(|text| {
            let el = node(part_id(&self.id, "description"), Role::Paragraph).child(text);
            styling.part(
                SheetPart::Description,
                el,
                snap,
                themed_description,
                window,
                cx,
            )
        });
        let content = self.content.as_ref().map(|content| {
            let el = div()
                .id(part_id(&self.id, "body"))
                .child(content(ocx, window, cx));
            styling.part(SheetPart::Body, el, snap, themed_body, window, cx)
        });
        let theme = Theme::of(window, cx);
        let shut = ocx.close.clone();
        let close = button(part_id(&self.id, "close"), "✕", Tone::Plain, &theme)
            .aria_label("Close")
            .on_click(move |click: &ClickEvent, window, cx| {
                shut.close(Close::new(Why::CloseCommand, By::of(click)), window, cx)
            });
        let close = styling.part(SheetPart::Close, close, snap, themed_close, window, cx);
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .children(title)
            .children(description)
            .children(content)
            .child(close)
            .into_any_element()
    }
}

fn themed_surface(el: Stateful<Div>, snap: &SheetSnapshot, theme: &Theme) -> Stateful<Div> {
    let el = modal_surface(el, theme)
        .p(theme.space.xxl)
        .gap(theme.space.md);
    match snap.side {
        Side::Left => el.border_0().border_r_1(),
        Side::Right => el.border_0().border_l_1(),
        Side::Top => el.border_0().border_b_1(),
        Side::Bottom => el.border_0().border_t_1(),
    }
}

fn themed_title(el: Stateful<Div>, _: &SheetSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.title)
        .font_weight(theme.text.strong)
        .pr(theme.space.xxl)
}

fn themed_description(el: Stateful<Div>, _: &SheetSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_color(theme.color.text_muted)
}

fn themed_body(el: Stateful<Div>, _: &SheetSnapshot, theme: &Theme) -> Stateful<Div> {
    el.mt(theme.space.md).flex_1()
}

fn themed_close(el: Stateful<Div>, _: &SheetSnapshot, theme: &Theme) -> Stateful<Div> {
    el.absolute()
        .top(-theme.space.md)
        .right(-theme.space.md)
        .size(theme.size.control)
        .px_0()
        .border_color(gpui::transparent_black())
}
