use std::cell::Cell;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, Entity, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, SpringConfig, SpringState, Stateful, Styled,
    Task, Window, canvas, div, px,
};

use crate::foundation::presence::{Phase, Presence};

pub const SMALL: f32 = 0.11;
pub const SMALL_EASE: [f32; 4] = [0.33, 1.0, 0.68, 1.0];
pub const LARGE: f32 = 0.27;
pub const LARGE_OPAQUE: f32 = 0.135;
pub const LARGE_EASE: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

pub const SNAPPY: SpringConfig = SpringConfig::new(1444., 76., 1.);
pub const GLIDE_EPSILON: f32 = 0.001;
pub const SHAKE_DURATION: Duration = Duration::from_millis(180);
pub const SHAKE_AMPLITUDE: f32 = 5.;
pub const PRESS_SCALE: f32 = 0.97;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    config: SpringConfig,
    epsilon: f32,
    state: SpringState,
    target: f32,
    at: Option<Instant>,
    until: Option<Instant>,
}

impl Spring {
    pub fn new(config: SpringConfig, epsilon: f32) -> Self {
        Self {
            config,
            epsilon,
            state: SpringState::default(),
            target: 0.,
            at: None,
            until: None,
        }
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn velocity(&self) -> f32 {
        self.state.velocity
    }

    pub fn moving(&self) -> bool {
        self.state.position != self.target || self.state.velocity != 0.
    }

    pub fn jump(&mut self, target: f32) {
        self.target = target;
        self.state = SpringState {
            position: target,
            velocity: 0.,
        };
        self.until = None;
    }

    pub fn set(&mut self, target: f32, now: Instant, still: bool) -> Option<Duration> {
        if self.at.is_none() || still {
            self.at = Some(now);
            self.jump(target);
            return None;
        }
        self.at(now);
        if target == self.target {
            return None;
        }
        self.target = target;
        let wait = (self.config).settle_time(self.state, target, self.epsilon);
        if wait.is_zero() {
            self.jump(target);
            return None;
        }
        self.until = now.checked_add(wait);
        Some(wait)
    }

    pub fn at(&mut self, now: Instant) -> f32 {
        let last = self.at.replace(now).unwrap_or(now);
        if !self.moving() {
            return self.state.position;
        }
        if self.until.is_some_and(|until| now >= until) {
            self.jump(self.target);
            return self.target;
        }
        let dt = now.saturating_duration_since(last).as_secs_f32();
        self.state = self.config.step(self.state, self.target, dt);
        if (self.config).is_settled(self.state, self.target, self.epsilon / 10.) {
            self.jump(self.target);
        }
        self.state.position
    }
}

#[derive(Default)]
pub(crate) struct Settle {
    timer: Option<Task<()>>,
    generation: u64,
}

impl Settle {
    pub(crate) fn armed(&self) -> bool {
        self.timer.is_some()
    }

    pub(crate) fn drop_timer(&mut self) {
        self.timer = None;
    }
}

pub(crate) fn settle_after<T: 'static>(
    state: &Entity<T>,
    wait: Duration,
    settle: fn(&mut T) -> &mut Settle,
    window: &mut Window,
    cx: &mut App,
) {
    let generation = state.update(cx, |t, _| {
        let s = settle(t);
        s.generation += 1;
        s.generation
    });
    let weak = state.downgrade();
    let executor = cx.background_executor().clone();
    let task = window.spawn(cx, async move |cx| {
        executor.timer(wait).await;
        cx.update(|_, cx| {
            weak.update(cx, |t, cx| {
                let s = settle(t);
                if s.generation != generation {
                    return;
                }
                s.timer = None;
                cx.notify();
            })
            .ok();
        })
        .ok();
    });
    state.update(cx, |t, _| settle(t).timer = Some(task));
}

thread_local! {
    static SCALING: Cell<bool> = const { Cell::new(false) };
}

#[cfg(test)]
thread_local! {
    pub(crate) static APPLIED: Cell<f32> = const { Cell::new(1.) };
}

struct ScalingGuard;

impl ScalingGuard {
    fn enter() -> Option<Self> {
        SCALING.with(|scaling| match scaling.replace(true) {
            true => None,
            false => Some(Self),
        })
    }
}

impl Drop for ScalingGuard {
    fn drop(&mut self) {
        SCALING.with(|scaling| scaling.set(false));
    }
}

pub struct Scaled {
    child: AnyElement,
    factor: f32,
}

pub fn scaled(child: impl IntoElement, factor: f32) -> Scaled {
    Scaled {
        child: child.into_any_element(),
        factor,
    }
}

impl IntoElement for Scaled {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Scaled {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let identity = (self.factor - 1.).abs() < 1e-4 || still(cx);
        let guard = match identity {
            true => None,
            false => ScalingGuard::enter(),
        };
        #[cfg(test)]
        if identity {
            APPLIED.with(|applied| applied.set(1.));
        } else if guard.is_some() {
            APPLIED.with(|applied| applied.set(self.factor));
        }
        match guard {
            None => self.child.paint(window, cx),
            Some(_guard) => window.with_scale(self.factor, bounds.center(), |window| {
                self.child.paint(window, cx)
            }),
        }
    }
}

pub struct Glide {
    spring: Spring,
    settle: Settle,
}

impl Default for Glide {
    fn default() -> Self {
        Self::new()
    }
}

impl Glide {
    pub fn new() -> Self {
        Self::with(Spring::new(SNAPPY, GLIDE_EPSILON))
    }

    pub fn with(spring: Spring) -> Self {
        Self {
            spring,
            settle: Settle::default(),
        }
    }

    pub fn has_timer(&self) -> bool {
        self.settle.armed()
    }

    pub fn moving(&self) -> bool {
        self.spring.moving()
    }

    fn settle(&mut self) -> &mut Settle {
        &mut self.settle
    }
}

pub fn glide(state: &Entity<Glide>, target: f32, window: &mut Window, cx: &mut App) -> f32 {
    let at = now(cx);
    let still = still(cx);
    let (wait, value, moving) = state.update(cx, |g, _| {
        let wait = g.spring.set(target, at, still);
        let value = g.spring.at(at);
        let moving = g.spring.moving();
        if !moving {
            g.settle.drop_timer();
        }
        (wait, value, moving)
    });
    if let Some(wait) = wait.filter(|_| moving) {
        settle_after(state, wait, Glide::settle, window, cx);
    }
    if moving {
        window.request_animation_frame();
    }
    value
}

pub struct Shake {
    last: Option<u64>,
    started: Option<Instant>,
    settle: Settle,
}

impl Default for Shake {
    fn default() -> Self {
        Self::new()
    }
}

impl Shake {
    pub fn new() -> Self {
        Self {
            last: None,
            started: None,
            settle: Settle::default(),
        }
    }

    pub fn has_timer(&self) -> bool {
        self.settle.armed()
    }

    pub fn shaking(&self) -> bool {
        self.started.is_some()
    }

    fn settle(&mut self) -> &mut Settle {
        &mut self.settle
    }
}

pub fn shake_offset(elapsed: Duration) -> f32 {
    let t = elapsed.as_secs_f32() / SHAKE_DURATION.as_secs_f32();
    if t <= 0. || t >= 1. {
        return 0.;
    }
    SHAKE_AMPLITUDE * (1. - t).powi(2) * (t * 3. * TAU).sin()
}

pub fn shake(state: &Entity<Shake>, trigger: u64, window: &mut Window, cx: &mut App) -> Pixels {
    let at = now(cx);
    let still = still(cx);
    let (fresh, offset) = state.update(cx, |s, _| {
        let fired = s.last.replace(trigger).is_some_and(|last| last != trigger);
        match (fired, still) {
            (_, true) => s.started = None,
            (true, false) => s.started = Some(at),
            (false, false) => {}
        }
        let elapsed = s
            .started
            .map(|started| at.saturating_duration_since(started))
            .filter(|elapsed| *elapsed < SHAKE_DURATION);
        if elapsed.is_none() {
            s.started = None;
            s.settle.drop_timer();
        }
        (fired && elapsed.is_some(), elapsed.map(shake_offset))
    });
    let Some(offset) = offset else {
        return px(0.);
    };
    if fresh {
        settle_after(state, SHAKE_DURATION, Shake::settle, window, cx);
    }
    window.request_animation_frame();
    px(offset)
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext, TestAppContext};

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

    #[test]
    fn snappy_is_critically_damped_at_38_radians_a_second() {
        let (omega, zeta) = SNAPPY.canonical();
        assert!((omega - 38.).abs() < 1e-4);
        assert!((zeta - 1.).abs() < 1e-4);
        let wait = SNAPPY.settle_time(SpringState::default(), 1., GLIDE_EPSILON);
        assert!(wait > Duration::from_millis(150) && wait < Duration::from_millis(350));
    }

    #[test]
    fn a_springs_first_set_snaps_so_nothing_animates_on_mount() {
        let at = Instant::now();
        let mut spring = Spring::new(SNAPPY, GLIDE_EPSILON);
        assert_eq!(spring.set(1., at, false), None);
        assert!(!spring.moving());
        assert_eq!(spring.at(at + Duration::from_millis(5)), 1.);
    }

    #[test]
    fn a_spring_moves_to_a_new_target_and_settles_exactly() {
        let at = Instant::now();
        let mut spring = Spring::new(SNAPPY, GLIDE_EPSILON);
        spring.set(0., at, false);
        let wait = spring.set(1., at, false).expect("a settle time");
        assert!(spring.moving());
        let mid = spring.at(at + Duration::from_millis(50));
        assert!(mid > 0. && mid < 1., "{mid}");
        assert_eq!(spring.at(at + wait), 1.);
        assert!(!spring.moving());
        assert_eq!(spring.set(1., at + wait, false), None);
    }

    #[test]
    fn retargeting_a_spring_keeps_its_velocity() {
        let at = Instant::now();
        let mut spring = Spring::new(SNAPPY, GLIDE_EPSILON);
        spring.set(0., at, false);
        spring.set(1., at, false);
        let later = at + Duration::from_millis(30);
        let ahead = spring.clone().at(later);
        let wait = spring.set(0., later, false).expect("a settle time");
        assert!(spring.velocity() > 0., "still heading to 1 when sent back");
        let next = spring.at(later + Duration::from_millis(5));
        assert!(next > ahead, "momentum carried it on: {ahead} -> {next}");
        assert_eq!(spring.at(later + wait), 0.);
    }

    #[test]
    fn a_still_spring_snaps_even_mid_flight() {
        let at = Instant::now();
        let mut spring = Spring::new(SNAPPY, GLIDE_EPSILON);
        spring.set(0., at, false);
        spring.set(1., at, false);
        spring.at(at + Duration::from_millis(20));
        assert_eq!(spring.set(0., at + Duration::from_millis(20), true), None);
        assert!(!spring.moving());
        assert_eq!(spring.target(), 0.);
        spring.jump(4.);
        assert_eq!(
            (spring.at(at + Duration::from_millis(30)), spring.moving()),
            (4., false)
        );
    }

    struct Gliding {
        state: Entity<Glide>,
        target: Rc<Cell<f32>>,
        value: Rc<Cell<f32>>,
    }

    impl gpui::Render for Gliding {
        fn render(
            &mut self,
            window: &mut Window,
            cx: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            self.value
                .set(glide(&self.state, self.target.get(), window, cx));
            div()
        }
    }

    #[gpui::test]
    fn a_glide_arms_one_settle_timer_per_change_and_drops_it_once_settled(cx: &mut TestAppContext) {
        let target = Rc::new(Cell::new(0.));
        let value = Rc::new(Cell::new(-1.));
        let state = cx.update(|cx| cx.new(|_| Glide::new()));
        let (t, v, s) = (target.clone(), value.clone(), state.clone());
        let (view, cx) = cx.add_window_view(move |_, _| Gliding {
            state: s,
            target: t,
            value: v,
        });
        cx.run_until_parked();
        let timer = |cx: &mut gpui::VisualTestContext| cx.read(|cx| state.read(cx).has_timer());
        assert_eq!(value.get(), 0.);
        assert!(!timer(cx), "the first value never arms a timer");
        target.set(1.);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(timer(cx));
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(value.get() > 0. && value.get() < 1., "{}", value.get());
        cx.executor().advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        assert_eq!(value.get(), 1.);
        assert!(!timer(cx));
        assert!(!cx.read(|cx| state.read(cx).moving()));
        cx.update(|_, cx| cx.set_reduce_motion(true));
        target.set(0.);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(value.get(), 0.);
        assert!(!timer(cx));
    }

    #[test]
    fn a_shake_is_still_at_both_ends_and_swings_between() {
        assert_eq!(shake_offset(Duration::ZERO), 0.);
        assert_eq!(shake_offset(SHAKE_DURATION), 0.);
        assert_eq!(shake_offset(Duration::from_secs(5)), 0.);
        for ms in [25, 60, 100] {
            assert_ne!(shake_offset(Duration::from_millis(ms)), 0., "{ms} ms");
        }
        for ms in 0..180 {
            assert!(shake_offset(Duration::from_millis(ms)).abs() <= SHAKE_AMPLITUDE);
        }
    }

    struct Shaking {
        state: Entity<Shake>,
        trigger: Rc<Cell<u64>>,
        value: Rc<Cell<Pixels>>,
    }

    impl gpui::Render for Shaking {
        fn render(
            &mut self,
            window: &mut Window,
            cx: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            self.value
                .set(shake(&self.state, self.trigger.get(), window, cx));
            div()
        }
    }

    #[gpui::test]
    fn a_shake_runs_once_per_trigger_then_drops_its_timer(cx: &mut TestAppContext) {
        let trigger = Rc::new(Cell::new(7));
        let value = Rc::new(Cell::new(px(-1.)));
        let state = cx.update(|cx| cx.new(|_| Shake::new()));
        let (t, v, s) = (trigger.clone(), value.clone(), state.clone());
        let (view, cx) = cx.add_window_view(move |_, _| Shaking {
            state: s,
            trigger: t,
            value: v,
        });
        cx.run_until_parked();
        let timer = |cx: &mut gpui::VisualTestContext| cx.read(|cx| state.read(cx).has_timer());
        assert_eq!(value.get(), px(0.), "mounting never shakes");
        assert!(!timer(cx));
        trigger.set(8);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(timer(cx));
        cx.executor().advance_clock(Duration::from_millis(30));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert_ne!(value.get(), px(0.));
        cx.executor().advance_clock(Duration::from_millis(170));
        cx.run_until_parked();
        assert_eq!(value.get(), px(0.));
        assert!(!timer(cx));
        assert!(!cx.read(|cx| state.read(cx).shaking()));
        cx.update(|_, cx| cx.set_reduce_motion(true));
        trigger.set(9);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(value.get(), px(0.));
        assert!(!timer(cx));
    }
}
