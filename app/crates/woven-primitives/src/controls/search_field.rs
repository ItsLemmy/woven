use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::controls::text_field::{InputConfig, configure, focus_on_click, input_box};
use crate::foundation::a11y::node;
use crate::foundation::bind::Callback;
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::text::TextHooks;
use crate::text::focus_input;
use crate::text::keyed_input;
use crate::text::keys::Cancel;
use crate::text::wire_text;
use crate::text::{TextInput, TextMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchFieldPart {
    Input,
    Icon,
    Clear,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchFieldSnapshot {
    pub focused: bool,
    pub empty: bool,
    pub disabled: bool,
}

#[derive(IntoElement)]
pub struct SearchField {
    id: ElementId,
    state: Option<Entity<TextInput>>,
    label: SharedString,
    placeholder: Option<SharedString>,
    disabled: bool,
    hooks: TextHooks,
    on_clear: Option<Callback<SharedString>>,
    styling: Styling<SearchFieldSnapshot, SearchFieldPart>,
}

impl_primitive!(SearchField {
    snapshot: SearchFieldSnapshot,
    part: SearchFieldPart
});

impl SearchField {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: None,
            label: "Search".into(),
            placeholder: None,
            disabled: false,
            hooks: TextHooks::default(),
            on_clear: None,
            styling: Styling::new(),
        }
    }

    pub fn state(mut self, input: &Entity<TextInput>) -> Self {
        self.state = Some(input.clone());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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

    pub fn on_clear(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f));
        self
    }
}

fn clear(
    input: &Entity<TextInput>,
    on_clear: &Option<Callback<SharedString>>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if input.read(cx).text().is_empty() {
        return false;
    }
    let before = SharedString::from(input.read(cx).text().to_string());
    let cleared = input.update(cx, |input, cx| input.set_text("", window, cx));
    if cleared && let Some(on_clear) = on_clear {
        on_clear(&before, window, cx);
    }
    cleared
}

impl RenderOnce for SearchField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = keyed_input(&self.id, self.state.as_ref(), window, cx);
        configure(
            &input,
            InputConfig {
                label: Some(self.label.clone()),
                placeholder: self.placeholder.clone(),
                mask: None,
                mode: TextMode::SingleLine,
                max_len: None,
                disabled: self.disabled,
                read_only: false,
            },
            cx,
        );
        wire_text(&self.id, &input, self.hooks, window, cx);
        let (focused, empty) = {
            let state = input.read(cx);
            (state.is_focused(window), state.text().is_empty())
        };
        let snap = SearchFieldSnapshot {
            focused,
            empty,
            disabled: self.disabled,
        };
        let escape = (input.clone(), self.on_clear.clone());
        let root = node(self.id.clone(), Role::SearchInput)
            .aria_label(self.label.clone())
            .when_some(self.placeholder.clone(), |el, text| {
                el.aria_placeholder(text)
            })
            .on_action(move |_: &Cancel, window, cx| {
                if !clear(&escape.0, &escape.1, window, cx) {
                    cx.propagate();
                }
            });
        let root = focus_on_click(root, &input);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let icon = self
            .styling
            .part(
                SearchFieldPart::Icon,
                div().id(part_id(&self.id, "icon")),
                &snap,
                themed_icon,
                window,
                cx,
            )
            .child("⌕");
        let clear_button = (!snap.empty && !self.disabled).then(|| {
            let (input, on_clear) = (input.clone(), self.on_clear.clone());
            let press: OnPress = Rc::new(move |_, window, cx| {
                clear(&input, &on_clear, window, cx);
                focus_input(&input, window, cx);
            });
            let el = node(part_id(&self.id, "clear"), Role::Button).aria_label("Clear search");
            let el = pressable(el, false, None, press, cx);
            self.styling
                .part(SearchFieldPart::Clear, el, &snap, themed_clear, window, cx)
                .child("×")
        });
        let field = self
            .styling
            .part(
                SearchFieldPart::Input,
                div().id(part_id(&self.id, "input")),
                &snap,
                themed_input,
                window,
                cx,
            )
            .child(icon)
            .child(div().flex_1().min_w_0().child(input))
            .children(clear_button);
        root.child(field)
    }
}

fn themed_root(el: Stateful<Div>, _: &SearchFieldSnapshot, _: &Theme) -> Stateful<Div> {
    el.flex().flex_col()
}

fn themed_input(el: Stateful<Div>, snap: &SearchFieldSnapshot, theme: &Theme) -> Stateful<Div> {
    input_box(el, snap.focused, false, snap.disabled, false, theme).rounded(theme.radius.full)
}

fn themed_icon(el: Stateful<Div>, _: &SearchFieldSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .items_center()
        .text_color(theme.color.text_muted)
        .text_size(theme.text.lg)
}

fn themed_clear(el: Stateful<Div>, _: &SearchFieldSnapshot, theme: &Theme) -> Stateful<Div> {
    let hover = theme.color.hover;
    el.flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(theme.size.icon)
        .rounded(theme.radius.full)
        .text_color(theme.color.text_muted)
        .hover(move |el| el.bg(hover))
}
