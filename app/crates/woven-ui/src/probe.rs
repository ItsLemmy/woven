use std::cell::{Cell, RefCell};
use std::collections::HashMap;
#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{
    App, Bounds, Canvas, ElementId, Pixels, SharedString, Styled, Window, WindowId, canvas,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[cfg(not(test))]
static ENABLED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub window: WindowId,
    pub role: &'static str,
    pub view: usize,
    pub id: SharedString,
    pub label: SharedString,
    pub bounds: Bounds<Pixels>,
}

impl Mark {
    pub fn center(&self) -> (f32, f32) {
        let center = self.bounds.center();
        (center.x.into(), center.y.into())
    }
}

thread_local! {
    static FRAMES: RefCell<HashMap<WindowId, Vec<Seen>>> = RefCell::default();
    static WINDOWS: RefCell<HashMap<WindowId, (&'static str, usize)>> = RefCell::default();
    static WATCHING: Cell<bool> = const { Cell::new(false) };
}

#[cfg(test)]
thread_local! {
    static ENABLED_HERE: Cell<bool> = const { Cell::new(false) };
}

#[cfg(not(test))]
pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}

#[cfg(test)]
pub fn enable() {
    ENABLED_HERE.set(true);
}

#[cfg(not(test))]
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[cfg(test)]
pub fn enabled() -> bool {
    ENABLED_HERE.get()
}

pub fn register(window: &Window, role: &'static str, cx: &App) {
    if !enabled() {
        return;
    }
    if !WATCHING.replace(true) {
        cx.on_window_closed(|_, closed| forget(closed)).detach();
    }
    let id = Window::window_handle(window).window_id();
    WINDOWS.with_borrow_mut(|windows| windows.insert(id, (role, native_view(window))));
}

type Seen = (SharedString, SharedString, Bounds<Pixels>);

pub fn frame() -> Option<Canvas<()>> {
    if !enabled() {
        return None;
    }
    Some(
        canvas(
            |_, _, _| {},
            |_, _, window, _| {
                let id = Window::window_handle(window).window_id();
                FRAMES.with_borrow_mut(|frames| frames.insert(id, Vec::new()));
            },
        )
        .absolute()
        .size_0(),
    )
}

pub fn track(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Option<Canvas<()>> {
    if !enabled() {
        return None;
    }
    let (id, label) = (id.into(), label.into());
    Some(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| seen(window, &id, &label, bounds),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}

pub fn track_with<I: Into<SharedString>, L: Into<SharedString>>(
    mark: impl FnOnce() -> (I, L),
) -> Option<Canvas<()>> {
    let (id, label) = enabled().then(mark)?;
    track(id, label)
}

pub fn track_id(id: &ElementId, label: impl Into<SharedString>) -> Option<Canvas<()>> {
    track_with(|| (id.to_string(), label))
}

pub fn marks() -> Vec<Mark> {
    let windows = WINDOWS.with_borrow(Clone::clone);
    let mut marks: Vec<Mark> = FRAMES.with_borrow(|frames| {
        (frames.iter())
            .flat_map(|(window, seen)| {
                let (role, view) = windows.get(window).copied().unwrap_or(("unknown", 0));
                (seen.iter()).map(move |(id, label, bounds)| Mark {
                    window: *window,
                    role,
                    view,
                    id: id.clone(),
                    label: label.clone(),
                    bounds: *bounds,
                })
            })
            .collect()
    });
    marks.sort_by(|a, b| {
        let at = |mark: &Mark| {
            let (x, y): (f32, f32) = (mark.bounds.origin.x.into(), mark.bounds.origin.y.into());
            (mark.role, mark.window.as_u64(), y as i64, x as i64)
        };
        at(a).cmp(&at(b)).then_with(|| a.id.cmp(&b.id))
    });
    marks
}

pub fn find(id: &str) -> Option<Mark> {
    marks().into_iter().find(|mark| mark.id == id)
}

pub fn windows() -> Vec<(WindowId, &'static str, usize)> {
    let mut windows: Vec<_> = WINDOWS.with_borrow(|windows| {
        (windows.iter())
            .map(|(id, (role, view))| (*id, *role, *view))
            .collect()
    });
    windows.sort_by_key(|(id, role, _)| (*role, id.as_u64()));
    windows
}

fn seen(window: &Window, id: &SharedString, label: &SharedString, bounds: Bounds<Pixels>) {
    let shown = bounds.intersect(&window.content_mask().bounds);
    if shown.size.width <= Pixels::ZERO || shown.size.height <= Pixels::ZERO {
        return;
    }
    let window_id = Window::window_handle(window).window_id();
    FRAMES.with_borrow_mut(|frames| {
        (frames.entry(window_id).or_default()).push((id.clone(), label.clone(), shown))
    });
}

fn forget(window: WindowId) {
    FRAMES.with_borrow_mut(|frames| frames.remove(&window));
    WINDOWS.with_borrow_mut(|windows| windows.remove(&window));
}

fn native_view(window: &Window) -> usize {
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::AppKit(handle)) => handle.ns_view.as_ptr() as usize,
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get() as usize,
        Ok(RawWindowHandle::Xcb(handle)) => handle.window.get() as usize,
        Ok(RawWindowHandle::Wayland(handle)) => handle.surface.as_ptr() as usize,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, div, prelude::*, px, size};

    use super::*;

    struct Probed;

    impl Render for Probed {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .children(frame())
                .child(
                    div()
                        .relative()
                        .w(px(40.))
                        .h(px(20.))
                        .children(track("probed-button", "Probed")),
                )
                .children(track("probed-gone", "Clipped").map(|mark| mark.w(px(0.))))
        }
    }

    #[gpui::test]
    fn a_tracked_element_reports_its_painted_bounds_once_enabled(cx: &mut TestAppContext) {
        assert!(track("off", "Off").is_none());
        enable();
        let window = cx.add_window(|_, _| Probed);
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| window.resize(size(px(200.), px(100.))))
            .unwrap();
        cx.run_until_parked();
        let mark = find("probed-button").expect("the tracked button painted");
        assert_eq!(
            marks().len(),
            1,
            "each frame starts the window's marks afresh"
        );
        assert_eq!(mark.label.as_ref(), "Probed");
        assert_eq!(mark.bounds.size, size(px(40.), px(20.)));
        assert_eq!(mark.center(), (20., 10.));
        assert!(find("probed-gone").is_none(), "a zero-size mark isn't one");
    }
}
