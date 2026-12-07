mod common;

use std::rc::Rc;

use common::*;
use gpui::{
    AnyElement, App, Entity, ParentElement, Styled, TestAppContext, VisualTestContext, Window, div,
    px,
};
use woven_primitives::collections::combobox::{Combobox, ComboboxState};
use woven_primitives::collections::command_palette::{CommandItem, CommandPalette};
use woven_primitives::collections::select::Select;
use woven_primitives::foundation::overlay::{
    OverlayFrame, OverlayHost, OverlayKind, OverlaySpec, OverlaySurface,
};
use woven_primitives::foundation::window_ui::WindowUi;
use woven_primitives::overlays::alert_dialog::AlertDialog;
use woven_primitives::overlays::dialog::Dialog;
use woven_primitives::overlays::dropdown_menu::DropdownMenu;
use woven_primitives::overlays::hover_card::HoverCard;
use woven_primitives::overlays::menu::MenuItem;
use woven_primitives::overlays::popover::Popover;
use woven_primitives::overlays::sheet::Sheet;
use woven_primitives::overlays::tooltip::Tooltip;

type Events = Log<(&'static str, OverlayKind)>;

struct Recording(Events);

struct RecordingSurface(Events, OverlayKind);

impl OverlayHost for Recording {
    fn open(&self, spec: &OverlaySpec, _: &mut Window, _: &mut App) -> Box<dyn OverlaySurface> {
        self.0.push(("open", spec.kind));
        Box::new(RecordingSurface(self.0.clone(), spec.kind))
    }
}

impl OverlaySurface for RecordingSurface {
    fn frame(
        &mut self,
        frame: OverlayFrame<'_>,
        owner: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        self.0.push(("frame", self.1));
        Some((frame.content)(&frame.overlay_cx(), owner, cx))
    }

    fn close(self: Box<Self>, _: &mut Window, _: &mut App) {
        self.0.push(("close", self.1));
    }
}

fn install(cx: &mut VisualTestContext) -> Events {
    let events = Events::default();
    let host = Rc::new(Recording(events.clone()));
    cx.update(|window, cx| WindowUi::of(window, cx).update(cx, |ui, _| ui.set_host(host)));
    events
}

fn phases(events: &Events) -> Vec<&'static str> {
    let mut seen: Vec<_> = events.all().into_iter().map(|(phase, _)| phase).collect();
    seen.dedup();
    seen
}

fn round_trip(
    cx: &mut VisualTestContext,
    events: &Events,
    surface: &str,
    kind: OverlayKind,
    open: impl FnOnce(&mut VisualTestContext),
) {
    let before = events.len();
    open(cx);
    assert!(shown(surface), "{surface} was not drawn by the custom host");
    keys(cx, "escape");
    advance(cx, 1_000);
    away(cx);
    advance(cx, 1_000);
    assert!(!shown(surface), "{surface} stayed open");
    let mine: Vec<_> = events.all().split_off(before);
    let mut seen: Vec<_> = mine.iter().map(|(phase, _)| *phase).collect();
    seen.dedup();
    assert_eq!(
        seen,
        ["open", "frame", "close"],
        "{surface} host calls out of order"
    );
    assert!(
        mine.iter().all(|(_, k)| *k == kind),
        "{surface} opened as {mine:?}"
    );
}

#[gpui::test]
fn a_popover_and_a_dropdown_menu_open_frame_and_close_through_a_custom_host(
    cx: &mut TestAppContext,
) {
    let cx = harness(cx, |_, _| {
        div()
            .flex()
            .gap(px(40.))
            .p(px(20.))
            .child(
                Popover::new("pop")
                    .trigger(opener("pop-open"))
                    .content(|_, _, _| target("pop-body")),
            )
            .child(
                DropdownMenu::new("dd")
                    .trigger(opener("dd-open"))
                    .menu(|menu, _, _| menu.item(MenuItem::new("copy", "Copy"))),
            )
    });
    let events = install(cx);
    round_trip(cx, &events, "pop-body", OverlayKind::Popup, |cx| {
        press(cx, "pop-open")
    });
    round_trip(cx, &events, "dd-menu-copy", OverlayKind::Popup, |cx| {
        press(cx, "dd-open")
    });
}

#[gpui::test]
fn dialogs_alert_dialogs_and_sheets_open_frame_and_close_through_a_custom_host(
    cx: &mut TestAppContext,
) {
    let cx = harness(cx, |_, _| {
        div()
            .flex()
            .gap(px(40.))
            .p(px(20.))
            .child(
                Dialog::new("dlg")
                    .trigger(opener("dlg-open"))
                    .title("Dialog")
                    .content(|_, _, _| target("dlg-body")),
            )
            .child(
                AlertDialog::new("alert")
                    .trigger(opener("alert-open"))
                    .title("Alert"),
            )
            .child(
                Sheet::new("sheet")
                    .trigger(opener("sheet-open"))
                    .title("Sheet")
                    .content(|_, _, _| target("sheet-body")),
            )
    });
    let events = install(cx);
    round_trip(cx, &events, "dlg-body", OverlayKind::Modal, |cx| {
        press(cx, "dlg-open")
    });
    round_trip(cx, &events, "alert-confirm", OverlayKind::Modal, |cx| {
        press(cx, "alert-open")
    });
    round_trip(cx, &events, "sheet-body", OverlayKind::Modal, |cx| {
        press(cx, "sheet-open")
    });
}

#[gpui::test]
fn selects_comboboxes_and_command_palettes_open_frame_and_close_through_a_custom_host(
    cx: &mut TestAppContext,
) {
    let state = Slot::<Entity<ComboboxState>>::default();
    let s = state.clone();
    let cx = harness(cx, move |window, cx| {
        let combo = window.use_keyed_state("city-state", cx, ComboboxState::new);
        s.put(combo.clone());
        div()
            .flex()
            .flex_col()
            .gap(px(40.))
            .p(px(20.))
            .child(
                Select::new("fruit")
                    .items(items(&["Apple", "Banana"]))
                    .w(px(160.)),
            )
            .child(
                Combobox::new("city")
                    .state(&combo)
                    .items(items(&["Berlin", "Bern"]))
                    .w(px(160.)),
            )
            .child(
                CommandPalette::new("palette")
                    .commands(Rc::from(vec![CommandItem::new("new-tab", "New Tab")]))
                    .trigger(opener("palette-open")),
            )
    });
    let events = install(cx);
    round_trip(cx, &events, "fruit-apple", OverlayKind::Popup, |cx| {
        press(cx, "fruit")
    });
    round_trip(cx, &events, "city-berlin", OverlayKind::Popup, |cx| {
        press(cx, "city");
        type_text(cx, "b");
    });
    round_trip(
        cx,
        &events,
        "palette-dialog-surface",
        OverlayKind::Modal,
        |cx| press(cx, "palette-open"),
    );
}

#[gpui::test]
fn tooltips_and_hover_cards_open_frame_and_close_through_a_custom_host(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        div()
            .flex()
            .gap(px(120.))
            .p(px(80.))
            .child(Tooltip::new("tip").trigger(target("help")).text("Help"))
            .child(
                HoverCard::new("card")
                    .trigger(target("profile"))
                    .content(|_, _, _| target("card-body")),
            )
    });
    let events = install(cx);
    round_trip(cx, &events, "tip-surface", OverlayKind::Tooltip, |cx| {
        hover(cx, "help");
        advance(cx, 600);
    });
    round_trip(cx, &events, "card-body", OverlayKind::Popup, |cx| {
        hover(cx, "profile");
        advance(cx, 1_000);
    });
    assert!(phases(&events).ends_with(&["close"]));
}

#[gpui::test]
fn window_ui_escape_dismisses_overlays_drawn_by_a_custom_host(cx: &mut TestAppContext) {
    let (open, closes) = (Flag::default(), Log::default());
    let (o, c) = (open.clone(), closes.clone());
    let cx = harness(cx, move |_, _| {
        let (o, c) = (o.clone(), c.clone());
        div().p(px(20.)).child(
            Popover::new("pop")
                .trigger(opener("open"))
                .on_open_change(move |next, _, _| o.set(*next))
                .on_close(move |close, _, _| c.push(*close))
                .content(|_, _, _| {
                    Dialog::new("inner")
                        .trigger(opener("inner-open"))
                        .title("Inner")
                })
                .w(px(200.)),
        )
    });
    let events = install(cx);
    press(cx, "open");
    press(cx, "inner-open");
    assert!(shown("inner-surface"));
    assert_eq!(layers(cx), 2);
    let escape = |cx: &mut VisualTestContext| {
        let stopped = cx.update(|window, cx| {
            let ui = WindowUi::of(window, cx);
            WindowUi::escape(&ui, window, cx)
        });
        cx.run_until_parked();
        advance(cx, 1_000);
        stopped
    };
    assert!(escape(cx));
    assert!(!shown("inner-surface") && shown("open"));
    assert_eq!(layers(cx), 1);
    assert!(escape(cx));
    assert_eq!(layers(cx), 0);
    assert!(!open.get());
    assert_eq!(closes.len(), 1);
    assert!(!escape(cx), "an empty stack claimed the key");
    let kinds: Vec<_> = (events.all().into_iter())
        .filter(|(phase, _)| *phase == "open")
        .map(|(_, kind)| kind)
        .collect();
    assert_eq!(kinds, [OverlayKind::Popup, OverlayKind::Modal]);
    assert_eq!(
        events
            .all()
            .iter()
            .filter(|(phase, _)| *phase == "close")
            .count(),
        2
    );
}

#[gpui::test]
fn the_custom_host_content_is_inline_so_ancestor_clipping_applies_with_no_deferred_layer(
    cx: &mut TestAppContext,
) {
    let clipped = |_: &mut Window, _: &mut App| {
        div().p(px(20.)).child(
            div().w(px(300.)).h(px(24.)).overflow_hidden().child(
                Popover::new("pop")
                    .trigger(opener("open"))
                    .content(|_, _, _| target("pop-body")),
            ),
        )
    };
    let cx = harness(cx, clipped);
    press(cx, "open");
    assert!(
        shown("pop-body"),
        "the in-window host should escape clipping"
    );
    keys(cx, "escape");
    advance(cx, 1_000);
    let events = install(cx);
    press(cx, "open");
    assert_eq!(layers(cx), 1);
    assert_eq!(phases(&events), ["open", "frame"]);
    assert!(
        !shown("pop-body"),
        "custom host content escaped its ancestor's clip, so something deferred it"
    );
    keys(cx, "escape");
    advance(cx, 1_000);
    assert_eq!(phases(&events), ["open", "frame", "close"]);
    assert_eq!(layers(cx), 0);
}
