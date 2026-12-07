use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    IntoElement, Modifiers, ParentElement, Pixels, Point, Styled, TestAppContext,
    VisualTestContext, div, point, px,
};

use super::{foreground, log, seen};
use crate::controls::{Button, Checkbox, IconButton, Switch};
use crate::foundation::styling::Primitive;
use crate::test_support::{harness, mark, press};

fn click_at(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn left_of(id: &str, gap: f32) -> Point<Pixels> {
    let bounds = mark(id).bounds;
    point(bounds.origin.x - px(gap), bounds.center().y)
}

fn padded<E: IntoElement>(el: E) -> impl IntoElement {
    div().p(px(40.)).child(el)
}

fn assert_slop(cx: &mut VisualTestContext, id: &str, fired: &dyn Fn() -> usize) {
    let bounds = mark(id).bounds;
    assert_eq!(bounds.size.width, px(16.));
    assert_eq!(bounds.size.height, px(16.));
    foreground(cx);
    click_at(cx, left_of(id, 12.));
    assert_eq!(fired(), 0, "beyond the slop");
    click_at(cx, left_of(id, 4.));
    assert_eq!(fired(), 1, "inside the slop");
    press(cx, id);
    assert_eq!(fired(), 2, "inside the box fires once, not twice");
    assert_eq!(mark(id).bounds, bounds, "no layout shift");
}

#[gpui::test]
fn an_icon_button_presses_from_its_slop_without_moving(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(0));
    let counted = count.clone();
    let cx = harness(cx, move |_, _| {
        let counted = counted.clone();
        padded(
            IconButton::new("ib")
                .aria_label("Close")
                .unstyled()
                .w(px(16.))
                .h(px(16.))
                .hit_slop(px(8.))
                .on_press(move |_, _, _| counted.set(counted.get() + 1)),
        )
    });
    assert_slop(cx, "ib", &|| count.get());
}

#[gpui::test]
fn a_button_presses_from_its_slop_without_moving(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(0));
    let counted = count.clone();
    let cx = harness(cx, move |_, _| {
        let counted = counted.clone();
        padded(
            Button::new("b")
                .unstyled()
                .w(px(16.))
                .h(px(16.))
                .hit_slop(px(8.))
                .on_press(move |_, _, _| counted.set(counted.get() + 1)),
        )
    });
    assert_slop(cx, "b", &|| count.get());
}

#[gpui::test]
fn a_checkbox_changes_from_its_slop_without_moving(cx: &mut TestAppContext) {
    let changes = log::<gpui::Toggled>();
    let saw = changes.clone();
    let cx = harness(cx, move |_, _| {
        let saw = saw.clone();
        padded(
            Checkbox::new("c")
                .unstyled()
                .w(px(16.))
                .h(px(16.))
                .hit_slop(px(8.))
                .on_change(move |value, _, _| saw.borrow_mut().push(*value)),
        )
    });
    assert_slop(cx, "c", &|| seen(&changes).len());
}

#[gpui::test]
fn a_switch_changes_from_its_slop_without_moving(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let saw = changes.clone();
    let cx = harness(cx, move |_, _| {
        let saw = saw.clone();
        padded(
            Switch::new("s")
                .unstyled()
                .w(px(16.))
                .h(px(16.))
                .hit_slop(px(8.))
                .on_change(move |value, _, _| saw.borrow_mut().push(*value)),
        )
    });
    assert_slop(cx, "s", &|| seen(&changes).len());
}

#[gpui::test]
fn a_disabled_control_has_no_slop(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(0));
    let counted = count.clone();
    let cx = harness(cx, move |_, _| {
        let counted = counted.clone();
        padded(
            IconButton::new("ib")
                .aria_label("Close")
                .disabled(true)
                .unstyled()
                .w(px(16.))
                .h(px(16.))
                .hit_slop(px(8.))
                .on_press(move |_, _, _| counted.set(counted.get() + 1)),
        )
    });
    foreground(cx);
    click_at(cx, left_of("ib", 4.));
    assert_eq!(count.get(), 0);
}
