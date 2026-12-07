use std::rc::Rc;

use gpui::{Modifiers, Styled, TestAppContext, px};

use super::{
    Cell, Log, foreground, key, keys_of, list, marks_with, secondary, select_all_keys, shown,
};
use crate::collections::list_box::{Activation, ListBox, ListBoxSnapshot};
use crate::foundation::collection::{ItemMeta, Key};
use crate::foundation::selection::SelectionMode;
use crate::foundation::styling::Primitive;
use crate::test_support::{advance, harness, keys, mark, press, press_with};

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
            .activation(Activation::Manual)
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
            .activation(Activation::Manual)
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
            .activation(Activation::Automatic)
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
    keys(cx, "down");
    assert_eq!(
        changes.last(),
        Some(keys_of(&["date"])),
        "an arrow in an automatic multiple list did not replace the selection"
    );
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
            .activation(Activation::Automatic)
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
    assert_eq!(
        changes.last().map(|keys| keys.len()),
        Some(4),
        "the range dropped the row chosen before it"
    );
    keys(cx, select_all_keys());
    assert_eq!(changes.last().map(|keys| keys.len()), Some(5000));
    keys(cx, "home");
    assert!(shown("big-row0"));
    assert_eq!(key("row0").as_ref(), "row0");
}

fn toppings() -> Rc<[ItemMeta]> {
    list(&[
        "Basil", "Cheese", "Garlic", "Mushroom", "!Olive", "Onion", "Pepper", "Tomato",
    ])
}

struct Seen {
    changes: Log<Vec<Key>>,
    snaps: Log<ListBoxSnapshot>,
}

impl Seen {
    fn active(&self) -> Option<Key> {
        self.snaps.last().and_then(|snap| snap.active)
    }
}

fn toppings_list(
    cx: &mut TestAppContext,
    build: impl Fn(ListBox) -> ListBox + 'static,
) -> (&mut gpui::VisualTestContext, Seen) {
    let seen = Seen {
        changes: Log::default(),
        snaps: Log::default(),
    };
    let (c, s) = (seen.changes.clone(), seen.snaps.clone());
    let cx = harness(cx, move |_, _| {
        let (c, s) = (c.clone(), s.clone());
        build(ListBox::new("top").items(toppings()).w(px(200.)))
            .on_selection_change(move |keys, _, _| c.push(keys.to_vec()))
            .style_root(move |el, snap, _, _| {
                s.push(snap.clone());
                el
            })
    });
    foreground(cx);
    (cx, seen)
}

fn tab_in(cx: &mut gpui::VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn focus_lands_on_the_selected_option_and_the_selection_follows_the_arrows(
    cx: &mut TestAppContext,
) {
    let (cx, seen) = toppings_list(cx, |list| list.default_selected(keys_of(&["onion"])));
    tab_in(cx);
    assert_eq!(seen.active(), Some(key("onion")));
    keys(cx, "down");
    assert_eq!(seen.active(), Some(key("pepper")));
    assert_eq!(seen.changes.last(), Some(keys_of(&["pepper"])));
    keys(cx, "up up");
    assert_eq!(
        seen.changes.last(),
        Some(keys_of(&["mushroom"])),
        "the disabled olive was not skipped"
    );
    keys(cx, "end");
    assert_eq!(seen.changes.last(), Some(keys_of(&["tomato"])));
}

#[gpui::test]
fn with_nothing_selected_focus_lands_on_the_first_option_and_arrows_wrap(cx: &mut TestAppContext) {
    let (cx, seen) = toppings_list(cx, |list| list);
    tab_in(cx);
    assert_eq!(seen.active(), Some(key("basil")));
    assert!(seen.changes.all().is_empty(), "focus alone chose an option");
    keys(cx, "down");
    assert_eq!(seen.changes.last(), Some(keys_of(&["cheese"])));
    keys(cx, "end down");
    assert_eq!(seen.active(), Some(key("basil")));
    assert_eq!(seen.changes.last(), Some(keys_of(&["basil"])));
}

#[gpui::test]
fn with_loop_off_arrows_stop_at_the_ends(cx: &mut TestAppContext) {
    let (cx, seen) = toppings_list(cx, |list| {
        list.wrap(false)
            .default_selected(keys_of(&["tomato"]))
            .activation(Activation::Manual)
    });
    tab_in(cx);
    keys(cx, "down");
    assert_eq!(seen.active(), Some(key("tomato")));
}

#[gpui::test]
fn typing_in_a_single_list_selects_the_option_it_lands_on(cx: &mut TestAppContext) {
    let (single, seen) = toppings_list(cx, |list| list);
    tab_in(single);
    keys(single, "o");
    assert_eq!(seen.active(), Some(key("onion")), "typing landed on olive");
    assert_eq!(seen.changes.last(), Some(keys_of(&["onion"])));
}

#[gpui::test]
fn typing_in_a_multiple_list_moves_focus_without_selecting(cx: &mut TestAppContext) {
    let (cx, seen) = toppings_list(cx, |list| list.selection(SelectionMode::Multiple));
    tab_in(cx);
    keys(cx, "p");
    assert_eq!(seen.active(), Some(key("pepper")));
    assert!(seen.changes.all().is_empty());
}

#[gpui::test]
fn presses_and_space_toggle_options_in_a_multiple_list(cx: &mut TestAppContext) {
    let (cx, seen) = toppings_list(cx, |list| list.selection(SelectionMode::Multiple));
    press(cx, "top-cheese");
    press(cx, "top-onion");
    assert_eq!(seen.changes.last(), Some(keys_of(&["cheese", "onion"])));
    press(cx, "top-cheese");
    assert_eq!(seen.changes.last(), Some(keys_of(&["onion"])));
    keys(cx, "down");
    assert_eq!(seen.active(), Some(key("garlic")));
    assert_eq!(
        seen.changes.last(),
        Some(keys_of(&["onion"])),
        "an arrow changed a manual multiple selection"
    );
    keys(cx, "space");
    assert_eq!(seen.changes.last(), Some(keys_of(&["garlic", "onion"])));
}

#[gpui::test]
fn a_second_shift_press_changes_the_range_and_keeps_what_was_chosen_before_it(
    cx: &mut TestAppContext,
) {
    let (cx, seen) = toppings_list(cx, |list| list.selection(SelectionMode::Multiple));
    press(cx, "top-tomato");
    press(cx, "top-basil");
    press_with(cx, "top-mushroom", Modifiers::shift());
    assert_eq!(
        seen.changes.last(),
        Some(keys_of(&[
            "basil", "cheese", "garlic", "mushroom", "tomato"
        ]))
    );
    press_with(cx, "top-cheese", Modifiers::shift());
    assert_eq!(
        seen.changes.last(),
        Some(keys_of(&["basil", "cheese", "tomato"]))
    );
    press(cx, "top-mushroom");
    press_with(cx, "top-pepper", Modifiers::shift());
    assert!(
        !seen.changes.last().unwrap().contains(&key("olive")),
        "a range picked the disabled olive"
    );
}

#[gpui::test]
fn shift_space_selects_from_the_last_option_chosen_to_the_focused_one(cx: &mut TestAppContext) {
    let (cx, seen) = toppings_list(cx, |list| list.selection(SelectionMode::Multiple));
    press(cx, "top-basil");
    keys(cx, "down down shift-space");
    assert_eq!(
        seen.changes.last(),
        Some(keys_of(&["basil", "cheese", "garlic"]))
    );
}

#[gpui::test]
fn select_all_twice_selects_every_enabled_option_then_none(cx: &mut TestAppContext) {
    let (cx, seen) = toppings_list(cx, |list| list.selection(SelectionMode::Multiple));
    press(cx, "top-basil");
    keys(cx, select_all_keys());
    assert_eq!(
        seen.changes.last(),
        Some(keys_of(&[
            "basil", "cheese", "garlic", "mushroom", "onion", "pepper", "tomato"
        ]))
    );
    keys(cx, select_all_keys());
    assert_eq!(seen.changes.last(), Some(Vec::new()));
    press_with(cx, "top-garlic", Modifiers::shift());
    assert_eq!(
        seen.changes.last(),
        Some(keys_of(&["garlic"])),
        "a shift press after clearing reused the old anchor"
    );
}

#[gpui::test]
fn select_all_does_nothing_in_a_single_list(cx: &mut TestAppContext) {
    let (cx, seen) = toppings_list(cx, |list| list.default_selected(keys_of(&["basil"])));
    tab_in(cx);
    keys(cx, select_all_keys());
    assert!(seen.changes.all().is_empty());
}

#[gpui::test]
fn shift_arrows_never_wrap_past_the_end(cx: &mut TestAppContext) {
    let (cx, seen) = toppings_list(cx, |list| list.selection(SelectionMode::Multiple));
    press(cx, "top-pepper");
    keys(cx, "shift-down shift-down");
    assert_eq!(seen.active(), Some(key("tomato")));
    assert_eq!(seen.changes.last(), Some(keys_of(&["pepper", "tomato"])));
}

#[gpui::test]
fn space_continues_a_type_ahead_search_that_still_matches(cx: &mut TestAppContext) {
    let changes = Log::<Vec<Key>>::default();
    let snaps = Log::<ListBoxSnapshot>::default();
    let (c, s) = (changes.clone(), snaps.clone());
    let cx = harness(cx, move |_, _| {
        let (c, s) = (c.clone(), s.clone());
        ListBox::new("veg")
            .items(list(&["Red Onion", "Red Pepper", "Rocket"]))
            .activation(Activation::Manual)
            .on_selection_change(move |keys, _, _| c.push(keys.to_vec()))
            .style_root(move |el, snap, _, _| {
                s.push(snap.clone());
                el
            })
    });
    foreground(cx);
    tab_in(cx);
    keys(cx, "r e d space p");
    assert_eq!(
        snaps.last().and_then(|snap| snap.active),
        Some(key("red pepper"))
    );
    assert!(changes.all().is_empty(), "space chose instead of searching");
    advance(cx, 2000);
    keys(cx, "space");
    assert_eq!(changes.last(), Some(keys_of(&["red pepper"])));
}
