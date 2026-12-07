use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    FocusHandle, InteractiveElement, Modifiers, MouseButton, ParentElement, Role, Styled,
    TestAppContext, VisualTestContext, div, point, px,
};

use super::{Log, activate, label, shown, trigger};
use crate::foundation::a11y::node;
use crate::foundation::dismiss::{By, Close, Why};
use crate::overlays::dialog::Dialog;
use crate::overlays::dropdown_menu::DropdownMenu;
use crate::overlays::menu::MenuItem;
use crate::test_support::{advance, focused_in, harness, keys, mark, press, redraw};

fn opener(cx: &mut TestAppContext) -> FocusHandle {
    cx.update(|cx| cx.focus_handle().tab_stop(true))
}

#[gpui::test]
fn a_trigger_press_opens_a_dialog_with_its_role_title_and_description(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        Dialog::new("dlg")
            .trigger(trigger("open"))
            .title("Rename tab")
            .description("Pick a short name.")
            .content(|_, _, _| node("field", Role::TextInput).size(px(40.)))
    });
    assert!(!shown("dlg-surface"));
    press(cx, "open");
    assert_eq!(label("dlg-surface"), "Dialog");
    assert_eq!(label("dlg-title"), "Heading");
    assert!(shown("dlg-description") && shown("field") && shown("dlg-close"));
}

#[gpui::test]
fn escape_closes_the_dialog_and_returns_focus_to_its_trigger(cx: &mut TestAppContext) {
    let handle = opener(cx);
    let closes: Log<Close> = Log::default();
    let (h, log) = (handle.clone(), closes.clone());
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        Dialog::new("dlg")
            .trigger(trigger("open").track_focus(&h))
            .title("Settings")
            .on_close(move |close, _, _| log.push(*close))
            .content(|_, _, _| node("inside", Role::Button).tab_index(0).size(px(30.)))
    });
    activate(cx);
    press(cx, "open");
    assert!(shown("dlg-surface"));
    assert!(!focused_in(cx, &handle));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert_eq!(closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    assert!(focused_in(cx, &handle));
}

#[gpui::test]
fn the_close_button_and_the_backdrop_close_with_their_reasons(cx: &mut TestAppContext) {
    let closes: Log<Close> = Log::default();
    let log = closes.clone();
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        div().size_full().child(trigger("open")).child(
            Dialog::new("dlg")
                .trigger(trigger("open-dialog"))
                .title("Settings")
                .on_close(move |close, _, _| log.push(*close)),
        )
    });
    press(cx, "open-dialog");
    press(cx, "dlg-close");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    press(cx, "open-dialog");
    press(cx, "open");
    assert_eq!(
        closes.all(),
        [
            Close::new(Why::CloseCommand, By::Pointer),
            Close::new(Why::PressOutside, By::Pointer)
        ]
    );
}

#[gpui::test]
fn a_controlled_dialog_reports_changes_and_follows_its_owner(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let changes: Log<bool> = Log::default();
    let (o, log) = (open.clone(), changes.clone());
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        Dialog::new("dlg")
            .open(o.get())
            .title("Controlled")
            .on_open_change(move |open, _, _| log.push(*open))
    });
    assert!(shown("dlg-surface"));
    keys(cx, "escape");
    assert_eq!(changes.all(), [false]);
    assert!(shown("dlg-surface"), "the owner has not closed it yet");
    open.set(false);
    redraw(cx);
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
}

#[gpui::test]
fn tab_stays_trapped_inside_an_open_dialog(cx: &mut TestAppContext) {
    let handles: Vec<FocusHandle> =
        cx.update(|cx| (0..3).map(|_| cx.focus_handle().tab_stop(true)).collect());
    let page = opener(cx);
    let (h, p) = (handles.clone(), page.clone());
    let cx = harness(cx, move |_, _| {
        let inside = h.clone();
        div()
            .child(node("page", Role::Button).track_focus(&p).size(px(20.)))
            .child(
                Dialog::new("dlg")
                    .default_open(true)
                    .close_button(false)
                    .content(move |_, _, _| {
                        div()
                            .flex()
                            .children(inside.iter().enumerate().map(|(ix, handle)| {
                                node(("field", ix), Role::Button)
                                    .track_focus(handle)
                                    .size(px(20.))
                            }))
                    }),
            )
    });
    activate(cx);
    advance(cx, 1_000);
    let at = |cx: &mut VisualTestContext| (0..3).find(|ix| focused_in(cx, &handles[*ix]));
    assert_eq!(at(cx), Some(0));
    let mut seen = Vec::new();
    for _ in 0..4 {
        cx.simulate_keystrokes("tab");
        seen.push(at(cx));
    }
    assert_eq!(seen, [Some(1), Some(2), Some(0), Some(1)]);
    assert!(!focused_in(cx, &page));
}

fn with_menu(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let cx = harness(cx, |_, _| {
        div().size_full().child(
            Dialog::new("dlg")
                .default_open(true)
                .title("Settings")
                .content(|_, _, _| {
                    DropdownMenu::new("dd")
                        .trigger(trigger("more"))
                        .menu(|menu, _, _| menu.item(MenuItem::new("reset", "Reset")))
                }),
        )
    });
    activate(cx);
    cx
}

#[gpui::test]
fn escape_with_a_menu_open_in_the_dialog_closes_only_the_menu(cx: &mut TestAppContext) {
    let cx = with_menu(cx);
    press(cx, "more");
    assert!(shown("dd-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
    assert!(shown("dlg-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
}

#[gpui::test]
fn pressing_inside_and_releasing_over_the_backdrop_keeps_the_dialog_open(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        Dialog::new("dlg")
            .default_open(true)
            .title("Settings")
            .content(|_, _, _| node("inside", Role::Button).size(px(30.)))
    });
    activate(cx);
    let (outside, inside) = (point(px(5.), px(5.)), mark("dlg-title").center());
    cx.simulate_mouse_down(inside, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(outside, Some(MouseButton::Left), Modifiers::none());
    cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
    advance(cx, 1_000);
    assert!(shown("dlg-surface"));
}
