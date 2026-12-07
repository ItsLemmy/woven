use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, Window, div,
};

use crate::controls::checkbox::{Checkbox, CheckboxSnapshot};
use crate::foundation::a11y::{node, orientation, toggled};
use crate::foundation::bind::{Bound, Controlled};
use crate::foundation::collection::Key;
use crate::foundation::styling::item_id;
use crate::foundation::styling::{Primitive, Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckboxGroupPart {
    Items,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CheckboxGroupSnapshot {
    pub selected: usize,
    pub total: usize,
    pub parent: Toggled,
    pub disabled: bool,
    pub horizontal: bool,
}

type ItemRender = Rc<dyn Fn(&Key, &CheckboxSnapshot, &mut Window, &mut App) -> gpui::AnyElement>;

struct GroupItem {
    key: Key,
    label: SharedString,
    disabled: bool,
}

#[derive(IntoElement)]
pub struct CheckboxGroup {
    id: ElementId,
    items: Vec<GroupItem>,
    values: Controlled<Vec<Key>>,
    label: Option<SharedString>,
    parent: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    horizontal: bool,
    render_item: Option<ItemRender>,
    styling: Styling<CheckboxGroupSnapshot, CheckboxGroupPart>,
}

impl_primitive!(CheckboxGroup {
    snapshot: CheckboxGroupSnapshot,
    part: CheckboxGroupPart
});

impl CheckboxGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            values: Controlled::new(Vec::new()),
            label: None,
            parent: None,
            disabled: false,
            read_only: false,
            horizontal: false,
            render_item: None,
            styling: Styling::new(),
        }
    }

    pub fn parent_state(total: usize, selected: usize) -> Toggled {
        match selected {
            0 => Toggled::False,
            n if n >= total => Toggled::True,
            _ => Toggled::Mixed,
        }
    }

    pub fn item(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.items.push(GroupItem {
            key: key.into(),
            label: label.into(),
            disabled: false,
        });
        self
    }

    pub fn item_disabled(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.items.push(GroupItem {
            key: key.into(),
            label: label.into(),
            disabled: true,
        });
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

    pub fn parent(mut self, label: impl Into<SharedString>) -> Self {
        self.parent = Some(label.into());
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

    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }

    pub fn render_item<E: IntoElement>(
        mut self,
        f: impl Fn(&Key, &CheckboxSnapshot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(move |key, snap, window, cx| {
            f(key, snap, window, cx).into_any_element()
        }));
        self
    }
}

fn ordered(order: &[Key], keep: impl Fn(&Key) -> bool) -> Vec<Key> {
    order.iter().filter(|key| keep(key)).cloned().collect()
}

impl RenderOnce for CheckboxGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bound = self.values.bind(&self.id, window, cx);
        let order: Rc<[Key]> = self.items.iter().map(|item| item.key.clone()).collect();
        let enabled: Rc<[Key]> = (self.items.iter())
            .filter(|item| !item.disabled)
            .map(|item| item.key.clone())
            .collect();
        let selected = (self.items.iter())
            .filter(|item| bound.get().contains(&item.key))
            .count();
        let snap = CheckboxGroupSnapshot {
            selected,
            total: self.items.len(),
            parent: Self::parent_state(self.items.len(), selected),
            disabled: self.disabled,
            horizontal: self.horizontal,
        };
        let themed = self.styling.themed();
        let root = node(self.id.clone(), Role::Group)
            .when_some(self.label.clone(), |el, label| el.aria_label(label));
        let root = orientation(root, !self.horizontal);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let parent = self.parent.map(|label| {
            let (bound, order, enabled) = (bound.clone(), order.clone(), enabled.clone());
            let item = Checkbox::new(part_id(&self.id, "all"))
                .label(label)
                .checked(snap.parent)
                .disabled(self.disabled || enabled.is_empty())
                .read_only(self.read_only)
                .on_change(move |next, window, cx| {
                    let current = bound.latest(cx);
                    let rest = enabled.iter().any(|key| !current.contains(key));
                    let next = match *next == Toggled::True && rest {
                        true => {
                            ordered(&order, |key| enabled.contains(key) || current.contains(key))
                        }
                        false => ordered(&order, |key| {
                            !enabled.contains(key) && current.contains(key)
                        }),
                    };
                    bound.set(next, window, cx);
                });
            styled_item(item, themed, None, &self.render_item)
        });
        let items = self.items.iter().map(|item| {
            let on = bound.get().contains(&item.key);
            let checkbox = Checkbox::new(item_id(&self.id, &item.key))
                .label(item.label.clone())
                .checked(toggled(Some(on)))
                .disabled(self.disabled || item.disabled)
                .read_only(self.read_only)
                .on_change(flip(&bound, &order, &item.key));
            styled_item(checkbox, themed, Some(&item.key), &self.render_item)
        });
        let list = self
            .styling
            .part(
                CheckboxGroupPart::Items,
                div().id(part_id(&self.id, "items")),
                &snap,
                themed_items,
                window,
                cx,
            )
            .children(items);
        root.children(parent).child(list)
    }
}

fn styled_item(
    checkbox: Checkbox,
    themed: bool,
    key: Option<&Key>,
    render: &Option<ItemRender>,
) -> Checkbox {
    let checkbox = if themed {
        checkbox
    } else {
        checkbox.unstyled()
    };
    match (render.clone(), key.cloned()) {
        (Some(render), Some(key)) => {
            checkbox.render(move |snap, window, cx| render(&key, snap, window, cx))
        }
        _ => checkbox,
    }
}

fn flip(
    bound: &Bound<Vec<Key>>,
    order: &Rc<[Key]>,
    key: &Key,
) -> impl Fn(&Toggled, &mut Window, &mut App) + 'static {
    let (bound, order, key) = (bound.clone(), order.clone(), key.clone());
    move |next, window, cx| {
        let current = bound.latest(cx);
        let on = *next == Toggled::True;
        let next = ordered(&order, |each| match each == &key {
            true => on,
            false => current.contains(each),
        });
        bound.set(next, window, cx);
    }
}

fn themed_root(el: Stateful<Div>, _: &CheckboxGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex().flex_col().gap(theme.space.md)
}

fn themed_items(el: Stateful<Div>, snap: &CheckboxGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .gap(theme.space.md)
        .when(!snap.horizontal, |el| el.flex_col())
        .when(snap.horizontal, |el| el.flex_wrap())
}
