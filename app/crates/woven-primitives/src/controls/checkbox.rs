use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, Window, div,
    transparent_black,
};

use crate::controls::support::{RenderFn, by_enter, focusable, render_fn};
use crate::foundation::a11y::{labelled, node};
use crate::foundation::bind::Controlled;
use crate::foundation::focus::focus_handle;
use crate::foundation::modality::focus_ring;
use crate::foundation::press::{OnPress, hit_slop_layer, pressable};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckboxPart {
    Indicator,
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CheckboxSnapshot {
    pub checked: Toggled,
    pub disabled: bool,
    pub read_only: bool,
}

pub fn next_toggled(current: Toggled) -> Toggled {
    match current {
        Toggled::True => Toggled::False,
        Toggled::False | Toggled::Mixed => Toggled::True,
    }
}

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: Controlled<Toggled>,
    label: Option<SharedString>,
    description: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    hit_slop: Pixels,
    render: Option<RenderFn<CheckboxSnapshot>>,
    styling: Styling<CheckboxSnapshot, CheckboxPart>,
}

impl_primitive!(Checkbox {
    snapshot: CheckboxSnapshot,
    part: CheckboxPart
});

impl Checkbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: Controlled::new(Toggled::False),
            label: None,
            description: None,
            disabled: false,
            read_only: false,
            hit_slop: Pixels::ZERO,
            render: None,
            styling: Styling::new(),
        }
    }

    pub fn checked(mut self, checked: Toggled) -> Self {
        self.checked = self.checked.value(checked);
        self
    }

    pub fn default_checked(mut self, checked: bool) -> Self {
        let value = if checked {
            Toggled::True
        } else {
            Toggled::False
        };
        self.checked = self.checked.default_value(value);
        self
    }

    pub fn indeterminate(mut self) -> Self {
        self.checked = self.checked.default_value(Toggled::Mixed);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Toggled, &mut Window, &mut App) + 'static) -> Self {
        self.checked = self.checked.on_change(f);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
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

    pub fn hit_slop(mut self, slop: Pixels) -> Self {
        self.hit_slop = slop;
        self
    }

    pub fn render<E: IntoElement>(
        mut self,
        f: impl Fn(&CheckboxSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render = Some(render_fn(f));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bound = self.checked.bind(&self.id, window, cx);
        let snap = CheckboxSnapshot {
            checked: *bound.get(),
            disabled: self.disabled,
            read_only: self.read_only,
        };
        let focus = focus_handle(&self.id, window, cx);
        let flip: OnPress = Rc::new(move |click, window, cx| {
            if by_enter(click) {
                return;
            }
            let next = next_toggled(bound.latest(cx));
            bound.set(next, window, cx);
        });
        let root = node(self.id.clone(), Role::CheckBox).aria_toggled(snap.checked);
        let root = labelled(root, self.label.clone(), self.description);
        let root = focusable(root, &focus, self.disabled);
        let inert = self.disabled || self.read_only;
        let root = pressable(root, inert, None, flip.clone(), cx);
        let root = match inert {
            true => root,
            false => hit_slop_layer(root, part_id(&self.id, "slop"), self.hit_slop, None, flip),
        };
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        if let Some(render) = self.render {
            return root.child(render(&snap, window, cx));
        }
        let mark = match snap.checked {
            Toggled::True => Some("✓"),
            Toggled::Mixed => Some("–"),
            Toggled::False => None,
        };
        let indicator = self
            .styling
            .part(
                CheckboxPart::Indicator,
                div().id(part_id(&self.id, "indicator")),
                &snap,
                themed_indicator,
                window,
                cx,
            )
            .children(mark);
        let label = self.label.map(|label| {
            self.styling
                .part(
                    CheckboxPart::Label,
                    div().id(part_id(&self.id, "label")),
                    &snap,
                    |el, _, _| el,
                    window,
                    cx,
                )
                .child(label)
        });
        root.child(indicator).children(label)
    }
}

fn themed_root(el: Stateful<Div>, snap: &CheckboxSnapshot, theme: &Theme) -> Stateful<Div> {
    focus_ring(el, theme)
        .flex()
        .flex_none()
        .items_center()
        .gap(theme.space.md)
        .rounded(theme.radius.sm)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
        .when(snap.disabled, |el| el.opacity(0.45))
}

fn themed_indicator(el: Stateful<Div>, snap: &CheckboxSnapshot, theme: &Theme) -> Stateful<Div> {
    let on = snap.checked != Toggled::False;
    let (bg, border) = match on {
        true => (theme.color.accent, theme.color.accent),
        false => (transparent_black(), theme.color.border_strong),
    };
    el.flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(theme.size.indicator)
        .rounded(theme.radius.sm)
        .border(theme.size.hairline)
        .border_color(border)
        .bg(bg)
        .text_color(theme.color.on_accent)
        .text_size(theme.text.xs)
        .font_weight(theme.text.strong)
}
