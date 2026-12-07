use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    Action, App, Bounds, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, Point, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, px, relative,
};

use crate::controls::support::focusable;
use crate::foundation::a11y::{labelled, node, orientation, range};
use crate::foundation::actions::{
    Decrement, DecrementLarge, Increment, IncrementLarge, MoveFirst, MoveLast, WP_RANGE, WP_RTL,
};
use crate::foundation::bind::Callback;
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::drag::{DragSession, OnDelta, OnDragEnd, scrub_with_end};
use crate::foundation::modality::focus_ring;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::press::OnStep;
use crate::foundation::range::snap_step;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub large: Option<f32>,
    pub vertical: bool,
    pub rtl: bool,
}

impl Default for Scale {
    fn default() -> Self {
        Self {
            min: 0.,
            max: 100.,
            step: 1.,
            large: None,
            vertical: false,
            rtl: false,
        }
    }
}

impl Scale {
    pub fn snap(&self, value: f32) -> f32 {
        snap_step(
            value as f64,
            self.min as f64,
            self.max as f64,
            self.step as f64,
        ) as f32
    }

    pub fn large_step(&self) -> f32 {
        self.large.unwrap_or(self.step * 10.)
    }

    pub fn fraction(&self, value: f32) -> f32 {
        match self.max > self.min {
            true => ((value - self.min) / (self.max - self.min)).clamp(0., 1.),
            false => 0.,
        }
    }

    pub fn at(&self, point: Point<Pixels>, bounds: Bounds<Pixels>) -> f32 {
        self.snap(self.raw_at(point, bounds))
    }

    pub fn raw_at(&self, point: Point<Pixels>, bounds: Bounds<Pixels>) -> f32 {
        let fraction = match self.vertical {
            true => 1. - (point.y - bounds.top()) / bounds.size.height.max(px(1.)),
            false => (point.x - bounds.left()) / bounds.size.width.max(px(1.)),
        };
        let fraction = match self.rtl && !self.vertical {
            true => 1. - fraction,
            false => fraction,
        };
        self.min + fraction.clamp(0., 1.) * (self.max - self.min)
    }

    pub fn moved(&self, value: f32, step: Step) -> f32 {
        self.snap(match step {
            Step::By(delta) => value + delta,
            Step::Large(up) => value + if up { 1. } else { -1. } * self.large_step(),
            Step::Small(up) => value + if up { 1. } else { -1. } * self.step,
            Step::To(to) => to,
        })
    }

    fn context(&self) -> SharedString {
        match self.rtl && !self.vertical {
            true => SharedString::from(format!("{WP_RANGE} {WP_RTL}")),
            false => SharedString::from(WP_RANGE),
        }
    }

    fn bounds(&self) -> RangeInclusive<f64> {
        self.min as f64..=self.max as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Small(bool),
    Large(bool),
    By(f32),
    To(f32),
}

type OnStepKey = Rc<dyn Fn(Step, &mut Window, &mut App)>;

fn step_on<A: Action>(el: Stateful<Div>, on_step: &OnStepKey, step: Step) -> Stateful<Div> {
    let on_step = on_step.clone();
    el.on_action(move |_: &A, window, cx| on_step(step, window, cx))
}

fn range_keys(el: Stateful<Div>, scale: &Scale, on_step: OnStepKey) -> Stateful<Div> {
    let el = el.key_context(scale.context().as_ref());
    let el = step_on::<Increment>(el, &on_step, Step::Small(true));
    let el = step_on::<Decrement>(el, &on_step, Step::Small(false));
    let el = step_on::<IncrementLarge>(el, &on_step, Step::Large(true));
    let el = step_on::<DecrementLarge>(el, &on_step, Step::Large(false));
    let el = step_on::<MoveFirst>(el, &on_step, Step::To(scale.min));
    step_on::<MoveLast>(el, &on_step, Step::To(scale.max))
}

fn place(el: Stateful<Div>, scale: &Scale, fraction: f32, thumb: Pixels) -> Stateful<Div> {
    let el = el.absolute();
    match (scale.vertical, scale.rtl) {
        (true, _) => el.bottom(relative(fraction)).mb(-thumb / 2.),
        (false, true) => el.right(relative(fraction)).mr(-thumb / 2.),
        (false, false) => el.left(relative(fraction)).ml(-thumb / 2.),
    }
}

fn span(el: Stateful<Div>, scale: &Scale, from: f32, to: f32) -> Stateful<Div> {
    let el = el.absolute();
    let size = relative((to - from).max(0.));
    match (scale.vertical, scale.rtl) {
        (true, _) => el.bottom(relative(from)).h(size).left_0().right_0(),
        (false, true) => el.right(relative(from)).w(size).top_0().bottom_0(),
        (false, false) => el.left(relative(from)).w(size).top_0().bottom_0(),
    }
}

struct Pointer {
    session: Entity<DragSession>,
    track: AnchorHandle,
}

fn pointer(id: &ElementId, window: &mut Window, cx: &mut App) -> Pointer {
    let session = keyed(id, "drag", window, cx, |_, _| DragSession::new());
    let track = AnchorHandle::keyed(id, "track-bounds", window, cx);
    Pointer { session, track }
}

fn on_thumb(anchor: &AnchorHandle, at: Point<Pixels>) -> bool {
    anchor.bounds().is_some_and(|bounds| bounds.contains(&at))
}

struct Gesture<V> {
    start: Option<V>,
    keys: Option<V>,
    offset: f32,
    which: Option<Thumb>,
}

impl<V> Gesture<V> {
    fn new() -> Self {
        Self {
            start: None,
            keys: None,
            offset: 0.,
            which: None,
        }
    }
}

fn settle<V: Clone + PartialEq + 'static>(
    started: Option<V>,
    bound: &Bound<V>,
    on_commit: &Option<Callback<V>>,
    window: &mut Window,
    cx: &mut App,
) {
    let now = bound.latest(cx);
    if let (Some(start), Some(on_commit)) = (started, on_commit)
        && start != now
    {
        on_commit(&now, window, cx);
    }
}

fn settling<V: Clone + PartialEq + 'static>(
    el: Stateful<Div>,
    gesture: &Entity<Gesture<V>>,
    session: &Entity<DragSession>,
    bound: &Bound<V>,
    on_commit: &Option<Callback<V>>,
) -> Stateful<Div> {
    let (keys, bound_up, commit_up) = (gesture.clone(), bound.clone(), on_commit.clone());
    let (drag, session, bound) = (gesture.clone(), session.clone(), bound.clone());
    el.on_key_up(move |_, window, cx| {
        let started = keys.update(cx, |gesture, _| gesture.keys.take());
        settle(started, &bound_up, &commit_up, window, cx);
    })
    .on_key_down(move |event, window, cx| {
        if event.keystroke.key != "escape" || !session.read(cx).pressed() {
            return;
        }
        let Some(start) = drag.update(cx, |gesture, _| gesture.start.take()) else {
            return;
        };
        session.update(cx, |session, cx| {
            session.cancel();
            cx.notify();
        });
        bound.set(start, window, cx);
        cx.stop_propagation();
    })
}

type OnPoint = Rc<dyn Fn(Point<Pixels>, bool, &mut Window, &mut App)>;

fn scrubbing(
    el: Stateful<Div>,
    pointer: &Pointer,
    disabled: bool,
    on_point: OnPoint,
    on_end: OnStep,
) -> Stateful<Div> {
    if disabled {
        return el;
    }
    let session = pointer.session.clone();
    let (down, moved) = (on_point.clone(), on_point);
    let on_delta: OnDelta = Rc::new(move |_, window, cx| {
        if let Some(at) = session.read(cx).last() {
            moved(at, false, window, cx);
        }
    });
    let on_release: OnDragEnd = Rc::new(move |_, window, cx| on_end(window, cx));
    let el = el.on_mouse_down(MouseButton::Left, move |event, window, cx| {
        down(event.position, true, window, cx)
    });
    scrub_with_end(el, pointer.session.clone(), on_delta, Some(on_release))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderPart {
    Track,
    Range,
    Thumb,
    Mark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliderSnapshot {
    pub value: f32,
    pub fraction: f32,
    pub scale: Scale,
    pub disabled: bool,
    pub dragging: bool,
}

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: Controlled<f32>,
    scale: Scale,
    marks: Vec<f32>,
    label: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    on_commit: Option<Callback<f32>>,
    styling: Styling<SliderSnapshot, SliderPart>,
}

impl_primitive!(Slider {
    snapshot: SliderSnapshot,
    part: SliderPart
});

impl Slider {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: Controlled::new(0.),
            scale: Scale::default(),
            marks: Vec::new(),
            label: None,
            disabled: false,
            read_only: false,
            on_commit: None,
            styling: Styling::new(),
        }
    }

    pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
        self.scale.min = *range.start();
        self.scale.max = *range.end();
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.scale.step = step;
        self
    }

    pub fn large_step(mut self, step: f32) -> Self {
        self.scale.large = Some(step);
        self
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.scale.vertical = vertical;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.scale.rtl = rtl;
        self
    }

    pub fn marks(mut self, marks: Vec<f32>) -> Self {
        self.marks = marks;
        self
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = self.value.value(value);
        self
    }

    pub fn default_value(mut self, value: f32) -> Self {
        self.value = self.value.default_value(value);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    pub fn on_commit(mut self, f: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_commit = Some(Rc::new(f));
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}

fn focus_slot(
    id: &ElementId,
    slot: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    keyed(id, slot, window, cx, |_, cx| {
        cx.focus_handle().tab_stop(true)
    })
    .read(cx)
    .clone()
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scale = self.scale;
        let bound = self.value.bind(&self.id, window, cx);
        let value = scale.snap(*bound.get());
        let pointer = pointer(&self.id, window, cx);
        let snap = SliderSnapshot {
            value,
            fraction: scale.fraction(value),
            scale,
            disabled: self.disabled,
            dragging: pointer.session.read(cx).pressed(),
        };
        let theme = Theme::of(window, cx);
        let focus = focus_slot(&self.id, "focus", window, cx);
        let gesture = keyed(&self.id, "gesture", window, cx, |_, _| {
            Gesture::<f32>::new()
        });
        let thumb_at = AnchorHandle::keyed(&self.id, "thumb-bounds", window, cx);
        let on_step: OnStepKey = {
            let (bound, gesture) = (bound.clone(), gesture.clone());
            Rc::new(move |step, window, cx| {
                let before = bound.latest(cx);
                gesture.update(cx, |gesture, _| {
                    gesture.keys.get_or_insert(before);
                });
                bound.set(scale.moved(before, step), window, cx);
            })
        };
        let on_point: OnPoint = {
            let (bound, track, focus) = (bound.clone(), pointer.track.clone(), focus.clone());
            let (gesture, thumb_at) = (gesture.clone(), thumb_at.clone());
            Rc::new(move |at, down, window, cx| {
                let Some(bounds) = track.bounds() else {
                    return;
                };
                let raw = scale.raw_at(at, bounds);
                if down {
                    window.focus(&focus, cx);
                    let current = bound.latest(cx);
                    let grabbed = on_thumb(&thumb_at, at);
                    gesture.update(cx, |gesture, _| {
                        gesture.start = Some(current);
                        gesture.offset = if grabbed { raw - current } else { 0. };
                    });
                    if grabbed {
                        return;
                    }
                }
                let offset = gesture.read(cx).offset;
                bound.set(scale.snap(raw - offset), window, cx);
            })
        };
        let on_end: OnStep = {
            let (bound, on_commit, gesture) =
                (bound.clone(), self.on_commit.clone(), gesture.clone());
            Rc::new(move |window, cx| {
                let started = gesture.update(cx, |gesture, _| gesture.start.take());
                settle(started, &bound, &on_commit, window, cx);
            })
        };
        let root = node(self.id.clone(), Role::Slider);
        let root = range(root, value as f64, scale.bounds(), scale.step as f64);
        let root = orientation(labelled(root, self.label, None), scale.vertical);
        let root = focusable(root, &focus, self.disabled);
        let root = match self.disabled || self.read_only {
            true => root,
            false => range_keys(root, &scale, on_step),
        };
        let root = match self.disabled {
            true => root,
            false => settling(root, &gesture, &pointer.session, &bound, &self.on_commit),
        };
        let root = match (self.read_only && !self.disabled, focus.clone()) {
            (true, focus) => root.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx)
            }),
            (false, _) => root,
        };
        let root = scrubbing(
            root,
            &pointer,
            self.disabled || self.read_only,
            on_point,
            on_end,
        );
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let fill = span(
            div().id(part_id(&self.id, "range")),
            &scale,
            0.,
            snap.fraction,
        );
        let fill = self
            .styling
            .part(SliderPart::Range, fill, &snap, themed_range, window, cx);
        let marks: Vec<Stateful<Div>> = (self.marks.iter().enumerate())
            .map(|(ix, mark)| {
                let el = place(
                    div().id(("mark", ix)),
                    &scale,
                    scale.fraction(*mark),
                    theme.size.track,
                );
                self.styling
                    .part(SliderPart::Mark, el, &snap, themed_mark, window, cx)
            })
            .collect();
        let thumb = place(
            div().id(part_id(&self.id, "thumb")),
            &scale,
            snap.fraction,
            theme.size.thumb,
        );
        let thumb = self
            .styling
            .part(SliderPart::Thumb, thumb, &snap, themed_thumb, window, cx)
            .child(thumb_at.track());
        let track = self
            .styling
            .part(
                SliderPart::Track,
                div().id(part_id(&self.id, "track")).relative(),
                &snap,
                themed_track,
                window,
                cx,
            )
            .child(pointer.track.track())
            .child(fill)
            .children(marks)
            .child(thumb);
        root.child(track)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thumb {
    Lo,
    Hi,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RangeSliderSnapshot {
    pub values: (f32, f32),
    pub fractions: (f32, f32),
    pub scale: Scale,
    pub disabled: bool,
    pub dragging: Option<Thumb>,
    pub thumb: Option<Thumb>,
}

#[derive(IntoElement)]
pub struct RangeSlider {
    id: ElementId,
    values: Controlled<(f32, f32)>,
    scale: Scale,
    min_gap: f32,
    label: Option<SharedString>,
    labels: (SharedString, SharedString),
    disabled: bool,
    read_only: bool,
    on_commit: Option<Callback<(f32, f32)>>,
    styling: Styling<RangeSliderSnapshot, SliderPart>,
}

impl_primitive!(RangeSlider {
    snapshot: RangeSliderSnapshot,
    part: SliderPart
});

impl RangeSlider {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            values: Controlled::new((0., 100.)),
            scale: Scale::default(),
            min_gap: 0.,
            label: None,
            labels: ("Minimum".into(), "Maximum".into()),
            disabled: false,
            read_only: false,
            on_commit: None,
            styling: Styling::new(),
        }
    }

    pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
        self.scale.min = *range.start();
        self.scale.max = *range.end();
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.scale.step = step;
        self
    }

    pub fn large_step(mut self, step: f32) -> Self {
        self.scale.large = Some(step);
        self
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.scale.vertical = vertical;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.scale.rtl = rtl;
        self
    }

    pub fn min_gap(mut self, gap: f32) -> Self {
        self.min_gap = gap.max(0.);
        self
    }

    pub fn values(mut self, values: (f32, f32)) -> Self {
        self.values = self.values.value(values);
        self
    }

    pub fn default_values(mut self, values: (f32, f32)) -> Self {
        self.values = self.values.default_value(values);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&(f32, f32), &mut Window, &mut App) + 'static) -> Self {
        self.values = self.values.on_change(f);
        self
    }

    pub fn on_commit(mut self, f: impl Fn(&(f32, f32), &mut Window, &mut App) + 'static) -> Self {
        self.on_commit = Some(Rc::new(f));
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn thumb_labels(
        mut self,
        lo: impl Into<SharedString>,
        hi: impl Into<SharedString>,
    ) -> Self {
        self.labels = (lo.into(), hi.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}

pub fn constrain(scale: &Scale, gap: f32, values: (f32, f32), moved: Thumb, to: f32) -> (f32, f32) {
    let (lo, hi) = values;
    match moved {
        Thumb::Lo => (scale.snap(to.min(hi - gap)).min(hi), hi),
        Thumb::Hi => (lo, scale.snap(to.max(lo + gap)).max(lo)),
    }
}

fn pick(values: (f32, f32), which: Thumb) -> f32 {
    match which {
        Thumb::Lo => values.0,
        Thumb::Hi => values.1,
    }
}

fn pressed_thumb(values: (f32, f32), at: f32) -> Option<Thumb> {
    let (lo, hi) = values;
    if lo == hi {
        return match at {
            at if at < lo => Some(Thumb::Lo),
            at if at > hi => Some(Thumb::Hi),
            _ => None,
        };
    }
    match (at - lo).abs() <= (hi - at).abs() {
        true => Some(Thumb::Lo),
        false => Some(Thumb::Hi),
    }
}

fn grabbed_thumb(values: (f32, f32), raw: f32, on: (bool, bool)) -> Option<Option<Thumb>> {
    match on {
        (false, false) => None,
        _ if values.0 == values.1 => Some(None),
        (true, false) => Some(Some(Thumb::Lo)),
        (false, true) => Some(Some(Thumb::Hi)),
        (true, true) => match (raw - values.0).abs() < (values.1 - raw).abs() {
            true => Some(Some(Thumb::Lo)),
            false => Some(Some(Thumb::Hi)),
        },
    }
}

impl RenderOnce for RangeSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scale = self.scale;
        let gap = self.min_gap;
        let bound = self.values.bind(&self.id, window, cx);
        let (lo, hi) = *bound.get();
        let values = (scale.snap(lo.min(hi)), scale.snap(hi.max(lo)));
        let pointer = pointer(&self.id, window, cx);
        let gesture = keyed(&self.id, "gesture", window, cx, |_, _| {
            Gesture::<(f32, f32)>::new()
        });
        let thumb_at = (
            AnchorHandle::keyed(&self.id, "thumb-lo-bounds", window, cx),
            AnchorHandle::keyed(&self.id, "thumb-hi-bounds", window, cx),
        );
        let dragging = match pointer.session.read(cx).pressed() {
            true => gesture.read(cx).which,
            false => None,
        };
        let snap = RangeSliderSnapshot {
            values,
            fractions: (scale.fraction(values.0), scale.fraction(values.1)),
            scale,
            disabled: self.disabled,
            dragging,
            thumb: None,
        };
        let theme = Theme::of(window, cx);
        let focus = (
            focus_slot(&self.id, "focus-lo", window, cx),
            focus_slot(&self.id, "focus-hi", window, cx),
        );
        let on_point: OnPoint = {
            let (bound, track, gesture) = (bound.clone(), pointer.track.clone(), gesture.clone());
            let (focus, thumb_at) = (focus.clone(), thumb_at.clone());
            Rc::new(move |at, down, window, cx| {
                let Some(bounds) = track.bounds() else {
                    return;
                };
                let raw = scale.raw_at(at, bounds);
                let current = bound.latest(cx);
                let focus_on = |which: Thumb, window: &mut Window, cx: &mut App| match which {
                    Thumb::Lo => window.focus(&focus.0, cx),
                    Thumb::Hi => window.focus(&focus.1, cx),
                };
                if down {
                    let on = (on_thumb(&thumb_at.0, at), on_thumb(&thumb_at.1, at));
                    let (which, offset, moves) = match grabbed_thumb(current, raw, on) {
                        Some(which) => {
                            let held = which.map_or(current.0, |which| pick(current, which));
                            (which, raw - held, false)
                        }
                        None => (pressed_thumb(current, scale.snap(raw)), 0., true),
                    };
                    focus_on(which.unwrap_or(Thumb::Lo), window, cx);
                    gesture.update(cx, |gesture, _| {
                        gesture.start = Some(current);
                        gesture.offset = offset;
                        gesture.which = which;
                    });
                    if let (true, Some(which)) = (moves, which) {
                        bound.set(constrain(&scale, gap, current, which, raw), window, cx);
                    }
                    return;
                }
                let (offset, which) = {
                    let gesture = gesture.read(cx);
                    (gesture.offset, gesture.which)
                };
                let target = raw - offset;
                let which = match which {
                    Some(which) => which,
                    None => {
                        let toward = scale.snap(target) - current.0;
                        if toward == 0. {
                            return;
                        }
                        let which = if toward < 0. { Thumb::Lo } else { Thumb::Hi };
                        gesture.update(cx, |gesture, _| gesture.which = Some(which));
                        focus_on(which, window, cx);
                        which
                    }
                };
                bound.set(constrain(&scale, gap, current, which, target), window, cx);
            })
        };
        let on_end: OnStep = {
            let (bound, on_commit, gesture) =
                (bound.clone(), self.on_commit.clone(), gesture.clone());
            Rc::new(move |window, cx| {
                let started = gesture.update(cx, |gesture, _| gesture.start.take());
                settle(started, &bound, &on_commit, window, cx);
            })
        };
        let root = node(self.id.clone(), Role::Group);
        let root = orientation(labelled(root, self.label, None), scale.vertical);
        let root = match self.disabled {
            true => root,
            false => settling(root, &gesture, &pointer.session, &bound, &self.on_commit),
        };
        let root = match (self.read_only && !self.disabled, focus.0.clone()) {
            (true, focus) => root.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx)
            }),
            (false, _) => root,
        };
        let root = scrubbing(
            root,
            &pointer,
            self.disabled || self.read_only,
            on_point,
            on_end,
        );
        let root = self
            .styling
            .root(root, &snap, themed_range_root, window, cx);
        let fill = span(
            div().id(part_id(&self.id, "range")),
            &scale,
            snap.fractions.0,
            snap.fractions.1,
        );
        let fill = self.styling.part(
            SliderPart::Range,
            fill,
            &snap,
            |el, _, theme| el.bg(theme.color.accent).rounded(theme.radius.full),
            window,
            cx,
        );
        let thumbs = [
            (
                Thumb::Lo,
                "lo",
                values.0,
                &focus.0,
                self.labels.0.clone(),
                &thumb_at.0,
            ),
            (
                Thumb::Hi,
                "hi",
                values.1,
                &focus.1,
                self.labels.1.clone(),
                &thumb_at.1,
            ),
        ]
        .map(|(which, name, value, handle, label, at)| {
            let snap = RangeSliderSnapshot {
                thumb: Some(which),
                ..snap.clone()
            };
            let (bound, gesture) = (bound.clone(), gesture.clone());
            let on_step: OnStepKey = Rc::new(move |step, window, cx| {
                let current = bound.latest(cx);
                gesture.update(cx, |gesture, _| {
                    gesture.keys.get_or_insert(current);
                });
                let from = pick(current, which);
                let next = constrain(&scale, gap, current, which, scale.moved(from, step));
                bound.set(next, window, cx);
            });
            let (lower, upper) = match which {
                Thumb::Lo => (scale.min, values.1 - gap),
                Thumb::Hi => (values.0 + gap, scale.max),
            };
            let el = node(part_id(&self.id, name), Role::Slider).aria_label(label);
            let el = range(
                el,
                value as f64,
                lower as f64..=upper as f64,
                scale.step as f64,
            );
            let el = orientation(el, scale.vertical);
            let el = focusable(el, handle, self.disabled);
            let el = match self.disabled || self.read_only {
                true => el,
                false => range_keys(el, &scale, on_step),
            };
            let el = place(el, &scale, scale.fraction(value), theme.size.thumb);
            self.styling
                .part(SliderPart::Thumb, el, &snap, themed_range_thumb, window, cx)
                .child(at.track())
        });
        let track = self
            .styling
            .part(
                SliderPart::Track,
                div().id(part_id(&self.id, "track")).relative(),
                &snap,
                themed_range_track,
                window,
                cx,
            )
            .child(pointer.track.track())
            .child(fill)
            .children(thumbs);
        root.child(track)
    }
}

fn root_box(el: Stateful<Div>, scale: &Scale, disabled: bool, theme: &Theme) -> Stateful<Div> {
    let el = el.flex().flex_none().items_center().justify_center();
    let el = match scale.vertical {
        true => el.w(theme.size.thumb).h(px(160.)),
        false => el.h(theme.size.thumb).w_full().min_w(px(120.)),
    };
    el.when(disabled, |el| el.opacity(0.45))
        .when(!disabled, |el| el.cursor_pointer())
}

fn track_box(el: Stateful<Div>, scale: &Scale, theme: &Theme) -> Stateful<Div> {
    let el = el.rounded(theme.radius.full).bg(theme.color.border_strong);
    match scale.vertical {
        true => el.w(theme.size.track).h_full(),
        false => el.h(theme.size.track).w_full(),
    }
}

fn thumb_box(el: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
    el.size(theme.size.thumb)
        .mt(-(theme.size.thumb - theme.size.track) / 2.)
        .rounded(theme.radius.full)
        .bg(theme.color.surface_raised)
        .border(theme.size.hairline)
        .border_color(theme.color.border_strong)
        .shadow(theme.shadow.popup.clone())
}

fn themed_root(el: Stateful<Div>, snap: &SliderSnapshot, theme: &Theme) -> Stateful<Div> {
    focus_ring(root_box(el, &snap.scale, snap.disabled, theme), theme).rounded(theme.radius.full)
}

fn themed_track(el: Stateful<Div>, snap: &SliderSnapshot, theme: &Theme) -> Stateful<Div> {
    track_box(el, &snap.scale, theme)
}

fn themed_range(el: Stateful<Div>, _: &SliderSnapshot, theme: &Theme) -> Stateful<Div> {
    el.bg(theme.color.accent).rounded(theme.radius.full)
}

fn themed_mark(el: Stateful<Div>, _: &SliderSnapshot, theme: &Theme) -> Stateful<Div> {
    el.size(theme.size.track)
        .rounded(theme.radius.full)
        .bg(theme.color.text_muted)
}

fn themed_thumb(el: Stateful<Div>, snap: &SliderSnapshot, theme: &Theme) -> Stateful<Div> {
    let el = thumb_box(el, theme);
    match snap.scale.vertical {
        true => el.mt_0().ml(-(theme.size.thumb - theme.size.track) / 2.),
        false => el,
    }
}

fn themed_range_root(
    el: Stateful<Div>,
    snap: &RangeSliderSnapshot,
    theme: &Theme,
) -> Stateful<Div> {
    root_box(el, &snap.scale, snap.disabled, theme)
}

fn themed_range_track(
    el: Stateful<Div>,
    snap: &RangeSliderSnapshot,
    theme: &Theme,
) -> Stateful<Div> {
    track_box(el, &snap.scale, theme)
}

fn themed_range_thumb(
    el: Stateful<Div>,
    snap: &RangeSliderSnapshot,
    theme: &Theme,
) -> Stateful<Div> {
    let el = focus_ring(thumb_box(el, theme), theme);
    match snap.scale.vertical {
        true => el.mt_0().ml(-(theme.size.thumb - theme.size.track) / 2.),
        false => el,
    }
}
