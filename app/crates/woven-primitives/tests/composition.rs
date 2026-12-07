mod common;

use common::*;
use gpui::{
    Div, ParentElement, Role, Stateful, Styled, TestAppContext, Toggled, div,
    prelude::FluentBuilder, px,
};
use woven_primitives::controls::button::{Button, ButtonPart, ButtonSnapshot};
use woven_primitives::controls::checkbox::{Checkbox, CheckboxPart};
use woven_primitives::controls::icon_button::IconButton;
use woven_primitives::controls::radio_group::RadioGroup;
use woven_primitives::controls::slider::Slider;
use woven_primitives::controls::switch::Switch;
use woven_primitives::controls::toggle::Toggle;
use woven_primitives::foundation::a11y::node;
use woven_primitives::foundation::collection::Key;
use woven_primitives::foundation::styling::Primitive;
use woven_primitives::navigation::tabs::{Tabs, TabsPart};
use woven_primitives::overlays::dialog::{Dialog, DialogPart};
use woven_primitives::overlays::dropdown_menu::DropdownMenu;
use woven_primitives::overlays::menu::MenuItem;
use woven_primitives::overlays::popover::{Popover, PopoverPart};
use woven_primitives::overlays::tooltip::Tooltip;

fn skin(text: &'static str) -> Div {
    div().w(px(60.)).h(px(24.)).child(text)
}

fn glass(id: &'static str) -> impl Fn(Stateful<Div>) -> Stateful<Div> + 'static {
    move |el| {
        el.child(
            node(id, Role::GenericContainer)
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
    }
}

#[gpui::test]
fn unstyled_rendered_buttons_checkboxes_switches_and_toggles_keep_role_keys_and_focus(
    cx: &mut TestAppContext,
) {
    let (presses, checks, switches, toggles) = (
        Log::<()>::default(),
        Log::<Toggled>::default(),
        Log::<bool>::default(),
        Log::<bool>::default(),
    );
    let (p, c, s, t) = (
        presses.clone(),
        checks.clone(),
        switches.clone(),
        toggles.clone(),
    );
    let cx = harness(cx, move |_, _| {
        let (p, c, s, t) = (p.clone(), c.clone(), s.clone(), t.clone());
        div()
            .flex()
            .gap(px(12.))
            .p(px(12.))
            .child(
                Button::new("save")
                    .unstyled()
                    .render(|_, _, _| skin("Save"))
                    .on_press(move |_, _, _| p.push(())),
            )
            .child(
                Checkbox::new("wifi")
                    .unstyled()
                    .render(|snap, _, _| {
                        skin(if snap.checked == Toggled::True {
                            "on"
                        } else {
                            "off"
                        })
                    })
                    .on_change(move |next, _, _| c.push(*next)),
            )
            .child(
                Switch::new("dark")
                    .unstyled()
                    .render(|_, _, _| skin("Dark"))
                    .on_change(move |next, _, _| s.push(*next)),
            )
            .child(
                Toggle::new("bold")
                    .unstyled()
                    .render(|_, _, _| skin("B"))
                    .on_change(move |next, _, _| t.push(*next)),
            )
    });
    assert_eq!(label("save"), "Button");
    assert_eq!(label("wifi"), "CheckBox");
    assert_eq!(label("dark"), "Switch");
    assert_eq!(label("bold"), "Button");
    for id in ["save", "wifi", "dark", "bold"] {
        press(cx, id);
        tap(cx, "space");
        tap(cx, "enter");
    }
    assert_eq!(
        presses.len(),
        3,
        "the unstyled button lost a pointer or key press"
    );
    assert_eq!(checks.all(), [Toggled::True, Toggled::False]);
    assert_eq!(switches.all(), [true, false, true]);
    assert_eq!(toggles.all(), [true, false, true]);
}

#[gpui::test]
fn an_unstyled_radio_group_keeps_radio_roles_and_arrow_selection(cx: &mut TestAppContext) {
    let changes = Log::<Option<Key>>::default();
    let c = changes.clone();
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        RadioGroup::new("size")
            .item("s", "Small")
            .item("l", "Large")
            .unstyled()
            .render_item(|snap, _, _| {
                let item = snap.item.clone().expect("an item snapshot");
                skin(if item.checked { "(x)" } else { "( )" }).child(item.label)
            })
            .on_change(move |value, _, _| c.push(value.clone()))
    });
    assert_eq!(label("size"), "RadioGroup");
    assert_eq!(label("size-s"), "RadioButton");
    press(cx, "size-s");
    keys(cx, "down");
    assert_eq!(changes.all(), [Some(Key::from("s")), Some(Key::from("l"))]);
}

#[gpui::test]
fn unstyled_sliders_and_tabs_keep_their_roles_and_arrow_keys(cx: &mut TestAppContext) {
    let (values, tabs) = (Log::<f32>::default(), Log::<Key>::default());
    let (v, t) = (values.clone(), tabs.clone());
    let cx = harness(cx, move |_, _| {
        let (v, t) = (v.clone(), t.clone());
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .p(px(20.))
            .child(
                Slider::new("volume")
                    .unstyled()
                    .range(0.0..=10.0)
                    .default_value(5.)
                    .w(px(200.))
                    .h(px(20.))
                    .on_change(move |value, _, _| v.push(*value)),
            )
            .child(
                Tabs::new("tabs")
                    .unstyled()
                    .tab("one", "One")
                    .tab("two", "Two")
                    .on_change(move |key, _, _| t.push(key.clone())),
            )
    });
    assert_eq!(label("volume"), "Slider");
    assert_eq!(label("tabs-list"), "TabList");
    assert_eq!(label("tabs-tab-one"), "Tab");
    press(cx, "volume");
    assert!(
        values.is_empty(),
        "pressing the middle of a 0 to 10 slider moved it off 5"
    );
    keys(cx, "right right left");
    assert_eq!(values.all(), [6., 7., 6.]);
    press(cx, "tabs-tab-one");
    keys(cx, "right");
    assert_eq!(tabs.last(), Some(Key::from("two")));
}

#[gpui::test]
fn part_closures_add_children_without_breaking_presses_on_controls(cx: &mut TestAppContext) {
    let (presses, checks, tabs) = (
        Log::<()>::default(),
        Log::<Toggled>::default(),
        Log::<Key>::default(),
    );
    let (p, c, t) = (presses.clone(), checks.clone(), tabs.clone());
    let cx = harness(cx, move |_, _| {
        let (p, c, t) = (p.clone(), c.clone(), t.clone());
        let (on_button, on_tick, on_tab) =
            (glass("glass-save"), glass("glass-tick"), glass("glass-tab"));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(12.))
            .child(
                Button::new("save")
                    .label("Save")
                    .style_part(ButtonPart::Label, move |el, _, _, _| on_button(el))
                    .on_press(move |_, _, _| p.push(())),
            )
            .child(
                Checkbox::new("wifi")
                    .label("Wi-Fi")
                    .style_part(CheckboxPart::Indicator, move |el, snap, _, _| {
                        on_tick(el).when(snap.checked == Toggled::True, |el| el.child("✓"))
                    })
                    .on_change(move |next, _, _| c.push(*next)),
            )
            .child(
                Tabs::new("tabs")
                    .tab("one", "One")
                    .tab("two", "Two")
                    .style_part(TabsPart::Tab, move |el, snap, _, _| {
                        el.when(snap.key == Some(Key::from("two")), &on_tab)
                    })
                    .on_change(move |key, _, _| t.push(key.clone())),
            )
    });
    assert!(shown("glass-save") && shown("glass-tick") && shown("glass-tab"));
    press(cx, "glass-save");
    press(cx, "glass-tick");
    press(cx, "glass-tab");
    assert_eq!(
        presses.len(),
        1,
        "the injected layer swallowed the button press"
    );
    assert_eq!(checks.all(), [Toggled::True]);
    assert_eq!(tabs.all(), [Key::from("two")]);
}

#[gpui::test]
fn part_closures_add_children_to_dialog_and_popover_bodies_without_breaking_dismissal(
    cx: &mut TestAppContext,
) {
    let inner = Log::<()>::default();
    let i = inner.clone();
    let cx = harness(cx, move |_, _| {
        let i = i.clone();
        let (dialog_glass, popover_glass) = (glass("glass-dialog"), glass("glass-popover"));
        div()
            .flex()
            .gap(px(40.))
            .p(px(20.))
            .child(
                Dialog::new("dlg")
                    .trigger(opener("dlg-open"))
                    .title("Glass")
                    .style_part(DialogPart::Body, move |el, _, _, _| dialog_glass(el))
                    .content(move |_, _, _| {
                        let i = i.clone();
                        Button::new("inner")
                            .label("Inner")
                            .on_press(move |_, _, _| i.push(()))
                    }),
            )
            .child(
                Popover::new("pop")
                    .trigger(opener("pop-open"))
                    .style_part(PopoverPart::Body, move |el, _, _, _| popover_glass(el))
                    .content(|_, _, _| target("pop-body")),
            )
    });
    press(cx, "dlg-open");
    assert!(shown("glass-dialog"));
    press(cx, "inner");
    assert_eq!(
        inner.len(),
        1,
        "the dialog's injected layer swallowed a press"
    );
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("glass-dialog") && !shown("dlg-surface"));
    press(cx, "pop-open");
    assert!(shown("glass-popover") && shown("pop-body"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("glass-popover"));
}

#[gpui::test]
fn buttons_and_icon_buttons_trigger_popovers_dialogs_tooltips_and_menus(cx: &mut TestAppContext) {
    let snaps = Log::<ButtonSnapshot>::default();
    let s = snaps.clone();
    let cx = harness(cx, move |_, _| {
        let s = s.clone();
        div()
            .flex()
            .gap(px(40.))
            .p(px(40.))
            .child(
                Popover::new("pop")
                    .trigger(Button::new("pop-open").label("Details").style_root(
                        move |el, snap, _, _| {
                            s.push(snap.clone());
                            el
                        },
                    ))
                    .content(|_, _, _| target("pop-body")),
            )
            .child(
                Dialog::new("dlg")
                    .trigger(
                        IconButton::new("dlg-open")
                            .aria_label("Settings")
                            .icon(div().size(px(12.))),
                    )
                    .title("Settings"),
            )
            .child(
                Tooltip::new("tip")
                    .trigger(
                        IconButton::new("help")
                            .aria_label("Help")
                            .icon(div().size(px(12.))),
                    )
                    .text("Help"),
            )
            .child(
                DropdownMenu::new("dd")
                    .trigger(Button::new("dd-open").label("More"))
                    .menu(|menu, _, _| menu.item(MenuItem::new("copy", "Copy"))),
            )
    });
    assert_eq!(snaps.last().and_then(|snap| snap.expanded), Some(false));
    press(cx, "pop-open");
    assert!(shown("pop-body"));
    assert_eq!(snaps.last().and_then(|snap| snap.expanded), Some(true));
    keys(cx, "escape");
    advance(cx, 1_000);
    tap(cx, "enter");
    assert!(
        shown("pop-body"),
        "enter on a focused button trigger did not reopen"
    );
    keys(cx, "escape");
    advance(cx, 1_000);
    press(cx, "dlg-open");
    assert!(shown("dlg-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    hover(cx, "help");
    advance(cx, 600);
    assert!(shown("tip-surface"));
    away(cx);
    advance(cx, 1_000);
    press(cx, "dd-open");
    assert!(shown("dd-menu-copy"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dd-menu"));
    assert_eq!(layers(cx), 0);
}
