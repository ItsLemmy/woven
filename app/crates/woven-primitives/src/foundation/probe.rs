use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::{Bounds, Canvas, ElementId, Pixels, SharedString, Styled, Window, WindowId, canvas};

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub window: WindowId,
    pub id: SharedString,
    pub label: SharedString,
    pub bounds: Bounds<Pixels>,
}

impl Mark {
    pub fn center(&self) -> gpui::Point<Pixels> {
        self.bounds.center()
    }
}

type Seen = (SharedString, SharedString, Bounds<Pixels>);

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static WATCHING: Cell<bool> = const { Cell::new(false) };
    static FRAMES: RefCell<HashMap<WindowId, Vec<Seen>>> = RefCell::default();
}

pub fn enable() {
    ENABLED.set(true);
}

pub fn enabled() -> bool {
    ENABLED.get()
}

fn window_id(window: &Window) -> WindowId {
    window.window_handle().window_id()
}

pub fn frame() -> Option<Canvas<()>> {
    if !enabled() {
        return None;
    }
    Some(
        canvas(
            |_, _, _| {},
            |_, _, window, cx| {
                if !WATCHING.replace(true) {
                    cx.on_window_closed(|_, closed| {
                        FRAMES.with_borrow_mut(|frames| frames.remove(&closed));
                    })
                    .detach();
                }
                FRAMES.with_borrow_mut(|frames| frames.insert(window_id(window), Vec::new()));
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
            move |bounds, _, window, _| seen(window, id, label, bounds),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}

fn seen(window: &Window, id: SharedString, label: SharedString, bounds: Bounds<Pixels>) {
    let shown = bounds.intersect(&window.content_mask().bounds);
    if shown.size.width <= Pixels::ZERO || shown.size.height <= Pixels::ZERO {
        return;
    }
    FRAMES.with_borrow_mut(|frames| {
        (frames.entry(window_id(window)).or_default()).push((id, label, shown))
    });
}

pub fn track_id(id: &ElementId, label: impl Into<SharedString>) -> Option<Canvas<()>> {
    if !enabled() {
        return None;
    }
    track(id.to_string(), label)
}

pub fn marks() -> Vec<Mark> {
    let mut marks: Vec<Mark> = FRAMES.with_borrow(|frames| {
        (frames.iter())
            .flat_map(|(window, seen)| {
                (seen.iter()).map(move |(id, label, bounds)| Mark {
                    window: *window,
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
            (mark.window.as_u64(), y as i64, x as i64)
        };
        at(a).cmp(&at(b)).then_with(|| a.id.cmp(&b.id))
    });
    marks
}

pub fn find(id: &str) -> Option<Mark> {
    marks().into_iter().find(|mark| mark.id == id)
}

pub fn find_in(window: WindowId, id: &str) -> Option<Mark> {
    marks()
        .into_iter()
        .find(|mark| mark.window == window && mark.id == id)
}

#[cfg(test)]
mod tests {
    use gpui::{Context, IntoElement, ParentElement, Render, TestAppContext, div, point, px, size};

    use super::*;

    struct Probed;

    impl Render for Probed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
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

    struct Pair;

    fn spot(x: f32, y: f32, mark: Option<Canvas<()>>) -> impl IntoElement {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .size(px(10.))
            .children(mark)
    }

    impl Render for Pair {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .relative()
                .size_full()
                .children(frame())
                .child(spot(50., 0., track("b", "B")))
                .child(spot(0., 30., track_id(&ElementId::from("a"), "A")))
                .child(spot(0., 0., track("c", "C")))
        }
    }

    #[test]
    fn nothing_is_tracked_until_the_probe_is_enabled() {
        assert!(!enabled());
        assert!(frame().is_none());
        assert!(track("off", "Off").is_none());
        assert!(track_id(&ElementId::from("off"), "Off").is_none());
        assert!(marks().is_empty());
        assert!(find("off").is_none());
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
        assert_eq!(mark.center(), point(px(20.), px(10.)));
        assert!(find("probed-gone").is_none(), "a zero-size mark isn't one");
    }

    #[gpui::test]
    fn marks_sort_by_row_then_column_and_find_in_scopes_to_a_window(cx: &mut TestAppContext) {
        enable();
        let first = cx.add_window(|_, _| Pair);
        let second = cx.add_window(|_, _| Probed);
        cx.run_until_parked();
        for window in [first.into(), second.into()] {
            let window: gpui::AnyWindowHandle = window;
            window.update(cx, |_, window, _| window.refresh()).unwrap();
        }
        cx.run_until_parked();
        let ids: Vec<_> = (marks().into_iter())
            .filter(|mark| mark.window == first.window_id())
            .map(|mark| mark.id)
            .collect();
        assert_eq!(ids, vec![SharedString::from("c"), "b".into(), "a".into()]);
        assert!(find_in(first.window_id(), "a").is_some());
        assert!(find_in(second.window_id(), "a").is_none());
        assert!(find_in(second.window_id(), "probed-button").is_some());
        cx.update(|cx| {
            second
                .update(cx, |_, window, _| window.remove_window())
                .unwrap()
        });
        cx.run_until_parked();
        assert!(
            find("probed-button").is_none(),
            "a closed window forgets its marks"
        );
        assert_eq!(find("a").map(|mark| mark.label), Some("A".into()));
    }
}
