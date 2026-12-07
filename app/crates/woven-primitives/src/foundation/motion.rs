use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Div, Entity, ParentElement, Pixels, Stateful, Styled, Task, Window, canvas,
    div,
};

use crate::foundation::presence::{Phase, Presence};

pub const SMALL: f32 = 0.11;
pub const SMALL_EASE: [f32; 4] = [0.33, 1.0, 0.68, 1.0];
pub const LARGE: f32 = 0.27;
pub const LARGE_OPAQUE: f32 = 0.135;
pub const LARGE_EASE: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

const LONG_AGO: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Linear,
    EaseOutCubic,
    EaseInOutCubic,
}

impl Curve {
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0., 1.);
        match self {
            Curve::Linear => t,
            Curve::EaseOutCubic => 1. - (1. - t).powi(3),
            Curve::EaseInOutCubic if t < 0.5 => 4. * t * t * t,
            Curve::EaseInOutCubic => 1. - (-2. * t + 2.).powi(3) / 2.,
        }
    }
}

pub fn progress(start: Instant, now: Instant, duration: Duration) -> f32 {
    if duration.is_zero() {
        return 1.;
    }
    (now.saturating_duration_since(start).as_secs_f32() / duration.as_secs_f32()).clamp(0., 1.)
}

pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let at = |t: f32, p1: f32, p2: f32| {
        let u = 1. - t;
        3. * u * u * t * p1 + 3. * u * t * t * p2 + t * t * t
    };
    let (mut low, mut high) = (0., 1.);
    for _ in 0..20 {
        let t = (low + high) / 2.;
        if at(t, x1, x2) < x {
            low = t;
        } else {
            high = t;
        }
    }
    at((low + high) / 2., y1, y2)
}

pub fn eased(ease: [f32; 4], t: f32) -> f32 {
    let [x1, y1, x2, y2] = ease;
    cubic_bezier(x1, y1, x2, y2, t.clamp(0., 1.))
}

pub fn small(seconds: f32) -> f32 {
    eased(SMALL_EASE, seconds / SMALL)
}

pub fn large(seconds: f32) -> f32 {
    eased(LARGE_EASE, seconds / LARGE)
}

pub fn large_opacity(seconds: f32) -> f32 {
    (seconds / LARGE_OPAQUE).clamp(0., 1.)
}

pub fn since(start: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(start).as_secs_f32()
}

pub const fn ms(seconds: f32) -> Duration {
    Duration::from_millis((seconds * 1000. + 0.5) as u64)
}

pub fn still(cx: &App) -> bool {
    cx.reduce_motion()
}

pub fn now(cx: &App) -> Instant {
    cx.background_executor().now()
}

pub fn start(cx: &App) -> Instant {
    start_at(now(cx), cx)
}

pub fn start_at(now: Instant, cx: &App) -> Instant {
    match still(cx) {
        true => now.checked_sub(LONG_AGO).unwrap_or(now),
        false => now,
    }
}

pub fn scale(scale: f32, cx: &App) -> f32 {
    if still(cx) { 1. } else { scale }
}

pub fn offset(offset: f32, cx: &App) -> f32 {
    if still(cx) { 0. } else { offset }
}

pub struct Transition {
    presence: Presence,
    seen: bool,
    timer: Option<Task<()>>,
    measured: Rc<Cell<Option<Pixels>>>,
}

impl Transition {
    pub fn new(duration: Duration) -> Self {
        Self {
            presence: Presence::new(duration, duration),
            seen: false,
            timer: None,
            measured: Rc::default(),
        }
    }

    pub fn phase(&self) -> Phase {
        self.presence.phase()
    }

    pub fn has_timer(&self) -> bool {
        self.timer.is_some()
    }

    pub fn measured(&self) -> Option<Pixels> {
        self.measured.get()
    }
}

#[derive(Clone)]
pub struct Shown {
    pub progress: f32,
    pub moving: bool,
    pub measured: Rc<Cell<Option<Pixels>>>,
}

fn settle_later(state: &Entity<Transition>, wait: Duration, window: &mut Window, cx: &mut App) {
    let generation = state.read(cx).presence.generation();
    let weak = state.downgrade();
    let executor = cx.background_executor().clone();
    let task = window.spawn(cx, async move |cx| {
        executor.timer(wait).await;
        cx.update(|_, cx| {
            weak.update(cx, |t, cx| {
                if t.presence.generation() != generation {
                    return;
                }
                t.timer = None;
                t.presence.settle();
                cx.notify();
            })
            .ok();
        })
        .ok();
    });
    state.update(cx, |t, _| t.timer = Some(task));
}

pub fn drive(
    state: &Entity<Transition>,
    open: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<Shown> {
    let at = now(cx);
    let still = still(cx);
    let wait = state.update(cx, |t, _| {
        let first = !t.seen;
        t.seen = true;
        t.presence.finish(at);
        if !t.presence.moving() {
            t.timer = None;
        }
        t.presence.set(open, at, still || first)
    });
    if let Some(wait) = wait {
        settle_later(state, wait, window, cx);
    }
    let t = state.read(cx);
    if !t.presence.mounted() {
        return None;
    }
    let moving = t.presence.moving();
    if moving {
        window.request_animation_frame();
    }
    Some(Shown {
        progress: eased(SMALL_EASE, t.presence.progress(at)),
        moving,
        measured: t.measured.clone(),
    })
}

pub fn reveal(el: Stateful<Div>, shown: &Shown, content: AnyElement) -> Stateful<Div> {
    let cell = shown.measured.clone();
    let tracker = canvas(
        move |bounds, _, _| cell.set(Some(bounds.size.height)),
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let inner = div()
        .relative()
        .flex_shrink_0()
        .w_full()
        .child(tracker)
        .child(content);
    let el = el.flex().flex_col().overflow_hidden().child(inner);
    match shown.moving {
        true => {
            let full = shown.measured.get().unwrap_or_default();
            el.h(full * shown.progress).opacity(shown.progress.max(0.2))
        }
        false => el,
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    fn ease_out_cubic(t: f32) -> f32 {
        1. - (1. - t.clamp(0., 1.)).powi(3)
    }

    #[test]
    fn a_tokens_seconds_are_whole_milliseconds() {
        assert_eq!(ms(0.27), Duration::from_millis(270));
        assert_eq!(ms(1.6), Duration::from_millis(1600));
        assert_eq!(ms(0.04), Duration::from_millis(40));
        assert_eq!(ms(0.), Duration::ZERO);
    }

    #[test]
    fn a_small_surface_moves_on_ease_out_cubic_over_110_ms() {
        assert_eq!(ms(SMALL), Duration::from_millis(110));
        for step in 0..=11 {
            let seconds = step as f32 * 0.01;
            let (got, want) = (small(seconds), ease_out_cubic(seconds / 0.11));
            assert!(
                (got - want).abs() < 0.01,
                "{seconds} s in: {got}, not {want}"
            );
        }
        assert_eq!(small(0.2), 1.);
    }

    #[test]
    fn a_large_surface_eases_in_and_out_over_270_ms() {
        assert_eq!(ms(LARGE), Duration::from_millis(270));
        assert!(large(0.) < 0.001);
        assert!((large(LARGE / 2.) - 0.5).abs() < 0.01);
        assert!(large(LARGE / 4.) < 0.25, "it started fast");
        assert!((large(LARGE) - 1.).abs() < 0.001);
        assert_eq!(large(1.), large(LARGE));
    }

    #[test]
    fn a_large_surface_turns_opaque_in_half_its_motion() {
        assert_eq!(large_opacity(0.), 0.);
        assert!((large_opacity(LARGE_OPAQUE / 2.) - 0.5).abs() < 0.001);
        assert_eq!(large_opacity(LARGE_OPAQUE), 1.);
        assert_eq!(large_opacity(LARGE), 1.);
        assert_eq!(large_opacity(-1.), 0.);
    }

    #[test]
    fn every_curve_starts_at_zero_ends_at_one_and_never_goes_back() {
        for curve in [Curve::Linear, Curve::EaseOutCubic, Curve::EaseInOutCubic] {
            assert_eq!(curve.at(0.), 0.);
            assert!((curve.at(1.) - 1.).abs() < 1e-6, "{curve:?}");
            assert_eq!(curve.at(-1.), curve.at(0.));
            assert_eq!(curve.at(2.), curve.at(1.));
            let mut last = 0.;
            for step in 0..=100 {
                let now = curve.at(step as f32 / 100.);
                assert!(now >= last, "{curve:?} went back at {step}");
                last = now;
            }
        }
        assert!((Curve::EaseOutCubic.at(0.3) - ease_out_cubic(0.3)).abs() < 1e-6);
        assert!((Curve::EaseInOutCubic.at(0.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_bezier_solver_matches_its_own_curve_shapes() {
        assert!((cubic_bezier(0., 0., 1., 1., 0.37) - 0.37).abs() < 0.001);
        for step in 0..=10 {
            let t = step as f32 / 10.;
            let got = eased(SMALL_EASE, t);
            assert!((got - ease_out_cubic(t)).abs() < 0.01, "{t}: {got}");
        }
    }

    #[test]
    fn progress_runs_from_zero_to_one_over_its_duration() {
        let at = Instant::now();
        let length = Duration::from_millis(200);
        assert_eq!(progress(at, at, length), 0.);
        assert!((progress(at, at + length / 2, length) - 0.5).abs() < 1e-6);
        assert_eq!(progress(at, at + length * 2, length), 1.);
        assert_eq!(progress(at + length, at, length), 0.);
        assert_eq!(progress(at, at, Duration::ZERO), 1.);
        assert!((since(at, at + length) - 0.2).abs() < 1e-6);
    }

    #[gpui::test]
    fn under_reduce_motion_a_change_starts_at_its_end_and_what_comes_rests(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            let now = now(cx);
            assert_eq!(start(cx), now);
            assert!(!still(cx));
            assert_eq!((scale(0.7, cx), offset(32., cx)), (0.7, 32.));
            cx.set_reduce_motion(true);
            assert!(still(cx));
            assert!(now.duration_since(start(cx)) >= LONG_AGO);
            assert_eq!(small(since(start(cx), now)), 1.);
            assert_eq!((scale(0.7, cx), offset(32., cx)), (1., 0.));
            assert_eq!(start_at(now, cx), now - LONG_AGO);
        });
    }
}
