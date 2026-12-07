use std::rc::Rc;

use gpui::{
    App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Role, Styled, Window, div, px,
};

use crate::foundation::actions::{MoveDown, MoveUp};
use crate::foundation::bind::Callback;
use crate::foundation::bind::{Bound, keyed};
use crate::foundation::dismiss::{By, Close, DismissOn, Why};
use crate::foundation::overlay::{AnchorSource, FocusPolicy};
use crate::foundation::placement::Placement;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::popper::PopperOptions;
use crate::foundation::popup::Popup;
use crate::foundation::press::{TriggerElement, TriggerWiring};
use crate::foundation::styling::part_id;
use crate::impl_primitive;
use crate::overlays::WP_MENU_TRIGGER;
use crate::overlays::menu::{
    Menu, MenuBuild, MenuPart, MenuRoot, MenuSnapshot, MenuStyling, Start, render_level, root_level,
};
use crate::overlays::support::{TriggerFn, closer, open_state, trigger_fn};

#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    trigger: Option<TriggerFn>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<Callback<bool>>,
    on_close: Option<Callback<Close>>,
    placement: Placement,
    side_offset: Pixels,
    align_offset: Pixels,
    disabled: bool,
    build: Option<MenuBuild>,
    styling: MenuStyling,
}

impl_primitive!(DropdownMenu {
    snapshot: MenuSnapshot,
    part: MenuPart
});

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            open: None,
            default_open: false,
            on_open_change: None,
            on_close: None,
            placement: Placement::BOTTOM_START,
            side_offset: px(4.),
            align_offset: px(0.),
            disabled: false,
            build: None,
            styling: MenuStyling::new(),
        }
    }

    pub fn trigger(mut self, trigger: impl TriggerElement + 'static) -> Self {
        self.trigger = Some(trigger_fn(trigger));
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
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

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.side_offset = offset;
        self
    }

    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.align_offset = offset;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn menu(mut self, f: impl Fn(Menu, &mut Window, &mut App) -> Menu + 'static) -> Self {
        self.build = Some(Rc::new(f));
        self
    }
}

fn show(open: &Bound<bool>, start: &Entity<Start>, how: Start, window: &mut Window, cx: &mut App) {
    start.update(cx, |start, _| *start = how);
    open.set(true, window, cx);
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = open_state(
            &self.id,
            self.open,
            self.default_open,
            self.on_open_change.clone(),
            window,
            cx,
        );
        let is_open = *open.get() && !self.disabled;
        let start = keyed(&self.id, "start", window, cx, |_, _| Start::None);
        let root = MenuRoot::of(&self.id, is_open, self.styling, window, cx);
        let trigger_anchor = AnchorHandle::keyed(&self.id, "trigger", window, cx);
        let disabled = self.disabled;
        let trigger = self.trigger.map(|trigger| {
            let (toggle, begin, on_close) = (open.clone(), start.clone(), self.on_close.clone());
            let wiring = TriggerWiring::new(move |click, window, cx| {
                if disabled {
                    return;
                }
                if *toggle.get() {
                    toggle.set(false, window, cx);
                    if let Some(on_close) = &on_close {
                        on_close(&Close::new(Why::Toggled, By::of(click)), window, cx);
                    }
                    return;
                }
                let how = match click.is_keyboard() {
                    true => Start::First,
                    false => Start::None,
                };
                show(&toggle, &begin, how, window, cx);
            })
            .expanded(is_open)
            .anchor(trigger_anchor.clone());
            let (down, up) = (open.clone(), open.clone());
            let (first, last) = (start.clone(), start.clone());
            div()
                .key_context(WP_MENU_TRIGGER)
                .capture_any_mouse_down(move |_, window, _| {
                    if is_open {
                        window.prevent_default();
                    }
                })
                .on_action(move |_: &MoveDown, window, cx| {
                    if !disabled && !*down.get() {
                        show(&down, &first, Start::First, window, cx);
                    }
                })
                .on_action(move |_: &MoveUp, window, cx| {
                    if !disabled && !*up.get() {
                        show(&up, &last, Start::Last, window, cx);
                    }
                })
                .child(trigger(wiring))
        });
        let how = *start.read(cx);
        let build = self.build;
        let level_id = part_id(&self.id, "menu");
        let (surface_root, content_root) = (root.clone(), root.clone());
        let popup = Popup::new(self.id.clone())
            .open(is_open)
            .anchor(AnchorSource::Element(trigger_anchor))
            .options(PopperOptions {
                placement: self.placement,
                side_offset: self.side_offset,
                align_offset: self.align_offset,
                ..PopperOptions::default()
            })
            .role(Role::Group)
            .dismiss_on(DismissOn::MENU)
            .focus(FocusPolicy::Take)
            .initial_focus(root.focus())
            .on_close(closer(open, self.on_close))
            .surface(move |el, window, cx| surface_root.surface(window, cx, el))
            .content(move |ocx, window, cx| {
                let menu = match &build {
                    Some(build) => build(Menu::new(), window, cx),
                    None => Menu::new(),
                };
                let level = root_level(level_id.clone(), ocx, &content_root, how, None);
                render_level(menu, level, window, cx)
            });
        div().flex().children(trigger).child(popup)
    }
}
