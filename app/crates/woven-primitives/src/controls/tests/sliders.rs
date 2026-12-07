use gpui::{
    Modifiers, MouseButton, ParentElement, Pixels, Point, Styled, TestAppContext,
    VisualTestContext, div, point, px,
};

use super::{foreground, last, log, nothing_focused, record, seen, tab};
use crate::controls::{RangeSlider, Slider};
use crate::test_support::{harness, keys, mark, release};

fn along(id: &str, x: f32, y: f32) -> Point<Pixels> {
    let bounds = mark(id).bounds;
    point(
        bounds.left() + bounds.size.width * x,
        bounds.top() + bounds.size.height * y,
    )
}

fn click_at(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let mid = point((from.x + to.x) / 2., (from.y + to.y) / 2.);
    cx.simulate_mouse_move(mid, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn arrows_step_a_slider_and_page_or_shift_keys_take_large_steps(cx: &mut TestAppContext) {
    let (changes, commits) = (log::<f32>(), log::<f32>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let cx = harness(cx, move |_, _| {
        Slider::new("volume")
            .label("Volume")
            .default_value(50.)
            .large_step(10.)
            .on_change(on_change.clone())
            .on_commit(on_commit.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "right up left pageup shift-left home left end");
    assert_eq!(seen(&changes), [51., 52., 51., 61., 51., 0., 100.]);
    assert!(seen(&commits).is_empty(), "keys commit when they come up");
    release(cx, "end");
    assert_eq!(seen(&commits), [100.]);
    assert_eq!(mark("volume").label, "Slider");
}

#[gpui::test]
fn clicking_the_track_jumps_and_dragging_scrubs_then_commits_on_release(cx: &mut TestAppContext) {
    let (changes, commits) = (log::<f32>(), log::<f32>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            Slider::new("volume")
                .w(px(200.))
                .on_change(on_change.clone())
                .on_commit(on_commit.clone()),
        )
    });
    let quarter = along("volume", 0.25, 0.5);
    click_at(cx, quarter);
    assert_eq!(last(&changes), Some(25.));
    assert_eq!(seen(&commits), [25.]);
    let three_quarters = along("volume", 0.75, 0.5);
    drag(cx, quarter, three_quarters);
    assert_eq!(last(&changes), Some(75.));
    assert_eq!(last(&commits), Some(75.));
    assert!(
        seen(&changes).contains(&50.),
        "the drag passed through the middle"
    );
}

#[gpui::test]
fn a_right_to_left_slider_mirrors_arrows_and_the_pointer(cx: &mut TestAppContext) {
    let changes = log::<f32>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            Slider::new("volume")
                .w(px(200.))
                .rtl(true)
                .default_value(50.)
                .on_change(on_change.clone()),
        )
    });
    foreground(cx);
    tab(cx);
    keys(cx, "right left left");
    assert_eq!(seen(&changes), [49., 50., 51.]);
    let quarter = along("volume", 0.25, 0.5);
    click_at(cx, quarter);
    assert_eq!(last(&changes), Some(75.));
}

#[gpui::test]
fn a_vertical_slider_puts_its_minimum_at_the_bottom(cx: &mut TestAppContext) {
    let changes = log::<f32>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            Slider::new("level")
                .vertical(true)
                .h(px(100.))
                .range(0.0..=10.)
                .on_change(on_change.clone()),
        )
    });
    let low = along("level", 0.5, 0.8);
    click_at(cx, low);
    assert_eq!(last(&changes), Some(2.));
    keys(cx, "up");
    assert_eq!(last(&changes), Some(3.));
}

#[gpui::test]
fn a_controlled_slider_reports_steps_but_keeps_its_owners_value(cx: &mut TestAppContext) {
    let changes = log::<f32>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Slider::new("volume")
            .value(30.)
            .step(5.)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "right right");
    assert_eq!(seen(&changes), [35., 35.]);
}

#[gpui::test]
fn a_disabled_slider_takes_no_focus_keys_or_presses(cx: &mut TestAppContext) {
    let changes = log::<f32>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            Slider::new("volume")
                .w(px(200.))
                .disabled(true)
                .on_change(on_change.clone()),
        )
    });
    foreground(cx);
    let at = along("volume", 0.5, 0.5);
    click_at(cx, at);
    tab(cx);
    keys(cx, "right");
    assert!(seen(&changes).is_empty());
    assert!(nothing_focused(cx));
    assert_eq!(mark("volume").label, "Slider");
}

#[gpui::test]
fn range_slider_thumbs_step_independently_and_never_cross_the_gap(cx: &mut TestAppContext) {
    let changes = log::<(f32, f32)>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        RangeSlider::new("price")
            .label("Price")
            .default_values((40., 50.))
            .step(5.)
            .min_gap(5.)
            .on_change(on_change.clone())
    });
    foreground(cx);
    assert_eq!(mark("price").label, "Group");
    assert_eq!(mark("price-lo").label, "Slider");
    assert_eq!(mark("price-hi").label, "Slider");
    tab(cx);
    keys(cx, "right right");
    assert_eq!(
        seen(&changes),
        [(45., 50.)],
        "the low thumb stops a gap below"
    );
    tab(cx);
    keys(cx, "left end");
    assert_eq!(last(&changes), Some((45., 100.)));
}

#[gpui::test]
fn the_pointer_moves_the_nearest_range_thumb_and_dragging_stops_at_the_other(
    cx: &mut TestAppContext,
) {
    let (changes, commits) = (log::<(f32, f32)>(), log::<(f32, f32)>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            RangeSlider::new("price")
                .w(px(200.))
                .default_values((20., 60.))
                .min_gap(10.)
                .on_change(on_change.clone())
                .on_commit(on_commit.clone()),
        )
    });
    let near_hi = along("price", 0.7, 0.5);
    click_at(cx, near_hi);
    assert_eq!(last(&changes), Some((20., 70.)));
    let lo = along("price", 0.2, 0.5);
    let past = along("price", 0.95, 0.5);
    drag(cx, lo, past);
    assert_eq!(last(&changes), Some((60., 70.)));
    assert_eq!(last(&commits), Some((60., 70.)));
}

#[gpui::test]
fn a_disabled_range_slider_ignores_the_pointer(cx: &mut TestAppContext) {
    let changes = log::<(f32, f32)>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            RangeSlider::new("price")
                .w(px(200.))
                .disabled(true)
                .on_change(on_change.clone()),
        )
    });
    foreground(cx);
    let at = along("price", 0.5, 0.5);
    click_at(cx, at);
    tab(cx);
    assert!(seen(&changes).is_empty());
    assert!(nothing_focused(cx));
}

#[gpui::test]
fn a_controlled_range_slider_reports_moves_but_keeps_its_owners_values(cx: &mut TestAppContext) {
    let changes = log::<(f32, f32)>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        RangeSlider::new("price")
            .values((10., 90.))
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "right right");
    assert_eq!(seen(&changes), [(11., 90.), (11., 90.)]);
}
