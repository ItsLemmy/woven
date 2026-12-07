use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::controls::support::{
    Choice, ControlSize, RenderFn, arrow, by_enter, render_fn, roving, roving_handle,
};
use crate::foundation::a11y::{in_set, labelled, node, orientation, toggled};
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::{Controlled, keyed};
use crate::foundation::collection::Key;
use crate::foundation::modality::focus_ring_inset;
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::roving::{Rove, focus_key};
use crate::foundation::slide::{Slide, slide};
use crate::foundation::styling::{Styling, item_id, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentedControlPart {
    Item,
    Indicator,
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentedItem {
    pub key: Key,
    pub label: SharedString,
    pub selected: bool,
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentedControlSnapshot {
    pub value: Option<Key>,
    pub disabled: bool,
    pub read_only: bool,
    pub vertical: bool,
    pub rtl: bool,
    pub size: ControlSize,
    pub item: Option<SegmentedItem>,
}

#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    choices: Vec<Choice>,
    value: Controlled<Option<Key>>,
    label: Option<SharedString>,
    vertical: bool,
    rtl: bool,
    looping: bool,
    disabled: bool,
    read_only: bool,
    size: ControlSize,
    gliding: Option<bool>,
    render_item: Option<RenderFn<SegmentedControlSnapshot>>,
    styling: Styling<SegmentedControlSnapshot, SegmentedControlPart>,
}

impl_primitive!(SegmentedControl {
    snapshot: SegmentedControlSnapshot,
    part: SegmentedControlPart
});

impl SegmentedControl {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            choices: Vec::new(),
            value: Controlled::new(None),
            label: None,
            vertical: false,
            rtl: false,
            looping: true,
            disabled: false,
            read_only: false,
            size: ControlSize::Md,
            gliding: None,
            render_item: None,
            styling: Styling::new(),
        }
    }

    pub fn item(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.choices.push(Choice::new(key, label, false));
        self
    }

    pub fn item_disabled(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.choices.push(Choice::new(key, label, true));
        self
    }

    pub fn value(mut self, value: Option<Key>) -> Self {
        self.value = self.value.value(value);
        self
    }

    pub fn default_value(mut self, value: Option<Key>) -> Self {
        self.value = self.value.default_value(value);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.value = self.value.on_change(move |value, window, cx| {
            if let Some(key) = value {
                f(key, window, cx)
            }
        });
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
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

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn gliding(mut self, gliding: bool) -> Self {
        self.gliding = Some(gliding);
        self
    }

    pub fn render_item<E: IntoElement>(
        mut self,
        f: impl Fn(&SegmentedControlSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_item = Some(render_fn(f));
        self
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bound = self.value.bind(&self.id, window, cx);
        let value = bound.get().clone();
        let selected = (value.as_ref())
            .filter(|key| self.choices.iter().any(|choice| &choice.key == *key))
            .cloned();
        let roving = roving(
            &self.id,
            &self.choices,
            self.disabled,
            selected.as_ref(),
            window,
            cx,
        );
        let snap = SegmentedControlSnapshot {
            value: value.clone(),
            disabled: self.disabled,
            read_only: self.read_only,
            vertical: self.vertical,
            rtl: self.rtl,
            size: self.size,
            item: None,
        };
        let item_snap = |choice: &Choice| SegmentedControlSnapshot {
            item: Some(SegmentedItem {
                key: choice.key.clone(),
                label: choice.label.clone(),
                selected: selected.as_ref() == Some(&choice.key),
                disabled: self.disabled || choice.disabled,
            }),
            ..snap.clone()
        };
        let sliding = self.gliding.unwrap_or(self.styling.themed()).then(|| {
            let keys: Vec<Key> = self.choices.iter().map(|c| c.key.clone()).collect();
            let state = keyed(&self.id, "slide", window, cx, |_, _| Slide::new());
            slide(&state, &keys, selected.as_ref(), self.vertical, window, cx)
                .named(part_id(&self.id, "glide"))
        });
        let resting = sliding.as_ref().is_none_or(|s| s.ghost().is_none());
        let step = Rove::Step as fn(isize) -> Rove;
        let step = match self.looping {
            true => step,
            false => Rove::Clamp,
        };
        let (back, forward) = match self.rtl && !self.vertical {
            true => (step(1), step(-1)),
            false => (step(-1), step(1)),
        };
        let root = node(self.id.clone(), Role::RadioGroup).key_context(WP_ROVING);
        let root = labelled(root, self.label, None);
        let root = orientation(root, self.vertical);
        let selects = (!self.read_only).then_some(&bound);
        let root = match self.vertical {
            true => {
                let root = arrow::<MoveUp>(root, &roving, selects, step(-1));
                arrow::<MoveDown>(root, &roving, selects, step(1))
            }
            false => {
                let root = arrow::<MoveLeft>(root, &roving, selects, back);
                arrow::<MoveRight>(root, &roving, selects, forward)
            }
        };
        let root = arrow::<MoveFirst>(root, &roving, selects, Rove::First);
        let root = arrow::<MoveLast>(root, &roving, selects, Rove::Last);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let ghost = (sliding.as_ref())
            .and_then(|s| s.ghost_box())
            .zip(
                self.choices
                    .iter()
                    .find(|c| selected.as_ref() == Some(&c.key)),
            )
            .map(|(ghost, choice)| {
                let snap = item_snap(choice);
                let indicator = self.styling.part(
                    SegmentedControlPart::Indicator,
                    div().id(part_id(&self.id, "indicator")),
                    &snap,
                    themed_indicator,
                    window,
                    cx,
                );
                ghost.child(indicator)
            });
        let size = self.choices.len();
        let items: Vec<Stateful<Div>> = (self.choices.iter().enumerate())
            .map(|(index, choice)| {
                let snap = item_snap(choice);
                let item = snap.item.as_ref().expect("an item snapshot");
                let (checked, disabled) = (item.selected, item.disabled);
                let (bound, moves, key) = (bound.clone(), roving.clone(), choice.key.clone());
                let read_only = self.read_only;
                let press: OnPress = Rc::new(move |click, window, cx| {
                    if by_enter(click) {
                        return;
                    }
                    focus_key(&moves, &key, window, cx);
                    if !read_only {
                        bound.set(Some(key.clone()), window, cx);
                    }
                });
                let id = item_id(&self.id, &choice.key);
                let el = node(id.clone(), Role::RadioButton)
                    .aria_toggled(toggled(Some(checked)))
                    .aria_label(choice.label.clone());
                let el = in_set(el, index, size);
                let el = match disabled {
                    true => el,
                    false => el.track_focus(&roving_handle(&roving, &choice.key, cx)),
                };
                let el = pressable(el, disabled, None, press, cx);
                let el = self.styling.part(
                    SegmentedControlPart::Item,
                    el,
                    &snap,
                    themed_item,
                    window,
                    cx,
                );
                let el = el.children(sliding.as_ref().map(|s| s.item(&choice.key)));
                if let Some(render) = &self.render_item {
                    return el.child(render(&snap, window, cx));
                }
                let indicator = (checked && resting).then(|| {
                    self.styling.part(
                        SegmentedControlPart::Indicator,
                        div().id(part_id(&self.id, "indicator")),
                        &snap,
                        themed_indicator,
                        window,
                        cx,
                    )
                });
                let label = self
                    .styling
                    .part(
                        SegmentedControlPart::Label,
                        div().id(part_id(&id, "label")),
                        &snap,
                        themed_label,
                        window,
                        cx,
                    )
                    .child(choice.label.clone());
                el.children(indicator).child(label)
            })
            .collect();
        root.children(ghost)
            .children(items)
            .children(sliding.map(|s| s.frame()))
    }
}

fn themed_root(el: Stateful<Div>, snap: &SegmentedControlSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .gap(theme.space.xxs)
        .p(theme.space.xxs)
        .rounded(theme.radius.md)
        .bg(theme.color.hover)
        .text_size(snap.size.text(theme))
        .when(snap.vertical, |el| el.flex_col())
        .when(!snap.vertical && snap.rtl, |el| el.flex_row_reverse())
        .when(snap.disabled, |el| el.opacity(0.45))
}

fn themed_item(el: Stateful<Div>, snap: &SegmentedControlSnapshot, theme: &Theme) -> Stateful<Div> {
    let item = snap.item.as_ref();
    let (selected, disabled) = item.map_or((false, false), |i| (i.selected, i.disabled));
    let item_disabled = disabled && !snap.disabled;
    focus_ring_inset(el, theme)
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(snap.size.height(theme) - theme.space.xxs * 2.)
        .px(snap.size.pad(theme))
        .rounded(theme.radius.sm)
        .text_color(match (disabled, selected) {
            (true, _) => theme.color.text_disabled,
            (false, true) => theme.color.text,
            (false, false) => theme.color.text_muted,
        })
        .when(selected, |el| el.font_weight(theme.text.medium))
        .when(item_disabled, |el| el.opacity(0.45))
        .when(!disabled && !selected && !snap.read_only, |el| {
            let text = theme.color.text;
            el.cursor_pointer().hover(move |s| s.text_color(text))
        })
}

fn themed_indicator(
    el: Stateful<Div>,
    _: &SegmentedControlSnapshot,
    theme: &Theme,
) -> Stateful<Div> {
    el.absolute()
        .inset_0()
        .rounded(theme.radius.sm)
        .bg(theme.color.surface_raised)
        .shadow(theme.shadow.popup.clone())
}

fn themed_label(el: Stateful<Div>, _: &SegmentedControlSnapshot, _: &Theme) -> Stateful<Div> {
    el.relative().flex().items_center()
}
