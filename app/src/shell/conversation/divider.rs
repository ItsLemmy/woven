use gpui::{
    App, Context, CursorStyle, DispatchPhase, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, canvas, div, prelude::*, px,
};

use super::TalkView;
use crate::tokens::shell::conversation::{COLUMN_LEAST, INSET};
use crate::tokens::shell::task::{
    RAIL_EDGE, RAIL_HANDLE, RAIL_HANDLE_HELD, RAIL_HANDLE_HIT, RAIL_HANDLE_INK, RAIL_WIDTH,
};

const GROUP: &str = "conversation-divider";

#[derive(Clone, Copy)]
pub struct TilesWidth(pub f32);

impl gpui::Global for TilesWidth {}

#[derive(Clone, Copy)]
pub(super) struct RailDrag {
    from: f32,
    was: f32,
    pub(super) width: f32,
    wide: f32,
}

pub(super) fn kept(cx: &App) -> f32 {
    cx.try_global::<TilesWidth>()
        .map_or(RAIL_WIDTH, |kept| kept.0)
}

pub(super) fn fit(width: f32, wide: f32) -> f32 {
    let widest = (wide - COLUMN_LEAST - 2. * INSET - RAIL_EDGE).max(RAIL_WIDTH);
    width.clamp(RAIL_WIDTH, widest)
}

impl TalkView {
    pub(super) fn rail_width(&self, wide: f32, cx: &App) -> f32 {
        let width = self.rail_drag.map_or_else(|| kept(cx), |drag| drag.width);
        fit(width, wide)
    }

    pub(super) fn divider(
        &self,
        right: f32,
        wide: f32,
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
        let follow = held.then(|| {
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
                    let moved = view.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture
                            && event.pressed_button == Some(MouseButton::Left)
                        {
                            let at = f32::from(event.position.x);
                            moved.update(cx, |view, cx| view.drag_rail(at, cx)).ok();
                        }
                    });
                    let released = view.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            released.update(cx, |view, cx| view.let_go_of_rail(cx)).ok();
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });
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
                cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    view.press_rail(event, wide, cx);
                }),
            )
            .child(line)
            .children(follow)
    }

    fn press_rail(&mut self, event: &MouseDownEvent, wide: f32, cx: &mut Context<Self>) {
        if event.click_count >= 2 {
            self.rail_drag = None;
            self.keep_rail(RAIL_WIDTH, cx);
            return;
        }
        let was = self.rail_width(wide, cx);
        self.rail_drag = Some(RailDrag {
            from: f32::from(event.position.x),
            was,
            width: was,
            wide,
        });
        cx.notify();
    }

    fn drag_rail(&mut self, at: f32, cx: &mut Context<Self>) {
        let Some(drag) = self.rail_drag.as_mut() else {
            return;
        };
        let width = drag.was + drag.from - at;
        if width != drag.width {
            drag.width = width;
            cx.notify();
        }
    }

    pub(super) fn let_go_of_rail(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.rail_drag.take() else {
            return;
        };
        self.keep_rail(fit(drag.width, drag.wide).round(), cx);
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
}
