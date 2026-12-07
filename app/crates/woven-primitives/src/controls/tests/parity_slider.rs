use gpui::{
    Modifiers, MouseButton, ParentElement, Pixels, Point, Styled, TestAppContext,
    VisualTestContext, div, point, px,
};

use super::{Log, foreground, last, log, nothing_focused, record, seen, tab};
use crate::controls::{RangeSlider, Slider};
use crate::test_support::{harness, keys, mark, release};

fn along(id: &str, x: f32) -> Point<Pixels> {
    let bounds = mark(id).bounds;
    point(
        bounds.left() + bounds.size.width * x,
        bounds.top() + bounds.size.height * 0.5,
    )
}

fn shifted(at: Point<Pixels>, dx: f32) -> Point<Pixels> {
    point(at.x + px(dx), at.y)
}

fn down(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn move_to(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn up(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

type Logged<'a, T> = (Log<T>, Log<T>, &'a mut VisualTestContext);

fn volume(cx: &mut TestAppContext, value: f32) -> Logged<'_, f32> {
    let (changes, commits) = (log::<f32>(), log::<f32>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            Slider::new("volume")
                .w(px(200.))
                .default_value(value)
                .on_change(on_change.clone())
                .on_commit(on_commit.clone()),
        )
    });
    foreground(cx);
    (changes, commits, cx)
}

#[gpui::test]
fn grabbing_a_thumb_off_center_does_not_move_it_and_the_drag_keeps_the_offset(
    cx: &mut TestAppContext,
) {
    let (changes, commits, cx) = volume(cx, 50.);
    let middle = along("volume", 0.5);
    down(cx, shifted(middle, 5.));
    assert!(
        seen(&changes).is_empty(),
        "the press left the thumb where it was"
    );
    move_to(cx, shifted(middle, 15.));
    move_to(cx, shifted(middle, 25.));
    assert_eq!(last(&changes), Some(60.));
    up(cx, shifted(middle, 25.));
    assert_eq!(seen(&commits), [60.]);
}

#[gpui::test]
fn pressing_a_thumb_without_moving_focuses_it_and_commits_nothing(cx: &mut TestAppContext) {
    let (changes, commits, cx) = volume(cx, 50.);
    let middle = along("volume", 0.5);
    down(cx, middle);
    up(cx, middle);
    assert!(!nothing_focused(cx));
    assert!(seen(&changes).is_empty());
    assert!(seen(&commits).is_empty());
}

#[gpui::test]
fn holding_an_arrow_key_commits_once_when_the_key_comes_up(cx: &mut TestAppContext) {
    let (changes, commits, cx) = volume(cx, 50.);
    tab(cx);
    keys(cx, "right right right");
    assert_eq!(seen(&changes), [51., 52., 53.]);
    assert!(seen(&commits).is_empty());
    release(cx, "right");
    assert_eq!(seen(&commits), [53.]);
    release(cx, "right");
    assert_eq!(seen(&commits), [53.], "a stray key up commits nothing more");
}

#[gpui::test]
fn escape_mid_drag_puts_the_value_back_and_commits_nothing(cx: &mut TestAppContext) {
    let (changes, commits, cx) = volume(cx, 50.);
    let middle = along("volume", 0.5);
    down(cx, middle);
    move_to(cx, shifted(middle, 20.));
    move_to(cx, shifted(middle, 40.));
    assert_eq!(last(&changes), Some(70.));
    keys(cx, "escape");
    assert_eq!(last(&changes), Some(50.));
    move_to(cx, shifted(middle, 60.));
    up(cx, shifted(middle, 60.));
    assert_eq!(
        last(&changes),
        Some(50.),
        "the cancelled drag stopped following"
    );
    assert!(seen(&commits).is_empty());
}

#[gpui::test]
fn page_keys_default_to_ten_steps(cx: &mut TestAppContext) {
    let changes = log::<f32>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Slider::new("zoom")
            .range(0.0..=1000.)
            .default_value(500.)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "pageup shift-left");
    assert_eq!(seen(&changes), [510., 500.]);
}

#[gpui::test]
fn the_end_key_stops_at_the_last_value_on_the_step_grid(cx: &mut TestAppContext) {
    let changes = log::<f32>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Slider::new("gap")
            .range(0.0..=10.)
            .step(4.)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "end");
    assert_eq!(seen(&changes), [8.]);
}

#[gpui::test]
fn a_read_only_slider_takes_focus_but_no_keys_or_presses(cx: &mut TestAppContext) {
    let changes = log::<f32>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            Slider::new("volume")
                .w(px(200.))
                .default_value(50.)
                .read_only(true)
                .on_change(on_change.clone()),
        )
    });
    foreground(cx);
    let at = along("volume", 0.9);
    down(cx, at);
    up(cx, at);
    assert!(!nothing_focused(cx), "a press still focuses it");
    keys(cx, "right end");
    assert!(seen(&changes).is_empty());
}

fn price(cx: &mut TestAppContext, values: (f32, f32)) -> Logged<'_, (f32, f32)> {
    let (changes, commits) = (log::<(f32, f32)>(), log::<(f32, f32)>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(
            RangeSlider::new("price")
                .w(px(200.))
                .default_values(values)
                .on_change(on_change.clone())
                .on_commit(on_commit.clone()),
        )
    });
    foreground(cx);
    (changes, commits, cx)
}

#[gpui::test]
fn dragging_left_from_stacked_thumbs_moves_the_lower_one(cx: &mut TestAppContext) {
    let (changes, commits, cx) = price(cx, (50., 50.));
    let middle = along("price", 0.5);
    down(cx, middle);
    assert!(seen(&changes).is_empty());
    move_to(cx, shifted(middle, -20.));
    move_to(cx, shifted(middle, -40.));
    up(cx, shifted(middle, -40.));
    assert_eq!(last(&changes), Some((30., 50.)));
    assert_eq!(seen(&commits), [(30., 50.)]);
}

#[gpui::test]
fn dragging_right_from_stacked_thumbs_moves_the_upper_one(cx: &mut TestAppContext) {
    let (changes, _, cx) = price(cx, (50., 50.));
    let middle = along("price", 0.5);
    down(cx, middle);
    move_to(cx, shifted(middle, 20.));
    move_to(cx, shifted(middle, 40.));
    up(cx, shifted(middle, 40.));
    assert_eq!(last(&changes), Some((50., 70.)));
}

#[gpui::test]
fn pressing_the_track_beside_stacked_thumbs_moves_the_one_on_that_side(cx: &mut TestAppContext) {
    let (changes, commits, cx) = price(cx, (50., 50.));
    let at = along("price", 0.3);
    down(cx, at);
    up(cx, at);
    assert_eq!(seen(&changes), [(30., 50.)]);
    assert_eq!(seen(&commits), [(30., 50.)]);
}

#[gpui::test]
fn grabbing_a_range_thumb_off_center_does_not_move_it(cx: &mut TestAppContext) {
    let (changes, commits, cx) = price(cx, (20., 80.));
    let low = along("price", 0.2);
    down(cx, shifted(low, -4.));
    up(cx, shifted(low, -4.));
    assert!(seen(&changes).is_empty());
    assert!(seen(&commits).is_empty());
}

#[gpui::test]
fn holding_a_key_on_a_range_thumb_commits_once_on_key_up(cx: &mut TestAppContext) {
    let (changes, commits, cx) = price(cx, (20., 80.));
    tab(cx);
    keys(cx, "right right");
    assert_eq!(seen(&changes), [(21., 80.), (22., 80.)]);
    assert!(seen(&commits).is_empty());
    release(cx, "right");
    assert_eq!(seen(&commits), [(22., 80.)]);
}

#[gpui::test]
fn escape_mid_drag_puts_a_range_back(cx: &mut TestAppContext) {
    let (changes, commits, cx) = price(cx, (20., 80.));
    let low = along("price", 0.2);
    down(cx, low);
    move_to(cx, shifted(low, 20.));
    move_to(cx, shifted(low, 40.));
    assert_eq!(last(&changes), Some((40., 80.)));
    keys(cx, "escape");
    up(cx, shifted(low, 40.));
    assert_eq!(last(&changes), Some((20., 80.)));
    assert!(seen(&commits).is_empty());
}
