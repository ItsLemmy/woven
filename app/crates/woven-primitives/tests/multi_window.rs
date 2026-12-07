mod common;

use common::windowed::{Windowed, windowed};
use common::*;
use gpui::{
    App, IntoElement, Modifiers, ParentElement, Styled, TestAppContext, VisualTestContext, Window,
    div, point, px,
};
use woven_primitives::foundation::dismiss::{By, Close, DismissOn, Why};
use woven_primitives::foundation::overlay::AnchorSource;
use woven_primitives::foundation::popup::Popup;
use woven_primitives::foundation::theme::{Theme, ThemeMode};
use woven_primitives::foundation::window_ui::WindowUi;
use woven_primitives::overlays::dialog::Dialog;
use woven_primitives::overlays::toast::{Toast, Toaster};
use woven_primitives::overlays::tooltip::Tooltip;

fn window<E: IntoElement>(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> VisualTestContext {
    harness(cx, render).clone()
}

fn dialog(
    id: &'static str,
    trigger: &'static str,
    closes: &Log<Close>,
) -> impl Fn(&mut Window, &mut App) -> Dialog + 'static {
    let closes = closes.clone();
    move |_, _| {
        let closes = closes.clone();
        Dialog::new(id)
            .trigger(opener(trigger))
            .title("Window dialog")
            .on_close(move |close, _, _| closes.push(*close))
    }
}

#[gpui::test]
fn each_window_keeps_its_own_dismiss_stack(cx: &mut TestAppContext) {
    let (a_closes, b_closes) = (Log::default(), Log::default());
    let mut a = window(cx, dialog("a-dlg", "a-open", &a_closes));
    let mut b = window(cx, dialog("b-dlg", "b-open", &b_closes));
    press(&mut a, "a-open");
    press(&mut b, "b-open");
    assert_eq!((layers(&mut a), layers(&mut b)), (1, 1));
    keys(&mut b, "escape");
    advance(&mut b, 1_000);
    assert!(!shown("b-dlg-surface"));
    assert!(
        shown("a-dlg-surface"),
        "escape in window b closed window a's dialog"
    );
    assert!(a_closes.is_empty());
    assert_eq!(b_closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    assert_eq!((layers(&mut a), layers(&mut b)), (1, 0));
    keys(&mut b, "escape");
    assert!(
        shown("a-dlg-surface"),
        "an empty stack forwarded escape to another window"
    );
    keys(&mut a, "escape");
    advance(&mut a, 1_000);
    assert!(!shown("a-dlg-surface"));
}

#[gpui::test]
fn each_window_keeps_its_own_theme_override(cx: &mut TestAppContext) {
    let mut a = window(cx, |_, _| div());
    let mut b = window(cx, |_, _| div());
    a.update(|_, cx| Theme::set(Theme::light(), cx));
    b.update(|window, cx| Theme::set_for_window(Some(Theme::dark()), window, cx));
    let mode = |cx: &mut VisualTestContext| cx.update(|window, cx| Theme::of(window, cx).mode);
    assert_eq!(mode(&mut a), ThemeMode::Light);
    assert_eq!(mode(&mut b), ThemeMode::Dark);
    a.update(|window, cx| Theme::set_for_window(Some(Theme::dark()), window, cx));
    b.update(|window, cx| Theme::set_for_window(None, window, cx));
    assert_eq!(mode(&mut a), ThemeMode::Dark);
    assert_eq!(
        mode(&mut b),
        ThemeMode::Light,
        "clearing b's override fell back to the app theme"
    );
}

#[gpui::test]
fn each_window_keeps_its_own_toast_queue(cx: &mut TestAppContext) {
    let mut a = window(cx, |_, _| div());
    let mut b = window(cx, |_, _| div());
    let toaster_a = a.update(|window, cx| Toaster::of(window, cx));
    let toaster_b = b.update(|window, cx| Toaster::of(window, cx));
    assert_ne!(toaster_a.entity_id(), toaster_b.entity_id());
    toaster_a.update(&mut a, |t, cx| {
        t.show(Toast::new("Saved"), cx);
        t.show(Toast::new("Synced"), cx);
    });
    assert_eq!(a.read(|cx| toaster_a.read(cx).len()), 2);
    assert!(b.read(|cx| toaster_b.read(cx).is_empty()));
    assert_eq!(
        a.update(|window, cx| Toaster::of(window, cx)).entity_id(),
        toaster_a.entity_id()
    );
}

#[gpui::test]
fn a_warm_tooltip_group_in_one_window_does_not_skip_the_delay_in_another(cx: &mut TestAppContext) {
    let mut a = window(cx, |_, _| {
        div()
            .p(px(80.))
            .child(Tooltip::new("a-tip").trigger(target("a-help")).text("Help"))
    });
    let mut b = window(cx, |_, _| {
        div()
            .p(px(80.))
            .child(Tooltip::new("b-tip").trigger(target("b-help")).text("Help"))
    });
    hover(&mut a, "a-help");
    advance(&mut a, 500);
    assert!(shown("a-tip-surface"));
    let at = mark("b-help").center();
    b.simulate_mouse_move(at, None, Modifiers::none());
    b.run_until_parked();
    assert!(
        !shown("b-tip-surface"),
        "window b borrowed window a's warm grace"
    );
    advance(&mut b, 500);
    assert!(shown("b-tip-surface"));
}

#[gpui::test]
fn closing_a_window_prunes_its_window_ui(cx: &mut TestAppContext) {
    let mut a = window(cx, |_, _| div());
    let id = window_id(&mut a);
    a.update(|window, cx| WindowUi::of(window, cx));
    assert!(a.read(|cx| WindowUi::for_id(id, cx)).is_some());
    a.update(|window, _| window.remove_window());
    a.run_until_parked();
    assert!(cx.read(|cx| WindowUi::for_id(id, cx)).is_none());
}

#[gpui::test]
fn an_adopted_child_window_shares_and_can_dismiss_its_owners_stack(cx: &mut TestAppContext) {
    let closes = Log::default();
    let mut owner = window(cx, dialog("a-dlg", "a-open", &closes));
    let mut child = window(cx, |_, _| div().size_full());
    let ui = owner.update(|window, cx| WindowUi::of(window, cx));
    let child_id = window_id(&mut child);
    child.update(|_, cx| WindowUi::adopt(child_id, &ui, cx));
    press(&mut owner, "a-open");
    assert_eq!(
        layers(&mut child),
        1,
        "the child does not see its owner's layer"
    );
    keys(&mut child, "escape");
    advance(&mut owner, 1_000);
    assert!(!shown("a-dlg-surface"));
    assert_eq!(closes.all(), [Close::new(Why::Escape, By::Keyboard)]);
    assert_eq!(layers(&mut owner), 0);
}

fn menu_in_a_surface_window(cx: &mut TestAppContext) -> (Flag, Log<Close>, Windowed) {
    let (open, closes) = (Flag::default(), Log::<Close>::default());
    let (o, c) = (open.clone(), closes.clone());
    let windows = windowed(cx, move |_, _| {
        let (o, c) = (o.clone(), c.clone());
        div().size_full().child(
            Popup::new("menu")
                .open(o.get())
                .anchor(AnchorSource::Point(point(px(40.), px(40.))))
                .dismiss_on(DismissOn::MENU)
                .on_close(move |close, window, _| {
                    o.set(false);
                    c.push(*close);
                    window.refresh();
                })
                .content(|_, _, _| target("menu-item").into_any_element()),
        )
    });
    let mut windows = windows;
    open.set(true);
    windows.owner.update(|window, _| window.refresh());
    windows.owner.run_until_parked();
    assert_eq!(layers(&mut windows.owner), 1);
    (open, closes, windows)
}

#[gpui::test]
fn owner_blur_to_its_own_surface_window_keeps_a_menu_open(cx: &mut TestAppContext) {
    let (open, closes, mut windows) = menu_in_a_surface_window(cx);
    activate(&mut windows.child);
    advance(&mut windows.owner, 1_000);
    assert!(
        open.get(),
        "moving key focus to the menu's own window closed it"
    );
    assert!(closes.is_empty());
    let mut third = window(cx, |_, _| div().size_full());
    activate(&mut third);
    advance(&mut windows.owner, 1_000);
    assert!(
        !open.get(),
        "a third window took key focus and the menu stayed"
    );
    assert_eq!(closes.all(), [Close::new(Why::WindowLeft, By::Pointer)]);
    assert_eq!(layers(&mut windows.owner), 0);
}

#[gpui::test]
fn surface_blur_back_to_its_owner_keeps_a_menu_open(cx: &mut TestAppContext) {
    let (open, closes, mut windows) = menu_in_a_surface_window(cx);
    activate(&mut windows.child);
    activate(&mut windows.owner);
    advance(&mut windows.owner, 1_000);
    assert!(
        open.get(),
        "key focus returning to the owner closed the menu"
    );
    assert!(closes.is_empty());
}

#[gpui::test]
fn closing_the_owner_releases_its_adopted_windows(cx: &mut TestAppContext) {
    let mut owner = window(cx, |_, _| div());
    let mut child = window(cx, |_, _| div());
    let child_id = window_id(&mut child);
    let ui = owner.update(|window, cx| WindowUi::of(window, cx));
    owner.update(|_, cx| WindowUi::adopt(child_id, &ui, cx));
    assert_eq!(cx.read(|cx| ui.read(cx).adopted().to_vec()), [child_id]);
    owner.update(|window, _| window.remove_window());
    owner.run_until_parked();
    assert!(
        cx.read(|cx| WindowUi::for_id(child_id, cx)).is_none(),
        "the pooled child still points at its closed owner's window ui"
    );
    let fresh = child.update(|window, cx| WindowUi::of(window, cx));
    assert_ne!(fresh.entity_id(), ui.entity_id());
}

#[gpui::test]
fn a_released_window_gets_its_own_window_ui_again(cx: &mut TestAppContext) {
    let mut owner = window(cx, |_, _| div());
    let mut child = window(cx, |_, _| div());
    let child_id = window_id(&mut child);
    let ui = owner.update(|window, cx| WindowUi::of(window, cx));
    owner.update(|_, cx| WindowUi::adopt(child_id, &ui, cx));
    let shared = child.update(|window, cx| WindowUi::of(window, cx));
    assert_eq!(shared.entity_id(), ui.entity_id());
    owner.update(|_, cx| WindowUi::release(child_id, cx));
    let own = child.update(|window, cx| WindowUi::of(window, cx));
    assert_ne!(own.entity_id(), ui.entity_id());
    assert!(cx.read(|cx| ui.read(cx).adopted().is_empty()));
    let owner_id = window_id(&mut owner);
    owner.update(|_, cx| WindowUi::release(owner_id, cx));
    assert_eq!(
        cx.read(|cx| WindowUi::for_id(owner_id, cx))
            .map(|ui| ui.entity_id()),
        Some(ui.entity_id()),
        "releasing an owner from itself dropped its own window ui"
    );
}
