use std::cell::Cell;
use std::rc::Rc;

use gpui::{ParentElement, Styled, TestAppContext, Toggled, div, px};

use super::{activate, foreground, log, nothing_focused, record, seen, tab};
use crate::controls::{Checkbox, CheckboxGroup, CheckboxSnapshot};
use crate::foundation::collection::Key;
use crate::test_support::{harness, mark, mount, press};

#[gpui::test]
fn clicking_a_checkbox_checks_and_unchecks_it(cx: &mut TestAppContext) {
    let changes = log::<Toggled>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Checkbox::new("terms")
            .label("Accept")
            .on_change(on_change.clone())
    });
    assert_eq!(mark("terms").label, "CheckBox");
    press(cx, "terms");
    press(cx, "terms");
    assert_eq!(seen(&changes), [Toggled::True, Toggled::False]);
}

#[gpui::test]
fn space_checks_a_focused_checkbox_but_enter_does_not(cx: &mut TestAppContext) {
    let changes = log::<Toggled>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Checkbox::new("terms")
            .label("Accept")
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    activate(cx, "enter");
    assert!(seen(&changes).is_empty());
    activate(cx, "space");
    assert_eq!(seen(&changes), [Toggled::True]);
}

#[gpui::test]
fn an_indeterminate_checkbox_checks_on_its_first_press(cx: &mut TestAppContext) {
    let changes = log::<Toggled>();
    let on_change = record(&changes);
    let shown = Rc::new(Cell::new(None));
    let saw = shown.clone();
    let cx = harness(cx, move |_, _| {
        let saw = saw.clone();
        Checkbox::new("all")
            .indeterminate()
            .on_change(on_change.clone())
            .render(move |snap: &CheckboxSnapshot, _, _| {
                saw.set(Some(snap.checked));
                div().size(px(16.))
            })
    });
    assert_eq!(shown.get(), Some(Toggled::Mixed));
    press(cx, "all");
    assert_eq!(shown.get(), Some(Toggled::True));
    assert_eq!(seen(&changes), [Toggled::True]);
}

#[gpui::test]
fn a_controlled_checkbox_keeps_showing_its_owners_value(cx: &mut TestAppContext) {
    let changes = log::<Toggled>();
    let on_change = record(&changes);
    let shown = Rc::new(Cell::new(None));
    let saw = shown.clone();
    let cx = harness(cx, move |_, _| {
        let saw = saw.clone();
        Checkbox::new("terms")
            .checked(Toggled::Mixed)
            .on_change(on_change.clone())
            .render(move |snap: &CheckboxSnapshot, _, _| {
                saw.set(Some(snap.checked));
                div().size(px(16.))
            })
    });
    press(cx, "terms");
    assert_eq!(seen(&changes), [Toggled::True]);
    assert_eq!(shown.get(), Some(Toggled::Mixed));
}

#[gpui::test]
fn a_disabled_checkbox_ignores_presses_and_takes_no_focus(cx: &mut TestAppContext) {
    let changes = log::<Toggled>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Checkbox::new("terms")
            .label("Accept")
            .default_checked(true)
            .disabled(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    press(cx, "terms");
    tab(cx);
    assert!(seen(&changes).is_empty());
    assert!(nothing_focused(cx));
}

fn toppings() -> Vec<(Key, &'static str)> {
    vec![
        ("cheese".into(), "Cheese"),
        ("olives".into(), "Olives"),
        ("basil".into(), "Basil"),
    ]
}

fn group_of(group: CheckboxGroup) -> CheckboxGroup {
    toppings()
        .into_iter()
        .fold(group, |group, (key, label)| group.item(key, label))
}

#[gpui::test]
fn checking_items_in_a_group_reports_the_whole_set(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        group_of(CheckboxGroup::new("toppings").label("Toppings")).on_change(on_change.clone())
    });
    assert_eq!(mark("toppings").label, "Group");
    press(cx, "toppings-olives");
    press(cx, "toppings-cheese");
    press(cx, "toppings-olives");
    assert_eq!(
        seen(&changes),
        [
            vec![Key::from("olives")],
            vec![Key::from("cheese"), Key::from("olives")],
            vec![Key::from("cheese")],
        ]
    );
}

#[gpui::test]
fn the_parent_checkbox_is_mixed_when_partial_and_selects_everything(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        group_of(CheckboxGroup::new("toppings").parent("All toppings"))
            .default_values(vec!["basil".into()])
            .on_change(on_change.clone())
    });
    assert_eq!(mark("toppings-all").label, "CheckBox");
    press(cx, "toppings-all");
    assert_eq!(
        seen(&changes).last().unwrap().len(),
        3,
        "a mixed parent selects every item"
    );
    press(cx, "toppings-all");
    assert!(seen(&changes).last().unwrap().is_empty());
    assert_eq!(
        CheckboxGroup::parent_state(3, 1),
        Toggled::Mixed,
        "one of three is mixed"
    );
    assert_eq!(CheckboxGroup::parent_state(3, 3), Toggled::True);
    assert_eq!(CheckboxGroup::parent_state(3, 0), Toggled::False);
}

#[gpui::test]
fn space_toggles_a_focused_group_item_and_tab_walks_the_items(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        group_of(CheckboxGroup::new("toppings")).on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    tab(cx);
    activate(cx, "space");
    assert_eq!(seen(&changes), [vec![Key::from("olives")]]);
}

#[gpui::test]
fn a_controlled_group_reports_changes_but_shows_its_owners_set(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let (view, cx) = mount(cx, move |_, _| {
        group_of(CheckboxGroup::new("toppings"))
            .values(vec!["cheese".into()])
            .on_change(on_change.clone())
    });
    press(cx, "toppings-olives");
    press(cx, "toppings-olives");
    assert_eq!(
        seen(&changes),
        [
            vec![Key::from("cheese"), Key::from("olives")],
            vec![Key::from("cheese"), Key::from("olives")],
        ]
    );
    view.update(cx, |_, cx| cx.notify());
}

#[gpui::test]
fn a_disabled_group_and_disabled_items_ignore_presses(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div()
            .child(
                CheckboxGroup::new("off")
                    .item("a", "A")
                    .disabled(true)
                    .on_change(on_change.clone()),
            )
            .child(
                CheckboxGroup::new("some")
                    .item("a", "A")
                    .item_disabled("b", "B")
                    .on_change(on_change.clone()),
            )
    });
    press(cx, "off-a");
    press(cx, "some-b");
    assert!(seen(&changes).is_empty());
    press(cx, "some-a");
    assert_eq!(seen(&changes), [vec![Key::from("a")]]);
}
