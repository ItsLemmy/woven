use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Div, ElementId, Entity, IntoElement, ParentElement, Pixels, Stateful, Styled,
    Task, Window, canvas, div,
};

use crate::foundation::collection::Key;
use crate::foundation::motion;
use crate::foundation::presence::{Phase, Presence};
use crate::foundation::roving::RovingFocus;
use crate::foundation::styling::part_id;

pub type Render = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub fn render_fn<E: IntoElement>(f: impl Fn(&mut Window, &mut App) -> E + 'static) -> Render {
    Rc::new(move |window, cx| f(window, cx).into_any_element())
}

pub fn item_id(root: &ElementId, part: &'static str, key: &Key) -> ElementId {
    ElementId::NamedChild(Arc::new(part_id(root, part)), key.clone())
}

pub fn now(cx: &App) -> Instant {
    cx.background_executor().now()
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
    let still = motion::still(cx);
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
        progress: motion::eased(motion::SMALL_EASE, t.presence.progress(at)),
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

pub fn rove(
    roving: &Entity<RovingFocus>,
    pick: impl FnOnce(&RovingFocus) -> Option<Key>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Key> {
    roving.update(cx, |r, _| r.sync_focus(window));
    let next = pick(roving.read(cx))?;
    roving.update(cx, |r, cx| {
        r.go(&next, window, cx);
        cx.notify();
    });
    Some(next)
}

pub fn focus_key(roving: &Entity<RovingFocus>, key: &Key, window: &mut Window, cx: &mut App) {
    roving.update(cx, |r, cx| {
        r.go(key, window, cx);
        cx.notify();
    });
}

pub fn focused_key(roving: &Entity<RovingFocus>, window: &mut Window, cx: &mut App) -> Option<Key> {
    roving.update(cx, |r, _| {
        r.sync_focus(window);
        r.focused(window).cloned()
    })
}

#[cfg(test)]
pub mod testing {
    use gpui::{KeyUpEvent, Keystroke, VisualTestContext};

    use crate::test_support::keys;

    pub fn tap(cx: &mut VisualTestContext, key: &'static str) {
        keys(cx, key);
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyUpEvent { keystroke });
        cx.run_until_parked();
    }

    pub fn tab(cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            window.activate_window();
            window.focus_next(cx);
        });
        cx.run_until_parked();
    }

    pub fn activate(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
    }
}
