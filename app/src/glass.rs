use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::{
    BorderStyle, Bounds, ContentMask, Hsla, IntoElement, Pixels, Point, Rgba, Size, Styled, Window,
    WindowId, canvas, fill, point, px, quad, size, transparent_black,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plate {
    pub bounds: Bounds<Pixels>,
    pub radius: f32,
    pub opacity: f32,
    pub light: bool,
}

pub type Tell = fn(&Window, Plate) -> bool;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Liquid {
    pub bounds: Bounds<Pixels>,
    pub clip: Bounds<Pixels>,
    pub radius: f32,
    pub opacity: f32,
    pub light: bool,
    pub tint: Rgba,
    pub cut: f32,
}

#[derive(Clone, Copy)]
pub struct LiquidHost {
    pub place: fn(&Window, &[Liquid]) -> bool,
    pub in_step: fn(&Window),
}

#[derive(PartialEq)]
struct Placed {
    plates: Vec<Liquid>,
    viewport: Size<Pixels>,
    scale: f32,
    full_screen: bool,
}

thread_local! {
    static LIQUID: Cell<Option<LiquidHost>> = const { Cell::new(None) };
    static LIQUID_SHOWN: Cell<bool> = const { Cell::new(true) };
    static PLAIN: Cell<bool> = const { Cell::new(false) };
    static DRAWN: RefCell<HashMap<WindowId, Vec<Liquid>>> = RefCell::default();
    static PLACED: RefCell<HashMap<WindowId, Placed>> = RefCell::default();
    static HOST: Cell<Option<Tell>> = const { Cell::new(None) };
    static SCALE: Cell<Option<(f32, Point<Pixels>)>> = const { Cell::new(None) };
    static TOLD: RefCell<HashMap<WindowId, Plate>> = RefCell::default();
}

pub fn set_host(tell: Tell) {
    HOST.set(Some(tell));
}

pub(crate) fn scaled<R>(factor: f32, origin: Point<Pixels>, paint: impl FnOnce() -> R) -> R {
    let was = SCALE.replace(Some((factor, origin)));
    let painted = paint();
    SCALE.set(was);
    painted
}

pub fn under(radius: f32, opacity: f32, light: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let Some(tell) = HOST.get() else {
                return;
            };
            let plate = match SCALE.get() {
                Some((factor, origin)) => Plate {
                    bounds: scaled_about(bounds, factor, origin),
                    radius: radius * factor,
                    opacity,
                    light,
                },
                None => Plate {
                    bounds,
                    radius,
                    opacity,
                    light,
                },
            };
            let window_id = window.window_handle().window_id();
            let moved = TOLD.with_borrow(|told| told.get(&window_id) != Some(&plate));
            if moved && tell(window, plate) {
                TOLD.with_borrow_mut(|told| told.insert(window_id, plate));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub fn set_liquid_host(host: LiquidHost) {
    LIQUID.set(Some(host));
}

pub fn set_liquid_shown(shown: bool) -> bool {
    LIQUID_SHOWN.replace(shown) != shown
}

pub fn liquid() -> bool {
    LIQUID.get().is_some() && LIQUID_SHOWN.get() && !PLAIN.get()
}

pub fn plain<R>(draw: impl FnOnce() -> R) -> R {
    let was = PLAIN.replace(true);
    let drawn = draw();
    PLAIN.set(was);
    drawn
}

pub fn forget(window_id: WindowId) {
    DRAWN.with_borrow_mut(|drawn| drawn.remove(&window_id));
    PLACED.with_borrow_mut(|placed| placed.remove(&window_id));
    TOLD.with_borrow_mut(|told| told.remove(&window_id));
}

pub fn liquid_under(
    radius: f32,
    opacity: f32,
    light: bool,
    tint: Rgba,
    cut: f32,
) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if !liquid() {
                return;
            }
            let opacity = opacity * window.element_opacity();
            let clip = window.content_mask().bounds;
            let (bounds, clip, radius) = match SCALE.get() {
                Some((factor, origin)) => (
                    scaled_about(bounds, factor, origin),
                    scaled_about(clip, factor, origin),
                    radius * factor,
                ),
                None => (bounds, clip, radius),
            };
            if opacity <= 0. || bounds.intersect(&clip).is_empty() {
                return;
            }
            let plate = Liquid {
                bounds,
                clip,
                radius,
                opacity,
                light,
                tint,
                cut,
            };
            let window_id = window.window_handle().window_id();
            DRAWN.with_borrow_mut(|drawn| drawn.entry(window_id).or_default().push(plate));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub fn holed(color: impl Into<Hsla>, corner: f32) -> impl IntoElement {
    let color = color.into();
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let window_id = window.window_handle().window_id();
            let plates = DRAWN.with_borrow(|drawn| drawn.get(&window_id).cloned());
            paint_holed(window, bounds, color, corner, &plates.unwrap_or_default());
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub fn placed() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, _| {
            let Some(host) = LIQUID.get() else {
                return;
            };
            let window_id = window.window_handle().window_id();
            let placed = Placed {
                plates: DRAWN.with_borrow_mut(|drawn| drawn.remove(&window_id).unwrap_or_default()),
                viewport: window.viewport_size(),
                scale: window.scale_factor(),
                full_screen: window.is_fullscreen(),
            };
            let moved = PLACED.with_borrow(|was| match was.get(&window_id) {
                Some(was) => *was != placed,
                None => !placed.plates.is_empty(),
            });
            if !moved {
                return;
            }
            (host.in_step)(window);
            if (host.place)(window, &placed.plates) {
                log!("browser: glass placed in step, {}", placed.plates.len());
                PLACED.with_borrow_mut(|was| match placed.plates.is_empty() {
                    true => was.remove(&window_id),
                    false => was.insert(window_id, placed),
                });
            } else {
                log!("browser: glass not placed, the window isn't ready");
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_0()
}

pub fn flat(plates: &[Liquid]) -> Vec<f64> {
    let edges = |bounds: Bounds<Pixels>| {
        [
            bounds.origin.x,
            bounds.origin.y,
            bounds.size.width,
            bounds.size.height,
        ]
        .map(f32::from)
    };
    (plates.iter())
        .flat_map(|plate| {
            let [left, top, width, height] = edges(plate.bounds);
            let [clip_left, clip_top, clip_width, clip_height] = edges(plate.clip);
            let Rgba { r, g, b, a } = plate.tint;
            [
                left,
                top,
                width,
                height,
                plate.radius,
                plate.opacity,
                f32::from(u8::from(plate.light)),
                clip_left,
                clip_top,
                clip_width,
                clip_height,
                r,
                g,
                b,
                a,
                plate.cut,
            ]
        })
        .map(f64::from)
        .collect()
}

fn paint_holed(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    color: Hsla,
    corner: f32,
    plates: &[Liquid],
) {
    let whole = fill(bounds, color).corner_radii(px(corner));
    let scale = window.scale_factor();
    let cuts: Vec<_> = plates
        .iter()
        .map(|plate| {
            let seen = plate.bounds.intersect(&plate.clip).intersect(&bounds);
            (plate, whole_pixels(seen, scale).intersect(&bounds))
        })
        .filter(|(_, cut)| !cut.is_empty())
        .collect();
    if cuts.is_empty() {
        return window.paint_quad(whole);
    }
    let holes: Vec<_> = cuts.iter().map(|&(_, cut)| cut).collect();
    for around in around(bounds, &holes) {
        let mask = ContentMask { bounds: around };
        window.with_content_mask(Some(mask), |window| window.paint_quad(whole.clone()));
    }
    for (plate, cut) in cuts {
        let reach = px(plate.radius.max(1.));
        let ring = Bounds::new(
            plate.bounds.origin - point(reach, reach),
            plate.bounds.size + size(reach * 2., reach * 2.),
        );
        let mask = ContentMask { bounds: cut };
        window.with_content_mask(Some(mask), |window| {
            window.paint_quad(quad(
                ring,
                px(plate.radius) + reach,
                transparent_black(),
                reach,
                color,
                BorderStyle::Solid,
            ));
            let under = color.opacity(1. - plate.opacity);
            window.paint_quad(fill(plate.bounds, under).corner_radii(px(plate.radius)));
        });
    }
}

fn whole_pixels(bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
    let snap = |edge: Pixels, round: fn(f32) -> f32| px(round(f32::from(edge) * scale) / scale);
    Bounds::from_corners(
        point(
            snap(bounds.left(), f32::floor),
            snap(bounds.top(), f32::floor),
        ),
        point(
            snap(bounds.right(), f32::ceil),
            snap(bounds.bottom(), f32::ceil),
        ),
    )
}

pub(crate) fn around(whole: Bounds<Pixels>, holes: &[Bounds<Pixels>]) -> Vec<Bounds<Pixels>> {
    let mut edges = vec![whole.top(), whole.bottom()];
    edges.extend(holes.iter().flat_map(|hole| [hole.top(), hole.bottom()]));
    edges.sort_by(|a, b| f32::from(*a).total_cmp(&f32::from(*b)));
    edges.dedup();
    let mut rects = Vec::new();
    for band in edges.windows(2) {
        let (top, bottom) = (band[0], band[1]);
        let mut spans: Vec<_> = (holes.iter())
            .filter(|hole| hole.top() < bottom && hole.bottom() > top)
            .map(|hole| (hole.left(), hole.right()))
            .collect();
        spans.sort_by(|a, b| f32::from(a.0).total_cmp(&f32::from(b.0)));
        let mut left = whole.left();
        for (from, to) in spans.into_iter().chain([(whole.right(), whole.right())]) {
            if from > left {
                rects.push(Bounds::from_corners(point(left, top), point(from, bottom)));
            }
            left = left.max(to);
        }
    }
    rects
}

fn scaled_about(bounds: Bounds<Pixels>, factor: f32, origin: Point<Pixels>) -> Bounds<Pixels> {
    let at = |edge: Pixels, about: Pixels| about + (edge - about) * factor;
    Bounds::new(
        point(at(bounds.origin.x, origin.x), at(bounds.origin.y, origin.y)),
        size(bounds.size.width * factor, bounds.size.height * factor),
    )
}

#[cfg(test)]
pub(crate) fn drawn_in(window_id: WindowId) -> usize {
    DRAWN.with_borrow(|drawn| drawn.get(&window_id).map_or(0, Vec::len))
}

#[cfg(test)]
pub(crate) struct Unset;

#[cfg(test)]
impl Drop for Unset {
    fn drop(&mut self) {
        HOST.set(None);
        LIQUID.set(None);
        LIQUID_SHOWN.set(true);
        PLAIN.set(false);
        DRAWN.take();
        PLACED.take();
        TOLD.take();
    }
}

#[cfg(test)]
mod tests;
