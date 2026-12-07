use gpui::prelude::FluentBuilder;
use gpui::{
    App, Bounds, Div, IntoElement, ParentElement, Pixels, SharedString, Styled, Window, div,
};
use woven_primitives::foundation::dismiss::{Close, LayerId};
use woven_primitives::foundation::modality::{Modality, modality};
use woven_primitives::foundation::probe;
use woven_primitives::foundation::window_ui::WindowUi;
use woven_primitives::prelude::*;

use crate::story::{Rows, Story};

pub const CLOSE_LOG: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: LayerId,
    pub modal: bool,
    pub bounds: Option<Bounds<Pixels>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub layers: Vec<Layer>,
    pub composing: bool,
    pub modality: Modality,
    pub closes: Vec<(LayerId, Close)>,
    pub marks: Option<usize>,
}

pub fn live(window: &Window, cx: &mut App) -> Live {
    let ui = WindowUi::of(window, cx);
    let (layers, composing, closes) = ui.update(cx, |ui, _| {
        let stack = ui.layers();
        let layers = (stack.ids().into_iter())
            .map(|id| {
                let options = stack.options(id);
                Layer {
                    id,
                    modal: options.is_some_and(|options| options.modal),
                    bounds: options.and_then(|options| options.bounds.get()),
                }
            })
            .collect::<Vec<_>>();
        let mut closes = ui.recent_closes().copied().collect::<Vec<_>>();
        closes.reverse();
        closes.truncate(CLOSE_LOG);
        (layers, ui.composing(), closes)
    });
    Live {
        layers,
        composing,
        modality: modality(window),
        closes,
        marks: probe::enabled().then(|| probe::marks().len()),
    }
}

pub fn story_rows(story: Option<&Story>, window: &mut Window, cx: &mut App) -> Rows {
    story
        .map(|story| (story.state)(window, cx))
        .unwrap_or_default()
}

fn bounds_text(bounds: Option<Bounds<Pixels>>) -> String {
    match bounds {
        Some(b) => {
            let (x, y, w, h): (f32, f32, f32, f32) = (
                b.origin.x.into(),
                b.origin.y.into(),
                b.size.width.into(),
                b.size.height.into(),
            );
            format!("{x:.0},{y:.0} {w:.0}×{h:.0}")
        }
        None => "unplaced".into(),
    }
}

fn section(title: &'static str, theme: &Theme) -> Div {
    div().flex().flex_col().gap(theme.space.xxs).child(
        div()
            .pb(theme.space.xxs)
            .text_size(theme.text.xs)
            .font_weight(theme.text.medium)
            .text_color(theme.color.text_muted)
            .child(title),
    )
}

fn pair(key: impl Into<SharedString>, value: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .flex()
        .justify_between()
        .gap(theme.space.md)
        .text_color(theme.color.text_muted)
        .child(key.into())
        .child(div().text_color(theme.color.text).child(value.into()))
}

fn empty(text: &'static str, theme: &Theme) -> Div {
    div().text_color(theme.color.text_disabled).child(text)
}

pub fn inspector(rows: Rows, live: &Live, theme: &Theme) -> impl IntoElement {
    let state = section("STATE", theme)
        .when(rows.is_empty(), |el| {
            el.child(empty("No bound state", theme))
        })
        .children((rows.into_iter()).map(|(key, value)| pair(key, value, theme)));
    let layers = section("LAYER STACK", theme)
        .child(pair("depth", live.layers.len().to_string(), theme))
        .child(pair("composing", live.composing.to_string(), theme))
        .child(pair("modality", format!("{:?}", live.modality), theme))
        .children(live.layers.iter().enumerate().map(|(depth, layer)| {
            let kind = if layer.modal { "modal" } else { "layer" };
            pair(
                format!("{depth}. #{} {kind}", layer.id.0),
                bounds_text(layer.bounds),
                theme,
            )
        }));
    let closes = section("RECENT CLOSES", theme)
        .when(live.closes.is_empty(), |el| {
            el.child(empty("Nothing closed yet", theme))
        })
        .children(live.closes.iter().map(|(layer, close)| {
            pair(
                format!("#{}", layer.0),
                format!("{:?} by {:?}", close.why, close.by),
                theme,
            )
        }));
    let probe = live
        .marks
        .map(|marks| section("PROBE", theme).child(pair("marks", marks.to_string(), theme)));
    div()
        .flex()
        .flex_col()
        .gap(theme.space.xl)
        .p(theme.space.lg)
        .text_size(theme.text.sm)
        .child(state)
        .child(layers)
        .child(closes)
        .children(probe)
}
