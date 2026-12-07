use gpui::{ParentElement, TestAppContext, Toggled, div};

use super::{activate, focused, foreground, log, nothing_focused, record, seen, tab};
use crate::controls::{Button, Checkbox, CheckboxGroup, RadioGroup, Switch, ToggleGroup};
use crate::foundation::collection::Key;
use crate::test_support::{harness, keys, mark, press};

fn k(name: &'static str) -> Key {
    Key::from(name)
}

#[gpui::test]
fn a_button_focusable_when_disabled_keeps_its_tab_stop_but_runs_nothing(cx: &mut TestAppContext) {
    let presses = log::<()>();
    let saw = presses.clone();
    let cx = harness(cx, move |_, _| {
        let saw = saw.clone();
        Button::new("archive")
            .label("Archive")
            .disabled(true)
            .focusable_when_disabled(true)
            .on_press(move |_, _, _| saw.borrow_mut().push(()))
    });
    foreground(cx);
    press(cx, "archive");
    tab(cx);
    assert!(!nothing_focused(cx), "Tab reaches it");
    activate(cx, "enter");
    activate(cx, "space");
    assert!(seen(&presses).is_empty());
}

#[gpui::test]
fn a_read_only_checkbox_can_be_focused_but_not_changed(cx: &mut TestAppContext) {
    let changes = log::<Toggled>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Checkbox::new("terms")
            .label("Accept")
            .read_only(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    press(cx, "terms");
    tab(cx);
    activate(cx, "space");
    assert!(!nothing_focused(cx));
    assert!(seen(&changes).is_empty());
}

#[gpui::test]
fn enter_never_toggles_a_focused_switch_but_space_does(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Switch::new("airplane")
            .label("Airplane mode")
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    activate(cx, "enter");
    assert!(seen(&changes).is_empty());
    activate(cx, "space");
    assert_eq!(seen(&changes), [true]);
}

#[gpui::test]
fn a_read_only_switch_can_be_focused_but_not_changed(cx: &mut TestAppContext) {
    let changes = log::<bool>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        Switch::new("wifi")
            .label("Wi-Fi")
            .read_only(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    press(cx, "wifi");
    tab(cx);
    activate(cx, "space");
    assert!(!nothing_focused(cx));
    assert!(seen(&changes).is_empty());
}

#[gpui::test]
fn a_parent_with_only_disabled_items_left_unchecked_unchecks_the_rest(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        CheckboxGroup::new("toppings")
            .parent("All toppings")
            .item("cheese", "Cheese")
            .item("olives", "Olives")
            .item_disabled("basil", "Basil")
            .default_values(vec![k("cheese"), k("olives")])
            .on_change(on_change.clone())
    });
    press(cx, "toppings-all");
    assert_eq!(
        seen(&changes),
        [Vec::<Key>::new()],
        "nothing is left to check, so the mixed parent unchecks"
    );
    press(cx, "toppings-all");
    assert_eq!(seen(&changes).last(), Some(&vec![k("cheese"), k("olives")]));
}

#[gpui::test]
fn a_read_only_checkbox_group_changes_nothing(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        CheckboxGroup::new("toppings")
            .parent("All")
            .item("cheese", "Cheese")
            .item("olives", "Olives")
            .read_only(true)
            .on_change(on_change.clone())
    });
    press(cx, "toppings-cheese");
    press(cx, "toppings-all");
    assert!(seen(&changes).is_empty());
}

fn plans(group: RadioGroup) -> RadioGroup {
    group
        .label("Plan")
        .item("free", "Free")
        .item("pro", "Pro")
        .item("team", "Team")
}

#[gpui::test]
fn a_read_only_radio_group_moves_focus_with_arrows_but_checks_nothing(cx: &mut TestAppContext) {
    let changes = log::<Option<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        plans(RadioGroup::new("plan"))
            .default_value(Some(k("free")))
            .read_only(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    let free = focused(cx);
    keys(cx, "down");
    let pro = focused(cx);
    assert!(pro.is_some() && pro != free, "the arrow moved focus");
    activate(cx, "space");
    press(cx, "plan-team");
    assert!(seen(&changes).is_empty());
}

fn align(group: ToggleGroup) -> ToggleGroup {
    group
        .label("Align")
        .item("left", "Left")
        .item("center", "Center")
        .item("right", "Right")
}

#[gpui::test]
fn tab_lands_on_the_pressed_toggle_the_first_time(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align"))
            .default_value(Some(k("right")))
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "left");
    activate(cx, "space");
    assert_eq!(seen(&changes), [vec![k("center")]]);
}

#[gpui::test]
fn tab_returns_to_the_toggle_focused_last(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div()
            .child(
                align(ToggleGroup::new("align"))
                    .default_value(Some(k("left")))
                    .on_change(on_change.clone()),
            )
            .child(Button::new("after").label("After"))
    });
    foreground(cx);
    tab(cx);
    keys(cx, "right");
    tab(cx);
    cx.update(|window, cx| window.focus_prev(cx));
    cx.run_until_parked();
    activate(cx, "space");
    assert_eq!(seen(&changes), [vec![k("center")]]);
}

#[gpui::test]
fn with_loop_off_toggle_group_arrows_stop_at_the_ends(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align"))
            .loop_focus(false)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "left");
    activate(cx, "space");
    keys(cx, "end right");
    activate(cx, "space");
    assert_eq!(seen(&changes), [vec![k("left")], vec![k("right")]]);
}

#[gpui::test]
fn with_deselectable_off_the_pressed_toggle_stays_pressed(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align"))
            .default_value(Some(k("left")))
            .deselectable(false)
            .on_change(on_change.clone())
    });
    press(cx, "align-left");
    assert!(seen(&changes).is_empty());
    press(cx, "align-center");
    assert_eq!(seen(&changes), [vec![k("center")]]);
}

#[gpui::test]
fn disabled_toggles_stay_reachable_with_arrows_but_ignore_presses(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        ToggleGroup::new("format")
            .multiple()
            .item("bold", "Bold")
            .item("italic", "Italic")
            .item_disabled("strike", "Strike")
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "end");
    activate(cx, "space");
    assert!(
        seen(&changes).is_empty(),
        "the disabled toggle took focus but no press"
    );
    keys(cx, "left");
    activate(cx, "space");
    assert_eq!(seen(&changes), [vec![k("italic")]]);
}

#[gpui::test]
fn a_disabled_toggle_group_keeps_its_tab_stop(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align"))
            .disabled(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    assert!(!nothing_focused(cx));
    activate(cx, "space");
    press(cx, "align-center");
    assert!(seen(&changes).is_empty());
}

#[gpui::test]
fn a_right_to_left_toggle_group_moves_next_with_left_arrow(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align"))
            .rtl(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "left");
    activate(cx, "space");
    keys(cx, "right right");
    activate(cx, "space");
    assert_eq!(seen(&changes), [vec![k("center")], vec![k("right")]]);
    assert_eq!(mark("align").label, "Group");
}
