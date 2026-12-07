use std::rc::Rc;

use gpui::{Modifiers, Styled, TestAppContext, px};

use super::{
    Cell, Log, foreground, key, keys_of, list, marks_with, secondary, select_all_keys, shown,
};
use crate::collections::list_box::ListBox;
use crate::foundation::collection::{ItemMeta, Key};
use crate::foundation::selection::SelectionMode;
use crate::test_support::{harness, keys, mark, press, press_with};

fn fruit() -> Rc<[ItemMeta]> {
    list(&["Apple", "Banana", "!Cherry", "Date", "Elderberry"])
}

#[gpui::test]
fn arrows_move_the_active_option_and_space_selects_it(cx: &mut TestAppContext) {
    let (changes, activated) = (Log::<Vec<Key>>::default(), Log::<Key>::default());
    let (c, a) = (changes.clone(), activated.clone());
    let cx = harness(cx, move |_, _| {
        let (c, a) = (c.clone(), a.clone());
        ListBox::new("fruit")
            .items(fruit())
            .w(px(200.))
            .on_selection_change(move |keys, _, _| c.push(keys.to_vec()))
            .on_activate(move |key, _, _| a.push(key.clone()))
    });
    foreground(cx);
    press(cx, "fruit-apple");
    assert_eq!(changes.last(), Some(keys_of(&["apple"])));
    keys(cx, "down down");
    keys(cx, "space");
    assert_eq!(
        changes.last(),
        Some(keys_of(&["date"])),
        "the disabled cherry was not skipped"
    );
    keys(cx, "up enter");
    assert_eq!(changes.last(), Some(keys_of(&["banana"])));
    assert_eq!(activated.all(), keys_of(&["apple", "date", "banana"]));
    keys(cx, "end home");
    keys(cx, "space");
    assert_eq!(changes.last(), Some(keys_of(&["apple"])));
}

#[gpui::test]
fn type_ahead_jumps_to_the_matching_option(cx: &mut TestAppContext) {
    let changes = Log::<Vec<Key>>::default();
    let c = changes.clone();
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        ListBox::new("fruit")
            .items(fruit())
            .on_selection_change(move |keys, _, _| c.push(keys.to_vec()))
    });
    foreground(cx);
    press(cx, "fruit-apple");
    keys(cx, "e space");
    assert_eq!(changes.last(), Some(keys_of(&["elderberry"])));
    keys(cx, "c space");
    assert_eq!(
        changes.last(),
        Some(keys_of(&["elderberry"])),
        "type-ahead landed on a disabled option"
    );
}

#[gpui::test]
fn shift_and_secondary_clicks_extend_and_toggle_a_multiple_selection(cx: &mut TestAppContext) {
    let changes = Log::<Vec<Key>>::default();
    let c = changes.clone();
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        ListBox::new("fruit")
            .items(fruit())
            .selection(SelectionMode::Multiple)
            .on_selection_change(move |keys, _, _| c.push(keys.to_vec()))
    });
    foreground(cx);
    press(cx, "fruit-banana");
    press_with(cx, "fruit-elderberry", Modifiers::shift());
    assert_eq!(
        changes.last(),
        Some(keys_of(&["banana", "date", "elderberry"]))
    );
    let toggle = secondary(cx);
    press_with(cx, "fruit-date", toggle);
    assert_eq!(changes.last(), Some(keys_of(&["banana", "elderberry"])));
    press_with(cx, "fruit-apple", toggle);
    assert_eq!(
        changes.last(),
        Some(keys_of(&["apple", "banana", "elderberry"]))
    );
    press(cx, "fruit-date");
    assert_eq!(changes.last(), Some(keys_of(&["date"])));
    keys(cx, "shift-up");
    assert_eq!(changes.last(), Some(keys_of(&["banana", "date"])));
    keys(cx, select_all_keys());
    assert_eq!(
        changes.last(),
        Some(keys_of(&["apple", "banana", "date", "elderberry"]))
    );
}

#[gpui::test]
fn a_controlled_selection_only_changes_when_the_owner_says_so(cx: &mut TestAppContext) {
    let owned = Cell::new(keys_of(&["banana"]));
    let asked = Log::<Vec<Key>>::default();
    let (o, a) = (owned.clone(), asked.clone());
    let cx = harness(cx, move |_, _| {
        let a = a.clone();
        let o2 = o.clone();
        ListBox::new("fruit")
            .items(fruit())
            .selected(o.get())
            .on_selection_change(move |keys, window, _| {
                a.push(keys.to_vec());
                if keys.first().is_some_and(|key| key.as_ref() != "date") {
                    o2.set(keys.to_vec());
                    window.refresh();
                }
            })
    });
    foreground(cx);
    press(cx, "fruit-date");
    assert_eq!(asked.last(), Some(keys_of(&["date"])));
    assert_eq!(owned.get(), keys_of(&["banana"]));
    keys(cx, "space");
    assert_eq!(asked.len(), 2, "the refused value never reached the list");
    press(cx, "fruit-apple");
    assert_eq!(owned.get(), keys_of(&["apple"]));
}

#[gpui::test]
fn an_uncontrolled_selection_starts_from_its_default(cx: &mut TestAppContext) {
    let changes = Log::<Vec<Key>>::default();
    let c = changes.clone();
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        ListBox::new("fruit")
            .items(fruit())
            .selection(SelectionMode::Multiple)
            .default_selected(keys_of(&["date"]))
            .on_selection_change(move |keys, _, _| c.push(keys.to_vec()))
    });
    foreground(cx);
    let toggle = secondary(cx);
    press_with(cx, "fruit-apple", toggle);
    assert_eq!(changes.last(), Some(keys_of(&["apple", "date"])));
    press_with(cx, "fruit-apple", toggle);
    assert_eq!(changes.last(), Some(keys_of(&["date"])));
}

#[gpui::test]
fn a_disabled_list_box_keeps_its_roles_and_ignores_input(cx: &mut TestAppContext) {
    let changes = Log::<Vec<Key>>::default();
    let c = changes.clone();
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        ListBox::new("fruit")
            .items(fruit())
            .disabled(true)
            .on_selection_change(move |keys, _, _| c.push(keys.to_vec()))
    });
    foreground(cx);
    assert_eq!(mark("fruit").label, "ListBox");
    assert_eq!(mark("fruit-banana").label, "ListBoxOption");
    press(cx, "fruit-banana");
    keys(cx, "down space");
    assert_eq!(changes.len(), 0);
    assert!(shown("fruit-cherry"));
}

#[gpui::test]
fn a_virtualized_list_draws_only_visible_rows_of_five_thousand(cx: &mut TestAppContext) {
    let items: Rc<[ItemMeta]> = (0..5000)
        .map(|ix| ItemMeta::new(format!("row{ix}"), format!("Row {ix}")))
        .collect();
    let changes = Log::<Vec<Key>>::default();
    let c = changes.clone();
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        ListBox::new("big")
            .items(items.clone())
            .selection(SelectionMode::Multiple)
            .virtualized(px(24.))
            .h(px(240.))
            .w(px(200.))
            .on_selection_change(move |keys, _, _| c.push(keys.to_vec()))
    });
    foreground(cx);
    let drawn = marks_with("big-row").len();
    assert!(drawn > 0 && drawn < 40, "drew {drawn} rows");
    press(cx, "big-row1");
    keys(cx, "end");
    assert!(shown("big-row4999"), "end did not scroll the last row in");
    assert!(!shown("big-row1"));
    keys(cx, "space");
    assert_eq!(changes.last().map(|keys| keys.len()), Some(2));
    keys(cx, "shift-up shift-up");
    assert_eq!(changes.last().map(|keys| keys.len()), Some(3));
    keys(cx, select_all_keys());
    assert_eq!(changes.last().map(|keys| keys.len()), Some(5000));
    keys(cx, "home");
    assert!(shown("big-row0"));
    assert_eq!(key("row0").as_ref(), "row0");
}
