use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    InteractiveElement, ParentElement, Pixels, Point, Role, Styled, TestAppContext,
    VisualTestContext, point, px,
};

use super::{Log, activate, label, right_click, shown};
use crate::foundation::a11y::node;
use crate::foundation::collection::Key;
use crate::foundation::dismiss::{By, Close, Why};
use crate::overlays::context_menu::ContextMenu;
use crate::overlays::menu::{Menu, MenuItem};
use crate::test_support::{advance, harness, keys, mark, press, redraw};

#[derive(Clone, Default)]
struct Seen {
    chosen: Log<String>,
    closes: Log<Close>,
    opens: Log<bool>,
}

fn menu(seen: &Seen) -> impl Fn(Menu, &mut gpui::Window, &mut gpui::App) -> Menu + 'static {
    let log = seen.chosen.clone();
    move |menu, _, _| {
        let (a, b) = (log.clone(), log.clone());
        menu.item(
            MenuItem::new("back", "Back").on_select(move |k: &Key, _, _| a.push(k.to_string())),
        )
        .item(
            MenuItem::new("inspect", "Inspect")
                .on_select(move |k: &Key, _, _| b.push(k.to_string())),
        )
    }
}

fn mount<'a>(cx: &'a mut TestAppContext, seen: &Seen, disabled: bool) -> &'a mut VisualTestContext {
    mount_with(cx, seen, disabled, false)
}

fn mount_with<'a>(
    cx: &'a mut TestAppContext,
    seen: &Seen,
    disabled: bool,
    focusable: bool,
) -> &'a mut VisualTestContext {
    let seen = seen.clone();
    let cx = harness(cx, move |_, _| {
        let (closes, opens) = (seen.closes.clone(), seen.opens.clone());
        ContextMenu::new("ctx")
            .disabled(disabled)
            .focusable(focusable)
            .area(node("page", Role::Group).w(px(400.)).h(px(300.)))
            .on_open_change(move |open, _, _| opens.push(*open))
            .on_close(move |close, _, _| closes.push(*close))
            .menu(menu(&seen))
    });
    activate(cx);
    cx
}

#[gpui::test]
fn a_right_click_opens_the_menu_at_the_pointer(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = mount(cx, &seen, false);
    let at = point(px(120.), px(90.));
    right_click(cx, at);
    advance(cx, 1_000);
    assert_eq!(label("ctx-menu"), "Menu");
    let menu = mark("ctx-menu").bounds;
    assert!((menu.left() - at.x).abs() <= px(8.));
    assert!(menu.top() >= at.y && menu.top() <= at.y + px(10.));
    assert_eq!(seen.opens.all(), [true]);
}

#[gpui::test]
fn choosing_an_item_closes_the_context_menu(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = mount(cx, &seen, false);
    right_click(cx, point(px(50.), px(50.)));
    press(cx, "ctx-menu-inspect");
    assert_eq!(seen.chosen.all(), ["inspect"]);
    assert_eq!(seen.closes.all(), [Close::new(Why::Chosen, By::Pointer)]);
    advance(cx, 1_000);
    assert!(!shown("ctx-menu"));
}

#[gpui::test]
fn shift_f10_opens_the_menu_from_the_keyboard_on_the_first_item(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = mount_with(cx, &seen, false, true);
    press(cx, "page");
    keys(cx, "shift-f10");
    assert!(shown("ctx-menu"));
    keys(cx, "enter");
    assert_eq!(seen.chosen.all(), ["back"]);
    assert_eq!(seen.closes.all(), [Close::new(Why::Chosen, By::Keyboard)]);
}

#[gpui::test]
fn escape_closes_the_context_menu_and_a_second_right_click_moves_it(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = mount(cx, &seen, false);
    right_click(cx, point(px(50.), px(50.)));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("ctx-menu"));
    assert_eq!(seen.closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    right_click(cx, point(px(60.), px(60.)));
    right_click(cx, point(px(200.), px(150.)));
    advance(cx, 1_000);
    let menu = mark("ctx-menu").bounds;
    assert!((menu.left() - px(200.)).abs() <= px(8.));
}

#[gpui::test]
fn a_disabled_context_menu_ignores_right_clicks(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = mount(cx, &seen, true);
    right_click(cx, point(px(50.), px(50.)));
    keys(cx, "shift-f10");
    advance(cx, 1_000);
    assert!(!shown("ctx-menu"));
    assert!(seen.opens.all().is_empty());
}

#[gpui::test]
fn an_area_is_not_a_tab_stop_unless_it_asks_to_be(cx: &mut TestAppContext) {
    let next = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.focused(cx).is_some()
        })
    };
    let seen = Seen::default();
    let cx = mount(cx, &seen, false);
    assert!(!next(cx), "a plain area added a tab stop");
    let seen = Seen::default();
    let cx = mount_with(cx, &seen, false, true);
    assert!(next(cx));
    keys(cx, "shift-f10");
    assert!(shown("ctx-menu"));
}

#[gpui::test]
fn shift_f10_from_a_focused_child_opens_a_plain_area(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let field = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let (s, f) = (seen.clone(), field.clone());
    let cx = harness(cx, move |_, _| {
        let closes = s.closes.clone();
        ContextMenu::new("ctx")
            .on_close(move |close, _, _| closes.push(*close))
            .area(
                node("page", Role::Group)
                    .w(px(400.))
                    .h(px(300.))
                    .child(node("field", Role::Button).track_focus(&f).size(px(40.))),
            )
            .menu(menu(&s))
    });
    activate(cx);
    cx.update(|window, cx| field.focus(window, cx));
    keys(cx, "shift-f10");
    assert!(shown("ctx-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("ctx-menu"));
    assert_eq!(seen.closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    assert!(cx.update(|window, _| field.is_focused(window)));
}

#[gpui::test]
fn open_at_drives_one_controlled_menu_and_reports_its_close(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let at: Rc<Cell<Option<Point<Pixels>>>> = Rc::default();
    let (s, a) = (seen.clone(), at.clone());
    let cx = harness(cx, move |_, _| {
        let (closes, opens, a2) = (s.closes.clone(), s.opens.clone(), a.clone());
        ContextMenu::new("sheet")
            .open_at(a.get())
            .on_open_change(move |open, _, _| opens.push(*open))
            .on_close(move |close, window, _| {
                closes.push(*close);
                a2.set(None);
                window.refresh();
            })
            .menu(menu(&s))
    });
    activate(cx);
    assert!(!shown("sheet-menu"));
    at.set(Some(point(px(150.), px(120.))));
    redraw(cx);
    advance(cx, 1_000);
    let first = mark("sheet-menu").bounds;
    assert!((first.left() - px(150.)).abs() <= px(8.));
    at.set(Some(point(px(40.), px(60.))));
    redraw(cx);
    advance(cx, 1_000);
    let moved = mark("sheet-menu").bounds;
    assert!((moved.left() - px(40.)).abs() <= px(8.));
    press(cx, "sheet-menu-inspect");
    advance(cx, 1_000);
    assert_eq!(seen.chosen.all(), ["inspect"]);
    assert_eq!(seen.closes.all(), [Close::new(Why::Chosen, By::Pointer)]);
    assert_eq!(seen.opens.all(), [false]);
    assert!(!shown("sheet-menu"));
    at.set(Some(point(px(80.), px(80.))));
    redraw(cx);
    advance(cx, 1_000);
    assert!(shown("sheet-menu"), "a controlled menu did not reopen");
}

#[gpui::test]
fn a_right_click_on_a_second_area_moves_the_one_open_menu(cx: &mut TestAppContext) {
    let (first, second) = (Seen::default(), Seen::default());
    let (f, s) = (first.clone(), second.clone());
    let cx = harness(cx, move |_, _| {
        let cell = |id: &'static str, seen: &Seen| {
            let (closes, opens) = (seen.closes.clone(), seen.opens.clone());
            ContextMenu::new(id)
                .area(
                    node(
                        match id {
                            "a" => "page-a",
                            _ => "page-b",
                        },
                        Role::Group,
                    )
                    .w(px(200.))
                    .h(px(100.)),
                )
                .on_open_change(move |open, _, _| opens.push(*open))
                .on_close(move |close, _, _| closes.push(*close))
                .menu(menu(seen))
        };
        gpui::div().flex().child(cell("a", &f)).child(cell("b", &s))
    });
    activate(cx);
    right_click(cx, point(px(50.), px(50.)));
    advance(cx, 1_000);
    assert!(shown("a-menu"));
    right_click(cx, point(px(250.), px(50.)));
    advance(cx, 1_000);
    assert!(!shown("a-menu"), "two context menus were open at once");
    assert!(shown("b-menu"));
    assert_eq!(first.opens.all(), [true, false]);
    assert_eq!(
        first.closes.all(),
        [Close::new(Why::PressOutside, By::Pointer)]
    );
    assert_eq!(second.opens.all(), [true]);
}
