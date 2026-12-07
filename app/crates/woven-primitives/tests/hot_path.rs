mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::*;
use gpui::{
    Entity, InteractiveElement, IntoElement, Modifiers, ParentElement, Role, ScrollDelta,
    ScrollEvent, ScrollHandle, Styled, TestAppContext, TouchPhase, VisualTestContext, div, point,
    px,
};
use woven_primitives::collections::command_palette::{CommandItem, CommandPalette};
use woven_primitives::collections::list_box::ListBox;
use woven_primitives::collections::select::Select;
use woven_primitives::collections::tree::Tree;
use woven_primitives::collections::virtual_list::VirtualList;
use woven_primitives::controls::button::Button;
use woven_primitives::controls::checkbox::Checkbox;
use woven_primitives::controls::color_picker::{Channel, ColorPicker, Swatch};
use woven_primitives::controls::password_input::PasswordInput;
use woven_primitives::controls::search_field::SearchField;
use woven_primitives::controls::segmented_control::SegmentedControl;
use woven_primitives::controls::slider::Slider;
use woven_primitives::controls::switch::Switch;
use woven_primitives::controls::text_field::TextField;
use woven_primitives::foundation::a11y::node;
use woven_primitives::foundation::bind::keyed_creations;
use woven_primitives::foundation::collection::ItemMeta;
use woven_primitives::navigation::accordion::Accordion;
use woven_primitives::navigation::meter::Meter;
use woven_primitives::navigation::progress::Progress;
use woven_primitives::navigation::scroll_area::ScrollArea;
use woven_primitives::navigation::tabs::Tabs;
use woven_primitives::overlays::context_menu::ContextMenu;
use woven_primitives::overlays::dialog::Dialog;
use woven_primitives::overlays::dropdown_menu::DropdownMenu;
use woven_primitives::overlays::menu::MenuItem;
use woven_primitives::overlays::popover::Popover;
use woven_primitives::overlays::sheet::Sheet;
use woven_primitives::overlays::toast::ToastRegion;
use woven_primitives::overlays::tooltip::Tooltip;

const HOUR: u64 = 60 * 60 * 1_000;

fn idle_for_an_hour(cx: &mut VisualTestContext, view: &Entity<Harness>, what: &str) {
    advance(cx, 5_000);
    let renders = cx.read(|cx| view.read(cx).renders());
    let before = renders.count();
    advance(cx, HOUR);
    assert_eq!(renders.count(), before, "{what} rendered while idle");
}

fn now(cx: &mut VisualTestContext) -> std::time::Instant {
    cx.update(|_, cx| cx.background_executor().now())
}

fn opens_in_one_frame(
    cx: &mut VisualTestContext,
    content: &str,
    open: impl FnOnce(&mut VisualTestContext),
) {
    let start = now(cx);
    open(cx);
    assert_eq!(now(cx), start, "opening {content} advanced the clock");
    assert!(
        shown(content),
        "{content} was not painted in its opening frame"
    );
    keys(cx, "escape");
    advance(cx, 1_000);
    away(cx);
    advance(cx, 1_000);
}

#[gpui::test]
fn every_overlay_paints_its_content_in_the_frame_of_its_opening_press(cx: &mut TestAppContext) {
    let tip = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let t = tip.clone();
    let cx = harness(cx, move |_, _| {
        div()
            .flex()
            .flex_wrap()
            .gap(px(24.))
            .p(px(20.))
            .child(
                Popover::new("pop")
                    .trigger(opener("pop-open"))
                    .content(|_, _, _| target("pop-body")),
            )
            .child(
                Dialog::new("dlg")
                    .trigger(opener("dlg-open"))
                    .title("Dialog")
                    .content(|_, _, _| target("dlg-body")),
            )
            .child(
                Sheet::new("sheet")
                    .trigger(opener("sheet-open"))
                    .content(|_, _, _| target("sheet-body")),
            )
            .child(
                DropdownMenu::new("dd")
                    .trigger(opener("dd-open"))
                    .menu(|menu, _, _| menu.item(MenuItem::new("copy", "Copy"))),
            )
            .child(
                Select::new("fruit")
                    .items(items(&["Apple", "Banana"]))
                    .w(px(140.)),
            )
            .child(
                CommandPalette::new("palette")
                    .commands(Rc::from(vec![CommandItem::new("new-tab", "New Tab")]))
                    .trigger(opener("palette-open")),
            )
            .child(
                Tooltip::new("tip")
                    .trigger(target("help").track_focus(&t))
                    .text("Help"),
            )
    });
    opens_in_one_frame(cx, "pop-body", |cx| press(cx, "pop-open"));
    opens_in_one_frame(cx, "dlg-body", |cx| press(cx, "dlg-open"));
    opens_in_one_frame(cx, "sheet-body", |cx| press(cx, "sheet-open"));
    opens_in_one_frame(cx, "dd-menu-copy", |cx| press(cx, "dd-open"));
    opens_in_one_frame(cx, "fruit-apple", |cx| press(cx, "fruit"));
    opens_in_one_frame(cx, "palette-new-tab", |cx| press(cx, "palette-open"));
    opens_in_one_frame(cx, "tip-surface", |cx| {
        keys(cx, "shift");
        focus(cx, &tip);
    });
}

#[gpui::test]
fn an_idle_window_of_controls_and_collections_never_renders_in_an_hour(cx: &mut TestAppContext) {
    let tree: Rc<[ItemMeta]> = Rc::from(vec![
        ItemMeta::new("docs", "docs"),
        ItemMeta::new("guide", "guide.md").level(1),
        ItemMeta::new("app", "app"),
    ]);
    let (view, cx) = mount(cx, move |_, _| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(Button::new("save").label("Save"))
            .child(Checkbox::new("wifi").label("Wi-Fi"))
            .child(Switch::new("dark").label("Dark"))
            .child(
                SegmentedControl::new("view")
                    .item("list", "List")
                    .item("grid", "Grid"),
            )
            .child(Slider::new("volume").default_value(40.).w(px(160.)))
            .child(Tabs::new("tabs").tab("one", "One").tab("two", "Two"))
            .child(Accordion::new("faq").item("ship", "Shipping", |_, _| div().child("Soon")))
            .child(Progress::new("upload").value(0.4))
            .child(Meter::new("battery").value(0.7))
            .child(
                Tree::new("files")
                    .items(tree.clone())
                    .default_expanded(["docs"]),
            )
            .child(ListBox::new("list").items(items(&["One", "Two", "Three"])))
            .child(PasswordInput::new("secret").label("Password").w(px(200.)))
            .child(
                ColorPicker::new("tint")
                    .swatches(Rc::from(vec![
                        Swatch::new("red", gpui::hsla(0., 1., 0.5, 1.), "Red"),
                        Swatch::new("blue", gpui::hsla(0.6, 1., 0.5, 1.), "Blue"),
                    ]))
                    .columns(2)
                    .hex(true)
                    .channels(&[Channel::Hue, Channel::Saturation, Channel::Lightness])
                    .w(px(200.)),
            )
    });
    activate(cx);
    press(cx, "tint-swatches-blue");
    idle_for_an_hour(cx, &view, "a window with a picked swatch");
    press(cx, "wifi");
    keys(cx, "space");
    idle_for_an_hour(cx, &view, "a window with a focused checkbox");
    press(cx, "faq-header-ship");
    advance(cx, 1_000);
    idle_for_an_hour(cx, &view, "a window with an expanded accordion");
}

#[gpui::test]
fn blurred_text_and_search_fields_stop_their_caret_and_stay_idle(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(TextField::new("name").w(px(200.)))
            .child(SearchField::new("find").w(px(200.)))
            .child(PasswordInput::new("secret").w(px(200.)))
            .child(target("elsewhere"))
    });
    activate(cx);
    press(cx, "name");
    type_text(cx, "hi");
    press(cx, "find");
    type_text(cx, "cat");
    press(cx, "secret");
    type_text(cx, "hunter2");
    press(cx, "secret-toggle");
    let renders = cx.read(|cx| view.read(cx).renders());
    let blinking = renders.count();
    advance(cx, 2_000);
    assert!(
        renders.count() > blinking,
        "a focused field should blink its caret"
    );
    press(cx, "elsewhere");
    idle_for_an_hour(cx, &view, "a window with blurred text fields");
}

#[gpui::test]
fn a_settled_scroll_area_and_an_empty_toast_region_stay_idle(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let h = handle.clone();
    let (view, cx) = mount(cx, move |_, _| {
        div()
            .size_full()
            .p(px(20.))
            .child(
                ScrollArea::new("area")
                    .handle(&h)
                    .w(px(200.))
                    .h(px(100.))
                    .children(
                        (0..20usize)
                            .map(|ix| node(("row", ix), Role::ListItem).h(px(30.)).w_full()),
                    ),
            )
            .child(ToastRegion::new("toasts"))
    });
    activate(cx);
    cx.simulate_event(ScrollEvent {
        position: mark("area").center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-60.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    cx.run_until_parked();
    assert!(handle.offset().y < px(0.), "the wheel did not scroll");
    away(cx);
    idle_for_an_hour(
        cx,
        &view,
        "a settled scroll area with an empty toast region",
    );
}

#[gpui::test]
fn a_settled_open_popover_and_dialog_stay_idle(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div()
            .p(px(20.))
            .flex()
            .gap(px(40.))
            .child(
                Popover::new("pop")
                    .trigger(opener("pop-open"))
                    .content(|_, _, _| target("pop-body")),
            )
            .child(
                Dialog::new("dlg")
                    .trigger(opener("dlg-open"))
                    .title("Dialog")
                    .content(|_, _, _| target("dlg-body")),
            )
    });
    activate(cx);
    press(cx, "pop-open");
    idle_for_an_hour(cx, &view, "a settled popover");
    assert!(shown("pop-body"));
    keys(cx, "escape");
    press(cx, "dlg-open");
    idle_for_an_hour(cx, &view, "a settled dialog");
    assert!(shown("dlg-body"));
}

#[gpui::test]
fn a_virtualized_list_of_ten_thousand_draws_only_its_visible_rows(cx: &mut TestAppContext) {
    let rows: Rc<[ItemMeta]> = (0..10_000)
        .map(|ix| ItemMeta::new(format!("row{ix}"), format!("Row {ix}")))
        .collect();
    let (view, cx) = mount(cx, move |_, _| {
        ListBox::new("big")
            .items(rows.clone())
            .virtualized(px(24.))
            .h(px(240.))
            .w(px(200.))
    });
    activate(cx);
    let drawn = count_with("big-row");
    assert!(drawn > 0 && drawn < 20, "drew {drawn} of 10,000 rows");
    press(cx, "big-row0");
    keys(cx, "end");
    assert!(shown("big-row9999"));
    assert!(count_with("big-row") < 20);
    idle_for_an_hour(cx, &view, "a virtualized list");
}

#[gpui::test]
fn springs_settle_and_stop_after_a_flip_then_stay_idle_for_an_hour(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(Switch::new("dark").label("Dark"))
            .child(
                SegmentedControl::new("view")
                    .item("list", "List")
                    .item("grid", "Grid")
                    .item("columns", "Columns"),
            )
            .child(Tabs::new("tabs").tab("one", "One").tab("two", "Two"))
    });
    activate(cx);
    idle_for_an_hour(cx, &view, "an unflipped switch, segmented control and tabs");
    press(cx, "dark");
    press(cx, "view-columns");
    press(cx, "tabs-tab-two");
    idle_for_an_hour(cx, &view, "a flipped switch, segmented control and tabs");
}

fn cells(count: usize) -> impl Fn(&mut gpui::Window, &mut gpui::App) -> gpui::Div + 'static {
    move |_, _| {
        div()
            .p(px(40.))
            .flex()
            .flex_wrap()
            .gap(px(4.))
            .children((0..count).map(|ix| {
                div()
                    .flex()
                    .child(
                        Tooltip::new(("tip", ix))
                            .trigger(node(("cell", ix), Role::Button).size(px(20.)))
                            .text("Cell"),
                    )
                    .child(
                        ContextMenu::new(("ctx", ix))
                            .area(node(("area", ix), Role::Group).size(px(20.)))
                            .menu(|menu, _, _| menu.item(MenuItem::new("copy", "Copy"))),
                    )
            }))
    }
}

#[gpui::test]
fn fifty_closed_tooltips_and_context_menus_allocate_nothing_per_cell(cx: &mut TestAppContext) {
    woven_primitives::foundation::probe::enable();
    let before = keyed_creations();
    let (view, cx) = mount(cx, cells(50));
    activate(cx);
    for _ in 0..3 {
        rerender(cx, &view);
    }
    assert!(shown("cell-49") && shown("area-49"));
    assert_eq!(
        keyed_creations(),
        before,
        "closed cells created keyed state while idle"
    );
    assert_eq!(layers(cx), 0);
    let next = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.focused(cx).is_some()
        })
    };
    assert!(!next(cx), "closed cells injected tab stops");
    idle_for_an_hour(cx, &view, "fifty closed tooltips and context menus");
    assert_eq!(keyed_creations(), before);
}

#[gpui::test]
fn a_tooltip_returns_to_zero_after_it_closes(cx: &mut TestAppContext) {
    woven_primitives::foundation::probe::enable();
    let (view, cx) = mount(cx, cells(3));
    activate(cx);
    let start = keyed_creations();
    hover(cx, "cell-1");
    advance(cx, 600);
    assert!(shown("tip-1-surface"));
    let opened = keyed_creations() - start;
    assert!(opened > 0, "an open tooltip should hold its state");
    away(cx);
    advance(cx, 1_000);
    assert!(!shown("tip-1-surface"));
    assert_eq!(layers(cx), 0);
    idle_for_an_hour(cx, &view, "a closed tooltip");
    let settled = keyed_creations();
    for _ in 0..3 {
        rerender(cx, &view);
    }
    assert_eq!(keyed_creations(), settled);
    hover(cx, "cell-1");
    advance(cx, 600);
    assert!(shown("tip-1-surface"));
    assert_eq!(
        keyed_creations() - settled,
        opened,
        "the closed tooltip kept its state instead of dropping back to zero"
    );
    away(cx);
    advance(cx, 1_000);
    right_click(cx, mark("area-2").center());
    advance(cx, 1_000);
    assert!(shown("ctx-2-menu"));
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("ctx-2-menu"));
    let closed = keyed_creations();
    right_click(cx, mark("area-2").center());
    advance(cx, 1_000);
    assert!(
        keyed_creations() > closed,
        "the closed context menu kept its state instead of dropping back to zero"
    );
}

#[gpui::test]
fn virtual_list_renders_only_visible_rows_for_ten_thousand_items(cx: &mut TestAppContext) {
    let calls = Rc::new(Cell::new(0usize));
    let counted = calls.clone();
    let (view, cx) = mount(cx, move |_, _| {
        let counted = counted.clone();
        VirtualList::new("huge")
            .count(10_000)
            .row_height(px(24.))
            .render_item(move |ix, _, _, _| {
                counted.set(counted.get() + 1);
                div().child(format!("Row {ix}")).into_any_element()
            })
            .h(px(240.))
            .w(px(200.))
    });
    activate(cx);
    calls.set(0);
    rerender(cx, &view);
    let built = calls.get();
    assert!(built > 0 && built < 40, "built {built} of 10,000 rows");
    press(cx, "huge-row-0");
    keys(cx, "end");
    assert!(shown("huge-row-9999"));
    assert!(count_with("huge-row-") < 40);
    calls.set(0);
    rerender(cx, &view);
    assert!(calls.get() < 40, "built {} rows at the end", calls.get());
    idle_for_an_hour(cx, &view, "a virtual list of ten thousand rows");
}
