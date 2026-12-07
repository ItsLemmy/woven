use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Axis, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
    relative,
};

use crate::foundation::a11y::{node, orientation, range};
use crate::foundation::actions::{MoveFirst, MoveLast};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::Key;
use crate::foundation::drag::{DragSession, OnDragEnd, scrub_with_end};
use crate::foundation::popper::AnchorHandle;
use crate::foundation::styling::Styling;
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::navigation::support::item_id;
use crate::navigation::{Grow, GrowLarge, Shrink, ShrinkLarge, ToggleCollapse};

pub const STEP: Pixels = px(10.);
pub const LARGE_STEP: Pixels = px(50.);
const HIT: f32 = 8.;

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    key: Key,
    min: Pixels,
    max: Option<Pixels>,
    default: Option<f32>,
    collapsible: bool,
}

impl Panel {
    pub fn new(key: impl Into<Key>) -> Self {
        Self {
            key: key.into(),
            min: px(0.),
            max: None,
            default: None,
            collapsible: false,
        }
    }

    pub fn min(mut self, min: Pixels) -> Self {
        self.min = min;
        self
    }

    pub fn max(mut self, max: Pixels) -> Self {
        self.max = Some(max);
        self
    }

    pub fn default(mut self, fraction: f32) -> Self {
        self.default = Some(fraction.clamp(0., 1.));
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub min: f32,
    pub max: f32,
    pub collapsible: bool,
}

impl Limits {
    fn of(panel: &Panel, total: f32) -> Self {
        let fraction = |length: Pixels| match total > 0. {
            true => (length.as_f32() / total).clamp(0., 1.),
            false => 0.,
        };
        Self {
            min: fraction(panel.min),
            max: panel
                .max
                .map_or(1., |max| fraction(max).max(fraction(panel.min))),
            collapsible: panel.collapsible,
        }
    }
}

pub fn defaults(panels: &[Option<f32>]) -> Vec<f32> {
    let fixed: f32 = panels.iter().flatten().sum();
    let free = panels.iter().filter(|p| p.is_none()).count();
    let share = match free {
        0 => 0.,
        n => (1. - fixed).max(0.) / n as f32,
    };
    let raw: Vec<f32> = panels.iter().map(|p| p.unwrap_or(share)).collect();
    let sum: f32 = raw.iter().sum();
    match sum > 0. {
        true => raw.iter().map(|size| size / sum).collect(),
        false => vec![1. / panels.len().max(1) as f32; panels.len()],
    }
}

fn bounds_for(a: Limits, b: Limits, pair: f32) -> (f32, f32) {
    let lo = a.min.max(pair - b.max).max(0.);
    let hi = a.max.min(pair - b.min).min(pair);
    (lo, hi.max(lo))
}

pub fn resize(sizes: &[f32], at: usize, delta: f32, limits: &[Limits]) -> Vec<f32> {
    let mut out = sizes.to_vec();
    let (Some(&a), Some(&b)) = (sizes.get(at), sizes.get(at + 1)) else {
        return out;
    };
    let (la, lb) = (limits[at], limits[at + 1]);
    let pair = a + b;
    let want = a + delta;
    let (lo, hi) = bounds_for(la, lb, pair);
    let mut next = want.clamp(lo, hi);
    if la.collapsible && want < la.min / 2. && pair <= lb.max + f32::EPSILON {
        next = 0.;
    }
    if lb.collapsible && pair - want < lb.min / 2. && pair <= la.max + f32::EPSILON {
        next = pair;
    }
    out[at] = next;
    out[at + 1] = pair - next;
    out
}

pub fn edge(sizes: &[f32], at: usize, end: bool, limits: &[Limits]) -> Vec<f32> {
    let mut out = sizes.to_vec();
    let (Some(&a), Some(&b)) = (sizes.get(at), sizes.get(at + 1)) else {
        return out;
    };
    let pair = a + b;
    let (lo, hi) = bounds_for(limits[at], limits[at + 1], pair);
    out[at] = if end { hi } else { lo };
    out[at + 1] = pair - out[at];
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizablePart {
    Panel,
    Handle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResizableSnapshot {
    pub sizes: Vec<f32>,
    pub vertical: bool,
    pub key: Option<Key>,
    pub dragging: bool,
}

#[derive(Default)]
pub struct Resizing {
    start: Option<Vec<f32>>,
    bounds: AnchorHandle,
}

#[derive(IntoElement)]
pub struct Resizable {
    id: ElementId,
    axis: Axis,
    sizes: Controlled<Vec<f32>>,
    defaults: Option<Vec<f32>>,
    panels: Vec<(Panel, AnyElement)>,
    styling: Styling<ResizableSnapshot, ResizablePart>,
}

impl_primitive!(Resizable {
    snapshot: ResizableSnapshot,
    part: ResizablePart
});

impl Resizable {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            sizes: Controlled::new(Vec::new()),
            defaults: None,
            panels: Vec::new(),
            styling: Styling::new(),
        }
    }

    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    pub fn vertical(self, vertical: bool) -> Self {
        self.axis(match vertical {
            true => Axis::Vertical,
            false => Axis::Horizontal,
        })
    }

    pub fn panel(mut self, panel: Panel, el: impl IntoElement) -> Self {
        self.panels.push((panel, el.into_any_element()));
        self
    }

    pub fn sizes(mut self, sizes: Vec<f32>) -> Self {
        self.sizes = self.sizes.value(sizes);
        self
    }

    pub fn default_sizes(mut self, sizes: Vec<f32>) -> Self {
        self.defaults = Some(sizes);
        self
    }

    pub fn on_sizes_change(
        mut self,
        f: impl Fn(&Vec<f32>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.sizes = self.sizes.on_change(f);
        self
    }
}

fn themed_root(el: Stateful<Div>, snap: &ResizableSnapshot, _: &Theme) -> Stateful<Div> {
    el.flex()
        .when(snap.vertical, |el| el.flex_col())
        .size_full()
}

fn themed_panel(el: Stateful<Div>, _: &ResizableSnapshot, _: &Theme) -> Stateful<Div> {
    el.overflow_hidden()
}

fn themed_handle(el: Stateful<Div>, snap: &ResizableSnapshot, theme: &Theme) -> Stateful<Div> {
    let (line, accent, ring) = (
        theme.color.border,
        theme.color.accent,
        theme.ring_shadow(false),
    );
    let rule = div()
        .absolute()
        .bg(if snap.dragging { accent } else { line });
    let rule = match snap.vertical {
        true => rule
            .left_0()
            .right_0()
            .top(px(HIT / 2. - 0.5))
            .h(theme.size.hairline),
        false => rule
            .top_0()
            .bottom_0()
            .left(px(HIT / 2. - 0.5))
            .w(theme.size.hairline),
    };
    el.child(rule)
        .when(snap.vertical, |el| el.cursor_row_resize())
        .when(!snap.vertical, |el| el.cursor_col_resize())
        .hover(move |s| s.bg(gpui::Hsla { a: 0.25, ..accent }))
        .focus_visible(move |s| s.bg(gpui::Hsla { a: 0.35, ..accent }).shadow(vec![ring]))
}

#[derive(Clone)]
struct Layout {
    bound: Bound<Vec<f32>>,
    panels: Rc<[Panel]>,
    defaults: Rc<[f32]>,
    state: Entity<Resizing>,
    vertical: bool,
}

impl Layout {
    fn total(&self, cx: &App) -> f32 {
        let bounds = self.state.read(cx).bounds.bounds();
        bounds.map_or(0., |b| match self.vertical {
            true => b.size.height.as_f32(),
            false => b.size.width.as_f32(),
        })
    }

    fn limits(&self, cx: &App) -> Vec<Limits> {
        let total = self.total(cx);
        self.panels
            .iter()
            .map(|panel| Limits::of(panel, total))
            .collect()
    }

    fn step(&self, at: usize, by: Pixels, sign: f32, window: &mut Window, cx: &mut App) {
        let total = self.total(cx);
        let delta = match total > 0. {
            true => by.as_f32() / total,
            false => 0.02,
        };
        let limits = self.limits(cx);
        let next = resize(self.bound.get(), at, delta * sign, &limits);
        self.bound.set(next, window, cx);
    }

    fn edge(&self, at: usize, end: bool, window: &mut Window, cx: &mut App) {
        let limits = self.limits(cx);
        let next = edge(self.bound.get(), at, end, &limits);
        self.bound.set(next, window, cx);
    }

    fn toggle(&self, at: usize, window: &mut Window, cx: &mut App) {
        let sizes = self.bound.get().clone();
        let (Some(panel), Some(&size)) = (self.panels.get(at), sizes.get(at)) else {
            return;
        };
        if !panel.collapsible || at + 1 >= sizes.len() {
            return;
        }
        let pair = size + sizes[at + 1];
        let mut next = sizes.clone();
        next[at] = match size <= f32::EPSILON {
            true => self.defaults[at].min(pair),
            false => 0.,
        };
        next[at + 1] = pair - next[at];
        self.bound.set(next, window, cx);
    }

    fn dragged(&self, at: usize, session: &Entity<DragSession>, window: &mut Window, cx: &mut App) {
        let Some(delta) = session.read(cx).delta() else {
            return;
        };
        let current = self.bound.get().clone();
        let start = self
            .state
            .update(cx, |s, _| s.start.get_or_insert(current).clone());
        let total = self.total(cx);
        if total <= 0. {
            return;
        }
        let moved = match self.vertical {
            true => delta.y,
            false => delta.x,
        };
        let limits = self.limits(cx);
        let next = resize(&start, at, moved.as_f32() / total, &limits);
        self.bound.set(next, window, cx);
    }

    fn reset(&self, window: &mut Window, cx: &mut App) {
        self.bound.set(self.defaults.to_vec(), window, cx);
    }
}

impl RenderOnce for Resizable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Resizable {
            id,
            axis,
            sizes,
            defaults,
            panels,
            styling,
        } = self;
        let vertical = axis == Axis::Vertical;
        let count = panels.len();
        let fallback: Rc<[f32]> = match defaults {
            Some(sizes) if sizes.len() == count => defaults_from(&sizes).into(),
            _ => self::defaults(&panels.iter().map(|(p, _)| p.default).collect::<Vec<_>>()).into(),
        };
        let bound = sizes.default_value(fallback.to_vec()).bind(&id, window, cx);
        let sizes = match bound.get().len() == count {
            true => bound.get().clone(),
            false => fallback.to_vec(),
        };
        let state = keyed(&id, "resizing", window, cx, |_, _| Resizing::default());
        let (elements, specs): (Vec<AnyElement>, Vec<Panel>) =
            panels.into_iter().map(|(p, el)| (el, p)).unzip();
        let layout = Layout {
            bound: bound.clone(),
            panels: specs.clone().into(),
            defaults: fallback.clone(),
            state: state.clone(),
            vertical,
        };
        let context = match vertical {
            true => "WpSplitter axis=vertical",
            false => "WpSplitter axis=horizontal",
        };
        let base = ResizableSnapshot {
            sizes: sizes.clone(),
            vertical,
            key: None,
            dragging: false,
        };
        let mut children: Vec<AnyElement> = Vec::with_capacity(count * 2 + 1);
        children.push(state.read(cx).bounds.track().into_any_element());
        let mut offset = 0.;
        for (at, (panel, el)) in specs.iter().zip(elements).enumerate() {
            let size = sizes[at];
            let snap = ResizableSnapshot {
                key: Some(panel.key.clone()),
                ..base.clone()
            };
            let cell = div()
                .id(item_id(&id, "panel", &panel.key))
                .flex_none()
                .relative();
            let cell = match vertical {
                true => cell.w_full().h(relative(size)),
                false => cell.h_full().w(relative(size)),
            };
            let cell = styling.part(
                ResizablePart::Panel,
                cell.child(el),
                &snap,
                themed_panel,
                window,
                cx,
            );
            children.push(cell.into_any_element());
            offset += size;
            if at + 1 == count {
                continue;
            }
            let session = keyed(
                &item_id(&id, "drag", &panel.key),
                "drag",
                window,
                cx,
                |_, _| DragSession::new(),
            );
            let focus = keyed(
                &item_id(&id, "focus", &panel.key),
                "focus",
                window,
                cx,
                |_, cx| cx.focus_handle().tab_stop(true),
            )
            .read(cx)
            .clone();
            let dragging = session.read(cx).pressed();
            let snap = ResizableSnapshot { dragging, ..snap };
            let handle = node(item_id(&id, "handle", &panel.key), Role::Splitter).absolute();
            let handle = match vertical {
                true => handle
                    .left_0()
                    .right_0()
                    .h(px(HIT))
                    .top(relative(offset))
                    .mt(px(-HIT / 2.)),
                false => handle
                    .top_0()
                    .bottom_0()
                    .w(px(HIT))
                    .left(relative(offset))
                    .ml(px(-HIT / 2.)),
            };
            let handle = range(
                orientation(handle, !vertical),
                (size * 100.) as f64,
                0.0..=100.,
                1.,
            )
            .aria_label(panel.key.clone())
            .track_focus(&focus)
            .key_context(context);
            let wire = |f: fn(&Layout, usize, &mut Window, &mut App)| {
                let layout = layout.clone();
                move |window: &mut Window, cx: &mut App| f(&layout, at, window, cx)
            };
            let (shrink, grow, shrink_large, grow_large) = (
                wire(|l, at, w, cx| l.step(at, STEP, -1., w, cx)),
                wire(|l, at, w, cx| l.step(at, STEP, 1., w, cx)),
                wire(|l, at, w, cx| l.step(at, LARGE_STEP, -1., w, cx)),
                wire(|l, at, w, cx| l.step(at, LARGE_STEP, 1., w, cx)),
            );
            let (first, last, toggle) = (
                wire(|l, at, w, cx| l.edge(at, false, w, cx)),
                wire(|l, at, w, cx| l.edge(at, true, w, cx)),
                wire(Layout::toggle),
            );
            let reset = layout.clone();
            let handle = handle
                .on_action(move |_: &Shrink, w, cx| shrink(w, cx))
                .on_action(move |_: &Grow, w, cx| grow(w, cx))
                .on_action(move |_: &ShrinkLarge, w, cx| shrink_large(w, cx))
                .on_action(move |_: &GrowLarge, w, cx| grow_large(w, cx))
                .on_action(move |_: &MoveFirst, w, cx| first(w, cx))
                .on_action(move |_: &MoveLast, w, cx| last(w, cx))
                .on_action(move |_: &ToggleCollapse, w, cx| toggle(w, cx))
                .on_click(move |click, window, cx| {
                    if click.click_count() == 2 {
                        reset.reset(window, cx);
                    }
                });
            let (drag, watched) = (layout.clone(), session.clone());
            let on_delta = Rc::new(move |_, window: &mut Window, cx: &mut App| {
                drag.dragged(at, &watched, window, cx)
            });
            let ended = state.clone();
            let on_end: OnDragEnd =
                Rc::new(move |_, _, cx| ended.update(cx, |s, _| s.start = None));
            let handle = scrub_with_end(handle, session, on_delta, Some(on_end));
            children.push(
                styling
                    .part(
                        ResizablePart::Handle,
                        handle,
                        &snap,
                        themed_handle,
                        window,
                        cx,
                    )
                    .into_any_element(),
            );
        }
        let root = node(id, Role::Group).children(children);
        styling.root(root, &base, themed_root, window, cx)
    }
}

fn defaults_from(sizes: &[f32]) -> Vec<f32> {
    self::defaults(&sizes.iter().map(|size| Some(*size)).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{
        Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, VisualTestContext,
        point,
    };

    use super::*;
    use crate::navigation::support::testing::{activate, tap};
    use crate::test_support::{harness, keys, mark, press};

    type Log = Rc<RefCell<Vec<Vec<f32>>>>;

    fn free(min: f32, max: f32) -> Limits {
        Limits {
            min,
            max,
            collapsible: false,
        }
    }

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.002)
    }

    #[test]
    fn defaults_split_what_is_left_and_normalise() {
        assert!(close(
            &defaults(&[Some(0.3), None, None]),
            &[0.3, 0.35, 0.35]
        ));
        assert!(close(&defaults(&[Some(2.), Some(2.)]), &[0.5, 0.5]));
        assert!(close(&defaults(&[None, None]), &[0.5, 0.5]));
    }

    #[test]
    fn resizing_respects_both_panels_limits_and_collapses_past_half_the_minimum() {
        let limits = [free(0.2, 0.6), free(0.1, 1.)];
        assert!(close(&resize(&[0.5, 0.5], 0, 0.3, &limits), &[0.6, 0.4]));
        assert!(close(&resize(&[0.5, 0.5], 0, -0.4, &limits), &[0.2, 0.8]));
        let folding = [
            Limits {
                collapsible: true,
                ..free(0.2, 1.)
            },
            free(0., 1.),
        ];
        assert!(close(&resize(&[0.5, 0.5], 0, -0.45, &folding), &[0., 1.]));
        assert!(close(&resize(&[0.5, 0.5], 0, -0.35, &folding), &[0.2, 0.8]));
        assert!(close(&edge(&[0.5, 0.5], 0, true, &limits), &[0.6, 0.4]));
        assert!(close(&edge(&[0.5, 0.5], 0, false, &limits), &[0.2, 0.8]));
    }

    fn split(log: &Log) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
        let log = log.clone();
        move |_, _| {
            let log = log.clone();
            div().w(px(400.)).h(px(200.)).child(
                Resizable::new("split")
                    .panel(
                        Panel::new("nav").min(px(80.)).max(px(240.)).default(0.25),
                        node("nav-body", Role::GenericContainer).size_full(),
                    )
                    .panel(
                        Panel::new("main").min(px(100.)),
                        node("main-body", Role::GenericContainer).size_full(),
                    )
                    .on_sizes_change(move |sizes, _, _| log.borrow_mut().push(sizes.clone())),
            )
        }
    }

    fn with(cx: &mut TestAppContext) -> (Log, &mut VisualTestContext) {
        let log: Log = Rc::default();
        let cx = harness(cx, split(&log));
        (log, cx)
    }

    fn nav_width() -> f32 {
        mark("nav-body").bounds.size.width.as_f32()
    }

    #[gpui::test]
    fn panels_start_at_their_default_fractions_and_the_handle_is_a_splitter(
        cx: &mut TestAppContext,
    ) {
        let (_, _cx) = with(cx);
        assert_eq!(nav_width(), 100.);
        assert_eq!(mark("main-body").bounds.size.width, px(300.));
        assert_eq!(mark("split-handle-nav").label, "Splitter");
    }

    #[gpui::test]
    fn dragging_the_handle_resizes_within_the_limits(cx: &mut TestAppContext) {
        let (log, cx) = with(cx);
        let start = mark("split-handle-nav").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(start + point(px(60.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(nav_width(), 160.);
        cx.simulate_mouse_move(start + point(px(400.), px(0.)), MouseButton::Left, none);
        cx.simulate_mouse_up(start + point(px(400.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(nav_width(), 240., "the max held");
        assert!(close(log.borrow().last().unwrap(), &[0.6, 0.4]));
    }

    #[gpui::test]
    fn arrows_shift_arrows_home_and_end_resize_from_the_keyboard(cx: &mut TestAppContext) {
        let (_, cx) = with(cx);
        activate(cx);
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        keys(cx, "right");
        assert_eq!(nav_width(), 110.);
        keys(cx, "shift-left");
        assert_eq!(nav_width(), 80., "the min held");
        keys(cx, "end");
        assert_eq!(nav_width(), 240.);
        keys(cx, "home");
        assert_eq!(nav_width(), 80.);
        keys(cx, "up down");
        assert_eq!(nav_width(), 80., "a horizontal split ignores up and down");
    }

    #[gpui::test]
    fn double_clicking_the_handle_resets_the_default_split(cx: &mut TestAppContext) {
        let (log, cx) = with(cx);
        activate(cx);
        cx.update(|window, cx| window.focus_next(cx));
        keys(cx, "end");
        assert_eq!(nav_width(), 240.);
        let at = mark("split-handle-nav").center();
        for count in [1, 2] {
            cx.simulate_event(MouseDownEvent {
                position: at,
                modifiers: Modifiers::none(),
                button: MouseButton::Left,
                click_count: count,
                first_mouse: false,
            });
            cx.simulate_event(MouseUpEvent {
                position: at,
                modifiers: Modifiers::none(),
                button: MouseButton::Left,
                click_count: count,
            });
        }
        cx.run_until_parked();
        assert_eq!(nav_width(), 100.);
        assert!(close(log.borrow().last().unwrap(), &[0.25, 0.75]));
    }

    #[gpui::test]
    fn controlled_sizes_report_changes_but_follow_the_owner(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| {
            let held = held.clone();
            div().w(px(400.)).h(px(100.)).child(
                Resizable::new("fixed")
                    .vertical(true)
                    .sizes(vec![0.5, 0.5])
                    .panel(
                        Panel::new("top"),
                        node("top-body", Role::GenericContainer).size_full(),
                    )
                    .panel(
                        Panel::new("bottom"),
                        node("bottom-body", Role::GenericContainer).size_full(),
                    )
                    .on_sizes_change(move |sizes, _, _| held.borrow_mut().push(sizes.clone())),
            )
        });
        activate(cx);
        cx.update(|window, cx| window.focus_next(cx));
        keys(cx, "down");
        assert_eq!(mark("top-body").bounds.size.height, px(50.));
        assert!(close(&log.borrow()[0], &[0.6, 0.4]));
    }

    #[gpui::test]
    fn enter_collapses_and_restores_a_collapsible_panel(cx: &mut TestAppContext) {
        let cx = harness(cx, |_, _| {
            div().w(px(300.)).h(px(100.)).child(
                Resizable::new("side")
                    .panel(
                        Panel::new("tree").collapsible(true).default(0.3),
                        node("tree-body", Role::GenericContainer).size_full(),
                    )
                    .panel(
                        Panel::new("doc"),
                        node("doc-body", Role::GenericContainer).size_full(),
                    ),
            )
        });
        press(cx, "side-handle-tree");
        keys(cx, "enter");
        assert_eq!(mark("doc-body").bounds.size.width, px(300.));
        tap(cx, "enter");
        assert_eq!(mark("tree-body").bounds.size.width, px(90.));
    }
}
