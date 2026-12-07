use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, DispatchPhase, Div, ElementId, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, RenderOnce, Role, ScrollEvent, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, canvas, div, px,
};

use crate::controls::text_field::{InputConfig, configure, focus_on_click, input_box};
use crate::foundation::a11y::{node, range};
use crate::foundation::actions::{Decrement, DecrementLarge, Increment, IncrementLarge, WP_RANGE};
use crate::foundation::bind::Callback;
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::drag::{DragSession, OnDelta, OnDragEnd, scrub_with_end};
use crate::foundation::press::{HoldRepeat, OnStep, hold_to_repeat};
use crate::foundation::range::{decimals, round_to};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::text::TextHooks;
use crate::text::focus_input;
use crate::text::keyed_input;
use crate::text::keys::{End, Home};
use crate::text::wire_text;
use crate::text::{TextFilter, TextInput, TextMode};

pub const SCRUB_PIXELS: Pixels = px(2.);

pub type Format = Rc<dyn Fn(f64) -> SharedString>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepSize {
    Step,
    Large,
    Small,
}

impl StepSize {
    fn of(modifiers: gpui::Modifiers) -> Self {
        match (modifiers.shift, modifiers.alt) {
            (true, _) => StepSize::Large,
            (false, true) => StepSize::Small,
            (false, false) => StepSize::Step,
        }
    }
}

#[derive(Clone)]
pub struct NumberModel {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: f64,
    pub large: Option<f64>,
    pub small: Option<f64>,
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
            small: None,
            precision: None,
            format: None,
        }
    }
}

impl NumberModel {
    pub fn precision(&self) -> usize {
        self.precision
            .unwrap_or_else(|| decimals(self.step).max(decimals(self.small_step())))
    }

    pub fn large_step(&self) -> f64 {
        self.large
            .filter(|step| *step > 0.)
            .unwrap_or(self.step * 10.)
    }

    pub fn small_step(&self) -> f64 {
        self.small
            .filter(|step| *step > 0.)
            .unwrap_or_else(|| round_to(self.step / 10., decimals(self.step) + 1))
    }

    fn low(&self) -> f64 {
        self.min.unwrap_or(f64::NEG_INFINITY)
    }

    fn base(&self) -> f64 {
        self.min.filter(|min| min.is_finite()).unwrap_or(0.)
    }

    fn top(&self, step: f64) -> f64 {
        let max = self.max.unwrap_or(f64::INFINITY);
        if !max.is_finite() || step <= 0. {
            return max;
        }
        let base = self.base();
        let steps = ((max - base) / step + 1e-9).floor();
        round_to(base + steps * step, self.precision())
    }

    pub fn fit(&self, value: f64) -> f64 {
        let value = value.max(self.low()).min(self.max.unwrap_or(f64::INFINITY));
        round_to(value, self.precision())
    }

    pub fn snap(&self, value: f64) -> f64 {
        if self.step <= 0. {
            return self.fit(value);
        }
        let base = self.base();
        let on_grid = base + ((value - base) / self.step).round() * self.step;
        round_to(
            on_grid.max(self.low()).min(self.top(self.step)),
            self.precision(),
        )
    }

    fn walk(&self, value: f64, steps: f64, step: f64) -> f64 {
        if step <= 0. {
            return self.fit(value + steps);
        }
        let base = self.base();
        let position = (value - base) / step;
        let from = match (position - position.round()).abs() < 1e-9 {
            true => position.round(),
            false if steps > 0. => position.floor(),
            false => position.ceil(),
        };
        let next = base + (from + steps) * step;
        round_to(next.max(self.low()).min(self.top(step)), self.precision())
    }

    pub fn stepped(&self, value: f64, steps: f64, size: StepSize) -> f64 {
        match size {
            StepSize::Large => self.snap(self.fit(value + steps * self.large_step())),
            StepSize::Small => self.walk(value, steps, self.small_step()),
            StepSize::Step => self.walk(value, steps, self.step),
        }
    }

    pub fn at_bound(&self, value: f64, up: bool) -> bool {
        match up {
            true => self.max.is_some() && value >= self.top(self.step),
            false => self.min.is_some_and(|min| value <= min),
        }
    }

    pub fn show(&self, value: f64) -> SharedString {
        if let Some(format) = &self.format {
            return format(value);
        }
        if let Some(precision) = self.precision {
            return format!("{value:.precision$}").into();
        }
        let least = decimals(self.step);
        let text = format!("{:.*}", self.precision(), value);
        let Some(dot) = text.find('.') else {
            return text.into();
        };
        let keep = (text.trim_end_matches('0').len()).max(dot + 1 + least);
        let text = text[..keep].trim_end_matches('.');
        SharedString::from(text.to_string())
    }

    pub fn parse(&self, text: &str) -> Option<f64> {
        let kept: String = (text.chars())
            .filter_map(narrow)
            .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
            .collect();
        kept.parse::<f64>().ok().filter(|value| value.is_finite())
    }

    fn negative(&self) -> bool {
        self.min.is_none_or(|min| min < 0.)
    }
}

fn narrow(c: char) -> Option<char> {
    match c {
        '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32),
        '．' => Some('.'),
        '－' => Some('-'),
        '＋' => Some('+'),
        c => Some(c),
    }
}

fn numeric_filter(negative: bool) -> TextFilter {
    Rc::new(move |text: &str| {
        (text.chars().filter_map(narrow))
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '+') || (negative && c == '-'))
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
    pub read_only: bool,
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
    wheel: bool,
    disabled: bool,
    read_only: bool,
    on_commit: Option<Callback<f64>>,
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
            wheel: false,
            disabled: false,
            read_only: false,
            on_commit: None,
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

    pub fn on_commit(mut self, f: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_commit = Some(Rc::new(f));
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

    pub fn small_step(mut self, step: f64) -> Self {
        self.model.small = Some(step);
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

    pub fn wheel(mut self, wheel: bool) -> Self {
        self.wheel = wheel;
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

#[derive(Default)]
struct Pending {
    shown: Option<f64>,
    start: Option<f64>,
    edited: bool,
    keyed: bool,
}

#[derive(Clone)]
struct Wiring {
    model: Rc<NumberModel>,
    bound: Bound<f64>,
    input: Entity<TextInput>,
    pending: Entity<Pending>,
    on_commit: Option<Callback<f64>>,
}

impl Wiring {
    fn show(&self, value: f64, window: &mut Window, cx: &mut App) {
        self.pending.update(cx, |pending, _| {
            pending.shown = Some(value);
            pending.edited = false;
        });
        let shown = self.model.show(value);
        if self.input.read(cx).text() != shown.as_ref() {
            self.input
                .update(cx, |input, cx| input.set_text(&shown, window, cx));
        }
    }

    fn begin(&self, cx: &mut App) {
        let now = self.bound.latest(cx);
        self.pending.update(cx, |pending, _| {
            pending.start.get_or_insert(now);
        });
    }

    fn settle(&self, window: &mut Window, cx: &mut App) {
        let started = self.pending.update(cx, |pending, _| {
            pending.keyed = false;
            pending.start.take()
        });
        let now = self.bound.latest(cx);
        if let (Some(start), Some(on_commit)) = (started, &self.on_commit)
            && start != now
        {
            on_commit(&now, window, cx);
        }
    }

    fn base(&self, cx: &App) -> f64 {
        (self.model)
            .parse(self.input.read(cx).text())
            .unwrap_or_else(|| self.bound.latest(cx))
    }

    fn set(&self, next: f64, window: &mut Window, cx: &mut App) {
        self.begin(cx);
        self.bound.set(next, window, cx);
        self.show(next, window, cx);
    }

    fn step(&self, steps: f64, size: StepSize, window: &mut Window, cx: &mut App) {
        let next = self.model.stepped(self.base(cx), steps, size);
        self.set(next, window, cx);
    }

    fn key_step(&self, steps: f64, size: StepSize, window: &mut Window, cx: &mut App) {
        self.pending.update(cx, |pending, _| pending.keyed = true);
        self.step(steps, size, window, cx);
    }

    fn typed(&self, text: &str, window: &mut Window, cx: &mut App) {
        let shown = self
            .pending
            .read(cx)
            .shown
            .map(|value| self.model.show(value));
        if shown.as_ref().is_some_and(|shown| shown.as_ref() == text) {
            return;
        }
        self.pending.update(cx, |pending, _| pending.edited = true);
        let Some(value) = self.model.parse(text) else {
            return;
        };
        let inside = value >= self.model.low() && value <= self.model.max.unwrap_or(f64::INFINITY);
        if inside && value != self.bound.latest(cx) {
            self.begin(cx);
            self.bound.set(value, window, cx);
        }
    }

    fn commit(&self, window: &mut Window, cx: &mut App) {
        if self.pending.read(cx).edited {
            let next = (self.model)
                .parse(self.input.read(cx).text())
                .map(|value| self.model.snap(value))
                .unwrap_or_else(|| self.bound.latest(cx));
            self.set(next, window, cx);
        } else {
            let now = self.bound.latest(cx);
            self.show(now, window, cx);
        }
        self.settle(window, cx);
    }
}

fn on_key<A: gpui::Action>(
    el: Stateful<Div>,
    wiring: &Wiring,
    steps: f64,
    size: StepSize,
) -> Stateful<Div> {
    let wiring = wiring.clone();
    el.on_action(move |_: &A, window, cx| wiring.key_step(steps, size, window, cx))
}

fn to_bound<A: gpui::Action>(el: Stateful<Div>, wiring: &Wiring, to: Option<f64>) -> Stateful<Div> {
    let wiring = wiring.clone();
    el.capture_action(move |_: &A, window, cx| {
        let modified = window.modifiers().modified();
        let Some(to) = to.filter(|to| to.is_finite() && !modified) else {
            return;
        };
        cx.stop_propagation();
        wiring.pending.update(cx, |pending, _| pending.keyed = true);
        wiring.set(to, window, cx);
    })
}

fn keys(el: Stateful<Div>, wiring: &Wiring) -> Stateful<Div> {
    let model = wiring.model.clone();
    let el = el.key_context(WP_RANGE);
    let el = on_key::<Increment>(el, wiring, 1., StepSize::Step);
    let el = on_key::<Decrement>(el, wiring, -1., StepSize::Step);
    let el = on_key::<IncrementLarge>(el, wiring, 1., StepSize::Large);
    let el = on_key::<DecrementLarge>(el, wiring, -1., StepSize::Large);
    let el = to_bound::<Home>(el, wiring, model.min);
    let el = to_bound::<End>(el, wiring, model.max.map(|_| model.top(model.step)));
    let (fine, up) = (wiring.clone(), wiring.clone());
    el.on_key_down(move |event, window, cx| {
        let stroke = &event.keystroke;
        let mods = stroke.modifiers;
        let plain_alt = mods.alt && !mods.shift && !mods.control && !mods.platform;
        let steps = match stroke.key.as_str() {
            "up" => 1.,
            "down" => -1.,
            _ => return,
        };
        if plain_alt {
            cx.stop_propagation();
            fine.key_step(steps, StepSize::Small, window, cx);
        }
    })
    .on_key_up(move |_, window, cx| {
        if up.pending.read(cx).keyed {
            up.settle(window, cx);
        }
    })
}

fn wheeled(el: Stateful<Div>, wiring: &Wiring) -> Stateful<Div> {
    let wiring = wiring.clone();
    let listener = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let wiring = wiring.clone();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                let here = bounds.contains(&event.position);
                if phase != DispatchPhase::Capture || !here || event.modifiers.control {
                    return;
                }
                if !wiring.input.read(cx).is_focused(window) {
                    return;
                }
                let delta = event.delta.pixel_delta(px(16.));
                if delta.y.abs() <= delta.x.abs() || delta.y == px(0.) {
                    return;
                }
                cx.stop_propagation();
                let steps = if delta.y > px(0.) { 1. } else { -1. };
                wiring.step(steps, StepSize::of(event.modifiers), window, cx);
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    el.child(listener)
}

struct Scrubbed(f32);

fn scrubbed(
    el: Stateful<Div>,
    id: &ElementId,
    session: &Entity<DragSession>,
    wiring: &Wiring,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let remainder = keyed(id, "scrub-rest", window, cx, |_, _| Scrubbed(0.));
    let (moved, ended) = (wiring.clone(), wiring.clone());
    let rest = remainder.clone();
    let on_delta: OnDelta = Rc::new(move |delta, window, cx| {
        let steps = rest.update(cx, |rest, _| {
            rest.0 += delta.x.as_f32();
            let steps = (rest.0 / SCRUB_PIXELS.as_f32()).trunc();
            rest.0 -= steps * SCRUB_PIXELS.as_f32();
            steps
        });
        if steps != 0. {
            let size = StepSize::of(window.modifiers());
            moved.step(steps as f64, size, window, cx);
        }
    });
    let on_end: OnDragEnd = Rc::new(move |dragged, window, cx| {
        remainder.update(cx, |rest, _| rest.0 = 0.);
        match dragged {
            true => ended.settle(window, cx),
            false => {
                focus_input(&ended.input, window, cx);
                ended
                    .input
                    .update(cx, |input, cx| input.select_all(window, cx));
            }
        }
    });
    scrub_with_end(el, session.clone(), on_delta, Some(on_end)).cursor_ew_resize()
}

impl RenderOnce for NumberField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = keyed_input(&self.id, self.state.as_ref(), window, cx);
        let locked = self.disabled || self.read_only;
        configure(
            &input,
            InputConfig {
                label: self.label.clone(),
                placeholder: self.placeholder.clone(),
                mask: None,
                mode: TextMode::SingleLine,
                max_len: None,
                disabled: self.disabled,
                read_only: self.read_only,
            },
            cx,
        );
        let model = Rc::new(self.model);
        let slot = match model.negative() {
            true => "filter-signed",
            false => "filter",
        };
        let negative = model.negative();
        let filter = keyed(&self.id, slot, window, cx, move |_, _| {
            numeric_filter(negative)
        });
        let filter = filter.read(cx).clone();
        input.update(cx, |input, _| input.set_filter(Some(filter)));
        let bound = self.value.bind(&self.id, window, cx);
        let value = model.fit(*bound.get());
        let pending = keyed(&self.id, "shown", window, cx, |_, _| Pending::default());
        let (stale, edited) = {
            let pending = pending.read(cx);
            (pending.shown != Some(value), pending.edited)
        };
        let wiring = Wiring {
            model: model.clone(),
            bound,
            input: input.clone(),
            pending,
            on_commit: self.on_commit.clone(),
        };
        let focused = input.read(cx).is_focused(window);
        if stale && !focused && !edited {
            wiring.show(value, window, cx);
        }
        let (blur, submit, typed) = (wiring.clone(), wiring.clone(), wiring.clone());
        let commits = !locked;
        wire_text(
            &self.id,
            &input,
            TextHooks {
                on_change: commits.then(|| {
                    Rc::new(
                        move |text: &SharedString, window: &mut Window, cx: &mut App| {
                            typed.typed(text, window, cx)
                        },
                    ) as Callback<SharedString>
                }),
                on_blur: commits.then(|| {
                    Rc::new(move |_: &SharedString, window: &mut Window, cx: &mut App| {
                        blur.commit(window, cx)
                    }) as Callback<SharedString>
                }),
                on_submit: commits.then(|| {
                    Rc::new(move |_: &SharedString, window: &mut Window, cx: &mut App| {
                        submit.commit(window, cx)
                    }) as Callback<SharedString>
                }),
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
            read_only: self.read_only,
            at_min: model.at_bound(value, false),
            at_max: model.at_bound(value, true),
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
        let root = match locked {
            true => root,
            false => keys(root, &wiring),
        };
        let root = match (locked, self.wheel) {
            (false, true) => wheeled(root, &wiring),
            _ => root,
        };
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let label = self.label.clone().map(|label| {
            let el = match self.scrub {
                true => node(part_id(&self.id, "scrub"), Role::Label),
                false => div().id(part_id(&self.id, "label")),
            };
            let el = match (self.scrub, locked) {
                (true, false) => scrubbed(el, &self.id, &session, &wiring, window, cx),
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
                let inert = locked || at_bound;
                if inert && hold.read(cx).is_holding() {
                    hold.update(cx, |hold, _| hold.stop());
                }
                let stepping = wiring.clone();
                let on_step: OnStep = Rc::new(move |window, cx| {
                    let size = match window.modifiers().shift {
                        true => StepSize::Large,
                        false => StepSize::Step,
                    };
                    stepping.step(sign, size, window, cx)
                });
                let el = node(part_id(&self.id, name), Role::Button).aria_label(label);
                let el = match inert {
                    true => el,
                    false => {
                        let input = input.clone();
                        el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            focus_input(&input, window, cx)
                        })
                    }
                };
                let el = hold_to_repeat(el, &hold, inert, on_step);
                let el = match locked {
                    true => el,
                    false => {
                        let (up, out) = (wiring.clone(), wiring.clone());
                        el.on_mouse_up(MouseButton::Left, move |_, window, cx| {
                            up.settle(window, cx)
                        })
                        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                            out.settle(window, cx)
                        })
                    }
                };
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
    let live = !snap.disabled && !snap.read_only;
    el.flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(theme.size.control_sm - theme.space.xs)
        .rounded(theme.radius.sm)
        .text_color(theme.color.text_muted)
        .when(live, |el| {
            el.hover(move |el| el.bg(hover))
                .active(move |el| el.bg(pressed))
        })
}
