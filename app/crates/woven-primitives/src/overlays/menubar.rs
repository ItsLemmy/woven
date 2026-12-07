use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window,
};

use crate::foundation::a11y::node;
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::Callback;
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::Key;
use crate::foundation::dismiss::DismissOn;
use crate::foundation::modality::focus_ring;
use crate::foundation::overlay::{AnchorSource, FocusPolicy};
use crate::foundation::placement::Placement;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::popper::PopperOptions;
use crate::foundation::popup::Popup;
use crate::foundation::roving::RovingFocus;
use crate::foundation::styling::item_id;
use crate::foundation::styling::part_id;
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::overlays::menu::{
    EdgeFn, Menu, MenuBuild, MenuPart, MenuRoot, MenuSnapshot, MenuStyling, Start, render_level,
    root_level,
};

struct Entry {
    key: Key,
    label: SharedString,
    disabled: bool,
    build: MenuBuild,
}

pub struct MenubarState {
    roving: RovingFocus,
    last: Option<Key>,
    start: Start,
    by_hover: bool,
    held: Option<Key>,
}

impl MenubarState {
    pub fn roving(&self) -> &RovingFocus {
        &self.roving
    }
}

#[derive(IntoElement)]
pub struct Menubar {
    id: ElementId,
    menus: Vec<Entry>,
    value: Option<Option<Key>>,
    on_change: Option<Callback<Option<Key>>>,
    styling: MenuStyling,
}

impl_primitive!(Menubar {
    snapshot: MenuSnapshot,
    part: MenuPart
});

impl Menubar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            menus: Vec::new(),
            value: None,
            on_change: None,
            styling: MenuStyling::new(),
        }
    }

    pub fn menu(
        mut self,
        key: impl Into<Key>,
        label: impl Into<SharedString>,
        f: impl Fn(Menu, &mut Window, &mut App) -> Menu + 'static,
    ) -> Self {
        self.menus.push(Entry {
            key: key.into(),
            label: label.into(),
            disabled: false,
            build: Rc::new(f),
        });
        self
    }

    pub fn disabled_menu(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.menus.push(Entry {
            key: key.into(),
            label: label.into(),
            disabled: true,
            build: Rc::new(|menu, _, _| menu),
        });
        self
    }

    pub fn value(mut self, open: Option<Key>) -> Self {
        self.value = Some(open);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Option<Key>, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

#[derive(Clone)]
struct Bar {
    state: Entity<MenubarState>,
    open: Bound<Option<Key>>,
    menu_focus: FocusHandle,
}

impl Bar {
    fn show(&self, key: Key, start: Start, window: &mut Window, cx: &mut App) {
        self.open_menu(key, start, false, window, cx);
    }

    fn open_menu(&self, key: Key, start: Start, hover: bool, window: &mut Window, cx: &mut App) {
        let stored = key.clone();
        self.state.update(cx, |s, _| {
            s.roving.set_current(&stored);
            s.last = Some(stored);
            s.start = start;
            s.by_hover = hover;
            s.held = None;
        });
        self.open.set(Some(key), window, cx);
    }

    fn press(&self, key: &Key, keyboard: bool, window: &mut Window, cx: &mut App) {
        if self.open.get().as_ref() != Some(key) {
            let start = match keyboard {
                true => Start::First,
                false => Start::None,
            };
            return self.show(key.clone(), start, window, cx);
        }
        let hovered = self
            .state
            .update(cx, |s, _| std::mem::take(&mut s.by_hover));
        match hovered && !keyboard {
            true => window.focus(&self.menu_focus, cx),
            false => self.open.set(None, window, cx),
        }
    }

    fn holding(&self, window: &Window, cx: &App) -> bool {
        let s = self.state.read(cx);
        s.held.is_some() && s.roving.focused(window) == s.held.as_ref()
    }

    fn pointed(&self, key: &Key, disabled: bool, window: &mut Window, cx: &mut App) {
        let current = self.open.get().clone();
        let active = current.is_some() || self.holding(window, cx);
        if !active || current.as_ref() == Some(key) {
            return;
        }
        if !disabled {
            return self.open_menu(key.clone(), Start::None, true, window, cx);
        }
        let handle = self.state.update(cx, |s, cx| {
            s.last = Some(key.clone());
            s.held = Some(key.clone());
            s.roving.handle(key, cx)
        });
        self.open.set(None, window, cx);
        window.focus(&handle, cx);
    }

    fn step(&self, delta: isize, window: &mut Window, cx: &mut App) {
        let next = self.state.read(cx).roving.step(delta, true);
        let Some(next) = next else {
            return;
        };
        match self.open.get() {
            Some(_) => self.show(next, Start::First, window, cx),
            None => self
                .state
                .update(cx, |s, cx| s.roving.go(&next, window, cx)),
        }
    }

    fn jump(&self, last: bool, window: &mut Window, cx: &mut App) {
        let to = {
            let roving = &self.state.read(cx).roving;
            match last {
                true => roving.last(),
                false => roving.first(),
            }
        };
        if let Some(to) = to {
            self.state.update(cx, |s, cx| s.roving.go(&to, window, cx));
        }
    }
}

impl RenderOnce for Menubar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let on_change = self.on_change.clone();
        let controlled = Controlled::new(None).maybe_value(self.value.clone());
        let controlled = match on_change {
            Some(f) => controlled.on_change(move |v, w, cx| f(v, w, cx)),
            None => controlled,
        };
        let open = controlled.bind(&self.id, window, cx);
        let state = keyed(&self.id, "menubar", window, cx, |_, _| MenubarState {
            roving: RovingFocus::new(),
            last: None,
            start: Start::None,
            by_hover: false,
            held: None,
        });
        let items: Vec<(Key, bool)> = (self.menus.iter())
            .map(|entry| (entry.key.clone(), entry.disabled))
            .collect();
        state.update(cx, |s, _| s.roving.set_items(items));
        let current = open.get().clone();
        let is_open = current.is_some();
        let root = MenuRoot::of(&self.id, is_open, self.styling, window, cx);
        let shared = AnchorHandle::keyed(&self.id, "open-anchor", window, cx);
        let bar_anchor = AnchorHandle::keyed(&self.id, "bar", window, cx);
        let bar = Bar {
            state: state.clone(),
            open: open.clone(),
            menu_focus: root.focus().clone(),
        };
        let theme = Theme::of(window, cx);
        let mut triggers = Vec::with_capacity(self.menus.len());
        for entry in &self.menus {
            let key = entry.key.clone();
            let expanded = current.as_ref() == Some(&key);
            let el = node(item_id(&self.id, key.clone()), Role::MenuItem)
                .aria_expanded(expanded)
                .child(entry.label.clone());
            let el = state.update(cx, |s, cx| s.roving.item(&key, el, cx));
            let el = themed_trigger(el, expanded, entry.disabled, &theme)
                .when(expanded, |el| el.child(shared.track()));
            let (hovered, hover_key, disabled) = (bar.clone(), key.clone(), entry.disabled);
            let el = el.on_hover(move |inside, window, cx| {
                if *inside {
                    hovered.pointed(&hover_key, disabled, window, cx);
                }
            });
            let el = match entry.disabled {
                true => el,
                false => {
                    let (pressed, press_key) = (bar.clone(), key.clone());
                    el.on_click(move |click: &ClickEvent, window, cx| {
                        pressed.press(&press_key, click.is_keyboard(), window, cx)
                    })
                }
            };
            triggers.push(el);
        }
        let (right, left, down, first, last) = (
            bar.clone(),
            bar.clone(),
            bar.clone(),
            bar.clone(),
            bar.clone(),
        );
        let up = bar.clone();
        let container = node(self.id.clone(), Role::MenuBar)
            .key_context(WP_ROVING)
            .flex()
            .items_center()
            .gap(theme.space.xxs)
            .child(bar_anchor.track())
            .capture_any_mouse_down(move |_, window, _| {
                if is_open {
                    window.prevent_default();
                }
            })
            .children(triggers)
            .on_action(move |_: &MoveRight, window, cx| right.step(1, window, cx))
            .on_action(move |_: &MoveLeft, window, cx| left.step(-1, window, cx))
            .on_action(move |_: &MoveFirst, window, cx| first.jump(false, window, cx))
            .on_action(move |_: &MoveLast, window, cx| last.jump(true, window, cx))
            .on_action(move |_: &MoveDown, window, cx| {
                let focused = down.state.read(cx).roving.focused(window).cloned();
                if let Some(key) = focused {
                    down.show(key, Start::First, window, cx);
                }
            })
            .on_action(move |_: &MoveUp, window, cx| {
                let focused = up.state.read(cx).roving.focused(window).cloned();
                if let Some(key) = focused {
                    up.show(key, Start::Last, window, cx);
                }
            });
        let menus: Rc<Vec<Entry>> = Rc::new(self.menus);
        let start = state.read(cx).start;
        let (closed, returned) = (open.clone(), state.clone());
        let edge_bar = bar.clone();
        let edge: EdgeFn = Rc::new(move |forward, window, cx| {
            edge_bar.step(if forward { 1 } else { -1 }, window, cx)
        });
        let (surface_root, content_root) = (root.clone(), root.clone());
        let id = self.id.clone();
        let popup = Popup::new(part_id(&self.id, "popup"))
            .open(is_open)
            .anchor(AnchorSource::Element(shared))
            .options(PopperOptions {
                placement: Placement::BOTTOM_START,
                side_offset: gpui::px(4.),
                ..PopperOptions::default()
            })
            .role(Role::Group)
            .dismiss_on(DismissOn::MENU)
            .focus(FocusPolicy::Take)
            .initial_focus(root.focus())
            .also_inside(bar_anchor)
            .return_focus(move |window, cx| {
                let last = returned.read(cx).last.clone();
                if let Some(last) = last {
                    returned.update(cx, |s, cx| s.roving.go(&last, window, cx));
                }
            })
            .on_close(move |_, window, cx| closed.set(None, window, cx))
            .surface(move |el, window, cx| surface_root.surface(window, cx, el))
            .content(move |ocx, window, cx| {
                let Some(entry) =
                    (current.as_ref()).and_then(|key| menus.iter().find(|entry| &entry.key == key))
                else {
                    return gpui::Empty.into_any_element();
                };
                let menu = (entry.build)(Menu::new(), window, cx);
                let level_id = item_id(&item_id(&id, entry.key.clone()), "menu");
                let level = root_level(level_id, ocx, &content_root, start, Some(edge.clone()));
                render_level(menu, level, window, cx)
            });
        container.child(popup)
    }
}

fn themed_trigger(el: Stateful<Div>, open: bool, disabled: bool, theme: &Theme) -> Stateful<Div> {
    focus_ring(
        el.flex()
            .items_center()
            .h(theme.size.control)
            .px(theme.space.lg)
            .rounded(theme.radius.md)
            .text_size(theme.text.ui)
            .text_color(match disabled {
                true => theme.color.text_disabled,
                false => theme.color.text,
            })
            .when(open, |el| el.bg(theme.color.accent_soft))
            .when(!open && !disabled, |el| {
                el.hover(|el| el.bg(theme.color.hover))
            }),
        theme,
    )
}
