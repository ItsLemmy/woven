use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::foundation::bind::Callback;
use crate::foundation::dismiss::{By, Close, DismissOn, Why};
use crate::foundation::overlay::{AnchorSource, Backdrop, FocusPolicy, OverlayCx};
use crate::foundation::placement::{Placement, Side};
use crate::foundation::popper::AnchorHandle;
use crate::foundation::popper::PopperOptions;
use crate::foundation::popup::Popup;
use crate::foundation::press::{TriggerElement, TriggerWiring};
use crate::foundation::styling::Styling;
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::overlays::support::{
    ARROW, Content, TriggerFn, arrow, closer, content_fn, open_state, surface, trigger_fn,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverPart {
    Body,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PopoverSnapshot {
    pub open: bool,
    pub side: Side,
    pub modal: bool,
}

#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    trigger: Option<TriggerFn>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<Callback<bool>>,
    on_close: Option<Callback<Close>>,
    placement: Placement,
    side_offset: Pixels,
    align_offset: Pixels,
    modal: bool,
    dismiss_on: DismissOn,
    arrow: bool,
    label: Option<SharedString>,
    content: Option<Content>,
    styling: Styling<PopoverSnapshot, PopoverPart>,
}

impl_primitive!(Popover {
    snapshot: PopoverSnapshot,
    part: PopoverPart
});

impl Popover {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            open: None,
            default_open: false,
            on_open_change: None,
            on_close: None,
            placement: Placement::BOTTOM,
            side_offset: px(6.),
            align_offset: px(0.),
            modal: false,
            dismiss_on: DismissOn::POPOVER,
            arrow: false,
            label: None,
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

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.side_offset = offset;
        self
    }

    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.align_offset = offset;
        self
    }

    pub fn dismiss_on(mut self, dismiss_on: DismissOn) -> Self {
        self.dismiss_on = dismiss_on;
        self
    }

    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    pub fn arrow(mut self, arrow: bool) -> Self {
        self.arrow = arrow;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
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

impl RenderOnce for Popover {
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
        let trigger_anchor = AnchorHandle::keyed(&self.id, "trigger", window, cx);
        let trigger = self.trigger.map(|trigger| {
            let (toggle, on_close) = (open.clone(), self.on_close.clone());
            let wiring = TriggerWiring::new(move |click, window, cx| {
                let next = !*toggle.get();
                toggle.set(next, window, cx);
                if !next && let Some(on_close) = &on_close {
                    on_close(&Close::new(Why::Toggled, By::of(click)), window, cx);
                }
            })
            .expanded(is_open)
            .anchor(trigger_anchor.clone());
            trigger(wiring)
        });
        let snap = Rc::new(PopoverSnapshot {
            open: is_open,
            side: self.placement.side,
            modal: self.modal,
        });
        let styling = Rc::new(self.styling);
        let (surface_snap, surface_styling, label) = (snap.clone(), styling.clone(), self.label);
        let (content, show_arrow, tracked) = (self.content, self.arrow, trigger_anchor.clone());
        let popup = Popup::new(self.id.clone())
            .open(is_open)
            .anchor(AnchorSource::Element(trigger_anchor))
            .options(PopperOptions {
                placement: self.placement,
                side_offset: self.side_offset + if self.arrow { ARROW / 2. } else { px(0.) },
                align_offset: self.align_offset,
                ..PopperOptions::default()
            })
            .role(Role::Dialog)
            .modal(self.modal)
            .backdrop(match self.modal {
                true => Backdrop::Occlude,
                false => Backdrop::None,
            })
            .focus(match self.modal {
                true => FocusPolicy::Trap,
                false => FocusPolicy::Take,
            })
            .dismiss_on(self.dismiss_on)
            .on_close(closer(open, self.on_close))
            .surface(move |el, window, cx| {
                let el = el.when_some(label.clone(), |el, label| el.aria_label(label));
                surface_styling.root(el, &surface_snap, themed_surface, window, cx)
            })
            .content(move |ocx, window, cx| {
                let body = content.as_ref().map(|content| content(ocx, window, cx));
                let body = div().id("wp-popover-body").children(body);
                let body = styling.part(PopoverPart::Body, body, &snap, themed_body, window, cx);
                let tip = show_arrow.then(|| match &ocx.placed {
                    Some(placed) => {
                        let theme = Theme::of(window, cx);
                        Some(arrow(placed, tracked.bounds(), &theme))
                    }
                    None => {
                        window.request_animation_frame();
                        None
                    }
                });
                div()
                    .relative()
                    .child(body)
                    .children(tip.flatten())
                    .into_any_element()
            });
        div().children(trigger).child(popup)
    }
}

fn themed_surface(el: Stateful<Div>, _: &PopoverSnapshot, theme: &Theme) -> Stateful<Div> {
    surface(el, theme).min_w(px(180.))
}

fn themed_body(el: Stateful<Div>, _: &PopoverSnapshot, theme: &Theme) -> Stateful<Div> {
    el.p(theme.space.lg)
}
