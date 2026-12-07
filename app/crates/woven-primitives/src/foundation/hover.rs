use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, DispatchPhase, Div, Entity, IntoElement, MouseMoveEvent, ParentElement, Pixels, Point,
    Stateful, StatefulInteractiveElement, Styled, Task, Window, canvas,
};

use crate::foundation::corridor::{HoverCorridor, Verdict};
use crate::foundation::hover_intent::{HoverGroup, Intent, Next};
use crate::foundation::popper::AnchorHandle;

pub type KeepOpen = Rc<dyn Fn(&App) -> bool>;

pub struct Hovering {
    intent: Intent,
    group: Option<Entity<HoverGroup>>,
    corridor: Option<(AnchorHandle, Duration)>,
    also_inside: Vec<AnchorHandle>,
    keep_open: Option<KeepOpen>,
    open: bool,
    closing: Option<HoverCorridor>,
    timer: Option<Task<()>>,
}

impl Hovering {
    pub fn new(intent: Intent) -> Self {
        Self {
            intent,
            group: None,
            corridor: None,
            also_inside: Vec::new(),
            keep_open: None,
            open: false,
            closing: None,
            timer: None,
        }
    }

    pub fn group(mut self, group: Entity<HoverGroup>) -> Self {
        self.group = Some(group);
        self
    }

    pub fn corridor(mut self, target: AnchorHandle, grace: Duration) -> Self {
        self.corridor = Some((target, grace));
        self
    }

    pub fn also_inside(mut self, handle: AnchorHandle) -> Self {
        self.also_inside.push(handle);
        self
    }

    pub fn keep_open_while(mut self, keep: impl Fn(&App) -> bool + 'static) -> Self {
        self.keep_open = Some(Rc::new(keep));
        self
    }

    pub fn intent(&self) -> &Intent {
        &self.intent
    }

    pub fn is_waiting(&self) -> bool {
        self.timer.is_some() && !self.open
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_closing(&self) -> bool {
        self.closing.is_some()
    }

    pub fn has_timer(&self) -> bool {
        self.timer.is_some()
    }

    pub fn enter_at(&mut self, now: Instant, warm: bool) -> Option<Next> {
        self.closing = None;
        self.timer = None;
        if self.open {
            return None;
        }
        let next = self.intent.enter(now);
        if warm || next == Next::Open {
            self.open = true;
            return Some(Next::Open);
        }
        Some(next)
    }

    pub fn due_at(&mut self, now: Instant) -> bool {
        self.timer = None;
        if self.open || !self.intent.due(now) {
            return false;
        }
        self.open = true;
        true
    }

    pub fn leave_at(&mut self, now: Instant) -> bool {
        self.closing = None;
        self.timer = None;
        let was = self.open;
        self.open = false;
        self.intent.close(now);
        was
    }

    pub fn closing_track(&mut self, at: Point<Pixels>, now: Instant) -> Option<Verdict> {
        let verdict = self.closing.as_mut()?.track(at, now);
        if verdict == Verdict::Inside {
            self.closing = None;
            self.timer = None;
        }
        Some(verdict)
    }
}

pub type OnHoverChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

fn now(cx: &App) -> Instant {
    cx.background_executor().now()
}

fn announce(
    state: &Entity<Hovering>,
    open: bool,
    on_change: &OnHoverChange,
    window: &mut Window,
    cx: &mut App,
) {
    let group = state.read(cx).group.clone();
    if let Some(group) = group {
        let at = now(cx);
        group.update(cx, |group, _| match open {
            true => group.opened(),
            false => group.closed(at),
        });
    }
    state.update(cx, |_, cx| cx.notify());
    on_change(&open, window, cx);
}

pub fn hover_enter(
    state: &Entity<Hovering>,
    on_change: &OnHoverChange,
    window: &mut Window,
    cx: &mut App,
) {
    let at = now(cx);
    let warm = (state.read(cx).group.as_ref()).is_some_and(|group| group.read(cx).warm(at));
    match state.update(cx, |hovering, _| hovering.enter_at(at, warm)) {
        Some(Next::Open) => announce(state, true, on_change, window, cx),
        Some(Next::Wait(delay)) => {
            let (weak, on_change) = (state.downgrade(), on_change.clone());
            let executor = cx.background_executor().clone();
            let task = window.spawn(cx, async move |cx| {
                executor.timer(delay).await;
                cx.update(|window, cx| {
                    let Some(state) = weak.upgrade() else {
                        return;
                    };
                    let at = now(cx);
                    if state.update(cx, |hovering, _| hovering.due_at(at)) {
                        announce(&state, true, &on_change, window, cx);
                    }
                })
                .ok();
            });
            state.update(cx, |hovering, _| hovering.timer = Some(task));
        }
        None => {}
    }
}

pub fn hover_close(
    state: &Entity<Hovering>,
    on_change: &OnHoverChange,
    window: &mut Window,
    cx: &mut App,
) {
    let at = now(cx);
    if state.update(cx, |hovering, _| hovering.leave_at(at)) {
        announce(state, false, on_change, window, cx);
    }
}

fn held_open(state: &Entity<Hovering>, cx: &App) -> bool {
    let keep = state.read(cx).keep_open.clone();
    keep.is_some_and(|keep| keep(cx))
}

fn arm_close(
    state: &Entity<Hovering>,
    grace: Duration,
    on_change: &OnHoverChange,
    window: &mut Window,
    cx: &mut App,
) {
    let (weak, on_change) = (state.downgrade(), on_change.clone());
    let executor = cx.background_executor().clone();
    let task = window.spawn(cx, async move |cx| {
        executor.timer(grace).await;
        cx.update(|window, cx| {
            if let Some(state) = weak.upgrade() {
                if held_open(&state, cx) {
                    state.update(cx, |hovering, _| {
                        hovering.closing = None;
                        hovering.timer = None;
                    });
                    return;
                }
                hover_close(&state, &on_change, window, cx);
            }
        })
        .ok();
    });
    state.update(cx, |hovering, _| hovering.timer = Some(task));
}

enum Leave {
    Stay,
    Corridor(Duration),
    Close,
}

pub fn hover_leave(
    state: &Entity<Hovering>,
    on_change: &OnHoverChange,
    window: &mut Window,
    cx: &mut App,
) {
    if held_open(state, cx) {
        state.update(cx, |hovering, _| {
            hovering.closing = None;
            hovering.timer = None;
        });
        return;
    }
    let at = now(cx);
    let apex = window.mouse_position();
    let action = state.update(cx, |hovering, cx| {
        if !hovering.open {
            return Leave::Close;
        }
        if hovering
            .also_inside
            .iter()
            .any(|handle| handle.bounds().is_some_and(|b| b.contains(&apex)))
        {
            hovering.closing = None;
            hovering.timer = None;
            return Leave::Stay;
        }
        let Some((target, grace)) = hovering.corridor.clone() else {
            return Leave::Close;
        };
        let Some(bounds) = target.bounds() else {
            return Leave::Close;
        };
        if bounds.contains(&apex) {
            hovering.closing = None;
            hovering.timer = None;
            return Leave::Stay;
        }
        hovering.timer = None;
        hovering.closing = Some(HoverCorridor::new(apex, bounds, grace, at));
        cx.notify();
        Leave::Corridor(grace)
    });
    match action {
        Leave::Stay => {}
        Leave::Corridor(grace) => arm_close(state, grace, on_change, window, cx),
        Leave::Close => hover_close(state, on_change, window, cx),
    }
}

fn corridor_watch(state: Entity<Hovering>, on_change: OnHoverChange) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            if !state.read(cx).is_closing() {
                return;
            }
            let (state, on_change) = (state.clone(), on_change.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                if held_open(&state, cx) {
                    state.update(cx, |hovering, _| {
                        hovering.closing = None;
                        hovering.timer = None;
                    });
                    return;
                }
                let at = now(cx);
                let verdict =
                    state.update(cx, |hovering, _| hovering.closing_track(event.position, at));
                match verdict {
                    Some(Verdict::Left) => hover_close(&state, &on_change, window, cx),
                    Some(Verdict::Corridor) => {
                        let grace = state.read(cx).corridor.as_ref().map(|(_, grace)| *grace);
                        if let Some(grace) = grace {
                            arm_close(&state, grace, &on_change, window, cx);
                        }
                    }
                    Some(Verdict::Inside) | None => {}
                }
            });
        },
    )
    .absolute()
    .size_0()
}

pub fn hoverable(
    el: Stateful<Div>,
    state: &Entity<Hovering>,
    on_change: OnHoverChange,
) -> Stateful<Div> {
    hoverable_with_ancestors(el, state, on_change, Vec::new())
}

pub fn hoverable_with_ancestors(
    el: Stateful<Div>,
    state: &Entity<Hovering>,
    on_change: OnHoverChange,
    ancestors: Vec<(Entity<Hovering>, OnHoverChange)>,
) -> Stateful<Div> {
    let (hovered, watched) = (state.clone(), state.clone());
    let watch_change = on_change.clone();
    el.child(corridor_watch(watched, watch_change))
        .on_hover(move |inside, window, cx| match inside {
            true => {
                hover_enter(&hovered, &on_change, window, cx);
                for (ancestor, change) in &ancestors {
                    hover_enter(ancestor, change, window, cx);
                }
            }
            false => hover_leave(&hovered, &on_change, window, cx),
        })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{AppContext, Modifiers, Role, TestAppContext, div, point, px};

    use super::*;
    use crate::foundation::a11y::node;
    use crate::test_support::{advance, harness, hover, mark};

    const OPEN: Duration = Duration::from_millis(500);
    const GRACE: Duration = Duration::from_millis(400);

    type Log = Rc<RefCell<Vec<(&'static str, bool)>>>;

    fn logger(log: &Log, name: &'static str) -> OnHoverChange {
        let log = log.clone();
        Rc::new(move |open, _, _| log.borrow_mut().push((name, *open)))
    }

    fn away(cx: &mut gpui::VisualTestContext) {
        cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::none());
        cx.run_until_parked();
    }

    #[test]
    fn the_machine_opens_once_due_and_reports_a_close_only_when_open() {
        let at = Instant::now();
        let mut hovering = Hovering::new(Intent::new(OPEN));
        assert_eq!(hovering.enter_at(at, false), Some(Next::Wait(OPEN)));
        assert!(!hovering.due_at(at + OPEN / 2));
        assert!(hovering.due_at(at + OPEN));
        assert!(hovering.is_open());
        assert_eq!(hovering.enter_at(at + OPEN, false), None, "already open");
        assert!(hovering.leave_at(at + OPEN));
        assert!(
            !hovering.leave_at(at + OPEN),
            "a second leave reports nothing"
        );
        assert_eq!(hovering.enter_at(at + OPEN, true), Some(Next::Open));
    }

    #[gpui::test]
    fn hover_opens_after_the_delay_and_a_short_pass_opens_nothing(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let state = cx.new(|_| Hovering::new(Intent::new(OPEN)));
        let (held, change) = (state.clone(), logger(&log, "tip"));
        let cx = harness(cx, move |_, _| {
            div().p(px(40.)).child(hoverable(
                node("tip", Role::Button).size(px(30.)),
                &held,
                change.clone(),
            ))
        });
        hover(cx, "tip");
        advance(cx, 200);
        away(cx);
        advance(cx, 1000);
        assert!(
            log.borrow().is_empty(),
            "a pass shorter than the delay opens nothing"
        );
        assert!(
            !cx.read(|cx| state.read(cx).has_timer()),
            "leaving dropped the timer"
        );
        hover(cx, "tip");
        assert!(cx.read(|cx| state.read(cx).is_waiting()));
        advance(cx, 499);
        assert!(log.borrow().is_empty());
        advance(cx, 1);
        assert_eq!(*log.borrow(), vec![("tip", true)]);
        away(cx);
        assert_eq!(*log.borrow(), vec![("tip", true), ("tip", false)]);
        assert!(!cx.read(|cx| state.read(cx).has_timer()));
    }

    #[gpui::test]
    fn a_hover_group_opens_the_second_tooltip_instantly_within_grace(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let group = cx.new(|_| HoverGroup::new(OPEN, GRACE));
        let first = cx.new(|_| Hovering::new(Intent::new(OPEN)).group(group.clone()));
        let second = cx.new(|_| Hovering::new(Intent::new(OPEN)).group(group.clone()));
        let (a, b) = (first.clone(), second.clone());
        let (on_a, on_b) = (logger(&log, "a"), logger(&log, "b"));
        let cx = harness(cx, move |_, _| {
            div()
                .p(px(40.))
                .flex()
                .gap(px(40.))
                .child(hoverable(
                    node("a", Role::Button).size(px(30.)),
                    &a,
                    on_a.clone(),
                ))
                .child(hoverable(
                    node("b", Role::Button).size(px(30.)),
                    &b,
                    on_b.clone(),
                ))
        });
        hover(cx, "a");
        advance(cx, 500);
        away(cx);
        advance(cx, 100);
        hover(cx, "b");
        assert_eq!(*log.borrow(), vec![("a", true), ("a", false), ("b", true)]);
        away(cx);
        advance(cx, 401);
        hover(cx, "a");
        assert_eq!(log.borrow().len(), 4, "past grace the group waits again");
        advance(cx, 500);
        assert_eq!(log.borrow().last(), Some(&("a", true)));
        assert!(cx.read(|cx| group.read(cx).is_open()));
    }

    #[gpui::test]
    fn the_corridor_keeps_a_hover_open_on_the_way_to_its_content(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let content = AnchorHandle::default();
        let state = cx.new(|_| {
            Hovering::new(Intent::new(OPEN)).corridor(content.clone(), Duration::from_millis(300))
        });
        let (held, change, target) = (state.clone(), logger(&log, "card"), content.clone());
        let cx = harness(cx, move |_, _| {
            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(60.))
                .child(hoverable(
                    node("trigger", Role::Button).size(px(20.)),
                    &held,
                    change.clone(),
                ))
                .child(hoverable(
                    node("card", Role::Group)
                        .w(px(200.))
                        .h(px(80.))
                        .child(target.track()),
                    &held,
                    change.clone(),
                ))
        });
        hover(cx, "trigger");
        advance(cx, 500);
        assert_eq!(*log.borrow(), vec![("card", true)]);
        let from = mark("trigger").center();
        let card = mark("card").bounds;
        let toward = point(from.x + px(2.), from.y + px(20.));
        cx.simulate_mouse_move(toward, None, Modifiers::none());
        cx.run_until_parked();
        assert!(
            cx.read(|cx| state.read(cx).is_closing()),
            "the corridor holds it open"
        );
        advance(cx, 200);
        cx.simulate_mouse_move(card.center(), None, Modifiers::none());
        cx.run_until_parked();
        advance(cx, 1000);
        assert_eq!(
            *log.borrow(),
            vec![("card", true)],
            "reaching the card kept it open"
        );
        away(cx);
        cx.simulate_mouse_move(point(px(600.), px(10.)), None, Modifiers::none());
        cx.run_until_parked();
        advance(cx, 1000);
        assert_eq!(log.borrow().last(), Some(&("card", false)));
        assert!(!cx.read(|cx| state.read(cx).has_timer()));
    }

    #[gpui::test]
    fn the_corridor_closes_when_its_grace_runs_out(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let content = AnchorHandle::default();
        let state = cx.new(|_| {
            Hovering::new(Intent::new(OPEN)).corridor(content.clone(), Duration::from_millis(300))
        });
        let (held, change, target) = (state.clone(), logger(&log, "card"), content.clone());
        let cx = harness(cx, move |_, _| {
            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(60.))
                .child(hoverable(
                    node("trigger", Role::Button).size(px(20.)),
                    &held,
                    change.clone(),
                ))
                .child(
                    node("card", Role::Group)
                        .w(px(200.))
                        .h(px(80.))
                        .child(target.track()),
                )
        });
        hover(cx, "trigger");
        advance(cx, 500);
        let from = mark("trigger").center();
        cx.simulate_mouse_move(point(from.x, from.y + px(20.)), None, Modifiers::none());
        cx.run_until_parked();
        advance(cx, 299);
        assert_eq!(log.borrow().len(), 1);
        advance(cx, 1);
        assert_eq!(*log.borrow(), vec![("card", true), ("card", false)]);
    }

    #[gpui::test]
    fn stepping_straight_into_the_corridor_target_keeps_hover_open(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let content = AnchorHandle::default();
        let state = cx.new(|_| {
            Hovering::new(Intent::new(OPEN)).corridor(content.clone(), Duration::from_millis(300))
        });
        let (held, change, target) = (state.clone(), logger(&log, "card"), content.clone());
        let cx = harness(cx, move |_, _| {
            div()
                .p(px(20.))
                .flex()
                .gap(px(2.))
                .child(hoverable(
                    node("trigger", Role::Button).size(px(30.)),
                    &held,
                    change.clone(),
                ))
                .child(hoverable(
                    node("card", Role::Group)
                        .w(px(120.))
                        .h(px(60.))
                        .child(target.track()),
                    &held,
                    change.clone(),
                ))
        });
        hover(cx, "trigger");
        advance(cx, 500);
        assert_eq!(*log.borrow(), vec![("card", true)]);
        hover(cx, "card");
        advance(cx, 1000);
        assert_eq!(*log.borrow(), vec![("card", true)]);
    }
}
