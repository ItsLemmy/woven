use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Window, div,
    relative,
};

use crate::foundation::a11y::{node, range};
use crate::foundation::bind::keyed;
use crate::foundation::motion::{self, Curve};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::navigation::support::now;

pub const SWEEP: Duration = Duration::from_millis(1400);
pub const SWEEP_WIDTH: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressPart {
    Indicator,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressSnapshot {
    pub value: Option<f32>,
    pub max: f32,
    pub fraction: Option<f32>,
    pub sweep: Option<f32>,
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
        self.max = max.max(f32::EPSILON);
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
        let fraction = self.value.map(|value| (value / self.max).clamp(0., 1.));
        let snap = ProgressSnapshot {
            value: self.value,
            max: self.max,
            fraction,
            sweep: phase,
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
            .when_some(self.value, |el, value| {
                range(el, value as f64, 0.0..=self.max as f64, 0.)
            })
            .when(self.value.is_none(), |el| el.aria_value("busy"))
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
