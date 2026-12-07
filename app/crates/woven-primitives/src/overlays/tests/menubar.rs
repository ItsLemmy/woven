use gpui::{TestAppContext, VisualTestContext};

use super::{Log, activate, label, shown};
use crate::foundation::collection::Key;
use crate::overlays::menu::{Menu, MenuItem};
use crate::overlays::menubar::Menubar;
use crate::test_support::{advance, harness, hover, keys, press};

fn bar(chosen: &Log<String>) -> Menubar {
    let item = |key: &'static str, label: &'static str, log: &Log<String>| {
        let log = log.clone();
        MenuItem::new(key, label).on_select(move |k: &Key, _, _| log.push(k.to_string()))
    };
    let (a, b, c) = (chosen.clone(), chosen.clone(), chosen.clone());
    Menubar::new("bar")
        .menu("file", "File", move |menu: Menu, _, _| {
            menu.item(item("new", "New tab", &a))
                .item(item("close", "Close tab", &a))
        })
        .disabled_menu("history", "History")
        .menu("edit", "Edit", move |menu: Menu, _, _| {
            menu.item(item("undo", "Undo", &b))
                .item(item("redo", "Redo", &b))
        })
        .menu("view", "View", move |menu: Menu, _, _| {
            menu.item(item("zoom", "Zoom", &c))
        })
}

fn mount<'a>(cx: &'a mut TestAppContext, chosen: &Log<String>) -> &'a mut VisualTestContext {
    let chosen = chosen.clone();
    let cx = harness(cx, move |_, _| bar(&chosen));
    activate(cx);
    cx
}

#[gpui::test]
fn the_bar_has_menubar_role_and_its_triggers_are_menu_items(cx: &mut TestAppContext) {
    let chosen = Log::default();
    let cx = mount(cx, &chosen);
    assert_eq!(label("bar"), "MenuBar");
    assert_eq!(label("bar-file"), "MenuItem");
    press(cx, "bar-file");
    assert_eq!(label("bar-file-menu"), "Menu");
    press(cx, "bar-file-menu-close");
    assert_eq!(chosen.all(), ["close"]);
    advance(cx, 1_000);
    assert!(!shown("bar-file-menu"));
}

#[gpui::test]
fn hovering_another_trigger_while_open_switches_menus(cx: &mut TestAppContext) {
    let chosen = Log::default();
    let cx = mount(cx, &chosen);
    hover(cx, "bar-edit");
    assert!(!shown("bar-edit-menu"), "hover alone opens nothing");
    press(cx, "bar-file");
    hover(cx, "bar-edit");
    assert!(shown("bar-edit-menu"));
    assert!(!shown("bar-file-menu"));
    press(cx, "bar-edit");
    advance(cx, 1_000);
    assert!(
        shown("bar-edit-menu"),
        "a press on a trigger whose menu pointing opened keeps it"
    );
    press(cx, "bar-edit");
    advance(cx, 1_000);
    assert!(!shown("bar-edit-menu"));
}

#[gpui::test]
fn pointing_at_a_disabled_trigger_closes_the_open_menu_and_keeps_menu_mode(
    cx: &mut TestAppContext,
) {
    let chosen = Log::default();
    let cx = mount(cx, &chosen);
    press(cx, "bar-file");
    assert!(shown("bar-file-menu"));
    hover(cx, "bar-history");
    advance(cx, 1_000);
    assert!(!shown("bar-file-menu"));
    assert!(!shown("bar-history-menu"));
    hover(cx, "bar-view");
    assert!(
        shown("bar-view-menu"),
        "pointing at the next trigger opens its menu"
    );
}

#[gpui::test]
fn a_press_on_the_trigger_that_opened_its_menu_closes_it(cx: &mut TestAppContext) {
    let chosen = Log::default();
    let cx = mount(cx, &chosen);
    press(cx, "bar-file");
    assert!(shown("bar-file-menu"));
    press(cx, "bar-file");
    advance(cx, 1_000);
    assert!(!shown("bar-file-menu"));
    hover(cx, "bar-edit");
    assert!(!shown("bar-edit-menu"), "closing ends menu mode");
}

#[gpui::test]
fn up_on_a_trigger_opens_its_menu_on_the_last_item(cx: &mut TestAppContext) {
    let chosen = Log::default();
    let cx = mount(cx, &chosen);
    press(cx, "bar-file");
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("bar-file-menu"));
    keys(cx, "up");
    assert!(shown("bar-file-menu"));
    keys(cx, "enter");
    assert_eq!(chosen.all(), ["close"]);
}

#[gpui::test]
fn right_from_inside_an_open_menu_opens_the_next_menu_on_its_first_item(cx: &mut TestAppContext) {
    let chosen = Log::default();
    let cx = mount(cx, &chosen);
    press(cx, "bar-file");
    keys(cx, "escape");
    advance(cx, 1_000);
    keys(cx, "down right");
    assert!(shown("bar-edit-menu"));
    keys(cx, "enter");
    assert_eq!(chosen.all(), ["undo"]);
}

#[gpui::test]
fn left_and_right_switch_menus_while_open_and_rove_when_closed(cx: &mut TestAppContext) {
    let chosen = Log::default();
    let cx = mount(cx, &chosen);
    press(cx, "bar-file");
    keys(cx, "right");
    assert!(shown("bar-edit-menu"), "history is disabled and skipped");
    keys(cx, "left");
    assert!(shown("bar-file-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("bar-file-menu"));
    keys(cx, "right right down");
    assert!(shown("bar-view-menu"));
    keys(cx, "enter");
    assert_eq!(chosen.all(), ["zoom"]);
}

#[gpui::test]
fn a_controlled_menubar_reports_the_menu_to_open(cx: &mut TestAppContext) {
    let changes: Log<Option<String>> = Log::default();
    let log = changes.clone();
    let chosen = Log::default();
    let cx = harness(cx, move |_, _| {
        let log = log.clone();
        bar(&chosen)
            .value(None)
            .on_change(move |open, _, _| log.push(open.as_ref().map(|k| k.to_string())))
    });
    press(cx, "bar-view");
    assert_eq!(changes.all(), [Some("view".to_string())]);
    advance(cx, 1_000);
    assert!(!shown("bar-view-menu"));
}
