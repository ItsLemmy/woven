use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    App, Bounds, Div, ElementId, Entity, IntoElement, ParentElement, Pixels, Point, Size, Styled,
    Window, canvas, div, px,
};

use crate::foundation::collection::Key;
use crate::foundation::motion::{SNAPPY, Settle, Spring, now, settle_after, still};
use crate::foundation::probe;

pub const SLIDE_EPSILON: f32 = 0.1;

type Rects = Rc<RefCell<HashMap<Key, Bounds<Pixels>>>>;

pub struct Slide {
    rects: Rects,
    frame: Rc<Cell<Option<Bounds<Pixels>>>>,
    selected: Option<Key>,
    origin: Spring,
    length: Spring,
    cross: (Pixels, Pixels),
    position: (f32, f32),
    settle: Settle,
}

impl Default for Slide {
    fn default() -> Self {
        Self::new()
    }
}

impl Slide {
    pub fn new() -> Self {
        Self {
            rects: Rc::default(),
            frame: Rc::default(),
            selected: None,
            origin: Spring::new(SNAPPY, SLIDE_EPSILON),
            length: Spring::new(SNAPPY, SLIDE_EPSILON),
            cross: (Pixels::ZERO, Pixels::ZERO),
            position: (0., 0.),
            settle: Settle::default(),
        }
    }

    pub fn has_timer(&self) -> bool {
        self.settle.armed()
    }

    pub fn moving(&self) -> bool {
        self.origin.moving() || self.length.moving()
    }

    pub fn measured(&self, key: &Key) -> Option<Bounds<Pixels>> {
        self.relative(key)
    }

    fn relative(&self, key: &Key) -> Option<Bounds<Pixels>> {
        let frame = self.frame.get()?;
        let rect = *self.rects.borrow().get(key)?;
        Some(Bounds {
            origin: rect.origin - frame.origin,
            size: rect.size,
        })
    }

    fn settle(&mut self) -> &mut Settle {
        &mut self.settle
    }

    fn snap(&mut self, to: Option<Bounds<Pixels>>, vertical: bool, now: std::time::Instant) {
        match to {
            Some(to) => {
                let (origin, length, cross) = split(to, vertical);
                self.origin.set(origin, now, true);
                self.length.set(length, now, true);
                self.cross = cross;
            }
            None => {
                self.origin.jump(self.origin.target());
                self.length.jump(self.length.target());
            }
        }
    }

    fn ghost(&self, vertical: bool) -> Bounds<Pixels> {
        let (main, length) = (px(self.position.0), px(self.position.1.max(0.)));
        let (cross, breadth) = self.cross;
        match vertical {
            true => Bounds {
                origin: Point::new(cross, main),
                size: Size::new(breadth, length),
            },
            false => Bounds {
                origin: Point::new(main, cross),
                size: Size::new(length, breadth),
            },
        }
    }
}

fn split(rect: Bounds<Pixels>, vertical: bool) -> (f32, f32, (Pixels, Pixels)) {
    match vertical {
        true => (
            rect.origin.y.as_f32(),
            rect.size.height.as_f32(),
            (rect.origin.x, rect.size.width),
        ),
        false => (
            rect.origin.x.as_f32(),
            rect.size.width.as_f32(),
            (rect.origin.y, rect.size.height),
        ),
    }
}

#[derive(Clone)]
pub struct Sliding {
    id: Option<ElementId>,
    rects: Rects,
    frame: Rc<Cell<Option<Bounds<Pixels>>>>,
    ghost: Option<Bounds<Pixels>>,
}

impl Sliding {
    pub fn item(&self, key: &Key) -> impl IntoElement + use<> {
        let (rects, key) = (self.rects.clone(), key.clone());
        canvas(
            move |bounds, _, _| {
                rects.borrow_mut().insert(key, bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub fn frame(&self) -> impl IntoElement + use<> {
        let frame = self.frame.clone();
        canvas(move |bounds, _, _| frame.set(Some(bounds)), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }

    pub fn ghost(&self) -> Option<Bounds<Pixels>> {
        self.ghost
    }

    pub fn ghost_box(&self) -> Option<Div> {
        let bounds = self.ghost?;
        let mark = (self.id.as_ref()).and_then(|id| probe::track_id(id, "Glide"));
        Some(
            div()
                .absolute()
                .left(bounds.origin.x)
                .top(bounds.origin.y)
                .w(bounds.size.width)
                .h(bounds.size.height)
                .children(mark),
        )
    }

    pub fn named(mut self, id: ElementId) -> Self {
        self.id = Some(id);
        self
    }
}

pub fn slide(
    state: &Entity<Slide>,
    keys: &[Key],
    selected: Option<&Key>,
    vertical: bool,
    window: &mut Window,
    cx: &mut App,
) -> Sliding {
    let at = now(cx);
    let still = still(cx);
    let (wait, ghost) = state.update(cx, |s, _| {
        s.rects.borrow_mut().retain(|key, _| keys.contains(key));
        let changed = s.selected.as_ref() != selected;
        let from = s.selected.as_ref().and_then(|key| s.relative(key));
        let to = selected.and_then(|key| s.relative(key));
        s.selected = selected.cloned();
        let mut wait = None;
        match (changed, from, to) {
            (true, Some(from), Some(to)) if !still => {
                if !s.moving() {
                    s.snap(Some(from), vertical, at);
                }
                let (origin, length, cross) = split(to, vertical);
                let waits = [
                    s.origin.set(origin, at, false),
                    s.length.set(length, at, false),
                ];
                wait = waits.into_iter().flatten().max();
                s.cross = cross;
            }
            (false, _, Some(to)) if s.moving() => {
                let (origin, length, cross) = split(to, vertical);
                if origin != s.origin.target() || length != s.length.target() || cross != s.cross {
                    s.snap(Some(to), vertical, at);
                }
            }
            (_, _, to) if changed || !s.moving() => s.snap(to, vertical, at),
            _ => {}
        }
        s.position = (s.origin.at(at), s.length.at(at));
        let moving = s.moving();
        if !moving {
            s.settle.drop_timer();
        }
        (wait.filter(|_| moving), moving.then(|| s.ghost(vertical)))
    });
    if let Some(wait) = wait {
        settle_after(state, wait, Slide::settle, window, cx);
    }
    if ghost.is_some() {
        window.request_animation_frame();
    }
    let s = state.read(cx);
    Sliding {
        id: None,
        rects: s.rects.clone(),
        frame: s.frame.clone(),
        ghost,
    }
}
