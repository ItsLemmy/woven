use gpui::{
    BoxShadow, Div, Hsla, Rgba, Styled, div, linear_color_stop, linear_gradient, prelude::*, px,
    rgba,
};

use crate::elevation::Level;
use crate::palette::Tone;
use crate::tokens::selected::pane::{
    DARK_BOTTOM, DARK_TOP, GLOW_DARK, GLOW_LIGHT, GLOW_REACH, HOVERED, LIGHT_BOTTOM, LIGHT_TOP,
};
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
    pub glow: Option<([f32; 3], f32)>,
    pub tint: Option<Rgba>,
    pub hovered: f32,
}

pub(super) fn pane(look: Pane, corner: f32, opacity: f32) -> Div {
    let step = HOVERED * look.hovered;
    let stronger = |color: u32| stronger(color, look.hovered, opacity);
    let [top, bottom] = fill(look.tone);
    let mut shadow = Level::Resting.drop_shadow();
    shadow.color = shadow.color.opacity(opacity);
    let base = div()
        .absolute()
        .inset_0()
        .rounded(px(corner))
        .bg(linear_gradient(
            180.,
            linear_color_stop(stronger(top), 0.),
            linear_color_stop(stronger(bottom), 1.),
        ))
        .shadow(vec![shadow]);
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
    .child(
        div()
            .absolute()
            .inset_0()
            .rounded(px(corner))
            .shadow(rim(look.tone, opacity)),
    )
}

fn fill(tone: Tone) -> [u32; 2] {
    match tone {
        Tone::Dark => [DARK_TOP, DARK_BOTTOM],
        Tone::Light => [LIGHT_TOP, LIGHT_BOTTOM],
    }
}

pub(super) fn lift(tone: Tone, hovered: f32) -> Rgba {
    let [top, bottom] = fill(tone).map(rgba);
    Rgba {
        a: (top.a + bottom.a) / 2. + HOVERED * hovered,
        ..top
    }
}

pub(super) fn rim(tone: Tone, opacity: f32) -> Vec<BoxShadow> {
    let [top, bottom] = tone.rim();
    let edge = |color: Rgba, y: f32| {
        BoxShadow::new(px(0.), px(y), Hsla::from(color).opacity(opacity)).inset()
    };
    vec![edge(top, RIM), edge(bottom, -RIM)]
}

pub(super) fn stronger(color: u32, hovered: f32, opacity: f32) -> Hsla {
    let color = rgba(color);
    Hsla::from(Rgba {
        a: (color.a + HOVERED * hovered) * opacity,
        ..color
    })
}

#[cfg(test)]
mod tests;
