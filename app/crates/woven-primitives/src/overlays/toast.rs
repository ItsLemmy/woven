use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, Context, Div, Edges, ElementId, Entity, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};

use crate::foundation::a11y::node;
use crate::foundation::bind::keyed;
use crate::foundation::dismiss::{DismissOn, Escape};
use crate::foundation::motion::now;
use crate::foundation::overlay::{AnchorSource, FocusPolicy, OverlayKind};
use crate::foundation::placement::{Collision, Placement};
use crate::foundation::popper::PopperOptions;
use crate::foundation::popup::Popup;
use crate::foundation::styling::Styling;
use crate::foundation::styling::item_id;
use crate::foundation::theme::Theme;
use crate::foundation::window_ui::WindowUi;
use crate::impl_primitive;
use crate::overlays::FocusToasts;
use crate::overlays::support::{Tone, button, card};

pub const TOAST_DURATION: Duration = Duration::from_secs(5);
pub const MAX_VISIBLE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToastVariant {
    Default,
    Info,
    Success,
    Warning,
    Error,
}

impl ToastVariant {
    pub fn role(self) -> Role {
        match self {
            ToastVariant::Warning | ToastVariant::Error => Role::Alert,
            _ => Role::Status,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    fn placement(self) -> Placement {
        match self {
            Corner::TopLeft => Placement::TOP_START,
            Corner::TopRight => Placement::TOP_END,
            Corner::BottomLeft => Placement::BOTTOM_START,
            Corner::BottomRight => Placement::BOTTOM_END,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ToastId(pub u64);

pub type ToastAction = Rc<dyn Fn(&ToastId, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct Toast {
    title: SharedString,
    description: Option<SharedString>,
    variant: ToastVariant,
    action: Option<(SharedString, ToastAction)>,
    duration: Option<Duration>,
    dismissible: bool,
}

impl Toast {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            variant: ToastVariant::Default,
            action: None,
            duration: Some(TOAST_DURATION),
            dismissible: true,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn variant(mut self, variant: ToastVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ToastId, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(f)));
        self
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    pub fn persistent(mut self) -> Self {
        self.duration = None;
        self
    }

    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    pub fn title(&self) -> &SharedString {
        &self.title
    }

    pub fn variant_of(&self) -> ToastVariant {
        self.variant
    }
}

struct Live {
    id: ToastId,
    toast: Toast,
    focus: FocusHandle,
    left: Duration,
    since: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    Hover,
    Focus,
    Blur,
}

pub struct Toaster {
    toasts: Vec<Live>,
    next: u64,
    max_visible: usize,
    region: FocusHandle,
    hovered: bool,
    focused: bool,
    blurred: bool,
    prior: Option<FocusHandle>,
    timer: Option<Task<()>>,
}

impl Toaster {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            toasts: Vec::new(),
            next: 0,
            max_visible: MAX_VISIBLE,
            region: cx.focus_handle(),
            hovered: false,
            focused: false,
            blurred: false,
            prior: None,
            timer: None,
        }
    }

    pub fn of(window: &Window, cx: &mut App) -> Entity<Toaster> {
        let ui = WindowUi::of(window, cx);
        ui.update(cx, |ui, cx| ui.slot(cx, Toaster::new))
    }

    pub fn show(&mut self, toast: Toast, cx: &mut Context<Self>) -> ToastId {
        self.next += 1;
        let id = ToastId(self.next);
        let left = toast.duration.unwrap_or(Duration::MAX);
        self.toasts.push(Live {
            id,
            toast,
            focus: cx.focus_handle(),
            left,
            since: None,
        });
        self.sync(cx);
        cx.notify();
        id
    }

    pub fn update(&mut self, id: ToastId, toast: Toast, cx: &mut Context<Self>) -> bool {
        let Some(live) = self.toasts.iter_mut().find(|live| live.id == id) else {
            return false;
        };
        live.left = toast.duration.unwrap_or(Duration::MAX);
        live.since = None;
        live.toast = toast;
        self.sync(cx);
        cx.notify();
        true
    }

    pub fn dismiss(&mut self, id: ToastId, cx: &mut Context<Self>) {
        let before = self.toasts.len();
        self.toasts.retain(|live| live.id != id);
        if self.toasts.len() != before {
            self.sync(cx);
            cx.notify();
        }
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if self.toasts.is_empty() {
            return;
        }
        self.toasts.clear();
        self.sync(cx);
        cx.notify();
    }

    pub fn set_max_visible(&mut self, max: usize, cx: &mut Context<Self>) {
        let max = max.max(1);
        if self.max_visible != max {
            self.max_visible = max;
            self.sync(cx);
            cx.notify();
        }
    }

    pub fn pause(&mut self, why: Pause, on: bool, cx: &mut Context<Self>) {
        let flag = match why {
            Pause::Hover => &mut self.hovered,
            Pause::Focus => &mut self.focused,
            Pause::Blur => &mut self.blurred,
        };
        if *flag != on {
            *flag = on;
            self.sync(cx);
        }
    }

    pub fn is_paused(&self) -> bool {
        self.hovered || self.focused || self.blurred
    }

    pub fn has_timer(&self) -> bool {
        self.timer.is_some()
    }

    pub fn len(&self) -> usize {
        self.toasts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }

    pub fn ids(&self) -> Vec<ToastId> {
        self.toasts.iter().map(|live| live.id).collect()
    }

    pub fn visible(&self) -> impl Iterator<Item = (ToastId, &Toast)> {
        self.shown().map(|live| (live.id, &live.toast))
    }

    fn shown(&self) -> impl Iterator<Item = &Live> {
        self.toasts.iter().rev().take(self.max_visible)
    }

    fn focus_of(&self, id: ToastId) -> Option<FocusHandle> {
        (self.toasts.iter())
            .find(|live| live.id == id)
            .map(|live| live.focus.clone())
    }

    pub fn region_focus(&self) -> &FocusHandle {
        &self.region
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let at = now(cx);
        for live in &mut self.toasts {
            if let Some(since) = live.since.take() {
                live.left = live
                    .left
                    .saturating_sub(at.saturating_duration_since(since));
            }
        }
        let before = self.toasts.len();
        self.toasts.retain(|live| !live.left.is_zero());
        if self.toasts.is_empty() {
            self.hovered = false;
        }
        let running = !self.is_paused();
        let mut wait: Option<Duration> = None;
        for live in self.toasts.iter_mut().rev().take(self.max_visible) {
            if running && live.toast.duration.is_some() {
                live.since = Some(at);
                wait = Some(wait.map_or(live.left, |wait| wait.min(live.left)));
            }
        }
        self.timer = wait.map(|wait| {
            let executor = cx.background_executor().clone();
            cx.spawn(async move |this, cx| {
                executor.timer(wait).await;
                this.update(cx, |toaster, cx| {
                    toaster.timer = None;
                    toaster.sync(cx);
                })
                .ok();
            })
        });
        if self.toasts.len() != before {
            cx.notify();
        }
    }
}

pub fn focus_toasts(_: &FocusToasts, cx: &mut App) {
    let Some(window) = cx.active_window() else {
        return;
    };
    cx.defer(move |cx| {
        window
            .update(cx, |_, window, cx| {
                let toaster = Toaster::of(window, cx);
                let (region, front) = {
                    let t = toaster.read(cx);
                    (
                        t.region.clone(),
                        t.shown().next().map(|live| live.focus.clone()),
                    )
                };
                if region.contains_focused(window, cx) {
                    let prior = toaster.update(cx, |t, _| t.prior.take());
                    if let Some(prior) = prior {
                        window.focus(&prior, cx);
                    }
                    return;
                }
                let Some(front) = front else {
                    return;
                };
                let prior = window.focused(cx);
                toaster.update(cx, |t, _| t.prior = prior);
                window.focus(&front, cx);
            })
            .ok();
    });
}

fn close_focused(toaster: &Entity<Toaster>, id: ToastId, window: &mut Window, cx: &mut App) {
    let next = toaster.update(cx, |t, cx| {
        let order: Vec<ToastId> = t.shown().map(|live| live.id).collect();
        t.dismiss(id, cx);
        let at = order.iter().position(|each| *each == id)?;
        let next = (order.get(at + 1)).or_else(|| at.checked_sub(1).and_then(|b| order.get(b)));
        next.and_then(|next| t.focus_of(*next))
    });
    match next {
        Some(next) => window.focus(&next, cx),
        None => {
            if let Some(prior) = toaster.update(cx, |t, _| t.prior.take()) {
                window.focus(&prior, cx);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastPart {
    Toast,
    Title,
    Description,
    Action,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToastSnapshot {
    pub variant: ToastVariant,
    pub count: usize,
    pub paused: bool,
}

struct RegionWatch {
    _subs: [Subscription; 4],
}

#[derive(IntoElement)]
pub struct ToastRegion {
    id: ElementId,
    corner: Corner,
    max_visible: Option<usize>,
    label: SharedString,
    state: Option<Entity<Toaster>>,
    styling: Styling<ToastSnapshot, ToastPart>,
}

impl_primitive!(ToastRegion {
    snapshot: ToastSnapshot,
    part: ToastPart
});

impl ToastRegion {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            corner: Corner::BottomRight,
            max_visible: None,
            label: "Notifications".into(),
            state: None,
            styling: Styling::new(),
        }
    }

    pub fn corner(mut self, corner: Corner) -> Self {
        self.corner = corner;
        self
    }

    pub fn max_visible(mut self, max: usize) -> Self {
        self.max_visible = Some(max);
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn state(mut self, toaster: &Entity<Toaster>) -> Self {
        self.state = Some(toaster.clone());
        self
    }
}

fn watch(
    toaster: &Entity<Toaster>,
    window: &mut Window,
    cx: &mut Context<RegionWatch>,
) -> RegionWatch {
    let region = toaster.read(cx).region.clone();
    let changed = cx.observe(toaster, |_, _, cx| cx.notify());
    let (a, b, c) = (toaster.clone(), toaster.clone(), toaster.clone());
    let entered = cx.on_focus_in(&region, window, move |_, window, cx| {
        let a = a.clone();
        cx.defer_in(window, move |_, _, cx| {
            a.update(cx, |t, cx| t.pause(Pause::Focus, true, cx))
        })
    });
    let left = cx.on_focus_out(&region, window, move |_, _, window, cx| {
        let b = b.clone();
        cx.defer_in(window, move |_, _, cx| {
            b.update(cx, |t, cx| t.pause(Pause::Focus, false, cx))
        })
    });
    let blurred = cx.observe_window_activation(window, move |_, window, cx| {
        let inactive = !window.is_window_active();
        c.update(cx, |t, cx| t.pause(Pause::Blur, inactive, cx))
    });
    RegionWatch {
        _subs: [changed, entered, left, blurred],
    }
}

impl RenderOnce for ToastRegion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let toaster = match self.state {
            Some(toaster) => toaster,
            None => Toaster::of(window, cx),
        };
        let held = toaster.clone();
        keyed(&self.id, "toast-watch", window, cx, move |window, cx| {
            watch(&held, window, cx)
        });
        if let Some(max) = self.max_visible
            && toaster.read(cx).max_visible != max
        {
            let toaster = toaster.clone();
            window.defer(cx, move |_, cx| {
                toaster.update(cx, |t, cx| t.set_max_visible(max, cx))
            });
        }
        let (count, paused) = {
            let t = toaster.read(cx);
            (t.visible().count(), t.is_paused())
        };
        let styling = Rc::new(self.styling);
        let (hovered, region_toaster) = (toaster.clone(), toaster.clone());
        let (id, label) = (self.id.clone(), self.label);
        let surface_styling = styling.clone();
        let root_snap = ToastSnapshot {
            variant: ToastVariant::Default,
            count,
            paused,
        };
        let surface_snap = root_snap.clone();
        Popup::new(self.id.clone())
            .open(count > 0)
            .kind(OverlayKind::Toast)
            .anchor(AnchorSource::Viewport)
            .options(PopperOptions {
                placement: self.corner.placement(),
                side_offset: px(0.),
                collision: Collision {
                    padding: Edges::all(px(16.)),
                    ..Collision::default()
                },
                ..PopperOptions::default()
            })
            .role(Role::Group)
            .dismiss_on(DismissOn {
                escape: Escape::No,
                press_outside: false,
                focus_outside: false,
                window_blur: false,
            })
            .focus(FocusPolicy::Stay)
            .surface(move |el, window, cx| {
                let toaster = hovered.clone();
                let el = el.aria_label(label.clone()).on_hover(move |inside, _, cx| {
                    let inside = *inside;
                    toaster.update(cx, |t, cx| t.pause(Pause::Hover, inside, cx))
                });
                surface_styling.root(el, &surface_snap, themed_region, window, cx)
            })
            .content(move |_, window, cx| {
                let theme = Theme::of(window, cx);
                let toasts: Vec<(ToastId, Toast, FocusHandle)> = (region_toaster.read(cx).shown())
                    .map(|live| (live.id, live.toast.clone(), live.focus.clone()))
                    .collect();
                let region = region_toaster.read(cx).region.clone();
                let cards = toasts.into_iter().map(|(toast_id, toast, focus)| {
                    render_toast(
                        &id,
                        &region_toaster,
                        toast_id,
                        toast,
                        &focus,
                        &styling,
                        count,
                        &theme,
                        window,
                        cx,
                    )
                });
                div()
                    .id("wp-toast-list")
                    .track_focus(&region)
                    .flex()
                    .flex_col()
                    .gap(theme.space.md)
                    .children(cards)
                    .into_any_element()
            })
    }
}

#[allow(clippy::too_many_arguments)]
fn render_toast(
    region: &ElementId,
    toaster: &Entity<Toaster>,
    toast_id: ToastId,
    toast: Toast,
    focus: &FocusHandle,
    styling: &Styling<ToastSnapshot, ToastPart>,
    count: usize,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id = item_id(region, format!("toast-{}", toast_id.0));
    let snap = ToastSnapshot {
        variant: toast.variant,
        count,
        paused: false,
    };
    let title = div().id(item_id(&id, "title")).child(toast.title.clone());
    let title = styling.part(ToastPart::Title, title, &snap, themed_title, window, cx);
    let description = toast.description.clone().map(|text| {
        let el = div().id(item_id(&id, "description")).child(text);
        styling.part(
            ToastPart::Description,
            el,
            &snap,
            themed_description,
            window,
            cx,
        )
    });
    let action = toast.action.clone().map(|(label, f)| {
        let toaster = toaster.clone();
        let el = button(item_id(&id, "action"), label, Tone::Plain, theme).on_click(
            move |_: &ClickEvent, window, cx| {
                f(&toast_id, window, cx);
                toaster.update(cx, |t, cx| t.dismiss(toast_id, cx));
            },
        );
        styling.part(ToastPart::Action, el, &snap, themed_action, window, cx)
    });
    let close = toast.dismissible.then(|| {
        let toaster = toaster.clone();
        let el = button(item_id(&id, "close"), "✕", Tone::Plain, theme)
            .aria_label("Dismiss")
            .on_click(move |_: &ClickEvent, _, cx| {
                toaster.update(cx, |t, cx| t.dismiss(toast_id, cx))
            });
        styling.part(ToastPart::Close, el, &snap, themed_close, window, cx)
    });
    let text = div()
        .flex()
        .flex_col()
        .flex_1()
        .child(title)
        .children(description);
    let (escaped, dismissible) = (toaster.clone(), toast.dismissible);
    let el = node(id, toast.variant.role())
        .track_focus(focus)
        .on_key_down(move |event, window, cx| {
            if event.keystroke.key == "escape" && dismissible {
                close_focused(&escaped, toast_id, window, cx);
                cx.stop_propagation();
            }
        })
        .aria_label(toast.title.clone())
        .when_some(toast.description.clone(), |el, d| el.aria_description(d))
        .flex()
        .items_center()
        .child(text)
        .children(action)
        .children(close);
    styling.part(ToastPart::Toast, el, &snap, themed_toast, window, cx)
}

fn themed_region(el: Stateful<Div>, _: &ToastSnapshot, _: &Theme) -> Stateful<Div> {
    el.w(px(340.))
}

fn themed_toast(el: Stateful<Div>, snap: &ToastSnapshot, theme: &Theme) -> Stateful<Div> {
    let edge = match snap.variant {
        ToastVariant::Default => theme.color.border,
        ToastVariant::Info => theme.color.accent,
        ToastVariant::Success => theme.color.success,
        ToastVariant::Warning => theme.color.warning,
        ToastVariant::Error => theme.color.danger,
    };
    card(el, theme)
        .flex_row()
        .gap(theme.space.md)
        .p(theme.space.lg)
        .border_l_4()
        .border_color(edge)
}

fn themed_title(el: Stateful<Div>, _: &ToastSnapshot, theme: &Theme) -> Stateful<Div> {
    el.font_weight(theme.text.medium)
}

fn themed_description(el: Stateful<Div>, _: &ToastSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
}

fn themed_action(el: Stateful<Div>, _: &ToastSnapshot, theme: &Theme) -> Stateful<Div> {
    el.h(theme.size.control_sm)
}

fn themed_close(el: Stateful<Div>, _: &ToastSnapshot, theme: &Theme) -> Stateful<Div> {
    el.size(theme.size.control_sm)
        .px_0()
        .border_color(gpui::transparent_black())
}
