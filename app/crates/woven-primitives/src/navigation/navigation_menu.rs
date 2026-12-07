use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Bounds, Div, ElementId, Entity, FocusHandle, HoverListenerMode, InteractiveElement,
    IntoElement, ParentElement, Pixels, Point, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Task, Window, div, point, px,
};

use crate::foundation::a11y::{in_set, node, orientation};
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::Key;
use crate::foundation::dismiss::{DismissOn, Escape};
use crate::foundation::hover::{Hovering, OnHoverChange, hover_enter, hoverable};
use crate::foundation::hover_intent::Intent;
use crate::foundation::motion::now;
use crate::foundation::overlay::{AnchorSource, FocusPolicy};
use crate::foundation::placement::Placement;
use crate::foundation::popper::{AnchorHandle, PopperOptions};
use crate::foundation::popup::Popup;
use crate::foundation::styling::part_item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::{CORRIDOR, Theme};
use crate::impl_primitive;
use crate::navigation::support::{Render, render_fn};

pub const OPEN_DELAY: Duration = Duration::from_millis(200);
pub const SKIP_DELAY: Duration = Duration::from_millis(300);
pub const REST_DELAY: Duration = Duration::from_millis(300);
const AIM_SLACK: f32 = 8.;

const VIEWPORT: DismissOn = DismissOn {
    escape: Escape::Consume,
    press_outside: true,
    focus_outside: false,
    window_blur: true,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationMenuPart {
    List,
    Trigger,
    Viewport,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavigationMenuSnapshot {
    pub open: Option<Key>,
    pub key: Option<Key>,
    pub active: bool,
    pub disabled: bool,
    pub link: bool,
    pub vertical: bool,
}

pub struct NavItem {
    key: Key,
    label: SharedString,
    content: Option<Render>,
    disabled: bool,
}

impl NavItem {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            content: None,
            disabled: false,
        }
    }

    pub fn content<E: IntoElement>(
        mut self,
        f: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(render_fn(f));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opener {
    Hover,
    Pointer,
    Keyboard,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    apex: Point<Pixels>,
    last: Point<Pixels>,
}

fn raw(at: Point<Pixels>) -> Point<f32> {
    point(at.x.as_f32(), at.y.as_f32())
}

fn in_triangle(p: Point<f32>, a: Point<f32>, b: Point<f32>, c: Point<f32>) -> bool {
    let sign = |p1: Point<f32>, p2: Point<f32>, p3: Point<f32>| {
        (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
    };
    let (d1, d2, d3) = (sign(p, a, b), sign(p, b, c), sign(p, c, a));
    let negative = d1 < 0. || d2 < 0. || d3 < 0.;
    let positive = d1 > 0. || d2 > 0. || d3 > 0.;
    !(negative && positive)
}

impl Aim {
    pub fn new(apex: Point<Pixels>) -> Self {
        Self { apex, last: apex }
    }

    pub fn holds(&mut self, at: Point<Pixels>, panel: Bounds<Pixels>, vertical: bool) -> bool {
        let (apex, p, last) = (raw(self.apex), raw(at), raw(self.last));
        let (left, top) = (panel.left().as_f32(), panel.top().as_f32());
        let (right, bottom) = (panel.right().as_f32(), panel.bottom().as_f32());
        let (inside, near, now, before) = match vertical {
            true => {
                let near = if left >= apex.x { left } else { right };
                let (a, b) = (
                    point(near, top - AIM_SLACK),
                    point(near, bottom + AIM_SLACK),
                );
                (in_triangle(p, apex, a, b), near, p.x, last.x)
            }
            false => {
                let near = if top >= apex.y { top } else { bottom };
                let (a, b) = (
                    point(left - AIM_SLACK, near),
                    point(right + AIM_SLACK, near),
                );
                (in_triangle(p, apex, a, b), near, p.y, last.y)
            }
        };
        let progressing = (near - now).abs() <= (near - before).abs() + 1.;
        self.last = at;
        inside && progressing
    }
}

pub fn along_bar(from: Point<Pixels>, at: Point<Pixels>, vertical: bool) -> bool {
    let (dx, dy) = (
        (at.x - from.x).as_f32().abs(),
        (at.y - from.y).as_f32().abs(),
    );
    let (toward, sideways) = match vertical {
        true => (dx, dy),
        false => (dy, dx),
    };
    sideways > toward * 3.
}

pub struct NavState {
    pending: Option<Key>,
    suppressed: Option<Key>,
    opener: Option<Opener>,
    enter_panel: bool,
    refocus: bool,
    panel: FocusHandle,
    shown: Option<Key>,
    aim: Option<Aim>,
    pointer_on: Option<Key>,
    from: Option<Point<Pixels>>,
    at: Option<Point<Pixels>>,
    rest: Option<Task<()>>,
    handles: HashMap<Key, FocusHandle>,
    bar: AnchorHandle,
    viewport: AnchorHandle,
    anchor: AnchorHandle,
}

impl NavState {
    fn new(cx: &mut App) -> Self {
        Self {
            pending: None,
            suppressed: None,
            opener: None,
            enter_panel: false,
            refocus: false,
            panel: cx.focus_handle(),
            shown: None,
            aim: None,
            pointer_on: None,
            from: None,
            at: None,
            rest: None,
            handles: HashMap::new(),
            bar: AnchorHandle::new(),
            viewport: AnchorHandle::new(),
            anchor: AnchorHandle::new(),
        }
    }

    pub fn by_keyboard(&self) -> bool {
        self.opener == Some(Opener::Keyboard)
    }

    pub fn resting(&self) -> bool {
        self.rest.is_some()
    }

    pub fn aiming(&self) -> bool {
        self.aim.is_some()
    }

    fn handle(&mut self, key: &Key, cx: &mut App) -> FocusHandle {
        self.handles
            .entry(key.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }
}

pub type OnNavigate = Rc<dyn Fn(&Key, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct NavigationMenu {
    id: ElementId,
    value: Controlled<Option<Key>>,
    items: Vec<NavItem>,
    delay: Duration,
    vertical: bool,
    label: SharedString,
    on_navigate: Option<OnNavigate>,
    styling: Styling<NavigationMenuSnapshot, NavigationMenuPart>,
}

impl_primitive!(NavigationMenu {
    snapshot: NavigationMenuSnapshot,
    part: NavigationMenuPart
});

impl NavigationMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: Controlled::new(None),
            items: Vec::new(),
            delay: OPEN_DELAY,
            vertical: false,
            label: "Main".into(),
            on_navigate: None,
            styling: Styling::new(),
        }
    }

    pub fn item(mut self, item: NavItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn value(mut self, value: Option<Key>) -> Self {
        self.value = self.value.value(value);
        self
    }

    pub fn default_value(mut self, value: Option<Key>) -> Self {
        self.value = self.value.default_value(value);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Option<Key>, &mut Window, &mut App) + 'static) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    pub fn on_navigate(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
}

fn themed_list(el: Stateful<Div>, snap: &NavigationMenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .when(snap.vertical, |el| el.flex_col().items_stretch())
        .when(!snap.vertical, |el| el.items_center())
        .gap(theme.space.xxs)
}

fn themed_trigger(
    el: Stateful<Div>,
    snap: &NavigationMenuSnapshot,
    theme: &Theme,
) -> Stateful<Div> {
    let (hover, ring) = (theme.color.hover, theme.focus_ring());
    el.flex()
        .items_center()
        .h(theme.size.control)
        .px(theme.space.lg)
        .rounded(theme.radius.md)
        .text_size(theme.text.ui)
        .font_weight(theme.text.medium)
        .text_color(match snap.disabled {
            true => theme.color.text_disabled,
            false => theme.color.text,
        })
        .when(snap.active, |el| el.bg(theme.color.hover))
        .when(!snap.disabled, |el| {
            el.cursor_pointer().hover(move |s| s.bg(hover))
        })
        .focus_visible(ring)
}

fn themed_viewport(el: Stateful<Div>, _: &NavigationMenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.min_w(px(240.)).p(theme.space.lg)
}

#[derive(Clone)]
struct Menu {
    bound: Bound<Option<Key>>,
    state: Entity<NavState>,
    hovering: Entity<Hovering>,
    openable: Rc<[Key]>,
    reachable: Rc<[Key]>,
    vertical: bool,
}

impl Menu {
    fn has_content(&self, key: &Key) -> bool {
        self.openable.contains(key)
    }

    fn open(&self, key: Key, opener: Opener, enter: bool, window: &mut Window, cx: &mut App) {
        if !self.has_content(&key) {
            return;
        }
        self.state.update(cx, |s, _| {
            s.opener = Some(opener);
            s.enter_panel = enter;
            s.pending = Some(key.clone());
            s.suppressed = None;
            s.shown = Some(key.clone());
            s.aim = None;
            s.rest = None;
        });
        self.bound.set(Some(key), window, cx);
    }

    fn close(&self, suppress: Option<Key>, window: &mut Window, cx: &mut App) {
        let at = now(cx);
        self.state.update(cx, |s, _| {
            s.pending = None;
            s.suppressed = suppress;
            s.opener = None;
            s.aim = None;
            s.rest = None;
        });
        self.hovering.update(cx, |h, cx| {
            h.leave_at(at);
            cx.notify();
        });
        self.bound.set(None, window, cx);
    }

    fn is_open(&self, cx: &App) -> bool {
        self.bound.latest(cx).is_some()
    }

    fn track(&self, at: Point<Pixels>, cx: &mut App) {
        self.state.update(cx, |s, _| {
            if s.at != Some(at) {
                s.from = s.at;
                s.at = Some(at);
            }
        });
    }

    fn crossing(&self, at: Point<Pixels>, cx: &mut App) -> bool {
        let vertical = self.vertical;
        self.state.update(cx, |s, _| {
            let panel = s.viewport.bounds();
            let along =
                matches!((s.from, s.at), (Some(from), Some(to)) if along_bar(from, to, vertical));
            match (s.aim.as_mut(), panel) {
                (Some(aim), Some(panel)) if !along => aim.holds(at, panel, vertical),
                _ => false,
            }
        })
    }

    fn rest_on(&self, key: Key, window: &mut Window, cx: &mut App) {
        let menu = self.clone();
        let executor = cx.background_executor().clone();
        let task = window.spawn(cx, async move |cx| {
            executor.timer(REST_DELAY).await;
            cx.update(|window, cx| {
                let here = menu.state.update(cx, |s, _| {
                    s.rest = None;
                    s.aim = None;
                    s.pointer_on.as_ref() == Some(&key)
                });
                if here {
                    menu.switch(&key, window, cx);
                }
            })
            .ok();
        });
        self.state.update(cx, |s, _| s.rest = Some(task));
    }

    fn hovered(&self, key: &Key, window: &mut Window, cx: &mut App) {
        let at = window.mouse_position();
        self.track(at, cx);
        let open = self.bound.latest(cx);
        self.state.update(cx, |s, _| {
            let from_open = open.is_some() && s.pointer_on == open && open.as_ref() != Some(key);
            if from_open && s.aim.is_none() && s.viewport.bounds().is_some() {
                s.aim = s.from.map(Aim::new);
            }
            s.pointer_on = Some(key.clone());
        });
        if open.as_ref() == Some(key) {
            return;
        }
        if open.is_some() && self.crossing(at, cx) {
            self.rest_on(key.clone(), window, cx);
            return;
        }
        self.state.update(cx, |s, _| s.rest = None);
        self.switch(key, window, cx);
    }

    fn moved_on(&self, key: &Key, window: &mut Window, cx: &mut App) {
        self.track(window.mouse_position(), cx);
        let aiming = self.state.read(cx).aim.is_some();
        if aiming && self.bound.latest(cx).as_ref() != Some(key) {
            self.hovered(key, window, cx);
        }
    }

    fn switch(&self, key: &Key, window: &mut Window, cx: &mut App) {
        if !self.has_content(key) {
            self.state.update(cx, |s, _| {
                s.pending = None;
                s.suppressed = None;
            });
            if self.is_open(cx) {
                self.close(None, window, cx);
            }
            return;
        }
        let suppressed = self.state.read(cx).suppressed.as_ref() == Some(key);
        if suppressed {
            return;
        }
        self.state.update(cx, |s, _| {
            s.pending = Some(key.clone());
            s.suppressed = None;
        });
        if self.is_open(cx) {
            self.open(key.clone(), Opener::Hover, false, window, cx);
        } else {
            hover_enter(&self.hovering, &self.on_hover_change(), window, cx);
        }
    }

    fn left_trigger(&self, key: &Key, window: &mut Window, cx: &mut App) {
        let at = window.mouse_position();
        self.track(at, cx);
        let open = self.bound.latest(cx).as_ref() == Some(key);
        self.state.update(cx, |s, _| {
            if s.suppressed.as_ref() == Some(key) {
                s.suppressed = None;
            }
            if s.pending.as_ref() == Some(key) {
                s.pending = None;
            }
            if s.pointer_on.as_ref() == Some(key) {
                s.pointer_on = None;
            }
            if open && s.viewport.bounds().is_some() {
                s.aim = Some(Aim::new(at));
            }
        });
    }

    fn pressed(&self, key: &Key, keyboard: bool, window: &mut Window, cx: &mut App) {
        self.focus(key, window, cx);
        if self.bound.latest(cx).as_ref() != Some(key) {
            let opener = match keyboard {
                true => Opener::Keyboard,
                false => Opener::Pointer,
            };
            self.open(key.clone(), opener, false, window, cx);
            return;
        }
        let hovered = self.state.read(cx).opener == Some(Opener::Hover);
        if hovered && !keyboard {
            self.state
                .update(cx, |s, _| s.opener = Some(Opener::Pointer));
            return;
        }
        self.close(Some(key.clone()), window, cx);
    }

    fn focus(&self, key: &Key, window: &mut Window, cx: &mut App) {
        let handle = self.state.read(cx).handles.get(key).cloned();
        if let Some(handle) = handle {
            window.focus(&handle, cx);
        }
    }

    fn focused(&self, window: &Window, cx: &App) -> Option<usize> {
        let s = self.state.read(cx);
        self.reachable.iter().position(|key| {
            s.handles
                .get(key)
                .is_some_and(|handle| handle.is_focused(window))
        })
    }

    fn step(&self, pick: impl FnOnce(usize, usize) -> usize, window: &mut Window, cx: &mut App) {
        let Some(at) = self.focused(window, cx) else {
            return;
        };
        let count = self.reachable.len();
        let next = pick(at, count).min(count.saturating_sub(1));
        if let Some(key) = self.reachable.get(next).cloned() {
            self.focus(&key, window, cx);
        }
    }

    fn enter(&self, window: &mut Window, cx: &mut App) {
        let Some(at) = self.focused(window, cx) else {
            return;
        };
        if let Some(key) = self.reachable.get(at).cloned() {
            let open = self.is_open(cx);
            self.open(key, Opener::Keyboard, true, window, cx);
            self.state.update(cx, |s, _| s.refocus = open);
        }
    }

    fn on_hover_change(&self) -> OnHoverChange {
        let menu = self.clone();
        Rc::new(move |open, window, cx| match open {
            true => {
                let (pending, suppressed) = {
                    let s = menu.state.read(cx);
                    (s.pending.clone(), s.suppressed.clone())
                };
                if let Some(key) = pending
                    && suppressed.as_ref() != Some(&key)
                    && menu.has_content(&key)
                {
                    menu.open(key, Opener::Hover, false, window, cx);
                }
            }
            false => {
                if !menu.is_open(cx) {
                    return;
                }
                let at = window.mouse_position();
                let (bar, viewport) = {
                    let s = menu.state.read(cx);
                    (s.bar.bounds(), s.viewport.bounds())
                };
                if [bar, viewport]
                    .into_iter()
                    .flatten()
                    .any(|b| b.contains(&at))
                {
                    let at = now(cx);
                    menu.hovering.update(cx, |h, _| h.enter_at(at, true));
                    return;
                }
                menu.state.update(cx, |s, _| {
                    s.aim = None;
                    s.rest = None;
                });
                menu.bound.set(None, window, cx)
            }
        })
    }
}

impl RenderOnce for NavigationMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let vertical = self.vertical;
        let bound = self.value.bind(&id, window, cx);
        let openable: Rc<[Key]> = (self.items.iter())
            .filter(|item| item.content.is_some() && !item.disabled)
            .map(|item| item.key.clone())
            .collect();
        let reachable: Rc<[Key]> = (self.items.iter())
            .filter(|item| !item.disabled)
            .map(|item| item.key.clone())
            .collect();
        let open = bound.get().clone().filter(|key| openable.contains(key));
        let state = keyed(&id, "nav", window, cx, |_, cx| NavState::new(cx));
        state.update(cx, |s, _| {
            s.handles.retain(|key, _| reachable.contains(key));
            if open.is_some() {
                s.shown = open.clone();
            }
        });
        let (bar, viewport, anchor, shown) = {
            let s = state.read(cx);
            (
                s.bar.clone(),
                s.viewport.clone(),
                s.anchor.clone(),
                s.shown.clone(),
            )
        };
        let delay = self.delay;
        let (target, bar_inside) = (viewport.clone(), bar.clone());
        let hovering = keyed(&id, "hovering", window, cx, move |_, _| {
            Hovering::new(Intent::new(delay).with_grace(SKIP_DELAY))
                .corridor(target, CORRIDOR)
                .also_inside(bar_inside)
        });
        let menu = Menu {
            bound,
            state: state.clone(),
            hovering: hovering.clone(),
            openable,
            reachable,
            vertical,
        };
        let on_hover = menu.on_hover_change();
        let count = self.items.len();
        let mut triggers = Vec::with_capacity(count);
        for (ix, item) in self.items.iter().enumerate() {
            let link = item.content.is_none();
            let snap = NavigationMenuSnapshot {
                open: open.clone(),
                key: Some(item.key.clone()),
                active: open.as_ref() == Some(&item.key),
                disabled: item.disabled,
                link,
                vertical,
            };
            let role = if link { Role::Link } else { Role::Button };
            let el = in_set(
                node(part_item_id(&id, "trigger", &item.key), role),
                ix,
                count,
            )
            .aria_label(item.label.clone())
            .when(!link, |el| el.aria_expanded(snap.active))
            .child(item.label.clone())
            .when(shown.as_ref() == Some(&item.key), |el| {
                el.child(anchor.track())
            })
            .when(!item.disabled, |el| {
                let (hover, moves, press) = (menu.clone(), menu.clone(), menu.clone());
                let key = item.key.clone();
                let (hover_key, move_key) = (key.clone(), key.clone());
                let navigate = self.on_navigate.clone();
                let handle = state.update(cx, |s, cx| s.handle(&key, cx));
                el.track_focus(&handle.tab_stop(true))
                    .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
                    .on_hover(move |inside, window, cx| match inside {
                        true => hover.hovered(&hover_key, window, cx),
                        false => hover.left_trigger(&hover_key, window, cx),
                    })
                    .on_mouse_move(move |_, window, cx| moves.moved_on(&move_key, window, cx))
                    .on_click(move |click, window, cx| {
                        if press.has_content(&key) {
                            press.pressed(&key, click.is_keyboard(), window, cx);
                            return;
                        }
                        press.focus(&key, window, cx);
                        press.close(None, window, cx);
                        if let Some(navigate) = &navigate {
                            navigate(&key, window, cx);
                        }
                    })
            });
            triggers.push(self.styling.part(
                NavigationMenuPart::Trigger,
                el,
                &snap,
                themed_trigger,
                window,
                cx,
            ));
        }
        let base = NavigationMenuSnapshot {
            open: open.clone(),
            key: None,
            active: open.is_some(),
            disabled: false,
            link: false,
            vertical,
        };
        let back = |at: usize, _: usize| at.saturating_sub(1);
        let ahead = |at: usize, _: usize| at + 1;
        let (next_menu, prev_menu, enter_menu) = (menu.clone(), menu.clone(), menu.clone());
        let tracker = menu.clone();
        let list = orientation(node(part_id(&id, "list"), Role::List), vertical)
            .key_context(WP_ROVING)
            .child(bar.track())
            .on_mouse_move(move |_, window, cx| tracker.track(window.mouse_position(), cx))
            .map(|el| match vertical {
                true => el
                    .on_action(move |_: &MoveDown, window, cx| next_menu.step(ahead, window, cx))
                    .on_action(move |_: &MoveUp, window, cx| prev_menu.step(back, window, cx))
                    .on_action(move |_: &MoveRight, window, cx| enter_menu.enter(window, cx)),
                false => el
                    .on_action(move |_: &MoveRight, window, cx| next_menu.step(ahead, window, cx))
                    .on_action(move |_: &MoveLeft, window, cx| prev_menu.step(back, window, cx))
                    .on_action(move |_: &MoveDown, window, cx| enter_menu.enter(window, cx)),
            })
            .on_action({
                let menu = menu.clone();
                move |_: &MoveFirst, window, cx| menu.step(|_, _| 0, window, cx)
            })
            .on_action({
                let menu = menu.clone();
                move |_: &MoveLast, window, cx| menu.step(|_, count| count, window, cx)
            })
            .children(triggers);
        let list = self.styling.part(
            NavigationMenuPart::List,
            list,
            &base,
            themed_list,
            window,
            cx,
        );
        let list = hoverable(list, &hovering, on_hover.clone())
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent);
        let content = (open.as_ref())
            .and_then(|key| self.items.iter().find(|item| &item.key == key))
            .and_then(|item| item.content.clone());
        let enter_panel = state.read(cx).enter_panel;
        let surface_style = self.styling.clone();
        let surface_snap = base.clone();
        let closing = menu.clone();
        let held = hovering.clone();
        let inside = state.clone();
        let focus_panel = state.clone();
        let popup = Popup::new(part_id(&id, "viewport"))
            .open(content.is_some())
            .anchor(AnchorSource::Element(anchor))
            .also_inside(bar)
            .options(PopperOptions {
                placement: match vertical {
                    true => Placement::RIGHT_START,
                    false => Placement::BOTTOM_START,
                },
                side_offset: px(6.),
                ..PopperOptions::default()
            })
            .dismiss_on(VIEWPORT)
            .focus(match enter_panel {
                true => FocusPolicy::Take,
                false => FocusPolicy::Stay,
            })
            .role(Role::Group)
            .surface(move |el, window, cx| {
                let theme = Theme::of(window, cx);
                let inside = inside.clone();
                let el = el
                    .rounded(theme.radius.lg)
                    .border_1()
                    .border_color(theme.color.border)
                    .bg(theme.color.overlay)
                    .shadow(theme.shadow.popup.clone())
                    .child(viewport.track())
                    .on_mouse_move(move |_, _, cx| {
                        inside.update(cx, |s, _| {
                            s.aim = None;
                            s.rest = None;
                        })
                    });
                let el = surface_style.part(
                    NavigationMenuPart::Viewport,
                    el,
                    &surface_snap,
                    themed_viewport,
                    window,
                    cx,
                );
                hoverable(el, &held, on_hover.clone())
            })
            .on_close(move |_, window, cx| {
                let current = closing.bound.latest(cx);
                closing.close(current, window, cx);
            })
            .content(move |_, window, cx| {
                let panel = focus_panel.update(cx, |s, _| {
                    let refocus = std::mem::take(&mut s.refocus);
                    (s.panel.clone(), refocus)
                });
                if let (handle, true) = &panel {
                    let handle = handle.clone();
                    window.defer(cx, move |window, cx| {
                        window.focus(&handle, cx);
                        window.focus_next(cx);
                        if !handle.contains_focused(window, cx) {
                            window.focus(&handle, cx);
                        }
                    });
                }
                div()
                    .track_focus(&panel.0)
                    .children(content.as_ref().map(|render| render(window, cx)))
                    .into_any_element()
            });
        let root = node(id, Role::Navigation)
            .aria_label(self.label.clone())
            .child(list)
            .child(popup);
        self.styling
            .root(root, &base, |el, _, _| el.flex(), window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::foundation::probe;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{
        advance, focused_in, harness, hover, keys, mark, press, redraw, tap,
    };

    type Log = Rc<RefCell<Vec<String>>>;

    fn panel(name: &'static str) -> impl Fn(&mut Window, &mut App) -> Stateful<Div> + 'static {
        move |_, _| node(name, Role::GenericContainer).w(px(200.)).h(px(80.))
    }

    type Slot = Rc<RefCell<Option<FocusHandle>>>;

    fn linked_panel(slot: Slot) -> impl Fn(&mut Window, &mut App) -> Stateful<Div> + 'static {
        move |_, cx| {
            let handle = (slot.borrow_mut())
                .get_or_insert_with(|| cx.focus_handle().tab_stop(true))
                .clone();
            node("docs-panel", Role::GenericContainer)
                .w(px(200.))
                .h(px(80.))
                .child(
                    node("docs-link", Role::Link)
                        .size(px(40.))
                        .track_focus(&handle),
                )
        }
    }

    fn menu(log: &Log) -> NavigationMenu {
        let (changes, visits) = (log.clone(), log.clone());
        NavigationMenu::new("nav")
            .item(NavItem::new("docs", "Docs").content(panel("docs-panel")))
            .item(NavItem::new("blog", "Blog").content(panel("blog-panel")))
            .item(
                NavItem::new("off", "Off")
                    .content(panel("off-panel"))
                    .disabled(true),
            )
            .item(NavItem::new("about", "About"))
            .on_change(move |value, _, _| changes.borrow_mut().push(format!("{value:?}")))
            .on_navigate(move |key, _, _| visits.borrow_mut().push(format!("go {key}")))
    }

    fn linked(log: &Log, slot: &Slot) -> NavigationMenu {
        let visits = log.clone();
        NavigationMenu::new("nav")
            .item(NavItem::new("docs", "Docs").content(linked_panel(slot.clone())))
            .item(NavItem::new("blog", "Blog").content(panel("blog-panel")))
            .item(NavItem::new("about", "About"))
            .on_navigate(move |key, _, _| visits.borrow_mut().push(format!("go {key}")))
    }

    fn with(
        cx: &mut TestAppContext,
        make: impl Fn(&Log) -> NavigationMenu + 'static,
    ) -> (Log, &mut VisualTestContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| div().p(px(20.)).child(make(&held)));
        (log, cx)
    }

    fn showing() -> Option<&'static str> {
        ["docs", "blog", "off"]
            .into_iter()
            .find(|name| probe::find(&format!("{name}-panel")).is_some())
    }

    fn move_to(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.run_until_parked();
    }

    fn glide(
        cx: &mut VisualTestContext,
        from: gpui::Point<gpui::Pixels>,
        to: gpui::Point<gpui::Pixels>,
        steps: usize,
    ) -> Vec<gpui::Point<gpui::Pixels>> {
        (1..=steps)
            .map(|step| {
                let t = step as f32 / steps as f32;
                let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
                move_to(cx, at);
                at
            })
            .collect()
    }

    fn link_focused(cx: &mut VisualTestContext, slot: &Slot) -> bool {
        let handle = slot.borrow().clone();
        handle.is_some_and(|handle| focused_in(cx, &handle))
    }

    #[gpui::test]
    fn hovering_a_trigger_opens_its_content_after_the_intent_delay(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        assert_eq!(showing(), None);
        advance(cx, 199);
        assert_eq!(showing(), None);
        advance(cx, 1);
        assert_eq!(showing(), Some("docs"));
        advance(cx, 200);
        redraw(cx);
        assert!(
            mark("nav-viewport-surface").bounds.top() >= mark("nav-trigger-docs").bounds.bottom()
        );
    }

    #[gpui::test]
    fn leaving_a_trigger_before_the_delay_cancels_the_open(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        advance(cx, 120);
        move_to(cx, point(px(900.), px(700.)));
        advance(cx, 500);
        assert_eq!(showing(), None);
        assert!(log.borrow().is_empty());
    }

    #[gpui::test]
    fn while_open_a_sibling_trigger_switches_the_shared_viewport_instantly(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        advance(cx, 200);
        hover(cx, "nav-trigger-blog");
        assert_eq!(showing(), Some("blog"));
        hover(cx, "nav-trigger-off");
        assert_eq!(
            showing(),
            Some("blog"),
            "a disabled trigger never takes over"
        );
        assert_eq!(*log.borrow(), ["Some(\"docs\")", "Some(\"blog\")"]);
    }

    #[gpui::test]
    fn the_viewport_lines_up_with_the_open_trigger_and_follows_a_switch(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        advance(cx, 400);
        redraw(cx);
        let docs = mark("nav-trigger-docs").bounds;
        let surface = mark("nav-viewport-surface").bounds;
        assert!(
            (surface.left() - docs.left()).abs() <= px(1.),
            "{surface:?} vs {docs:?}"
        );
        hover(cx, "nav-trigger-blog");
        advance(cx, 400);
        redraw(cx);
        let blog = mark("nav-trigger-blog").bounds;
        let surface = mark("nav-viewport-surface").bounds;
        assert!(
            (surface.left() - blog.left()).abs() <= px(1.),
            "{surface:?} vs {blog:?}"
        );
        assert!(surface.top() >= blog.bottom());
    }

    #[gpui::test]
    fn moving_along_the_bar_to_another_trigger_switches_before_the_pointer_rests(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        advance(cx, 400);
        redraw(cx);
        let (docs, blog) = (
            mark("nav-trigger-docs").bounds,
            mark("nav-trigger-blog").bounds,
        );
        let gap = (docs.right() + blog.left()) / 2.;
        let y = docs.center().y;
        for (dx, drift) in [(-6., 0.), (0., 1.), (6., 2.), (12., 3.)] {
            move_to(cx, point(gap + px(dx), y + px(drift)));
        }
        assert_eq!(showing(), Some("blog"));
    }

    #[gpui::test]
    fn crossing_another_trigger_on_the_way_to_the_open_panel_keeps_the_panel(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        advance(cx, 400);
        redraw(cx);
        let docs = mark("nav-trigger-docs").bounds;
        let blog = mark("nav-trigger-blog").bounds;
        let surface = mark("nav-viewport-surface").bounds;
        let start = point(docs.right() - px(6.), docs.top() + px(6.));
        move_to(cx, start);
        let goal = point(
            surface.left() + surface.size.width * 0.75,
            surface.top() + surface.size.height * 0.8,
        );
        let path = glide(cx, start, goal, 12);
        assert!(
            path.iter().any(|at| blog.contains(at)),
            "the path crossed the Blog trigger: {path:?} vs {blog:?}"
        );
        assert_eq!(showing(), Some("docs"));
        advance(cx, 600);
        assert_eq!(showing(), Some("docs"));
        assert_eq!(*log.borrow(), ["Some(\"docs\")"]);
    }

    #[gpui::test]
    fn resting_on_a_crossed_trigger_on_the_way_to_the_open_panel_switches_to_it(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = with(cx, menu);
        let docs = mark("nav-trigger-docs").bounds;
        let start = point(docs.right() - px(6.), docs.top() + px(6.));
        move_to(cx, start);
        advance(cx, 400);
        assert_eq!(showing(), Some("docs"));
        redraw(cx);
        let blog = mark("nav-trigger-blog").bounds;
        glide(
            cx,
            start,
            point(blog.left() + px(12.), blog.bottom() - px(4.)),
            4,
        );
        assert_eq!(showing(), Some("docs"), "crossing held the open panel");
        advance(cx, REST_DELAY.as_millis() as u64 - 1);
        assert_eq!(showing(), Some("docs"));
        advance(cx, 1);
        assert_eq!(showing(), Some("blog"), "resting switched");
    }

    #[gpui::test]
    fn the_corridor_keeps_the_viewport_open_on_the_way_down_and_leaving_closes_it(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = with(cx, menu);
        hover(cx, "nav-trigger-blog");
        advance(cx, 400);
        redraw(cx);
        let trigger = mark("nav-trigger-blog").bounds;
        let surface = mark("nav-viewport-surface").bounds;
        let gap = point(trigger.center().x, (trigger.bottom() + surface.top()) / 2.);
        move_to(cx, gap);
        advance(cx, 150);
        assert_eq!(showing(), Some("blog"), "the corridor held");
        move_to(cx, surface.center());
        advance(cx, 1000);
        assert_eq!(showing(), Some("blog"));
        move_to(cx, point(px(900.), px(700.)));
        advance(cx, 500);
        assert_eq!(showing(), None);
    }

    #[gpui::test]
    fn clicking_a_trigger_the_pointer_just_opened_keeps_it_open_and_a_second_click_closes_it(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        advance(cx, 200);
        assert_eq!(showing(), Some("docs"));
        press(cx, "nav-trigger-docs");
        advance(cx, 200);
        assert_eq!(showing(), Some("docs"), "the click confirmed the hover");
        press(cx, "nav-trigger-docs");
        advance(cx, 200);
        assert_eq!(showing(), None);
        assert_eq!(*log.borrow(), ["Some(\"docs\")", "None"]);
    }

    #[gpui::test]
    fn clicking_a_closed_trigger_opens_it_at_once_and_clicking_again_closes_it(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = with(cx, |log| menu(log).delay(Duration::from_secs(2)));
        press(cx, "nav-trigger-docs");
        assert_eq!(showing(), Some("docs"));
        press(cx, "nav-trigger-docs");
        advance(cx, 200);
        assert_eq!(showing(), None);
        advance(cx, 3000);
        assert_eq!(showing(), None, "the resting pointer never reopened it");
    }

    #[gpui::test]
    fn down_opens_from_the_keyboard_and_escape_closes_back_to_the_trigger(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, menu);
        tab(cx);
        keys(cx, "right down");
        assert_eq!(showing(), Some("blog"));
        keys(cx, "escape");
        advance(cx, 200);
        assert_eq!(showing(), None);
        keys(cx, "left");
        tap(cx, "enter");
        assert_eq!(showing(), Some("docs"));
        keys(cx, "escape");
        advance(cx, 200);
        assert_eq!(showing(), None);
        keys(cx, "right");
        tap(cx, "space");
        assert_eq!(showing(), Some("blog"), "focus came back to the trigger");
    }

    #[gpui::test]
    fn enter_opens_a_panel_and_leaves_focus_on_its_trigger_while_down_moves_into_it(
        cx: &mut TestAppContext,
    ) {
        let slot = Slot::default();
        let held = slot.clone();
        let (_, cx) = with(cx, move |log| linked(log, &held));
        tab(cx);
        tap(cx, "enter");
        assert_eq!(showing(), Some("docs"));
        assert!(!link_focused(cx, &slot), "Enter kept focus on the trigger");
        keys(cx, "right");
        tap(cx, "enter");
        assert_eq!(showing(), Some("blog"), "Enter on another trigger switched");
        keys(cx, "left down");
        assert_eq!(showing(), Some("docs"));
        assert!(link_focused(cx, &slot), "Down moved focus into the panel");
        keys(cx, "escape");
        advance(cx, 200);
        assert_eq!(showing(), None);
        assert!(!link_focused(cx, &slot));
        tap(cx, "space");
        assert_eq!(showing(), Some("docs"), "focus returned to the trigger");
        tap(cx, "space");
        advance(cx, 200);
        assert_eq!(showing(), None, "Space toggles");
    }

    #[gpui::test]
    fn arrows_stop_at_the_first_and_last_items_and_skip_disabled_triggers(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, menu);
        tab(cx);
        keys(cx, "left");
        tap(cx, "enter");
        assert_eq!(showing(), Some("docs"), "Left on the first item stayed");
        keys(cx, "right right");
        tap(cx, "enter");
        assert_eq!(*log.borrow().last().unwrap(), "go about", "Off was skipped");
        keys(cx, "right");
        tap(cx, "enter");
        assert_eq!(
            log.borrow()
                .iter()
                .filter(|line| *line == "go about")
                .count(),
            2,
            "Right on the last item stayed"
        );
        keys(cx, "home");
        tap(cx, "enter");
        assert_eq!(showing(), Some("docs"));
    }

    #[gpui::test]
    fn tab_moves_through_every_enabled_trigger_and_link_in_order(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, menu);
        tab(cx);
        tab(cx);
        tap(cx, "enter");
        assert_eq!(showing(), Some("blog"));
        tap(cx, "enter");
        advance(cx, 200);
        tab(cx);
        tap(cx, "enter");
        assert_eq!(
            *log.borrow().last().unwrap(),
            "go about",
            "Off took no tab stop"
        );
    }

    #[gpui::test]
    fn a_vertical_menu_moves_with_down_and_up_and_opens_beside_with_right(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, |log| menu(log).vertical(true));
        tab(cx);
        keys(cx, "down");
        tap(cx, "enter");
        assert_eq!(showing(), Some("blog"));
        keys(cx, "escape");
        advance(cx, 200);
        keys(cx, "up right");
        assert_eq!(showing(), Some("docs"));
        advance(cx, 200);
        redraw(cx);
        let trigger = mark("nav-trigger-docs").bounds;
        let surface = mark("nav-viewport-surface").bounds;
        assert!(
            surface.left() >= trigger.right(),
            "{surface:?} vs {trigger:?}"
        );
        assert!((surface.top() - trigger.top()).abs() <= px(1.));
    }

    #[gpui::test]
    fn a_link_item_navigates_and_never_opens_a_viewport(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, menu);
        press(cx, "nav-trigger-about");
        assert_eq!(showing(), None);
        assert_eq!(*log.borrow(), ["go about"]);
        assert_eq!(mark("nav").label, "Navigation");
        assert_eq!(mark("nav-trigger-about").label, "Link");
        assert_eq!(mark("nav-trigger-docs").label, "Button");
    }

    #[gpui::test]
    fn a_controlled_menu_reports_changes_and_shows_the_owner_value(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, |log| menu(log).value(Some("docs".into())));
        assert_eq!(showing(), Some("docs"));
        tab(cx);
        keys(cx, "right");
        tap(cx, "enter");
        assert_eq!(showing(), Some("docs"));
        assert_eq!(*log.borrow(), ["Some(\"blog\")"]);
    }

    #[gpui::test]
    fn a_press_outside_closes_the_viewport(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, menu);
        press(cx, "nav-trigger-docs");
        assert_eq!(showing(), Some("docs"));
        cx.simulate_click(point(px(700.), px(500.)), Modifiers::none());
        cx.run_until_parked();
        advance(cx, 200);
        assert_eq!(showing(), None);
    }

    #[gpui::test]
    fn closing_an_open_viewport_never_reopens_it_on_the_same_trigger_or_plain_link(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, menu);
        press(cx, "nav-trigger-docs");
        assert_eq!(showing(), Some("docs"));
        press(cx, "nav-trigger-docs");
        advance(cx, 500);
        assert_eq!(showing(), None);
        hover(cx, "nav-trigger-about");
        advance(cx, 500);
        assert_eq!(showing(), None);
        hover(cx, "nav-trigger-blog");
        advance(cx, 200);
        assert_eq!(showing(), Some("blog"));
        keys(cx, "escape");
        advance(cx, 500);
        assert_eq!(showing(), None, "after escape log={:?}", log.borrow());
        let center = mark("nav-trigger-blog").center();
        move_to(cx, center + point(px(3.), px(0.)));
        advance(cx, 500);
        assert_eq!(showing(), None, "after nudge log={:?}", log.borrow());
    }

    #[gpui::test]
    fn sweeping_across_every_trigger_leaves_the_menu_working(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, menu);
        let (first, last) = (
            mark("nav-trigger-docs").bounds,
            mark("nav-trigger-about").bounds,
        );
        let y = first.center().y;
        for _ in 0..3 {
            move_to(cx, point(first.left() - px(10.), y));
            glide(
                cx,
                point(first.left() - px(10.), y),
                point(last.right() + px(10.), y),
                6,
            );
        }
        move_to(cx, point(px(900.), px(700.)));
        advance(cx, 1000);
        assert_eq!(showing(), None);
        hover(cx, "nav-trigger-blog");
        advance(cx, 200);
        assert_eq!(showing(), Some("blog"));
    }

    #[test]
    fn the_aim_holds_a_progressing_pointer_inside_the_triangle_to_the_panel() {
        let panel = Bounds::new(point(px(0.), px(100.)), gpui::size(px(200.), px(100.)));
        let mut aim = Aim::new(point(px(60.), px(20.)));
        assert!(aim.holds(point(px(80.), px(40.)), panel, false));
        assert!(aim.holds(point(px(100.), px(60.)), panel, false));
        assert!(
            !aim.holds(point(px(100.), px(50.)), panel, false),
            "backing away"
        );
        let mut wide = Aim::new(point(px(60.), px(20.)));
        assert!(!wide.holds(point(px(400.), px(25.)), panel, false));
        assert!(along_bar(
            point(px(0.), px(0.)),
            point(px(6.), px(1.)),
            false
        ));
        assert!(!along_bar(
            point(px(0.), px(0.)),
            point(px(6.), px(5.)),
            false
        ));
        assert!(along_bar(
            point(px(0.), px(0.)),
            point(px(1.), px(6.)),
            true
        ));
    }
}
