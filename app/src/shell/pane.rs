use gpui::{
    BoxShadow, Div, Hsla, Rgba, Styled, div, linear_color_stop, linear_gradient, prelude::*, px,
};

use crate::palette::{Palette, Tone};
use crate::tokens::selected::hairline::WIDTH as HAIRLINE;
use crate::tokens::selected::pane::{GLOW_DARK, GLOW_LIGHT, GLOW_REACH, HOVERED};
use crate::tokens::selected::rim::WIDTH as RIM;

#[cfg(test)]
thread_local! {
    pub(super) static PANES: std::cell::RefCell<Vec<Drawn>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drawn {
    pub look: Pane,
    pub shape: gpui::Bounds<gpui::Pixels>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pane {
    pub tone: Tone,
    pub fill: [Rgba; 2],
    pub glow: Option<([f32; 3], f32)>,
    pub tint: Option<Rgba>,
    pub hovered: f32,
}

pub(super) fn pane(look: Pane, corner: f32, opacity: f32) -> Div {
    let step = HOVERED * look.hovered;
    let [top, bottom] = look.fill.map(|stop| Hsla::from(stop).opacity(opacity));
    let base = div().absolute().inset_0().rounded(px(corner));
    let base = match crate::glass::route() {
        crate::glass::Route::Shader => base
            .bg(liquid(look.tone, look.hovered, opacity))
            .child(hairline(look.tone, corner, opacity)),
        crate::glass::Route::Native => base.child(crate::glass::liquid_under(
            corner,
            opacity,
            look.tone == Tone::Light,
        )),
        crate::glass::Route::Plate => base
            .bg(linear_gradient(
                180.,
                linear_color_stop(top, 0.),
                linear_color_stop(bottom, 1.),
            ))
            .child(hairline(look.tone, corner, opacity)),
    };
    let glow_at = match look.tone {
        Tone::Dark => GLOW_DARK,
        Tone::Light => GLOW_LIGHT,
    };
    #[cfg(test)]
    let base = base.child(
        gpui::canvas(
            move |shape, _, _| PANES.with_borrow_mut(|panes| panes.push(Drawn { look, shape })),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0(),
    );
    base.children(look.glow.map(|([r, g, b], middle)| {
        let width = middle + GLOW_REACH;
        let color = |a: f32| {
            Hsla::from(Rgba {
                r,
                g,
                b,
                a: a * opacity,
            })
        };
        let strength = glow_at + step;
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(width))
            .rounded_l(px(corner))
            .bg(linear_gradient(
                90.,
                linear_color_stop(color(strength), middle / width),
                linear_color_stop(color(0.), 1.),
            ))
    }))
    .children(look.tint.map(|tint| {
        div()
            .absolute()
            .inset_0()
            .rounded(px(corner))
            .bg(Hsla::from(tint).opacity(opacity))
    }))
    .when(
        crate::glass::route() != crate::glass::Route::Native,
        |pane| {
            pane.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(corner))
                    .shadow(rim(look.tone, opacity)),
            )
        },
    )
}

pub(super) fn liquid(tone: Tone, hover: f32, opacity: f32) -> gpui::Background {
    let light = tone == Tone::Light;
    gpui::glass(gpui::Glass {
        tint: match light {
            true => gpui::hsla(0., 0., 1., 0.30 + 0.08 * hover),
            false => gpui::hsla(0., 0., 1., 0.07 + 0.05 * hover),
        },
        rim: gpui::hsla(0., 0., 1., if light { 1. } else { 0.85 }),
        lens: 0.9,
        bend: 0.55,
        blur: 0.12,
        strength: opacity,
    })
}

pub(super) fn lift(palette: &Palette, hovered: f32) -> Rgba {
    let [top, bottom] = palette.tile_glass(hovered);
    Rgba {
        a: (top.a + bottom.a) / 2.,
        ..top
    }
}

pub(super) fn hairline(tone: Tone, corner: f32, opacity: f32) -> Div {
    div()
        .absolute()
        .top(px(-HAIRLINE))
        .left(px(-HAIRLINE))
        .right(px(-HAIRLINE))
        .bottom(px(-HAIRLINE))
        .rounded(px(corner + HAIRLINE))
        .border(px(HAIRLINE))
        .border_color(Hsla::from(tone.hairline()).opacity(opacity))
}

pub(super) fn rim(tone: Tone, opacity: f32) -> Vec<BoxShadow> {
    let [top, bottom] = tone.rim();
    let edge = |color: Rgba, y: f32| {
        BoxShadow::new(px(0.), px(y), Hsla::from(color).opacity(opacity)).inset()
    };
    vec![edge(top, RIM), edge(bottom, -RIM)]
}

#[cfg(test)]
mod tests;
