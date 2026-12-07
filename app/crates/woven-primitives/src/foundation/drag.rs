use std::rc::Rc;

use gpui::{
    App, DispatchPhase, Div, Entity, InteractiveElement, MouseButton, MouseMoveEvent,
    ParentElement, Pixels, Point, Stateful, Styled, Window, canvas, point, px,
};

pub const DRAG_THRESHOLD: Pixels = px(3.);

#[derive(Clone, Debug)]
pub struct DragSession {
    threshold: Pixels,
    origin: Option<Point<Pixels>>,
    last: Option<Point<Pixels>>,
    crossed: bool,
}

impl Default for DragSession {
    fn default() -> Self {
        Self::with_threshold(DRAG_THRESHOLD)
    }
}

impl DragSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_threshold(threshold: Pixels) -> Self {
        Self {
            threshold,
            origin: None,
            last: None,
            crossed: false,
        }
    }

    pub fn threshold(&self) -> Pixels {
        self.threshold
    }

    pub fn start(&mut self, at: Point<Pixels>) {
        self.origin = Some(at);
        self.last = Some(at);
        self.crossed = false;
    }

    pub fn moved(&mut self, at: Point<Pixels>) -> Option<Point<Pixels>> {
        let (origin, last) = (self.origin?, self.last?);
        if !self.crossed {
            let (dx, dy) = ((at.x - origin.x).as_f32(), (at.y - origin.y).as_f32());
            if (dx * dx + dy * dy).sqrt() < self.threshold.as_f32() {
                return None;
            }
            self.crossed = true;
        }
        self.last = Some(at);
        let delta = point(at.x - last.x, at.y - last.y);
        (delta != Point::default()).then_some(delta)
    }

    pub fn end(&mut self) -> bool {
        self.release().unwrap_or(false)
    }

    pub fn release(&mut self) -> Option<bool> {
        self.origin?;
        let dragged = self.crossed;
        self.cancel();
        Some(dragged)
    }

    pub fn cancel(&mut self) {
        self.origin = None;
        self.last = None;
        self.crossed = false;
    }

    pub fn pressed(&self) -> bool {
        self.origin.is_some()
    }

    pub fn active(&self) -> bool {
        self.crossed
    }

    pub fn origin(&self) -> Option<Point<Pixels>> {
        self.origin
    }

    pub fn last(&self) -> Option<Point<Pixels>> {
        self.last
    }

    pub fn delta(&self) -> Option<Point<Pixels>> {
        let (origin, last) = (self.origin?, self.last?);
        Some(point(last.x - origin.x, last.y - origin.y))
    }
}

pub type OnDelta = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;
pub type OnDragEnd = Rc<dyn Fn(bool, &mut Window, &mut App)>;

pub fn scrub(el: Stateful<Div>, session: Entity<DragSession>, on_delta: OnDelta) -> Stateful<Div> {
    scrub_with_end(el, session, on_delta, None)
}

fn release(
    session: &Entity<DragSession>,
    on_end: Option<&OnDragEnd>,
    window: &mut Window,
    cx: &mut App,
) {
    let released = session.update(cx, |session, cx| {
        let released = session.release();
        if released.is_some() {
            cx.notify();
        }
        released
    });
    if let (Some(dragged), Some(on_end)) = (released, on_end) {
        on_end(dragged, window, cx);
    }
}

fn moved(
    session: &Entity<DragSession>,
    at: Point<Pixels>,
    on_delta: &OnDelta,
    window: &mut Window,
    cx: &mut App,
) {
    let delta = session.update(cx, |session, _| session.moved(at));
    if let Some(delta) = delta {
        on_delta(delta, window, cx);
    }
}

pub fn scrub_with_end(
    el: Stateful<Div>,
    session: Entity<DragSession>,
    on_delta: OnDelta,
    on_end: Option<OnDragEnd>,
) -> Stateful<Div> {
    let (down, up, out, watch) = (
        session.clone(),
        session.clone(),
        session.clone(),
        session.clone(),
    );
    let (end_up, end_out, end_watch) = (on_end.clone(), on_end.clone(), on_end);
    let listener = canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            if !watch.read(cx).pressed() {
                return;
            }
            let (session, on_delta, on_end) = (watch.clone(), on_delta.clone(), end_watch.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                if event.pressed_button != Some(MouseButton::Left) {
                    release(&session, on_end.as_ref(), window, cx);
                    return;
                }
                moved(&session, event.position, &on_delta, window, cx);
            });
        },
    )
    .absolute()
    .size_0();
    el.child(listener)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            down.update(cx, |session, cx| {
                session.start(event.position);
                cx.notify();
            });
            window.refresh();
        })
        .on_mouse_up(MouseButton::Left, move |_, window, cx| {
            release(&up, end_up.as_ref(), window, cx)
        })
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
            release(&out, end_out.as_ref(), window, cx)
        })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{AppContext, Modifiers, Role, TestAppContext, div};

    use super::*;
    use crate::foundation::a11y::node;
    use crate::test_support::{harness, mark};

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    #[test]
    fn a_move_inside_the_threshold_is_not_a_drag() {
        let mut session = DragSession::new();
        session.start(at(10., 10.));
        assert!(session.pressed());
        assert_eq!(session.moved(at(11., 11.)), None);
        assert!(!session.active());
        assert!(!session.end(), "a press with no real move ends as a click");
        assert!(!session.pressed());
    }

    #[test]
    fn crossing_the_threshold_reports_the_whole_move_then_increments() {
        let mut session = DragSession::new();
        session.start(at(10., 10.));
        assert_eq!(session.moved(at(14., 10.)), Some(at(4., 0.)));
        assert!(session.active());
        assert_eq!(session.moved(at(15., 12.)), Some(at(1., 2.)));
        assert_eq!(
            session.moved(at(15., 12.)),
            None,
            "a still move reports nothing"
        );
        assert_eq!(session.origin(), Some(at(10., 10.)));
        assert_eq!(session.last(), Some(at(15., 12.)));
        assert_eq!(session.delta(), Some(at(5., 2.)));
        assert!(session.end());
        assert_eq!(session.release(), None, "a released session ends once");
    }

    #[test]
    fn a_custom_threshold_and_cancel_are_honoured() {
        let mut session = DragSession::with_threshold(px(10.));
        assert_eq!(session.threshold(), px(10.));
        assert_eq!(session.moved(at(50., 50.)), None, "no start, no drag");
        session.start(at(0., 0.));
        assert_eq!(session.moved(at(6., 6.)), None);
        assert_eq!(session.moved(at(8., 8.)), Some(at(8., 8.)));
        session.cancel();
        assert!(!session.pressed() && !session.active());
        assert_eq!(session.delta(), None);
    }

    type Log = Rc<RefCell<Vec<String>>>;

    fn mount_pad(
        cx: &mut TestAppContext,
    ) -> (Entity<DragSession>, Log, &mut gpui::VisualTestContext) {
        let session = cx.new(|_| DragSession::new());
        let log: Log = Rc::default();
        let (pad, seen) = (session.clone(), log.clone());
        let cx = harness(cx, move |_, _| {
            let (moves, ends) = (seen.clone(), seen.clone());
            div().p(px(40.)).child(scrub_with_end(
                node("pad", Role::Slider).size(px(40.)),
                pad.clone(),
                Rc::new(move |delta, _, _| {
                    moves.borrow_mut().push(format!(
                        "{:?},{:?}",
                        delta.x.as_f32(),
                        delta.y.as_f32()
                    ))
                }),
                Some(Rc::new(move |dragged, _, _| {
                    ends.borrow_mut().push(format!("end {dragged}"))
                })),
            ))
        });
        (session, log, cx)
    }

    #[gpui::test]
    fn a_scrub_follows_the_pointer_outside_the_pad_until_release(cx: &mut TestAppContext) {
        let (session, log, cx) = mount_pad(cx);
        let start = mark("pad").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(start + at(5., 0.), MouseButton::Left, none);
        cx.simulate_mouse_move(at(300., start.y.as_f32() + 5.), MouseButton::Left, none);
        cx.simulate_mouse_up(at(300., 0.), MouseButton::Left, none);
        cx.run_until_parked();
        let expected_far = 300. - start.x.as_f32() - 5.;
        assert_eq!(
            *log.borrow(),
            vec![
                "5.0,0.0".to_string(),
                format!("{expected_far:?},5.0"),
                "end true".into()
            ]
        );
        assert!(!cx.read(|cx| session.read(cx).pressed()));
    }

    #[gpui::test]
    fn a_release_before_the_next_frame_never_leaves_the_scrub_stuck(cx: &mut TestAppContext) {
        let (session, log, cx) = mount_pad(cx);
        let start = mark("pad").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        cx.simulate_mouse_up(start, MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(*log.borrow(), vec!["end false".to_string()]);
        cx.simulate_mouse_move(start + at(40., 0.), None, none);
        cx.run_until_parked();
        assert_eq!(log.borrow().len(), 1, "no delta after the release");
        assert!(!cx.read(|cx| session.read(cx).pressed()));
    }

    #[gpui::test]
    fn a_move_with_no_button_held_ends_a_scrub_whose_release_was_missed(cx: &mut TestAppContext) {
        let (session, log, cx) = mount_pad(cx);
        let start = mark("pad").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(start + at(10., 0.), MouseButton::Left, none);
        cx.simulate_mouse_move(start + at(20., 0.), None, none);
        cx.run_until_parked();
        assert_eq!(
            *log.borrow(),
            vec!["10.0,0.0".to_string(), "end true".into()]
        );
        assert!(!cx.read(|cx| session.read(cx).pressed()));
    }
}
