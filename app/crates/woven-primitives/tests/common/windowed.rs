use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, AnyWindowHandle, App, Bounds, Context, Entity, IntoElement, ParentElement, Pixels,
    Point, Render, Styled, TestAppContext, VisualTestContext, Window, canvas, div, point, px,
};
use woven_primitives::foundation::dismiss::LayerBounds;
use woven_primitives::foundation::overlay::{
    OverlayContent, OverlayCx, OverlayFrame, OverlayHost, OverlaySpec, OverlaySurface,
};
use woven_primitives::foundation::probe;
use woven_primitives::foundation::window_ui::WindowUi;

use super::{Log, activate, harness, window_id};

pub fn offset() -> Point<Pixels> {
    point(px(300.), px(200.))
}

pub fn inset() -> Point<Pixels> {
    point(px(20.), px(20.))
}

struct Drawn {
    content: OverlayContent,
    ocx: OverlayCx,
    bounds: LayerBounds,
}

type Shown = Rc<RefCell<Option<Drawn>>>;

pub struct SurfaceView {
    shown: Shown,
}

impl Render for SurfaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let drawn = (self.shown.borrow().as_ref()).map(|drawn| {
            (
                drawn.content.clone(),
                drawn.ocx.clone(),
                drawn.bounds.clone(),
            )
        });
        let body = drawn.map(|(content, ocx, bounds)| {
            let tracker = canvas(
                move |b, _, _| bounds.set(Some(Bounds::new(b.origin + offset(), b.size))),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            div()
                .absolute()
                .left(inset().x)
                .top(inset().y)
                .child(content(&ocx, window, cx))
                .child(tracker)
        });
        div().size_full().children(probe::frame()).children(body)
    }
}

struct WindowedHost {
    window: AnyWindowHandle,
    view: Entity<SurfaceView>,
    shown: Shown,
    events: Log<&'static str>,
}

struct WindowedSurface {
    window: AnyWindowHandle,
    view: Entity<SurfaceView>,
    shown: Shown,
    events: Log<&'static str>,
}

impl OverlayHost for WindowedHost {
    fn open(&self, _: &OverlaySpec, _: &mut Window, _: &mut App) -> Box<dyn OverlaySurface> {
        self.events.push("open");
        Box::new(WindowedSurface {
            window: self.window,
            view: self.view.clone(),
            shown: self.shown.clone(),
            events: self.events.clone(),
        })
    }
}

impl OverlaySurface for WindowedSurface {
    fn frame(
        &mut self,
        frame: OverlayFrame<'_>,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        self.events.push("frame");
        self.shown.replace(Some(Drawn {
            content: frame.content.clone(),
            ocx: frame.overlay_cx(),
            bounds: frame.bounds.clone(),
        }));
        self.view.update(cx, |_, cx| cx.notify());
        None
    }

    fn close(self: Box<Self>, _: &mut Window, cx: &mut App) {
        self.events.push("close");
        self.shown.replace(None);
        self.view.update(cx, |_, cx| cx.notify());
    }

    fn window(&self) -> Option<AnyWindowHandle> {
        Some(self.window)
    }

    fn offset(&self) -> Point<Pixels> {
        offset()
    }
}

pub struct Windowed {
    pub owner: VisualTestContext,
    pub child: VisualTestContext,
    pub events: Log<&'static str>,
    pub ui: Entity<WindowUi>,
}

pub fn windowed<E: IntoElement>(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> Windowed {
    let mut owner = harness(cx, render).clone();
    let shown: Shown = Rc::default();
    let seen = shown.clone();
    let (view, child) = cx.add_window_view(move |_, _| SurfaceView { shown: seen });
    let mut child = child.clone();
    let handle = child.update(|window, _| window.window_handle());
    let child_id = window_id(&mut child);
    let ui = owner.update(|window, cx| WindowUi::of(window, cx));
    owner.update(|_, cx| WindowUi::adopt(child_id, &ui, cx));
    let events = Log::default();
    let host = Rc::new(WindowedHost {
        window: handle,
        view,
        shown,
        events: events.clone(),
    });
    owner.update(|_, cx| ui.update(cx, |ui, _| ui.set_host(host)));
    activate(&mut owner);
    Windowed {
        owner,
        child,
        events,
        ui,
    }
}
