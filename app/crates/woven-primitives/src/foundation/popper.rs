use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Div, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Point, Position, Size,
    Stateful, Style, Styled, Window, canvas, div, point, px, size,
};

use crate::foundation::bind::keyed;
use crate::foundation::dismiss::LayerBounds;
use crate::foundation::overlay::AnchorSource;
use crate::foundation::placement::{Collision, PlaceInput, Placed, Placement, Side, place};

#[derive(Clone, Default)]
pub struct AnchorHandle(Rc<Cell<Option<Bounds<Pixels>>>>);

impl AnchorHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn keyed(id: &ElementId, slot: &'static str, window: &mut Window, cx: &mut App) -> Self {
        keyed(id, slot, window, cx, |_, _| Self::new())
            .read(cx)
            .clone()
    }

    pub fn track(&self) -> impl IntoElement + 'static {
        let cell = self.0.clone();
        canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.0.get()
    }

    pub fn set(&self, bounds: Option<Bounds<Pixels>>) {
        self.0.set(bounds);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PopperOptions {
    pub placement: Placement,
    pub side_offset: Pixels,
    pub align_offset: Pixels,
    pub collision: Collision,
    pub slide: Pixels,
}

impl Default for PopperOptions {
    fn default() -> Self {
        Self {
            placement: Placement::BOTTOM_START,
            side_offset: px(4.),
            align_offset: px(0.),
            collision: Collision::default(),
            slide: px(8.),
        }
    }
}

pub type ArrowFn = Box<dyn FnOnce(&Placed) -> AnyElement>;

pub struct Popper {
    anchor: AnchorSource,
    surface: Option<Stateful<Div>>,
    options: PopperOptions,
    progress: f32,
    placed: Option<Rc<Cell<Option<Placed>>>>,
    bounds: Option<LayerBounds>,
    arrow: Option<ArrowFn>,
    arrow_size: Pixels,
}

pub fn popper(anchor: AnchorSource, surface: Stateful<Div>) -> Popper {
    Popper {
        anchor,
        surface: Some(surface),
        options: PopperOptions::default(),
        progress: 1.,
        placed: None,
        bounds: None,
        arrow: None,
        arrow_size: px(12.),
    }
}

impl Popper {
    pub fn options(mut self, o: PopperOptions) -> Self {
        self.options = o;
        self
    }

    pub fn progress(mut self, t: f32) -> Self {
        self.progress = t;
        self
    }

    pub fn placed(mut self, out: Rc<Cell<Option<Placed>>>) -> Self {
        self.placed = Some(out);
        self
    }

    pub fn bounds(mut self, out: LayerBounds) -> Self {
        self.bounds = Some(out);
        self
    }

    pub fn arrow(mut self, f: impl FnOnce(&Placed) -> AnyElement + 'static) -> Self {
        self.arrow = Some(Box::new(f));
        self
    }

    pub fn arrow_size(mut self, cross: Pixels) -> Self {
        self.arrow_size = cross;
        self
    }

    pub fn into_any(self) -> AnyElement {
        self.into_any_element()
    }
}

pub fn viewport_anchor(
    viewport: Bounds<Pixels>,
    options: &PopperOptions,
) -> (Bounds<Pixels>, Placement) {
    let pad = &options.collision.padding;
    let inner = Bounds::from_corners(
        point(viewport.left() + pad.left, viewport.top() + pad.top),
        point(viewport.right() - pad.right, viewport.bottom() - pad.bottom),
    );
    let edge = match options.placement.side {
        Side::Top => Bounds::new(inner.origin, size(inner.size.width, px(0.))),
        Side::Bottom => Bounds::new(
            point(inner.left(), inner.bottom()),
            size(inner.size.width, px(0.)),
        ),
        Side::Left => Bounds::new(inner.origin, size(px(0.), inner.size.height)),
        Side::Right => Bounds::new(
            point(inner.right(), inner.top()),
            size(px(0.), inner.size.height),
        ),
    };
    let placement = Placement::new(options.placement.side.opposite(), options.placement.align);
    (edge, placement)
}

pub fn slide_offset(side: Side, distance: Pixels) -> Point<Pixels> {
    match side {
        Side::Top => point(px(0.), distance),
        Side::Bottom => point(px(0.), -distance),
        Side::Left => point(distance, px(0.)),
        Side::Right => point(-distance, px(0.)),
    }
}

fn arrow_origin(placed: &Placed, arrow: Size<Pixels>) -> Point<Pixels> {
    let b = placed.bounds;
    let along = placed.arrow_offset.unwrap_or_default();
    match placed.placement.side {
        Side::Bottom => point(b.left() + along, b.top() - arrow.height),
        Side::Top => point(b.left() + along, b.bottom()),
        Side::Right => point(b.left() - arrow.width, b.top() + along),
        Side::Left => point(b.right(), b.top() + along),
    }
}

fn rounded(at: Point<Pixels>) -> Point<Pixels> {
    point(at.x.round(), at.y.round())
}

const MAX_CONTENT: Size<AvailableSpace> = Size {
    width: AvailableSpace::MaxContent,
    height: AvailableSpace::MaxContent,
};

pub struct PopperPaint {
    surface: Option<AnyElement>,
    arrow: Option<AnyElement>,
}

impl Element for Popper {
    type RequestLayoutState = ();
    type PrepaintState = PopperPaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PopperPaint {
        let progress = self.progress.clamp(0., 1.);
        let Some(surface) = self.surface.take() else {
            return PopperPaint {
                surface: None,
                arrow: None,
            };
        };
        let mut surface = surface.opacity(progress).into_any_element();
        let viewport = Bounds::new(Point::default(), window.viewport_size());
        let (anchor, placement) = match &self.anchor {
            AnchorSource::Element(handle) => match handle.bounds() {
                Some(bounds) => (bounds, self.options.placement),
                None => viewport_anchor(viewport, &self.options),
            },
            AnchorSource::Point(at) => (Bounds::new(*at, Size::default()), self.options.placement),
            AnchorSource::Viewport => viewport_anchor(viewport, &self.options),
        };
        let measured = surface.layout_as_root(MAX_CONTENT, window, cx);
        let placed = place(&PlaceInput {
            anchor,
            floating: measured,
            boundary: viewport,
            placement,
            side_offset: self.options.side_offset,
            align_offset: self.options.align_offset,
            collision: self.options.collision.clone(),
            rtl: false,
            arrow: self.arrow.is_some().then_some(self.arrow_size),
        });
        let fitted = placed.bounds.size;
        if fitted.width < measured.width || fitted.height < measured.height {
            surface.layout_as_root(
                Size {
                    width: AvailableSpace::Definite(fitted.width),
                    height: AvailableSpace::Definite(fitted.height),
                },
                window,
                cx,
            );
        }
        let shift = slide_offset(placed.placement.side, self.options.slide * (1. - progress));
        surface.prepaint_at(rounded(placed.bounds.origin + shift), window, cx);
        if let Some(out) = &self.placed {
            out.set(Some(placed));
        }
        if let Some(out) = &self.bounds {
            out.set(Some(placed.bounds));
        }
        let arrow = self.arrow.take().map(|arrow| {
            let mut arrow = div()
                .opacity(progress)
                .child(arrow(&placed))
                .into_any_element();
            let measured = arrow.layout_as_root(MAX_CONTENT, window, cx);
            arrow.prepaint_at(rounded(arrow_origin(&placed, measured) + shift), window, cx);
            arrow
        });
        PopperPaint {
            surface: Some(surface),
            arrow,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        prepaint: &mut PopperPaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(surface) = prepaint.surface.as_mut() {
            surface.paint(window, cx);
        }
        if let Some(arrow) = prepaint.arrow.as_mut() {
            arrow.paint(window, cx);
        }
    }
}

impl IntoElement for Popper {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Edges, InteractiveElement, ParentElement, Role, TestAppContext, deferred};

    use super::*;
    use crate::foundation::a11y::node;
    use crate::foundation::placement::Align;
    use crate::test_support::{harness, mark};

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[gpui::test]
    fn popper_flips_and_clamps_against_a_small_viewport(cx: &mut TestAppContext) {
        let anchor = AnchorHandle::new();
        let placed: Rc<Cell<Option<Placed>>> = Rc::default();
        let bounds = LayerBounds::default();
        let (a, p, b) = (anchor.clone(), placed.clone(), bounds.clone());
        let cx = harness(cx, move |_, _| {
            div()
                .size_full()
                .child(
                    div()
                        .absolute()
                        .left(px(10.))
                        .top(px(120.))
                        .size(px(20.))
                        .child(a.track()),
                )
                .child(deferred(
                    popper(
                        AnchorSource::Element(a.clone()),
                        div()
                            .id("float")
                            .child(node("wide", Role::Group).w(px(300.)).h(px(60.))),
                    )
                    .placed(p.clone())
                    .bounds(b.clone()),
                ))
        });
        cx.simulate_resize(size(px(200.), px(150.)));
        cx.run_until_parked();
        let placed = placed.get().expect("placed in the first frame");
        assert_eq!(placed.placement, Placement::TOP_START);
        assert_eq!(placed.bounds.size.width, px(184.));
        assert_eq!(placed.bounds.origin.x, px(8.));
        assert_eq!(placed.bounds.bottom(), px(116.));
        assert_eq!(bounds.get(), Some(placed.bounds));
        assert_eq!(mark("wide").bounds.origin, placed.bounds.origin);
    }

    #[gpui::test]
    fn the_surface_slides_in_from_the_anchor_and_fades(cx: &mut TestAppContext) {
        let placed: Rc<Cell<Option<Placed>>> = Rc::default();
        let p = placed.clone();
        let cx = harness(cx, move |_, _| {
            deferred(
                popper(
                    AnchorSource::Point(point(px(100.), px(100.))),
                    div()
                        .id("float")
                        .child(node("body", Role::Group).size(px(40.))),
                )
                .progress(0.5)
                .placed(p.clone()),
            )
        });
        cx.run_until_parked();
        let placed = placed.get().unwrap();
        assert_eq!(placed.bounds.origin, point(px(100.), px(104.)));
        assert_eq!(mark("body").bounds.origin, point(px(100.), px(100.)));
    }

    #[gpui::test]
    fn an_arrow_sits_on_the_edge_facing_the_anchor(cx: &mut TestAppContext) {
        let cx = harness(cx, move |_, _| {
            deferred(
                popper(
                    AnchorSource::Point(point(px(100.), px(100.))),
                    div()
                        .id("float")
                        .child(node("body", Role::Group).size(px(80.))),
                )
                .options(PopperOptions {
                    placement: Placement::BOTTOM,
                    ..PopperOptions::default()
                })
                .arrow_size(px(10.))
                .arrow(|_| node("arrow", Role::Group).size(px(10.)).into_any_element()),
            )
        });
        cx.run_until_parked();
        let body = mark("body").bounds;
        let arrow = mark("arrow").bounds;
        assert_eq!(arrow.bottom(), body.top());
        assert_eq!(arrow.center().x, px(100.));
    }

    #[test]
    fn a_viewport_anchor_places_inside_the_padded_viewport() {
        let viewport = rect(0., 0., 400., 300.);
        let options = PopperOptions {
            placement: Placement::new(Side::Bottom, Align::End),
            side_offset: px(0.),
            collision: Collision {
                padding: Edges::all(px(10.)),
                ..Collision::default()
            },
            ..PopperOptions::default()
        };
        let (anchor, placement) = viewport_anchor(viewport, &options);
        let placed = place(&PlaceInput {
            placement,
            collision: options.collision.clone(),
            ..PlaceInput::new(anchor, size(px(100.), px(40.)), viewport)
        });
        assert_eq!(placed.bounds, rect(290., 250., 100., 40.));
    }

    #[test]
    fn the_slide_always_points_back_at_the_anchor() {
        let d = px(8.);
        assert_eq!(slide_offset(Side::Bottom, d), point(px(0.), -d));
        assert_eq!(slide_offset(Side::Top, d), point(px(0.), d));
        assert_eq!(slide_offset(Side::Right, d), point(-d, px(0.)));
        assert_eq!(slide_offset(Side::Left, d), point(d, px(0.)));
    }
}
