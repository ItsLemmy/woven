use gpui::{ElementId, FontWeight, SharedString, div, prelude::*, px, rgba};
use woven_primitives::controls::Button;
use woven_primitives::prelude::Primitive;

use crate::icon::{Icon, icon};
use crate::tokens::{Theme, size, space, text};

#[cfg(test)]
thread_local! {
    pub(crate) static BUILT: std::cell::RefCell<Vec<String>> = std::cell::RefCell::default();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Plain,
    Quiet,
}

pub(crate) fn keys_only(button: Button) -> Button {
    button.style_root(|el, _, _, _| {
        el.flex()
            .focus_from_keys_only()
            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                window.prevent_default()
            })
    })
}

pub fn button(
    id: impl Into<ElementId>,
    theme: &'static Theme,
    label: impl Into<SharedString>,
    weight: Weight,
) -> Button {
    let label = label.into();
    #[cfg(test)]
    BUILT.with_borrow_mut(|built| built.push(label.to_string()));
    let id = id.into();
    let height = size::BUTTON;
    let (look_id, look_label) = (id.clone(), label.clone());
    let control = crate::skin::button(id, theme.ink, px(height / 2.), move |_| {
        let look = div()
            .relative()
            .children(crate::probe::track_id(&look_id, look_label.clone()))
            .flex_none()
            .h(px(height))
            .px(px(space::BUTTON_PAD))
            .flex()
            .items_center()
            .rounded(px(height / 2.))
            .text_size(px(text::RIBBON))
            .whitespace_nowrap()
            .child(look_label.clone());
        match weight {
            Weight::Plain => look
                .text_color(rgba(theme.ink2))
                .font_weight(FontWeight::MEDIUM)
                .hover(|look| look.bg(rgba(theme.fill))),
            Weight::Quiet => look
                .bg(rgba(theme.fill2))
                .text_color(rgba(theme.ink))
                .font_weight(FontWeight::SEMIBOLD),
        }
    });
    keys_only(control.aria_label(label))
}

pub fn icon_button(
    id: impl Into<ElementId>,
    theme: &'static Theme,
    shape: Icon,
    label: &'static str,
) -> Button {
    #[cfg(test)]
    BUILT.with_borrow_mut(|built| built.push(label.to_string()));
    let id = id.into();
    let side = size::BUTTON - 4.;
    let look_id = id.clone();
    let control = crate::skin::button(id, theme.ink, px(side / 2.), move |_| {
        div()
            .relative()
            .flex_none()
            .size(px(side))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(side / 2.))
            .hover(|look| look.bg(rgba(theme.fill)))
            .child(icon(shape, size::ICON, theme.ink2))
            .children(crate::probe::track_id(&look_id, label))
    });
    keys_only(control.aria_label(label))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui::{
        AnyElement, Context, FocusHandle, Modifiers, Render, Role, TestAppContext,
        VisualTestContext, Window,
    };
    use woven_primitives::test_support::tap;

    use super::*;
    use crate::tokens::LIGHT;

    #[test]
    fn the_ribbon_buttons_fit_the_ribbon() {
        const { assert!(size::BUTTON < size::RIBBON) };
        assert_eq!((size::RIBBON - size::BUTTON) / 2., space::RIBBON_RIGHT);
    }

    type Build = Rc<dyn Fn(Rc<Cell<usize>>) -> AnyElement>;

    struct Host {
        focus: FocusHandle,
        pressed: Rc<Cell<usize>>,
        build: Build,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("host")
                .size_full()
                .track_focus(&self.focus)
                .children(crate::probe::frame())
                .child((self.build)(self.pressed.clone()))
        }
    }

    fn mount(
        cx: &mut TestAppContext,
        build: Build,
    ) -> (gpui::Entity<Host>, Rc<Cell<usize>>, &mut VisualTestContext) {
        crate::probe::enable();
        cx.update(crate::skin::init);
        let pressed = Rc::new(Cell::new(0));
        let count = pressed.clone();
        let (view, cx) = cx.add_window_view(move |_, cx| Host {
            focus: cx.focus_handle(),
            pressed: count,
            build,
        });
        cx.update(|window, cx| {
            window.activate_window();
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
        });
        cx.run_until_parked();
        (view, pressed, cx)
    }

    fn center(id: &str) -> gpui::Point<gpui::Pixels> {
        let Some(mark) = crate::probe::find(id) else {
            panic!("no probe mark {id:?}");
        };
        let (x, y) = mark.center();
        gpui::point(px(x), px(y))
    }

    fn host_focused(view: &gpui::Entity<Host>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| view.read(cx).focus.is_focused(window))
    }

    fn acts_as_a_keys_only_button(id: &str, label: &str, build: Build, cx: &mut TestAppContext) {
        let built = Rc::new(RefCell::new(Vec::new()));
        let log = built.clone();
        let wrapped: Build = Rc::new(move |pressed| {
            BUILT.take();
            let el = build(pressed);
            log.borrow_mut().extend(BUILT.take());
            el
        });
        let (view, pressed, cx) = mount(cx, wrapped);
        assert!(
            built.borrow().iter().any(|each| each == label),
            "{label} never reached BUILT: {:?}",
            built.borrow()
        );
        let mark = crate::probe::find(id).map(|mark| mark.label);
        assert_eq!(mark.as_deref(), Some(label), "probe lost {id}");
        cx.simulate_a11y_activation();
        cx.run_until_parked();
        let tree = cx.a11y_tree().expect("GPUI built a tree");
        assert!(
            (tree.nodes.iter())
                .any(|(_, node)| node.role() == Role::Button && node.label() == Some(label)),
            "no Button called {label}"
        );
        cx.simulate_click(center(id), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(pressed.get(), 1, "a click presses {id}");
        assert!(host_focused(&view, cx), "a click took the keyboard to {id}");
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        assert!(!host_focused(&view, cx), "the keyboard never reached {id}");
        tap(cx, "enter");
        assert_eq!(pressed.get(), 2, "enter presses a focused {id}");
        tap(cx, "space");
        assert_eq!(pressed.get(), 3, "space presses a focused {id}");
    }

    #[gpui::test]
    fn a_ribbon_button_is_a_named_button_that_never_takes_the_keyboard_on_a_click(
        cx: &mut TestAppContext,
    ) {
        let build: Build = Rc::new(|pressed| {
            button("woven-zoom-reset", &LIGHT, "Reset", Weight::Quiet)
                .on_press(move |_, _, _| pressed.set(pressed.get() + 1))
                .into_any_element()
        });
        acts_as_a_keys_only_button("woven-zoom-reset", "Reset", build, cx);
    }

    #[gpui::test]
    fn an_icon_button_is_a_named_button_that_never_takes_the_keyboard_on_a_click(
        cx: &mut TestAppContext,
    ) {
        let build: Build = Rc::new(|pressed| {
            icon_button("woven-now-play", &LIGHT, Icon::Play, "Play")
                .on_press(move |_, _, _| pressed.set(pressed.get() + 1))
                .into_any_element()
        });
        acts_as_a_keys_only_button("woven-now-play", "Play", build, cx);
    }
}
