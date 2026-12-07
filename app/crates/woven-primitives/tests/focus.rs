mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::*;
use gpui::{
    InteractiveElement, ParentElement, Role, Styled, TestAppContext, WeakFocusHandle, div, px,
};
use woven_primitives::collections::select::Select;
use woven_primitives::collections::tag_group::{TagGroup, TagItem};
use woven_primitives::controls::radio_group::RadioGroup;
use woven_primitives::controls::toggle_group::ToggleGroup;
use woven_primitives::foundation::a11y::node;
use woven_primitives::foundation::collection::Key;
use woven_primitives::foundation::dismiss::{By, Close, Why};
use woven_primitives::foundation::focus::focus_handle;
use woven_primitives::foundation::modality::{Modality, modality};
use woven_primitives::navigation::tabs::Tabs;
use woven_primitives::navigation::toolbar::{Toolbar, ToolbarItem};
use woven_primitives::overlays::dialog::Dialog;
use woven_primitives::overlays::dropdown_menu::DropdownMenu;
use woven_primitives::overlays::menu::MenuItem;
use woven_primitives::overlays::menubar::Menubar;
use woven_primitives::overlays::popover::Popover;

#[gpui::test]
fn escape_and_choosing_return_focus_to_each_overlays_opener(cx: &mut TestAppContext) {
    let (d, p, m) = (
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
    );
    let chosen = Log::<String>::default();
    let (dh, ph, mh, c) = (d.clone(), p.clone(), m.clone(), chosen.clone());
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        div()
            .flex()
            .gap(px(20.))
            .p(px(20.))
            .child(
                Dialog::new("dlg")
                    .trigger(opener("dialog").track_focus(&dh))
                    .title("Dialog")
                    .content(|_, _, _| target("dialog-body")),
            )
            .child(
                Popover::new("pop")
                    .trigger(opener("popover").track_focus(&ph))
                    .content(|_, _, _| target("pop-body")),
            )
            .child(
                DropdownMenu::new("dd")
                    .trigger(opener("menu").track_focus(&mh))
                    .menu(move |menu, _, _| {
                        let c = c.clone();
                        menu.item(
                            MenuItem::new("copy", "Copy")
                                .on_select(move |k: &Key, _, _| c.push(k.to_string())),
                        )
                    }),
            )
    });
    for (opener, surface) in [(&d, "dlg-surface"), (&p, "pop-surface")] {
        focus(cx, opener);
        tap(cx, "enter");
        assert!(shown(surface));
        assert!(!focused_in(cx, opener), "{surface} did not take focus");
        keys(cx, "escape");
        advance(cx, 1_000);
        assert!(!shown(surface));
        assert!(focused_in(cx, opener), "{surface} did not give focus back");
    }
    focus(cx, &m);
    keys(cx, "down");
    assert!(shown("dd-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(focused_in(cx, &m));
    keys(cx, "down enter");
    advance(cx, 1_000);
    assert_eq!(chosen.all(), ["copy"]);
    assert_eq!(last_close(cx), Some(Close::new(Why::Chosen, By::Keyboard)));
    assert!(focused_in(cx, &m), "choosing did not give focus back");
}

#[gpui::test]
fn a_select_keeps_focus_on_itself_after_escape_and_after_a_choice(cx: &mut TestAppContext) {
    let changes = Log::<Option<Key>>::default();
    let c = changes.clone();
    let cx = harness(cx, move |_, _| {
        let c = c.clone();
        Select::new("fruit")
            .items(items(&["Apple", "Banana", "Cherry"]))
            .w(px(200.))
            .on_change(move |value: &Option<Key>, _, _| c.push(value.clone()))
    });
    press(cx, "fruit");
    assert!(shown("fruit-popup-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    keys(cx, "c");
    assert_eq!(
        changes.last(),
        Some(Some(key("cherry"))),
        "the select lost focus on escape"
    );
    keys(cx, "down");
    assert!(shown("fruit-popup-surface"));
    keys(cx, "up enter");
    advance(cx, 1_000);
    assert_eq!(changes.last(), Some(Some(key("banana"))));
    assert_eq!(last_close(cx), Some(Close::new(Why::Chosen, By::Keyboard)));
    advance(cx, 2_000);
    keys(cx, "a");
    assert_eq!(
        changes.last(),
        Some(Some(key("apple"))),
        "the select lost focus on choosing"
    );
}

#[gpui::test]
fn an_outside_press_leaves_focus_where_the_pointer_put_it(cx: &mut TestAppContext) {
    let (o, elsewhere) = (
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
    );
    let (oh, eh) = (o.clone(), elsewhere.clone());
    let cx = harness(cx, move |_, _| {
        div()
            .flex()
            .gap(px(200.))
            .p(px(20.))
            .child(
                Popover::new("pop")
                    .trigger(opener("open").track_focus(&oh))
                    .content(|_, _, _| target("pop-body")),
            )
            .child(target("elsewhere").track_focus(&eh))
    });
    press(cx, "open");
    assert!(shown("pop-surface"));
    press(cx, "elsewhere");
    advance(cx, 1_000);
    assert!(!shown("pop-surface"));
    assert!(focused_in(cx, &elsewhere), "the opener stole focus back");
    assert!(!focused_in(cx, &o));
}

#[gpui::test]
fn a_dialog_whose_opener_was_unmounted_falls_back_without_focusing_a_dead_handle(
    cx: &mut TestAppContext,
) {
    let (open, gone) = (Flag::default(), Flag::default());
    let weak: Rc<RefCell<Option<WeakFocusHandle>>> = Rc::default();
    let (o, g, w) = (open.clone(), gone.clone(), weak.clone());
    let (view, cx) = mount(cx, move |window, cx| {
        let o2 = o.clone();
        let opener_el = (!g.get()).then(|| {
            let id = "opener".into();
            let handle = focus_handle(&id, window, cx);
            *w.borrow_mut() = Some(handle.downgrade());
            node("opener", Role::Button)
                .track_focus(&handle)
                .size(px(30.))
        });
        div().children(opener_el).child(
            Dialog::new("dlg")
                .open(o.get())
                .on_open_change(move |next, _, _| o2.set(*next))
                .title("Orphan")
                .content(|_, _, _| target("inside")),
        )
    });
    activate(cx);
    let live = weak
        .borrow()
        .as_ref()
        .and_then(WeakFocusHandle::upgrade)
        .unwrap();
    focus(cx, &live);
    drop(live);
    open.set(true);
    gone.set(true);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(shown("dlg-surface") && !shown("opener"));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(
        weak.borrow()
            .as_ref()
            .and_then(WeakFocusHandle::upgrade)
            .is_none(),
        "the unmounted opener's handle is still alive"
    );
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert!(!open.get());
    assert!(
        nothing_focused(cx),
        "focus went somewhere other than the fallback"
    );
}

#[gpui::test]
fn the_dialog_trap_holds_tab_both_ways_after_a_nested_select_and_menu_close(
    cx: &mut TestAppContext,
) {
    let (a, b, outside) = (
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
    );
    let (ah, bh, xh) = (a.clone(), b.clone(), outside.clone());
    let cx = harness(cx, move |_, _| {
        let (ah, bh) = (ah.clone(), bh.clone());
        div()
            .size_full()
            .child(target("outside").track_focus(&xh))
            .child(
                Dialog::new("dlg")
                    .trigger(opener("open"))
                    .title("Trap")
                    .content(move |_, _, _| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(target("a").track_focus(&ah))
                            .child(
                                Select::new("fruit")
                                    .items(items(&["Apple", "Banana"]))
                                    .w(px(120.)),
                            )
                            .child(
                                DropdownMenu::new("dd")
                                    .trigger(opener("menu"))
                                    .menu(|menu, _, _| menu.item(MenuItem::new("copy", "Copy"))),
                            )
                            .child(target("b").track_focus(&bh))
                    }),
            )
    });
    press(cx, "open");
    press(cx, "fruit");
    assert!(shown("fruit-popup-surface"));
    keys(cx, "escape");
    advance(cx, 1_000);
    press(cx, "menu");
    assert!(shown("dd-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(shown("dlg-surface") && !shown("dd-menu") && !shown("fruit-popup-surface"));
    let (mut seen_a, mut seen_b) = (false, false);
    for step in 0..12 {
        match step < 6 {
            true => tab(cx),
            false => back_tab(cx),
        }
        assert!(!focused_in(cx, &outside), "tab {step} escaped the trap");
        assert!(!nothing_focused(cx), "tab {step} dropped focus");
        seen_a |= focused_in(cx, &a);
        seen_b |= focused_in(cx, &b);
    }
    assert!(seen_a && seen_b, "the trap skipped its own controls");
}

#[gpui::test]
fn every_roving_group_is_a_single_tab_stop(cx: &mut TestAppContext) {
    let (before, after) = (
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
    );
    let (bh, ah) = (before.clone(), after.clone());
    let cx = harness(cx, move |_, _| {
        let tags: Rc<[TagItem]> = Rc::from(vec![
            TagItem::new("red", "Red"),
            TagItem::new("blue", "Blue"),
        ]);
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(target("before").track_focus(&bh))
            .child(Tabs::new("tabs").tab("one", "One").tab("two", "Two"))
            .child(
                Toolbar::new("bar")
                    .item(ToolbarItem::button("bold", "Bold"))
                    .item(ToolbarItem::button("italic", "Italic")),
            )
            .child(
                RadioGroup::new("size")
                    .item("s", "Small")
                    .item("l", "Large"),
            )
            .child(
                ToggleGroup::new("align")
                    .item("left", "Left")
                    .item("right", "Right"),
            )
            .child(
                Menubar::new("menus")
                    .menu("file", "File", |menu, _, _| {
                        menu.item(MenuItem::new("new", "New"))
                    })
                    .menu("edit", "Edit", |menu, _, _| {
                        menu.item(MenuItem::new("undo", "Undo"))
                    }),
            )
            .child(TagGroup::new("tags").items(tags))
            .child(target("after").track_focus(&ah))
    });
    focus(cx, &before);
    let mut steps = 0;
    while !focused_in(cx, &after) && steps < 20 {
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        steps += 1;
    }
    assert_eq!(
        steps, 7,
        "six roving groups should add exactly six tab stops"
    );
    for _ in 0..7 {
        cx.update(|window, cx| window.focus_prev(cx));
        cx.run_until_parked();
    }
    assert!(focused_in(cx, &before));
}

#[gpui::test]
fn modality_flips_between_pointer_and_keyboard_with_the_last_input(cx: &mut TestAppContext) {
    let field = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let f = field.clone();
    let cx = harness(cx, move |_, _| {
        div().p(px(20.)).child(target("field").track_focus(&f))
    });
    press(cx, "field");
    assert_eq!(cx.update(|window, _| modality(window)), Modality::Pointer);
    keys(cx, "a");
    assert_eq!(cx.update(|window, _| modality(window)), Modality::Keyboard);
    assert!(cx.update(|window, _| modality(window).shows_focus_ring()));
    press(cx, "field");
    assert_eq!(cx.update(|window, _| modality(window)), Modality::Pointer);
    assert!(focused_in(cx, &field));
}

#[gpui::test]
fn a_backdrop_press_that_closes_a_menu_in_a_dialog_keeps_the_keyboard_in_the_dialog(
    cx: &mut TestAppContext,
) {
    let (a, b, outside) = (
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
        cx.update(|cx| cx.focus_handle().tab_stop(true)),
    );
    let dialog_closes = Log::<Close>::default();
    let (ah, bh, xh, d) = (a.clone(), b.clone(), outside.clone(), dialog_closes.clone());
    let cx = harness(cx, move |_, _| {
        let (ah, bh, d) = (ah.clone(), bh.clone(), d.clone());
        div()
            .size_full()
            .child(target("outside").track_focus(&xh))
            .child(
                Dialog::new("dlg")
                    .trigger(opener("open"))
                    .title("Profile settings")
                    .on_close(move |close, _, _| d.push(*close))
                    .content(move |_, _, _| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(target("a").track_focus(&ah))
                            .child(
                                DropdownMenu::new("dd")
                                    .trigger(opener("menu"))
                                    .menu(|menu, _, _| menu.item(MenuItem::new("copy", "Copy"))),
                            )
                            .child(target("b").track_focus(&bh))
                    }),
            )
    });
    press(cx, "open");
    advance(cx, 1_000);
    press(cx, "menu");
    assert!(shown("dd-menu"));
    let corner = gpui::point(px(5.), px(5.));
    let inside = mark("a").center();
    click(cx, corner);
    advance(cx, 1_000);
    assert!(!shown("dd-menu") && shown("dlg-surface"));
    cx.simulate_mouse_down(corner, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_move(inside, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_up(inside, gpui::MouseButton::Left, gpui::Modifiers::none());
    advance(cx, 1_000);
    assert!(
        shown("dlg-surface"),
        "a drag from the backdrop closed the dialog"
    );
    assert!(dialog_closes.is_empty());
    let (mut seen_a, mut seen_b) = (false, false);
    for step in 0..8 {
        tab(cx);
        assert!(!focused_in(cx, &outside), "tab {step} escaped the trap");
        assert!(!nothing_focused(cx), "tab {step} dropped focus");
        seen_a |= focused_in(cx, &a);
        seen_b |= focused_in(cx, &b);
    }
    assert!(seen_a && seen_b, "the trap skipped its own controls");
}

#[gpui::test]
fn pressing_the_dialog_backdrop_returns_focus_to_the_trigger(cx: &mut TestAppContext) {
    let trigger = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let th = trigger.clone();
    let cx = harness(cx, move |_, _| {
        Dialog::new("dlg")
            .trigger(opener("open").track_focus(&th))
            .title("Profile settings")
            .content(|_, _, _| target("dlg-body"))
    });
    focus(cx, &trigger);
    press(cx, "open");
    advance(cx, 1_000);
    assert!(shown("dlg-surface"));
    assert!(!focused_in(cx, &trigger));
    click(cx, gpui::point(px(5.), px(5.)));
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
    assert!(focused_in(cx, &trigger), "the backdrop press dropped focus");
    assert_eq!(
        last_close(cx),
        Some(Close::new(Why::PressOutside, By::Pointer))
    );
}
