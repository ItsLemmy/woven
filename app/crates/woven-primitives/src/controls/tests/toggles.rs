use std::cell::Cell;
use std::rc::Rc;

use gpui::{ParentElement, Role, Styled, TestAppContext, div, px};

use super::{activate, foreground, log, nothing_focused, record, seen, tab};
use crate::controls::{Switch, Toggle};
use crate::foundation::a11y::node;
use crate::foundation::styling::Primitive;
use crate::test_support::{harness, mark, press};

#[gpui::test]
fn clicking_an_uncontrolled_toggle_flips_it_and_reports_each_change(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let shown = Rc::new(Cell::new(None));
    let saw = shown.clone();
    let cx = harness(cx, move |_, _| {
        let saw = saw.clone();
        Toggle::new("bold")
            .aria_label("Bold")
            .on_change(on_change.clone())
            .render(move |snap, _, _| {
                saw.set(Some(snap.pressed));
                div().child("B")
            })
    });
    assert_eq!(shown.get(), Some(false));
    press(cx, "bold");
    assert_eq!(shown.get(), Some(true));
    press(cx, "bold");
    assert_eq!(seen(&changes), [true, false]);
    assert_eq!(mark("bold").label, "Button");
}

#[gpui::test]
fn space_and_enter_flip_a_focused_toggle(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Toggle::new("bold")
            .label("Bold")
            .default_pressed(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    activate(cx, "space");
    activate(cx, "enter");
    assert_eq!(seen(&changes), [false, true]);
}

#[gpui::test]
fn a_controlled_toggle_reports_the_change_but_shows_its_owners_value(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let shown = Rc::new(Cell::new(None));
    let saw = shown.clone();
    let cx = harness(cx, move |_, _| {
        let saw = saw.clone();
        Toggle::new("bold")
            .pressed(true)
            .on_change(on_change.clone())
            .render(move |snap, _, _| {
                saw.set(Some(snap.pressed));
                div().child("B")
            })
    });
    press(cx, "bold");
    press(cx, "bold");
    assert_eq!(seen(&changes), [false, false]);
    assert_eq!(shown.get(), Some(true));
}

#[gpui::test]
fn a_disabled_toggle_keeps_its_value_and_takes_no_focus(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Toggle::new("bold")
            .label("Bold")
            .disabled(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    press(cx, "bold");
    tab(cx);
    assert!(seen(&changes).is_empty());
    assert!(nothing_focused(cx));
}

#[gpui::test]
fn a_switch_is_a_switch_that_flips_on_click(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Switch::new("wifi")
            .label("Wi-Fi")
            .on_change(on_change.clone())
    });
    assert_eq!(mark("wifi").label, "Switch");
    press(cx, "wifi");
    press(cx, "wifi");
    assert_eq!(seen(&changes), [true, false]);
}

#[gpui::test]
fn a_controlled_switch_follows_its_owner(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let owner = Rc::new(Cell::new(false));
    let shown = Rc::new(Cell::new(None));
    let (value, saw, write) = (owner.clone(), shown.clone(), owner.clone());
    let (view, cx) = crate::test_support::mount(cx, move |_, _| {
        let (saw, write, record) = (saw.clone(), write.clone(), on_change.clone());
        Switch::new("wifi")
            .checked(value.get())
            .on_change(move |next, window, cx| {
                record(next, window, cx);
                write.set(*next);
            })
            .render(move |snap, _, _| {
                saw.set(Some(snap.checked));
                div().size(px(20.))
            })
    });
    press(cx, "wifi");
    assert_eq!(seen(&changes), [true]);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(shown.get(), Some(true));
}

#[gpui::test]
fn a_disabled_switch_ignores_presses_and_keys(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Switch::new("wifi")
            .label("Wi-Fi")
            .disabled(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    press(cx, "wifi");
    tab(cx);
    activate(cx, "space");
    assert!(seen(&changes).is_empty());
    assert_eq!(mark("wifi").label, "Switch");
}

#[gpui::test]
fn an_unstyled_switch_composes_its_own_track(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Switch::new("wifi")
            .unstyled()
            .on_change(on_change.clone())
            .render(|snap, _, _| {
                node("glass-track", Role::Image)
                    .w(px(if snap.checked { 40. } else { 30. }))
                    .h(px(10.))
            })
    });
    assert_eq!(mark("glass-track").bounds.size.width, px(30.));
    press(cx, "wifi");
    assert_eq!(mark("glass-track").bounds.size.width, px(40.));
    assert_eq!(seen(&changes), [true]);
}

fn watched_switch(progress: Rc<Cell<f32>>) -> Switch {
    Switch::new("wifi")
        .label("Wi-Fi")
        .style_part(crate::controls::SwitchPart::Thumb, move |el, snap, _, _| {
            progress.set(snap.progress);
            el.children(crate::foundation::probe::track("wifi-thumb", "Thumb"))
        })
        .style_part(crate::controls::SwitchPart::Track, |el, _, _, _| {
            el.children(crate::foundation::probe::track("wifi-track", "Track"))
        })
}

fn thumb_insets() -> (gpui::Pixels, gpui::Pixels) {
    let (thumb, track) = (mark("wifi-thumb").bounds, mark("wifi-track").bounds);
    (
        thumb.origin.x - track.origin.x,
        track.right() - thumb.right(),
    )
}

#[gpui::test]
fn a_switch_thumb_springs_across_and_rests_exactly_at_each_end(cx: &mut TestAppContext) {
    use crate::test_support::{advance, mount, redraw};

    let progress = Rc::new(Cell::new(-1.));
    let seen_progress = progress.clone();
    let (view, cx) = mount(cx, move |_, _| watched_switch(seen_progress.clone()));
    assert_eq!(
        progress.get(),
        0.,
        "an unflipped switch rests without moving"
    );
    let (left, right) = thumb_insets();
    assert!(left < right, "starts at the left: {left:?} {right:?}");
    press(cx, "wifi");
    advance(cx, 50);
    redraw(cx);
    let mid = progress.get();
    assert!(mid > 0. && mid < 1., "mid-flight at {mid}");
    advance(cx, 400);
    assert_eq!(progress.get(), 1.);
    let (left_on, right_on) = thumb_insets();
    assert_eq!(
        (left_on, right_on),
        (right, left),
        "the thumb mirrors its resting inset"
    );
    let renders = cx.read(|cx| view.read(cx).renders().clone());
    let before = renders.count();
    advance(cx, 60 * 60 * 1000);
    assert_eq!(renders.count(), before, "a settled switch stays idle");
}

#[gpui::test]
fn under_reduce_motion_a_switch_thumb_jumps_in_the_pressing_frame(cx: &mut TestAppContext) {
    let progress = Rc::new(Cell::new(-1.));
    let seen_progress = progress.clone();
    let cx = harness(cx, move |_, _| watched_switch(seen_progress.clone()));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    press(cx, "wifi");
    assert_eq!(progress.get(), 1.);
    press(cx, "wifi");
    assert_eq!(progress.get(), 0.);
}
