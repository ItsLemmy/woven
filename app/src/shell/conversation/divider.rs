use gpui::{
    App, Context, CursorStyle, DispatchPhase, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, canvas, div, prelude::*, px,
};

use super::TalkView;
use super::next_request;
use crate::tokens::shell::conversation::{COLUMN_LEAST, INSET, PICTURE_WIDTH};
use crate::tokens::shell::task::{
    RAIL_EDGE, RAIL_HANDLE, RAIL_HANDLE_HELD, RAIL_HANDLE_HIT, RAIL_HANDLE_INK, RAIL_HEAD,
    RAIL_WIDTH, TILE_PICTURE,
};

const GROUP: &str = "conversation-divider";

#[derive(Clone, Copy)]
pub struct TilesWidth(pub f32);

impl gpui::Global for TilesWidth {}

#[derive(Clone, Copy)]
pub(super) struct RailDrag {
    from: f32,
    was: f32,
    width: f32,
    moved: bool,
}

pub(super) fn kept(cx: &App) -> f32 {
    cx.try_global::<TilesWidth>()
        .map_or(RAIL_WIDTH, |kept| kept.0)
}

pub(crate) fn picture_width(cx: &App) -> f32 {
    kept(cx).max(PICTURE_WIDTH)
}

pub(super) fn fit(width: f32, (wide, high): (f32, f32)) -> f32 {
    let beside = wide - COLUMN_LEAST - 2. * INSET - RAIL_EDGE;
    let tall = ((high - 2. * RAIL_EDGE - RAIL_HEAD) * RAIL_WIDTH / TILE_PICTURE).floor();
    width.clamp(RAIL_WIDTH, beside.min(tall).max(RAIL_WIDTH))
}

impl TalkView {
    pub(super) fn rail_width(&self, room: (f32, f32), cx: &App) -> f32 {
        let width = self.rail_drag.map_or_else(|| kept(cx), |drag| drag.width);
        fit(width, room)
    }

    pub(super) fn dragging_rail(&self) -> bool {
        self.rail_drag.is_some()
    }

    fn room(&self) -> Option<(f32, f32)> {
        let area = self.drawn_at.get()?;
        Some((f32::from(area.size.width), f32::from(area.size.height)))
    }

    pub(super) fn divider(
        &self,
        right: f32,
        ink: impl Fn(f32) -> Hsla,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let held = self.rail_drag.is_some();
        let line = div()
            .w(px(RAIL_HANDLE))
            .h_full()
            .rounded_full()
            .when(held, |line| line.bg(ink(RAIL_HANDLE_HELD)))
            .when(!held, |line| {
                line.group_hover(GROUP, |line| line.bg(ink(RAIL_HANDLE_INK)))
            });
        let view = cx.weak_entity();
        let follow = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                if held {
                    window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
                }
                let moved = view.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let at = f32::from(event.position.x);
                    let left = event.pressed_button == Some(MouseButton::Left);
                    (moved.update(cx, |view, cx| match left {
                        true => view.drag_rail(at, cx),
                        false => view.let_go_of_rail(cx),
                    }))
                    .ok();
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        view.update(cx, |view, cx| view.let_go_of_rail(cx)).ok();
                    }
                });
            },
        )
        .absolute()
        .size_0();
        div()
            .id(GROUP)
            .group(GROUP)
            .absolute()
            .top(px(RAIL_EDGE))
            .bottom(px(RAIL_EDGE))
            .right(px(right - RAIL_HANDLE_HIT / 2.))
            .w(px(RAIL_HANDLE_HIT))
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    view.press_rail(event, cx);
                }),
            )
            .child(line)
            .child(follow)
    }

    fn press_rail(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        if event.click_count >= 2 {
            self.rail_drag = None;
            self.keep_rail(RAIL_WIDTH, cx);
            return;
        }
        let Some(room) = self.room() else {
            return;
        };
        let was = self.rail_width(room, cx);
        self.rail_drag = Some(RailDrag {
            from: f32::from(event.position.x),
            was,
            width: was,
            moved: false,
        });
        cx.notify();
    }

    fn drag_rail(&mut self, at: f32, cx: &mut Context<Self>) {
        let room = self.room();
        let Some(drag) = self.rail_drag.as_mut() else {
            return;
        };
        let width = drag.was + drag.from - at;
        if width == drag.width {
            return;
        }
        let drawn = room.map(|room| (fit(drag.width, room), fit(width, room)));
        drag.width = width;
        drag.moved = true;
        if drawn.is_none_or(|(was, is)| was != is) {
            cx.notify();
        }
    }

    pub(super) fn let_go_of_rail(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.rail_drag.take() else {
            return;
        };
        cx.notify();
        if let (true, Some(room)) = (drag.moved, self.room()) {
            self.keep_rail(fit(drag.width, room).round(), cx);
        }
    }

    pub(super) fn drop_rail_drag(&mut self) {
        self.rail_drag = None;
    }

    fn keep_rail(&mut self, width: f32, cx: &mut Context<Self>) {
        cx.notify();
        if width == kept(cx) {
            return;
        }
        log!("browser: task tiles width {width}");
        cx.set_global(TilesWidth(width));
        if let Some(shell) = self.shell.upgrade() {
            let browser = shell.read(cx).browser.clone();
            browser.keep_tiles_width(width, cx);
        }
        cx.refresh_windows();
    }

    pub(super) fn follow_kept_width(&mut self, cx: &mut Context<Self>) {
        let wanted = picture_width(cx);
        let grew = wanted > self.pictured_at;
        self.pictured_at = wanted;
        let Some(shell) = self.shell.upgrade().filter(|_| grew) else {
            return;
        };
        let browser = shell.read(cx).browser.clone();
        for (tab, request, picture) in &mut self.pictures {
            let small = match picture {
                Some(picture) => picture.size().0 < 2. * wanted,
                None => !self.unpictured.contains(tab),
            };
            if small {
                let was = std::mem::replace(request, next_request());
                if self.keeps_asked.contains(&was) {
                    self.keeps_asked.push(*request);
                }
                browser.task_picture(*tab, *request, wanted, cx);
            }
        }
    }
}
