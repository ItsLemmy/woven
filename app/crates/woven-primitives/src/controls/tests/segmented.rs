use std::cell::RefCell;
use std::rc::Rc;

use gpui::{ParentElement, Pixels, Styled, TestAppContext, VisualTestContext, px};

use super::{activate, foreground, log, nothing_focused, record, seen, tab};
use crate::controls::{SegmentedControl, SegmentedControlPart};
use crate::foundation::collection::Key;
use crate::foundation::styling::Primitive;
use crate::test_support::{advance, harness, keys, mark, mount, press, redraw, shown};

fn k(name: &'static str) -> Key {
    Key::from(name)
}

fn view(control: SegmentedControl) -> SegmentedControl {
    control
        .label("View")
        .item("list", "List")
        .item_disabled("grid", "Grid")
        .item("columns", "Columns")
        .item("gallery", "Gallery")
}

fn mounted(
    cx: &mut TestAppContext,
    make: impl Fn(SegmentedControl) -> SegmentedControl + 'static,
) -> (super::Log<Key>, &mut VisualTestContext) {
    let changes = log::<Key>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        make(view(SegmentedControl::new("view")).on_change(on_change.clone()))
    });
    foreground(cx);
    (changes, cx)
}

fn x(id: &str) -> Pixels {
    mark(id).bounds.origin.x
}

#[gpui::test]
fn a_segmented_control_is_a_radio_group_of_radio_buttons(cx: &mut TestAppContext) {
    let (_, _cx) = mounted(cx, |c| c);
    assert_eq!(mark("view").label, "RadioGroup");
    assert_eq!(mark("view-list").label, "RadioButton");
    assert!(x("view-list") < x("view-columns"));
}

#[gpui::test]
fn clicking_selects_and_clicking_the_selected_segment_never_deselects(cx: &mut TestAppContext) {
    let (changes, cx) = mounted(cx, |c| c);
    press(cx, "view-columns");
    press(cx, "view-columns");
    press(cx, "view-grid");
    assert_eq!(seen(&changes), [k("columns")]);
}

#[gpui::test]
fn arrows_select_skip_disabled_segments_and_wrap(cx: &mut TestAppContext) {
    let (changes, cx) = mounted(cx, |c| c.default_value(Some(k("list"))));
    tab(cx);
    keys(cx, "right");
    keys(cx, "right");
    keys(cx, "right");
    keys(cx, "left");
    keys(cx, "end");
    keys(cx, "home");
    assert_eq!(
        seen(&changes),
        [
            k("columns"),
            k("gallery"),
            k("list"),
            k("gallery"),
            k("list")
        ],
        "end from gallery changes nothing"
    );
    keys(cx, "up down");
    assert_eq!(
        seen(&changes).len(),
        5,
        "a horizontal control ignores up and down"
    );
}

#[gpui::test]
fn without_looping_arrows_stop_at_both_ends(cx: &mut TestAppContext) {
    let (changes, cx) = mounted(cx, |c| c.looping(false).default_value(Some(k("list"))));
    tab(cx);
    keys(cx, "left");
    keys(cx, "end right");
    assert_eq!(seen(&changes), [k("gallery")]);
}

#[gpui::test]
fn a_vertical_control_steps_with_up_and_down_only(cx: &mut TestAppContext) {
    let (changes, cx) = mounted(cx, |c| c.vertical(true).default_value(Some(k("list"))));
    tab(cx);
    keys(cx, "right left");
    keys(cx, "down");
    keys(cx, "up");
    assert_eq!(seen(&changes), [k("columns"), k("list")]);
    assert!(mark("view-list").bounds.origin.y < mark("view-columns").bounds.origin.y);
}

#[gpui::test]
fn right_to_left_lays_segments_out_backwards_and_left_moves_forward(cx: &mut TestAppContext) {
    let (changes, cx) = mounted(cx, |c| c.rtl(true).default_value(Some(k("list"))));
    assert!(x("view-list") > x("view-columns"));
    tab(cx);
    keys(cx, "left");
    keys(cx, "right");
    assert_eq!(seen(&changes), [k("columns"), k("list")]);
}

#[gpui::test]
fn a_controlled_control_reports_but_keeps_its_owners_value(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::<Option<Key>>::new()));
    let (changes, cx) = {
        let picked = picked.clone();
        mounted(cx, move |c| {
            let picked = picked.clone();
            c.value(Some(k("columns"))).style_part(
                SegmentedControlPart::Item,
                move |el, snap, _, _| {
                    if snap.item.as_ref().is_some_and(|item| item.selected) {
                        picked.borrow_mut().push(snap.value.clone());
                    }
                    el
                },
            )
        })
    };
    press(cx, "view-gallery");
    redraw(cx);
    assert_eq!(seen(&changes), [k("gallery")]);
    assert_eq!(
        picked.borrow().last().cloned().flatten(),
        Some(k("columns"))
    );
}

#[gpui::test]
fn a_read_only_control_takes_focus_but_never_changes(cx: &mut TestAppContext) {
    let (changes, cx) = mounted(cx, |c| c.read_only(true).default_value(Some(k("list"))));
    press(cx, "view-columns");
    tab(cx);
    keys(cx, "right end");
    activate(cx, "space");
    assert!(seen(&changes).is_empty());
    assert!(!nothing_focused(cx));
}

#[gpui::test]
fn a_disabled_control_ignores_presses_and_keys_and_takes_no_focus(cx: &mut TestAppContext) {
    let (changes, cx) = mounted(cx, |c| c.disabled(true));
    press(cx, "view-columns");
    tab(cx);
    keys(cx, "right");
    assert!(seen(&changes).is_empty());
    assert!(nothing_focused(cx));
}

#[gpui::test]
fn the_indicator_rests_inside_the_selected_segment(cx: &mut TestAppContext) {
    let held = Rc::new(RefCell::new(Vec::<Key>::new()));
    let (_, cx) = {
        let held = held.clone();
        mounted(cx, move |c| {
            let held = held.clone();
            c.gliding(false)
                .default_value(Some(k("columns")))
                .style_part(SegmentedControlPart::Indicator, move |el, snap, _, _| {
                    if let Some(item) = &snap.item {
                        held.borrow_mut().push(item.key.clone());
                    }
                    el
                })
        })
    };
    assert_eq!(held.borrow().last(), Some(&k("columns")));
    press(cx, "view-gallery");
    assert_eq!(held.borrow().last(), Some(&k("gallery")));
    assert!(!shown("view-glide"));
}

#[gpui::test]
fn the_indicator_glides_between_segments_and_settles_idle(cx: &mut TestAppContext) {
    let (view_entity, cx) = mount(cx, |_, _| {
        view(SegmentedControl::new("view")).default_value(Some(k("list")))
    });
    assert!(!shown("view-glide"), "nothing glides on mount");
    let (list, gallery) = (x("view-list"), x("view-gallery"));
    press(cx, "view-gallery");
    assert_eq!(x("view-glide"), list);
    advance(cx, 50);
    redraw(cx);
    let mid = x("view-glide");
    assert!(
        mid > list && mid < gallery,
        "{list:?} < {mid:?} < {gallery:?}"
    );
    advance(cx, 400);
    assert!(!shown("view-glide"));
    let renders = cx.read(|cx| view_entity.read(cx).renders().clone());
    let before = renders.count();
    advance(cx, 60 * 60 * 1000);
    assert_eq!(renders.count(), before, "a settled control stays idle");
}

#[gpui::test]
fn reduce_motion_moves_the_indicator_in_the_pressing_frame(cx: &mut TestAppContext) {
    let (_, cx) = mounted(cx, |c| c.default_value(Some(k("list"))));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    press(cx, "view-gallery");
    assert!(!shown("view-glide"));
}

#[gpui::test]
fn a_custom_item_render_sees_each_segments_state(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::<Key>::new()));
    let held = picked.clone();
    let cx = harness(cx, move |_, _| {
        let held = held.clone();
        view(SegmentedControl::new("view"))
            .default_value(Some(k("columns")))
            .render_item(move |snap, _, _| {
                let item = snap.item.as_ref().expect("an item");
                if item.selected {
                    held.borrow_mut().push(item.key.clone());
                }
                gpui::div().child(item.label.clone())
            })
    });
    assert_eq!(picked.borrow().last(), Some(&k("columns")));
    press(cx, "view-list");
    assert_eq!(picked.borrow().last(), Some(&k("list")));
}

#[gpui::test]
fn a_resize_moves_the_resting_indicator_without_a_glide(cx: &mut TestAppContext) {
    use gpui::{Styled, px};

    let wide = Rc::new(std::cell::Cell::new(false));
    let held = wide.clone();
    let cx = harness(cx, move |_, _| {
        view(SegmentedControl::new("view"))
            .default_value(Some(k("gallery")))
            .w(px(if held.get() { 600. } else { 300. }))
    });
    let before = x("view-gallery");
    wide.set(true);
    redraw(cx);
    redraw(cx);
    assert!(x("view-gallery") > before, "the segment moved");
    assert!(!shown("view-glide"), "a resize snaps, it never glides");
}

#[gpui::test]
fn unstyled_does_not_glide_by_default(cx: &mut TestAppContext) {
    let (_, cx) = mounted(cx, |c| c.unstyled().default_value(Some(k("list"))));
    press(cx, "view-gallery");
    assert!(!shown("view-glide"));
}

#[gpui::test]
fn unstyled_glides_when_the_skin_opts_in(cx: &mut TestAppContext) {
    let (_view, cx) = mount(cx, |_, _| {
        view(SegmentedControl::new("view").unstyled().gliding(true))
            .style_root(|el, _, _, _| el.relative().flex())
            .style_part(SegmentedControlPart::Item, |el, _, _, _| {
                el.relative().w(px(60.)).h(px(20.))
            })
            .style_part(SegmentedControlPart::Indicator, |el, _, _, _| {
                el.absolute().inset_0()
            })
            .default_value(Some(k("list")))
    });
    press(cx, "view-gallery");
    assert!(shown("view-glide"));
}
