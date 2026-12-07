use gpui::{
    FocusHandle, InteractiveElement, ParentElement, Styled, TestAppContext, VisualTestContext, div,
    point, px,
};

use super::{Log, activate, label, move_to, shown, trigger};
use crate::foundation::collection::Key;
use crate::foundation::dismiss::{By, Close, Why};
use crate::overlays::dropdown_menu::DropdownMenu;
use crate::overlays::menu::{Menu, MenuCheckbox, MenuItem, MenuRadioGroup, MenuSubmenu};
use crate::test_support::{advance, focused_in, harness, hover, keys, mark, press};

#[derive(Clone, Default)]
struct Seen {
    chosen: Log<String>,
    closes: Log<Close>,
    checks: Log<bool>,
    radios: Log<String>,
}

fn build(seen: &Seen) -> impl Fn(Menu, &mut gpui::Window, &mut gpui::App) -> Menu + 'static {
    let seen = seen.clone();
    move |menu, _, _| {
        let pick = |seen: &Seen| {
            let log = seen.chosen.clone();
            move |key: &Key, _: &mut gpui::Window, _: &mut gpui::App| log.push(key.to_string())
        };
        let (checks, radios) = (seen.checks.clone(), seen.radios.clone());
        menu.item(
            MenuItem::new("copy", "Copy")
                .shortcut("cmd-c")
                .on_select(pick(&seen)),
        )
        .item(
            MenuItem::new("cut", "Cut")
                .disabled(true)
                .on_select(pick(&seen)),
        )
        .item(MenuItem::new("paste", "Paste").on_select(pick(&seen)))
        .separator()
        .checkbox(
            MenuCheckbox::new("wrap", "Word wrap").on_change(move |on, _, _| checks.push(*on)),
        )
        .radio_group(
            MenuRadioGroup::new("density")
                .default_value("cozy")
                .item("cozy", "Cozy")
                .item("compact", "Compact")
                .on_change(move |key, _, _| radios.push(key.to_string())),
        )
        .submenu(MenuSubmenu::new("share", "Share").menu({
            let seen = seen.clone();
            move |menu, _, _| {
                menu.item(MenuItem::new("mail", "Mail").on_select(pick(&seen)))
                    .item(MenuItem::new("link", "Copy link").on_select(pick(&seen)))
            }
        }))
        .item(
            MenuItem::new("delete", "Delete")
                .destructive(true)
                .on_select(pick(&seen)),
        )
    }
}

fn mount<'a>(
    cx: &'a mut TestAppContext,
    seen: &Seen,
    handle: &FocusHandle,
) -> &'a mut VisualTestContext {
    let (seen, h) = (seen.clone(), handle.clone());
    let cx = harness(cx, move |_, _| {
        let closes = seen.closes.clone();
        div().p(px(40.)).child(
            DropdownMenu::new("dd")
                .trigger(trigger("edit").track_focus(&h))
                .on_close(move |close, _, _| closes.push(*close))
                .menu(build(&seen)),
        )
    });
    activate(cx);
    cx
}

fn opener(cx: &mut TestAppContext) -> FocusHandle {
    cx.update(|cx| cx.focus_handle().tab_stop(true))
}

#[gpui::test]
fn pressing_the_trigger_opens_a_menu_with_menu_roles(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "edit");
    assert_eq!(label("dd-menu"), "Menu");
    assert_eq!(label("dd-menu-copy"), "MenuItem");
    assert_eq!(label("dd-menu-wrap"), "MenuItemCheckBox");
    assert_eq!(label("dd-menu-cozy"), "MenuItemRadio");
    press(cx, "dd-menu-paste");
    assert_eq!(seen.chosen.all(), ["paste"]);
    assert_eq!(seen.closes.all(), [Close::new(Why::Chosen, By::Pointer)]);
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
}

#[gpui::test]
fn down_opens_the_menu_and_arrows_skip_disabled_items(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    cx.update(|window, cx| handle.focus(window, cx));
    keys(cx, "down");
    assert!(shown("dd-menu"));
    keys(cx, "down enter");
    assert_eq!(seen.chosen.all(), ["paste"], "cut is disabled and skipped");
    assert_eq!(seen.closes.all(), [Close::new(Why::Chosen, By::Keyboard)]);
    advance(cx, 1_000);
    assert!(
        focused_in(cx, &handle),
        "choosing returns focus to the trigger"
    );
}

#[gpui::test]
fn up_opens_on_the_last_item_and_type_ahead_jumps_by_prefix(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    cx.update(|window, cx| handle.focus(window, cx));
    keys(cx, "up enter");
    assert_eq!(seen.chosen.all(), ["delete"]);
    advance(cx, 1_000);
    keys(cx, "down p enter");
    assert_eq!(seen.chosen.all(), ["delete", "paste"]);
}

#[gpui::test]
fn checkbox_and_radio_items_keep_their_uncontrolled_values(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "edit");
    press(cx, "dd-menu-wrap");
    press(cx, "edit");
    advance(cx, 1_000);
    press(cx, "edit");
    press(cx, "dd-menu-wrap");
    assert_eq!(seen.checks.all(), [true, false]);
    press(cx, "dd-menu-compact");
    assert_eq!(seen.radios.all(), ["compact"]);
    assert!(shown("dd-menu"));
    assert_eq!(seen.closes.all(), [Close::new(Why::Toggled, By::Pointer)]);
}

#[gpui::test]
fn right_opens_a_submenu_left_closes_it_and_a_choice_closes_the_chain(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    cx.update(|window, cx| handle.focus(window, cx));
    keys(cx, "down s");
    keys(cx, "right");
    assert!(shown("dd-menu-share-menu"));
    keys(cx, "left");
    advance(cx, 1_000);
    assert!(!shown("dd-menu-share-menu"));
    assert!(shown("dd-menu"));
    keys(cx, "right down enter");
    assert_eq!(seen.chosen.all(), ["link"]);
    assert_eq!(seen.closes.all(), [Close::new(Why::Chosen, By::Keyboard)]);
    advance(cx, 1_000);
    assert!(!shown("dd-menu") && !shown("dd-menu-share-menu"));
    assert!(focused_in(cx, &handle));
}

#[gpui::test]
fn escape_unwinds_the_submenu_before_the_menu(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    cx.update(|window, cx| handle.focus(window, cx));
    keys(cx, "down s right");
    assert!(shown("dd-menu-share-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dd-menu-share-menu") && shown("dd-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
    assert_eq!(seen.closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    assert!(focused_in(cx, &handle));
}

#[gpui::test]
fn hovering_a_submenu_opens_it_and_the_corridor_holds_it_across_a_sibling(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "edit");
    hover(cx, "dd-menu-share");
    advance(cx, 100);
    assert!(shown("dd-menu-share-menu"));
    let row = mark("dd-menu-share").bounds;
    let sub = mark("dd-menu-share-submenu-surface").bounds;
    let start = point(row.right() - px(10.), row.center().y);
    move_to(cx, start);
    let across = point(sub.left() - px(4.), row.bottom() + px(6.));
    move_to(cx, across);
    advance(cx, 100);
    assert!(
        shown("dd-menu-share-menu"),
        "the safe triangle keeps the submenu"
    );
    move_to(cx, mark("dd-menu-share-menu-link").center());
    advance(cx, 1_000);
    assert!(shown("dd-menu-share-menu"));
    press(cx, "dd-menu-share-menu-link");
    assert_eq!(seen.chosen.all(), ["link"]);
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
}

#[gpui::test]
fn moving_to_a_sibling_outside_the_corridor_closes_the_submenu(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "edit");
    hover(cx, "dd-menu-share");
    advance(cx, 100);
    assert!(shown("dd-menu-share-menu"));
    move_to(cx, mark("dd-menu-copy").center());
    move_to(cx, mark("dd-menu-copy").center() + point(px(2.), px(0.)));
    advance(cx, 1_000);
    assert!(!shown("dd-menu-share-menu"));
    assert!(shown("dd-menu"));
}

#[gpui::test]
fn a_controlled_menu_stays_open_until_its_owner_closes_it(cx: &mut TestAppContext) {
    let changes: Log<bool> = Log::default();
    let log = changes.clone();
    let seen = Seen::default();
    let s = seen.clone();
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        div().p(px(40.)).child(
            DropdownMenu::new("dd")
                .trigger(trigger("edit"))
                .open(true)
                .on_open_change(move |open, _, _| log.push(*open))
                .menu(build(&s)),
        )
    });
    press(cx, "dd-menu-copy");
    assert_eq!(seen.chosen.all(), ["copy"]);
    assert_eq!(changes.all(), [false]);
    advance(cx, 1_000);
    assert!(shown("dd-menu"));
}

#[gpui::test]
fn a_disabled_dropdown_never_opens(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let s = seen.clone();
    let cx = harness(cx, move |_, _| {
        div().p(px(40.)).child(
            DropdownMenu::new("dd")
                .trigger(trigger("edit"))
                .disabled(true)
                .menu(build(&s)),
        )
    });
    press(cx, "edit");
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
}

#[gpui::test]
fn hovering_out_to_a_second_level_submenu_keeps_the_whole_chain_open(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let s = seen.clone();
    let handle = opener(cx);
    let h = handle.clone();
    let cx = harness(cx, move |_, _| {
        let pick = |seen: &Seen| {
            let log = seen.chosen.clone();
            move |key: &Key, _: &mut gpui::Window, _: &mut gpui::App| log.push(key.to_string())
        };
        let seen = s.clone();
        div().p(px(40.)).child(
            DropdownMenu::new("dd")
                .trigger(trigger("edit").track_focus(&h))
                .menu(move |menu, _, _| {
                    let seen = seen.clone();
                    menu.item(MenuItem::new("copy", "Copy").on_select(pick(&seen)))
                        .submenu(MenuSubmenu::new("share", "Share").menu({
                            let seen = seen.clone();
                            move |menu, _, _| {
                                let seen = seen.clone();
                                menu.item(MenuItem::new("mail", "Mail link").on_select(pick(&seen)))
                                    .submenu(MenuSubmenu::new("more", "More").menu(
                                        move |menu, _, _| {
                                            menu.item(
                                                MenuItem::new("nearby", "Nearby device")
                                                    .on_select(pick(&seen)),
                                            )
                                        },
                                    ))
                            }
                        }))
                }),
        )
    });
    press(cx, "edit");
    assert!(shown("dd-menu"));
    hover(cx, "dd-menu-share");
    advance(cx, 150);
    assert!(shown("dd-menu-share-menu"));
    hover(cx, "dd-menu-share-menu-more");
    advance(cx, 150);
    assert!(shown("dd-menu-share-menu-more-menu"));
    hover(cx, "dd-menu-share-menu-more-menu-nearby");
    advance(cx, 1_000);
    assert!(shown("dd-menu"));
    assert!(shown("dd-menu-share-menu"));
    assert!(shown("dd-menu-share-menu-more-menu"));
    press(cx, "dd-menu-share-menu-more-menu-nearby");
    assert_eq!(seen.chosen.all(), ["nearby"]);
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
}
