use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::controls::field::{
    Chrome, FieldProps, ShakeProps, dimmed, error_shake, label_part, note_parts, nudge,
    themed_description, themed_error, themed_label, themed_root,
};
use crate::foundation::a11y::node;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::text::TextHooks;
use crate::text::focus_input;
use crate::text::keyed_input;
use crate::text::wire_text;
use crate::text::{TextInput, TextMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldPart {
    Label,
    Input,
    Prefix,
    Suffix,
    Description,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextFieldSnapshot {
    pub focused: bool,
    pub empty: bool,
    pub disabled: bool,
    pub read_only: bool,
    pub invalid: bool,
    pub required: bool,
    pub multiline: bool,
}

#[derive(IntoElement)]
pub struct TextField {
    id: ElementId,
    state: Option<Entity<TextInput>>,
    props: FieldProps,
    shake: ShakeProps,
    placeholder: Option<SharedString>,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    mask: Option<char>,
    mode: TextMode,
    max_len: Option<usize>,
    read_only: bool,
    hooks: TextHooks,
    styling: Styling<TextFieldSnapshot, TextFieldPart>,
}

impl_primitive!(TextField {
    snapshot: TextFieldSnapshot,
    part: TextFieldPart
});

impl TextField {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: None,
            props: FieldProps::default(),
            shake: ShakeProps::default(),
            placeholder: None,
            prefix: None,
            suffix: None,
            mask: None,
            mode: TextMode::SingleLine,
            max_len: None,
            read_only: false,
            hooks: TextHooks::default(),
            styling: Styling::new(),
        }
    }

    pub fn state(mut self, input: &Entity<TextInput>) -> Self {
        self.state = Some(input.clone());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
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

    pub fn required(mut self, required: bool) -> Self {
        self.props.required = required;
        self
    }

    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    pub fn mask(mut self, mask: char) -> Self {
        self.mask = Some(mask);
        self
    }

    pub fn multiline(mut self, multiline: bool) -> Self {
        self.mode = match multiline {
            true => TextMode::MultiLine { rows: None },
            false => TextMode::SingleLine,
        };
        self
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.mode = TextMode::MultiLine { rows: Some(rows) };
        self
    }

    pub fn max_len(mut self, max_len: usize) -> Self {
        self.max_len = Some(max_len);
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
}

pub(crate) struct InputConfig {
    pub label: Option<SharedString>,
    pub placeholder: Option<SharedString>,
    pub mask: Option<char>,
    pub mode: TextMode,
    pub max_len: Option<usize>,
    pub disabled: bool,
    pub read_only: bool,
}

pub(crate) fn configure(input: &Entity<TextInput>, config: InputConfig, cx: &mut App) {
    input.update(cx, |input, cx| {
        if let Some(placeholder) = config.placeholder {
            input.set_placeholder(placeholder, cx);
        }
        input.set_label(config.label, cx);
        input.set_mask(config.mask, cx);
        input.set_mode(config.mode, cx);
        input.set_disabled(config.disabled, cx);
        input.set_read_only(config.read_only, cx);
        if input.max_len() != config.max_len {
            input.set_max_len(config.max_len);
        }
    });
}

pub(crate) fn focus_on_click(el: Stateful<Div>, input: &Entity<TextInput>) -> Stateful<Div> {
    let input = input.clone();
    el.on_click(move |_, window, cx| focus_input(&input, window, cx))
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = keyed_input(&self.id, self.state.as_ref(), window, cx);
        configure(
            &input,
            InputConfig {
                label: self.props.aria_label(),
                placeholder: self.placeholder.clone(),
                mask: self.mask,
                mode: self.mode,
                max_len: self.max_len,
                disabled: self.props.disabled,
                read_only: self.read_only,
            },
            cx,
        );
        wire_text(&self.id, &input, self.hooks, window, cx);
        let (focused, empty) = {
            let state = input.read(cx);
            (state.is_focused(window), state.text().is_empty())
        };
        let snap = TextFieldSnapshot {
            focused,
            empty,
            disabled: self.props.disabled,
            read_only: self.read_only,
            invalid: self.props.invalid,
            required: self.props.required,
            multiline: self.mode != TextMode::SingleLine,
        };
        let root = node(self.id.clone(), Role::TextInput)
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
        let label = label_part(&chrome, TextFieldPart::Label, themed_label, window, cx)
            .map(|label| focus_on_click(label, &input));
        let (description, error) = note_parts(
            &chrome,
            (TextFieldPart::Description, TextFieldPart::Error),
            (themed_description, themed_error),
            window,
            cx,
        );
        let prefix = self.prefix.map(|prefix| {
            let el = div().id(part_id(&self.id, "prefix"));
            self.styling
                .part(TextFieldPart::Prefix, el, &snap, themed_affix, window, cx)
                .child(prefix)
        });
        let suffix = self.suffix.map(|suffix| {
            let el = div().id(part_id(&self.id, "suffix"));
            self.styling
                .part(TextFieldPart::Suffix, el, &snap, themed_affix, window, cx)
                .child(suffix)
        });
        let offset = error_shake(&self.id, &self.props, self.shake, window, cx);
        let field = div().id(part_id(&self.id, "input"));
        let field = focus_on_click(field, &input);
        let field = self
            .styling
            .part(TextFieldPart::Input, field, &snap, themed_input, window, cx)
            .children(prefix)
            .child(div().flex_1().min_w_0().child(input))
            .children(suffix);
        root.children(label)
            .child(nudge(field, offset))
            .children(description)
            .children(error)
    }
}

pub(crate) fn input_box(
    el: Stateful<Div>,
    focused: bool,
    invalid: bool,
    disabled: bool,
    multiline: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let border = match (invalid, focused) {
        (true, _) => theme.color.danger,
        (false, true) => theme.color.accent,
        (false, false) => theme.color.border_strong,
    };
    let el = el
        .flex()
        .gap(theme.space.sm)
        .px(theme.space.md)
        .rounded(theme.radius.md)
        .border(theme.size.hairline)
        .border_color(border)
        .bg(theme.color.surface_raised)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
        .cursor_text()
        .when(focused, |el| el.shadow(vec![theme.ring_shadow(false)]));
    let el = match multiline {
        true => el
            .items_start()
            .py(theme.space.sm)
            .min_h(theme.size.control),
        false => el.items_center().h(theme.size.control),
    };
    dimmed(el, disabled)
}

fn themed_input(el: Stateful<Div>, snap: &TextFieldSnapshot, theme: &Theme) -> Stateful<Div> {
    input_box(
        el,
        snap.focused,
        snap.invalid,
        snap.disabled,
        snap.multiline,
        theme,
    )
}

pub(crate) fn themed_affix<S>(el: Stateful<Div>, _: &S, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .text_color(theme.color.text_muted)
}
