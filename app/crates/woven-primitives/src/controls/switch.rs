use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::controls::support::{RenderFn, by_enter, focusable, render_fn};
use crate::foundation::a11y::{labelled, node, toggled};
use crate::foundation::bind::{Controlled, keyed};
use crate::foundation::focus::focus_handle;
use crate::foundation::modality::focus_ring;
use crate::foundation::motion::{Glide, glide};
use crate::foundation::press::{OnPress, hit_slop_layer, pressable};
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchPart {
    Track,
    Thumb,
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SwitchSnapshot {
    pub checked: bool,
    pub disabled: bool,
    pub read_only: bool,
    pub progress: f32,
}

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: Controlled<bool>,
    label: Option<SharedString>,
    description: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    hit_slop: Pixels,
    render: Option<RenderFn<SwitchSnapshot>>,
    styling: Styling<SwitchSnapshot, SwitchPart>,
}

impl_primitive!(Switch {
    snapshot: SwitchSnapshot,
    part: SwitchPart
});

impl Switch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: Controlled::new(false),
            label: None,
            description: None,
            disabled: false,
            read_only: false,
            hit_slop: Pixels::ZERO,
            render: None,
            styling: Styling::new(),
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = self.checked.value(checked);
        self
    }

    pub fn default_checked(mut self, checked: bool) -> Self {
        self.checked = self.checked.default_value(checked);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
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
        f: impl Fn(&SwitchSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render = Some(render_fn(f));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bound = self.checked.bind(&self.id, window, cx);
        let checked = *bound.get();
        let motion = keyed(&self.id, "glide", window, cx, |_, _| Glide::new());
        let progress = glide(&motion, if checked { 1. } else { 0. }, window, cx);
        let snap = SwitchSnapshot {
            checked,
            disabled: self.disabled,
            read_only: self.read_only,
            progress,
        };
        let focus = focus_handle(&self.id, window, cx);
        let flip: OnPress = Rc::new(move |click, window, cx| {
            if by_enter(click) {
                return;
            }
            let next = !bound.latest(cx);
            bound.set(next, window, cx);
        });
        let root = node(self.id.clone(), Role::Switch).aria_toggled(toggled(Some(snap.checked)));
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
        let thumb = self.styling.part(
            SwitchPart::Thumb,
            div().id(part_id(&self.id, "thumb")),
            &snap,
            themed_thumb,
            window,
            cx,
        );
        let track = self
            .styling
            .part(
                SwitchPart::Track,
                div().id(part_id(&self.id, "track")),
                &snap,
                themed_track,
                window,
                cx,
            )
            .child(thumb);
        let label = self.label.map(|label| {
            self.styling
                .part(
                    SwitchPart::Label,
                    div().id(part_id(&self.id, "label")),
                    &snap,
                    themed_label,
                    window,
                    cx,
                )
                .child(label)
        });
        root.child(track).children(label)
    }
}

fn themed_root(el: Stateful<Div>, snap: &SwitchSnapshot, theme: &Theme) -> Stateful<Div> {
    focus_ring(el, theme)
        .flex()
        .flex_none()
        .items_center()
        .gap(theme.space.md)
        .rounded(theme.radius.full)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
        .when(snap.disabled, |el| el.opacity(0.45))
}

fn themed_track(el: Stateful<Div>, snap: &SwitchSnapshot, theme: &Theme) -> Stateful<Div> {
    let bg = match snap.checked {
        true => theme.color.accent,
        false => theme.color.border_strong,
    };
    el.flex()
        .flex_none()
        .items_center()
        .w(theme.size.switch_width)
        .h(theme.size.switch_height)
        .p(theme.space.xxs)
        .rounded(theme.radius.full)
        .bg(bg)
}

fn themed_thumb(el: Stateful<Div>, snap: &SwitchSnapshot, theme: &Theme) -> Stateful<Div> {
    let side = theme.size.switch_height - theme.space.xxs * 2.;
    let travel = theme.size.switch_width - theme.size.switch_height;
    el.flex_none()
        .size(side)
        .ml(travel * snap.progress)
        .rounded(theme.radius.full)
        .bg(theme.color.surface_raised)
        .shadow(theme.shadow.popup.clone())
}

fn themed_label(el: Stateful<Div>, _: &SwitchSnapshot, _: &Theme) -> Stateful<Div> {
    el.flex().items_center()
}
