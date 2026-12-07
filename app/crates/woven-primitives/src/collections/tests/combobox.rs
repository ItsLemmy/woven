use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Entity, Styled, TestAppContext, VisualTestContext, px};

use super::{
    Cell, Log, commit, compose, focused, foreground, key, list, marks_with, select_all_keys, shown,
    text_of,
};
use crate::collections::combobox::{Combobox, ComboboxState};
use crate::collections::filter::Filter;
use crate::foundation::collection::{ItemMeta, Key};
use crate::test_support::{harness, keys, mark, press, type_text};
use crate::text::input::TextInput;

fn cities() -> Rc<[ItemMeta]> {
    list(&["Amsterdam", "Berlin", "!Bern", "Lisbon", "London", "Madrid"])
}

struct Mounted<'a> {
    cx: &'a mut VisualTestContext,
    state: Entity<ComboboxState>,
    input: Entity<TextInput>,
    changes: Log<Option<Key>>,
}

fn mount(cx: &mut TestAppContext, custom: bool, value: Option<Cell<Option<Key>>>) -> Mounted<'_> {
    let changes = Log::<Option<Key>>::default();
    let slot: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let (c, seen) = (changes.clone(), slot.clone());
    let cx = harness(cx, move |window, cx| {
        let state = window.use_keyed_state("city-state", cx, ComboboxState::new);
        seen.replace(Some(state.clone()));
        let c = c.clone();
        let combo = Combobox::new("city")
            .state(&state)
            .items(cities())
            .filter(Filter::Contains)
            .allow_custom(custom)
            .placeholder("City")
            .w(px(240.))
            .on_change(move |value, _, _| c.push(value.clone()));
        match &value {
            Some(owned) => combo.value(owned.get()),
            None => combo,
        }
    });
    foreground(cx);
    let state = slot.borrow().clone().expect("the combobox rendered");
    let input = cx.read(|cx| state.read(cx).input().clone());
    Mounted {
        cx,
        state,
        input,
        changes,
    }
}

fn is_open(cx: &mut VisualTestContext, state: &Entity<ComboboxState>) -> bool {
    cx.read(|cx| state.read(cx).is_open())
}

#[gpui::test]
fn typing_filters_options_and_enter_chooses_the_first_match(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    assert!(focused(m.cx, &m.input));
    assert!(!shown("city-popup-surface"));
    type_text(m.cx, "on");
    assert!(shown("city-popup-surface"));
    assert_eq!(marks_with("city-l"), ["city-london", "city-lisbon"]);
    assert!(!shown("city-berlin"));
    assert!(
        focused(m.cx, &m.input),
        "the popup took focus from the input"
    );
    keys(m.cx, "down");
    keys(m.cx, "enter");
    assert_eq!(m.changes.last(), Some(Some(key("lisbon"))));
    assert_eq!(text_of(m.cx, &m.input), "Lisbon");
    assert!(!shown("city-popup-surface"));
    assert_eq!(mark("city").label, "ComboBox");
}

#[gpui::test]
fn escape_first_closes_the_popup_then_clears_the_input(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    type_text(m.cx, "lon");
    keys(m.cx, "enter");
    assert_eq!(m.changes.last(), Some(Some(key("london"))));
    type_text(m.cx, "x");
    assert!(shown("city-popup-surface"));
    keys(m.cx, "escape");
    assert!(!shown("city-popup-surface"));
    assert_eq!(
        text_of(m.cx, &m.input),
        "London",
        "escape kept text nobody chose"
    );
    assert_eq!(m.changes.len(), 1);
    keys(m.cx, "escape");
    assert_eq!(text_of(m.cx, &m.input), "");
    assert_eq!(m.changes.last(), Some(None));
    assert!(focused(m.cx, &m.input));
    keys(m.cx, "down");
    assert!(shown("city-popup-surface"), "down did not reopen the list");
    assert!(shown("city-amsterdam"), "an empty query hid options");
}

#[gpui::test]
fn composing_text_blocks_enter_escape_and_filtering(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    type_text(m.cx, "a");
    assert!(shown("city-amsterdam") && shown("city-madrid"));
    compose(m.cx, &m.input, "m");
    assert!(
        shown("city-madrid"),
        "a partial composition filtered the list"
    );
    keys(m.cx, "enter");
    assert!(m.changes.all().is_empty(), "enter chose while composing");
    keys(m.cx, "escape");
    assert!(shown("city-popup-surface"), "escape closed while composing");
    assert_eq!(text_of(m.cx, &m.input), "am");
    commit(m.cx, &m.input, "m");
    assert!(!shown("city-madrid"));
    assert!(shown("city-amsterdam"));
    keys(m.cx, "enter");
    assert_eq!(m.changes.last(), Some(Some(key("amsterdam"))));
}

#[gpui::test]
fn clicking_an_option_chooses_it_and_keeps_focus_in_the_input(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    type_text(m.cx, "b");
    press(m.cx, "city-bern");
    assert!(m.changes.all().is_empty(), "a disabled option was chosen");
    press(m.cx, "city-berlin");
    assert_eq!(m.changes.last(), Some(Some(key("berlin"))));
    assert_eq!(text_of(m.cx, &m.input), "Berlin");
    assert!(focused(m.cx, &m.input));
    assert!(!is_open(m.cx, &m.state));
}

#[gpui::test]
fn free_solo_commits_typed_text_that_matches_nothing(cx: &mut TestAppContext) {
    let m = mount(cx, true, None);
    press(m.cx, "city");
    type_text(m.cx, "Utrecht");
    assert!(shown("city-empty"));
    keys(m.cx, "enter");
    assert_eq!(m.changes.last(), Some(Some(Key::from("Utrecht"))));
    assert_eq!(text_of(m.cx, &m.input), "Utrecht");
}

#[gpui::test]
fn a_controlled_value_writes_its_label_into_the_input(cx: &mut TestAppContext) {
    let owned = Cell::new(Some(key("madrid")));
    let m = mount(cx, false, Some(owned.clone()));
    assert_eq!(text_of(m.cx, &m.input), "Madrid");
    press(m.cx, "city");
    keys(m.cx, "down");
    assert!(shown("city-popup-surface"));
    keys(m.cx, "home enter");
    assert_eq!(m.changes.last(), Some(Some(key("amsterdam"))));
    owned.set(Some(key("lisbon")));
    m.cx.update(|window, _| window.refresh());
    m.cx.run_until_parked();
    assert_eq!(text_of(m.cx, &m.input), "Lisbon");
}

#[gpui::test]
fn a_disabled_combobox_never_opens(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        Combobox::new("city")
            .items(cities())
            .open_on_focus(true)
            .disabled(true)
    });
    foreground(cx);
    press(cx, "city");
    keys(cx, "down");
    assert!(!shown("city-popup-surface"));
    assert_eq!(mark("city").label, "ComboBox");
}

#[gpui::test]
fn open_on_focus_shows_every_option(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        Combobox::new("city").items(cities()).open_on_focus(true)
    });
    foreground(cx);
    press(cx, "city");
    assert!(shown("city-popup-surface"));
    assert_eq!(
        marks_with("city-")
            .iter()
            .filter(|id| !["popup", "field", "icon", "content"]
                .iter()
                .any(|part| id.contains(part)))
            .count(),
        6
    );
}

fn blur(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
}

fn active(m: &Mounted<'_>) -> Option<Key> {
    m.cx.read(|cx| m.state.read(cx).active().cloned())
}

#[gpui::test]
fn leaving_with_text_nobody_chose_puts_back_the_chosen_label(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    type_text(m.cx, "mad");
    keys(m.cx, "enter");
    type_text(m.cx, "xx");
    blur(m.cx);
    assert!(!is_open(m.cx, &m.state));
    assert_eq!(text_of(m.cx, &m.input), "Madrid");
    assert_eq!(m.changes.all(), vec![Some(key("madrid"))]);
}

#[gpui::test]
fn leaving_with_text_and_nothing_chosen_empties_the_input(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    type_text(m.cx, "zzz");
    assert!(shown("city-empty"));
    blur(m.cx);
    assert_eq!(text_of(m.cx, &m.input), "");
    assert!(m.changes.all().is_empty());
}

#[gpui::test]
fn deleting_the_text_clears_the_value_and_escape_brings_it_back(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    type_text(m.cx, "mad");
    keys(m.cx, "enter");
    keys(m.cx, select_all_keys());
    keys(m.cx, "backspace");
    assert_eq!(text_of(m.cx, &m.input), "");
    assert_eq!(m.changes.last(), Some(None), "emptying kept the value");
    assert!(shown("city-popup-surface"));
    keys(m.cx, "escape");
    assert!(!shown("city-popup-surface"));
    assert_eq!(m.changes.last(), Some(Some(key("madrid"))));
    assert_eq!(text_of(m.cx, &m.input), "Madrid");
}

#[gpui::test]
fn leaving_after_deleting_the_text_keeps_the_value_empty(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    type_text(m.cx, "mad");
    keys(m.cx, "enter");
    keys(m.cx, select_all_keys());
    keys(m.cx, "backspace");
    blur(m.cx);
    assert_eq!(text_of(m.cx, &m.input), "");
    assert_eq!(m.changes.last(), Some(None));
}

#[gpui::test]
fn free_text_becomes_the_value_when_leaving(cx: &mut TestAppContext) {
    let m = mount(cx, true, None);
    press(m.cx, "city");
    type_text(m.cx, "Utrecht");
    blur(m.cx);
    assert_eq!(m.changes.last(), Some(Some(Key::from("Utrecht"))));
    assert_eq!(text_of(m.cx, &m.input), "Utrecht");
}

#[gpui::test]
fn home_and_end_stay_in_the_field_while_platform_arrows_jump(cx: &mut TestAppContext) {
    let m = mount(cx, false, None);
    press(m.cx, "city");
    type_text(m.cx, "on");
    let first = active(&m);
    assert!(first.is_some());
    keys(m.cx, "end home");
    assert_eq!(active(&m), first, "home or end moved the highlight");
    keys(m.cx, "cmd-down");
    assert_ne!(active(&m), first, "cmd-down did not reach the last match");
    keys(m.cx, "cmd-up");
    assert_eq!(active(&m), first);
}

#[gpui::test]
fn arrow_down_opens_on_the_first_item_and_arrow_up_on_the_last(cx: &mut TestAppContext) {
    let owned = Cell::new(Some(key("lisbon")));
    let m = mount(cx, false, Some(owned));
    press(m.cx, "city");
    keys(m.cx, "down");
    assert_eq!(active(&m), Some(key("amsterdam")));
    keys(m.cx, "escape");
    keys(m.cx, "up");
    assert_eq!(active(&m), Some(key("madrid")));
}
