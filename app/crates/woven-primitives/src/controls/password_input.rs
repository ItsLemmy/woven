use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, Div, ElementId, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, div,
};

use crate::controls::field::{
    Chrome, FieldProps, ShakeProps, error_shake, label_part, note_parts, nudge, themed_description,
    themed_error, themed_label, themed_root,
};
use crate::controls::support::{RenderFn, render_fn};
use crate::controls::text_field::{InputConfig, configure, focus_on_click, input_box};
use crate::foundation::a11y::{node, toggled};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::focus::keyed_focus;
use crate::foundation::modality::focus_ring;
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::text::TextHooks;
use crate::text::keyed_input;
use crate::text::wire_text;
use crate::text::{TextInput, TextMode};

pub const DEFAULT_MASK: char = '•';

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reveal {
    #[default]
    Toggle,
    Hold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordInputPart {
    Label,
    Input,
    Toggle,
    Description,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PasswordInputSnapshot {
    pub focused: bool,
    pub empty: bool,
    pub revealed: bool,
    pub holding: bool,
    pub reveal: Reveal,
    pub disabled: bool,
    pub read_only: bool,
    pub invalid: bool,
    pub required: bool,
}

#[derive(IntoElement)]
pub struct PasswordInput {
    id: ElementId,
    state: Option<Entity<TextInput>>,
    props: FieldProps,
    shake: ShakeProps,
    placeholder: Option<SharedString>,
    mask: char,
    max_len: Option<usize>,
    read_only: bool,
    revealed: Controlled<bool>,
    reveal: Reveal,
    hooks: TextHooks,
    render_toggle: Option<RenderFn<PasswordInputSnapshot>>,
    styling: Styling<PasswordInputSnapshot, PasswordInputPart>,
}

impl_primitive!(PasswordInput {
    snapshot: PasswordInputSnapshot,
    part: PasswordInputPart
});

impl PasswordInput {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: None,
            props: FieldProps::default(),
            shake: ShakeProps::default(),
            placeholder: None,
            mask: DEFAULT_MASK,
            max_len: None,
            read_only: false,
            revealed: Controlled::new(false),
            reveal: Reveal::Toggle,
            hooks: TextHooks::default(),
            render_toggle: None,
            styling: Styling::new(),
        }
    }

    pub fn state(mut self, input: &Entity<TextInput>) -> Self {
        self.state = Some(input.clone());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.props.description = Some(description.into());
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.props.error = Some(error.into());
        self.props.invalid = true;
        self
    }

    pub fn shake_on_error(mut self, shake: bool) -> Self {
        self.shake.on_error = shake;
        self
    }

    pub fn shake_nonce(mut self, nonce: u64) -> Self {
        self.shake.nonce = nonce;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.props.invalid = invalid;
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.props.required = required;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.props.disabled = disabled;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn max_len(mut self, max_len: usize) -> Self {
        self.max_len = Some(max_len);
        self
    }

    pub fn mask(mut self, mask: char) -> Self {
        self.mask = mask;
        self
    }

    pub fn revealed(mut self, revealed: bool) -> Self {
        self.revealed = self.revealed.value(revealed);
        self
    }

    pub fn default_revealed(mut self, revealed: bool) -> Self {
        self.revealed = self.revealed.default_value(revealed);
        self
    }

    pub fn on_reveal_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.revealed = self.revealed.on_change(f);
        self
    }

    pub fn reveal(mut self, reveal: Reveal) -> Self {
        self.reveal = reveal;
        self
    }

    pub fn on_change(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.hooks.on_change = Some(Rc::new(f));
        self
    }

    pub fn on_submit(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.hooks.on_submit = Some(Rc::new(f));
        self
    }

    pub fn on_cancel(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.hooks.on_cancel = Some(Rc::new(f));
        self
    }

    pub fn on_blur(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.hooks.on_blur = Some(Rc::new(f));
        self
    }

    pub fn render_toggle<E: IntoElement>(
        mut self,
        f: impl Fn(&PasswordInputSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_toggle = Some(render_fn(f));
        self
    }
}

struct Holding(bool);

#[derive(Clone)]
struct Revealer {
    input: Entity<TextInput>,
    bound: Bound<bool>,
    holding: Entity<Holding>,
}

impl Revealer {
    fn composing(&self, cx: &App) -> bool {
        self.input.read(cx).composing()
    }

    fn flip(&self, window: &mut Window, cx: &mut App) {
        if self.composing(cx) {
            return;
        }
        let next = !self.bound.latest(cx);
        self.bound.set(next, window, cx);
    }

    fn hold(&self, window: &mut Window, cx: &mut App) {
        if self.composing(cx) || self.bound.latest(cx) {
            return;
        }
        self.holding.update(cx, |holding, cx| {
            holding.0 = true;
            cx.notify();
        });
        self.bound.set(true, window, cx);
    }

    fn let_go(&self, window: &mut Window, cx: &mut App) {
        if !self.holding.read(cx).0 {
            return;
        }
        self.holding.update(cx, |holding, cx| {
            holding.0 = false;
            cx.notify();
        });
        self.bound.set(false, window, cx);
    }
}

fn toggle_wiring(
    el: Stateful<Div>,
    revealer: Revealer,
    reveal: Reveal,
    disabled: bool,
    cx: &App,
) -> Stateful<Div> {
    let el = el.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
    if disabled {
        return el;
    }
    let pressed = revealer.clone();
    let press: OnPress = Rc::new(move |click, window, cx| {
        if reveal == Reveal::Hold && !matches!(click, ClickEvent::Keyboard(_)) {
            return;
        }
        pressed.flip(window, cx);
    });
    let el = pressable(el, false, None, press, cx);
    if reveal == Reveal::Toggle {
        return el;
    }
    let (down, up, out) = (revealer.clone(), revealer.clone(), revealer);
    el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
        down.hold(window, cx)
    })
    .on_mouse_up(MouseButton::Left, move |_, window, cx| {
        up.let_go(window, cx)
    })
    .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
        out.let_go(window, cx)
    })
}

impl RenderOnce for PasswordInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = keyed_input(&self.id, self.state.as_ref(), window, cx);
        let bound = self.revealed.bind(&self.id, window, cx);
        let revealed = *bound.get();
        configure(
            &input,
            InputConfig {
                label: self.props.aria_label(),
                placeholder: self.placeholder.clone(),
                mask: (!revealed).then_some(self.mask),
                mode: TextMode::SingleLine,
                max_len: self.max_len,
                disabled: self.props.disabled,
                read_only: self.read_only,
            },
            cx,
        );
        wire_text(&self.id, &input, self.hooks, window, cx);
        let holding = keyed(&self.id, "holding", window, cx, |_, _| Holding(false));
        let (focused, empty) = {
            let state = input.read(cx);
            (state.is_focused(window), state.text().is_empty())
        };
        let snap = PasswordInputSnapshot {
            focused,
            empty,
            revealed,
            holding: holding.read(cx).0,
            reveal: self.reveal,
            disabled: self.props.disabled,
            read_only: self.read_only,
            invalid: self.props.invalid,
            required: self.props.required,
        };
        let role = match revealed {
            true => Role::TextInput,
            false => Role::PasswordInput,
        };
        let root = node(self.id.clone(), role)
            .when_some(self.props.aria_label(), |el, label| el.aria_label(label))
            .when_some(self.props.aria_description(), |el, text| {
                el.aria_description(text)
            })
            .when_some(self.placeholder.clone(), |el, text| {
                el.aria_placeholder(text)
            });
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let chrome = Chrome {
            id: &self.id,
            styling: &self.styling,
            snap: &snap,
            props: &self.props,
        };
        let label = label_part(&chrome, PasswordInputPart::Label, themed_label, window, cx)
            .map(|label| focus_on_click(label, &input));
        let (description, error) = note_parts(
            &chrome,
            (PasswordInputPart::Description, PasswordInputPart::Error),
            (themed_description, themed_error),
            window,
            cx,
        );
        let focus = keyed_focus(&self.id, "toggle-focus", window, cx).tab_stop(true);
        let name = match revealed {
            true => "Hide password",
            false => "Show password",
        };
        let toggle = node(part_id(&self.id, "toggle"), Role::Button)
            .aria_label(name)
            .aria_toggled(toggled(Some(revealed)));
        let toggle = match self.props.disabled {
            true => toggle,
            false => toggle.track_focus(&focus).focus_from_keys_only(),
        };
        let revealer = Revealer {
            input: input.clone(),
            bound,
            holding,
        };
        let toggle = toggle_wiring(toggle, revealer, self.reveal, self.props.disabled, cx);
        let toggle = self.styling.part(
            PasswordInputPart::Toggle,
            toggle,
            &snap,
            themed_toggle,
            window,
            cx,
        );
        let toggle = match &self.render_toggle {
            Some(render) => toggle.child(render(&snap, window, cx)),
            None => toggle.child(match revealed {
                true => "Hide",
                false => "Show",
            }),
        };
        let offset = error_shake(&self.id, &self.props, self.shake, window, cx);
        let field = div().id(part_id(&self.id, "input"));
        let field = focus_on_click(field, &input);
        let field = self
            .styling
            .part(
                PasswordInputPart::Input,
                field,
                &snap,
                themed_input,
                window,
                cx,
            )
            .child(div().flex_1().min_w_0().child(input))
            .child(toggle);
        root.children(label)
            .child(nudge(field, offset))
            .children(description)
            .children(error)
    }
}

fn themed_input(el: Stateful<Div>, snap: &PasswordInputSnapshot, theme: &Theme) -> Stateful<Div> {
    input_box(el, snap.focused, snap.invalid, snap.disabled, false, theme).pr(theme.space.xs)
}

fn themed_toggle(el: Stateful<Div>, snap: &PasswordInputSnapshot, theme: &Theme) -> Stateful<Div> {
    let hover = theme.color.hover;
    focus_ring(el, theme)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(theme.size.control_sm)
        .px(theme.space.sm)
        .rounded(theme.radius.sm)
        .text_size(theme.text.sm)
        .font_weight(theme.text.medium)
        .text_color(theme.color.text_muted)
        .when(!snap.disabled, |el| {
            el.cursor_pointer().hover(move |el| el.bg(hover))
        })
        .when(snap.revealed, |el| el.text_color(theme.color.accent))
}
