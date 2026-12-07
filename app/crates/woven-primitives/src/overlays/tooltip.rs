use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, AppContext, Context, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Subscription, Window, div, px,
};

use crate::foundation::a11y::node;
use crate::foundation::bind::keyed;
use crate::foundation::dismiss::DismissOn;
use crate::foundation::focus::keyed_focus;
use crate::foundation::hover::{
    Hovering, OnHoverChange, hover_close, hover_enter, hover_leave, hoverable,
};
use crate::foundation::hover_intent::{HoverGroup, Intent};
use crate::foundation::overlay::{AnchorSource, FocusPolicy, OverlayKind};
use crate::foundation::placement::{Placement, Side};
use crate::foundation::popper::AnchorHandle;
use crate::foundation::popper::PopperOptions;
use crate::foundation::popup::Popup;
use crate::foundation::press::{TriggerElement, TriggerWiring};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::foundation::window_ui::WindowUi;
use crate::impl_primitive;
use crate::overlays::support::{TriggerFn, shortcut_text, tooltip_group, trigger_fn};

pub const TOOLTIP_CORRIDOR: Duration = Duration::from_millis(100);

type Hide = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Default)]
struct ShownTip {
    shown: Option<(ElementId, Hide)>,
}

fn shown_tip(window: &Window, cx: &mut App) -> Entity<ShownTip> {
    let ui = WindowUi::of(window, cx);
    ui.update(cx, |ui, cx| ui.slot(cx, |_| ShownTip::default()))
}

fn tip_change(
    id: ElementId,
    state: Entity<TooltipState>,
    group: Entity<HoverGroup>,
    window: &Window,
    cx: &mut App,
) -> OnHoverChange {
    let shown = shown_tip(window, cx);
    Rc::new(move |open, window, cx| {
        if !*open {
            shown.update(cx, |tip, _| {
                if tip.shown.as_ref().is_some_and(|(owner, _)| *owner == id) {
                    tip.shown = None;
                }
            });
            return;
        }
        let state = state.clone();
        let hide_me: Hide = Rc::new(move |window, cx| {
            let quiet: OnHoverChange = Rc::new(|_, _, _| {});
            hide(&state, &quiet, window, cx)
        });
        let before = shown.update(cx, |tip, _| tip.shown.replace((id.clone(), hide_me)));
        if let Some((owner, hide_other)) = before
            && owner != id
        {
            hide_other(window, cx);
            group.update(cx, |group, _| group.opened());
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipPart {
    Text,
    Shortcut,
    Detail,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TooltipSnapshot {
    pub open: bool,
    pub side: Side,
}

pub struct TooltipProvider {
    id: ElementId,
    delay: Duration,
    grace: Duration,
}

impl TooltipProvider {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let group = HoverGroup::default();
        Self {
            id: id.into(),
            delay: group.delay(),
            grace: group.grace(),
        }
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn grace(mut self, grace: Duration) -> Self {
        self.grace = grace;
        self
    }

    pub fn group(&self, window: &mut Window, cx: &mut App) -> Entity<HoverGroup> {
        let (delay, grace) = (self.delay, self.grace);
        keyed(&self.id, "tooltip-group", window, cx, move |_, _| {
            HoverGroup::new(delay, grace)
        })
    }
}

pub struct TooltipState {
    hovering: Entity<Hovering>,
    focused: bool,
    pressed: bool,
    _watch: [Subscription; 3],
}

impl TooltipState {
    pub fn is_open(&self, cx: &App) -> bool {
        self.focused || (!self.pressed && self.hovering.read(cx).is_open())
    }

    pub fn hovering(&self) -> &Entity<Hovering> {
        &self.hovering
    }

    fn set_focused(&mut self, focused: bool, cx: &mut Context<Self>) {
        if self.focused != focused {
            self.focused = focused;
            cx.notify();
        }
    }

    fn new(
        hovering: Entity<Hovering>,
        within: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shown = cx.on_focus_in(within, window, |_, window, cx| {
            if window.last_input_was_keyboard() {
                cx.defer_in(window, |state, _, cx| state.set_focused(true, cx));
            }
        });
        let hidden = cx.on_focus_out(within, window, |_, _, window, cx| {
            cx.defer_in(window, |state, _, cx| state.set_focused(false, cx));
        });
        let changed = cx.observe(&hovering, |_, _, cx| cx.notify());
        Self {
            hovering,
            focused: false,
            pressed: false,
            _watch: [shown, hidden, changed],
        }
    }
}

fn hide(
    state: &Entity<TooltipState>,
    on_change: &OnHoverChange,
    window: &mut Window,
    cx: &mut App,
) {
    let hovering = state.update(cx, |state, cx| {
        if state.focused {
            state.focused = false;
            cx.notify();
        }
        state.hovering.clone()
    });
    hover_close(&hovering, on_change, window, cx);
}

#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    trigger: Option<TriggerFn>,
    text: SharedString,
    shortcut: Option<SharedString>,
    detail: Option<SharedString>,
    placement: Placement,
    delay: Option<Duration>,
    disabled: bool,
    provider: Option<Entity<HoverGroup>>,
    close_on_press: bool,
    styling: Styling<TooltipSnapshot, TooltipPart>,
}

impl_primitive!(Tooltip {
    snapshot: TooltipSnapshot,
    part: TooltipPart
});

impl Tooltip {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            text: SharedString::default(),
            shortcut: None,
            detail: None,
            placement: Placement::TOP,
            delay: None,
            disabled: false,
            provider: None,
            close_on_press: true,
            styling: Styling::new(),
        }
    }

    pub fn close_on_press(mut self, close: bool) -> Self {
        self.close_on_press = close;
        self
    }

    pub fn trigger(mut self, trigger: impl TriggerElement + 'static) -> Self {
        self.trigger = Some(trigger_fn(trigger));
        self
    }

    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = text.into();
        self
    }

    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn provider(mut self, group: &Entity<HoverGroup>) -> Self {
        self.provider = Some(group.clone());
        self
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = match self.provider {
            Some(group) => group,
            None => tooltip_group(window, cx),
        };
        let delay = self.delay.unwrap_or_else(|| group.read(cx).delay());
        let within = keyed_focus(&self.id, "within", window, cx);
        let held = within.clone();
        let surface_anchor = AnchorHandle::keyed(&self.id, "surface", window, cx);
        let (aimed, tip_group) = (surface_anchor.clone(), group.clone());
        let state = keyed(&self.id, "tooltip", window, cx, move |window, cx| {
            let hovering = cx.new(|_| {
                Hovering::new(Intent::new(delay))
                    .group(group)
                    .corridor(aimed, TOOLTIP_CORRIDOR)
            });
            TooltipState::new(hovering, &held, window, cx)
        });
        let on_change = tip_change(self.id.clone(), state.clone(), tip_group, window, cx);
        let open = !self.disabled && state.read(cx).is_open(cx);
        if self.disabled && state.read(cx).is_open(cx) {
            let (state, on_change) = (state.clone(), on_change.clone());
            window.defer(cx, move |window, cx| hide(&state, &on_change, window, cx));
        }
        let trigger_anchor = AnchorHandle::keyed(&self.id, "trigger", window, cx);
        let trigger = self.trigger.map(|trigger| {
            let (pressed, hovered) = (state.clone(), state.clone());
            let (press_change, hover_change) = (on_change.clone(), on_change.clone());
            let (disabled, close_on_press) = (self.disabled, self.close_on_press);
            let wiring = TriggerWiring::new(move |_, window, cx| {
                if !close_on_press {
                    return;
                }
                pressed.update(cx, |state, _| state.pressed = true);
                hide(&pressed, &press_change, window, cx)
            })
            .on_hover(move |inside, window, cx| {
                let (hovering, pressed) = {
                    let state = hovered.read(cx);
                    (state.hovering.clone(), state.pressed)
                };
                match (*inside, disabled || pressed) {
                    (true, false) => hover_enter(&hovering, &hover_change, window, cx),
                    (true, true) => {}
                    (false, _) => {
                        hovered.update(cx, |state, _| state.pressed = false);
                        hover_leave(&hovering, &hover_change, window, cx)
                    }
                }
            })
            .anchor(trigger_anchor.clone());
            trigger(wiring)
        });
        let snap = Rc::new(TooltipSnapshot {
            open,
            side: self.placement.side,
        });
        let styling = Rc::new(self.styling);
        let (text, shortcut, detail) = (self.text, self.shortcut, self.detail);
        let (closed, close_change) = (state.clone(), on_change.clone());
        let id = self.id.clone();
        let label = text.clone();
        let surface_snap = snap.clone();
        let surface_styling = styling.clone();
        let (surface_hovering, surface_change) = (state.read(cx).hovering.clone(), on_change);
        let popup = Popup::new(self.id.clone())
            .open(open)
            .kind(OverlayKind::Tooltip)
            .anchor(AnchorSource::Element(trigger_anchor))
            .options(PopperOptions {
                placement: self.placement,
                side_offset: px(6.),
                slide: px(4.),
                ..PopperOptions::default()
            })
            .role(Role::Tooltip)
            .dismiss_on(DismissOn::TOOLTIP)
            .focus(FocusPolicy::Stay)
            .on_close(move |_, window, cx| hide(&closed, &close_change, window, cx))
            .surface(move |el, window, cx| {
                let el = el.aria_label(label.clone()).child(surface_anchor.track());
                let el = hoverable(el, &surface_hovering, surface_change.clone());
                surface_styling.root(el, &surface_snap, themed_surface, window, cx)
            })
            .content(move |_, window, cx| {
                let line = node(part_id(&id, "text"), Role::Label).child(text.clone());
                let line = styling.part(TooltipPart::Text, line, &snap, themed_text, window, cx);
                let keys = shortcut.as_ref().map(|keys| {
                    let el = node(part_id(&id, "shortcut"), Role::Label)
                        .aria_keyshortcuts(keys.clone())
                        .child(shortcut_text(keys));
                    styling.part(
                        TooltipPart::Shortcut,
                        el,
                        &snap,
                        themed_shortcut,
                        window,
                        cx,
                    )
                });
                let more = detail.clone().map(|detail| {
                    let el = node(part_id(&id, "detail"), Role::Label).child(detail);
                    styling.part(TooltipPart::Detail, el, &snap, themed_detail, window, cx)
                });
                div()
                    .flex()
                    .flex_col()
                    .child(div().flex().items_center().child(line).children(keys))
                    .children(more)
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

fn themed_surface(el: Stateful<Div>, _: &TooltipSnapshot, theme: &Theme) -> Stateful<Div> {
    el.max_w(theme.size.tooltip_max_width)
        .px(theme.space.md)
        .py(theme.space.xs)
        .rounded(theme.radius.md)
        .bg(theme.color.text)
        .text_color(theme.color.background)
        .text_size(theme.text.sm)
        .shadow(theme.shadow.popup.clone())
}

fn themed_text(el: Stateful<Div>, _: &TooltipSnapshot, _: &Theme) -> Stateful<Div> {
    el
}

fn themed_shortcut(el: Stateful<Div>, _: &TooltipSnapshot, theme: &Theme) -> Stateful<Div> {
    el.ml(theme.space.md)
        .opacity(0.7)
        .font_family(theme.text.mono.clone())
}

fn themed_detail(el: Stateful<Div>, _: &TooltipSnapshot, theme: &Theme) -> Stateful<Div> {
    el.mt(theme.space.xxs)
        .opacity(0.75)
        .text_size(theme.text.xs)
}
