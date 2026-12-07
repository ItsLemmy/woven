#![allow(dead_code)]

pub mod windowed;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, Entity, EntityInputHandler, FocusHandle, InteractiveElement,
    IntoElement, KeyUpEvent, Keystroke, Modifiers, ParentElement, Pixels, Point, Render, Role,
    Stateful, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};
use woven_primitives::foundation::a11y::node;
use woven_primitives::foundation::collection::{ItemMeta, Key};
use woven_primitives::foundation::dismiss::Close;
use woven_primitives::foundation::probe::{self, Mark};
use woven_primitives::foundation::window_ui::WindowUi;
use woven_primitives::text::TextInput;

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

    pub fn last(&self) -> Option<T> {
        self.0.borrow().last().cloned()
    }

    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
}

#[derive(Clone, Default)]
pub struct Flag(Rc<Cell<bool>>);

impl Flag {
    pub fn get(&self) -> bool {
        self.0.get()
    }

    pub fn set(&self, on: bool) {
        self.0.set(on);
    }
}

#[derive(Clone, Default)]
pub struct Renders(Rc<Cell<usize>>);

impl Renders {
    pub fn count(&self) -> usize {
        self.0.get()
    }
}

type Draw = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub struct Harness {
    draw: Draw,
    renders: Renders,
}

impl Harness {
    pub fn renders(&self) -> Renders {
        self.renders.clone()
    }
}

impl Render for Harness {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.0.set(self.renders.0.get() + 1);
        div()
            .size_full()
            .children(probe::frame())
            .child((self.draw)(window, cx))
    }
}

pub fn mount<E: IntoElement>(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> (Entity<Harness>, &mut VisualTestContext) {
    probe::enable();
    cx.update(woven_primitives::init);
    let draw: Draw = Rc::new(move |window, cx| render(window, cx).into_any_element());
    let (view, cx) = cx.add_window_view(move |_, _| Harness {
        draw,
        renders: Renders::default(),
    });
    cx.run_until_parked();
    (view, cx)
}

pub fn harness<E: IntoElement>(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> &mut VisualTestContext {
    let cx = mount(cx, render).1;
    activate(cx);
    cx
}

pub fn window_id(cx: &mut VisualTestContext) -> gpui::WindowId {
    cx.update(|window, _| window.window_handle().window_id())
}

pub fn mark(id: &str) -> Mark {
    match probe::find(id) {
        Some(mark) => mark,
        None => {
            let known: Vec<_> = probe::marks().into_iter().map(|mark| mark.id).collect();
            panic!("no probe mark {id:?}; drawn: {known:?}")
        }
    }
}

pub fn shown(id: &str) -> bool {
    probe::find(id).is_some()
}

pub fn label(id: &str) -> String {
    mark(id).label.to_string()
}

pub fn count_with(prefix: &str) -> usize {
    (probe::marks().into_iter())
        .filter(|mark| mark.id.starts_with(prefix))
        .count()
}

pub fn press(cx: &mut VisualTestContext, id: &str) {
    let at = mark(id).center();
    click(cx, at);
}

pub fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

pub fn right_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(gpui::MouseDownEvent {
        button: gpui::MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        button: gpui::MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    cx.run_until_parked();
}

pub fn hover(cx: &mut VisualTestContext, id: &str) {
    let at = mark(id).center();
    move_to(cx, at);
}

pub fn move_to(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
}

pub fn away(cx: &mut VisualTestContext) {
    move_to(cx, point(px(1.), px(1.)));
}

pub fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    cx.run_until_parked();
}

pub fn tap(cx: &mut VisualTestContext, key: &'static str) {
    keys(cx, key);
    let keystroke = match Keystroke::parse(key) {
        Ok(keystroke) => keystroke,
        Err(_) => panic!("invalid keystroke {key:?}"),
    };
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

pub fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    cx.run_until_parked();
}

pub fn advance(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

pub fn activate(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

pub fn tab(cx: &mut VisualTestContext) {
    keys(cx, "tab");
}

pub fn back_tab(cx: &mut VisualTestContext) {
    keys(cx, "shift-tab");
}

pub fn handle(cx: &mut VisualTestContext) -> FocusHandle {
    cx.update(|_, cx| cx.focus_handle().tab_stop(true))
}

pub fn focus(cx: &mut VisualTestContext, handle: &FocusHandle) {
    cx.update(|window, cx| handle.focus(window, cx));
    cx.run_until_parked();
}

pub fn focused_in(cx: &mut VisualTestContext, handle: &FocusHandle) -> bool {
    cx.update(|window, _| handle.is_focused(window))
}

pub fn within(cx: &mut VisualTestContext, handle: &FocusHandle) -> bool {
    cx.update(|window, cx| handle.contains_focused(window, cx))
}

pub fn nothing_focused(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.focused(cx).is_none())
}

pub fn layers(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| WindowUi::of(window, cx).update(cx, |ui, _| ui.layers().len()))
}

pub fn last_close(cx: &mut VisualTestContext) -> Option<Close> {
    cx.update(|window, cx| {
        WindowUi::of(window, cx)
            .read(cx)
            .last_close()
            .map(|(_, close)| close)
    })
}

pub fn composing(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| WindowUi::of(window, cx).read(cx).composing())
}

pub fn compose(cx: &mut VisualTestContext, input: &Entity<TextInput>, text: &str) {
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, text, None, window, cx)
        })
    });
    cx.run_until_parked();
}

pub fn commit(cx: &mut VisualTestContext, input: &Entity<TextInput>, text: &str) {
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_text_in_range(None, text, window, cx)
        })
    });
    cx.run_until_parked();
}

pub fn text_of(cx: &mut VisualTestContext, input: &Entity<TextInput>) -> String {
    cx.read(|cx| input.read(cx).text().to_string())
}

pub fn opener(id: &'static str) -> Stateful<Div> {
    node(id, Role::Button).tab_index(0).w(px(80.)).h(px(24.))
}

pub fn target(id: &'static str) -> Stateful<Div> {
    node(id, Role::Button).tab_index(0).size(px(30.))
}

pub fn key(text: &str) -> Key {
    Key::from(text.to_lowercase().replace(' ', "-"))
}

pub fn items(entries: &[&str]) -> Rc<[ItemMeta]> {
    (entries.iter())
        .map(|entry| ItemMeta::new(key(entry), entry.to_string()))
        .collect()
}

pub struct Slot<T>(Rc<RefCell<Option<T>>>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self(Rc::default())
    }
}

impl<T: Clone> Slot<T> {
    pub fn put(&self, value: T) {
        self.0.replace(Some(value));
    }

    pub fn get(&self) -> T {
        match self.0.borrow().clone() {
            Some(value) => value,
            None => panic!("the slot was never filled"),
        }
    }
}

pub fn rerender(cx: &mut VisualTestContext, view: &Entity<Harness>) {
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}
