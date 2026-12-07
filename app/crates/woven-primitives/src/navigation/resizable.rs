use std::collections::HashMap;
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
use crate::foundation::styling::part_item_id;
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::navigation::{CancelGrab, Grow, GrowLarge, Shrink, ShrinkLarge, ToggleCollapse};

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

const EPSILON: f32 = 1e-4;
pub const POINTER_THRESHOLD: f32 = 0.5;
pub const KEY_THRESHOLD: f32 = 1.;

fn lowest(panel: &Limits) -> f32 {
    match panel.collapsible {
        true => 0.,
        false => panel.min,
    }
}

pub fn is_collapsed(panel: &Limits, size: f32) -> bool {
    panel.collapsible && size <= EPSILON
}

fn allowed(panel: &Limits, size: f32) -> bool {
    (size >= panel.min - EPSILON && size <= panel.max + EPSILON)
        || (panel.collapsible && size.abs() <= EPSILON)
}

pub fn settle(panel: &Limits, target: f32, current: f32, threshold: f32) -> f32 {
    if target >= panel.min - EPSILON {
        return target.clamp(panel.min, panel.max.max(panel.min));
    }
    if !panel.collapsible {
        return panel.min;
    }
    let span = panel.min;
    if current <= EPSILON {
        return match target > span * (1. - threshold) + EPSILON {
            true => panel.min,
            false => 0.,
        };
    }
    match target < span * threshold - EPSILON {
        true => 0.,
        false => panel.min,
    }
}

fn shrinkable(count: usize, handle: usize, forward: bool, locked: &[bool]) -> Vec<usize> {
    let is_locked = |at: usize| locked.get(at).copied().unwrap_or(false);
    match forward {
        true => (handle + 1..count)
            .take_while(|&index| index == handle + 1 || !is_locked(index - 1))
            .collect(),
        false => (0..=handle)
            .rev()
            .take_while(|&index| index == handle || !is_locked(index))
            .collect(),
    }
}

pub fn resize_at(
    layout: &[f32],
    limits: &[Limits],
    handle: usize,
    delta: f32,
    threshold: f32,
    locked: &[bool],
) -> Vec<f32> {
    let same = layout.to_vec();
    if delta.abs() < EPSILON || handle + 1 >= layout.len() || limits.len() != layout.len() {
        return same;
    }
    let forward = delta > 0.;
    let pivot = if forward { handle } else { handle + 1 };
    let shrinking = shrinkable(layout.len(), handle, forward, locked);
    let start = layout[pivot];
    let room = limits[pivot].max - start;
    let capacity: f32 = (shrinking.iter())
        .map(|&index| (layout[index] - lowest(&limits[index])).max(0.))
        .sum();
    let asked = delta.abs().min(room).min(capacity);
    let wanted = settle(&limits[pivot], start + asked, start, threshold) - start;
    if wanted <= EPSILON {
        return same;
    }
    let mut next = same.clone();
    let mut given = 0.;
    for index in shrinking {
        let remaining = wanted - given;
        if remaining <= EPSILON {
            break;
        }
        let (size, panel) = (layout[index], &limits[index]);
        let mut settled = size.min(settle(panel, size - remaining, size, threshold));
        if given + size - settled > room + EPSILON {
            settled = size.min(panel.min.max(size - remaining));
        }
        next[index] = settled;
        given += size - settled;
    }
    if given <= EPSILON || !allowed(&limits[pivot], start + given) {
        return same;
    }
    next[pivot] = start + given;
    next
}

pub fn resize_panel(
    layout: &[f32],
    limits: &[Limits],
    index: usize,
    target: f32,
    threshold: f32,
    locked: &[bool],
) -> Vec<f32> {
    let Some(&size) = layout.get(index) else {
        return layout.to_vec();
    };
    let delta = target - size;
    let is_locked = |at: usize| locked.get(at).copied().unwrap_or(false);
    let mut candidates = Vec::new();
    if index + 1 < layout.len() && !is_locked(index) {
        candidates.push(resize_at(layout, limits, index, delta, threshold, locked));
    }
    if index > 0 && !is_locked(index - 1) {
        candidates.push(resize_at(
            layout,
            limits,
            index - 1,
            -delta,
            threshold,
            locked,
        ));
    }
    let mut best = layout.to_vec();
    for candidate in candidates {
        if (candidate[index] - target).abs() < (best[index] - target).abs() - EPSILON {
            best = candidate;
        }
    }
    best
}

pub fn home_delta(layout: &[f32], limits: &[Limits], handle: usize) -> f32 {
    lowest(&limits[handle]) - layout[handle]
}

pub fn end_delta(layout: &[f32], limits: &[Limits], handle: usize) -> f32 {
    limits[handle].max - layout[handle]
}

pub fn toggle_target(limits: &[Limits], handle: usize) -> Option<usize> {
    match (limits.get(handle), limits.get(handle + 1)) {
        (Some(panel), _) if panel.collapsible => Some(handle),
        (_, Some(panel)) if panel.collapsible => Some(handle + 1),
        _ => None,
    }
}

pub fn resize(sizes: &[f32], at: usize, delta: f32, limits: &[Limits]) -> Vec<f32> {
    resize_at(sizes, limits, at, delta, POINTER_THRESHOLD, &[])
}

pub fn edge(sizes: &[f32], at: usize, end: bool, limits: &[Limits]) -> Vec<f32> {
    if at + 1 >= sizes.len() || limits.len() != sizes.len() {
        return sizes.to_vec();
    }
    let delta = match end {
        true => end_delta(sizes, limits, at),
        false => home_delta(sizes, limits, at),
    };
    resize_at(sizes, limits, at, delta, KEY_THRESHOLD, &[])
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
    pub disabled: bool,
}

pub type OnCommit = Rc<dyn Fn(&Vec<f32>, &mut Window, &mut App)>;

#[derive(Default)]
pub struct Resizing {
    start: Option<Vec<f32>>,
    keys_from: Option<Vec<f32>>,
    expanded: HashMap<Key, f32>,
    bounds: AnchorHandle,
}

impl Resizing {
    pub fn dragging(&self) -> bool {
        self.start.is_some()
    }
}

#[derive(IntoElement)]
pub struct Resizable {
    id: ElementId,
    axis: Axis,
    sizes: Controlled<Vec<f32>>,
    defaults: Option<Vec<f32>>,
    panels: Vec<(Panel, AnyElement)>,
    disabled: bool,
    on_commit: Option<OnCommit>,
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
            disabled: false,
            on_commit: None,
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

    pub fn on_sizes_commit(
        mut self,
        f: impl Fn(&Vec<f32>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(f));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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
    on_commit: Option<OnCommit>,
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

    fn current(&self, cx: &App) -> Vec<f32> {
        let sizes = self.bound.latest(cx);
        match sizes.len() == self.panels.len() {
            true => sizes,
            false => self.defaults.to_vec(),
        }
    }

    fn apply(&self, next: Vec<f32>, window: &mut Window, cx: &mut App) {
        let previous = self.current(cx);
        if next == previous {
            return;
        }
        let limits = self.limits(cx);
        let panels = self.panels.clone();
        self.state.update(cx, |s, _| {
            for (index, panel) in panels.iter().enumerate() {
                let (Some(limit), Some(&now), Some(&was)) =
                    (limits.get(index), next.get(index), previous.get(index))
                else {
                    continue;
                };
                if !is_collapsed(limit, now) || is_collapsed(limit, was) {
                    continue;
                }
                let base = (s.start.as_ref())
                    .and_then(|start| start.get(index).copied())
                    .filter(|&size| !is_collapsed(limit, size));
                s.expanded.insert(panel.key.clone(), base.unwrap_or(was));
            }
        });
        self.bound.set(next, window, cx);
    }

    fn commit(&self, from: &[f32], window: &mut Window, cx: &mut App) {
        let now = self.current(cx);
        if now.as_slice() == from {
            return;
        }
        if let Some(on_commit) = self.on_commit.clone() {
            on_commit(&now, window, cx);
        }
    }

    fn keyed_move(
        &self,
        delta: impl FnOnce(&[f32], &[Limits]) -> f32,
        at: usize,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.current(cx);
        let limits = self.limits(cx);
        if at + 1 >= layout.len() || limits.len() != layout.len() {
            return;
        }
        let delta = delta(&layout, &limits);
        let from = layout.clone();
        self.state.update(cx, |s, _| {
            s.keys_from.get_or_insert(from);
        });
        let next = resize_at(&layout, &limits, at, delta, KEY_THRESHOLD, &[]);
        self.apply(next, window, cx);
    }

    fn step(&self, at: usize, by: Pixels, sign: f32, window: &mut Window, cx: &mut App) {
        let total = self.total(cx);
        let fraction = match total > 0. {
            true => by.as_f32() / total,
            false => 0.02,
        };
        self.keyed_move(|_, _| fraction * sign, at, window, cx);
    }

    fn edge(&self, at: usize, end: bool, window: &mut Window, cx: &mut App) {
        self.keyed_move(
            |layout, limits| match end {
                true => end_delta(layout, limits, at),
                false => home_delta(layout, limits, at),
            },
            at,
            window,
            cx,
        );
    }

    fn keys_up(&self, window: &mut Window, cx: &mut App) {
        let from = self.state.update(cx, |s, _| s.keys_from.take());
        if let Some(from) = from {
            self.commit(&from, window, cx);
        }
    }

    fn toggle(&self, at: usize, window: &mut Window, cx: &mut App) -> bool {
        let limits = self.limits(cx);
        let layout = self.current(cx);
        if limits.len() != layout.len() {
            return false;
        }
        let Some(target) = toggle_target(&limits, at) else {
            return false;
        };
        let limit = limits[target];
        let next = match is_collapsed(&limit, layout[target]) {
            true => {
                let key = &self.panels[target].key;
                let remembered = self.state.read(cx).expanded.get(key).copied();
                let size = remembered.unwrap_or(self.defaults[target]).max(limit.min);
                resize_panel(&layout, &limits, target, size, KEY_THRESHOLD, &[])
            }
            false => resize_panel(&layout, &limits, target, 0., KEY_THRESHOLD, &[]),
        };
        self.apply(next, window, cx);
        self.commit(&layout, window, cx);
        true
    }

    fn dragged(&self, at: usize, session: &Entity<DragSession>, window: &mut Window, cx: &mut App) {
        let Some(delta) = session.read(cx).delta() else {
            return;
        };
        let current = self.current(cx);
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
        let next = resize_at(
            &start,
            &limits,
            at,
            moved.as_f32() / total,
            POINTER_THRESHOLD,
            &[],
        );
        self.apply(next, window, cx);
    }

    fn drag_ended(&self, window: &mut Window, cx: &mut App) {
        let start = self.state.update(cx, |s, _| s.start.take());
        if let Some(start) = start {
            self.commit(&start, window, cx);
        }
    }

    fn cancel_drag(&self, session: &Entity<DragSession>, window: &mut Window, cx: &mut App) {
        let start = self.state.update(cx, |s, _| s.start.take());
        let pressed = session.update(cx, |session, cx| {
            let pressed = session.pressed();
            session.cancel();
            cx.notify();
            pressed
        });
        if let Some(start) = start.filter(|_| pressed) {
            self.apply(start, window, cx);
        }
    }

    fn reset(&self, window: &mut Window, cx: &mut App) {
        let from = self.current(cx);
        self.apply(self.defaults.to_vec(), window, cx);
        self.commit(&from, window, cx);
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
            disabled,
            on_commit,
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
            on_commit,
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
            disabled,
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
                .id(part_item_id(&id, "panel", &panel.key))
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
                &part_item_id(&id, "drag", &panel.key),
                "drag",
                window,
                cx,
                |_, _| DragSession::new(),
            );
            let focus = keyed(
                &part_item_id(&id, "focus", &panel.key),
                "focus",
                window,
                cx,
                |_, cx| cx.focus_handle().tab_stop(true),
            )
            .read(cx)
            .clone();
            let dragging = session.read(cx).pressed();
            let snap = ResizableSnapshot { dragging, ..snap };
            let handle = node(part_item_id(&id, "handle", &panel.key), Role::Splitter).absolute();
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
            .aria_label(panel.key.clone());
            if disabled {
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
                continue;
            }
            let handle = handle.track_focus(&focus).key_context(context);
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
            let (first, last, toggle, up) = (
                wire(|l, at, w, cx| l.edge(at, false, w, cx)),
                wire(|l, at, w, cx| l.edge(at, true, w, cx)),
                wire(|l, at, w, cx| {
                    l.toggle(at, w, cx);
                }),
                wire(|l, _, w, cx| l.keys_up(w, cx)),
            );
            let (reset, cancel, cancelled) = (layout.clone(), layout.clone(), session.clone());
            let focused = focus.clone();
            let handle = handle
                .on_action(move |_: &Shrink, w, cx| shrink(w, cx))
                .on_action(move |_: &Grow, w, cx| grow(w, cx))
                .on_action(move |_: &ShrinkLarge, w, cx| shrink_large(w, cx))
                .on_action(move |_: &GrowLarge, w, cx| grow_large(w, cx))
                .on_action(move |_: &MoveFirst, w, cx| first(w, cx))
                .on_action(move |_: &MoveLast, w, cx| last(w, cx))
                .on_action(move |_: &ToggleCollapse, w, cx| toggle(w, cx))
                .on_action(move |_: &CancelGrab, w, cx| cancel.cancel_drag(&cancelled, w, cx))
                .on_key_up(move |_, w, cx| up(w, cx))
                .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                    window.focus(&focused, cx)
                })
                .on_click(move |click, window, cx| {
                    if click.click_count() == 2 && !reset.toggle(at, window, cx) {
                        reset.reset(window, cx);
                    }
                });
            let (drag, watched) = (layout.clone(), session.clone());
            let on_delta = Rc::new(move |_, window: &mut Window, cx: &mut App| {
                drag.dragged(at, &watched, window, cx)
            });
            let ended = layout.clone();
            let on_end: OnDragEnd = Rc::new(move |_, window, cx| ended.drag_ended(window, cx));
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
    use crate::test_support::{activate, harness, keys, mark, press, tap};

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

    fn trio(
        log: &Log,
        commits: &Log,
        first: Panel,
        second: Panel,
        third: Panel,
    ) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
        let (log, commits) = (log.clone(), commits.clone());
        move |_, _| {
            let (log, commits) = (log.clone(), commits.clone());
            div().w(px(400.)).h(px(100.)).child(
                Resizable::new("trio")
                    .panel(
                        first.clone(),
                        node("a-body", Role::GenericContainer).size_full(),
                    )
                    .panel(
                        second.clone(),
                        node("b-body", Role::GenericContainer).size_full(),
                    )
                    .panel(
                        third.clone(),
                        node("c-body", Role::GenericContainer).size_full(),
                    )
                    .on_sizes_change(move |sizes, _, _| log.borrow_mut().push(sizes.clone()))
                    .on_sizes_commit(move |sizes, _, _| commits.borrow_mut().push(sizes.clone())),
            )
        }
    }

    fn width(id: &str) -> f32 {
        crate::foundation::probe::find(id)
            .map_or(0., |mark| mark.bounds.size.width.as_f32().round())
    }

    fn sidebar() -> (Panel, Panel, Panel) {
        (
            Panel::new("a")
                .min(px(60.))
                .max(px(160.))
                .collapsible(true)
                .default(0.25),
            Panel::new("b").min(px(100.)).default(0.5),
            Panel::new("c").collapsible(true).min(px(40.)),
        )
    }

    fn mount_trio(
        cx: &mut TestAppContext,
        panels: (Panel, Panel, Panel),
    ) -> (Log, Log, &mut VisualTestContext) {
        let (log, commits): (Log, Log) = (Rc::default(), Rc::default());
        let (a, b, c) = panels;
        let cx = harness(cx, trio(&log, &commits, a, b, c));
        (log, commits, cx)
    }

    #[gpui::test]
    fn enter_collapses_the_panel_before_the_handle_and_restores_the_size_it_had(
        cx: &mut TestAppContext,
    ) {
        let (_, commits, cx) = mount_trio(cx, sidebar());
        press(cx, "trio-handle-a");
        keys(cx, "shift-right");
        assert_eq!(width("a-body"), 150.);
        tap(cx, "enter");
        assert_eq!(width("a-body"), 0.);
        assert_eq!(width("b-body"), 300.);
        tap(cx, "enter");
        assert_eq!(
            width("a-body"),
            150.,
            "restored to the size before collapsing"
        );
        assert_eq!(commits.borrow().len(), 3);
    }

    #[gpui::test]
    fn enter_collapses_the_panel_after_the_handle_when_only_that_one_can_collapse(
        cx: &mut TestAppContext,
    ) {
        let (_, _, cx) = mount_trio(cx, sidebar());
        press(cx, "trio-handle-b");
        tap(cx, "enter");
        assert_eq!(width("c-body"), 0.);
        assert_eq!(width("b-body"), 300.);
        tap(cx, "enter");
        assert_eq!(width("c-body"), 100.);
    }

    #[gpui::test]
    fn home_collapses_a_collapsible_panel_and_end_grows_it_to_its_maximum(cx: &mut TestAppContext) {
        let (_, _, cx) = mount_trio(cx, sidebar());
        press(cx, "trio-handle-a");
        keys(cx, "home");
        assert_eq!(width("a-body"), 0.);
        keys(cx, "end");
        assert_eq!(width("a-body"), 160.);
    }

    #[gpui::test]
    fn home_stops_at_the_minimum_of_a_panel_that_cannot_collapse(cx: &mut TestAppContext) {
        let (_, _, cx) = mount_trio(cx, sidebar());
        press(cx, "trio-handle-b");
        keys(cx, "home");
        assert_eq!(width("b-body"), 100.);
    }

    #[gpui::test]
    fn one_key_step_past_a_collapsible_minimum_collapses_it_and_one_step_back_opens_it(
        cx: &mut TestAppContext,
    ) {
        let (a, b, c) = sidebar();
        let (_, _, cx) = mount_trio(cx, (a.default(0.15), b.default(0.6), c));
        press(cx, "trio-handle-a");
        assert_eq!(width("a-body"), 60.);
        keys(cx, "left");
        assert_eq!(width("a-body"), 0.);
        keys(cx, "right");
        assert_eq!(width("a-body"), 60.);
    }

    #[gpui::test]
    fn a_panel_at_its_minimum_passes_the_rest_on_to_the_next_one(cx: &mut TestAppContext) {
        let panels = (
            Panel::new("a").min(px(50.)).default(0.25),
            Panel::new("b").min(px(100.)).default(0.5),
            Panel::new("c"),
        );
        let (_, _, cx) = mount_trio(cx, panels);
        press(cx, "trio-handle-b");
        keys(cx, "shift-left shift-left shift-left");
        assert_eq!(width("b-body"), 100.);
        assert_eq!(width("a-body"), 50.);
        assert_eq!(width("c-body"), 250.);
    }

    #[gpui::test]
    fn dragging_past_half_a_collapsible_minimum_collapses_it_and_back_opens_it(
        cx: &mut TestAppContext,
    ) {
        let (_, commits, cx) = mount_trio(cx, sidebar());
        let start = mark("trio-handle-a").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(start - point(px(36.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(width("a-body"), 64.);
        cx.simulate_mouse_move(start - point(px(76.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(width("a-body"), 0.);
        cx.simulate_mouse_move(start - point(px(60.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(width("a-body"), 60.);
        assert!(commits.borrow().is_empty(), "nothing commits mid-drag");
        cx.simulate_mouse_up(start - point(px(60.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(commits.borrow().len(), 1, "the drag committed once");
    }

    #[gpui::test]
    fn escape_during_a_drag_puts_the_panels_back_where_they_started(cx: &mut TestAppContext) {
        let (_, commits, cx) = mount_trio(cx, sidebar());
        let start = mark("trio-handle-a").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(start + point(px(40.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(width("a-body"), 140.);
        keys(cx, "escape");
        assert_eq!(width("a-body"), 100.);
        cx.simulate_mouse_move(start + point(px(60.), px(0.)), MouseButton::Left, none);
        cx.simulate_mouse_up(start + point(px(60.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(width("a-body"), 100., "the rest of the drag was ignored");
        assert!(commits.borrow().is_empty());
    }

    #[gpui::test]
    fn double_clicking_a_collapsible_handle_collapses_its_panel_and_again_restores_it(
        cx: &mut TestAppContext,
    ) {
        let (_, _, cx) = mount_trio(cx, sidebar());
        let double = |cx: &mut VisualTestContext, at| {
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
        };
        double(cx, mark("trio-handle-a").center());
        assert_eq!(width("a-body"), 0.);
        double(cx, mark("trio-handle-a").center());
        assert_eq!(width("a-body"), 100.);
    }

    #[gpui::test]
    fn keys_commit_once_they_come_up(cx: &mut TestAppContext) {
        let (log, commits, cx) = mount_trio(cx, sidebar());
        press(cx, "trio-handle-a");
        keys(cx, "right right");
        assert_eq!(log.borrow().len(), 2);
        assert!(commits.borrow().is_empty());
        crate::test_support::release(cx, "right");
        assert_eq!(commits.borrow().len(), 1);
        assert_eq!(width("a-body"), 120.);
    }

    #[gpui::test]
    fn a_disabled_group_takes_no_tab_stop_and_ignores_drags(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |window, cx| {
            let held = held.clone();
            split(&held)(window, cx).child(
                Resizable::new("locked")
                    .disabled(true)
                    .panel(Panel::new("x"), div())
                    .panel(Panel::new("y"), div()),
            )
        });
        let _ = &log;
        let start = mark("locked-handle-x").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        cx.simulate_mouse_move(start + point(px(60.), px(0.)), MouseButton::Left, none);
        cx.simulate_mouse_up(start + point(px(60.), px(0.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(nav_width(), 100.);
        assert!(log.borrow().is_empty());
        activate(cx);
        cx.update(|window, cx| window.focus_next(cx));
        keys(cx, "right");
        assert_eq!(
            nav_width(),
            110.,
            "the only tab stop is the enabled group's handle"
        );
    }
}
