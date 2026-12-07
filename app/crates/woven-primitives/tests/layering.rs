mod common;

use common::*;
use std::time::Duration;

use gpui::{
    AnyElement, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
    Pixels, Point, Role, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use woven_primitives::collections::select::Select;
use woven_primitives::controls::button::Button;
use woven_primitives::controls::shortcut_recorder::{KeyChord, ShortcutRecorder};
use woven_primitives::foundation::a11y::node;
use woven_primitives::foundation::collection::Key;
use woven_primitives::foundation::dismiss::{By, Close, Why};
use woven_primitives::foundation::modal::Modal;
use woven_primitives::foundation::overlay::AnchorSource;
use woven_primitives::foundation::popup::Popup;
use woven_primitives::overlays::alert_dialog::AlertDialog;
use woven_primitives::overlays::context_menu::ContextMenu;
use woven_primitives::overlays::dialog::Dialog;
use woven_primitives::overlays::dropdown_menu::DropdownMenu;
use woven_primitives::overlays::menu::{Menu, MenuItem, MenuSubmenu};
use woven_primitives::overlays::popover::Popover;
use woven_primitives::overlays::sheet::Sheet;
use woven_primitives::overlays::tooltip::Tooltip;

fn right_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    cx.run_until_parked();
}

fn edit_menu(
    chosen: &Log<String>,
) -> impl Fn(Menu, &mut gpui::Window, &mut gpui::App) -> Menu + 'static {
    let chosen = chosen.clone();
    move |menu, _, _| {
        let (a, b) = (chosen.clone(), chosen.clone());
        menu.item(
            MenuItem::new("copy", "Copy").on_select(move |k: &Key, _, _| a.push(k.to_string())),
        )
        .submenu(MenuSubmenu::new("share", "Share").menu(move |menu, _, _| {
            let b = b.clone();
            menu.item(
                MenuItem::new("mail", "Mail").on_select(move |k: &Key, _, _| b.push(k.to_string())),
            )
        }))
    }
}

#[gpui::test]
fn a_submenu_in_a_dropdown_in_a_dialog_unwinds_one_escape_at_a_time(cx: &mut TestAppContext) {
    let (chosen, dialog_closes) = (Log::default(), Log::<Close>::default());
    let (c, d) = (chosen.clone(), dialog_closes.clone());
    let cx = harness(cx, move |_, _| {
        let (c, d) = (c.clone(), d.clone());
        Dialog::new("dlg")
            .trigger(opener("open"))
            .title("Edit")
            .on_close(move |close, _, _| d.push(*close))
            .content(move |_, _, _| {
                DropdownMenu::new("dd")
                    .trigger(opener("edit"))
                    .menu(edit_menu(&c))
            })
    });
    press(cx, "open");
    press(cx, "edit");
    keys(cx, "s right");
    assert!(shown("dlg-surface") && shown("dd-menu") && shown("dd-menu-share-menu"));
    assert_eq!(layers(cx), 3);
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dd-menu-share-menu"));
    assert!(shown("dd-menu") && shown("dlg-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
    assert!(shown("dlg-surface"));
    assert!(dialog_closes.is_empty());
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert_eq!(dialog_closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    assert_eq!(layers(cx), 0);
    assert!(chosen.is_empty());
}

#[gpui::test]
fn a_select_inside_a_dialog_closes_first_and_choosing_keeps_the_dialog(cx: &mut TestAppContext) {
    let (changes, dialog_closes) = (Log::default(), Log::<Close>::default());
    let (c, d) = (changes.clone(), dialog_closes.clone());
    let cx = harness(cx, move |_, _| {
        let (c, d) = (c.clone(), d.clone());
        Dialog::new("dlg")
            .trigger(opener("open"))
            .title("Fruit")
            .on_close(move |close, _, _| d.push(*close))
            .content(move |_, _, _| {
                let c = c.clone();
                Select::new("fruit")
                    .items(items(&["Apple", "Banana", "Cherry"]))
                    .placeholder("Pick")
                    .w(px(200.))
                    .on_change(move |value: &Option<Key>, _, _| c.push(value.clone()))
            })
    });
    press(cx, "open");
    press(cx, "fruit");
    assert!(shown("fruit-popup-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("fruit-popup-surface"));
    assert!(shown("dlg-surface"));
    press(cx, "fruit");
    press(cx, "fruit-banana");
    advance(cx, 1_000);
    assert_eq!(changes.all(), [Some(key("banana"))]);
    assert!(!shown("fruit-popup-surface"));
    assert!(shown("dlg-surface"), "choosing an option closed the dialog");
    assert!(dialog_closes.is_empty());
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
}

#[gpui::test]
fn a_tooltip_over_an_open_popover_closes_alone_on_pointer_leave_and_first_on_escape(
    cx: &mut TestAppContext,
) {
    let cx = harness(cx, |_, _| {
        div().p(px(100.)).child(
            Popover::new("pop")
                .trigger(opener("open"))
                .content(|_, _, _| {
                    div()
                        .p(px(20.))
                        .child(Tooltip::new("tip").trigger(target("help")).text("Help"))
                }),
        )
    });
    press(cx, "open");
    hover(cx, "help");
    advance(cx, 600);
    assert!(shown("tip-surface") && shown("pop-surface"));
    away(cx);
    advance(cx, 1_000);
    assert!(!shown("tip-surface"));
    assert!(
        shown("pop-surface"),
        "leaving the trigger closed the popover"
    );
    hover(cx, "help");
    advance(cx, 600);
    assert!(shown("tip-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("tip-surface"));
    assert!(shown("pop-surface"), "one escape closed two layers");
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("pop-surface"));
    assert_eq!(layers(cx), 0);
}

#[gpui::test]
fn a_context_menu_over_a_modal_dialog_closes_before_the_dialog(cx: &mut TestAppContext) {
    let (chosen, dialog_closes) = (Log::<String>::default(), Log::<Close>::default());
    let (c, d) = (chosen.clone(), dialog_closes.clone());
    let cx = harness(cx, move |_, _| {
        let (c, d) = (c.clone(), d.clone());
        Dialog::new("dlg")
            .trigger(opener("open"))
            .title("Canvas")
            .on_close(move |close, _, _| d.push(*close))
            .content(move |_, _, _| {
                let c = c.clone();
                ContextMenu::new("ctx")
                    .area(node("canvas", Role::Group).w(px(200.)).h(px(120.)))
                    .menu(move |menu, _, _| {
                        let c = c.clone();
                        menu.item(
                            MenuItem::new("inspect", "Inspect")
                                .on_select(move |k: &Key, _, _| c.push(k.to_string())),
                        )
                    })
            })
    });
    press(cx, "open");
    right_click(cx, mark("canvas").center());
    advance(cx, 1_000);
    assert!(shown("ctx-menu") && shown("dlg-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("ctx-menu"));
    assert!(shown("dlg-surface"));
    assert!(dialog_closes.is_empty());
    right_click(cx, mark("canvas").center());
    advance(cx, 1_000);
    press(cx, "ctx-menu-inspect");
    advance(cx, 1_000);
    assert_eq!(chosen.all(), ["inspect"]);
    assert!(
        shown("dlg-surface"),
        "choosing in the context menu closed the dialog"
    );
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert_eq!(dialog_closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
}

#[gpui::test]
fn an_alert_dialog_swallows_backdrop_presses_holds_confirm_then_admits_it(cx: &mut TestAppContext) {
    let (confirms, backdrop_hits) = (Log::<By>::default(), Log::<()>::default());
    let (c, b) = (confirms.clone(), backdrop_hits.clone());
    let cx = harness(cx, move |_, _| {
        let (c, b) = (c.clone(), b.clone());
        div()
            .size_full()
            .child(
                Button::new("page")
                    .label("Page")
                    .on_press(move |_, _, _| b.push(())),
            )
            .child(
                AlertDialog::new("alert")
                    .trigger(Button::new("delete").label("Delete"))
                    .title("Delete file?")
                    .confirm_label("Delete")
                    .destructive(true)
                    .on_confirm(move |by, _, _| c.push(*by)),
            )
    });
    press(cx, "delete");
    advance(cx, 1_000);
    press(cx, "page");
    assert!(backdrop_hits.is_empty(), "the backdrop let a press through");
    assert!(shown("alert-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("alert-surface"));
    assert!(confirms.is_empty());
    press(cx, "delete");
    press(cx, "alert-confirm");
    assert!(
        confirms.is_empty(),
        "the settle guard let an early confirm through"
    );
    advance(cx, 500);
    press(cx, "alert-confirm");
    assert_eq!(confirms.all(), [By::Pointer]);
    advance(cx, 1_000);
    assert!(!shown("alert-surface"));
}

#[gpui::test]
fn a_popover_inside_a_sheet_closes_top_down_on_outside_press_and_escape(cx: &mut TestAppContext) {
    let (pop_closes, sheet_closes) = (Log::<Close>::default(), Log::<Close>::default());
    let (p, s) = (pop_closes.clone(), sheet_closes.clone());
    let cx = harness(cx, move |_, _| {
        let (p, s) = (p.clone(), s.clone());
        Sheet::new("sheet")
            .trigger(opener("open"))
            .title("Filters")
            .on_close(move |close, _, _| s.push(*close))
            .content(move |_, _, _| {
                let p = p.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(40.))
                    .child(
                        Popover::new("pop")
                            .trigger(opener("more"))
                            .on_close(move |close, _, _| p.push(*close))
                            .content(|_, _, _| target("pop-body")),
                    )
                    .child(node("sheet-body", Role::Group).size(px(30.)))
            })
    });
    press(cx, "open");
    press(cx, "more");
    assert!(shown("pop-body") && shown("sheet-surface"));
    press(cx, "sheet-body");
    advance(cx, 1_000);
    assert!(!shown("pop-body"));
    assert!(shown("sheet-surface"));
    let close = pop_closes.last().expect("the popover closed");
    assert_eq!((pop_closes.len(), close.by), (1, By::Pointer));
    assert!(matches!(close.why, Why::PressOutside | Why::FocusLeft));
    assert!(sheet_closes.is_empty());
    press(cx, "more");
    assert!(shown("pop-body"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("pop-body") && shown("sheet-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("sheet-surface"));
    assert_eq!(sheet_closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    assert_eq!(layers(cx), 0);
}

fn backdrop() -> Point<Pixels> {
    point(px(5.), px(5.))
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn profile_dialog(closes: &Log<Close>) -> Dialog {
    let closes = closes.clone();
    Dialog::new("dlg")
        .trigger(opener("open"))
        .title("Profile settings")
        .on_close(move |close, _, _| closes.push(*close))
        .content(|_, _, _| target("dlg-body"))
}

#[gpui::test]
fn a_right_click_on_the_dialog_backdrop_keeps_the_dialog_open(cx: &mut TestAppContext) {
    let closes = Log::<Close>::default();
    let c = closes.clone();
    let cx = harness(cx, move |_, _| profile_dialog(&c));
    press(cx, "open");
    advance(cx, 1_000);
    right_click(cx, backdrop());
    cx.simulate_mouse_down(backdrop(), MouseButton::Middle, Modifiers::none());
    cx.simulate_mouse_up(backdrop(), MouseButton::Middle, Modifiers::none());
    advance(cx, 1_000);
    assert!(shown("dlg-surface"), "a secondary press closed the dialog");
    assert!(closes.is_empty());
    click(cx, backdrop());
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert_eq!(closes.all(), [Close::new(Why::PressOutside, By::Pointer)]);
}

#[gpui::test]
fn a_right_click_outside_a_popover_keeps_it_open(cx: &mut TestAppContext) {
    let closes = Log::<Close>::default();
    let c = closes.clone();
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        div().p(px(100.)).child(
            Popover::new("pop")
                .trigger(opener("open"))
                .on_close(move |close, _, _| c.push(*close))
                .content(|_, _, _| target("pop-body")),
        )
    });
    press(cx, "open");
    right_click(cx, backdrop());
    advance(cx, 1_000);
    assert!(
        shown("pop-body"),
        "a right click outside closed the popover"
    );
    assert!(closes.is_empty());
    click(cx, backdrop());
    advance(cx, 1_000);
    assert!(!shown("pop-body"));
    assert_eq!(closes.all(), [Close::new(Why::PressOutside, By::Pointer)]);
}

#[gpui::test]
fn a_press_that_starts_or_ends_inside_the_dialog_keeps_it_open(cx: &mut TestAppContext) {
    let closes = Log::<Close>::default();
    let c = closes.clone();
    let cx = harness(cx, move |_, _| profile_dialog(&c));
    press(cx, "open");
    advance(cx, 1_000);
    let inside = mark("dlg-body").center();
    drag(cx, backdrop(), inside);
    advance(cx, 1_000);
    assert!(
        shown("dlg-surface"),
        "pressing the backdrop and releasing inside closed it"
    );
    drag(cx, inside, backdrop());
    advance(cx, 1_000);
    assert!(
        shown("dlg-surface"),
        "pressing inside and releasing on the backdrop closed it"
    );
    assert!(closes.is_empty());
    drag(cx, backdrop(), point(px(8.), px(40.)));
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert_eq!(closes.all(), [Close::new(Why::PressOutside, By::Pointer)]);
}

#[gpui::test]
fn pressing_the_backdrop_with_a_menu_open_in_the_dialog_closes_only_the_menu(
    cx: &mut TestAppContext,
) {
    let (chosen, dialog_closes) = (Log::default(), Log::<Close>::default());
    let (c, d) = (chosen.clone(), dialog_closes.clone());
    let cx = harness(cx, move |_, _| {
        let (c, d) = (c.clone(), d.clone());
        Dialog::new("dlg")
            .trigger(opener("open"))
            .title("Profile settings")
            .on_close(move |close, _, _| d.push(*close))
            .content(move |_, _, _| {
                DropdownMenu::new("dd")
                    .trigger(opener("options"))
                    .menu(edit_menu(&c))
            })
    });
    press(cx, "open");
    press(cx, "options");
    advance(cx, 1_000);
    assert!(shown("dd-menu") && shown("dlg-surface"));
    click(cx, backdrop());
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
    assert!(shown("dlg-surface"), "one backdrop press closed two layers");
    assert!(dialog_closes.is_empty());
    assert_eq!(layers(cx), 1);
    click(cx, backdrop());
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert_eq!(
        dialog_closes.all(),
        [Close::new(Why::PressOutside, By::Pointer)]
    );
    assert_eq!(layers(cx), 0);
    assert!(chosen.is_empty());
}

fn body(
    _: &woven_primitives::foundation::overlay::OverlayCx,
    _: &mut gpui::Window,
    _: &mut gpui::App,
) -> AnyElement {
    node("layer-body", Role::Group)
        .size(px(40.))
        .into_any_element()
}

#[gpui::test]
fn a_popup_and_a_modal_report_each_open_change_once_its_motion_settles(cx: &mut TestAppContext) {
    let (open, popup_done, modal_done) = (
        Flag::default(),
        Log::<bool>::default(),
        Log::<bool>::default(),
    );
    let (o, p, m) = (open.clone(), popup_done.clone(), modal_done.clone());
    let (view, cx) = mount(cx, move |_, _| {
        let (p, m) = (p.clone(), m.clone());
        div()
            .size_full()
            .child(
                Popup::new("pop")
                    .open(o.get())
                    .anchor(AnchorSource::Point(point(px(10.), px(10.))))
                    .on_open_change_complete(move |open, _, _| p.push(*open))
                    .content(body),
            )
            .child(
                Modal::new("sheet")
                    .open(o.get())
                    .on_open_change_complete(move |open, _, _| m.push(*open))
                    .content(body),
            )
    });
    open.set(true);
    rerender(cx, &view);
    assert!(
        popup_done.is_empty() && modal_done.is_empty(),
        "reported before the enter motion ended"
    );
    advance(cx, 1_000);
    assert_eq!(
        (popup_done.all(), modal_done.all()),
        (vec![true], vec![true])
    );
    open.set(false);
    rerender(cx, &view);
    assert_eq!(
        (popup_done.len(), modal_done.len()),
        (1, 1),
        "reported before the exit motion ended"
    );
    advance(cx, 1_000);
    assert_eq!(
        (popup_done.all(), modal_done.all()),
        (vec![true, false], vec![true, false])
    );
    advance(cx, 60_000);
    assert_eq!((popup_done.len(), modal_done.len()), (2, 2));
}

#[gpui::test]
fn a_layer_without_motion_reports_each_open_change_right_away(cx: &mut TestAppContext) {
    let (open, done) = (Flag::default(), Log::<bool>::default());
    let (o, d) = (open.clone(), done.clone());
    let (view, cx) = mount(cx, move |_, _| {
        let d = d.clone();
        Modal::new("sheet")
            .open(o.get())
            .motion(Duration::ZERO, Duration::ZERO)
            .on_open_change_complete(move |open, _, _| d.push(*open))
            .content(body)
    });
    open.set(true);
    rerender(cx, &view);
    assert_eq!(done.all(), [true]);
    open.set(false);
    rerender(cx, &view);
    assert_eq!(done.all(), [true, false]);
}

#[gpui::test]
fn shortcut_recorder_inside_dialog_consumes_first_escape_then_second_closes_dialog(
    cx: &mut TestAppContext,
) {
    let (changes, dialog_closes) = (Log::default(), Log::<Close>::default());
    let (c, d) = (changes.clone(), dialog_closes.clone());
    let cx = harness(cx, move |_, _| {
        let (c, d) = (c.clone(), d.clone());
        Dialog::new("dlg")
            .trigger(opener("open"))
            .title("Shortcut")
            .on_close(move |close, _, _| d.push(*close))
            .content(move |_, _, _| {
                let c = c.clone();
                ShortcutRecorder::new("rec")
                    .default_value(KeyChord::parse("cmd-k"))
                    .on_change(move |chord: &Option<KeyChord>, _, _| c.push(chord.clone()))
            })
    });
    activate(cx);
    press(cx, "open");
    press(cx, "rec");
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(
        shown("dlg-surface"),
        "the first escape only stops recording"
    );
    assert!(dialog_closes.is_empty());
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert_eq!(dialog_closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    assert!(changes.is_empty());
}
