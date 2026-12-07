use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Window, div,
    relative,
};

use crate::foundation::a11y::{node, range};
use crate::foundation::bind::keyed;
use crate::foundation::motion::now;
use crate::foundation::motion::{self, Curve};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

pub const SWEEP: Duration = Duration::from_millis(1400);
pub const SWEEP_WIDTH: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressPart {
    Indicator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressStatus {
    Indeterminate,
    Progressing,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressSnapshot {
    pub value: Option<f32>,
    pub min: f32,
    pub max: f32,
    pub fraction: Option<f32>,
    pub sweep: Option<f32>,
    pub status: ProgressStatus,
}

pub fn bounds(min: f32, max: f32) -> (f32, f32) {
    let min = if min.is_finite() { min } else { 0. };
    let max = if max.is_finite() { max } else { 100. };
    (min, max.max(min))
}

pub fn settle(
    value: Option<f32>,
    min: f32,
    max: f32,
) -> (Option<f32>, Option<f32>, ProgressStatus) {
    let (min, max) = bounds(min, max);
    let Some(value) = value else {
        return (None, None, ProgressStatus::Indeterminate);
    };
    let value = if value.is_finite() { value } else { 0. };
    let shown = value.clamp(min, max);
    let fraction = match max > min {
        true => (shown - min) / (max - min),
        false => {
            if value >= max {
                1.
            } else {
                0.
            }
        }
    };
    let status = match value >= max {
        true => ProgressStatus::Complete,
        false => ProgressStatus::Progressing,
    };
    (Some(shown), Some(fraction), status)
}

#[derive(Default)]
pub struct Sweep {
    start: Option<Instant>,
    watch: Option<Subscription>,
}

impl Sweep {
    pub fn running(&self) -> bool {
        self.start.is_some()
    }
}

#[derive(IntoElement)]
pub struct Progress {
    id: ElementId,
    value: Option<f32>,
    min: f32,
    max: f32,
    label: Option<SharedString>,
    styling: Styling<ProgressSnapshot, ProgressPart>,
}

impl_primitive!(Progress {
    snapshot: ProgressSnapshot,
    part: ProgressPart
});

impl Progress {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            min: 0.,
            max: 100.,
            label: None,
            styling: Styling::new(),
        }
    }

    pub fn value(mut self, value: impl Into<Option<f32>>) -> Self {
        self.value = value.into();
        self
    }

    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

fn themed_track(el: Stateful<Div>, _: &ProgressSnapshot, theme: &Theme) -> Stateful<Div> {
    el.w_full()
        .h(theme.size.track)
        .rounded(theme.radius.full)
        .overflow_hidden()
        .bg(theme.color.border)
}

fn themed_indicator(el: Stateful<Div>, snap: &ProgressSnapshot, theme: &Theme) -> Stateful<Div> {
    el.absolute()
        .top_0()
        .bottom_0()
        .rounded(theme.radius.full)
        .bg(theme.color.accent)
        .when(snap.value.is_none() && snap.sweep.is_none(), |el| {
            el.opacity(0.45)
        })
}

fn sweep(
    state: &gpui::Entity<Sweep>,
    animate: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<f32> {
    if !animate {
        if state.read(cx).running() {
            state.update(cx, |s, _| *s = Sweep::default());
        }
        return None;
    }
    let at = now(cx);
    if state.read(cx).watch.is_none() {
        let watch = window.observe_window_visibility(|visibility, window, _| {
            if visibility.is_visible() {
                window.refresh();
            }
        });
        state.update(cx, |s, _| s.watch = Some(watch));
    }
    let start = state.update(cx, |s, _| *s.start.get_or_insert(at));
    if window.is_visible() {
        window.request_animation_frame();
    }
    let cycle = at.saturating_duration_since(start).as_secs_f32() / SWEEP.as_secs_f32();
    Some(Curve::EaseInOutCubic.at(cycle.fract()))
}

impl RenderOnce for Progress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let state = keyed(&id, "sweep", window, cx, |_, _| Sweep::default());
        let animate = self.value.is_none() && !motion::still(cx);
        let phase = sweep(&state, animate, window, cx);
        let (min, max) = bounds(self.min, self.max);
        let (value, fraction, status) = settle(self.value, min, max);
        let snap = ProgressSnapshot {
            value,
            min,
            max,
            fraction,
            sweep: phase,
            status,
        };
        let indicator = div().id(part_id(&id, "indicator"));
        let indicator = match (fraction, phase) {
            (Some(fraction), _) => indicator.left_0().w(relative(fraction)),
            (None, Some(phase)) => indicator
                .left(relative(phase * (1. + SWEEP_WIDTH) - SWEEP_WIDTH))
                .w(relative(SWEEP_WIDTH)),
            (None, None) => indicator.left_0().w_full(),
        };
        let indicator = self.styling.part(
            ProgressPart::Indicator,
            indicator,
            &snap,
            themed_indicator,
            window,
            cx,
        );
        let root = node(id, Role::ProgressIndicator)
            .when_some(self.label, |el, label| el.aria_label(label))
            .when_some(value, |el, value| {
                range(el, value as f64, min as f64..=max as f64, 0.)
            })
            .when(value.is_none(), |el| el.aria_value("busy"))
            .child(indicator);
        self.styling.root(root, &snap, themed_track, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::foundation::styling::Primitive;
    use crate::test_support::{advance, harness, mark, mount, redraw};

    fn frames(cx: &mut VisualTestContext) -> usize {
        cx.update(|window, cx| window.simulate_next_frame(cx))
    }

    fn indicator_x() -> gpui::Pixels {
        mark("bar-fill").bounds.origin.x
    }

    fn with_fill(value: Option<f32>) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
        move |_, _| {
            div().w(px(200.)).child(
                Progress::new("bar")
                    .value(value)
                    .aria_label("Upload")
                    .style_part(ProgressPart::Indicator, |el, _, _, _| {
                        el.child(node("bar-fill", Role::GenericContainer).size_full())
                    }),
            )
        }
    }

    #[gpui::test]
    fn a_determinate_bar_fills_its_fraction_and_exposes_a_range(cx: &mut TestAppContext) {
        harness(cx, with_fill(Some(25.)));
        assert_eq!(mark("bar").label, "ProgressIndicator");
        assert_eq!(mark("bar-fill").bounds.size.width, px(50.));
    }

    #[test]
    fn values_settle_inside_the_bounds_and_report_their_status() {
        assert_eq!(
            settle(Some(40.), 0., 100.),
            (Some(40.), Some(0.4), ProgressStatus::Progressing)
        );
        assert_eq!(
            settle(Some(140.), 0., 100.),
            (Some(100.), Some(1.), ProgressStatus::Complete)
        );
        assert_eq!(
            settle(Some(-5.), 0., 100.),
            (Some(0.), Some(0.), ProgressStatus::Progressing)
        );
        assert_eq!(
            settle(Some(f32::NAN), 0., 100.),
            (Some(0.), Some(0.), ProgressStatus::Progressing)
        );
        assert_eq!(
            settle(None, 0., 100.),
            (None, None, ProgressStatus::Indeterminate)
        );
        assert_eq!(
            settle(Some(30.), 0., 60.),
            (Some(30.), Some(0.5), ProgressStatus::Progressing)
        );
        assert_eq!(
            settle(Some(3.), 1., 5.),
            (Some(3.), Some(0.5), ProgressStatus::Progressing)
        );
        assert_eq!(
            bounds(10., 5.),
            (10., 10.),
            "a maximum below the minimum is the minimum"
        );
        assert_eq!(
            settle(Some(10.), 10., 5.),
            (Some(10.), Some(1.), ProgressStatus::Complete)
        );
    }

    #[gpui::test]
    fn a_bar_with_a_minimum_fills_the_share_between_its_bounds(cx: &mut TestAppContext) {
        harness(cx, |_, _| {
            div()
                .w(px(200.))
                .child(Progress::new("bar").min(1.).max(5.).value(3.).style_part(
                    ProgressPart::Indicator,
                    |el, snap, _, _| {
                        assert_eq!(snap.status, ProgressStatus::Progressing);
                        el.child(node("bar-fill", Role::GenericContainer).size_full())
                    },
                ))
        });
        assert_eq!(mark("bar-fill").bounds.size.width, px(100.));
    }

    #[gpui::test]
    fn a_determinate_bar_never_asks_for_frames_or_rerenders(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, with_fill(Some(60.)));
        assert_eq!(frames(cx), 0);
        let before = cx.read(|cx| view.read(cx).renders().count());
        advance(cx, 60 * 60 * 1000);
        assert_eq!(cx.read(|cx| view.read(cx).renders().count()), before);
    }

    #[gpui::test]
    fn an_indeterminate_bar_sweeps_frame_by_frame(cx: &mut TestAppContext) {
        let cx = harness(cx, with_fill(None));
        assert_eq!(frames(cx), 1, "the first frame asks for the next");
        advance(cx, 400);
        redraw(cx);
        let first = indicator_x();
        advance(cx, 300);
        redraw(cx);
        let later = indicator_x();
        assert_ne!(first, later);
        assert_eq!(mark("bar-fill").bounds.size.width, px(80.));
        assert!(frames(cx) >= 1);
    }

    #[gpui::test]
    fn reduce_motion_holds_an_indeterminate_bar_still(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let cx = harness(cx, with_fill(None));
        assert_eq!(frames(cx), 0);
        assert_eq!(mark("bar-fill").bounds.size.width, px(200.));
    }

    #[gpui::test]
    fn finishing_an_indeterminate_bar_stops_the_sweep(cx: &mut TestAppContext) {
        let value = std::rc::Rc::new(std::cell::Cell::new(None));
        let read = value.clone();
        let (view, cx) = mount(cx, move |window, cx| with_fill(read.get())(window, cx));
        assert_eq!(frames(cx), 1);
        value.set(Some(100.));
        redraw(cx);
        frames(cx);
        redraw(cx);
        assert_eq!(frames(cx), 0);
        let before = cx.read(|cx| view.read(cx).renders().count());
        advance(cx, 60_000);
        assert_eq!(cx.read(|cx| view.read(cx).renders().count()), before);
        assert_eq!(mark("bar-fill").bounds.size.width, px(200.));
    }
}
