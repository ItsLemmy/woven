use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Point, RenderOnce, Role, Styled, Window, div, point, px,
};

use crate::foundation::bind::Callback;
use crate::foundation::bind::keyed;
use crate::foundation::dismiss::{Close, DismissOn};
use crate::foundation::focus::keyed_focus;
use crate::foundation::overlay::{AnchorSource, FocusPolicy};
use crate::foundation::placement::Placement;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::popper::PopperOptions;
use crate::foundation::popup::Popup;
use crate::foundation::styling::item_id;
use crate::foundation::styling::part_id;
use crate::impl_primitive;
use crate::overlays::menu::{
    Menu, MenuBuild, MenuPart, MenuRoot, MenuSnapshot, MenuStyling, Start, render_level, root_level,
};
use crate::overlays::{OpenContextMenu, WP_CONTEXT_AREA};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContextState {
    pub at: Option<Point<Pixels>>,
    pub start: Start,
    pub opened: u32,
}

#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    area: Option<AnyElement>,
    disabled: bool,
    on_open_change: Option<Callback<bool>>,
    on_close: Option<Callback<Close>>,
    build: Option<MenuBuild>,
    styling: MenuStyling,
}

impl_primitive!(ContextMenu {
    snapshot: MenuSnapshot,
    part: MenuPart
});

impl ContextMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            area: None,
            disabled: false,
            on_open_change: None,
            on_close: None,
            build: None,
            styling: MenuStyling::new(),
        }
    }

    pub fn area(mut self, area: impl IntoElement) -> Self {
        self.area = Some(area.into_any_element());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_open_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(&Close, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    pub fn menu(mut self, f: impl Fn(Menu, &mut Window, &mut App) -> Menu + 'static) -> Self {
        self.build = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = keyed(&self.id, "context", window, cx, |_, _| ContextState {
            at: None,
            start: Start::None,
            opened: 0,
        });
        let current = *state.read(cx);
        let is_open = current.at.is_some() && !self.disabled;
        let root = MenuRoot::of(&self.id, is_open, self.styling, window, cx);
        let area_anchor = AnchorHandle::keyed(&self.id, "area", window, cx);
        let focus = keyed_focus(&self.id, "area-focus", window, cx);
        let disabled = self.disabled;
        let (pointer, keyboard) = (state.clone(), state.clone());
        let (on_pointer, on_keyboard) = (self.on_open_change.clone(), self.on_open_change.clone());
        let tracked = area_anchor.clone();
        let area = div()
            .id(part_id(&self.id, "area"))
            .relative()
            .track_focus(&focus.clone().tab_stop(true))
            .key_context(WP_CONTEXT_AREA)
            .child(area_anchor.track())
            .children(self.area)
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                if disabled {
                    return;
                }
                let at = event.position;
                let was = pointer.update(cx, |s, cx| {
                    let was = s.at.is_some();
                    s.at = Some(at);
                    s.start = Start::None;
                    s.opened = s.opened.wrapping_add(1);
                    cx.notify();
                    was
                });
                if !was && let Some(f) = &on_pointer {
                    f(&true, window, cx);
                }
                cx.stop_propagation();
            })
            .on_action(move |_: &OpenContextMenu, window, cx| {
                if disabled {
                    return;
                }
                let at = (tracked.bounds()).map_or(point(px(0.), px(0.)), |b| b.origin);
                let was = keyboard.update(cx, |s, cx| {
                    let was = s.at.is_some();
                    s.at = Some(at);
                    s.start = Start::First;
                    s.opened = s.opened.wrapping_add(1);
                    cx.notify();
                    was
                });
                if !was && let Some(f) = &on_keyboard {
                    f(&true, window, cx);
                }
            });
        let (closed, on_change, on_close) = (state.clone(), self.on_open_change, self.on_close);
        let build = self.build;
        let level_id = part_id(&self.id, "menu");
        let (surface_root, content_root) = (root.clone(), root.clone());
        let how = current.start;
        let popup = Popup::new(item_id(&self.id, current.opened.to_string()))
            .open(is_open)
            .anchor(AnchorSource::Point(current.at.unwrap_or_default()))
            .options(PopperOptions {
                placement: Placement::BOTTOM_START,
                side_offset: px(2.),
                ..PopperOptions::default()
            })
            .role(Role::Group)
            .dismiss_on(DismissOn::MENU)
            .focus(FocusPolicy::Take)
            .initial_focus(root.focus())
            .return_focus({
                let focus = focus.clone();
                move |window, cx| window.focus(&focus, cx)
            })
            .on_close(move |close, window, cx| {
                closed.update(cx, |s, cx| {
                    s.at = None;
                    cx.notify();
                });
                if let Some(f) = &on_change {
                    f(&false, window, cx);
                }
                if let Some(f) = &on_close {
                    f(close, window, cx);
                }
            })
            .surface(move |el, window, cx| surface_root.surface(window, cx, el))
            .content(move |ocx, window, cx| {
                let menu = match &build {
                    Some(build) => build(Menu::new(), window, cx),
                    None => Menu::new(),
                };
                let level = root_level(level_id.clone(), ocx, &content_root, how, None);
                render_level(menu, level, window, cx)
            });
        area.child(popup)
    }
}
