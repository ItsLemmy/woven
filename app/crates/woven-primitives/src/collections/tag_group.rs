use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window,
};

use crate::collections::list_box::Keys;
use crate::collections::support::part;
use crate::collections::{Remove, WP_TAG_GROUP};
use crate::foundation::a11y::{in_set, node};
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::Callback;
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::{ItemMeta, Key};
use crate::foundation::modality::focus_ring;
use crate::foundation::roving::RovingFocus;
use crate::foundation::selection::{SelectionMode, SelectionModel};
use crate::foundation::styling::item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

pub type RenderTag = Rc<dyn Fn(&TagItem, &TagSnapshot, &mut Window, &mut App) -> AnyElement>;

#[derive(Clone, Debug, PartialEq)]
pub struct TagItem {
    pub key: Key,
    pub label: SharedString,
    pub removable: bool,
    pub disabled: bool,
}

impl TagItem {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            removable: false,
            disabled: false,
        }
    }

    pub fn removable(mut self, removable: bool) -> Self {
        self.removable = removable;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagGroupPart {
    Tag,
    Label,
    Remove,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TagGroupSnapshot {
    pub disabled: bool,
    pub mode: SelectionMode,
    pub len: usize,
    pub selected: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TagSnapshot {
    pub key: Key,
    pub selected: bool,
    pub removable: bool,
    pub disabled: bool,
    pub stop: bool,
}

#[derive(IntoElement)]
pub struct TagGroup {
    id: ElementId,
    items: Rc<[TagItem]>,
    mode: SelectionMode,
    selected: Controlled<Keys>,
    on_remove: Option<Callback<Key>>,
    render_tag: Option<RenderTag>,
    disabled: bool,
    label: Option<SharedString>,
    styling: Styling<TagGroupSnapshot, TagGroupPart>,
}

impl_primitive!(TagGroup {
    snapshot: TagGroupSnapshot,
    part: TagGroupPart
});

impl TagGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Rc::from(Vec::new()),
            mode: SelectionMode::None,
            selected: Controlled::new(Rc::from(Vec::new())),
            on_remove: None,
            render_tag: None,
            disabled: false,
            label: None,
            styling: Styling::new(),
        }
    }

    pub fn items(mut self, items: impl Into<Rc<[TagItem]>>) -> Self {
        self.items = items.into();
        self
    }

    pub fn selection(mut self, mode: SelectionMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn selected(mut self, keys: impl Into<Keys>) -> Self {
        self.selected = self.selected.value(keys.into());
        self
    }

    pub fn default_selected(mut self, keys: impl Into<Keys>) -> Self {
        self.selected = self.selected.default_value(keys.into());
        self
    }

    pub fn on_selection_change(
        mut self,
        f: impl Fn(&[Key], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.selected = self
            .selected
            .on_change(move |keys: &Keys, window, cx| f(keys, window, cx));
        self
    }

    pub fn on_remove(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    pub fn render_tag(
        mut self,
        f: impl Fn(&TagItem, &TagSnapshot, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_tag = Some(Rc::new(f));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

#[derive(Clone)]
struct Ctl {
    roving: Entity<RovingFocus>,
    items: Rc<[TagItem]>,
    selected: Bound<Keys>,
    mode: SelectionMode,
    on_remove: Option<Callback<Key>>,
}

impl Ctl {
    fn rove(&self, to: Rove, window: &mut Window, cx: &mut App) {
        self.roving.update(cx, |roving, cx| {
            roving.sync_focus(window);
            let next = match to {
                Rove::Step(delta) => roving.step(delta, false),
                Rove::First => roving.first(),
                Rove::Last => roving.last(),
            };
            if let Some(next) = next {
                roving.go(&next, window, cx);
                cx.notify();
            }
        });
    }

    fn toggle(&self, key: &Key, window: &mut Window, cx: &mut App) {
        if self.mode == SelectionMode::None {
            return;
        }
        let metas: Vec<ItemMeta> = (self.items.iter())
            .map(|tag| ItemMeta::new(tag.key.clone(), tag.label.clone()).disabled(tag.disabled))
            .collect();
        let mut model = SelectionModel::new(self.mode);
        model.set(self.selected.latest(cx).iter().cloned());
        if model.press(key, true, false, &metas) {
            let next: Keys = model.selected().cloned().collect();
            self.selected.set(next, window, cx);
        }
    }

    fn remove_focused(&self, window: &mut Window, cx: &mut App) {
        let focused = self.roving.read(cx).focused(window).cloned();
        if let Some(key) = focused {
            self.remove(&key, window, cx);
        }
    }

    fn remove(&self, key: &Key, window: &mut Window, cx: &mut App) {
        let removable =
            (self.items.iter()).any(|tag| &tag.key == key && tag.removable && !tag.disabled);
        if !removable {
            return;
        }
        let at = self
            .items
            .iter()
            .position(|tag| &tag.key == key)
            .unwrap_or(0);
        let open = |tag: &&TagItem| !tag.disabled;
        let next = (self.items[..at].iter().rev().find(open))
            .or_else(|| self.items[at + 1..].iter().find(open))
            .map(|tag| tag.key.clone());
        self.roving.update(cx, |roving, cx| {
            let had_focus = roving.contains_focused(window);
            roving.prune(key);
            if let Some(next) = next.as_ref() {
                match had_focus {
                    true => roving.go(next, window, cx),
                    false => {
                        roving.set_current(next);
                    }
                }
            }
            cx.notify();
        });
        let selected = self.selected.latest(cx);
        if selected.contains(key) {
            let kept: Keys = selected
                .iter()
                .filter(|each| *each != key)
                .cloned()
                .collect();
            self.selected.set(kept, window, cx);
        }
        if let Some(on_remove) = self.on_remove.clone() {
            on_remove(key, window, cx);
        }
    }
}

#[derive(Clone, Copy)]
enum Rove {
    Step(isize),
    First,
    Last,
}

fn wire(el: Stateful<Div>, ctl: &Ctl) -> Stateful<Div> {
    let on = |to: Rove| {
        let ctl = ctl.clone();
        move |window: &mut Window, cx: &mut App| ctl.rove(to, window, cx)
    };
    let (left, right, up, down) = (
        on(Rove::Step(-1)),
        on(Rove::Step(1)),
        on(Rove::Step(-1)),
        on(Rove::Step(1)),
    );
    let (first, last, remove) = (on(Rove::First), on(Rove::Last), ctl.clone());
    el.key_context(format!("{WP_ROVING} {WP_TAG_GROUP}").as_str())
        .on_action(move |_: &MoveLeft, window, cx| left(window, cx))
        .on_action(move |_: &MoveRight, window, cx| right(window, cx))
        .on_action(move |_: &MoveUp, window, cx| up(window, cx))
        .on_action(move |_: &MoveDown, window, cx| down(window, cx))
        .on_action(move |_: &MoveFirst, window, cx| first(window, cx))
        .on_action(move |_: &MoveLast, window, cx| last(window, cx))
        .on_action(move |_: &Remove, window, cx| remove.remove_focused(window, cx))
}

impl RenderOnce for TagGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let roving = keyed(&self.id, "roving", window, cx, |_, _| RovingFocus::new());
        let selected = std::mem::replace(&mut self.selected, Controlled::new(Rc::from(Vec::new())))
            .bind(&self.id, window, cx);
        let disabled = self.disabled;
        let items = self.items.clone();
        roving.update(cx, |roving, _| {
            let keys = items
                .iter()
                .map(|tag| (tag.key.clone(), tag.disabled || disabled));
            roving.set_items(keys);
        });
        let current = selected.get().clone();
        let snap = TagGroupSnapshot {
            disabled,
            mode: self.mode,
            len: items.len(),
            selected: current.len(),
        };
        let ctl = Ctl {
            roving: roving.clone(),
            items: items.clone(),
            selected,
            mode: self.mode,
            on_remove: self.on_remove.clone(),
        };
        let size = items.len();
        let tags: Vec<AnyElement> = (items.iter().enumerate())
            .map(|(ix, tag)| {
                let shown = TagSnapshot {
                    key: tag.key.clone(),
                    selected: current.contains(&tag.key),
                    removable: tag.removable && !tag.disabled && !disabled,
                    disabled: tag.disabled || disabled,
                    stop: roving.read(cx).is_stop(&tag.key),
                };
                self.tag(&ctl, tag, &shown, ix, size, window, cx)
            })
            .collect();
        let root = node(self.id.clone(), Role::ListBox)
            .when_some(self.label.clone(), |el, label| el.aria_label(label))
            .when(!disabled, |el| wire(el, &ctl))
            .children(tags);
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

impl TagGroup {
    #[allow(clippy::too_many_arguments)]
    fn tag(
        &self,
        ctl: &Ctl,
        tag: &TagItem,
        shown: &TagSnapshot,
        ix: usize,
        size: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = item_id(&self.id, &tag.key);
        let snap = TagGroupSnapshot {
            disabled: self.disabled,
            mode: self.mode,
            len: size,
            selected: 0,
        };
        let mut el = in_set(
            node(id.clone(), Role::ListBoxOption)
                .aria_label(tag.label.clone())
                .when(self.mode != SelectionMode::None, |el| {
                    el.aria_selected(shown.selected)
                }),
            ix,
            size,
        );
        if !shown.disabled {
            let handle = ctl
                .roving
                .update(cx, |roving, cx| roving.handle(&tag.key, cx));
            let (pressed, key) = (ctl.clone(), tag.key.clone());
            el = el.track_focus(&handle).on_click(move |_, window, cx| {
                pressed.roving.update(cx, |roving, cx| {
                    roving.set_current(&key);
                    cx.notify();
                });
                pressed.toggle(&key, window, cx);
            });
        }
        let mut el = self.styling.part(
            TagGroupPart::Tag,
            el,
            &snap,
            |el, _, theme| themed_tag(el, shown, theme),
            window,
            cx,
        );
        let body = match &self.render_tag {
            Some(render) => render(tag, shown, window, cx),
            None => self
                .styling
                .part(
                    TagGroupPart::Label,
                    part(part_id(&id, "label"), "Label"),
                    &snap,
                    |el, _, _| el,
                    window,
                    cx,
                )
                .child(tag.label.clone())
                .into_any_element(),
        };
        el = el.child(body);
        if shown.removable {
            let (removed, key) = (ctl.clone(), tag.key.clone());
            let label: SharedString = format!("Remove {}", tag.label).into();
            el = el.child(
                self.styling
                    .part(
                        TagGroupPart::Remove,
                        node(part_id(&id, "remove"), Role::Button).aria_label(label),
                        &snap,
                        themed_remove,
                        window,
                        cx,
                    )
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        removed.remove(&key, window, cx);
                    })
                    .child("×"),
            );
        }
        el.into_any_element()
    }
}

fn themed_root(el: Stateful<Div>, snap: &TagGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_wrap()
        .items_center()
        .gap(theme.space.xs)
        .when(snap.disabled, |el| el.opacity(0.6))
}

fn themed_tag(el: Stateful<Div>, snap: &TagSnapshot, theme: &Theme) -> Stateful<Div> {
    focus_ring(el, theme)
        .flex()
        .items_center()
        .gap(theme.space.xxs)
        .h(theme.size.control_sm)
        .px(theme.space.sm)
        .rounded(theme.radius.full)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.surface_raised)
        .text_size(theme.text.sm)
        .text_color(theme.color.text)
        .when(!snap.disabled, |el| {
            el.cursor_pointer().hover(|el| el.bg(theme.color.hover))
        })
        .when(snap.selected, |el| {
            el.bg(theme.color.accent_soft)
                .border_color(theme.color.accent)
        })
        .when(snap.disabled, |el| el.text_color(theme.color.text_disabled))
}

fn themed_remove(el: Stateful<Div>, _: &TagGroupSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .items_center()
        .justify_center()
        .size(theme.size.icon_sm)
        .rounded(theme.radius.full)
        .text_color(theme.color.text_muted)
        .hover(|el| el.bg(theme.color.hover))
}
