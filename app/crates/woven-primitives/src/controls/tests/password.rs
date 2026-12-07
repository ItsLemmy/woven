use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    ClipboardItem, Entity, EntityInputHandler, IntoElement, Modifiers, MouseButton, ParentElement,
    SharedString, Styled, TestAppContext, VisualTestContext, Window, div, px,
};

use super::{activate, foreground, log, nothing_focused, record, seen, tab};
use crate::controls::{PasswordInput, Reveal};
use crate::foundation::a11y::node;
use crate::test_support::{harness, mark, press, type_text};
use crate::text::TextInput;
use crate::text::keys::{Copy, SelectAll};

fn with_input<E: IntoElement>(
    cx: &mut TestAppContext,
    build: impl Fn(&Entity<TextInput>, &mut Window) -> E + 'static,
) -> (Entity<TextInput>, &mut VisualTestContext) {
    let slot: Rc<RefCell<Option<Entity<TextInput>>>> = Rc::default();
    let seen = slot.clone();
    let cx = harness(cx, move |window, cx| {
        let input = window.use_keyed_state("hoisted", cx, TextInput::new);
        seen.replace(Some(input.clone()));
        div()
            .w(px(280.))
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(build(&input, window))
            .child(node("outside", gpui::Role::Group).size(px(40.)))
    });
    let input = slot.borrow().clone().expect("the field rendered");
    foreground(cx);
    (input, cx)
}

fn mask_of(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> Option<char> {
    cx.read(|cx| input.read(cx).mask())
}

fn is_focused(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| input.read(cx).is_focused(window))
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

fn down(cx: &mut VisualTestContext, id: &str) {
    cx.simulate_mouse_down(mark(id).center(), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn up(cx: &mut VisualTestContext, id: &str) {
    cx.simulate_mouse_up(mark(id).center(), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_password_input_starts_masked_with_a_show_toggle(cx: &mut TestAppContext) {
    let (input, cx) = with_input(cx, |input, _| {
        PasswordInput::new("pw").state(input).label("Password")
    });
    assert_eq!(mark("pw").label, "PasswordInput");
    assert_eq!(mark("pw-toggle").label, "Button");
    assert_eq!(mask_of(&input, cx), Some('•'));
    press(cx, "pw");
    type_text(cx, "hunter2");
    assert_eq!(
        cx.read(|cx| input.read(cx).display().to_string()),
        "•••••••"
    );
}

#[gpui::test]
fn copy_is_blocked_while_masked_and_allowed_once_revealed(cx: &mut TestAppContext) {
    let (input, cx) = with_input(cx, |input, _| PasswordInput::new("pw").state(input));
    press(cx, "pw");
    type_text(cx, "hunter2");
    cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    cx.dispatch_action(SelectAll);
    cx.dispatch_action(Copy);
    assert_eq!(clipboard(cx), Some("before".into()));
    press(cx, "pw-toggle");
    assert_eq!(mask_of(&input, cx), None);
    assert_eq!(mark("pw").label, "TextInput");
    assert!(
        is_focused(&input, cx),
        "the toggle leaves focus in the input"
    );
    cx.dispatch_action(SelectAll);
    cx.dispatch_action(Copy);
    assert_eq!(clipboard(cx), Some("hunter2".into()));
}

#[gpui::test]
fn clicking_the_toggle_keeps_the_caret_in_the_input(cx: &mut TestAppContext) {
    let (input, cx) = with_input(cx, |input, _| PasswordInput::new("pw").state(input));
    press(cx, "pw");
    type_text(cx, "abc");
    press(cx, "pw-toggle");
    assert!(is_focused(&input, cx));
    type_text(cx, "d");
    assert_eq!(cx.read(|cx| input.read(cx).text().to_string()), "abcd");
    press(cx, "pw-toggle");
    assert!(is_focused(&input, cx));
    assert_eq!(mask_of(&input, cx), Some('•'));
}

#[gpui::test]
fn space_and_enter_flip_a_focused_toggle(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_reveal = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        PasswordInput::new("pw")
            .state(input)
            .on_reveal_change(on_reveal.clone())
    });
    tab(cx);
    assert!(is_focused(&input, cx));
    tab(cx);
    assert!(!is_focused(&input, cx), "the toggle is its own tab stop");
    activate(cx, "space");
    assert_eq!(mask_of(&input, cx), None);
    activate(cx, "enter");
    assert_eq!(mask_of(&input, cx), Some('•'));
    assert_eq!(seen(&changes), [true, false]);
}

#[gpui::test]
fn hold_reveals_while_pressed_and_masks_on_release(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_reveal = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        PasswordInput::new("pw")
            .state(input)
            .reveal(Reveal::Hold)
            .on_reveal_change(on_reveal.clone())
    });
    press(cx, "pw");
    type_text(cx, "secret");
    down(cx, "pw-toggle");
    assert_eq!(mask_of(&input, cx), None);
    assert!(is_focused(&input, cx));
    up(cx, "pw-toggle");
    assert_eq!(mask_of(&input, cx), Some('•'));
    down(cx, "pw-toggle");
    assert_eq!(mask_of(&input, cx), None);
    up(cx, "outside");
    assert_eq!(mask_of(&input, cx), Some('•'), "release outside re-masks");
    assert_eq!(seen(&changes), [true, false, true, false]);
    assert!(is_focused(&input, cx));
}

#[gpui::test]
fn hold_mode_still_flips_from_the_keyboard(cx: &mut TestAppContext) {
    let (input, cx) = with_input(cx, |input, _| {
        PasswordInput::new("pw").state(input).reveal(Reveal::Hold)
    });
    tab(cx);
    tab(cx);
    activate(cx, "space");
    assert_eq!(mask_of(&input, cx), None);
    activate(cx, "space");
    assert_eq!(mask_of(&input, cx), Some('•'));
}

#[gpui::test]
fn the_toggle_waits_while_an_ime_is_composing(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_reveal = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        PasswordInput::new("pw")
            .state(input)
            .on_reveal_change(on_reveal.clone())
    });
    press(cx, "pw");
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "か", None, window, cx)
        })
    });
    cx.run_until_parked();
    assert!(cx.read(|cx| input.read(cx).composing()));
    press(cx, "pw-toggle");
    down(cx, "pw-toggle");
    up(cx, "pw-toggle");
    assert_eq!(mask_of(&input, cx), Some('•'));
    assert!(seen(&changes).is_empty());
}

#[gpui::test]
fn a_controlled_input_reports_but_shows_its_owners_reveal(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_reveal = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        PasswordInput::new("pw")
            .state(input)
            .revealed(false)
            .on_reveal_change(on_reveal.clone())
    });
    press(cx, "pw-toggle");
    press(cx, "pw-toggle");
    assert_eq!(seen(&changes), [true, true]);
    assert_eq!(mask_of(&input, cx), Some('•'));
}

#[gpui::test]
fn an_uncontrolled_input_can_start_revealed_with_a_custom_mask(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(None));
    let saw = shown.clone();
    let (input, cx) = with_input(cx, move |input, _| {
        let saw = saw.clone();
        PasswordInput::new("pw")
            .state(input)
            .mask('*')
            .default_revealed(true)
            .render_toggle(move |snap, _, _| {
                saw.set(Some(snap.revealed));
                div().child("eye")
            })
    });
    assert_eq!(mask_of(&input, cx), None);
    assert_eq!(shown.get(), Some(true));
    press(cx, "pw-toggle");
    assert_eq!(mask_of(&input, cx), Some('*'));
    assert_eq!(shown.get(), Some(false));
}

#[gpui::test]
fn a_disabled_input_takes_no_focus_and_never_reveals(cx: &mut TestAppContext) {
    let changes = log::<SharedString>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        PasswordInput::new("pw")
            .state(input)
            .disabled(true)
            .on_change(on_change.clone())
    });
    tab(cx);
    press(cx, "pw");
    press(cx, "pw-toggle");
    type_text(cx, "no");
    assert!(nothing_focused(cx));
    assert!(seen(&changes).is_empty());
    assert_eq!(mask_of(&input, cx), Some('•'));
}

#[gpui::test]
fn a_read_only_input_refuses_typing_but_still_reveals(cx: &mut TestAppContext) {
    let (input, cx) = with_input(cx, |input, _| {
        PasswordInput::new("pw").state(input).read_only(true)
    });
    cx.update(|window, cx| {
        input.update(cx, |input, cx| input.set_text("kept", window, cx));
    });
    press(cx, "pw");
    type_text(cx, "x");
    assert_eq!(cx.read(|cx| input.read(cx).text().to_string()), "kept");
    press(cx, "pw-toggle");
    assert_eq!(mask_of(&input, cx), None);
}

#[gpui::test]
fn enter_submits_and_max_len_caps_the_secret(cx: &mut TestAppContext) {
    let submits = log::<SharedString>();
    let on_submit = record(&submits);
    let (_, cx) = with_input(cx, move |input, _| {
        PasswordInput::new("pw")
            .state(input)
            .max_len(4)
            .on_submit(on_submit.clone())
    });
    press(cx, "pw");
    type_text(cx, "abcdef");
    crate::test_support::keys(cx, "enter");
    assert_eq!(seen(&submits), ["abcd"]);
}
