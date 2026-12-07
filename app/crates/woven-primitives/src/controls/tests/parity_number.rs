use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Entity, IntoElement, Modifiers, MouseButton, ParentElement, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::{foreground, last, log, record, seen, tab};
use crate::controls::NumberField;
use crate::test_support::{advance, harness, keys, mark, release, type_text};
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

fn input_focused(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| input.read(cx).is_focused(window))
}

fn blur(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
}

fn retype(cx: &mut VisualTestContext, text: &str) {
    keys(cx, SELECT_ALL);
    type_text(cx, text);
}

#[gpui::test]
fn typing_a_number_changes_the_value_and_commits_only_when_focus_leaves(cx: &mut TestAppContext) {
    let (changes, commits) = (log::<f64>(), log::<f64>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let (_, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .default_value(1.)
            .min(1.)
            .max(99.)
            .on_change(on_change.clone())
            .on_commit(on_commit.clone())
    });
    tab(cx);
    retype(cx, "42");
    assert_eq!(last(&changes), Some(42.));
    assert!(seen(&commits).is_empty());
    blur(cx);
    assert_eq!(seen(&commits), [42.]);
}

#[gpui::test]
fn a_typed_value_snaps_to_the_step_grid_when_committed(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .step(0.5)
            .on_change(on_change.clone())
    });
    tab(cx);
    retype(cx, "7.3");
    keys(cx, "enter");
    assert_eq!(last(&changes), Some(7.5));
    assert_eq!(text_of(&input, cx), "7.5");
}

#[gpui::test]
fn a_step_from_a_value_off_the_grid_lands_on_the_grid(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (_, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .step(5.)
            .on_change(on_change.clone())
    });
    tab(cx);
    retype(cx, "7");
    keys(cx, "up");
    assert_eq!(last(&changes), Some(10.));
    retype(cx, "7");
    keys(cx, "down");
    assert_eq!(last(&changes), Some(5.));
}

#[gpui::test]
fn home_and_end_go_to_the_minimum_and_the_maximum(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .default_value(5.)
            .min(1.)
            .max(99.)
            .on_change(on_change.clone())
    });
    tab(cx);
    keys(cx, "end");
    assert_eq!(text_of(&input, cx), "99");
    keys(cx, "home");
    assert_eq!(text_of(&input, cx), "1");
    assert_eq!(seen(&changes), [99., 1.]);
}

#[gpui::test]
fn alt_with_an_arrow_steps_by_the_small_step(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("width")
            .state(input)
            .default_value(100.)
            .on_change(on_change.clone())
    });
    tab(cx);
    keys(cx, "alt-up");
    assert_eq!(text_of(&input, cx), "100.1");
    keys(cx, "alt-down");
    assert_eq!(text_of(&input, cx), "100");
    assert_eq!(seen(&changes), [100.1, 100.]);
}

#[gpui::test]
fn a_read_only_number_field_can_be_focused_but_not_changed(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .default_value(1.)
            .min(0.)
            .max(9.)
            .read_only(true)
            .on_change(on_change.clone())
    });
    tab(cx);
    assert!(input_focused(&input, cx));
    keys(cx, "up end");
    let at = mark("qty-increment").center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(seen(&changes).is_empty());
    assert_eq!(text_of(&input, cx), "1");
}

#[gpui::test]
fn holding_a_key_commits_once_when_it_comes_up(cx: &mut TestAppContext) {
    let (changes, commits) = (log::<f64>(), log::<f64>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let (_, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .default_value(1.)
            .on_change(on_change.clone())
            .on_commit(on_commit.clone())
    });
    tab(cx);
    keys(cx, "up up up");
    assert_eq!(seen(&changes), [2., 3., 4.]);
    assert!(seen(&commits).is_empty());
    release(cx, "up");
    assert_eq!(seen(&commits), [4.]);
}

#[gpui::test]
fn a_stepper_press_focuses_the_field_and_commits_on_release(cx: &mut TestAppContext) {
    let (changes, commits) = (log::<f64>(), log::<f64>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .default_value(1.)
            .on_change(on_change.clone())
            .on_commit(on_commit.clone())
    });
    let at = mark("qty-increment").center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(input_focused(&input, cx));
    assert!(seen(&commits).is_empty());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(seen(&changes), [2.]);
    assert_eq!(seen(&commits), [2.]);
}

#[gpui::test]
fn holding_a_stepper_stops_repeating_once_it_reaches_the_bound(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (_, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .default_value(1.)
            .max(3.)
            .on_change(on_change.clone())
    });
    let at = mark("qty-increment").center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    advance(cx, 400);
    assert_eq!(seen(&changes), [2., 3.]);
    advance(cx, 60);
    assert!(
        !cx.executor().tick(),
        "a held stepper at its bound leaves no repeat timer running"
    );
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(seen(&changes), [2., 3.]);
}

#[gpui::test]
fn scrubbing_steps_once_per_two_pixels_and_commits_when_it_ends(cx: &mut TestAppContext) {
    let (changes, commits) = (log::<f64>(), log::<f64>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("width")
            .state(input)
            .label("Width")
            .default_value(100.)
            .scrub(true)
            .on_change(on_change.clone())
            .on_commit(on_commit.clone())
    });
    let from = mark("width-scrub").center();
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let to = point(from.x + px(20.), from.y);
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(seen(&commits).is_empty());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(text_of(&input, cx), "110");
    assert_eq!(seen(&commits), [110.]);
    assert_eq!(last(&changes), Some(110.));
}

#[gpui::test]
fn shift_and_alt_scrub_by_the_large_and_small_steps(cx: &mut TestAppContext) {
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("width")
            .state(input)
            .label("Width")
            .default_value(100.)
            .scrub(true)
    });
    let from = mark("width-scrub").center();
    let shift = Modifiers::shift();
    cx.simulate_mouse_down(from, MouseButton::Left, shift);
    cx.run_until_parked();
    let to = point(from.x + px(4.), from.y);
    cx.simulate_mouse_move(to, MouseButton::Left, shift);
    cx.simulate_mouse_up(to, MouseButton::Left, shift);
    cx.run_until_parked();
    assert_eq!(text_of(&input, cx), "120");
    let alt = Modifiers::alt();
    cx.simulate_mouse_down(from, MouseButton::Left, alt);
    cx.run_until_parked();
    let back = point(from.x - px(10.), from.y);
    cx.simulate_mouse_move(back, MouseButton::Left, alt);
    cx.simulate_mouse_up(back, MouseButton::Left, alt);
    cx.run_until_parked();
    assert_eq!(text_of(&input, cx), "119.5");
}

#[gpui::test]
fn clicking_a_scrub_label_without_moving_focuses_the_field_with_its_text_selected(
    cx: &mut TestAppContext,
) {
    let commits = log::<f64>();
    let on_commit = record(&commits);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("width")
            .state(input)
            .label("Width")
            .default_value(100.)
            .scrub(true)
            .on_commit(on_commit.clone())
    });
    let at = mark("width-scrub").center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(input_focused(&input, cx));
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 0..3);
    assert!(seen(&commits).is_empty());
}

#[gpui::test]
fn full_width_digits_from_an_input_method_commit_as_a_number(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        NumberField::new("qty")
            .state(input)
            .default_value(1.)
            .on_change(on_change.clone())
    });
    tab(cx);
    retype(cx, "１２");
    keys(cx, "enter");
    assert_eq!(text_of(&input, cx), "12");
    assert_eq!(last(&changes), Some(12.));
}

#[gpui::test]
fn a_minus_sign_can_be_typed_only_when_the_minimum_is_negative(cx: &mut TestAppContext) {
    let slot: Rc<RefCell<Vec<Entity<TextInput>>>> = Rc::default();
    let seen = slot.clone();
    let cx = harness(cx, move |window, cx| {
        let unsigned = window.use_keyed_state("unsigned", cx, TextInput::new);
        let signed = window.use_keyed_state("signed", cx, TextInput::new);
        seen.replace(vec![unsigned.clone(), signed.clone()]);
        div()
            .w(px(200.))
            .child(NumberField::new("qty").state(&unsigned).min(0.))
            .child(NumberField::new("delta").state(&signed).min(-10.))
    });
    let inputs = slot.borrow().clone();
    foreground(cx);
    tab(cx);
    retype(cx, "-");
    assert_eq!(
        text_of(&inputs[0], cx),
        "0",
        "the sign never reached the field"
    );
    tab(cx);
    retype(cx, "-");
    assert_eq!(text_of(&inputs[1], cx), "-");
}

#[gpui::test]
fn the_mouse_wheel_steps_a_focused_field_only_when_turned_on(cx: &mut TestAppContext) {
    let changes = log::<f64>();
    let on_change = record(&changes);
    let (_, cx) = with_input(cx, move |input, _| {
        div()
            .child(
                NumberField::new("off")
                    .default_value(1.)
                    .on_change(on_change.clone()),
            )
            .child(
                NumberField::new("qty")
                    .state(input)
                    .default_value(1.)
                    .wheel(true)
                    .on_change(on_change.clone()),
            )
    });
    let wheel = |cx: &mut VisualTestContext, id: &str, dy: f32| {
        let at = mark(id).center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_event(gpui::ScrollEvent {
            position: at,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
            modifiers: Modifiers::none(),
            touch_phase: gpui::TouchPhase::Moved,
            source: Default::default(),
        });
        cx.run_until_parked();
    };
    tab(cx);
    wheel(cx, "off", 100.);
    assert!(seen(&changes).is_empty(), "the wheel is off by default");
    tab(cx);
    wheel(cx, "qty", 100.);
    assert_eq!(seen(&changes), [2.]);
    wheel(cx, "qty", -100.);
    assert_eq!(seen(&changes), [2., 1.]);
}
