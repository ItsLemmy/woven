use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::controls::support::{TextHooks, decimals, latest, text_input, wire_text};
use crate::controls::text_field::{InputConfig, configure, focus_on_click, input_box};
use crate::foundation::a11y::{node, range};
use crate::foundation::actions::{Decrement, DecrementLarge, Increment, IncrementLarge, WP_RANGE};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::drag::{DragSession, OnDelta, scrub};
use crate::foundation::press::{HoldRepeat, OnStep, hold_to_repeat};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::text::{TextFilter, TextInput, TextMode};

pub const SCRUB_PIXELS: Pixels = px(4.);

pub type Format = Rc<dyn Fn(f64) -> SharedString>;

#[derive(Clone)]
pub struct NumberModel {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: f64,
    pub large: Option<f64>,
    pub precision: Option<usize>,
    pub format: Option<Format>,
}

impl Default for NumberModel {
    fn default() -> Self {
        Self {
            min: None,
            max: None,
            step: 1.,
            large: None,
            precision: None,
            format: None,
        }
    }
}

impl NumberModel {
    pub fn precision(&self) -> usize {
        self.precision.unwrap_or_else(|| decimals(self.step))
    }

    pub fn large_step(&self) -> f64 {
        self.large.unwrap_or(self.step * 10.)
    }

    pub fn fit(&self, value: f64) -> f64 {
        let value = value
            .max(self.min.unwrap_or(f64::NEG_INFINITY))
            .min(self.max.unwrap_or(f64::INFINITY));
        let scale = 10f64.powi(self.precision() as i32);
        (value * scale).round() / scale
    }

    pub fn show(&self, value: f64) -> SharedString {
        match &self.format {
            Some(format) => format(value),
            None => format!("{:.*}", self.precision(), value).into(),
        }
    }

    pub fn parse(&self, text: &str) -> Option<f64> {
        let kept: String = (text.chars())
            .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
            .collect();
        kept.parse::<f64>().ok().filter(|value| value.is_finite())
    }
}

fn numeric_filter() -> TextFilter {
    Rc::new(|text: &str| {
        text.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberFieldPart {
    Label,
    Input,
    Increment,
    Decrement,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NumberFieldSnapshot {
    pub value: f64,
    pub focused: bool,
    pub disabled: bool,
    pub at_min: bool,
    pub at_max: bool,
    pub scrubbing: bool,
}

#[derive(IntoElement)]
pub struct NumberField {
    id: ElementId,
    state: Option<Entity<TextInput>>,
    value: Controlled<f64>,
    model: NumberModel,
    label: Option<SharedString>,
    placeholder: Option<SharedString>,
    scrub: bool,
    steppers: bool,
    disabled: bool,
    styling: Styling<NumberFieldSnapshot, NumberFieldPart>,
}

impl_primitive!(NumberField {
    snapshot: NumberFieldSnapshot,
    part: NumberFieldPart
});

impl NumberField {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: None,
            value: Controlled::new(0.),
            model: NumberModel::default(),
            label: None,
            placeholder: None,
            scrub: false,
            steppers: true,
            disabled: false,
            styling: Styling::new(),
        }
    }

    pub fn state(mut self, input: &Entity<TextInput>) -> Self {
        self.state = Some(input.clone());
        self
    }

    pub fn value(mut self, value: f64) -> Self {
        self.value = self.value.value(value);
        self
    }

    pub fn default_value(mut self, value: f64) -> Self {
        self.value = self.value.default_value(value);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    pub fn min(mut self, min: f64) -> Self {
        self.model.min = Some(min);
        self
    }

    pub fn max(mut self, max: f64) -> Self {
        self.model.max = Some(max);
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.model.step = step;
        self
    }

    pub fn large_step(mut self, step: f64) -> Self {
        self.model.large = Some(step);
        self
    }

    pub fn precision(mut self, precision: usize) -> Self {
        self.model.precision = Some(precision);
        self
    }

    pub fn format(mut self, f: impl Fn(f64) -> SharedString + 'static) -> Self {
        self.model.format = Some(Rc::new(f));
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn scrub(mut self, scrub: bool) -> Self {
        self.scrub = scrub;
        self
    }

    pub fn steppers(mut self, steppers: bool) -> Self {
        self.steppers = steppers;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

struct Shown(Option<f64>);

#[derive(Clone)]
struct Wiring {
    model: Rc<NumberModel>,
    bound: Bound<f64>,
    input: Entity<TextInput>,
    shown: Entity<Shown>,
}

impl Wiring {
    fn show(&self, value: f64, window: &mut Window, cx: &mut App) {
        self.shown.update(cx, |shown, _| shown.0 = Some(value));
        let shown = self.model.show(value);
        if self.input.read(cx).text() != shown.as_ref() {
            self.input
                .update(cx, |input, cx| input.set_text(&shown, window, cx));
        }
    }

    fn base(&self, cx: &App) -> f64 {
        (self.model)
            .parse(self.input.read(cx).text())
            .unwrap_or_else(|| latest(&self.bound, cx))
    }

    fn step(&self, delta: f64, window: &mut Window, cx: &mut App) {
        let next = self.model.fit(self.base(cx) + delta);
        self.bound.set(next, window, cx);
        self.show(next, window, cx);
    }

    fn commit(&self, window: &mut Window, cx: &mut App) {
        let next = (self.model)
            .parse(self.input.read(cx).text())
            .map(|value| self.model.fit(value))
            .unwrap_or_else(|| latest(&self.bound, cx));
        self.bound.set(next, window, cx);
        self.show(next, window, cx);
    }
}

fn on_key<A: gpui::Action>(el: Stateful<Div>, wiring: &Wiring, delta: f64) -> Stateful<Div> {
    let wiring = wiring.clone();
    el.on_action(move |_: &A, window, cx| wiring.step(delta, window, cx))
}

struct Scrubbed(f32);

impl RenderOnce for NumberField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = text_input(&self.id, self.state.as_ref(), window, cx);
        configure(
            &input,
            InputConfig {
                label: self.label.clone(),
                placeholder: self.placeholder.clone(),
                mask: None,
                mode: TextMode::SingleLine,
                max_len: None,
                disabled: self.disabled,
                read_only: false,
            },
            cx,
        );
        let filter = keyed(&self.id, "filter", window, cx, |_, _| numeric_filter());
        let filter = filter.read(cx).clone();
        input.update(cx, |input, _| input.set_filter(Some(filter)));
        let model = Rc::new(self.model);
        let bound = self.value.bind(&self.id, window, cx);
        let value = model.fit(*bound.get());
        let shown = keyed(&self.id, "shown", window, cx, |_, _| Shown(None));
        let stale = shown.read(cx).0 != Some(value);
        let wiring = Wiring {
            model: model.clone(),
            bound,
            input: input.clone(),
            shown,
        };
        let focused = input.read(cx).is_focused(window);
        if stale && !focused {
            wiring.show(value, window, cx);
        }
        let (blur, submit) = (wiring.clone(), wiring.clone());
        wire_text(
            &self.id,
            &input,
            TextHooks {
                on_blur: Some(Rc::new(move |_, window, cx| blur.commit(window, cx))),
                on_submit: Some(Rc::new(move |_, window, cx| submit.commit(window, cx))),
                ..TextHooks::default()
            },
            window,
            cx,
        );
        let session = keyed(&self.id, "scrub", window, cx, |_, _| DragSession::new());
        let snap = NumberFieldSnapshot {
            value,
            focused,
            disabled: self.disabled,
            at_min: model.min.is_some_and(|min| value <= min),
            at_max: model.max.is_some_and(|max| value >= max),
            scrubbing: session.read(cx).active(),
        };
        let root = node(self.id.clone(), Role::SpinButton)
            .when_some(self.label.clone(), |el, label| el.aria_label(label));
        let root = match (model.min, model.max) {
            (Some(min), Some(max)) => range(root, value, min..=max, model.step),
            _ => root
                .aria_numeric_value(value)
                .aria_numeric_value_step(model.step),
        };
        let root = match self.disabled {
            true => root,
            false => {
                let root = root.key_context(WP_RANGE);
                let root = on_key::<Increment>(root, &wiring, model.step);
                let root = on_key::<Decrement>(root, &wiring, -model.step);
                let root = on_key::<IncrementLarge>(root, &wiring, model.large_step());
                on_key::<DecrementLarge>(root, &wiring, -model.large_step())
            }
        };
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let label = self.label.clone().map(|label| {
            let el = match self.scrub {
                true => node(part_id(&self.id, "scrub"), Role::Label),
                false => div().id(part_id(&self.id, "label")),
            };
            let el = match (self.scrub, self.disabled) {
                (true, false) => {
                    let remainder = keyed(&self.id, "scrub-rest", window, cx, |_, _| Scrubbed(0.));
                    let wiring = wiring.clone();
                    let on_delta: OnDelta = Rc::new(move |delta, window, cx| {
                        let steps = remainder.update(cx, |rest, _| {
                            rest.0 += delta.x.as_f32();
                            let steps = (rest.0 / SCRUB_PIXELS.as_f32()).trunc();
                            rest.0 -= steps * SCRUB_PIXELS.as_f32();
                            steps
                        });
                        if steps != 0. {
                            wiring.step(steps as f64 * wiring.model.step, window, cx);
                        }
                    });
                    scrub(el, session.clone(), on_delta).cursor_ew_resize()
                }
                _ => focus_on_click(el, &input),
            };
            self.styling
                .part(NumberFieldPart::Label, el, &snap, themed_label, window, cx)
                .child(label)
        });
        let steppers = self.steppers.then(|| {
            [
                (
                    NumberFieldPart::Decrement,
                    "decrement",
                    "hold-dec",
                    "−",
                    "Decrease",
                    -1.,
                    snap.at_min,
                ),
                (
                    NumberFieldPart::Increment,
                    "increment",
                    "hold-inc",
                    "+",
                    "Increase",
                    1.,
                    snap.at_max,
                ),
            ]
            .map(|(part, name, slot, glyph, label, sign, at_bound)| {
                let hold = keyed(&self.id, slot, window, cx, |_, _| HoldRepeat::new());
                let wiring = wiring.clone();
                let delta = sign * model.step;
                let on_step: OnStep = Rc::new(move |window, cx| wiring.step(delta, window, cx));
                let el = node(part_id(&self.id, name), Role::Button).aria_label(label);
                let el = hold_to_repeat(el, &hold, self.disabled || at_bound, on_step);
                self.styling
                    .part(part, el, &snap, themed_stepper, window, cx)
                    .child(glyph)
            })
        });
        let [decrement, increment] = match steppers {
            Some([decrement, increment]) => [Some(decrement), Some(increment)],
            None => [None, None],
        };
        let field = div().id(part_id(&self.id, "input"));
        let field = focus_on_click(field, &input);
        let field = self
            .styling
            .part(
                NumberFieldPart::Input,
                field,
                &snap,
                themed_input,
                window,
                cx,
            )
            .children(decrement)
            .child(div().flex_1().min_w_0().child(input))
            .children(increment);
        root.children(label).child(field)
    }
}

fn themed_root(el: Stateful<Div>, _: &NumberFieldSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex().flex_col().gap(theme.space.xs)
}

fn themed_label(el: Stateful<Div>, snap: &NumberFieldSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .text_size(theme.text.sm)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text)
        .when(snap.scrubbing, |el| el.text_color(theme.color.accent))
}

fn themed_input(el: Stateful<Div>, snap: &NumberFieldSnapshot, theme: &Theme) -> Stateful<Div> {
    input_box(el, snap.focused, false, snap.disabled, false, theme).px(theme.space.xxs)
}

fn themed_stepper(el: Stateful<Div>, snap: &NumberFieldSnapshot, theme: &Theme) -> Stateful<Div> {
    let (hover, pressed) = (theme.color.hover, theme.color.pressed);
    el.flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(theme.size.control_sm - theme.space.xs)
        .rounded(theme.radius.sm)
        .text_color(theme.color.text_muted)
        .when(!snap.disabled, |el| {
            el.hover(move |el| el.bg(hover))
                .active(move |el| el.bg(pressed))
        })
}
