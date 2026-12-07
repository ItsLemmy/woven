use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, Role, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, canvas, div, point, px,
};

use crate::foundation::a11y::node;
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::dismiss::Close;
use crate::foundation::hover_intent::HoverGroup;
use crate::foundation::modality::focus_ring;
use crate::foundation::overlay::OverlayCx;
use crate::foundation::placement::{Placed, Side};
use crate::foundation::popper::AnchorHandle;
use crate::foundation::press::{TriggerElement, TriggerWiring};
use crate::foundation::theme::Theme;
use crate::foundation::window_ui::WindowUi;

pub type Callback<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;
pub type Content = Rc<dyn Fn(&OverlayCx, &mut Window, &mut App) -> AnyElement>;
pub type TriggerFn = Box<dyn FnOnce(TriggerWiring) -> AnyElement>;

pub fn trigger_fn(trigger: impl TriggerElement + 'static) -> TriggerFn {
    Box::new(move |wiring| trigger.wire(wiring))
}

pub fn content_fn<E: IntoElement>(
    f: impl Fn(&OverlayCx, &mut Window, &mut App) -> E + 'static,
) -> Content {
    Rc::new(move |ocx, window, cx| f(ocx, window, cx).into_any_element())
}

pub fn now(cx: &App) -> Instant {
    cx.background_executor().now()
}

pub fn open_state(
    id: &ElementId,
    open: Option<bool>,
    default_open: bool,
    on_change: Option<Callback<bool>>,
    window: &mut Window,
    cx: &mut App,
) -> Bound<bool> {
    let controlled = Controlled::new(default_open).maybe_value(open);
    let controlled = match on_change {
        Some(f) => controlled.on_change(move |open, window, cx| f(open, window, cx)),
        None => controlled,
    };
    controlled.bind(id, window, cx)
}

pub fn closer(
    open: Bound<bool>,
    on_close: Option<Callback<Close>>,
) -> impl Fn(&Close, &mut Window, &mut App) + 'static {
    move |close, window, cx| {
        open.set(false, window, cx);
        if let Some(on_close) = &on_close {
            on_close(close, window, cx);
        }
    }
}

pub fn anchor(
    id: &ElementId,
    slot: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> AnchorHandle {
    keyed(id, slot, window, cx, |_, _| AnchorHandle::new())
        .read(cx)
        .clone()
}

pub fn focus_handle(
    id: &ElementId,
    slot: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    keyed(id, slot, window, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

pub fn tooltip_group(window: &Window, cx: &mut App) -> Entity<HoverGroup> {
    let ui = WindowUi::of(window, cx);
    ui.update(cx, |ui, cx| ui.slot(cx, |_| HoverGroup::default()))
}

pub fn surface(el: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
    card(el.occlude(), theme)
}

pub fn card(el: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_col()
        .bg(theme.color.overlay)
        .border_1()
        .border_color(theme.color.border)
        .rounded(theme.radius.lg)
        .shadow(theme.shadow.popup.clone())
        .text_color(theme.color.text)
        .text_size(theme.text.ui)
}

pub fn modal_surface(el: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
    el.occlude()
        .flex()
        .flex_col()
        .bg(theme.color.overlay)
        .border_1()
        .border_color(theme.color.border)
        .shadow(theme.shadow.modal.clone())
        .text_color(theme.color.text)
        .text_size(theme.text.ui)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Accent,
    Danger,
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tone: Tone,
    theme: &Theme,
) -> Stateful<Div> {
    let (bg, fg, border) = match tone {
        Tone::Plain => (
            theme.color.surface_raised,
            theme.color.text,
            theme.color.border,
        ),
        Tone::Accent => (
            theme.color.accent,
            theme.color.on_accent,
            theme.color.accent,
        ),
        Tone::Danger => (
            theme.color.danger,
            theme.color.on_danger,
            theme.color.danger,
        ),
    };
    focus_ring(
        node(id, Role::Button)
            .tab_index(0)
            .flex()
            .items_center()
            .justify_center()
            .h(theme.size.control)
            .px(theme.space.lg)
            .rounded(theme.radius.md)
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(fg)
            .when(tone == Tone::Plain, |el| {
                el.hover(|el| el.bg(theme.color.hover))
                    .active(|el| el.bg(theme.color.pressed))
            })
            .when(tone != Tone::Plain, |el| {
                el.hover(|el| el.opacity(0.92))
                    .active(|el| el.opacity(0.84))
            })
            .child(label.into()),
        theme,
    )
}

pub const ARROW: Pixels = px(12.);

pub fn arrow(placed: &Placed, anchor: Option<gpui::Bounds<Pixels>>, theme: &Theme) -> AnyElement {
    let b = placed.bounds;
    let side = placed.placement.side;
    let half = ARROW / 2.;
    let along = match (side, anchor) {
        (Side::Top | Side::Bottom, Some(a)) => a.center().x - b.left(),
        (Side::Left | Side::Right, Some(a)) => a.center().y - b.top(),
        (Side::Top | Side::Bottom, None) => b.size.width / 2.,
        (Side::Left | Side::Right, None) => b.size.height / 2.,
    };
    let span = match side {
        Side::Top | Side::Bottom => b.size.width,
        Side::Left | Side::Right => b.size.height,
    };
    let along = along.clamp(ARROW, (span - ARROW).max(ARROW)) - half;
    let (fill, line) = (theme.color.overlay, theme.color.border);
    let tip = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (o, w, h) = (bounds.origin, bounds.size.width, bounds.size.height);
            let (a, b, c) = match side {
                Side::Bottom => (
                    point(o.x, o.y + h),
                    point(o.x + w / 2., o.y),
                    point(o.x + w, o.y + h),
                ),
                Side::Top => (
                    point(o.x, o.y),
                    point(o.x + w / 2., o.y + h),
                    point(o.x + w, o.y),
                ),
                Side::Right => (
                    point(o.x + w, o.y),
                    point(o.x, o.y + h / 2.),
                    point(o.x + w, o.y + h),
                ),
                Side::Left => (
                    point(o.x, o.y),
                    point(o.x + w, o.y + h / 2.),
                    point(o.x, o.y + h),
                ),
            };
            let mut path = gpui::PathBuilder::fill();
            path.move_to(a);
            path.line_to(b);
            path.line_to(c);
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, fill);
            }
            let mut edge = gpui::PathBuilder::stroke(px(1.));
            edge.move_to(a);
            edge.line_to(b);
            edge.line_to(c);
            if let Ok(edge) = edge.build() {
                window.paint_path(edge, line);
            }
        },
    )
    .size_full();
    let el = div().absolute();
    let el = match side {
        Side::Bottom => el.top(-half).left(along).w(ARROW).h(half),
        Side::Top => el.bottom(-half).left(along).w(ARROW).h(half),
        Side::Right => el.left(-half).top(along).w(half).h(ARROW),
        Side::Left => el.right(-half).top(along).w(half).h(ARROW),
    };
    el.child(tip).into_any_element()
}

pub fn shortcut_text(keys: &str) -> SharedString {
    let mac = cfg!(target_os = "macos");
    let mut out = String::new();
    for part in keys.split('-') {
        let shown = match (part, mac) {
            ("cmd", true) | ("secondary", true) => "⌘",
            ("cmd", false) | ("secondary", false) | ("ctrl", false) => "Ctrl+",
            ("ctrl", true) => "⌃",
            ("alt", true) => "⌥",
            ("alt", false) => "Alt+",
            ("shift", true) => "⇧",
            ("shift", false) => "Shift+",
            ("backspace", true) => "⌫",
            ("delete", true) => "⌦",
            ("enter", true) => "↩",
            ("escape", true) => "⎋",
            ("tab", true) => "⇥",
            (key, _) => {
                out.extend(key.chars().flat_map(char::to_uppercase));
                continue;
            }
        };
        out.push_str(shown);
    }
    out.into()
}

pub fn aria_shortcut(keys: &str) -> SharedString {
    let parts: Vec<String> = keys
        .split('-')
        .map(|part| match part {
            "cmd" => "Meta".to_string(),
            "secondary" if cfg!(target_os = "macos") => "Meta".to_string(),
            "secondary" | "ctrl" => "Control".to_string(),
            "alt" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            key => key.chars().flat_map(char::to_uppercase).collect(),
        })
        .collect();
    parts.join("+").into()
}
