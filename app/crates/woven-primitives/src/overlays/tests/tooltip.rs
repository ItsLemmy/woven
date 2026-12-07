use std::time::Duration;

use gpui::{
    AppContext, FocusHandle, InteractiveElement, ParentElement, Styled, TestAppContext, div, point,
    px,
};

use super::{Log, activate, away, label, move_to, shown, trigger};
use crate::foundation::hover_intent::HoverGroup;
use crate::overlays::tooltip::Tooltip;
use crate::test_support::{advance, focused_in, harness, hover, keys, mark, press};

fn tip(id: &'static str, trigger_id: &'static str) -> Tooltip {
    Tooltip::new(id).trigger(trigger(trigger_id)).text("Reload")
}

#[gpui::test]
fn hovering_the_trigger_opens_the_tooltip_after_its_delay(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        div().p(px(80.)).child(
            tip("tip", "reload")
                .shortcut("cmd-r")
                .detail("Reloads the page"),
        )
    });
    hover(cx, "reload");
    advance(cx, 499);
    assert!(!shown("tip-surface"));
    advance(cx, 1);
    assert_eq!(label("tip-surface"), "Tooltip");
    assert!(shown("tip-shortcut") && shown("tip-detail"));
    away(cx);
    advance(cx, 1_000);
    assert!(!shown("tip-surface"));
}

#[gpui::test]
fn a_sibling_tooltip_opens_instantly_within_the_shared_grace(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        div()
            .p(px(80.))
            .flex()
            .gap(px(40.))
            .child(tip("a", "first"))
            .child(tip("b", "second"))
            .child(tip("c", "third"))
    });
    hover(cx, "first");
    advance(cx, 500);
    assert!(shown("a-surface"));
    hover(cx, "second");
    assert!(
        shown("b-surface"),
        "the group is warm, so the next tip opens at once"
    );
    advance(cx, 200);
    assert!(!shown("a-surface"));
    away(cx);
    advance(cx, 100 + 401);
    hover(cx, "third");
    assert!(!shown("c-surface"), "past the grace the group waits again");
    advance(cx, 500);
    assert!(shown("c-surface"));
}

#[gpui::test]
fn a_provider_sets_its_own_delay_for_its_tooltips(cx: &mut TestAppContext) {
    let group = cx.new(|_| HoverGroup::new(Duration::from_millis(100), Duration::from_millis(50)));
    let g = group.clone();
    let cx = harness(cx, move |_, _| {
        div().p(px(80.)).child(tip("tip", "reload").provider(&g))
    });
    hover(cx, "reload");
    advance(cx, 100);
    assert!(shown("tip-surface"));
}

#[gpui::test]
fn escape_closes_the_tooltip_and_still_reaches_the_page(cx: &mut TestAppContext) {
    let page: FocusHandle = cx.update(|cx| cx.focus_handle());
    let seen: Log<String> = Log::default();
    let (p, log) = (page.clone(), seen.clone());
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        div()
            .size_full()
            .p(px(80.))
            .track_focus(&p)
            .on_key_down(move |event, _, _| log.push(event.keystroke.key.clone()))
            .child(tip("tip", "reload"))
    });
    activate(cx);
    cx.update(|window, cx| page.focus(window, cx));
    hover(cx, "reload");
    advance(cx, 500);
    assert!(shown("tip-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("tip-surface"));
    assert_eq!(seen.all(), ["escape"]);
}

#[gpui::test]
fn keyboard_focus_opens_the_tooltip_and_a_press_closes_it(cx: &mut TestAppContext) {
    let handle: FocusHandle = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let h = handle.clone();
    let cx = harness(cx, move |_, _| {
        div().p(px(80.)).child(
            Tooltip::new("tip")
                .trigger(trigger("reload").track_focus(&h))
                .text("Reload"),
        )
    });
    activate(cx);
    keys(cx, "a");
    cx.update(|window, cx| handle.focus(window, cx));
    advance(cx, 16);
    assert!(focused_in(cx, &handle));
    assert!(
        shown("tip-surface"),
        "keyboard focus opens without the hover delay"
    );
    press(cx, "reload");
    advance(cx, 1_000);
    assert!(!shown("tip-surface"));
}

#[gpui::test]
fn a_disabled_tooltip_never_opens(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        div().p(px(80.)).child(tip("tip", "reload").disabled(true))
    });
    hover(cx, "reload");
    advance(cx, 2_000);
    assert!(!shown("tip-surface"));
}

#[gpui::test]
fn the_pointer_can_move_onto_the_tooltip_without_closing_it(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| div().p(px(80.)).child(tip("tip", "reload")));
    hover(cx, "reload");
    advance(cx, 500);
    let (from, to) = (mark("reload").center(), mark("tip-surface").bounds);
    let goal = point(to.left() + px(10.), to.center().y);
    for step in 1..=8 {
        let t = step as f32 / 8.;
        move_to(
            cx,
            point(
                from.x + (goal.x - from.x) * t,
                from.y + (goal.y - from.y) * t,
            ),
        );
    }
    advance(cx, 1_000);
    assert!(shown("tip-surface"), "the tooltip is hoverable");
    away(cx);
    advance(cx, 1_000);
    assert!(!shown("tip-surface"));
}

#[gpui::test]
fn moving_the_pointer_away_closes_the_tooltip_promptly(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| div().p(px(80.)).child(tip("tip", "reload")));
    hover(cx, "reload");
    advance(cx, 500);
    let from = mark("reload").bounds;
    move_to(cx, point(from.left() - px(4.), from.center().y));
    move_to(cx, point(from.left() - px(60.), from.bottom() + px(60.)));
    advance(cx, 120);
    assert!(!shown("tip-surface"));
}

#[gpui::test]
fn only_one_tooltip_is_open_at_a_time(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        div()
            .p(px(80.))
            .flex()
            .gap(px(40.))
            .child(tip("a", "first"))
            .child(tip("b", "second"))
    });
    hover(cx, "first");
    advance(cx, 500);
    assert!(shown("a-surface"));
    hover(cx, "second");
    advance(cx, 150);
    assert!(shown("b-surface"));
    assert!(
        !shown("a-surface"),
        "opening the next closes the last at once"
    );
}

#[gpui::test]
fn with_close_on_press_off_pressing_the_trigger_keeps_the_tooltip(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        div().p(px(80.)).child(
            Tooltip::new("tip")
                .trigger(trigger("copy"))
                .text("Copy")
                .close_on_press(false),
        )
    });
    hover(cx, "copy");
    advance(cx, 500);
    press(cx, "copy");
    advance(cx, 1_000);
    assert!(shown("tip-surface"));
}
