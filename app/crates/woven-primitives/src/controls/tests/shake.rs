use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    IntoElement, ParentElement, Pixels, Role, SharedString, Styled, TestAppContext,
    VisualTestContext, div, px,
};

use super::foreground;
use crate::controls::{PasswordInput, TextField};
use crate::foundation::a11y::node;
use crate::foundation::motion::SHAKE_DURATION;
use crate::test_support::{advance, mark, mount, redraw};

#[derive(Clone, Default)]
struct Props {
    error: Rc<RefCell<Option<SharedString>>>,
    nonce: Rc<Cell<u64>>,
    on_error: Rc<Cell<bool>>,
}

fn x(id: &str) -> Pixels {
    mark(id).bounds.origin.x
}

fn rerender(view: &gpui::Entity<crate::test_support::Harness>, cx: &mut VisualTestContext) {
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

fn mounted<E: IntoElement>(
    cx: &mut TestAppContext,
    props: Props,
    build: impl Fn(Option<SharedString>, u64, bool) -> E + 'static,
) -> (
    gpui::Entity<crate::test_support::Harness>,
    &mut VisualTestContext,
) {
    let p = props;
    let (view, cx) = mount(cx, move |_, _| {
        div().w(px(280.)).p(px(20.)).child(build(
            p.error.borrow().clone(),
            p.nonce.get(),
            p.on_error.get(),
        ))
    });
    foreground(cx);
    (view, cx)
}

fn drive(
    props: &Props,
    view: &gpui::Entity<crate::test_support::Harness>,
    cx: &mut VisualTestContext,
    at: &str,
) {
    let rest = x(at);
    let renders = cx.read(|cx| view.read(cx).renders().count());
    assert_eq!(x(at), rest, "mounting with an error never shakes");

    *props.error.borrow_mut() = Some("Wrong password".into());
    rerender(view, cx);
    advance(cx, 25);
    redraw(cx);
    assert_ne!(x(at), rest, "25 ms in it is off its rest");
    advance(cx, 200);
    redraw(cx);
    assert_eq!(x(at), rest, "settled");
    assert!(!cx.executor().tick(), "no timer left");
    advance(cx, 60 * 60 * 1000);
    assert!(cx.read(|cx| view.read(cx).renders().count()) > renders);
    assert_eq!(x(at), rest);
    assert!(!cx.executor().tick());

    rerender(view, cx);
    advance(cx, 30);
    redraw(cx);
    assert_eq!(x(at), rest, "the same error again does not shake");
    props.nonce.set(1);
    rerender(view, cx);
    advance(cx, 25);
    redraw(cx);
    assert_ne!(x(at), rest, "a bumped nonce shakes again");
    advance(cx, SHAKE_DURATION.as_millis() as u64 + 20);
    redraw(cx);
    assert_eq!(x(at), rest);

    cx.update(|_, cx| cx.set_reduce_motion(true));
    props.nonce.set(2);
    rerender(view, cx);
    advance(cx, 30);
    redraw(cx);
    assert_eq!(x(at), rest, "reduced motion never moves it");
    assert!(!cx.executor().tick(), "and arms no timer");
}

#[gpui::test]
fn a_password_input_shakes_when_an_error_appears(cx: &mut TestAppContext) {
    let props = Props::default();
    props.on_error.set(true);
    *props.error.borrow_mut() = Some("Wrong password".into());
    let (view, cx) = mounted(cx, props.clone(), |error, nonce, on_error| {
        let field = PasswordInput::new("pw")
            .shake_on_error(on_error)
            .shake_nonce(nonce);
        match error {
            Some(error) => field.error(error),
            None => field,
        }
    });
    *props.error.borrow_mut() = None;
    rerender(&view, cx);
    drive(&props, &view, cx, "pw-toggle");
}

#[gpui::test]
fn a_text_field_shakes_when_an_error_appears(cx: &mut TestAppContext) {
    let props = Props::default();
    props.on_error.set(true);
    *props.error.borrow_mut() = Some("Wrong".into());
    let (view, cx) = mounted(cx, props.clone(), |error, nonce, on_error| {
        let field = TextField::new("tf")
            .shake_on_error(on_error)
            .shake_nonce(nonce)
            .suffix(node("sfx", Role::Image).size(px(10.)));
        match error {
            Some(error) => field.error(error),
            None => field,
        }
    });
    *props.error.borrow_mut() = None;
    rerender(&view, cx);
    drive(&props, &view, cx, "sfx");
}

#[gpui::test]
fn shake_on_error_false_keeps_a_new_error_still(cx: &mut TestAppContext) {
    let props = Props::default();
    let (view, cx) = mounted(cx, props.clone(), |error, nonce, on_error| {
        let field = TextField::new("tf")
            .shake_on_error(on_error)
            .shake_nonce(nonce)
            .suffix(node("sfx", Role::Image).size(px(10.)));
        match error {
            Some(error) => field.error(error),
            None => field,
        }
    });
    let rest = x("sfx");
    *props.error.borrow_mut() = Some("Nope".into());
    rerender(&view, cx);
    advance(cx, 30);
    redraw(cx);
    assert_eq!(x("sfx"), rest);
}

#[gpui::test]
fn a_text_field_and_password_input_are_still_by_default(cx: &mut TestAppContext) {
    let props = Props::default();
    *props.error.borrow_mut() = Some("Nope".into());
    let (view, cx) = mounted(cx, props.clone(), |error, nonce, _| {
        let tf = TextField::new("tf")
            .shake_nonce(nonce)
            .suffix(node("sfx", Role::Image).size(px(10.)));
        let pw = PasswordInput::new("pw").shake_nonce(nonce);
        let (tf, pw) = match error {
            Some(error) => (tf.error(error.clone()), pw.error(error)),
            None => (tf, pw),
        };
        div().child(tf).child(pw)
    });
    let (tf, pw) = (x("sfx"), x("pw-toggle"));
    *props.error.borrow_mut() = Some("Different".into());
    rerender(&view, cx);
    advance(cx, 25);
    redraw(cx);
    assert_eq!((x("sfx"), x("pw-toggle")), (tf, pw));
    assert!(!cx.executor().tick(), "no timer armed");
}
