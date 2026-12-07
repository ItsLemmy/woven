mod buttons;
mod checkboxes;
mod color;
mod fields;
mod groups;
mod number_field;
mod parity_choices;
mod parity_number;
mod parity_slider;
mod password;
mod press_scale;
mod segmented;
mod selectable_text;
mod shake;
mod sliders;
mod slop;
mod toggles;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{FocusHandle, KeyUpEvent, Keystroke, VisualTestContext};

use crate::test_support::{keys, redraw};

pub type Log<T> = Rc<RefCell<Vec<T>>>;

pub fn log<T>() -> Log<T> {
    Rc::default()
}

pub fn record<T: Clone + 'static>(
    log: &Log<T>,
) -> impl Fn(&T, &mut gpui::Window, &mut gpui::App) + Clone + 'static {
    let log = log.clone();
    move |value, _, _| log.borrow_mut().push(value.clone())
}

pub fn seen<T: Clone>(log: &Log<T>) -> Vec<T> {
    log.borrow().clone()
}

pub fn last<T: Clone>(log: &Log<T>) -> Option<T> {
    log.borrow().last().cloned()
}

pub fn foreground(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

pub fn tab(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    redraw(cx);
}

pub fn activate(cx: &mut VisualTestContext, key: &'static str) {
    keys(cx, key);
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

pub fn focused(cx: &mut VisualTestContext) -> Option<FocusHandle> {
    cx.update(|window, cx| window.focused(cx))
}

pub fn nothing_focused(cx: &mut VisualTestContext) -> bool {
    focused(cx).is_none()
}

#[gpui::test]
fn an_idle_page_of_controls_never_renders_again(cx: &mut gpui::TestAppContext) {
    use gpui::{ParentElement, Styled, div, px};

    use crate::controls::{
        Button, Channel, Checkbox, ColorPicker, NumberField, PasswordInput, RadioGroup,
        SearchField, SelectableText, Slider, Swatch, Switch, TextField, ToggleGroup,
    };
    use crate::test_support::{advance, mount};

    let (view, cx) = mount(cx, |_, _| {
        div()
            .w(px(320.))
            .flex()
            .flex_col()
            .child(Button::new("b").label("Save"))
            .child(Checkbox::new("c").label("Check"))
            .child(Switch::new("s").label("Switch"))
            .child(ToggleGroup::new("t").item("a", "A").item("b", "B"))
            .child(RadioGroup::new("r").item("a", "A").item("b", "B"))
            .child(Slider::new("sl").default_value(40.))
            .child(NumberField::new("n").label("N").scrub(true))
            .child(TextField::new("tf").label("Name"))
            .child(SearchField::new("sf"))
            .child(SelectableText::new("st").text("Idle"))
            .child(PasswordInput::new("pw").label("Password"))
            .child(
                ColorPicker::new("cp")
                    .swatches(std::rc::Rc::from(vec![Swatch::new(
                        "red",
                        gpui::hsla(0., 1., 0.5, 1.),
                        "Red",
                    )]))
                    .hex(true)
                    .channels(&[Channel::Hue, Channel::Lightness]),
            )
    });
    foreground(cx);
    let before = cx.read(|cx| view.read(cx).renders().count());
    advance(cx, 60 * 1000);
    assert_eq!(cx.read(|cx| view.read(cx).renders().count()), before);
    assert!(!cx.executor().tick(), "no task was left running");
}
