use gpui::{
    IntoElement, Modifiers, MouseButton, ParentElement, Styled, TestAppContext, VisualTestContext,
    div, px,
};

use crate::controls::{Button, IconButton, Toggle};
use crate::foundation::motion::{PRESS_SCALE, scaled};
use crate::test_support::{advance, mark, mount, redraw};

fn applied(cx: &mut VisualTestContext) -> f32 {
    redraw(cx);
    crate::foundation::motion::APPLIED.with(|applied| applied.get())
}

fn down(cx: &mut VisualTestContext, id: &str) {
    cx.simulate_mouse_down(mark(id).center(), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn up(cx: &mut VisualTestContext, id: &str) {
    cx.simulate_mouse_up(mark(id).center(), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn hour_idle(cx: &mut VisualTestContext, view: &gpui::Entity<crate::test_support::Harness>) {
    advance(cx, 5_000);
    let renders = cx.read(|cx| view.read(cx).renders().clone());
    let before = renders.count();
    advance(cx, 60 * 60 * 1_000);
    assert_eq!(renders.count(), before);
}

#[gpui::test]
fn an_unpressed_button_paints_at_rest_without_timers(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div()
            .p(px(20.))
            .child(Button::new("go").label("Go").press_scale(PRESS_SCALE))
    });
    assert_eq!(applied(cx), 1.);
    hour_idle(cx, &view);
    assert_eq!(applied(cx), 1.);
}

#[gpui::test]
fn controls_are_press_neutral_by_default_and_arm_no_timers(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div()
            .p(px(20.))
            .child(Button::new("go").label("Go"))
            .child(
                IconButton::new("icon")
                    .aria_label("Icon")
                    .icon(div().size(px(8.))),
            )
            .child(Toggle::new("tog").aria_label("Tog").label("T"))
    });
    for id in ["go", "icon", "tog"] {
        down(cx, id);
        advance(cx, 30);
        assert_eq!(applied(cx), 1., "{id}");
        assert!(!cx.executor().tick(), "{id} armed a timer");
        advance(cx, 600);
        assert_eq!(applied(cx), 1., "{id}");
        hour_idle(cx, &view);
        up(cx, id);
        assert_eq!(applied(cx), 1., "{id}");
        assert!(!cx.executor().tick(), "{id} armed a timer");
    }
}

#[gpui::test]
fn holding_a_button_glides_to_the_press_scale_and_back(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div()
            .p(px(20.))
            .child(Button::new("go").label("Go").press_scale(PRESS_SCALE))
    });
    down(cx, "go");
    advance(cx, 30);
    let early = applied(cx);
    assert!(early < 1. && early > PRESS_SCALE, "{early}");
    advance(cx, 600);
    assert!((applied(cx) - PRESS_SCALE).abs() < 0.002);
    hour_idle(cx, &view);
    up(cx, "go");
    advance(cx, 600);
    assert_eq!(applied(cx), 1.);
    hour_idle(cx, &view);
}

#[gpui::test]
fn icon_buttons_press_in_too(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div().p(px(20.)).child(
            IconButton::new("icon")
                .press_scale(PRESS_SCALE)
                .aria_label("Icon")
                .icon(div().size(px(8.))),
        )
    });
    down(cx, "icon");
    advance(cx, 600);
    assert!((applied(cx) - PRESS_SCALE).abs() < 0.002);
    up(cx, "icon");
    advance(cx, 600);
    assert_eq!(applied(cx), 1.);
    hour_idle(cx, &view);
}

#[gpui::test]
fn toggles_press_in_too(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div().p(px(20.)).child(
            Toggle::new("tog")
                .press_scale(PRESS_SCALE)
                .aria_label("Tog")
                .label("T"),
        )
    });
    down(cx, "tog");
    advance(cx, 600);
    assert!((applied(cx) - PRESS_SCALE).abs() < 0.002);
    up(cx, "tog");
    advance(cx, 600);
    assert_eq!(applied(cx), 1.);
    hour_idle(cx, &view);
}

#[gpui::test]
fn reduced_motion_and_a_scale_of_one_never_scale(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div()
            .p(px(20.))
            .child(Button::new("flat").label("Flat").press_scale(1.))
    });
    down(cx, "flat");
    advance(cx, 600);
    assert_eq!(applied(cx), 1.);
    up(cx, "flat");
    hour_idle(cx, &view);

    let (view, cx) = mount(cx, |_, _| {
        div()
            .p(px(20.))
            .child(Button::new("go").label("Go").press_scale(PRESS_SCALE))
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    down(cx, "go");
    advance(cx, 600);
    assert_eq!(applied(cx), 1.);
    up(cx, "go");
    hour_idle(cx, &view);
}

#[gpui::test]
fn scaled_inside_scaled_does_not_nest(cx: &mut TestAppContext) {
    let (_view, cx) = mount(cx, |_, _| {
        scaled(
            div().p(px(20.)).child(scaled(div().size(px(10.)), 0.9)),
            0.95,
        )
        .into_element()
    });
    assert_eq!(applied(cx), 0.95);
}
