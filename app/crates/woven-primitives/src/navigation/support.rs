use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, Window};

pub type Render = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub fn render_fn<E: IntoElement>(f: impl Fn(&mut Window, &mut App) -> E + 'static) -> Render {
    Rc::new(move |window, cx| f(window, cx).into_any_element())
}

#[cfg(test)]
pub mod testing {
    use gpui::VisualTestContext;

    pub fn tab(cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            window.activate_window();
            window.focus_next(cx);
        });
        cx.run_until_parked();
    }
}
