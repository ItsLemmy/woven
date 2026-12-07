use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    ParentElement, Pixels, Role, StatefulInteractiveElement, Styled, TestAppContext, div, px,
};

use super::{Log, label, shown, trigger};
use crate::foundation::a11y::node;
use crate::foundation::dismiss::{By, Close, Why};
use crate::foundation::placement::Side;
use crate::overlays::sheet::Sheet;
use crate::test_support::{advance, harness, keys, mark, press};

#[gpui::test]
fn each_side_hugs_its_edge_at_the_requested_size(cx: &mut TestAppContext) {
    let side = Rc::new(Cell::new(Side::Left));
    let s = side.clone();
    let cx = harness(cx, move |_, _| {
        Sheet::new(format!("sheet-{:?}", s.get()))
            .open(true)
            .side(s.get())
            .size(px(200.))
            .title("Panel")
    });
    for each in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        side.set(each);
        cx.update(|window, _| window.refresh());
        advance(cx, 1_000);
        let viewport = cx.update(|window, _| window.viewport_size());
        let b = mark(&format!("sheet-{each:?}-surface")).bounds;
        let near = |a: Pixels, b: Pixels| (a - b).abs() <= px(1.);
        match each {
            Side::Left => assert!(near(b.left(), px(0.)) && near(b.size.width, px(200.))),
            Side::Right => assert!(near(b.right(), viewport.width) && near(b.size.width, px(200.))),
            Side::Top => assert!(near(b.top(), px(0.)) && near(b.size.height, px(200.))),
            Side::Bottom => {
                assert!(near(b.bottom(), viewport.height) && near(b.size.height, px(200.)))
            }
        }
        match each {
            Side::Left | Side::Right => assert!(near(b.size.height, viewport.height)),
            Side::Top | Side::Bottom => assert!(near(b.size.width, viewport.width)),
        }
    }
}

#[gpui::test]
fn a_trigger_opens_the_sheet_and_escape_closes_it_with_its_reason(cx: &mut TestAppContext) {
    let closes: Log<Close> = Log::default();
    let log = closes.clone();
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        Sheet::new("sheet")
            .trigger(trigger("open"))
            .title("Downloads")
            .on_close(move |close, _, _| log.push(*close))
    });
    press(cx, "open");
    assert_eq!(label("sheet-surface"), "Dialog");
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("sheet-surface"));
    assert_eq!(closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
}

#[gpui::test]
fn a_non_modal_sheet_lets_the_page_take_a_press_and_closes(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let k = clicks.clone();
    let cx = harness(cx, move |_, _| {
        let k = k.clone();
        div()
            .size_full()
            .child(
                node("page", Role::Button)
                    .size(px(40.))
                    .on_click(move |_, _, _| k.set(k.get() + 1)),
            )
            .child(
                Sheet::new("sheet")
                    .default_open(true)
                    .modal(false)
                    .side(Side::Right),
            )
    });
    advance(cx, 1_000);
    assert!(shown("sheet-surface"));
    press(cx, "page");
    advance(cx, 1_000);
    assert_eq!(clicks.get(), 1);
    assert!(!shown("sheet-surface"));
}

#[gpui::test]
fn the_close_button_closes_an_uncontrolled_sheet(cx: &mut TestAppContext) {
    let changes: Log<bool> = Log::default();
    let log = changes.clone();
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        Sheet::new("sheet")
            .default_open(true)
            .side(Side::Bottom)
            .on_open_change(move |open, _, _| log.push(*open))
    });
    advance(cx, 1_000);
    press(cx, "sheet-close");
    advance(cx, 1_000);
    assert!(!shown("sheet-surface"));
    assert_eq!(changes.all(), [false]);
}
