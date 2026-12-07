use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    Action, App, Div, ElementId, Entity, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    hsla, linear_color_stop, linear_gradient, transparent_black,
};

use crate::controls::field::dimmed;
use crate::controls::slider::{Slider, SliderPart};
use crate::controls::support::{Choice, roving};
use crate::controls::text_field::{InputConfig, configure, focus_on_click, input_box};
use crate::foundation::a11y::{in_set, node, toggled};
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::{Bound, Callback, Controlled, keyed};
use crate::foundation::collection::{CollectionNav, Ends, ItemMeta, Key, NavKey};
use crate::foundation::modality::focus_ring;
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::roving::{RovingFocus, focus_key, focused_key};
use crate::foundation::styling::{Primitive, Styling, item_id, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::text::{TextHooks, TextInput, TextMode, keyed_input, wire_text};

const EDGE: f32 = 1e-4;

#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    pub key: Key,
    pub color: Hsla,
    pub label: SharedString,
}

impl Swatch {
    pub fn new(key: impl Into<Key>, color: Hsla, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            color,
            label: label.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Hue,
    Saturation,
    Lightness,
    Alpha,
}

impl Channel {
    fn name(self) -> &'static str {
        match self {
            Channel::Hue => "Hue",
            Channel::Saturation => "Saturation",
            Channel::Lightness => "Lightness",
            Channel::Alpha => "Alpha",
        }
    }

    fn slot(self) -> &'static str {
        match self {
            Channel::Hue => "hue",
            Channel::Saturation => "saturation",
            Channel::Lightness => "lightness",
            Channel::Alpha => "alpha",
        }
    }

    fn max(self) -> f32 {
        match self {
            Channel::Hue => 360.,
            _ => 100.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorPickerPart {
    Label,
    Swatches,
    Swatch,
    Hex,
    Sliders,
    Channel,
    Preview,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorPickerSnapshot {
    pub value: Hsla,
    pub hue: f32,
    pub saturation: f32,
    pub hex: SharedString,
    pub disabled: bool,
    pub read_only: bool,
    pub hex_focused: bool,
    pub swatch: Option<Swatch>,
    pub selected: bool,
    pub channel: Option<Channel>,
}

pub fn normalize_hex(raw: &str, paste: bool) -> String {
    let raw = raw.trim();
    let body = (raw.strip_prefix('#'))
        .or_else(|| raw.strip_prefix("0x"))
        .or_else(|| raw.strip_prefix("0X"))
        .unwrap_or(raw);
    let digits: String = (body.chars())
        .filter(char::is_ascii_hexdigit)
        .map(|digit| digit.to_ascii_uppercase())
        .collect();
    match (paste, digits.len()) {
        (true, 3 | 4) => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        _ => digits,
    }
}

pub fn parse_hex(s: &str) -> Option<Hsla> {
    let digits = normalize_hex(s, true);
    let value = u32::from_str_radix(&digits, 16).ok()?;
    let rgba = match digits.len() {
        6 => (value << 8) | 0xFF,
        8 => value,
        _ => return None,
    };
    Some(gpui::rgba(rgba).into())
}

pub fn to_hex(color: Hsla, include_alpha: bool) -> String {
    let rgb = color.to_rgb();
    let byte = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    let mut hex = format!("#{:02X}{:02X}{:02X}", byte(rgb.r), byte(rgb.g), byte(rgb.b));
    if include_alpha {
        hex.push_str(&format!("{:02X}", byte(rgb.a)));
    }
    hex
}

fn same(a: Hsla, b: Hsla) -> bool {
    to_hex(a, true) == to_hex(b, true)
}

fn extreme(lightness: f32) -> bool {
    lightness <= EDGE || lightness >= 1. - EDGE
}

fn achromatic(color: Hsla) -> bool {
    color.s <= EDGE || extreme(color.l)
}

struct Memory {
    hue: f32,
    saturation: f32,
    dirty: bool,
}

impl Memory {
    fn remember(&mut self, color: Hsla) {
        if !achromatic(color) {
            self.hue = color.h;
        }
        if !extreme(color.l) {
            self.saturation = color.s;
        }
    }

    fn shown(&self, color: Hsla) -> (f32, f32) {
        let hue = match achromatic(color) {
            true => self.hue,
            false => color.h,
        };
        let saturation = match extreme(color.l) {
            true => self.saturation,
            false => color.s,
        };
        (hue, saturation)
    }
}

fn compose(channel: Channel, fraction: f32, color: Hsla, memory: &Memory) -> Hsla {
    let (hue, saturation) = memory.shown(color);
    let fraction = fraction.clamp(0., 1.);
    match channel {
        Channel::Hue => hsla(fraction.min(1. - EDGE), saturation, color.l, color.a),
        Channel::Saturation => hsla(hue, fraction, color.l, color.a),
        Channel::Lightness => hsla(hue, saturation, fraction, color.a),
        Channel::Alpha => hsla(hue, saturation, color.l, fraction),
    }
}

#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    value: Controlled<Hsla>,
    on_commit: Option<Callback<Hsla>>,
    swatches: Rc<[Swatch]>,
    columns: usize,
    hex: bool,
    channels: Vec<Channel>,
    label: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    styling: Styling<ColorPickerSnapshot, ColorPickerPart>,
}

impl_primitive!(ColorPicker {
    snapshot: ColorPickerSnapshot,
    part: ColorPickerPart
});

impl ColorPicker {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: Controlled::new(hsla(0., 0., 0., 1.)),
            on_commit: None,
            swatches: Rc::from(Vec::new()),
            columns: 8,
            hex: false,
            channels: Vec::new(),
            label: None,
            disabled: false,
            read_only: false,
            styling: Styling::new(),
        }
    }

    pub fn value(mut self, value: Hsla) -> Self {
        self.value = self.value.value(value);
        self
    }

    pub fn default_value(mut self, value: Hsla) -> Self {
        self.value = self.value.default_value(value);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Hsla, &mut Window, &mut App) + 'static) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    pub fn on_commit(mut self, f: impl Fn(&Hsla, &mut Window, &mut App) + 'static) -> Self {
        self.on_commit = Some(Rc::new(f));
        self
    }

    pub fn swatches(mut self, swatches: Rc<[Swatch]>) -> Self {
        self.swatches = swatches;
        self
    }

    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    pub fn hex(mut self, hex: bool) -> Self {
        self.hex = hex;
        self
    }

    pub fn channels(mut self, channels: &[Channel]) -> Self {
        self.channels = channels.to_vec();
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}

#[derive(Clone)]
struct Picker {
    bound: Bound<Hsla>,
    memory: Entity<Memory>,
    on_commit: Option<Callback<Hsla>>,
    alpha: bool,
}

impl Picker {
    fn commit(&self, window: &mut Window, cx: &mut App) {
        if let Some(on_commit) = &self.on_commit {
            let now = self.bound.latest(cx);
            on_commit(&now, window, cx);
        }
    }

    fn pick(&self, color: Hsla, window: &mut Window, cx: &mut App) {
        let before = self.bound.latest(cx);
        self.bound.set(color, window, cx);
        if !same(before, color) {
            self.commit(window, cx);
        }
    }

    fn digits(&self, color: Hsla) -> String {
        to_hex(color, self.alpha || color.a < 1. - EDGE)[1..].to_string()
    }

    fn typed(&self, text: &str, window: &mut Window, cx: &mut App) {
        if !matches!(text.len(), 6 | 8) {
            return;
        }
        let Some(mut color) = parse_hex(text) else {
            return;
        };
        let current = self.bound.latest(cx);
        if text.len() == 6 {
            color.a = current.a;
        }
        if same(color, current) {
            return;
        }
        self.memory.update(cx, |memory, _| memory.dirty = true);
        self.bound.set(color, window, cx);
    }

    fn settle(&self, input: &Entity<TextInput>, window: &mut Window, cx: &mut App) {
        let text = input.read(cx).text().to_string();
        if !matches!(text.len(), 6 | 8) || parse_hex(&text).is_none() {
            let digits = self.digits(self.bound.latest(cx));
            input.update(cx, |input, cx| input.set_text(&digits, window, cx));
        }
        let dirty = self
            .memory
            .update(cx, |memory, _| std::mem::take(&mut memory.dirty));
        if dirty {
            self.commit(window, cx);
        }
    }
}

fn nav_on<A: Action>(
    el: Stateful<Div>,
    roving: &Entity<RovingFocus>,
    metas: &Rc<Vec<ItemMeta>>,
    grid: CollectionNav,
    to: NavKey,
) -> Stateful<Div> {
    let (roving, metas) = (roving.clone(), metas.clone());
    el.on_action(move |_: &A, window, cx| {
        let at = focused_key(&roving, window, cx)
            .or_else(|| roving.read(cx).current().cloned())
            .and_then(|key| metas.iter().position(|meta| meta.key == key));
        if let Some(ix) = grid.step(to, at, metas.as_ref()) {
            focus_key(&roving, &metas[ix].key, window, cx);
        }
    })
}

fn track_paint(channel: Channel, color: Hsla, memory: (f32, f32)) -> Vec<(Hsla, Hsla)> {
    let (hue, saturation) = memory;
    match channel {
        Channel::Hue => (0..6)
            .map(|ix| {
                let at = |n: usize| hsla((n as f32 / 6.).min(1. - EDGE), 1., 0.5, 1.);
                (at(ix), at(ix + 1))
            })
            .collect(),
        Channel::Saturation => vec![(hsla(hue, 0., color.l, 1.), hsla(hue, 1., color.l, 1.))],
        Channel::Lightness => vec![
            (
                hsla(hue, saturation, 0., 1.),
                hsla(hue, saturation, 0.5, 1.),
            ),
            (
                hsla(hue, saturation, 0.5, 1.),
                hsla(hue, saturation, 1., 1.),
            ),
        ],
        Channel::Alpha => vec![(
            hsla(hue, saturation, color.l, 0.),
            hsla(hue, saturation, color.l, 1.),
        )],
    }
}

fn gradient_track(el: Stateful<Div>, stops: Vec<(Hsla, Hsla)>, theme: &Theme) -> Stateful<Div> {
    let segments = stops.into_iter().map(|(from, to)| {
        div().flex_1().h_full().bg(linear_gradient(
            90.,
            linear_color_stop(from, 0.),
            linear_color_stop(to, 1.),
        ))
    });
    el.h(theme.size.track * 3.)
        .bg(transparent_black())
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .rounded(theme.radius.full)
                .overflow_hidden()
                .children(segments),
        )
}

impl RenderOnce for ColorPicker {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let controlled = std::mem::replace(&mut self.value, Controlled::new(hsla(0., 0., 0., 1.)));
        let bound = controlled.bind(&self.id, window, cx);
        let value = *bound.get();
        let memory = keyed(&self.id, "memory", window, cx, move |_, _| Memory {
            hue: value.h,
            saturation: value.s,
            dirty: false,
        });
        memory.update(cx, |memory, _| memory.remember(value));
        let (hue, saturation) = memory.read(cx).shown(value);
        let picker = Picker {
            bound: bound.clone(),
            memory: memory.clone(),
            on_commit: self.on_commit.clone(),
            alpha: self.channels.contains(&Channel::Alpha),
        };
        let digits = picker.digits(value);
        let hex_input = self.hex.then(|| {
            let hex_id = part_id(&self.id, "hex");
            let input = keyed_input(&hex_id, None, window, cx);
            configure(
                &input,
                InputConfig {
                    label: Some("Hex color".into()),
                    placeholder: None,
                    mask: None,
                    mode: TextMode::SingleLine,
                    max_len: Some(8),
                    disabled: self.disabled,
                    read_only: self.read_only,
                },
                cx,
            );
            let stale = {
                let input = input.read(cx);
                !input.is_focused(window) && input.text() != digits
            };
            input.update(cx, |input, cx| {
                input.set_transform(Some(Rc::new(normalize_hex)));
                if stale {
                    input.set_text(&digits, window, cx);
                }
            });
            let (changed, submitted, blurred) = (picker.clone(), picker.clone(), picker.clone());
            let (on_submit, on_blur) = (input.clone(), input.clone());
            let hooks = TextHooks {
                on_change: Some(Rc::new(move |text, window, cx| {
                    changed.typed(text, window, cx)
                })),
                on_submit: Some(Rc::new(move |_, window, cx| {
                    submitted.settle(&on_submit, window, cx)
                })),
                on_cancel: None,
                on_blur: Some(Rc::new(move |_, window, cx| {
                    blurred.settle(&on_blur, window, cx)
                })),
            };
            wire_text(&hex_id, &input, hooks, window, cx);
            (hex_id, input)
        });
        let snap = ColorPickerSnapshot {
            value,
            hue,
            saturation,
            hex: format!("#{digits}").into(),
            disabled: self.disabled,
            read_only: self.read_only,
            hex_focused: (hex_input.as_ref())
                .is_some_and(|(_, input)| input.read(cx).is_focused(window)),
            swatch: None,
            selected: false,
            channel: None,
        };
        let root = node(self.id.clone(), Role::Group)
            .when_some(self.label.clone(), |el, label| el.aria_label(label));
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let label = self.label.clone().map(|label| {
            let el = div().id(part_id(&self.id, "label"));
            self.styling
                .part(ColorPickerPart::Label, el, &snap, themed_label, window, cx)
                .child(label)
        });
        let preview = {
            let el = div().id(part_id(&self.id, "preview"));
            self.styling.part(
                ColorPickerPart::Preview,
                el,
                &snap,
                themed_preview,
                window,
                cx,
            )
        };
        let swatches = self.swatch_grid(&picker, &snap, window, cx);
        let hex = hex_input.map(|(hex_id, input)| {
            let el = focus_on_click(div().id(hex_id), &input);
            self.styling
                .part(ColorPickerPart::Hex, el, &snap, themed_hex, window, cx)
                .child(div().flex_none().child("#"))
                .child(div().flex_1().min_w_0().child(input))
        });
        let sliders = self.sliders(&picker, &snap, window, cx);
        let head = div()
            .flex()
            .items_center()
            .gap_2()
            .child(preview)
            .children(hex);
        root.children(label)
            .children(swatches)
            .child(head)
            .children(sliders)
    }
}

impl ColorPicker {
    fn swatch_grid(
        &self,
        picker: &Picker,
        snap: &ColorPickerSnapshot,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Stateful<Div>> {
        if self.swatches.is_empty() {
            return None;
        }
        let grid_id = part_id(&self.id, "swatches");
        let choices: Vec<Choice> = (self.swatches.iter())
            .map(|swatch| Choice::new(swatch.key.clone(), swatch.label.clone(), false))
            .collect();
        let current = (self.swatches.iter())
            .find(|swatch| same(swatch.color, snap.value))
            .map(|swatch| swatch.key.clone());
        let roving = roving(
            &grid_id,
            &choices,
            self.disabled,
            current.as_ref(),
            window,
            cx,
        );
        let metas: Rc<Vec<ItemMeta>> = Rc::new(
            (self.swatches.iter())
                .map(|swatch| ItemMeta::new(swatch.key.clone(), swatch.label.clone()))
                .collect(),
        );
        let grid = CollectionNav::grid(self.columns, Ends::Stop);
        let el = node(grid_id.clone(), Role::RadioGroup)
            .aria_label(self.label.clone().unwrap_or_else(|| "Swatches".into()));
        let el = match self.disabled {
            true => el,
            false => {
                let el = el.key_context(WP_ROVING);
                let el = nav_on::<MoveUp>(el, &roving, &metas, grid, NavKey::Prev);
                let el = nav_on::<MoveDown>(el, &roving, &metas, grid, NavKey::Next);
                let el = nav_on::<MoveLeft>(el, &roving, &metas, grid, NavKey::Left);
                let el = nav_on::<MoveRight>(el, &roving, &metas, grid, NavKey::Right);
                let el = nav_on::<MoveFirst>(el, &roving, &metas, grid, NavKey::First);
                nav_on::<MoveLast>(el, &roving, &metas, grid, NavKey::Last)
            }
        };
        let el = self
            .styling
            .part(
                ColorPickerPart::Swatches,
                el,
                snap,
                themed_swatches,
                window,
                cx,
            )
            .grid()
            .grid_cols(self.columns.min(u16::MAX as usize) as u16);
        let size = self.swatches.len();
        let items: Vec<Stateful<Div>> = (self.swatches.iter().enumerate())
            .map(|(index, swatch)| {
                let selected = current.as_ref() == Some(&swatch.key);
                let snap = ColorPickerSnapshot {
                    swatch: Some(swatch.clone()),
                    selected,
                    ..snap.clone()
                };
                let item = node(item_id(&grid_id, swatch.key.clone()), Role::RadioButton)
                    .aria_label(swatch.label.clone())
                    .aria_toggled(toggled(Some(selected)));
                let item = in_set(item, index, size);
                let item = match self.disabled {
                    true => item,
                    false => {
                        let handle = roving.update(cx, |roving, cx| roving.handle(&swatch.key, cx));
                        item.track_focus(&handle)
                    }
                };
                let (moves, key, color, picker) = (
                    roving.clone(),
                    swatch.key.clone(),
                    swatch.color,
                    picker.clone(),
                );
                let read_only = self.read_only;
                let press: OnPress = Rc::new(move |_, window, cx| {
                    focus_key(&moves, &key, window, cx);
                    if !read_only {
                        picker.pick(color, window, cx);
                    }
                });
                let item = pressable(item, self.disabled, None, press, cx);
                self.styling.part(
                    ColorPickerPart::Swatch,
                    item,
                    &snap,
                    themed_swatch,
                    window,
                    cx,
                )
            })
            .collect();
        Some(el.children(items))
    }

    fn sliders(
        &self,
        picker: &Picker,
        snap: &ColorPickerSnapshot,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Stateful<Div>> {
        if self.channels.is_empty() {
            return None;
        }
        let value = snap.value;
        let shown = (snap.hue, snap.saturation);
        let sliders: Vec<Stateful<Div>> = (self.channels.iter().copied())
            .map(|channel| {
                let snap = ColorPickerSnapshot {
                    channel: Some(channel),
                    ..snap.clone()
                };
                let current = match channel {
                    Channel::Hue => shown.0,
                    Channel::Saturation => shown.1,
                    Channel::Lightness => value.l,
                    Channel::Alpha => value.a,
                };
                let (moved, done) = (picker.clone(), picker.clone());
                let paint = track_paint(channel, value, shown);
                let slider = Slider::new(part_id(&self.id, channel.slot()))
                    .label(channel.name())
                    .range(0.0..=channel.max())
                    .step(1.)
                    .value((current * channel.max()).round())
                    .disabled(self.disabled)
                    .read_only(self.read_only)
                    .on_change(move |next, window, cx| {
                        let color = moved.bound.latest(cx);
                        let fraction = next / channel.max();
                        let next = moved.memory.update(cx, |memory, _| {
                            match channel {
                                Channel::Hue => memory.hue = fraction.min(1. - EDGE),
                                Channel::Saturation => memory.saturation = fraction,
                                _ => {}
                            }
                            compose(channel, fraction, color, memory)
                        });
                        moved.bound.set(next, window, cx);
                    })
                    .on_commit(move |_, window, cx| done.commit(window, cx))
                    .style_part(SliderPart::Range, |el, _, _, _| el.bg(transparent_black()))
                    .style_part(SliderPart::Track, move |el, _, window, cx| {
                        let theme = Theme::of(window, cx);
                        gradient_track(el, paint.clone(), &theme)
                    });
                let el = div().id(item_id(&part_id(&self.id, "channel"), channel.slot()));
                self.styling
                    .part(
                        ColorPickerPart::Channel,
                        el,
                        &snap,
                        themed_channel,
                        window,
                        cx,
                    )
                    .child(slider)
            })
            .collect();
        let el = div().id(part_id(&self.id, "sliders"));
        Some(
            self.styling
                .part(
                    ColorPickerPart::Sliders,
                    el,
                    snap,
                    themed_sliders,
                    window,
                    cx,
                )
                .children(sliders),
        )
    }
}

fn themed_root(el: Stateful<Div>, snap: &ColorPickerSnapshot, theme: &Theme) -> Stateful<Div> {
    dimmed(el.flex().flex_col().gap(theme.space.md), snap.disabled)
}

fn themed_label(el: Stateful<Div>, _: &ColorPickerSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.sm)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text)
}

fn themed_swatches(el: Stateful<Div>, _: &ColorPickerSnapshot, theme: &Theme) -> Stateful<Div> {
    el.gap(theme.space.sm)
}

fn themed_swatch(el: Stateful<Div>, snap: &ColorPickerSnapshot, theme: &Theme) -> Stateful<Div> {
    let color = snap
        .swatch
        .as_ref()
        .map_or(snap.value, |swatch| swatch.color);
    let ring = match snap.selected {
        true => theme.color.text,
        false => theme.color.border,
    };
    focus_ring(el, theme)
        .size(theme.size.icon)
        .rounded(theme.radius.full)
        .bg(color)
        .border(theme.size.ring)
        .border_color(ring)
        .when(!snap.disabled, |el| el.cursor_pointer())
}

fn themed_hex(el: Stateful<Div>, snap: &ColorPickerSnapshot, theme: &Theme) -> Stateful<Div> {
    input_box(el, snap.hex_focused, false, snap.disabled, false, theme)
        .flex_1()
        .font_family(theme.text.mono.clone())
        .text_color(theme.color.text_muted)
}

fn themed_sliders(el: Stateful<Div>, _: &ColorPickerSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex().flex_col().gap(theme.space.md)
}

fn themed_channel(el: Stateful<Div>, _: &ColorPickerSnapshot, _: &Theme) -> Stateful<Div> {
    el.flex().flex_col()
}

fn themed_preview(el: Stateful<Div>, snap: &ColorPickerSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex_none()
        .size(theme.size.control)
        .rounded(theme.radius.md)
        .border(theme.size.hairline)
        .border_color(theme.color.border_strong)
        .bg(snap.value)
}
