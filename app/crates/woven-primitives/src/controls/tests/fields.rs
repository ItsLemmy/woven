use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    Entity, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{activate, foreground, last, log, nothing_focused, record, seen, tab};
use crate::controls::{Button, Field, FieldProps, SearchField, TextField};
use crate::test_support::{harness, keys, mark, press, type_text};
use crate::text::keys::Cancel;
use crate::text::{TextInput, TextMode};

fn with_input<E: IntoElement>(
    cx: &mut TestAppContext,
    build: impl Fn(&Entity<TextInput>, &mut Window) -> E + 'static,
) -> (Entity<TextInput>, &mut VisualTestContext) {
    let slot: Rc<RefCell<Option<Entity<TextInput>>>> = Rc::default();
    let seen = slot.clone();
    let cx = harness(cx, move |window, cx| {
        let input = window.use_keyed_state("hoisted", cx, TextInput::new);
        seen.replace(Some(input.clone()));
        div().w(px(240.)).p(px(10.)).child(build(&input, window))
    });
    let input = slot.borrow().clone().expect("the field rendered");
    foreground(cx);
    (input, cx)
}

fn text_of(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    cx.read(|cx| input.read(cx).text().to_string())
}

fn is_focused(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| input.read(cx).is_focused(window))
}

#[gpui::test]
fn a_field_names_its_control_with_its_label_requirement_and_error(cx: &mut TestAppContext) {
    let props = Rc::new(RefCell::new(None));
    let saw = props.clone();
    harness(cx, move |_, _| {
        let saw = saw.clone();
        Field::new("email")
            .label("Email")
            .description("We never share it")
            .required(true)
            .error("Enter an address")
            .control(move |props: &FieldProps, _, _| {
                saw.replace(Some(props.clone()));
                div().size(px(20.))
            })
    });
    let props = props.borrow().clone().unwrap();
    assert_eq!(props.aria_label(), Some("Email, required".into()));
    assert_eq!(
        props.aria_description(),
        Some("Enter an address. We never share it".into())
    );
    assert!(props.shows_error());
    assert_eq!(mark("email").label, "Group");
}

#[gpui::test]
fn a_valid_field_describes_its_control_without_the_error(cx: &mut TestAppContext) {
    let props = FieldProps {
        label: Some("Name".into()),
        description: Some("As on your card".into()),
        error: Some("Too short".into()),
        invalid: false,
        ..FieldProps::default()
    };
    assert_eq!(props.aria_description(), Some("As on your card".into()));
    assert!(!props.shows_error());
    let shown = Rc::new(Cell::new(None));
    let saw = shown.clone();
    harness(cx, move |_, _| {
        let saw = saw.clone();
        Field::new("name")
            .label("Name")
            .error("Too short")
            .invalid(false)
            .control(move |props, _, _| {
                saw.set(Some(props.shows_error()));
                div().size(px(20.))
            })
    });
    assert_eq!(shown.get(), Some(false));
}

#[gpui::test]
fn a_field_hands_disabled_to_its_control(cx: &mut TestAppContext) {
    let presses = Rc::new(Cell::new(0));
    let count = presses.clone();
    let cx = harness(cx, move |_, _| {
        let count = count.clone();
        Field::new("go")
            .label("Go")
            .disabled(true)
            .control(move |props, _, _| {
                let count = count.clone();
                Button::new("go-button")
                    .label("Go")
                    .disabled(props.disabled)
                    .on_press(move |_, _, _| count.set(count.get() + 1))
            })
    });
    foreground(cx);
    press(cx, "go-button");
    tab(cx);
    assert_eq!(presses.get(), 0);
    assert!(nothing_focused(cx));
}

#[gpui::test]
fn the_keyboard_reaches_a_control_inside_a_field(cx: &mut TestAppContext) {
    let presses = Rc::new(Cell::new(0));
    let count = presses.clone();
    let cx = harness(cx, move |_, _| {
        let count = count.clone();
        Field::new("go").label("Go").control(move |props, _, _| {
            let count = count.clone();
            Button::new("go-button")
                .label(props.label.clone().unwrap_or_default())
                .on_press(move |_, _, _| count.set(count.get() + 1))
        })
    });
    foreground(cx);
    tab(cx);
    activate(cx, "enter");
    assert_eq!(presses.get(), 1);
}

#[gpui::test]
fn typing_into_a_text_field_reports_each_change_and_enter_submits(cx: &mut TestAppContext) {
    let (changes, submits) = (log::<SharedString>(), log::<SharedString>());
    let (on_change, on_submit) = (record(&changes), record(&submits));
    let (input, cx) = with_input(cx, move |input, _| {
        TextField::new("name")
            .state(input)
            .label("Name")
            .placeholder("Ada")
            .on_change(on_change.clone())
            .on_submit(on_submit.clone())
    });
    assert_eq!(mark("name").label, "TextInput");
    tab(cx);
    type_text(cx, "hi");
    keys(cx, "enter");
    assert_eq!(seen(&changes), ["h", "hi"]);
    assert_eq!(seen(&submits), ["hi"]);
    assert_eq!(text_of(&input, cx), "hi");
    assert_eq!(cx.read(|cx| input.read(cx).placeholder().clone()), "Ada");
}

#[gpui::test]
fn clicking_a_text_field_focuses_its_input(cx: &mut TestAppContext) {
    let (input, cx) = with_input(cx, |input, _| {
        TextField::new("name").state(input).label("Name")
    });
    assert!(!is_focused(&input, cx));
    press(cx, "name");
    assert!(is_focused(&input, cx));
}

#[gpui::test]
fn a_keyed_text_field_keeps_its_text_and_a_hoisted_one_is_driven_imperatively(
    cx: &mut TestAppContext,
) {
    let changes = log::<SharedString>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        div()
            .child(
                TextField::new("hoisted-field")
                    .state(input)
                    .on_change(on_change.clone()),
            )
            .child(TextField::new("keyed-field").placeholder("Keyed"))
    });
    cx.update(|window, cx| {
        input.update(cx, |input, cx| input.set_text("abc", window, cx));
    });
    cx.run_until_parked();
    assert_eq!(last(&changes), Some("abc".into()));
    tab(cx);
    tab(cx);
    type_text(cx, "xyz");
    assert_eq!(
        text_of(&input, cx),
        "abc",
        "the keyed field owns its own text"
    );
}

#[gpui::test]
fn a_disabled_text_field_takes_no_focus_or_typing(cx: &mut TestAppContext) {
    let changes = log::<SharedString>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        TextField::new("name")
            .state(input)
            .disabled(true)
            .on_change(on_change.clone())
    });
    tab(cx);
    press(cx, "name");
    type_text(cx, "no");
    assert!(nothing_focused(cx));
    assert!(seen(&changes).is_empty());
    assert!(cx.read(|cx| input.read(cx).disabled()));
}

#[gpui::test]
fn masks_lengths_and_lines_configure_the_input(cx: &mut TestAppContext) {
    let changes = log::<SharedString>();
    let on_change = record(&changes);
    let (input, cx) = with_input(cx, move |input, _| {
        TextField::new("secret")
            .state(input)
            .mask('•')
            .max_len(3)
            .on_change(on_change.clone())
    });
    tab(cx);
    type_text(cx, "pass");
    assert_eq!(last(&changes), Some("pas".into()));
    cx.read(|cx| {
        let input = input.read(cx);
        assert_eq!(input.mask(), Some('•'));
        assert_eq!(input.max_len(), Some(3));
        assert_eq!(input.mode(), TextMode::SingleLine);
    });
}

#[gpui::test]
fn a_multiline_text_field_takes_newlines_instead_of_submitting(cx: &mut TestAppContext) {
    let submits = log::<SharedString>();
    let on_submit = record(&submits);
    let (input, cx) = with_input(cx, move |input, _| {
        TextField::new("notes")
            .state(input)
            .rows(3)
            .on_submit(on_submit.clone())
    });
    tab(cx);
    type_text(cx, "a");
    keys(cx, "enter");
    type_text(cx, "b");
    assert_eq!(text_of(&input, cx), "a\nb");
    assert!(seen(&submits).is_empty());
    assert_eq!(
        cx.read(|cx| input.read(cx).mode()),
        TextMode::MultiLine { rows: Some(3) }
    );
}

fn propagated() -> (
    Rc<Cell<usize>>,
    impl Fn(&Cancel, &mut Window, &mut gpui::App) + Clone,
) {
    let count = Rc::new(Cell::new(0));
    let seen = count.clone();
    (
        count,
        move |_: &Cancel, _: &mut Window, _: &mut gpui::App| seen.set(seen.get() + 1),
    )
}

#[gpui::test]
fn escape_clears_a_non_empty_search_and_propagates_once_it_is_empty(cx: &mut TestAppContext) {
    let (outside, on_cancel) = propagated();
    let cleared = log::<SharedString>();
    let on_clear = record(&cleared);
    let (input, cx) = with_input(cx, move |input, _| {
        div().on_action(on_cancel.clone()).child(
            SearchField::new("find")
                .state(input)
                .placeholder("Find")
                .on_clear(on_clear.clone()),
        )
    });
    assert_eq!(mark("find").label, "SearchInput");
    tab(cx);
    type_text(cx, "cat");
    keys(cx, "escape");
    assert_eq!(text_of(&input, cx), "");
    assert_eq!(outside.get(), 0, "clearing stopped the key");
    assert_eq!(seen(&cleared), ["cat"]);
    keys(cx, "escape");
    assert_eq!(outside.get(), 1, "an empty search lets escape through");
}

#[gpui::test]
fn enter_submits_a_search_and_typing_reports_changes(cx: &mut TestAppContext) {
    let (changes, submits) = (log::<SharedString>(), log::<SharedString>());
    let (on_change, on_submit) = (record(&changes), record(&submits));
    let (_, cx) = with_input(cx, move |input, _| {
        SearchField::new("find")
            .state(input)
            .on_change(on_change.clone())
            .on_submit(on_submit.clone())
    });
    tab(cx);
    type_text(cx, "go");
    keys(cx, "enter");
    assert_eq!(seen(&changes), ["g", "go"]);
    assert_eq!(seen(&submits), ["go"]);
}

#[gpui::test]
fn the_clear_button_appears_with_text_and_empties_the_search(cx: &mut TestAppContext) {
    let cleared = log::<SharedString>();
    let on_clear = record(&cleared);
    let (input, cx) = with_input(cx, move |input, _| {
        SearchField::new("find")
            .state(input)
            .on_clear(on_clear.clone())
    });
    assert!(crate::foundation::probe::find("find-clear").is_none());
    tab(cx);
    type_text(cx, "dog");
    assert_eq!(mark("find-clear").label, "Button");
    press(cx, "find-clear");
    assert_eq!(text_of(&input, cx), "");
    assert_eq!(seen(&cleared), ["dog"]);
    assert!(is_focused(&input, cx), "clearing keeps the search focused");
}

#[gpui::test]
fn a_disabled_search_takes_no_focus(cx: &mut TestAppContext) {
    let (_, cx) = with_input(cx, |input, _| {
        SearchField::new("find").state(input).disabled(true)
    });
    tab(cx);
    press(cx, "find");
    assert!(nothing_focused(cx));
}
