use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{ClickEvent, ParentElement, Role, Styled, TestAppContext, div, px};

use super::{activate, foreground, log, nothing_focused, seen, tab};
use crate::controls::{Button, ButtonSnapshot, ButtonVariant, IconButton, Link};
use crate::foundation::a11y::node;
use crate::foundation::dismiss::By;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::press::{TriggerElement, TriggerWiring};
use crate::foundation::settling::Settling;
use crate::foundation::styling::Primitive;
use crate::test_support::{advance, harness, mark, press};

fn by_log() -> (
    super::Log<By>,
    impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + Clone,
) {
    let presses = log();
    let saw = presses.clone();
    (
        presses,
        move |click: &ClickEvent, _: &mut gpui::Window, _: &mut gpui::App| {
            saw.borrow_mut().push(By::of(click))
        },
    )
}

#[gpui::test]
fn clicking_a_button_presses_it_by_pointer(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        Button::new("save").label("Save").on_press(on_press.clone())
    });
    press(cx, "save");
    assert_eq!(seen(&presses), [By::Pointer]);
    assert_eq!(mark("save").label, "Button");
}

#[gpui::test]
fn enter_and_space_press_a_focused_button_by_keyboard(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        Button::new("save").label("Save").on_press(on_press.clone())
    });
    foreground(cx);
    tab(cx);
    activate(cx, "enter");
    activate(cx, "space");
    assert_eq!(seen(&presses), [By::Keyboard, By::Keyboard]);
}

#[gpui::test]
fn a_disabled_button_keeps_its_role_but_takes_no_press_or_focus(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        Button::new("save")
            .label("Save")
            .disabled(true)
            .on_press(on_press.clone())
    });
    foreground(cx);
    press(cx, "save");
    tab(cx);
    activate(cx, "enter");
    assert!(seen(&presses).is_empty());
    assert!(nothing_focused(cx));
    assert_eq!(mark("save").label, "Button");
}

#[gpui::test]
fn a_loading_button_stays_focusable_but_ignores_presses(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        Button::new("save")
            .label("Save")
            .loading(true)
            .on_press(on_press.clone())
    });
    foreground(cx);
    press(cx, "save");
    tab(cx);
    activate(cx, "space");
    assert!(seen(&presses).is_empty());
    assert!(!nothing_focused(cx));
}

#[gpui::test]
fn a_settling_button_admits_presses_only_after_the_guard_settles(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(0));
    let settling = Rc::new(RefCell::new(Settling::default()));
    let (counted, guard) = (count.clone(), settling.clone());
    let cx = harness(cx, move |_, _| {
        let counted = counted.clone();
        Button::new("ok")
            .label("OK")
            .settling(&guard.borrow())
            .on_press(move |_, _, _| counted.set(counted.get() + 1))
    });
    cx.update(|window, cx| {
        settling.borrow_mut().start(cx);
        window.refresh();
    });
    cx.run_until_parked();
    press(cx, "ok");
    assert_eq!(count.get(), 0);
    advance(cx, 500);
    press(cx, "ok");
    assert_eq!(count.get(), 1);
}

#[gpui::test]
fn a_wired_button_runs_its_own_press_then_the_trigger_and_tracks_its_anchor(
    cx: &mut TestAppContext,
) {
    let order = log::<&'static str>();
    let anchor = AnchorHandle::default();
    let (own, trigger, tracked) = (order.clone(), order.clone(), anchor.clone());
    let cx = harness(cx, move |_, _| {
        let (own, trigger) = (own.clone(), trigger.clone());
        div().p(px(20.)).child(
            Button::new("menu")
                .label("Menu")
                .on_press(move |_, _, _| own.borrow_mut().push("own"))
                .wire(
                    TriggerWiring::new(move |_, _, _| trigger.borrow_mut().push("trigger"))
                        .expanded(true)
                        .anchor(tracked.clone()),
                ),
        )
    });
    press(cx, "menu");
    assert_eq!(seen(&order), ["own", "trigger"]);
    assert_eq!(anchor.bounds(), Some(mark("menu").bounds));
}

#[gpui::test]
fn an_unstyled_button_renders_custom_content_from_its_snapshot(cx: &mut TestAppContext) {
    let snaps = log::<ButtonSnapshot>();
    let saw = snaps.clone();
    let cx = harness(cx, move |_, _| {
        let saw = saw.clone();
        Button::new("custom")
            .variant(ButtonVariant::Outline)
            .unstyled()
            .w(px(50.))
            .h(px(20.))
            .render(move |snap, _, _| {
                saw.borrow_mut().push(snap.clone());
                node("custom-body", Role::Image).size(px(10.))
            })
    });
    let snap = snaps.borrow().last().cloned().unwrap();
    assert_eq!(snap.variant, ButtonVariant::Outline);
    assert!(!snap.disabled);
    assert_eq!(mark("custom").bounds.size.width, px(50.));
    assert_eq!(mark("custom-body").label, "Image");
    press(cx, "custom");
}

#[gpui::test]
fn an_icon_button_is_a_square_button_named_by_its_aria_label(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        IconButton::new("close")
            .aria_label("Close")
            .icon(div().child("×"))
            .on_press(on_press.clone())
    });
    let bounds = mark("close").bounds;
    assert_eq!(mark("close").label, "Button");
    assert_eq!(bounds.size.width, bounds.size.height);
    press(cx, "close");
    assert_eq!(seen(&presses), [By::Pointer]);
}

#[gpui::test]
fn an_icon_button_presses_from_the_keyboard(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        IconButton::new("close")
            .aria_label("Close")
            .on_press(on_press.clone())
    });
    foreground(cx);
    tab(cx);
    activate(cx, "space");
    assert_eq!(seen(&presses), [By::Keyboard]);
}

#[gpui::test]
fn a_disabled_or_loading_icon_button_ignores_presses(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        div()
            .flex()
            .child(
                IconButton::new("off")
                    .aria_label("Off")
                    .disabled(true)
                    .on_press(on_press.clone()),
            )
            .child(
                IconButton::new("busy")
                    .aria_label("Busy")
                    .loading(true)
                    .on_press(on_press.clone()),
            )
    });
    press(cx, "off");
    press(cx, "busy");
    assert!(seen(&presses).is_empty());
}

#[gpui::test]
fn a_wired_icon_button_opens_its_trigger(cx: &mut TestAppContext) {
    let opened = Rc::new(Cell::new(0));
    let count = opened.clone();
    let cx = harness(cx, move |_, _| {
        let count = count.clone();
        IconButton::new("more")
            .aria_label("More")
            .wire(TriggerWiring::new(move |_, _, _| {
                count.set(count.get() + 1)
            }))
    });
    press(cx, "more");
    assert_eq!(opened.get(), 1);
}

#[gpui::test]
fn a_link_is_a_link_that_presses_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        Link::new("docs")
            .label("Docs")
            .href("https://example.com")
            .on_press(on_press.clone())
    });
    foreground(cx);
    assert_eq!(mark("docs").label, "Link");
    press(cx, "docs");
    tab(cx);
    activate(cx, "enter");
    assert_eq!(seen(&presses), [By::Pointer, By::Keyboard]);
}

#[gpui::test]
fn a_disabled_link_neither_presses_nor_focuses(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        Link::new("docs")
            .label("Docs")
            .disabled(true)
            .on_press(on_press.clone())
    });
    foreground(cx);
    press(cx, "docs");
    tab(cx);
    assert!(seen(&presses).is_empty());
    assert!(nothing_focused(cx));
}

#[gpui::test]
fn an_underlined_link_reports_it_in_its_snapshot(cx: &mut TestAppContext) {
    let underline = Rc::new(Cell::new(None));
    let saw = underline.clone();
    harness(cx, move |_, _| {
        let saw = saw.clone();
        Link::new("plain")
            .href("https://example.com")
            .underline(true)
            .render(move |snap, _, _| {
                saw.set(Some((snap.underline, snap.href.clone())));
                div().child("Plain")
            })
    });
    assert_eq!(
        underline.take(),
        Some((true, Some("https://example.com".into())))
    );
}

#[gpui::test]
fn an_unstyled_link_renders_custom_content_and_still_presses(cx: &mut TestAppContext) {
    let (presses, on_press) = by_log();
    let cx = harness(cx, move |_, _| {
        Link::new("docs")
            .label("Docs")
            .unstyled()
            .on_press(on_press.clone())
            .render(|_, _, _| node("docs-glyph", Role::Image).size(px(24.)))
    });
    assert_eq!(mark("docs-glyph").label, "Image");
    press(cx, "docs");
    assert_eq!(seen(&presses), [By::Pointer]);
}
