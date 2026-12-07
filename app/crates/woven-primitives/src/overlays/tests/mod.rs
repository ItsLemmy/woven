mod alert_dialog;
mod context_menu;
mod dialog;
mod dropdown_menu;
mod hover_card;
mod menubar;
mod popover;
mod sheet;
mod toast;
mod tooltip;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Div, InteractiveElement, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, Point, Role, Stateful, Styled, VisualTestContext, point, px,
};

use crate::foundation::a11y::node;
use crate::foundation::probe;
use crate::test_support::keys;

#[derive(Clone)]
pub struct Log<T>(Rc<RefCell<Vec<T>>>);

impl<T> Default for Log<T> {
    fn default() -> Self {
        Self(Rc::default())
    }
}

impl<T: Clone> Log<T> {
    pub fn push(&self, value: T) {
        self.0.borrow_mut().push(value);
    }

    pub fn all(&self) -> Vec<T> {
        self.0.borrow().clone()
    }

    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
}

pub fn trigger(id: &'static str) -> Stateful<Div> {
    node(id, Role::Button).tab_index(0).w(px(80.)).h(px(24.))
}

pub fn shown(id: &str) -> bool {
    probe::find(id).is_some()
}

pub fn label(id: &str) -> String {
    crate::test_support::mark(id).label.to_string()
}

pub fn release(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_event(KeyUpEvent {
        keystroke: match Keystroke::parse(key) {
            Ok(keystroke) => keystroke,
            Err(_) => panic!("invalid keystroke"),
        },
    });
    cx.run_until_parked();
}

pub fn tap(cx: &mut VisualTestContext, key: &'static str) {
    keys(cx, key);
    release(cx, key);
}

pub fn activate(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

pub fn move_to(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
}

pub fn away(cx: &mut VisualTestContext) {
    move_to(cx, point(px(790.), px(590.)));
}

pub fn right_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    cx.run_until_parked();
}
