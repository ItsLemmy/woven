use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, KeyUpEvent, Keystroke, Modifiers, ParentElement,
    Render, Styled, TestAppContext, VisualTestContext, Window, div,
};

use crate::foundation::probe::{self, Mark};

#[derive(Clone, Default)]
pub struct RenderCounter(Rc<Cell<usize>>);

impl RenderCounter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(&self) {
        self.0.set(self.0.get() + 1);
    }

    pub fn count(&self) -> usize {
        self.0.get()
    }

    pub fn reset(&self) {
        self.0.set(0);
    }
}

pub type HarnessRender = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub struct Harness {
    render: HarnessRender,
    renders: RenderCounter,
}

impl Harness {
    pub fn renders(&self) -> &RenderCounter {
        &self.renders
    }

    pub fn set_render(&mut self, render: HarnessRender, cx: &mut Context<Self>) {
        self.render = render;
        cx.notify();
    }
}

impl Render for Harness {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.tick();
        div()
            .size_full()
            .children(probe::frame())
            .child((self.render)(window, cx))
    }
}

pub fn mount<E: IntoElement>(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> (Entity<Harness>, &mut VisualTestContext) {
    probe::enable();
    cx.update(crate::init);
    let render: HarnessRender = Rc::new(move |window, cx| render(window, cx).into_any_element());
    let (view, cx) = cx.add_window_view(move |_, _| Harness {
        render,
        renders: RenderCounter::default(),
    });
    cx.run_until_parked();
    (view, cx)
}

pub fn harness<E: IntoElement>(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> &mut VisualTestContext {
    mount(cx, render).1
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

pub fn press(cx: &mut VisualTestContext, id: &str) {
    press_with(cx, id, Modifiers::none());
}

pub fn press_with(cx: &mut VisualTestContext, id: &str, modifiers: Modifiers) {
    let at = mark(id).center();
    cx.simulate_click(at, modifiers);
    cx.run_until_parked();
}

pub fn hover(cx: &mut VisualTestContext, id: &str) {
    let at = mark(id).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
}

pub fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    cx.run_until_parked();
}

pub fn release(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = match Keystroke::parse(key) {
        Ok(keystroke) => keystroke,
        Err(_) => panic!("invalid keystroke {key:?}"),
    };
    cx.simulate_event(KeyUpEvent { keystroke });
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

pub fn shown(id: &str) -> bool {
    probe::find(id).is_some()
}

pub fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    cx.run_until_parked();
}

pub fn advance(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

pub fn redraw(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

pub fn focused_in(cx: &mut VisualTestContext, handle: &gpui::FocusHandle) -> bool {
    cx.update(|window, _| handle.is_focused(window))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{
        InteractiveElement, ParentElement, Role, StatefulInteractiveElement, Styled,
        TestAppContext, px,
    };

    use super::*;
    use crate::foundation::a11y::node;

    #[gpui::test]
    fn press_clicks_the_center_of_a_probed_node(cx: &mut TestAppContext) {
        let clicks = Rc::new(Cell::new(0));
        let counted = clicks.clone();
        let cx = harness(cx, move |_, _| {
            let counted = counted.clone();
            div().flex().gap(px(10.)).children([
                node("left", Role::Button).size(px(40.)),
                node("right", Role::Button)
                    .size(px(40.))
                    .on_click(move |_, _, _| counted.set(counted.get() + 1)),
            ])
        });
        press(cx, "right");
        press(cx, "right");
        assert_eq!(clicks.get(), 2);
        assert_eq!(mark("right").label, "Button");
        assert!(mark("left").bounds.origin.x < mark("right").bounds.origin.x);
    }

    #[gpui::test]
    #[should_panic(expected = "no probe mark \"missing\"")]
    fn pressing_an_unknown_id_names_what_was_drawn(cx: &mut TestAppContext) {
        let cx = harness(cx, |_, _| node("present", Role::Button).size(px(10.)));
        press(cx, "missing");
    }

    #[gpui::test]
    fn idle_harness_does_not_rerender_when_time_passes(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, |_, _| div().child("idle"));
        let before = cx.read(|cx| view.read(cx).renders().count());
        advance(cx, 60 * 60 * 1000);
        assert_eq!(cx.read(|cx| view.read(cx).renders().count()), before);
        redraw(cx);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(cx.read(|cx| view.read(cx).renders().count()) > before);
    }

    #[gpui::test]
    fn keys_reach_the_focused_element(cx: &mut TestAppContext) {
        let typed = Rc::new(Cell::new(0));
        let seen = typed.clone();
        let handle = cx.update(|cx| cx.focus_handle());
        let tracked = handle.clone();
        let cx = harness(cx, move |_, _| {
            let seen = seen.clone();
            node("field", Role::TextInput)
                .track_focus(&tracked)
                .size(px(20.))
                .on_key_down(move |_, _, _| seen.set(seen.get() + 1))
        });
        cx.update(|window, cx| handle.focus(window, cx));
        assert!(focused_in(cx, &handle));
        keys(cx, "a b");
        assert_eq!(typed.get(), 2);
    }

    #[gpui::test]
    fn tap_presses_and_releases_so_a_keyboard_click_lands(cx: &mut TestAppContext) {
        let clicks = Rc::new(Cell::new(0));
        let counted = clicks.clone();
        let handle = cx.update(|cx| cx.focus_handle());
        let tracked = handle.clone();
        let cx = harness(cx, move |_, _| {
            let counted = counted.clone();
            node("go", Role::Button)
                .track_focus(&tracked)
                .size(px(20.))
                .on_click(move |_, _, _| counted.set(counted.get() + 1))
        });
        activate(cx);
        assert!(cx.update(|window, _| window.is_window_active()));
        cx.update(|window, cx| handle.focus(window, cx));
        tap(cx, "enter");
        tap(cx, "space");
        assert_eq!(clicks.get(), 2);
        assert!(shown("go") && !shown("gone"));
    }
}
