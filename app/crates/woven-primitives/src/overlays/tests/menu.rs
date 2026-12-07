use gpui::{
    FocusHandle, InteractiveElement, ParentElement, Styled, TestAppContext, VisualTestContext, div,
    point, px,
};

use super::{Log, activate, move_to, shown, tap, trigger};
use crate::foundation::collection::Key;
use crate::overlays::dropdown_menu::DropdownMenu;
use crate::overlays::menu::{Menu, MenuCheckbox, MenuItem, MenuRadioGroup, MenuSubmenu};
use crate::test_support::{advance, focused_in, harness, hover, keys, mark, press};

#[derive(Clone, Default)]
struct Seen {
    chosen: Log<String>,
    sidebar: Log<bool>,
    autosave: Log<bool>,
    sort: Log<String>,
}

fn file_menu(seen: &Seen) -> impl Fn(Menu, &mut gpui::Window, &mut gpui::App) -> Menu + 'static {
    let seen = seen.clone();
    move |menu, _, _| {
        let pick = |seen: &Seen| {
            let log = seen.chosen.clone();
            move |key: &Key, _: &mut gpui::Window, _: &mut gpui::App| log.push(key.to_string())
        };
        let (sidebar, autosave, sort) = (
            seen.sidebar.clone(),
            seen.autosave.clone(),
            seen.sort.clone(),
        );
        menu.item(MenuItem::new("new", "New file").on_select(pick(&seen)))
            .item(MenuItem::new("open", "Open…").on_select(pick(&seen)))
            .separator()
            .checkbox(
                MenuCheckbox::new("sidebar", "Show sidebar")
                    .default_checked(true)
                    .on_change(move |on, _, _| sidebar.push(*on)),
            )
            .checkbox(
                MenuCheckbox::new("autosave", "Autosave")
                    .close_on_select(true)
                    .on_change(move |on, _, _| autosave.push(*on)),
            )
            .radio_group(
                MenuRadioGroup::new("sort")
                    .default_value("name")
                    .item("name", "Name")
                    .item("date", "Date")
                    .on_change(move |key, _, _| sort.push(key.to_string())),
            )
            .item(
                MenuItem::new("zoom", "Zoom in")
                    .close_on_select(false)
                    .on_select(pick(&seen)),
            )
            .submenu(MenuSubmenu::new("share", "Share").menu({
                let seen = seen.clone();
                move |menu, _, _| {
                    menu.item(MenuItem::new("email", "Email").on_select(pick(&seen)))
                        .item(MenuItem::new("embed", "Embed").on_select(pick(&seen)))
                }
            }))
            .item(MenuItem::new("delete", "Delete").on_select(pick(&seen)))
    }
}

fn mount<'a>(
    cx: &'a mut TestAppContext,
    seen: &Seen,
    handle: &FocusHandle,
) -> &'a mut VisualTestContext {
    let (seen, h) = (seen.clone(), handle.clone());
    let cx = harness(cx, move |_, _| {
        div().p(px(40.)).child(
            DropdownMenu::new("file")
                .trigger(trigger("file-trigger").track_focus(&h))
                .menu(file_menu(&seen)),
        )
    });
    activate(cx);
    cx
}

fn opener(cx: &mut TestAppContext) -> FocusHandle {
    cx.update(|cx| cx.focus_handle().tab_stop(true))
}

fn open_with_keys<'a>(
    cx: &'a mut TestAppContext,
    seen: &Seen,
    key: &'static str,
) -> (&'a mut VisualTestContext, FocusHandle) {
    let handle = opener(cx);
    let cx = mount(cx, seen, &handle);
    cx.update(|window, cx| handle.focus(window, cx));
    tap(cx, key);
    assert!(shown("file-menu"));
    (cx, handle)
}

#[gpui::test]
fn checkbox_and_radio_items_keep_the_menu_open_by_default(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "file-trigger");
    press(cx, "file-menu-sidebar");
    advance(cx, 1_000);
    assert!(shown("file-menu"), "a checkbox item leaves the menu open");
    assert_eq!(seen.sidebar.all(), [false]);
    press(cx, "file-menu-date");
    advance(cx, 1_000);
    assert!(shown("file-menu"), "a radio item leaves the menu open");
    assert_eq!(seen.sort.all(), ["date"]);
    press(cx, "file-menu-sidebar");
    assert_eq!(seen.sidebar.all(), [false, true]);
}

#[gpui::test]
fn choosing_the_radio_item_already_chosen_reports_no_change(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "file-trigger");
    press(cx, "file-menu-name");
    assert!(seen.sort.all().is_empty());
    assert!(shown("file-menu"));
}

#[gpui::test]
fn an_item_with_close_on_select_off_runs_and_keeps_the_menu_open(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "file-trigger");
    press(cx, "file-menu-zoom");
    advance(cx, 1_000);
    assert_eq!(seen.chosen.all(), ["zoom"]);
    assert!(shown("file-menu"));
}

#[gpui::test]
fn a_checkbox_with_close_on_select_closes_the_menu_and_keeps_its_value(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "file-trigger");
    press(cx, "file-menu-autosave");
    advance(cx, 1_000);
    assert!(!shown("file-menu"));
    press(cx, "file-trigger");
    press(cx, "file-menu-autosave");
    assert_eq!(seen.autosave.all(), [true, false]);
}

#[gpui::test]
fn enter_and_space_on_the_trigger_open_the_menu_on_its_first_item(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let (cx, handle) = open_with_keys(cx, &seen, "enter");
    keys(cx, "enter");
    assert_eq!(seen.chosen.all(), ["new"]);
    advance(cx, 1_000);
    assert!(focused_in(cx, &handle));
    tap(cx, "space");
    assert!(shown("file-menu"));
    keys(cx, "enter");
    assert_eq!(seen.chosen.all(), ["new", "new"]);
}

#[gpui::test]
fn page_up_and_page_down_move_to_the_first_and_last_items(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let (cx, _) = open_with_keys(cx, &seen, "enter");
    keys(cx, "pagedown enter");
    assert_eq!(seen.chosen.all(), ["delete"]);
    advance(cx, 1_000);
    tap(cx, "enter");
    keys(cx, "down down pageup enter");
    assert_eq!(seen.chosen.all(), ["delete", "new"]);
}

#[gpui::test]
fn space_continues_a_type_ahead_search_instead_of_choosing(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let (cx, _) = open_with_keys(cx, &seen, "enter");
    keys(cx, "s h o w space");
    assert!(seen.sidebar.all().is_empty(), "space kept searching");
    keys(cx, "enter");
    assert_eq!(seen.sidebar.all(), [false], "the search found Show sidebar");
    assert!(shown("file-menu"));
}

#[gpui::test]
fn space_chooses_once_the_search_no_longer_matches(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let (cx, _) = open_with_keys(cx, &seen, "enter");
    keys(cx, "z space");
    assert_eq!(seen.chosen.all(), ["zoom"]);
}

#[gpui::test]
fn repeating_a_letter_cycles_through_the_items_that_start_with_it(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let (cx, _) = open_with_keys(cx, &seen, "enter");
    keys(cx, "d");
    advance(cx, 800);
    keys(cx, "d enter");
    assert_eq!(seen.chosen.all(), ["delete"], "Date, then Delete");
}

#[gpui::test]
fn resting_on_a_sibling_once_the_corridor_expires_highlights_it(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "file-trigger");
    hover(cx, "file-menu-share");
    advance(cx, 150);
    assert!(shown("file-menu-share-menu"));
    let row = mark("file-menu-share").bounds;
    let sub = mark("file-menu-share-submenu-surface").bounds;
    move_to(cx, point(row.right() - px(10.), row.center().y));
    move_to(cx, point(sub.left() - px(4.), row.bottom() + px(6.)));
    assert!(shown("file-menu-share-menu"), "the corridor holds it");
    advance(cx, 1_000);
    assert!(!shown("file-menu-share-menu"));
    keys(cx, "enter");
    assert_eq!(seen.chosen.all(), ["delete"]);
}

#[gpui::test]
fn enter_and_space_on_a_submenu_trigger_open_it_on_its_first_item(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let (cx, _) = open_with_keys(cx, &seen, "enter");
    keys(cx, "end up");
    keys(cx, "enter");
    assert!(shown("file-menu-share-menu"));
    keys(cx, "enter");
    assert_eq!(seen.chosen.all(), ["email"]);
    advance(cx, 1_000);
    tap(cx, "enter");
    keys(cx, "end up space");
    assert!(shown("file-menu-share-menu"));
    keys(cx, "down enter");
    assert_eq!(seen.chosen.all(), ["email", "embed"]);
}

#[gpui::test]
fn escape_with_a_pointer_opened_submenu_closes_only_the_submenu(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "file-trigger");
    hover(cx, "file-menu-share");
    advance(cx, 150);
    assert!(shown("file-menu-share-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("file-menu-share-menu"));
    assert!(shown("file-menu"));
}

#[gpui::test]
fn clicking_the_open_trigger_closes_the_menu(cx: &mut TestAppContext) {
    let (seen, handle) = (Seen::default(), opener(cx));
    let cx = mount(cx, &seen, &handle);
    press(cx, "file-trigger");
    assert!(shown("file-menu"));
    press(cx, "file-trigger");
    advance(cx, 1_000);
    assert!(!shown("file-menu"));
}
