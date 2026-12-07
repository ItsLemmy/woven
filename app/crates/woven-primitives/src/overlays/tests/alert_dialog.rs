use std::cell::Cell;
use std::rc::Rc;

use gpui::{ParentElement, Role, StatefulInteractiveElement, Styled, TestAppContext, div, px};

use super::{Log, activate, label, shown, tap, trigger};
use crate::foundation::a11y::node;
use crate::foundation::dismiss::{By, Close, Why};
use crate::overlays::alert_dialog::AlertDialog;
use crate::test_support::{advance, harness, keys, press};

fn alert(confirms: &Log<By>, cancels: &Log<By>, closes: &Log<Close>) -> AlertDialog {
    let (c, x, l) = (confirms.clone(), cancels.clone(), closes.clone());
    AlertDialog::new("alert")
        .trigger(trigger("delete"))
        .title("Delete space?")
        .description("Its tabs close too.")
        .confirm_label("Delete")
        .destructive(true)
        .on_confirm(move |by, _, _| c.push(*by))
        .on_cancel(move |by, _, _| x.push(*by))
        .on_close(move |close, _, _| l.push(*close))
}

#[gpui::test]
fn an_alert_dialog_has_its_role_and_enter_answers_cancel_first(cx: &mut TestAppContext) {
    let (confirms, cancels, closes) = (Log::default(), Log::default(), Log::default());
    let (c, x, l) = (confirms.clone(), cancels.clone(), closes.clone());
    let cx = harness(cx, move |_, _| alert(&c, &x, &l));
    activate(cx);
    press(cx, "delete");
    assert_eq!(label("alert-surface"), "AlertDialog");
    assert!(shown("alert-cancel") && shown("alert-confirm"));
    advance(cx, 1_000);
    tap(cx, "enter");
    assert_eq!(cancels.all(), [By::Keyboard]);
    assert!(confirms.all().is_empty());
    assert_eq!(closes.all(), [Close::new(Why::CloseCommand, By::Keyboard)]);
}

#[gpui::test]
fn a_backdrop_press_does_not_dismiss_an_alert_dialog(cx: &mut TestAppContext) {
    let (confirms, cancels, closes) = (Log::default(), Log::default(), Log::default());
    let clicks = Rc::new(Cell::new(0));
    let (c, x, l, k) = (
        confirms.clone(),
        cancels.clone(),
        closes.clone(),
        clicks.clone(),
    );
    let cx = harness(cx, move |_, _| {
        let k = k.clone();
        div()
            .size_full()
            .child(
                node("page", Role::Button)
                    .size(px(40.))
                    .on_click(move |_, _, _| k.set(k.get() + 1)),
            )
            .child(alert(&c, &x, &l))
    });
    press(cx, "delete");
    advance(cx, 1_000);
    press(cx, "page");
    assert_eq!(clicks.get(), 0);
    assert!(shown("alert-surface"));
    assert!(closes.all().is_empty());
}

#[gpui::test]
fn the_destructive_action_is_held_until_the_dialog_settles(cx: &mut TestAppContext) {
    let (confirms, cancels, closes) = (Log::default(), Log::default(), Log::default());
    let (c, x, l) = (confirms.clone(), cancels.clone(), closes.clone());
    let cx = harness(cx, move |_, _| alert(&c, &x, &l));
    press(cx, "delete");
    press(cx, "alert-confirm");
    assert!(
        confirms.all().is_empty(),
        "a press inside the settle window is held"
    );
    assert!(shown("alert-surface"));
    advance(cx, 499);
    press(cx, "alert-confirm");
    assert!(confirms.all().is_empty());
    advance(cx, 1);
    press(cx, "alert-confirm");
    assert_eq!(confirms.all(), [By::Pointer]);
    assert_eq!(closes.all(), [Close::new(Why::Chosen, By::Pointer)]);
    advance(cx, 1_000);
    assert!(!shown("alert-surface"));
}

#[gpui::test]
fn escape_cancels_an_uncontrolled_alert_dialog(cx: &mut TestAppContext) {
    let (confirms, cancels, closes) = (Log::default(), Log::default(), Log::default());
    let (c, x, l) = (confirms.clone(), cancels.clone(), closes.clone());
    let cx = harness(cx, move |_, _| alert(&c, &x, &l));
    press(cx, "delete");
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("alert-surface"));
    assert_eq!(cancels.all(), [By::Keyboard]);
    assert_eq!(closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
}

#[gpui::test]
fn a_controlled_alert_dialog_stays_open_until_its_owner_closes_it(cx: &mut TestAppContext) {
    let changes: Log<bool> = Log::default();
    let log = changes.clone();
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        AlertDialog::new("alert")
            .open(true)
            .settling(false)
            .title("Discard changes?")
            .on_open_change(move |open, _, _| log.push(*open))
    });
    press(cx, "alert-confirm");
    assert_eq!(changes.all(), [false]);
    advance(cx, 1_000);
    assert!(shown("alert-surface"));
}
