use gpui::{Role, Styled, TestAppContext, VisualTestContext, point, px};

use super::{Log, activate, label, right_click, shown};
use crate::foundation::a11y::node;
use crate::foundation::collection::Key;
use crate::foundation::dismiss::{By, Close, Why};
use crate::overlays::context_menu::ContextMenu;
use crate::overlays::menu::{Menu, MenuItem};
use crate::test_support::{advance, harness, keys, mark, press};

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
    let seen = seen.clone();
    let cx = harness(cx, move |_, _| {
        let (closes, opens) = (seen.closes.clone(), seen.opens.clone());
        ContextMenu::new("ctx")
            .disabled(disabled)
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
    let cx = mount(cx, &seen, false);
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
