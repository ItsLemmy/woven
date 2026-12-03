use std::cell::RefCell;

use gpui::{Context, Render, Rgba, TestAppContext, div, prelude::*, px};

use super::*;
use crate::shell::scaled::scaled_from_top;

thread_local! {
    static PLATES: RefCell<Vec<Plate>> = RefCell::default();
}

fn record(_: &Window, plate: Plate) -> bool {
    PLATES.with_borrow_mut(|plates| plates.push(plate));
    true
}

struct Plated {
    factor: f32,
    opacity: f32,
}

impl Render for Plated {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(scaled_from_top(
            div()
                .absolute()
                .left(px(10.))
                .top(px(20.))
                .w(px(100.))
                .h(px(40.))
                .child(under(12., self.opacity, true)),
            self.factor,
        ))
    }
}

fn plate(left: f32, top: f32, width: f32, height: f32, radius: f32, opacity: f32) -> Plate {
    Plate {
        bounds: Bounds::new(point(px(left), px(top)), size(px(width), px(height))),
        radius,
        opacity,
        light: true,
    }
}

#[gpui::test]
fn the_glass_is_the_plate_as_drawn_scaled_and_faded_with_it(cx: &mut TestAppContext) {
    let _unset = Unset;
    set_host(record);
    let (view, cx) = cx.add_window_view(|_, _| Plated {
        factor: 0.5,
        opacity: 0.25,
    });
    cx.run_until_parked();
    assert_eq!(
        PLATES.take(),
        [plate(35., 20., 50., 20., 6., 0.25)],
        "the glass wasn't the plate as it's drawn growing in"
    );
    view.update(cx, |plated, cx| {
        (plated.factor, plated.opacity) = (1., 1.);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(PLATES.take(), [plate(10., 20., 100., 40., 12., 1.)]);
}

#[gpui::test]
fn a_frame_that_moves_nothing_tells_the_host_nothing(cx: &mut TestAppContext) {
    let _unset = Unset;
    set_host(record);
    let (view, cx) = cx.add_window_view(|_, _| Plated {
        factor: 1.,
        opacity: 1.,
    });
    cx.run_until_parked();
    assert_eq!(PLATES.take().len(), 1);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(PLATES.take(), [], "a frame at rest told the host again");
}

#[gpui::test]
fn without_a_host_nothing_is_told(cx: &mut TestAppContext) {
    let _unset = Unset;
    HOST.set(None);
    let (_, cx) = cx.add_window_view(|_, _| Plated {
        factor: 1.,
        opacity: 1.,
    });
    cx.run_until_parked();
    assert_eq!(PLATES.take(), []);
}

thread_local! {
    static READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn record_when_ready(window: &Window, plate: Plate) -> bool {
    record(window, plate);
    READY.get()
}

#[gpui::test]
fn a_plate_the_host_couldnt_take_is_told_again(cx: &mut TestAppContext) {
    let _unset = Unset;
    set_host(record_when_ready);
    let (view, cx) = cx.add_window_view(|_, _| Plated {
        factor: 1.,
        opacity: 1.,
    });
    cx.run_until_parked();
    let standing = plate(10., 20., 100., 40., 12., 1.);
    assert_eq!(PLATES.take(), [standing]);
    READY.set(true);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(PLATES.take(), [standing], "the plate wasn't told again");
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(PLATES.take(), [], "a frame at rest told the host again");
}

thread_local! {
    static PLACES: RefCell<Vec<Vec<Liquid>>> = RefCell::default();
    static STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static WINDOW_READY: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

#[must_use]
fn liquid_host() -> Unset {
    PLACES.take();
    STEPS.take();
    WINDOW_READY.set(true);
    set_liquid_host(LiquidHost {
        place: |_, plates| {
            PLACES.with_borrow_mut(|places| places.push(plates.to_vec()));
            WINDOW_READY.get()
        },
        in_step: |_| STEPS.set(STEPS.get() + 1),
    });
    Unset
}

const TINT: Rgba = Rgba {
    r: 1.,
    g: 1.,
    b: 1.,
    a: 0.5,
};

struct Listed {
    shown: bool,
    top: f32,
    opacity: f32,
}

impl Render for Listed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = div()
            .absolute()
            .left(px(10.))
            .top(px(self.top))
            .w(px(100.))
            .h(px(40.))
            .child(liquid_under(12., 0.5, true, TINT, 0.6));
        div()
            .size_full()
            .child(
                div()
                    .absolute()
                    .top(px(50.))
                    .w(px(200.))
                    .h(px(100.))
                    .overflow_hidden()
                    .opacity(self.opacity)
                    .children(self.shown.then_some(row)),
            )
            .child(placed())
    }
}

fn listed(top: f32) -> Liquid {
    Liquid {
        bounds: Bounds::new(point(px(10.), px(50. + top)), size(px(100.), px(40.))),
        clip: Bounds::new(point(px(0.), px(50.)), size(px(200.), px(100.))),
        radius: 12.,
        opacity: 0.25,
        light: true,
        tint: TINT,
        cut: 0.6,
    }
}

#[gpui::test]
fn the_glass_is_placed_where_the_plate_is_drawn_clipped_and_faded_with_its_list(
    cx: &mut TestAppContext,
) {
    let _unset = liquid_host();
    let (view, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 0.5,
    });
    cx.run_until_parked();
    assert_eq!(PLACES.take(), [vec![listed(20.)]]);
    assert_eq!(STEPS.take(), 1, "the glass moved out of step with GPUI");
    view.update(cx, |listed, cx| {
        listed.top = 30.;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(PLACES.take(), [vec![listed(30.)]]);
    assert_eq!(STEPS.take(), 1, "the glass moved out of step with GPUI");
}

#[gpui::test]
fn a_frame_that_moves_no_glass_places_nothing_and_presents_as_before(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    let (view, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 1.,
    });
    cx.run_until_parked();
    assert_eq!(PLACES.take().len(), 1);
    assert_eq!(STEPS.take(), 1);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(PLACES.take(), Vec::<Vec<Liquid>>::new());
    assert_eq!(STEPS.take(), 0, "a frame at rest presented in step");
}

#[gpui::test]
fn going_in_or_out_of_full_screen_places_the_glass_again(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    let (view, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 1.,
    });
    cx.run_until_parked();
    PLACES.take();
    STEPS.take();
    for _ in 0..2 {
        view.update_in(cx, |_, window, cx| {
            window.toggle_fullscreen();
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(
            PLACES.take(),
            [vec![Liquid {
                opacity: 0.5,
                ..listed(20.)
            }]],
            "the glass kept the cut of the other screen state"
        );
        assert_eq!(STEPS.take(), 1);
    }
}

#[gpui::test]
fn the_plate_leaving_takes_its_glass_away(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    let (view, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 1.,
    });
    cx.run_until_parked();
    PLACES.take();
    view.update(cx, |listed, cx| {
        listed.shown = false;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(
        PLACES.take(),
        [vec![]],
        "the glass stayed after its plate left"
    );
}

#[gpui::test]
fn a_plate_scrolled_out_of_its_list_has_no_glass(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    let (view, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 1.,
    });
    cx.run_until_parked();
    PLACES.take();
    view.update(cx, |listed, cx| {
        listed.top = 120.;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(PLACES.take(), [vec![]]);
}

#[gpui::test]
fn a_faded_out_list_has_no_glass(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    let (_, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 0.,
    });
    cx.run_until_parked();
    assert_eq!(PLACES.take(), Vec::<Vec<Liquid>>::new());
    assert_eq!(STEPS.take(), 0);
}

#[gpui::test]
fn where_the_system_has_no_glass_the_plate_tells_no_one(cx: &mut TestAppContext) {
    let _unset = Unset;
    LIQUID.set(None);
    PLACES.take();
    assert!(!liquid());
    let (_, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 1.,
    });
    cx.run_until_parked();
    assert_eq!(PLACES.take(), Vec::<Vec<Liquid>>::new());
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(left), px(top)), size(px(width), px(height)))
}

fn area(rects: &[Bounds<Pixels>]) -> f32 {
    rects
        .iter()
        .map(|rect| f32::from(rect.size.width) * f32::from(rect.size.height))
        .sum()
}

#[test]
fn the_tint_covers_the_window_around_the_plates_and_never_under_them() {
    let window = rect(0., 0., 300., 600.);
    assert_eq!(around(window, &[]), [window]);
    let holes = [rect(10., 100., 200., 34.), rect(160., 300., 100., 34.)];
    let tinted = around(window, &holes);
    assert_eq!(area(&tinted), area(&[window]) - area(&holes));
    for (index, rect) in tinted.iter().enumerate() {
        assert_eq!(rect.intersect(&window), *rect);
        assert!(holes.iter().all(|hole| rect.intersect(hole).is_empty()));
        let others = tinted.iter().skip(index + 1);
        assert!(
            others
                .into_iter()
                .all(|other| rect.intersect(other).is_empty())
        );
    }
}

#[gpui::test]
fn a_window_not_ready_for_the_glass_is_placed_again(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    WINDOW_READY.set(false);
    let (view, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 1.,
    });
    cx.run_until_parked();
    assert_eq!(PLACES.take().len(), 1);
    WINDOW_READY.set(true);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(
        PLACES.take().len(),
        1,
        "the glass wasn't placed again once the window was ready"
    );
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(PLACES.take(), Vec::<Vec<Liquid>>::new());
}

struct ScaledPlate {
    factor: f32,
    opacity: f32,
}

impl Render for ScaledPlate {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let plate = div()
            .absolute()
            .left(px(10.))
            .top(px(20.))
            .w(px(100.))
            .h(px(40.))
            .opacity(self.opacity)
            .child(liquid_under(12., 1., true, TINT, 0.6));
        div()
            .size_full()
            .child(scaled_from_top(plate, self.factor))
            .child(placed())
    }
}

#[gpui::test]
fn the_glass_is_the_plate_as_drawn_scaled_and_faded_with_it_by_its_list(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    let (view, cx) = cx.add_window_view(|_, _| ScaledPlate {
        factor: 0.5,
        opacity: 0.25,
    });
    cx.run_until_parked();
    let placed = PLACES.take();
    let [plates] = placed.as_slice() else {
        panic!("one placing, not {placed:?}");
    };
    let [growing] = plates.as_slice() else {
        panic!("one plate, not {plates:?}");
    };
    assert_eq!(
        (growing.bounds, growing.radius, growing.opacity),
        (rect(35., 20., 50., 20.), 6., 0.25),
        "the glass wasn't the plate as it's drawn growing in"
    );
    assert_eq!(growing.bounds.intersect(&growing.clip), growing.bounds);
    view.update(cx, |plate, cx| {
        (plate.factor, plate.opacity) = (1., 1.);
        cx.notify();
    });
    cx.run_until_parked();
    let placed = PLACES.take();
    assert_eq!(
        placed
            .iter()
            .flatten()
            .map(|plate| (plate.bounds, plate.radius, plate.opacity))
            .collect::<Vec<_>>(),
        [(rect(10., 20., 100., 40.), 12., 1.)]
    );
}

#[gpui::test]
fn turning_the_glass_off_takes_it_away_and_on_brings_it_back(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    let (view, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 1.,
    });
    cx.run_until_parked();
    assert_eq!(PLACES.take().len(), 1);
    assert!(set_liquid_shown(false));
    assert!(!liquid(), "the plate kept the glass the system turned off");
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(
        PLACES.take(),
        [vec![]],
        "the glass stayed after it was turned off"
    );
    assert!(!set_liquid_shown(false));
    assert!(set_liquid_shown(true));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(PLACES.take().len(), 1, "the glass didn't come back");
}

#[gpui::test]
fn a_plain_surface_has_no_glass(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    assert!(liquid());
    assert!(!plain(liquid));
    assert!(liquid());
    let _ = cx;
}

#[gpui::test]
fn a_forgotten_window_is_placed_afresh(cx: &mut TestAppContext) {
    let _unset = liquid_host();
    let (view, cx) = cx.add_window_view(|_, _| Listed {
        shown: true,
        top: 20.,
        opacity: 1.,
    });
    cx.run_until_parked();
    PLACES.take();
    let window_id = cx.update(|window, _| window.window_handle().window_id());
    forget(window_id);
    assert!(PLACED.with_borrow(|placed| placed.is_empty()));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(PLACES.take().len(), 1);
}
