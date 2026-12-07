use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext, Context, Div, ElementId, Entity, EntityId, FocusHandle,
    InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::foundation::a11y::node;
use crate::foundation::bind::{keyed, keyed_when};
use crate::foundation::dismiss::DismissOn;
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
    armed: Option<ElementId>,
}

fn disarm(shown: &Entity<ShownTip>, id: &ElementId, view: EntityId, cx: &mut App) {
    shown.update(cx, |tip, _| {
        if tip.armed.as_ref() == Some(id) {
            tip.armed = None;
        }
    });
    cx.notify(view);
}

struct Within {
    handle: FocusHandle,
    inside: bool,
}

struct Focus {
    handle: FocusHandle,
    inside: bool,
    entered: bool,
}

fn within(id: &ElementId, window: &mut Window, cx: &mut App) -> Focus {
    window.with_element_namespace(id.clone(), |window| {
        window.with_global_id("within".into(), |global_id, window| {
            window.with_element_state(global_id, |held: Option<Within>, window| {
                let held = held.unwrap_or_else(|| Within {
                    handle: cx.focus_handle(),
                    inside: false,
                });
                let inside = held.handle.contains_focused(window, cx);
                let focus = Focus {
                    handle: held.handle.clone(),
                    inside,
                    entered: inside && !held.inside && window.last_input_was_keyboard(),
                };
                (focus, Within { inside, ..held })
            })
        })
    })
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
    trigger: AnchorHandle,
    surface: AnchorHandle,
    focused: bool,
    pressed: bool,
    shown: bool,
    _watch: Subscription,
}

impl TooltipState {
    pub fn is_open(&self, cx: &App) -> bool {
        self.focused || (!self.pressed && self.hovering.read(cx).is_open())
    }

    pub fn hovering(&self) -> &Entity<Hovering> {
        &self.hovering
    }

    fn busy(&self, cx: &App) -> bool {
        let hovering = self.hovering.read(cx);
        self.shown
            || self.is_open(cx)
            || hovering.has_timer()
            || hovering.is_closing()
            || hovering.is_open()
    }

    fn new(hovering: Entity<Hovering>, surface: AnchorHandle, cx: &mut Context<Self>) -> Self {
        let changed = cx.observe(&hovering, |_, _, cx| cx.notify());
        Self {
            hovering,
            trigger: AnchorHandle::new(),
            surface,
            focused: false,
            pressed: false,
            shown: false,
            _watch: changed,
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
        let focus = within(&self.id, window, cx);
        let shown = shown_tip(window, cx);
        let armed = !self.disabled && shown.read(cx).armed.as_ref() == Some(&self.id);
        let want = !self.disabled && (armed || focus.entered);
        let provider = self.provider.clone();
        let delay = self.delay;
        let fresh = Rc::new(std::cell::Cell::new(false));
        let made = fresh.clone();
        let state = keyed_when(
            &self.id,
            "tooltip",
            want,
            |state: &TooltipState, cx| state.busy(cx),
            window,
            cx,
            move |window, cx| {
                made.set(true);
                let group = provider.unwrap_or_else(|| tooltip_group(window, cx));
                let delay = delay.unwrap_or_else(|| group.read(cx).delay());
                let surface = AnchorHandle::new();
                let aimed = surface.clone();
                let hovering = cx.new(|_| {
                    Hovering::new(Intent::new(delay))
                        .group(group)
                        .corridor(aimed, TOOLTIP_CORRIDOR)
                });
                TooltipState::new(hovering, surface, cx)
            },
        );
        let view = window.current_view();
        let within_id = part_id(&self.id, "within");
        let body = match state {
            Some(state) => self.open_body(state, &focus, fresh.get() && armed, view, window, cx),
            None => self.idle_body(shown, view),
        };
        div()
            .id(within_id)
            .flex()
            .track_focus(&focus.handle)
            .focus_from_keys_only()
            .children(body)
    }
}

impl Tooltip {
    fn idle_body(self, shown: Entity<ShownTip>, view: EntityId) -> Vec<AnyElement> {
        let Some(trigger) = self.trigger else {
            return Vec::new();
        };
        let (id, disabled) = (self.id, self.disabled);
        let wiring = TriggerWiring::new(|_, _, _| {}).on_hover(move |inside, _, cx| {
            if !*inside || disabled {
                return;
            }
            shown.update(cx, |tip, _| tip.armed = Some(id.clone()));
            cx.notify(view);
        });
        vec![trigger(wiring)]
    }

    fn open_body(
        self,
        state: Entity<TooltipState>,
        focus: &Focus,
        replay: bool,
        view: EntityId,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let group = match self.provider {
            Some(group) => group,
            None => tooltip_group(window, cx),
        };
        state.update(cx, |state, _| {
            if focus.entered {
                state.focused = true;
            } else if !focus.inside {
                state.focused = false;
            }
        });
        let on_change = tip_change(self.id.clone(), state.clone(), group, window, cx);
        if replay {
            let (hovering, on_change) = (state.read(cx).hovering.clone(), on_change.clone());
            window.defer(cx, move |window, cx| {
                hover_enter(&hovering, &on_change, window, cx)
            });
        }
        let open = !self.disabled && state.read(cx).is_open(cx);
        if self.disabled && state.read(cx).is_open(cx) {
            let (state, on_change) = (state.clone(), on_change.clone());
            window.defer(cx, move |window, cx| hide(&state, &on_change, window, cx));
        }
        let (trigger_anchor, surface_anchor) = {
            let state = state.read(cx);
            (state.trigger.clone(), state.surface.clone())
        };
        let shown = shown_tip(window, cx);
        let trigger = self.trigger.map(|trigger| {
            let (pressed, hovered) = (state.clone(), state.clone());
            let (press_change, hover_change) = (on_change.clone(), on_change.clone());
            let (disabled, close_on_press) = (self.disabled, self.close_on_press);
            let id = self.id.clone();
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
                        hover_leave(&hovering, &hover_change, window, cx);
                        disarm(&shown, &id, view, cx);
                    }
                }
            })
            .anchor(trigger_anchor.clone());
            trigger(wiring)
        });
        if open {
            state.update(cx, |state, _| state.shown = true);
        }
        let snap = Rc::new(TooltipSnapshot {
            open,
            side: self.placement.side,
        });
        let styling = Rc::new(self.styling);
        let (text, shortcut, detail) = (self.text, self.shortcut, self.detail);
        let (closed, close_change) = (state.clone(), on_change.clone());
        let settled = state.clone();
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
            .on_open_change_complete(move |open, _, cx| {
                if !*open {
                    settled.update(cx, |state, cx| {
                        state.shown = false;
                        cx.notify();
                    });
                }
            })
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
        trigger
            .into_iter()
            .chain([popup.into_any_element()])
            .collect()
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
