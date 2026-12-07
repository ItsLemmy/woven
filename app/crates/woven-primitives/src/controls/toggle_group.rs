use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
};

use crate::controls::support::{
    Choice, ControlSize, RenderFn, ordered, render_fn, roving, roving_handle,
};
use crate::controls::toggle::{ToggleSnapshot, themed_root as themed_toggle};
use crate::foundation::a11y::{in_set, node, orientation, toggled};
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::Controlled;
use crate::foundation::collection::Key;
use crate::foundation::press::{OnPress, pressable};
use crate::foundation::roving::Rove;
use crate::foundation::roving::focus_key;
use crate::foundation::roving::rove_on;
use crate::foundation::selection::SelectionMode;
use crate::foundation::styling::Styling;
use crate::foundation::styling::item_id;
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleGroupPart {
    Item,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToggleGroupItem {
    pub key: Key,
    pub label: SharedString,
    pub pressed: bool,
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToggleGroupSnapshot {
    pub mode: SelectionMode,
    pub pressed: usize,
    pub disabled: bool,
    pub vertical: bool,
    pub size: ControlSize,
    pub item: Option<ToggleGroupItem>,
}

#[derive(IntoElement)]
pub struct ToggleGroup {
    id: ElementId,
    choices: Vec<Choice>,
    values: Controlled<Vec<Key>>,
    mode: SelectionMode,
    label: Option<SharedString>,
    vertical: bool,
    rtl: bool,
    looping: bool,
    deselectable: bool,
    disabled: bool,
    size: ControlSize,
    render_item: Option<RenderFn<ToggleGroupSnapshot>>,
    styling: Styling<ToggleGroupSnapshot, ToggleGroupPart>,
}

impl_primitive!(ToggleGroup {
    snapshot: ToggleGroupSnapshot,
    part: ToggleGroupPart
});

impl ToggleGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            choices: Vec::new(),
            values: Controlled::new(Vec::new()),
            mode: SelectionMode::Single,
            label: None,
            vertical: false,
            rtl: false,
            looping: true,
            deselectable: true,
            disabled: false,
            size: ControlSize::default(),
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

    pub fn mode(mut self, mode: SelectionMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn multiple(self) -> Self {
        self.mode(SelectionMode::Multiple)
    }

    pub fn value(mut self, value: Option<Key>) -> Self {
        self.values = self.values.value(value.into_iter().collect());
        self
    }

    pub fn default_value(mut self, value: Option<Key>) -> Self {
        self.values = self.values.default_value(value.into_iter().collect());
        self
    }

    pub fn values(mut self, values: Vec<Key>) -> Self {
        self.values = self.values.value(values);
        self
    }

    pub fn default_values(mut self, values: Vec<Key>) -> Self {
        self.values = self.values.default_value(values);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Vec<Key>, &mut Window, &mut App) + 'static) -> Self {
        self.values = self.values.on_change(f);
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

    pub fn loop_focus(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    pub fn deselectable(mut self, deselectable: bool) -> Self {
        self.deselectable = deselectable;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn render_item<E: IntoElement>(
        mut self,
        f: impl Fn(&ToggleGroupSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_item = Some(render_fn(f));
        self
    }
}

pub fn toggle_in(mode: SelectionMode, choices: &[Choice], current: &[Key], key: &Key) -> Vec<Key> {
    let on = current.contains(key);
    match mode {
        SelectionMode::None => current.to_vec(),
        SelectionMode::Single if on => Vec::new(),
        SelectionMode::Single => vec![key.clone()],
        SelectionMode::Multiple => ordered(choices, |each| match each == key {
            true => !on,
            false => current.contains(each),
        }),
    }
}

impl RenderOnce for ToggleGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bound = self.values.bind(&self.id, window, cx);
        let reachable: Vec<Choice> = (self.choices.iter())
            .map(|choice| Choice::new(choice.key.clone(), choice.label.clone(), false))
            .collect();
        let roving = roving(&self.id, &reachable, false, None, window, cx);
        let first_pressed = (self.choices.iter())
            .find(|choice| bound.get().contains(&choice.key))
            .map(|choice| choice.key.clone());
        roving.update(cx, |roving, _| {
            if let (None, Some(key)) = (roving.current(), first_pressed) {
                roving.set_current(&key);
            }
        });
        let snap = ToggleGroupSnapshot {
            mode: self.mode,
            pressed: (self.choices.iter())
                .filter(|choice| bound.get().contains(&choice.key))
                .count(),
            disabled: self.disabled,
            vertical: self.vertical,
            size: self.size,
            item: None,
        };
        let choices: Rc<[Choice]> = self.choices.into();
        let root = node(self.id.clone(), Role::Group)
            .key_context(WP_ROVING)
            .when_some(self.label, |el, label| el.aria_label(label));
        let root = orientation(root, self.vertical);
        let (back, ahead) = match (self.vertical, self.rtl) {
            (true, _) => (
                rove_on::<MoveUp> as fn(_, &_, _) -> _,
                rove_on::<MoveDown> as fn(_, &_, _) -> _,
            ),
            (false, false) => (
                rove_on::<MoveLeft> as fn(_, &_, _) -> _,
                rove_on::<MoveRight> as fn(_, &_, _) -> _,
            ),
            (false, true) => (
                rove_on::<MoveRight> as fn(_, &_, _) -> _,
                rove_on::<MoveLeft> as fn(_, &_, _) -> _,
            ),
        };
        let (prev, next) = match self.looping {
            true => (Rove::Step(-1), Rove::Step(1)),
            false => (Rove::Clamp(-1), Rove::Clamp(1)),
        };
        let root = back(root, &roving, prev);
        let root = ahead(root, &roving, next);
        let root = rove_on::<MoveFirst>(root, &roving, Rove::First);
        let root = rove_on::<MoveLast>(root, &roving, Rove::Last);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let size = choices.len();
        let items: Vec<Stateful<Div>> = (choices.iter().enumerate())
            .map(|(index, choice)| {
                let disabled = self.disabled || choice.disabled;
                let item = ToggleGroupItem {
                    key: choice.key.clone(),
                    label: choice.label.clone(),
                    pressed: bound.get().contains(&choice.key),
                    disabled,
                };
                let snap = ToggleGroupSnapshot {
                    item: Some(item.clone()),
                    ..snap.clone()
                };
                let (bound, moves, choices, key, mode) = (
                    bound.clone(),
                    roving.clone(),
                    choices.clone(),
                    choice.key.clone(),
                    self.mode,
                );
                let deselectable = self.deselectable;
                let press: OnPress = Rc::new(move |_, window, cx| {
                    focus_key(&moves, &key, window, cx);
                    let current = bound.latest(cx);
                    if !deselectable && mode == SelectionMode::Single && current.contains(&key) {
                        return;
                    }
                    let next = toggle_in(mode, &choices, &current, &key);
                    bound.set(next, window, cx);
                });
                let el = node(item_id(&self.id, &choice.key), Role::Button)
                    .aria_toggled(toggled(Some(item.pressed)))
                    .aria_label(choice.label.clone());
                let el = in_set(el, index, size);
                let el = el.track_focus(&roving_handle(&roving, &choice.key, cx));
                let el = pressable(el, disabled, None, press, cx);
                let el =
                    self.styling
                        .part(ToggleGroupPart::Item, el, &snap, themed_item, window, cx);
                match &self.render_item {
                    Some(render) => el.child(render(&snap, window, cx)),
                    None => el.child(choice.label.clone()),
                }
            })
            .collect();
        root.children(items)
    }
}

fn themed_root(el: Stateful<Div>, snap: &ToggleGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_none()
        .gap(theme.space.xxs)
        .p(theme.space.xxs)
        .rounded(theme.radius.md)
        .bg(theme.color.surface)
        .border(theme.size.hairline)
        .border_color(theme.color.border)
        .when(snap.vertical, |el| el.flex_col())
}

fn themed_item(el: Stateful<Div>, snap: &ToggleGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    let Some(item) = &snap.item else {
        return el;
    };
    let toggle = ToggleSnapshot {
        pressed: item.pressed,
        disabled: item.disabled,
        size: snap.size,
    };
    themed_toggle(el, &toggle, theme)
}
