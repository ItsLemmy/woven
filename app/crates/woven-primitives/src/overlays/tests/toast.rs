use std::time::Duration;

use gpui::{
    Entity, FocusHandle, InteractiveElement, ParentElement, Styled, TestAppContext,
    VisualTestContext, div,
};

use super::{Log, activate, away, label, shown, trigger};
use crate::overlays::toast::{Toast, ToastId, ToastRegion, ToastVariant, Toaster};
use crate::test_support::{advance, focused_in, harness, hover, keys, mark, mount, press};

fn toaster(cx: &mut VisualTestContext) -> Entity<Toaster> {
    cx.update(|window, cx| Toaster::of(window, cx))
}

fn show(cx: &mut VisualTestContext, toast: Toast) -> ToastId {
    let toaster = toaster(cx);
    let id = cx.update(|_, cx| toaster.update(cx, |t, cx| t.show(toast, cx)));
    cx.run_until_parked();
    id
}

fn timer(cx: &mut VisualTestContext) -> bool {
    let toaster = toaster(cx);
    cx.read(|cx| toaster.read(cx).has_timer())
}

#[gpui::test]
fn a_toast_shows_with_its_role_and_expires_once_after_its_duration(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| ToastRegion::new("toasts"));
    activate(cx);
    show(
        cx,
        Toast::new("Saved").duration(Duration::from_millis(2_000)),
    );
    assert_eq!(label("toasts-toast-1"), "Status");
    advance(cx, 1_999);
    assert!(shown("toasts-toast-1"));
    advance(cx, 1);
    assert!(!shown("toasts-toast-1"));
    assert!(!timer(cx), "an empty toaster holds no timer");
}

#[gpui::test]
fn hovering_the_region_pauses_expiry_and_leaving_resumes_it(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| ToastRegion::new("toasts"));
    activate(cx);
    show(
        cx,
        Toast::new("Saved").duration(Duration::from_millis(1_000)),
    );
    advance(cx, 400);
    hover(cx, "toasts-toast-1");
    assert!(!timer(cx), "a paused toaster holds no timer");
    advance(cx, 10_000);
    assert!(shown("toasts-toast-1"));
    away(cx);
    advance(cx, 599);
    assert!(shown("toasts-toast-1"), "the remaining time carries over");
    advance(cx, 1);
    assert!(!shown("toasts-toast-1"));
}

#[gpui::test]
fn window_blur_pauses_expiry(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| ToastRegion::new("toasts"));
    activate(cx);
    show(
        cx,
        Toast::new("Saved").duration(Duration::from_millis(1_000)),
    );
    cx.deactivate_window();
    advance(cx, 5_000);
    assert!(shown("toasts-toast-1"));
    assert!(!timer(cx));
    activate(cx);
    advance(cx, 1_000);
    assert!(!shown("toasts-toast-1"));
}

#[gpui::test]
fn the_action_runs_and_dismisses_its_toast(cx: &mut TestAppContext) {
    let undone: Log<ToastId> = Log::default();
    let cx = harness(cx, |_, _| ToastRegion::new("toasts"));
    let log = undone.clone();
    let id = show(
        cx,
        Toast::new("Tab closed").action("Undo", move |id, _, _| log.push(*id)),
    );
    press(cx, "toasts-toast-1-action");
    assert_eq!(undone.all(), [id]);
    assert!(!shown("toasts-toast-1"));
    show(cx, Toast::new("Again").persistent());
    press(cx, "toasts-toast-2-close");
    assert!(!shown("toasts-toast-2"));
}

#[gpui::test]
fn only_max_visible_toasts_show_and_the_queue_advances(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| ToastRegion::new("toasts").max_visible(2));
    activate(cx);
    for title in ["One", "Two", "Three"] {
        show(cx, Toast::new(title).persistent());
    }
    assert!(shown("toasts-toast-3") && shown("toasts-toast-2"));
    assert!(!shown("toasts-toast-1"), "the oldest waits for room");
    press(cx, "toasts-toast-3-close");
    assert!(shown("toasts-toast-1"));
    assert!(!timer(cx), "persistent toasts never start a timer");
}

#[gpui::test]
fn f8_focuses_the_region_and_error_toasts_are_alerts(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| ToastRegion::new("toasts"));
    cx.update(|_, cx| crate::overlays::init(cx));
    activate(cx);
    show(
        cx,
        Toast::new("Sync failed")
            .variant(ToastVariant::Error)
            .duration(Duration::from_millis(1_000)),
    );
    assert_eq!(label("toasts-toast-1"), "Alert");
    keys(cx, "f8");
    let toaster = toaster(cx);
    let region = cx.read(|cx| toaster.read(cx).region_focus().clone());
    assert!(cx.update(|window, cx| region.contains_focused(window, cx)));
    assert!(!timer(cx), "focus within the region pauses expiry");
    advance(cx, 5_000);
    assert!(shown("toasts-toast-1"));
}

#[gpui::test]
fn an_idle_region_never_renders_again(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx, |_, _| ToastRegion::new("toasts"));
    let before = cx.read(|cx| view.read(cx).renders().count());
    advance(cx, 60 * 60 * 1000);
    assert_eq!(cx.read(|cx| view.read(cx).renders().count()), before);
    assert!(!timer(cx));
}

fn with_page(cx: &mut TestAppContext) -> (&mut VisualTestContext, FocusHandle) {
    let page: FocusHandle = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let p = page.clone();
    let cx = harness(cx, move |_, _| {
        div()
            .size_full()
            .child(trigger("before").track_focus(&p))
            .child(ToastRegion::new("toasts"))
    });
    activate(cx);
    cx.update(|window, cx| page.focus(window, cx));
    (cx, page)
}

#[gpui::test]
fn newer_toasts_come_first(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| ToastRegion::new("toasts"));
    activate(cx);
    show(cx, Toast::new("Saved").persistent());
    show(cx, Toast::new("Synced").persistent());
    let (older, newer) = (mark("toasts-toast-1").bounds, mark("toasts-toast-2").bounds);
    assert!(newer.top() < older.top());
}

#[gpui::test]
fn f8_again_returns_focus_where_it_was(cx: &mut TestAppContext) {
    let (cx, page) = with_page(cx);
    show(cx, Toast::new("Saved").persistent());
    keys(cx, "f8");
    assert!(!focused_in(cx, &page));
    keys(cx, "f8");
    assert!(focused_in(cx, &page));
}

#[gpui::test]
fn escape_closes_the_focused_toast_then_the_next_then_returns_focus(cx: &mut TestAppContext) {
    let (cx, page) = with_page(cx);
    show(cx, Toast::new("Saved").persistent());
    show(cx, Toast::new("Synced").persistent());
    keys(cx, "f8");
    keys(cx, "escape");
    assert!(!shown("toasts-toast-2"), "the newest had focus");
    assert!(shown("toasts-toast-1"));
    assert!(!focused_in(cx, &page), "focus moved to the next toast");
    keys(cx, "escape");
    assert!(!shown("toasts-toast-1"));
    assert!(focused_in(cx, &page));
}

#[gpui::test]
fn a_toast_that_cannot_be_dismissed_ignores_escape(cx: &mut TestAppContext) {
    let (cx, _) = with_page(cx);
    show(cx, Toast::new("Required").persistent().dismissible(false));
    keys(cx, "f8 escape");
    advance(cx, 1_000);
    assert!(shown("toasts-toast-1"));
}

#[gpui::test]
fn updating_a_showing_toast_changes_it_in_place(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| ToastRegion::new("toasts"));
    activate(cx);
    let id = show(cx, Toast::new("Uploading").persistent());
    let toaster = toaster(cx);
    let updated = cx.update(|_, cx| {
        toaster.update(cx, |t, cx| {
            t.update(
                id,
                Toast::new("Uploaded").duration(Duration::from_millis(1_000)),
                cx,
            )
        })
    });
    cx.run_until_parked();
    assert!(updated);
    assert_eq!(cx.read(|cx| toaster.read(cx).ids()), [id]);
    advance(cx, 1_000);
    assert!(!shown("toasts-toast-1"));
}
