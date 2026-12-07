use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Div, FocusHandle, InteractiveElement, Modifiers, ParentElement, Role, Stateful,
    StatefulInteractiveElement, Styled, TestAppContext, Window, div, point, px,
};

use super::{Log, activate, label, shown, tap, trigger};
use crate::foundation::a11y::node;
use crate::foundation::dismiss::{By, Close, DismissOn, Escape, Why};
use crate::foundation::overlay::OverlayCx;
use crate::foundation::placement::Placement;
use crate::overlays::dropdown_menu::DropdownMenu;
use crate::overlays::menu::MenuItem;
use crate::overlays::popover::Popover;
use crate::test_support::{advance, focused_in, harness, keys, mark, press, redraw};

fn body(_: &OverlayCx, _: &mut Window, _: &mut App) -> Stateful<Div> {
    node("pop-body", Role::Button).tab_index(0).size(px(60.))
}

#[gpui::test]
fn pressing_the_trigger_toggles_the_popover(cx: &mut TestAppContext) {
    let closes: Log<Close> = Log::default();
    let log = closes.clone();
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        div().p(px(100.)).child(
            Popover::new("pop")
                .trigger(trigger("open"))
                .on_close(move |close, _, _| log.push(*close))
                .content(body),
        )
    });
    press(cx, "open");
    assert_eq!(label("pop-surface"), "Dialog");
    assert!(shown("pop-body"));
    press(cx, "open");
    advance(cx, 1_000);
    assert!(!shown("pop-surface"));
    assert_eq!(closes.all(), [Close::new(Why::Toggled, By::Pointer)]);
}

#[gpui::test]
fn enter_opens_the_popover_and_escape_returns_focus_to_the_trigger(cx: &mut TestAppContext) {
    let handle: FocusHandle = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let h = handle.clone();
    let cx = harness(cx, move |_, _| {
        div().p(px(100.)).child(
            Popover::new("pop")
                .trigger(trigger("open").track_focus(&h))
                .content(body),
        )
    });
    activate(cx);
    cx.update(|window, cx| handle.focus(window, cx));
    tap(cx, "enter");
    assert!(shown("pop-surface"));
    assert!(!focused_in(cx, &handle), "focus moved into the popover");
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("pop-surface"));
    assert!(focused_in(cx, &handle));
}

#[gpui::test]
fn a_controlled_popover_follows_its_value_and_reports_outside_presses(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let changes: Log<bool> = Log::default();
    let (o, log) = (open.clone(), changes.clone());
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        div()
            .size_full()
            .child(node("page", Role::Button).size(px(30.)))
            .child(
                div().p(px(200.)).child(
                    Popover::new("pop")
                        .trigger(trigger("open"))
                        .open(o.get())
                        .on_open_change(move |open, _, _| log.push(*open))
                        .content(body),
                ),
            )
    });
    assert!(shown("pop-surface"));
    press(cx, "page");
    assert_eq!(changes.all(), [false]);
    assert!(shown("pop-surface"));
    open.set(false);
    redraw(cx);
    advance(cx, 1_000);
    assert!(!shown("pop-surface"));
}

#[gpui::test]
fn placement_and_offset_put_the_popover_on_the_requested_side(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        div().pt(px(300.)).pl(px(300.)).child(
            Popover::new("pop")
                .trigger(trigger("open"))
                .default_open(true)
                .placement(Placement::TOP)
                .side_offset(px(10.))
                .arrow(true)
                .content(body),
        )
    });
    advance(cx, 1_000);
    let (anchor, surface) = (mark("open").bounds, mark("pop-surface").bounds);
    assert!(surface.bottom() <= anchor.top() - px(10.));
    assert!((surface.center().x - anchor.center().x).abs() <= px(1.));
}

#[gpui::test]
fn a_modal_popover_swallows_presses_behind_it(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let k = clicks.clone();
    let cx = harness(cx, move |_, _| {
        let k = k.clone();
        div()
            .size_full()
            .child(
                node("page", Role::Button)
                    .size(px(30.))
                    .on_click(move |_, _, _| k.set(k.get() + 1)),
            )
            .child(
                div().p(px(200.)).child(
                    Popover::new("pop")
                        .trigger(trigger("open"))
                        .modal(true)
                        .content(body),
                ),
            )
    });
    press(cx, "open");
    press(cx, "page");
    assert_eq!(clicks.get(), 0);
    advance(cx, 1_000);
    assert!(!shown("pop-surface"));
}

#[gpui::test]
fn a_popover_that_is_not_dismissible_ignores_escape_and_outside_presses(cx: &mut TestAppContext) {
    let closes: Log<Close> = Log::default();
    let log = closes.clone();
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        div().p(px(100.)).child(
            Popover::new("pop")
                .trigger(trigger("open"))
                .dismiss_on(DismissOn {
                    escape: Escape::No,
                    press_outside: false,
                    focus_outside: false,
                    window_blur: false,
                })
                .on_close(move |close, _, _| log.push(*close))
                .content(body),
        )
    });
    activate(cx);
    press(cx, "open");
    keys(cx, "escape");
    cx.simulate_click(point(px(5.), px(400.)), Modifiers::none());
    advance(cx, 1_000);
    assert!(shown("pop-surface"));
    press(cx, "open");
    advance(cx, 1_000);
    assert!(!shown("pop-surface"), "the trigger still closes it");
    assert_eq!(closes.all(), [Close::new(Why::Toggled, By::Pointer)]);
}

#[gpui::test]
fn escape_with_a_menu_open_in_the_popover_closes_only_the_menu(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        div().p(px(100.)).child(
            Popover::new("pop")
                .trigger(trigger("open"))
                .content(|_, _, _| {
                    DropdownMenu::new("dd")
                        .trigger(trigger("more"))
                        .menu(|menu, _, _| menu.item(MenuItem::new("reset", "Reset")))
                }),
        )
    });
    activate(cx);
    press(cx, "open");
    press(cx, "more");
    assert!(shown("dd-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
    assert!(shown("pop-surface"));
    press(cx, "more");
    assert!(shown("dd-menu"));
    press(cx, "dd-menu-reset");
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
    assert!(
        shown("pop-surface"),
        "using the menu keeps the popover open"
    );
}
