use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, EntityId, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, Point, RenderOnce, Role, Stateful, Styled, Window, div,
    point, px,
};

use crate::foundation::bind::{Callback, keyed_when};
use crate::foundation::dismiss::{By, Close, DismissOn, Why};
use crate::foundation::focus::keyed_focus;
use crate::foundation::overlay::{AnchorSource, FocusPolicy};
use crate::foundation::placement::Placement;
use crate::foundation::popper::AnchorHandle;
use crate::foundation::popper::PopperOptions;
use crate::foundation::popup::Popup;
use crate::foundation::styling::item_id;
use crate::foundation::styling::part_id;
use crate::foundation::window_ui::WindowUi;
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

type Report = Rc<dyn Fn(&Close, &mut Window, &mut App)>;

#[derive(Clone)]
struct Active {
    view: EntityId,
    id: ElementId,
    state: ContextState,
    report: Report,
}

#[derive(Default)]
struct ContextSlot {
    active: Option<Active>,
    opened: u32,
}

fn context_slot(window: &Window, cx: &mut App) -> Entity<ContextSlot> {
    let ui = WindowUi::of(window, cx);
    ui.update(cx, |ui, cx| ui.slot(cx, |_| ContextSlot::default()))
}

struct Live {
    at: Point<Pixels>,
    start: Start,
    key: u32,
    done: bool,
}

#[derive(Clone)]
struct Opener {
    slot: Entity<ContextSlot>,
    view: EntityId,
    id: ElementId,
    controlled: bool,
    on_open_change: Option<Callback<bool>>,
    on_close: Option<Callback<Close>>,
}

impl Opener {
    fn report(&self) -> Report {
        let (on_change, on_close) = (self.on_open_change.clone(), self.on_close.clone());
        Rc::new(move |close, window, cx| {
            if let Some(f) = &on_change {
                f(&false, window, cx);
            }
            if let Some(f) = &on_close {
                f(close, window, cx);
            }
        })
    }

    fn open(&self, at: Point<Pixels>, start: Start, window: &mut Window, cx: &mut App) {
        if self.controlled {
            if let Some(f) = &self.on_open_change {
                f(&true, window, cx);
            }
            return;
        }
        let report = self.report();
        let (view, id) = (self.view, self.id.clone());
        let before = self.slot.update(cx, |slot, _| {
            slot.opened = slot.opened.wrapping_add(1);
            let state = ContextState {
                at: Some(at),
                start,
                opened: slot.opened,
            };
            slot.active.replace(Active {
                view,
                id: id.clone(),
                state,
                report,
            })
        });
        cx.notify(view);
        let was_here = before
            .as_ref()
            .is_some_and(|before| before.view == view && before.id == id);
        if let Some(before) = before.filter(|_| !was_here) {
            cx.notify(before.view);
            (before.report)(&Close::new(Why::PressOutside, By::Pointer), window, cx);
        }
        if !was_here && let Some(f) = &self.on_open_change {
            f(&true, window, cx);
        }
    }

    fn closed(&self, opened: u32, close: &Close, window: &mut Window, cx: &mut App) {
        if !self.controlled {
            let (view, id) = (self.view, self.id.clone());
            let mine = self.slot.update(cx, |slot, _| {
                let mine = (slot.active.as_ref()).is_some_and(|active| {
                    active.view == view && active.id == id && active.state.opened == opened
                });
                if mine {
                    slot.active = None;
                }
                mine
            });
            cx.notify(view);
            if !mine {
                return;
            }
        }
        self.report()(close, window, cx);
    }
}

#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    area: Option<AnyElement>,
    disabled: bool,
    focusable: bool,
    open_at: Option<Option<Point<Pixels>>>,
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
            focusable: false,
            open_at: None,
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

    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    pub fn open_at(mut self, at: Option<Point<Pixels>>) -> Self {
        self.open_at = Some(at);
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
        let slot = context_slot(window, cx);
        let view = window.current_view();
        let opener = Opener {
            slot: slot.clone(),
            view,
            id: self.id.clone(),
            controlled: self.open_at.is_some(),
            on_open_change: self.on_open_change.clone(),
            on_close: self.on_close.clone(),
        };
        let target = match self.open_at {
            Some(at) => at.map(|at| (at, Start::None, None)),
            None => (slot.read(cx).active.as_ref())
                .filter(|active| active.view == view && active.id == self.id)
                .and_then(|active| {
                    let state = active.state;
                    Some((state.at?, state.start, Some(state.opened)))
                }),
        };
        let is_open = target.is_some() && !self.disabled;
        let live = keyed_when(
            &self.id,
            "context",
            is_open,
            |live: &Live, _| !live.done,
            window,
            cx,
            |_, _| Live {
                at: Point::default(),
                start: Start::None,
                key: 0,
                done: false,
            },
        );
        let area_anchor = AnchorHandle::new();
        let focus = self
            .focusable
            .then(|| keyed_focus(&self.id, "area-focus", window, cx).tab_stop(true));
        let area = area(&self.id, &area_anchor, focus.as_ref(), self.area);
        let area = wire(area, &opener, area_anchor, self.disabled);
        let Some(live) = live else {
            return area;
        };
        let (at, how, key) = live.update(cx, |live, _| {
            if let (true, Some((at, start, opened))) = (is_open, target) {
                let key = match opened {
                    Some(opened) => opened,
                    None if live.at != at || live.done => live.key.wrapping_add(1),
                    None => live.key,
                };
                *live = Live {
                    at,
                    start,
                    key,
                    done: false,
                };
            }
            (live.at, live.start, live.key)
        });
        let root = MenuRoot::of(&self.id, is_open, self.styling, window, cx);
        let (closing, settled) = (opener.clone(), live.clone());
        let build = self.build;
        let level_id = part_id(&self.id, "menu");
        let (surface_root, content_root) = (root.clone(), root.clone());
        let popup = Popup::new(item_id(&self.id, key.to_string()))
            .open(is_open)
            .anchor(AnchorSource::Point(at))
            .options(PopperOptions {
                placement: Placement::BOTTOM_START,
                side_offset: px(2.),
                ..PopperOptions::default()
            })
            .role(Role::Group)
            .dismiss_on(DismissOn::MENU)
            .focus(FocusPolicy::Take)
            .initial_focus(root.focus())
            .when_some(focus, |popup, focus| {
                popup.return_focus(move |window, cx| window.focus(&focus, cx))
            })
            .on_close(move |close, window, cx| closing.closed(key, close, window, cx))
            .on_open_change_complete(move |open, _, cx| {
                if *open {
                    return;
                }
                settled.update(cx, |live, cx| {
                    if live.key == key {
                        live.done = true;
                        cx.notify();
                    }
                });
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

fn area(
    id: &ElementId,
    anchor: &AnchorHandle,
    focus: Option<&gpui::FocusHandle>,
    content: Option<AnyElement>,
) -> Stateful<Div> {
    div()
        .id(part_id(id, "area"))
        .relative()
        .when_some(focus, |area, focus| area.track_focus(focus))
        .key_context(WP_CONTEXT_AREA)
        .child(anchor.track())
        .children(content)
}

fn wire(
    area: Stateful<Div>,
    opener: &Opener,
    anchor: AnchorHandle,
    disabled: bool,
) -> Stateful<Div> {
    let (pointer, keyboard) = (opener.clone(), opener.clone());
    area.on_mouse_down(MouseButton::Right, move |event, window, cx| {
        if disabled {
            return;
        }
        pointer.open(event.position, Start::None, window, cx);
        cx.stop_propagation();
    })
    .on_action(move |_: &OpenContextMenu, window, cx| {
        if disabled {
            return;
        }
        let at = (anchor.bounds()).map_or(point(px(0.), px(0.)), |b| b.origin);
        keyboard.open(at, Start::First, window, cx);
    })
}
