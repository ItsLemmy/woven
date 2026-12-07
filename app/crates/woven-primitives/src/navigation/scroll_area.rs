use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, Stateful, StatefulInteractiveElement,
    Styled, Task, Window, point, px,
};

use crate::foundation::a11y::{node, orientation, range};
use crate::foundation::bind::keyed;
use crate::foundation::drag::{DragSession, scrub};
use crate::foundation::motion::Transition;
use crate::foundation::motion::drive;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

pub const HIDE_DELAY: Duration = Duration::from_millis(600);
pub const MIN_THUMB: f32 = 18.;
const INSET: f32 = 2.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollbarVisibility {
    #[default]
    Auto,
    Always,
    Hover,
    Scroll,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAxes {
    #[default]
    Vertical,
    Horizontal,
    Both,
}

impl ScrollAxes {
    fn has(self, vertical: bool) -> bool {
        match self {
            ScrollAxes::Both => true,
            ScrollAxes::Vertical => vertical,
            ScrollAxes::Horizontal => !vertical,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollAreaPart {
    Viewport,
    Scrollbar,
    Thumb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollAreaSnapshot {
    pub vertical: bool,
    pub visible: bool,
    pub dragging: bool,
    pub opacity: f32,
}

#[derive(Default)]
pub struct Scrolling {
    awake: bool,
    hovered: bool,
    asked: bool,
    hide: Option<Task<()>>,
}

impl Scrolling {
    pub fn awake(&self) -> bool {
        self.awake
    }

    pub fn has_timer(&self) -> bool {
        self.hide.is_some()
    }
}

pub fn thumb(view: f32, extra: f32, offset: f32, track: f32) -> Option<(f32, f32)> {
    if extra < 0.5 || track <= 0. || view <= 0. {
        return None;
    }
    let len = (track * view / (view + extra)).max(MIN_THUMB.min(track));
    let start = (track - len) * (offset / extra).clamp(0., 1.);
    Some((start, len))
}

pub fn track_press(
    view: f32,
    extra: f32,
    offset: f32,
    track: f32,
    at: f32,
    jump: bool,
) -> Option<f32> {
    let (start, len) = thumb(view, extra, offset, track)?;
    if (start..=start + len).contains(&at) {
        return None;
    }
    let next = match jump {
        true => match track > len {
            true => ((at - len / 2.).clamp(0., track - len) / (track - len)) * extra,
            false => offset,
        },
        false => match at < start {
            true => offset - view,
            false => offset + view,
        },
    };
    Some(next.clamp(0., extra))
}

pub fn drag_ratio(view: f32, extra: f32, track: f32) -> f32 {
    match thumb(view, extra, 0., track) {
        Some((_, len)) if track > len => extra / (track - len),
        _ => 0.,
    }
}

#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    handle: Option<ScrollHandle>,
    axes: ScrollAxes,
    visibility: ScrollbarVisibility,
    children: Vec<AnyElement>,
    styling: Styling<ScrollAreaSnapshot, ScrollAreaPart>,
}

impl_primitive!(ScrollArea {
    snapshot: ScrollAreaSnapshot,
    part: ScrollAreaPart
});

impl ScrollArea {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            handle: None,
            axes: ScrollAxes::Vertical,
            visibility: ScrollbarVisibility::Auto,
            children: Vec::new(),
            styling: Styling::new(),
        }
    }

    pub fn handle(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    pub fn axes(mut self, axes: ScrollAxes) -> Self {
        self.axes = axes;
        self
    }

    pub fn visibility(mut self, visibility: ScrollbarVisibility) -> Self {
        self.visibility = visibility;
        self
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn wake(state: &Entity<Scrolling>, window: &mut Window, cx: &mut App) {
    let weak = state.downgrade();
    let executor = cx.background_executor().clone();
    let task = window.spawn(cx, async move |cx| {
        executor.timer(HIDE_DELAY).await;
        cx.update(|_, cx| {
            weak.update(cx, |s, cx| {
                s.awake = false;
                s.hide = None;
                cx.notify();
            })
            .ok();
        })
        .ok();
    });
    state.update(cx, |s, cx| {
        s.awake = true;
        s.hide = Some(task);
        cx.notify();
    });
}

fn themed_root(el: Stateful<Div>, _: &ScrollAreaSnapshot, _: &Theme) -> Stateful<Div> {
    el.overflow_hidden()
}

fn themed_viewport(el: Stateful<Div>, _: &ScrollAreaSnapshot, _: &Theme) -> Stateful<Div> {
    el
}

fn themed_scrollbar(el: Stateful<Div>, snap: &ScrollAreaSnapshot, theme: &Theme) -> Stateful<Div> {
    el.when(snap.dragging, |el| el.bg(theme.color.hover))
        .rounded(theme.radius.full)
}

fn themed_thumb(el: Stateful<Div>, snap: &ScrollAreaSnapshot, theme: &Theme) -> Stateful<Div> {
    let strong = theme.color.text_muted;
    el.rounded(theme.radius.full)
        .bg(match snap.dragging {
            true => theme.color.text_muted,
            false => theme.color.border_strong,
        })
        .hover(move |s| s.bg(strong))
}

struct Bar {
    corner: f32,
    vertical: bool,
    view: f32,
    extra: f32,
    offset: f32,
    track: f32,
}

impl RenderOnce for ScrollArea {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let children = std::mem::take(&mut self.children);
        let theme = Theme::of(window, cx);
        let handle = match self.handle.clone() {
            Some(handle) => handle,
            None => keyed(&id, "handle", window, cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone(),
        };
        let state = keyed(&id, "scrolling", window, cx, |_, _| Scrolling::default());
        let sessions = [true, false].map(|vertical| {
            let slot = if vertical { "drag-y" } else { "drag-x" };
            keyed(&id, slot, window, cx, |_, _| DragSession::new())
        });
        let dragging = sessions.iter().any(|s| s.read(cx).pressed());
        let bounds = handle.bounds();
        let (max, offset) = (handle.max_offset(), handle.offset());
        if bounds.size.width <= px(0.) && !state.read(cx).asked {
            state.update(cx, |s, _| s.asked = true);
            window.request_animation_frame();
        }
        let overflow =
            (self.axes.has(true) && max.y > px(0.5)) || (self.axes.has(false) && max.x > px(0.5));
        let s = state.read(cx);
        let visible = match self.visibility {
            ScrollbarVisibility::Always => true,
            ScrollbarVisibility::Auto => overflow,
            ScrollbarVisibility::Hover => overflow && (s.hovered || s.awake || dragging),
            ScrollbarVisibility::Scroll => overflow && (s.awake || dragging),
        };
        let motion = theme.motion.small;
        let fade = keyed(&id, "fade", window, cx, move |_, _| Transition::new(motion));
        let shown = drive(&fade, visible, window, cx);
        let size = theme.size.scrollbar.as_f32();
        let corner = match self.axes {
            ScrollAxes::Both => size,
            _ => 0.,
        };
        let snap = ScrollAreaSnapshot {
            vertical: true,
            visible,
            dragging,
            opacity: shown.as_ref().map_or(0., |shown| shown.progress),
        };
        let viewport = div_id(part_id(&id, "viewport"))
            .size_full()
            .track_scroll(&handle)
            .map(|el| match self.axes {
                ScrollAxes::Vertical => el.overflow_y_scroll(),
                ScrollAxes::Horizontal => el.overflow_x_scroll(),
                ScrollAxes::Both => el.overflow_scroll(),
            })
            .children(children);
        let viewport = self.styling.part(
            ScrollAreaPart::Viewport,
            viewport,
            &snap,
            themed_viewport,
            window,
            cx,
        );
        let bars: Vec<Stateful<Div>> = shown
            .map(|shown| {
                [true, false]
                    .into_iter()
                    .filter(|vertical| self.axes.has(*vertical))
                    .map(|vertical| {
                        let bar = Bar {
                            corner,
                            vertical,
                            view: if vertical {
                                bounds.size.height
                            } else {
                                bounds.size.width
                            }
                            .as_f32(),
                            extra: if vertical { max.y } else { max.x }.as_f32(),
                            offset: -if vertical { offset.y } else { offset.x }.as_f32(),
                            track: if vertical {
                                bounds.size.height
                            } else {
                                bounds.size.width
                            }
                            .as_f32()
                                - corner
                                - INSET * 2.,
                        };
                        let session = sessions[if vertical { 0 } else { 1 }].clone();
                        let snap = ScrollAreaSnapshot {
                            vertical,
                            opacity: shown.progress,
                            ..snap
                        };
                        self.scrollbar(
                            &id,
                            bar,
                            session,
                            (&handle, &state),
                            &snap,
                            size,
                            window,
                            cx,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (hover, wheel) = (state.clone(), state.clone());
        let hover_mode = self.visibility == ScrollbarVisibility::Hover;
        let root = node(id, Role::ScrollView)
            .on_scroll(move |_, window, cx| wake(&wheel, window, cx))
            .on_hover(move |inside, window, cx| {
                hover.update(cx, |s, cx| {
                    s.hovered = *inside;
                    cx.notify();
                });
                if !*inside && hover_mode {
                    wake(&hover, window, cx);
                }
            })
            .child(viewport)
            .children(bars);
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

fn div_id(id: ElementId) -> Stateful<Div> {
    gpui::div().id(id)
}

impl ScrollArea {
    #[allow(clippy::too_many_arguments)]
    fn scrollbar(
        &self,
        id: &ElementId,
        bar: Bar,
        session: Entity<DragSession>,
        (handle, state): (&ScrollHandle, &Entity<Scrolling>),
        snap: &ScrollAreaSnapshot,
        size: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let vertical = bar.vertical;
        let (name, thumb_name) = match vertical {
            true => ("scrollbar-y", "thumb-y"),
            false => ("scrollbar-x", "thumb-x"),
        };
        let track = node(part_id(id, name), Role::ScrollBar).absolute();
        let track = match vertical {
            true => track
                .top(px(INSET))
                .right(px(INSET / 2.))
                .w(px(size))
                .h(px(bar.track)),
            false => track
                .left(px(INSET))
                .bottom(px(INSET / 2.))
                .h(px(size))
                .w(px(bar.track)),
        };
        let track = range(
            orientation(track, vertical),
            bar.offset as f64,
            0.0..=bar.extra.max(0.) as f64,
            0.,
        )
        .opacity(snap.opacity)
        .on_mouse_down(MouseButton::Left, {
            let (scroll, state, corner) = (handle.clone(), state.clone(), bar.corner);
            move |event, window, cx| {
                cx.stop_propagation();
                let (bounds, max, now) = (scroll.bounds(), scroll.max_offset(), scroll.offset());
                let (view, extra, offset, origin, at) = match vertical {
                    true => (
                        bounds.size.height,
                        max.y,
                        -now.y,
                        bounds.top(),
                        event.position.y,
                    ),
                    false => (
                        bounds.size.width,
                        max.x,
                        -now.x,
                        bounds.left(),
                        event.position.x,
                    ),
                };
                let view = view.as_f32();
                let track = view - corner - INSET * 2.;
                let along = (at - origin).as_f32() - INSET;
                let jump = event.modifiers.alt;
                let Some(next) =
                    track_press(view, extra.as_f32(), offset.as_f32(), track, along, jump)
                else {
                    return;
                };
                let next = px(-next);
                scroll.set_offset(match vertical {
                    true => point(now.x, next),
                    false => point(next, now.y),
                });
                wake(&state, window, cx);
                window.refresh();
            }
        });
        let thumb = thumb(bar.view, bar.extra, bar.offset, bar.track).map(|(start, len)| {
            let ratio = drag_ratio(bar.view, bar.extra, bar.track);
            let scroll = handle.clone();
            let on_delta = Rc::new(
                move |delta: gpui::Point<Pixels>, window: &mut Window, _: &mut App| {
                    let max = scroll.max_offset();
                    let now = scroll.offset();
                    let next = match vertical {
                        true => point(now.x, (now.y - delta.y * ratio).clamp(-max.y, px(0.))),
                        false => point((now.x - delta.x * ratio).clamp(-max.x, px(0.)), now.y),
                    };
                    scroll.set_offset(next);
                    window.refresh();
                },
            );
            let el = node(part_id(id, thumb_name), Role::GenericContainer).absolute();
            let el = match vertical {
                true => el.left_0().right_0().top(px(start)).h(px(len)),
                false => el.top_0().bottom_0().left(px(start)).w(px(len)),
            };
            let el = scrub(el, session, on_delta);
            self.styling
                .part(ScrollAreaPart::Thumb, el, snap, themed_thumb, window, cx)
        });
        let track = track.children(thumb);
        self.styling.part(
            ScrollAreaPart::Scrollbar,
            track,
            snap,
            themed_scrollbar,
            window,
            cx,
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Modifiers, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, div,
    };

    use super::*;
    use crate::foundation::probe;
    use crate::test_support::{advance, harness, hover, mark, mount, redraw};

    fn rows(
        handle: &ScrollHandle,
        visibility: ScrollbarVisibility,
        count: usize,
    ) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
        let handle = handle.clone();
        move |_, _| {
            div().p(px(20.)).child(
                ScrollArea::new("area")
                    .handle(&handle)
                    .visibility(visibility)
                    .w(px(200.))
                    .h(px(100.))
                    .children(
                        (0..count).map(|ix| node(("row", ix), Role::ListItem).h(px(30.)).w_full()),
                    ),
            )
        }
    }

    fn wheel(cx: &mut VisualTestContext, dy: f32) {
        let at = mark("area").center();
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
            source: Default::default(),
        });
        cx.run_until_parked();
    }

    fn away(cx: &mut VisualTestContext) {
        cx.simulate_mouse_move(point(px(500.), px(500.)), None, Modifiers::none());
        cx.run_until_parked();
    }

    #[test]
    fn the_thumb_is_proportional_and_never_smaller_than_the_minimum() {
        assert_eq!(thumb(100., 500., 0., 96.), Some((0., 18.)));
        let (start, len) = thumb(100., 100., 50., 100.).unwrap();
        assert_eq!(len, 50.);
        assert_eq!(start, 25.);
        assert_eq!(thumb(100., 0., 0., 100.), None);
        assert_eq!(drag_ratio(100., 100., 100.), 2.);
    }

    #[gpui::test]
    fn an_overflowing_area_shows_a_scrollbar_thumb_sized_to_the_view(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let cx = harness(cx, rows(&handle, ScrollbarVisibility::Auto, 10));
        redraw(cx);
        assert_eq!(mark("area").label, "ScrollView");
        assert_eq!(mark("area-scrollbar-y").label, "ScrollBar");
        let thumb = mark("area-thumb-y").bounds.size.height;
        assert!((thumb.as_f32() - 96. / 3.).abs() < 0.5, "{thumb:?}");
        assert!(probe::find("area-scrollbar-x").is_none());
    }

    #[gpui::test]
    fn dragging_the_thumb_scrubs_the_content(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let cx = harness(cx, rows(&handle, ScrollbarVisibility::Always, 10));
        redraw(cx);
        let start = mark("area-thumb-y").center();
        let none = Modifiers::none();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        cx.run_until_parked();
        cx.simulate_mouse_move(start + point(px(0.), px(16.)), MouseButton::Left, none);
        cx.simulate_mouse_up(start + point(px(0.), px(16.)), MouseButton::Left, none);
        cx.run_until_parked();
        let ratio = drag_ratio(100., 200., 96.);
        assert!(
            (handle.offset().y.as_f32() + 16. * ratio).abs() < 0.5,
            "{:?}",
            handle.offset()
        );
        redraw(cx);
        assert!(mark("area-thumb-y").center().y > start.y);
    }

    #[gpui::test]
    fn scroll_mode_shows_on_wheel_then_hides_with_a_single_timer_and_goes_idle(
        cx: &mut TestAppContext,
    ) {
        let handle = ScrollHandle::new();
        let (view, cx) = mount(cx, rows(&handle, ScrollbarVisibility::Scroll, 10));
        redraw(cx);
        assert!(probe::find("area-thumb-y").is_none());
        wheel(cx, -30.);
        assert!(handle.offset().y < px(0.));
        assert!(probe::find("area-thumb-y").is_some());
        advance(cx, 300);
        wheel(cx, -30.);
        advance(cx, 500);
        assert!(
            probe::find("area-thumb-y").is_some(),
            "a second wheel restarted the delay"
        );
        advance(cx, 100);
        advance(cx, 200);
        assert!(probe::find("area-thumb-y").is_none());
        let before = cx.read(|cx| view.read(cx).renders().count());
        advance(cx, 60 * 60 * 1000);
        assert_eq!(cx.read(|cx| view.read(cx).renders().count()), before);
    }

    #[gpui::test]
    fn hover_mode_shows_while_hovered_and_lingers_briefly_after_leaving(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let cx = harness(cx, rows(&handle, ScrollbarVisibility::Hover, 10));
        redraw(cx);
        assert!(probe::find("area-thumb-y").is_none());
        hover(cx, "area");
        assert!(probe::find("area-thumb-y").is_some());
        away(cx);
        advance(cx, 300);
        assert!(probe::find("area-thumb-y").is_some());
        advance(cx, 600);
        assert!(probe::find("area-thumb-y").is_none());
    }

    #[gpui::test]
    fn a_short_list_shows_no_bar_unless_always_is_asked(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let cx = harness(cx, rows(&handle, ScrollbarVisibility::Auto, 2));
        redraw(cx);
        assert!(probe::find("area-scrollbar-y").is_none());
        wheel(cx, -30.);
        assert!(probe::find("area-scrollbar-y").is_none());
        assert_eq!(handle.offset().y, px(0.));
    }

    #[gpui::test]
    fn always_mode_keeps_the_track_even_without_overflow(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let cx = harness(cx, rows(&handle, ScrollbarVisibility::Always, 2));
        redraw(cx);
        assert!(probe::find("area-scrollbar-y").is_some());
        assert!(probe::find("area-thumb-y").is_none());
    }

    #[gpui::test]
    fn scroll_to_item_brings_a_row_into_view(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let cx = harness(cx, rows(&handle, ScrollbarVisibility::Auto, 10));
        redraw(cx);
        handle.scroll_to_item(8);
        redraw(cx);
        redraw(cx);
        assert!(handle.offset().y <= px(-170.), "{:?}", handle.offset());
        assert!(mark("area-thumb-y").bounds.origin.y > mark("area").bounds.origin.y + px(40.));
    }

    #[test]
    fn a_track_press_pages_toward_the_press_and_alt_jumps_there() {
        assert_eq!(track_press(100., 200., 0., 96., 90., false), Some(100.));
        assert_eq!(track_press(100., 200., 200., 96., 4., false), Some(100.));
        assert_eq!(
            track_press(100., 200., 0., 96., 10., false),
            None,
            "a press on the thumb"
        );
        assert_eq!(track_press(100., 200., 0., 96., 48., true), Some(100.));
        assert_eq!(track_press(100., 200., 150., 96., 95., false), Some(200.));
    }

    #[gpui::test]
    fn pressing_the_track_scrolls_toward_the_press_and_alt_press_centres_the_thumb(
        cx: &mut TestAppContext,
    ) {
        let handle = ScrollHandle::new();
        let cx = harness(cx, rows(&handle, ScrollbarVisibility::Auto, 10));
        redraw(cx);
        let track = mark("area-scrollbar-y").bounds;
        let below = point(track.center().x, track.bottom() - px(4.));
        cx.simulate_click(below, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(handle.offset().y, px(-100.));
        let above = point(track.center().x, track.top() + px(4.));
        cx.simulate_click(above, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(handle.offset().y, px(0.));
        cx.simulate_click(track.center(), Modifiers::alt());
        cx.run_until_parked();
        redraw(cx);
        let thumb = mark("area-thumb-y").bounds;
        assert!(
            (thumb.center().y - track.center().y).abs() < px(3.),
            "{thumb:?} vs {track:?}"
        );
    }
}
