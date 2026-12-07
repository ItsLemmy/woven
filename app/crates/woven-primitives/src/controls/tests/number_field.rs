use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Entity, IntoElement, Modifiers, MouseButton, ParentElement, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::{foreground, last, log, nothing_focused, record, seen, tab};
use crate::controls::NumberField;
use crate::test_support::{advance, harness, keys, mark, type_text};
use crate::text::TextInput;

#[cfg(target_os = "macos")]
const SELECT_ALL: &str = "cmd-a";
#[cfg(not(target_os = "macos"))]
const SELECT_ALL: &str = "ctrl-a";

fn with_input<E: IntoElement>(
    cx: &mut TestAppContext,
    build: impl Fn(&Entity<TextInput>, &mut Window) -> E + 'static,
) -> (Entity<TextInput>, &mut VisualTestContext) {
    let slot: Rc<RefCell<Option<Entity<TextInput>>>> = Rc::default();
    let seen = slot.clone();
    let cx = harness(cx, move |window, cx| {
        let input = window.use_keyed_state("hoisted", cx, TextInput::new);
        seen.replace(Some(input.clone()));
        div().w(px(200.)).p(px(10.)).child(build(&input, window))
    });
    let input = slot.borrow().clone().expect("the field rendered");
    foreground(cx);
    (input, cx)
}

fn text_of(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    cx.read(|cx| input.read(cx).text().to_string())
}

fn blur(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn arrows_and_page_keys_step_a_focused_number_field_within_its_bounds(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .label("Quantity")
            .default_value(5.)
            .min(0.)
            .max(10.)
            .on_change(on_change.clone())
    });
    assert_eq!(mark("qty").label, "SpinButton");
    assert_eq!(text_of(&input, cx), "5");
    tab(cx);
    keys(cx, "up down pageup pagedown shift-up");
    assert_eq!(seen(&changes), [6., 5., 10., 0., 10.]);
    assert_eq!(text_of(&input, cx), "10");
}

#[gpui::test]
fn typed_text_commits_clamped_and_snapped_to_the_step_on_enter_and_on_blur(
    cx: &mut TestAppContext,
) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .max(50.)
            .step(0.5)
            .on_change(on_change.clone())
    });
    tab(cx);
    keys(cx, SELECT_ALL);
    type_text(cx, "99");
    keys(cx, "enter");
    assert_eq!(last(&changes), Some(50.));
    assert_eq!(text_of(&input, cx), "50.0");
    keys(cx, SELECT_ALL);
    type_text(cx, "7.25x");
    assert_eq!(text_of(&input, cx), "7.25", "letters never reach the field");
    blur(cx);
    assert_eq!(last(&changes), Some(7.5));
    assert_eq!(text_of(&input, cx), "7.5");
}

#[gpui::test]
fn holding_a_stepper_repeats_until_release(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (_, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .on_change(on_change.clone())
    });
    let at = mark("qty-increment").center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    assert_eq!(seen(&changes), [1.], "the press steps at once");
    advance(cx, 400);
    advance(cx, 60);
    assert_eq!(seen(&changes), [1., 2., 3.]);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    advance(cx, 1000);
    assert_eq!(seen(&changes).len(), 3);
    let down = mark("qty-decrement").center();
    cx.simulate_mouse_down(down, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(down, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(last(&changes), Some(2.));
}

#[gpui::test]
fn scrubbing_the_label_steps_once_per_two_pixels(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .label("Quantity")
            .scrub(true)
            .on_change(on_change.clone())
    });
    assert_eq!(mark("qty-scrub").label, "Label");
    let from = mark("qty-scrub").center();
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let to = point(from.x + px(21.), from.y);
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let back = point(from.x + px(13.), from.y);
    cx.simulate_mouse_move(back, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(back, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        seen(&changes),
        [10., 7.],
        "eight pixels back from a one pixel rest is three steps"
    );
    assert_eq!(text_of(&input, cx), "7");
}

#[gpui::test]
fn a_controlled_number_field_reports_steps_but_returns_to_its_owners_value(
    cx: &mut TestAppContext,
) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .value(5.)
            .on_change(on_change.clone())
    });
    tab(cx);
    keys(cx, "up");
    assert_eq!(seen(&changes), [6.]);
    blur(cx);
    assert_eq!(text_of(&input, cx), "5");
}

#[gpui::test]
fn a_disabled_number_field_ignores_focus_keys_and_steppers(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (_, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .disabled(true)
            .on_change(on_change.clone())
    });
    tab(cx);
    keys(cx, "up");
    let at = mark("qty-increment").center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(nothing_focused(cx));
    assert!(seen(&changes).is_empty());
}

#[gpui::test]
fn a_custom_format_shows_units_and_steps_still_parse_them(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("size")
            .state(input)
            .default_value(12.)
            .format(|value| format!("{value} px").into())
            .on_change(on_change.clone())
    });
    assert_eq!(text_of(&input, cx), "12 px");
    tab(cx);
    keys(cx, "up");
    assert_eq!(seen(&changes), [13.]);
    assert_eq!(text_of(&input, cx), "13 px");
}
