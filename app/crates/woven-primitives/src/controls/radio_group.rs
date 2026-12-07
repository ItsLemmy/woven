use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::controls::support::{Choice, RenderFn, by_enter, render_fn, roving, roving_handle};
use crate::foundation::a11y::{in_set, labelled, node, orientation, toggled};
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::{Bound, Controlled};
use crate::foundation::collection::Key;
use crate::foundation::modality::focus_ring;
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::roving::Rove;
use crate::foundation::roving::RovingFocus;
use crate::foundation::roving::focus_key;
use crate::foundation::roving::rove;
use crate::foundation::styling::item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioGroupPart {
    Item,
    Indicator,
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RadioItem {
    pub key: Key,
    pub label: SharedString,
    pub checked: bool,
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RadioGroupSnapshot {
    pub value: Option<Key>,
    pub disabled: bool,
    pub horizontal: bool,
    pub item: Option<RadioItem>,
}

#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    choices: Vec<Choice>,
    value: Controlled<Option<Key>>,
    label: Option<SharedString>,
    description: Option<SharedString>,
    horizontal: bool,
    disabled: bool,
    read_only: bool,
    render_item: Option<RenderFn<RadioGroupSnapshot>>,
    styling: Styling<RadioGroupSnapshot, RadioGroupPart>,
}

impl_primitive!(RadioGroup {
    snapshot: RadioGroupSnapshot,
    part: RadioGroupPart
});

impl RadioGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            choices: Vec::new(),
            value: Controlled::new(None),
            label: None,
            description: None,
            horizontal: false,
            disabled: false,
            read_only: false,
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

    pub fn on_change(mut self, f: impl Fn(&Option<Key>, &mut Window, &mut App) + 'static) -> Self {
        self.value = self.value.on_change(f);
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

    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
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

    pub fn render_item<E: IntoElement>(
        mut self,
        f: impl Fn(&RadioGroupSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_item = Some(render_fn(f));
        self
    }
}

fn select_to(
    roving: &Entity<RovingFocus>,
    bound: Option<&Bound<Option<Key>>>,
    to: Rove,
    window: &mut Window,
    cx: &mut App,
) {
    if let (Some(key), Some(bound)) = (rove(roving, |roving| to.pick(roving), window, cx), bound) {
        bound.set(Some(key), window, cx);
    }
}

fn arrow<A: gpui::Action>(
    el: Stateful<Div>,
    roving: &Entity<RovingFocus>,
    bound: Option<&Bound<Option<Key>>>,
    to: Rove,
) -> Stateful<Div> {
    let (roving, bound) = (roving.clone(), bound.cloned());
    el.on_action(move |_: &A, window, cx| select_to(&roving, bound.as_ref(), to, window, cx))
}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bound = self.value.bind(&self.id, window, cx);
        let value = bound.get().clone();
        let selected = value
            .as_ref()
            .filter(|key| self.choices.iter().any(|choice| &choice.key == *key));
        let roving = roving(&self.id, &self.choices, self.disabled, selected, window, cx);
        let snap = RadioGroupSnapshot {
            value: value.clone(),
            disabled: self.disabled,
            horizontal: self.horizontal,
            item: None,
        };
        let root = node(self.id.clone(), Role::RadioGroup).key_context(WP_ROVING);
        let root = labelled(root, self.label, self.description);
        let root = orientation(root, !self.horizontal);
        let selects = (!self.read_only).then_some(&bound);
        let root = arrow::<MoveUp>(root, &roving, selects, Rove::Step(-1));
        let root = arrow::<MoveLeft>(root, &roving, selects, Rove::Step(-1));
        let root = arrow::<MoveDown>(root, &roving, selects, Rove::Step(1));
        let root = arrow::<MoveRight>(root, &roving, selects, Rove::Step(1));
        let root = arrow::<MoveFirst>(root, &roving, selects, Rove::First);
        let root = arrow::<MoveLast>(root, &roving, selects, Rove::Last);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let size = self.choices.len();
        let items: Vec<Stateful<Div>> = (self.choices.iter().enumerate())
            .map(|(index, choice)| {
                let disabled = self.disabled || choice.disabled;
                let checked = value.as_ref() == Some(&choice.key);
                let snap = RadioGroupSnapshot {
                    item: Some(RadioItem {
                        key: choice.key.clone(),
                        label: choice.label.clone(),
                        checked,
                        disabled,
                    }),
                    ..snap.clone()
                };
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
                let el =
                    self.styling
                        .part(RadioGroupPart::Item, el, &snap, themed_item, window, cx);
                if let Some(render) = &self.render_item {
                    return el.child(render(&snap, window, cx));
                }
                let indicator = self.styling.part(
                    RadioGroupPart::Indicator,
                    div().id(part_id(&id, "indicator")),
                    &snap,
                    themed_indicator,
                    window,
                    cx,
                );
                let label = self
                    .styling
                    .part(
                        RadioGroupPart::Label,
                        div().id(part_id(&id, "label")),
                        &snap,
                        |el, _, _| el,
                        window,
                        cx,
                    )
                    .child(choice.label.clone());
                el.child(indicator).child(label)
            })
            .collect();
        root.children(items)
    }
}

fn themed_root(el: Stateful<Div>, snap: &RadioGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .gap(theme.space.md)
        .when(!snap.horizontal, |el| el.flex_col())
        .when(snap.horizontal, |el| el.flex_wrap())
}

fn themed_item(el: Stateful<Div>, snap: &RadioGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    let disabled = snap.item.as_ref().is_some_and(|item| item.disabled);
    focus_ring(el, theme)
        .flex()
        .items_center()
        .gap(theme.space.md)
        .rounded(theme.radius.sm)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
        .when(disabled, |el| el.opacity(0.45))
}

fn themed_indicator(el: Stateful<Div>, snap: &RadioGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    let checked = snap.item.as_ref().is_some_and(|item| item.checked);
    let (border, width) = match checked {
        true => (theme.color.accent, theme.size.indicator * 0.3),
        false => (theme.color.border_strong, theme.size.hairline),
    };
    el.flex_none()
        .size(theme.size.indicator)
        .rounded_full()
        .border(width)
        .border_color(border)
        .bg(theme.color.surface_raised)
}
