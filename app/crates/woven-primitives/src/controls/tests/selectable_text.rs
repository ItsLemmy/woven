use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    ClipboardItem, InteractiveElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    ParentElement, Pixels, Point, Styled, TestAppContext, VisualTestContext, div, point, px,
};

use super::{foreground, log, record, seen};
use crate::controls::SelectableText;
use crate::controls::selectable_text::{Copy, bindings};
use crate::test_support::{harness, keys, mark};

#[cfg(target_os = "macos")]
const SELECT_ALL: &str = "cmd-a";
#[cfg(not(target_os = "macos"))]
const SELECT_ALL: &str = "ctrl-a";
#[cfg(target_os = "macos")]
const COPY: &str = "cmd-c";
#[cfg(not(target_os = "macos"))]
const COPY: &str = "ctrl-c";

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

fn top_left(id: &str) -> Point<Pixels> {
    let bounds = mark(id).bounds;
    point(bounds.left() + px(2.), bounds.top() + px(4.))
}

fn bottom_right(id: &str) -> Point<Pixels> {
    let bounds = mark(id).bounds;
    point(bounds.right() - px(2.), bounds.bottom() - px(4.))
}

fn clicks(cx: &mut VisualTestContext, at: Point<Pixels>, count: usize) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count: count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count: count,
    });
    cx.run_until_parked();
}

fn note(cx: &mut TestAppContext) -> (super::Log<gpui::SharedString>, &mut VisualTestContext) {
    let copies = log();
    let on_copy = record(&copies);
    let cx = harness(cx, move |_, _| {
        div().w(px(300.)).p(px(10.)).child(
            SelectableText::new("note")
                .span("Hello world")
                .span("Second line")
                .on_copy(on_copy.clone()),
        )
    });
    foreground(cx);
    (copies, cx)
}

#[gpui::test]
fn select_all_then_copy_writes_every_span_joined_by_newlines(cx: &mut TestAppContext) {
    let (copies, cx) = note(cx);
    assert_eq!(mark("note").label, "Label");
    clicks(cx, top_left("note"), 1);
    keys(cx, SELECT_ALL);
    keys(cx, COPY);
    assert_eq!(clipboard(cx).as_deref(), Some("Hello world\nSecond line"));
    assert_eq!(seen(&copies), ["Hello world\nSecond line"]);
}

#[gpui::test]
fn a_double_click_selects_a_word_and_a_triple_click_its_span(cx: &mut TestAppContext) {
    let (_, cx) = note(cx);
    clicks(cx, top_left("note"), 2);
    keys(cx, COPY);
    assert_eq!(clipboard(cx).as_deref(), Some("Hello"));
    clicks(cx, top_left("note"), 3);
    keys(cx, COPY);
    assert_eq!(clipboard(cx).as_deref(), Some("Hello world"));
}

#[gpui::test]
fn dragging_from_one_span_into_the_next_selects_across_them(cx: &mut TestAppContext) {
    let (_, cx) = note(cx);
    let (from, to) = (top_left("note"), bottom_right("note"));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    keys(cx, COPY);
    assert_eq!(clipboard(cx).as_deref(), Some("Hello world\nSecond line"));
}

#[gpui::test]
fn copy_with_nothing_selected_propagates_and_an_outside_press_clears(cx: &mut TestAppContext) {
    let outside = Rc::new(Cell::new(0));
    let count = outside.clone();
    let cx = harness(cx, move |_, _| {
        let count = count.clone();
        div()
            .size_full()
            .on_action(move |_: &Copy, _, _| count.set(count.get() + 1))
            .child(
                div()
                    .w(px(300.))
                    .child(SelectableText::new("note").text("Plain words")),
            )
    });
    foreground(cx);
    cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    clicks(cx, top_left("note"), 1);
    keys(cx, COPY);
    assert_eq!(outside.get(), 1, "an empty selection lets copy through");
    assert_eq!(clipboard(cx).as_deref(), Some("before"));
    keys(cx, SELECT_ALL);
    clicks(cx, point(px(150.), px(300.)), 1);
    keys(cx, COPY);
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("before"),
        "the outside press cleared it"
    );
}

#[gpui::test]
fn controls_init_binds_the_selectable_keys_once(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let once = cx.update(|cx| cx.key_bindings().borrow().bindings().count());
    cx.update(crate::controls::init);
    let twice = cx.update(|cx| cx.key_bindings().borrow().bindings().count());
    assert_eq!(once, twice);
    assert_eq!(bindings().len(), 2);
}
