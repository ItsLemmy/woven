use std::time::Duration;

use gpui::{
    FocusHandle, InteractiveElement, ParentElement, Role, Styled, TestAppContext,
    VisualTestContext, div, point, px,
};

use super::{activate, away, label, move_to, shown, trigger};
use crate::foundation::a11y::node;
use crate::overlays::hover_card::HoverCard;
use crate::test_support::{advance, focused_in, harness, hover, keys, mark, press};

fn card() -> HoverCard {
    HoverCard::new("card")
        .trigger(trigger("profile"))
        .open_delay(Duration::from_millis(300))
        .close_delay(Duration::from_millis(300))
        .side_offset(px(40.))
        .content(|_, _, _| node("card-link", Role::Link).w(px(200.)).h(px(80.)))
}

#[gpui::test]
fn hovering_the_trigger_opens_the_card_after_its_open_delay(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| div().p(px(40.)).child(card()));
    hover(cx, "profile");
    advance(cx, 299);
    assert!(!shown("card-surface"));
    advance(cx, 1);
    assert_eq!(label("card-surface"), "Group");
    assert!(shown("card-link"));
}

#[gpui::test]
fn the_corridor_keeps_the_card_open_on_a_diagonal_path_into_it(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| div().p(px(40.)).child(card()));
    hover(cx, "profile");
    advance(cx, 300);
    let (from, target) = (mark("profile").center(), mark("card-surface").bounds);
    move_to(
        cx,
        point(from.x + px(30.), mark("profile").bounds.bottom() + px(10.)),
    );
    advance(cx, 150);
    assert!(
        shown("card-surface"),
        "inside the safe triangle the card stays"
    );
    move_to(cx, target.center());
    advance(cx, 1_000);
    assert!(shown("card-surface"), "reaching the card keeps it open");
}

#[gpui::test]
fn leaving_away_from_the_card_closes_it(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| div().p(px(40.)).child(card()));
    hover(cx, "profile");
    advance(cx, 300);
    let from = mark("profile").bounds;
    move_to(cx, point(from.right() + px(200.), from.top() - px(20.)));
    advance(cx, 100);
    assert!(shown("card-link"), "the close waits for its delay");
    advance(cx, 1_000);
    assert!(!shown("card-link"));
}

#[gpui::test]
fn escape_closes_an_open_card(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| div().p(px(40.)).child(card()));
    hover(cx, "profile");
    advance(cx, 300);
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("card-surface"));
}

#[gpui::test]
fn a_disabled_hover_card_never_opens(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| div().p(px(40.)).child(card().disabled(true)));
    hover(cx, "profile");
    advance(cx, 2_000);
    assert!(!shown("card-surface"));
}

fn focusable(
    cx: &mut TestAppContext,
    delay: u64,
) -> (&mut VisualTestContext, FocusHandle, FocusHandle) {
    let link: FocusHandle = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let other: FocusHandle = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let (l, o) = (link.clone(), other.clone());
    let cx = harness(cx, move |_, _| {
        div()
            .p(px(40.))
            .child(trigger("before").track_focus(&o))
            .child(
                card()
                    .open_delay(Duration::from_millis(delay))
                    .trigger(trigger("profile").track_focus(&l)),
            )
    });
    activate(cx);
    keys(cx, "a");
    (cx, link, other)
}

#[gpui::test]
fn keyboard_focus_opens_the_card_after_its_delay(cx: &mut TestAppContext) {
    let (cx, link, _) = focusable(cx, 300);
    cx.update(|window, cx| link.focus(window, cx));
    advance(cx, 299);
    assert!(!shown("card-surface"));
    advance(cx, 1);
    assert!(shown("card-surface"));
    assert!(focused_in(cx, &link), "opening leaves focus on the trigger");
}

#[gpui::test]
fn keyboard_focus_keeps_a_card_the_pointer_opened_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let (cx, link, _) = focusable(cx, 300);
    hover(cx, "profile");
    advance(cx, 300);
    assert!(shown("card-surface"));
    keys(cx, "a");
    cx.update(|window, cx| link.focus(window, cx));
    away(cx);
    advance(cx, 2_000);
    assert!(shown("card-surface"));
}

#[gpui::test]
fn focus_leaving_before_the_delay_keeps_the_card_closed(cx: &mut TestAppContext) {
    let (cx, link, other) = focusable(cx, 300);
    cx.update(|window, cx| link.focus(window, cx));
    advance(cx, 100);
    cx.update(|window, cx| other.focus(window, cx));
    advance(cx, 1_000);
    assert!(!shown("card-surface"));
}

#[gpui::test]
fn focus_leaving_the_trigger_closes_a_focus_opened_card(cx: &mut TestAppContext) {
    let (cx, link, other) = focusable(cx, 300);
    cx.update(|window, cx| link.focus(window, cx));
    advance(cx, 300);
    assert!(shown("card-surface"));
    cx.update(|window, cx| other.focus(window, cx));
    advance(cx, 1_000);
    assert!(!shown("card-surface"));
}

#[gpui::test]
fn a_click_that_focuses_the_trigger_does_not_open_the_card_from_focus(cx: &mut TestAppContext) {
    let (cx, _, _) = focusable(cx, 2_000);
    press(cx, "profile");
    advance(cx, 300);
    assert!(!shown("card-surface"));
}

#[gpui::test]
fn escape_closes_a_focus_opened_card_and_leaves_focus_on_the_trigger(cx: &mut TestAppContext) {
    let (cx, link, _) = focusable(cx, 300);
    cx.update(|window, cx| link.focus(window, cx));
    advance(cx, 300);
    assert!(shown("card-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("card-surface"));
    assert!(focused_in(cx, &link));
}
