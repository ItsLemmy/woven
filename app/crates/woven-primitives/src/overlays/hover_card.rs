use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, AppContext, Context, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, Stateful, StatefulInteractiveElement, Styled,
    Subscription, Window, div, px,
};

use crate::foundation::bind::keyed;
use crate::foundation::dismiss::DismissOn;
use crate::foundation::focus::keyed_focus;
use crate::foundation::hover::{
    Hovering, OnHoverChange, hover_close, hover_enter, hover_leave, hoverable,
};
use crate::foundation::hover_intent::Intent;
use crate::foundation::overlay::{AnchorSource, FocusPolicy, OverlayCx};
use crate::foundation::placement::{Placement, Side};
use crate::foundation::popper::{AnchorHandle, PopperOptions};
use crate::foundation::popup::Popup;
use crate::foundation::press::{TriggerElement, TriggerWiring};
use crate::foundation::styling::Styling;
use crate::foundation::styling::part_id;
use crate::foundation::theme::{CORRIDOR, Theme};
use crate::impl_primitive;
use crate::overlays::support::{Content, TriggerFn, content_fn, surface, trigger_fn};

pub const HOVER_CARD_OPEN: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverCardPart {
    Body,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HoverCardSnapshot {
    pub open: bool,
    pub side: Side,
}

pub struct HoverCardState {
    hovering: Entity<Hovering>,
    card: AnchorHandle,
    focused: Rc<Cell<bool>>,
    _watch: [Subscription; 3],
}

impl HoverCardState {
    fn new(
        open_delay: Duration,
        close_delay: Duration,
        within: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let card = AnchorHandle::new();
        let focused = Rc::new(Cell::new(false));
        let held = focused.clone();
        let hovering = cx.new(|_| {
            Hovering::new(Intent::new(open_delay))
                .corridor(card.clone(), close_delay)
                .keep_open_while(move |_| held.get())
        });
        let watch = cx.observe(&hovering, |_, _, cx| cx.notify());
        let quiet: OnHoverChange = Rc::new(|_, _, _| {});
        let (entered, left) = (quiet.clone(), quiet);
        let shown = cx.on_focus_in(within, window, move |state, window, cx| {
            if !window.last_input_was_keyboard() {
                return;
            }
            state.focused.set(true);
            let (hovering, change) = (state.hovering.clone(), entered.clone());
            cx.defer_in(window, move |_, window, cx| {
                hover_enter(&hovering, &change, window, cx)
            });
        });
        let hidden = cx.on_focus_out(within, window, move |state, _, window, cx| {
            if !state.focused.replace(false) {
                return;
            }
            let (hovering, change) = (state.hovering.clone(), left.clone());
            cx.defer_in(window, move |_, window, cx| {
                hover_close(&hovering, &change, window, cx)
            });
        });
        Self {
            hovering,
            card,
            focused,
            _watch: [watch, shown, hidden],
        }
    }

    pub fn is_focused(&self) -> bool {
        self.focused.get()
    }

    pub fn hovering(&self) -> &Entity<Hovering> {
        &self.hovering
    }

    pub fn is_open(&self, cx: &App) -> bool {
        self.hovering.read(cx).is_open()
    }
}

#[derive(IntoElement)]
pub struct HoverCard {
    id: ElementId,
    trigger: Option<TriggerFn>,
    open_delay: Duration,
    close_delay: Duration,
    placement: Placement,
    side_offset: Pixels,
    disabled: bool,
    content: Option<Content>,
    styling: Styling<HoverCardSnapshot, HoverCardPart>,
}

impl_primitive!(HoverCard {
    snapshot: HoverCardSnapshot,
    part: HoverCardPart
});

impl HoverCard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            open_delay: HOVER_CARD_OPEN,
            close_delay: CORRIDOR,
            placement: Placement::BOTTOM,
            side_offset: px(8.),
            disabled: false,
            content: None,
            styling: Styling::new(),
        }
    }

    pub fn trigger(mut self, trigger: impl TriggerElement + 'static) -> Self {
        self.trigger = Some(trigger_fn(trigger));
        self
    }

    pub fn open_delay(mut self, delay: Duration) -> Self {
        self.open_delay = delay;
        self
    }

    pub fn close_delay(mut self, delay: Duration) -> Self {
        self.close_delay = delay;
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

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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

impl RenderOnce for HoverCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (open_delay, close_delay) = (self.open_delay, self.close_delay);
        let within = keyed_focus(&self.id, "within", window, cx);
        let held = within.clone();
        let state = keyed(&self.id, "hover-card", window, cx, move |window, cx| {
            HoverCardState::new(open_delay, close_delay, &held, window, cx)
        });
        let (hovering, card) = {
            let s = state.read(cx);
            (s.hovering.clone(), s.card.clone())
        };
        let on_change: OnHoverChange = Rc::new(|_, _, _| {});
        let open = !self.disabled && hovering.read(cx).is_open();
        if self.disabled && hovering.read(cx).is_open() {
            let (hovering, on_change) = (hovering.clone(), on_change.clone());
            window.defer(cx, move |window, cx| {
                hover_close(&hovering, &on_change, window, cx)
            });
        }
        let trigger_anchor = AnchorHandle::keyed(&self.id, "trigger", window, cx);
        let trigger = self.trigger.map(|trigger| {
            let (hovered, change, disabled) = (hovering.clone(), on_change.clone(), self.disabled);
            let wiring = TriggerWiring::new(|_, _, _| {})
                .on_hover(move |inside, window, cx| match (*inside, disabled) {
                    (true, false) => hover_enter(&hovered, &change, window, cx),
                    (true, true) => {}
                    (false, _) => hover_leave(&hovered, &change, window, cx),
                })
                .anchor(trigger_anchor.clone());
            trigger(wiring)
        });
        let snap = Rc::new(HoverCardSnapshot {
            open,
            side: self.placement.side,
        });
        let styling = Rc::new(self.styling);
        let (surface_snap, surface_styling) = (snap.clone(), styling.clone());
        let (closed, close_change) = (hovering.clone(), on_change.clone());
        let content = self.content;
        let popup = Popup::new(self.id.clone())
            .open(open)
            .anchor(AnchorSource::Element(trigger_anchor))
            .options(PopperOptions {
                placement: self.placement,
                side_offset: self.side_offset,
                ..PopperOptions::default()
            })
            .role(Role::Group)
            .dismiss_on(DismissOn::TOOLTIP)
            .focus(FocusPolicy::Stay)
            .on_close(move |_, window, cx| hover_close(&closed, &close_change, window, cx))
            .surface(move |el, window, cx| {
                let el = hoverable(el.child(card.track()), &hovering, on_change.clone());
                surface_styling.root(el, &surface_snap, themed_surface, window, cx)
            })
            .content(move |ocx, window, cx| {
                let body = content.as_ref().map(|content| content(ocx, window, cx));
                let body = div().id("wp-hover-card-body").children(body);
                styling
                    .part(HoverCardPart::Body, body, &snap, themed_body, window, cx)
                    .into_any_element()
            });
        div()
            .id(part_id(&self.id, "within"))
            .flex()
            .track_focus(&within)
            .focus_from_keys_only()
            .children(trigger)
            .child(popup)
    }
}

fn themed_surface(el: Stateful<Div>, _: &HoverCardSnapshot, theme: &Theme) -> Stateful<Div> {
    surface(el, theme).w(px(280.))
}

fn themed_body(el: Stateful<Div>, _: &HoverCardSnapshot, theme: &Theme) -> Stateful<Div> {
    el.p(theme.space.lg)
}
