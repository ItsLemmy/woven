use gpui::{ParentElement, TestAppContext, div};

use super::{activate, foreground, log, nothing_focused, record, seen, tab};
use crate::controls::{RadioGroup, ToggleGroup};
use crate::foundation::collection::Key;
use crate::test_support::{harness, keys, mark, mount, press};

fn k(name: &'static str) -> Key {
    Key::from(name)
}

fn align(group: ToggleGroup) -> ToggleGroup {
    group
        .label("Align")
        .item("left", "Left")
        .item("center", "Center")
        .item("right", "Right")
}

#[gpui::test]
fn a_single_toggle_group_presses_one_item_and_a_second_press_releases_it(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align")).on_change(on_change.clone())
    });
    assert_eq!(mark("align").label, "Group");
    assert_eq!(mark("align-left").label, "Button");
    press(cx, "align-left");
    press(cx, "align-right");
    press(cx, "align-right");
    assert_eq!(seen(&changes), [vec![k("left")], vec![k("right")], vec![]]);
}

#[gpui::test]
fn arrows_rove_a_toggle_group_and_space_presses_the_focused_item(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align")).on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "right");
    activate(cx, "space");
    keys(cx, "end");
    activate(cx, "space");
    keys(cx, "home");
    keys(cx, "left");
    activate(cx, "enter");
    assert_eq!(
        seen(&changes),
        [vec![k("center")], vec![k("right")], vec![]],
        "left from the first item wraps to the last, which releases it"
    );
}

#[gpui::test]
fn a_vertical_toggle_group_roves_with_up_and_down_only(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align"))
            .vertical(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "right");
    keys(cx, "down");
    activate(cx, "space");
    assert_eq!(seen(&changes), [vec![k("center")]]);
}

#[gpui::test]
fn a_multiple_toggle_group_keeps_several_pressed_in_item_order(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        ToggleGroup::new("style")
            .multiple()
            .item("bold", "B")
            .item("italic", "I")
            .item("underline", "U")
            .default_values(vec![k("underline")])
            .on_change(on_change.clone())
    });
    press(cx, "style-bold");
    press(cx, "style-underline");
    assert_eq!(
        seen(&changes),
        [vec![k("bold"), k("underline")], vec![k("bold")]]
    );
}

#[gpui::test]
fn a_controlled_toggle_group_reports_but_keeps_its_owners_value(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        align(ToggleGroup::new("align"))
            .value(Some(k("left")))
            .on_change(on_change.clone())
    });
    press(cx, "align-center");
    press(cx, "align-center");
    assert_eq!(seen(&changes), [vec![k("center")], vec![k("center")]]);
}

#[gpui::test]
fn disabled_toggle_group_items_are_skipped_and_ignore_presses(cx: &mut TestAppContext) {
    let changes = log::<Vec<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div()
            .child(
                ToggleGroup::new("align")
                    .item("left", "Left")
                    .item_disabled("center", "Center")
                    .item("right", "Right")
                    .on_change(on_change.clone()),
            )
            .child(
                ToggleGroup::new("off")
                    .item("a", "A")
                    .disabled(true)
                    .on_change(on_change.clone()),
            )
    });
    foreground(cx);
    press(cx, "align-center");
    press(cx, "off-a");
    assert!(seen(&changes).is_empty());
    tab(cx);
    keys(cx, "right");
    activate(cx, "space");
    assert_eq!(seen(&changes), [vec![k("right")]]);
}

fn sizes(group: RadioGroup) -> RadioGroup {
    group
        .label("Size")
        .item("s", "Small")
        .item("m", "Medium")
        .item_disabled("l", "Large")
        .item("xl", "Huge")
}

#[gpui::test]
fn clicking_a_radio_selects_it(cx: &mut TestAppContext) {
    let changes = log::<Option<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        sizes(RadioGroup::new("size")).on_change(on_change.clone())
    });
    assert_eq!(mark("size").label, "RadioGroup");
    assert_eq!(mark("size-m").label, "RadioButton");
    press(cx, "size-m");
    press(cx, "size-m");
    press(cx, "size-s");
    assert_eq!(seen(&changes), [Some(k("m")), Some(k("s"))]);
}

#[gpui::test]
fn arrows_move_focus_and_selection_together_skipping_disabled_radios(cx: &mut TestAppContext) {
    let changes = log::<Option<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        sizes(RadioGroup::new("size")).on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "down");
    keys(cx, "right");
    keys(cx, "down");
    keys(cx, "up");
    keys(cx, "home");
    keys(cx, "end");
    assert_eq!(
        seen(&changes),
        [
            Some(k("m")),
            Some(k("xl")),
            Some(k("s")),
            Some(k("xl")),
            Some(k("s")),
            Some(k("xl")),
        ]
    );
}

#[gpui::test]
fn tab_enters_a_radio_group_at_its_checked_radio_and_leaves_in_one_stop(cx: &mut TestAppContext) {
    let changes = log::<Option<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        sizes(RadioGroup::new("size"))
            .default_value(Some(k("xl")))
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    keys(cx, "up");
    assert_eq!(
        seen(&changes),
        [Some(k("m"))],
        "focus started on the checked radio"
    );
    tab(cx);
    tab(cx);
    keys(cx, "up");
    assert_eq!(seen(&changes).len(), 2, "a single tab stop cycles back in");
}

#[gpui::test]
fn a_controlled_radio_group_reports_but_keeps_its_owners_value(cx: &mut TestAppContext) {
    let changes = log::<Option<Key>>();
    let on_change = record(&changes);
    let (view, cx) = mount(cx, move |_, _| {
        sizes(RadioGroup::new("size"))
            .value(Some(k("s")))
            .on_change(on_change.clone())
    });
    press(cx, "size-m");
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    press(cx, "size-m");
    assert_eq!(seen(&changes), [Some(k("m")), Some(k("m"))]);
}

#[gpui::test]
fn a_disabled_radio_group_ignores_presses_and_takes_no_focus(cx: &mut TestAppContext) {
    let changes = log::<Option<Key>>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        sizes(RadioGroup::new("size"))
            .disabled(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    press(cx, "size-s");
    press(cx, "size-l");
    tab(cx);
    assert!(seen(&changes).is_empty());
    assert!(nothing_focused(cx));
}
