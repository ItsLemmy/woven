use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, Entity, HoverListenerMode, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::foundation::a11y::{in_set, node};
use crate::foundation::actions::{MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, WP_ROVING};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::Key;
use crate::foundation::dismiss::{DismissOn, Escape};
use crate::foundation::hover::{Hovering, OnHoverChange, hover_enter, hoverable};
use crate::foundation::hover_intent::Intent;
use crate::foundation::overlay::{AnchorSource, FocusPolicy};
use crate::foundation::placement::Placement;
use crate::foundation::popper::{AnchorHandle, PopperOptions};
use crate::foundation::popup::Popup;
use crate::foundation::roving::RovingFocus;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::{CORRIDOR, Theme};
use crate::impl_primitive;
use crate::navigation::support::{Render, focus_key, focused_key, item_id, now, render_fn, rove};

pub const OPEN_DELAY: Duration = Duration::from_millis(200);
pub const SKIP_DELAY: Duration = Duration::from_millis(300);

const VIEWPORT: DismissOn = DismissOn {
    escape: Escape::Consume,
    press_outside: true,
    focus_outside: false,
    window_blur: true,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationMenuPart {
    List,
    Trigger,
    Viewport,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavigationMenuSnapshot {
    pub open: Option<Key>,
    pub key: Option<Key>,
    pub active: bool,
    pub disabled: bool,
    pub link: bool,
}

pub struct NavItem {
    key: Key,
    label: SharedString,
    content: Option<Render>,
    disabled: bool,
}

impl NavItem {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            content: None,
            disabled: false,
        }
    }

    pub fn content<E: IntoElement>(
        mut self,
        f: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(render_fn(f));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub struct NavState {
    pending: Option<Key>,
    suppressed: Option<Key>,
    by_keyboard: bool,
    bar: AnchorHandle,
    viewport: AnchorHandle,
}

impl NavState {
    pub fn by_keyboard(&self) -> bool {
        self.by_keyboard
    }
}

pub type OnNavigate = Rc<dyn Fn(&Key, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct NavigationMenu {
    id: ElementId,
    value: Controlled<Option<Key>>,
    items: Vec<NavItem>,
    delay: Duration,
    label: SharedString,
    on_navigate: Option<OnNavigate>,
    styling: Styling<NavigationMenuSnapshot, NavigationMenuPart>,
}

impl_primitive!(NavigationMenu {
    snapshot: NavigationMenuSnapshot,
    part: NavigationMenuPart
});

impl NavigationMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: Controlled::new(None),
            items: Vec::new(),
            delay: OPEN_DELAY,
            label: "Main".into(),
            on_navigate: None,
            styling: Styling::new(),
        }
    }

    pub fn item(mut self, item: NavItem) -> Self {
        self.items.push(item);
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

    pub fn on_navigate(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
}

fn themed_list(el: Stateful<Div>, _: &NavigationMenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex().items_center().gap(theme.space.xxs)
}

fn themed_trigger(
    el: Stateful<Div>,
    snap: &NavigationMenuSnapshot,
    theme: &Theme,
) -> Stateful<Div> {
    let (hover, ring) = (theme.color.hover, theme.focus_ring());
    el.flex()
        .items_center()
        .h(theme.size.control)
        .px(theme.space.lg)
        .rounded(theme.radius.md)
        .text_size(theme.text.ui)
        .font_weight(theme.text.medium)
        .text_color(match snap.disabled {
            true => theme.color.text_disabled,
            false => theme.color.text,
        })
        .when(snap.active, |el| el.bg(theme.color.hover))
        .when(!snap.disabled, |el| {
            el.cursor_pointer().hover(move |s| s.bg(hover))
        })
        .focus_visible(ring)
}

fn themed_viewport(el: Stateful<Div>, _: &NavigationMenuSnapshot, theme: &Theme) -> Stateful<Div> {
    el.min_w(px(240.)).p(theme.space.lg)
}

#[derive(Clone)]
struct Menu {
    bound: Bound<Option<Key>>,
    state: Entity<NavState>,
    hovering: Entity<Hovering>,
    roving: Entity<RovingFocus>,
    openable: Rc<[Key]>,
}

impl Menu {
    fn has_content(&self, key: &Key) -> bool {
        self.openable.contains(key)
    }

    fn open(&self, key: Key, keyboard: bool, window: &mut Window, cx: &mut App) {
        if !self.has_content(&key) {
            return;
        }
        self.state.update(cx, |s, _| {
            s.by_keyboard = keyboard;
            s.pending = Some(key.clone());
            s.suppressed = None;
        });
        self.bound.set(Some(key), window, cx);
    }

    fn close(&self, suppress: Option<Key>, window: &mut Window, cx: &mut App) {
        let at = now(cx);
        self.state.update(cx, |s, _| {
            s.pending = None;
            s.suppressed = suppress;
        });
        self.hovering.update(cx, |h, cx| {
            h.leave_at(at);
            cx.notify();
        });
        self.bound.set(None, window, cx);
    }

    fn is_open(&self, cx: &App) -> bool {
        self.bound.latest(cx).is_some()
    }

    fn hovered(&self, key: &Key, window: &mut Window, cx: &mut App) {
        if !self.has_content(key) {
            self.state.update(cx, |s, _| {
                s.pending = None;
                s.suppressed = None;
            });
            if self.is_open(cx) {
                self.close(None, window, cx);
            }
            return;
        }
        let suppressed = self.state.read(cx).suppressed.as_ref() == Some(key);
        if suppressed {
            return;
        }
        self.state.update(cx, |s, _| {
            s.pending = Some(key.clone());
            s.suppressed = None;
        });
        if self.is_open(cx) {
            self.open(key.clone(), false, window, cx);
        } else {
            hover_enter(&self.hovering, &self.on_hover_change(), window, cx);
        }
    }

    fn left_trigger(&self, key: &Key, cx: &mut App) {
        self.state.update(cx, |s, _| {
            if s.suppressed.as_ref() == Some(key) {
                s.suppressed = None;
            }
            if s.pending.as_ref() == Some(key) {
                s.pending = None;
            }
        });
    }

    fn on_hover_change(&self) -> OnHoverChange {
        let menu = self.clone();
        Rc::new(move |open, window, cx| match open {
            true => {
                let (pending, suppressed) = {
                    let s = menu.state.read(cx);
                    (s.pending.clone(), s.suppressed.clone())
                };
                if let Some(key) = pending
                    && suppressed.as_ref() != Some(&key)
                    && menu.has_content(&key)
                {
                    menu.open(key, false, window, cx);
                }
            }
            false => {
                if !menu.is_open(cx) {
                    return;
                }
                let at = window.mouse_position();
                let (bar, viewport) = {
                    let s = menu.state.read(cx);
                    (s.bar.bounds(), s.viewport.bounds())
                };
                if [bar, viewport]
                    .into_iter()
                    .flatten()
                    .any(|b| b.contains(&at))
                {
                    let at = now(cx);
                    menu.hovering.update(cx, |h, _| h.enter_at(at, true));
                    return;
                }
                menu.bound.set(None, window, cx)
            }
        })
    }
}

impl RenderOnce for NavigationMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let bound = self.value.bind(&id, window, cx);
        let openable: Rc<[Key]> = (self.items.iter())
            .filter(|item| item.content.is_some() && !item.disabled)
            .map(|item| item.key.clone())
            .collect();
        let open = bound.get().clone().filter(|key| openable.contains(key));
        let state = keyed(&id, "nav", window, cx, |_, _| NavState {
            pending: None,
            suppressed: None,
            by_keyboard: false,
            bar: AnchorHandle::new(),
            viewport: AnchorHandle::new(),
        });
        let (bar, viewport) = {
            let s = state.read(cx);
            (s.bar.clone(), s.viewport.clone())
        };
        let delay = self.delay;
        let (target, bar_inside) = (viewport.clone(), bar.clone());
        let hovering = keyed(&id, "hovering", window, cx, move |_, _| {
            Hovering::new(Intent::new(delay).with_grace(SKIP_DELAY))
                .corridor(target, CORRIDOR)
                .also_inside(bar_inside)
        });
        let roving = keyed(&id, "roving", window, cx, |_, _| RovingFocus::new());
        roving.update(cx, |r, _| {
            r.set_items(
                self.items
                    .iter()
                    .map(|item| (item.key.clone(), item.disabled)),
            );
        });
        let menu = Menu {
            bound,
            state: state.clone(),
            hovering: hovering.clone(),
            roving: roving.clone(),
            openable,
        };
        let on_hover = menu.on_hover_change();
        let count = self.items.len();
        let mut triggers = Vec::with_capacity(count);
        for (ix, item) in self.items.iter().enumerate() {
            let link = item.content.is_none();
            let snap = NavigationMenuSnapshot {
                open: open.clone(),
                key: Some(item.key.clone()),
                active: open.as_ref() == Some(&item.key),
                disabled: item.disabled,
                link,
            };
            let role = if link { Role::Link } else { Role::Button };
            let el = in_set(node(item_id(&id, "trigger", &item.key), role), ix, count)
                .aria_label(item.label.clone())
                .when(!link, |el| el.aria_expanded(snap.active))
                .child(item.label.clone())
                .when(!item.disabled, |el| {
                    let (hover, press, key) = (menu.clone(), menu.clone(), item.key.clone());
                    let navigate = self.on_navigate.clone();
                    let hover_key = key.clone();
                    el.hover_listener_mode(HoverListenerMode::InputModalityIndependent)
                        .on_hover(move |inside, window, cx| match inside {
                            true => hover.hovered(&hover_key, window, cx),
                            false => hover.left_trigger(&hover_key, cx),
                        })
                        .on_click(move |click, window, cx| {
                            focus_key(&press.roving, &key, window, cx);
                            if !press.has_content(&key) {
                                press.close(None, window, cx);
                                if let Some(navigate) = &navigate {
                                    navigate(&key, window, cx);
                                }
                                return;
                            }
                            match press.bound.latest(cx).as_ref() == Some(&key) {
                                true => press.close(Some(key.clone()), window, cx),
                                false => press.open(key.clone(), click.is_keyboard(), window, cx),
                            }
                        })
                });
            let el = self.styling.part(
                NavigationMenuPart::Trigger,
                el,
                &snap,
                themed_trigger,
                window,
                cx,
            );
            triggers.push(roving.update(cx, |r, cx| r.item(&item.key, el, cx)));
        }
        let base = NavigationMenuSnapshot {
            open: open.clone(),
            key: None,
            active: open.is_some(),
            disabled: false,
            link: false,
        };
        let keys = menu.clone();
        let list = node(part_id(&id, "list"), Role::List)
            .key_context(WP_ROVING)
            .child(bar.track())
            .on_action({
                let menu = menu.clone();
                move |_: &MoveRight, window, cx| {
                    rove(&menu.roving, |r| r.step(1, true), window, cx);
                }
            })
            .on_action({
                let menu = menu.clone();
                move |_: &MoveLeft, window, cx| {
                    rove(&menu.roving, |r| r.step(-1, true), window, cx);
                }
            })
            .on_action({
                let menu = menu.clone();
                move |_: &MoveFirst, window, cx| {
                    rove(&menu.roving, RovingFocus::first, window, cx);
                }
            })
            .on_action({
                let menu = menu.clone();
                move |_: &MoveLast, window, cx| {
                    rove(&menu.roving, RovingFocus::last, window, cx);
                }
            })
            .on_action(move |_: &MoveDown, window, cx| {
                if let Some(key) = focused_key(&keys.roving, window, cx) {
                    keys.open(key, true, window, cx);
                }
            })
            .children(triggers);
        let list = self.styling.part(
            NavigationMenuPart::List,
            list,
            &base,
            themed_list,
            window,
            cx,
        );
        let list = hoverable(list, &hovering, on_hover.clone())
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent);
        let content = (open.as_ref())
            .and_then(|key| self.items.iter().find(|item| &item.key == key))
            .and_then(|item| item.content.clone());
        let by_keyboard = state.read(cx).by_keyboard;
        let surface_style = self.styling.clone();
        let surface_snap = base.clone();
        let closing = menu.clone();
        let held = hovering.clone();
        let popup = Popup::new(part_id(&id, "viewport"))
            .open(content.is_some())
            .anchor(AnchorSource::Element(bar.clone()))
            .also_inside(bar)
            .options(PopperOptions {
                placement: Placement::BOTTOM_START,
                side_offset: px(6.),
                ..PopperOptions::default()
            })
            .dismiss_on(VIEWPORT)
            .focus(if by_keyboard {
                FocusPolicy::Take
            } else {
                FocusPolicy::Stay
            })
            .role(Role::Group)
            .surface(move |el, window, cx| {
                let theme = Theme::of(window, cx);
                let el = el
                    .rounded(theme.radius.lg)
                    .border_1()
                    .border_color(theme.color.border)
                    .bg(theme.color.overlay)
                    .shadow(theme.shadow.popup.clone())
                    .child(viewport.track());
                let el = surface_style.part(
                    NavigationMenuPart::Viewport,
                    el,
                    &surface_snap,
                    themed_viewport,
                    window,
                    cx,
                );
                hoverable(el, &held, on_hover.clone())
            })
            .on_close(move |_, window, cx| {
                let current = closing.bound.latest(cx);
                closing.close(current, window, cx);
            })
            .content(move |_, window, cx| match content.as_ref() {
                Some(render) => render(window, cx),
                None => div().into_any_element(),
            });
        let root = node(id, Role::Navigation)
            .aria_label(self.label.clone())
            .child(list)
            .child(popup);
        self.styling
            .root(root, &base, |el, _, _| el.flex(), window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::foundation::probe;
    use crate::navigation::support::testing::{tab, tap};
    use crate::test_support::{advance, harness, hover, keys, mark, press, redraw};

    type Log = Rc<RefCell<Vec<String>>>;

    fn panel(name: &'static str) -> impl Fn(&mut Window, &mut App) -> Stateful<Div> + 'static {
        move |_, _| node(name, Role::GenericContainer).w(px(200.)).h(px(80.))
    }

    fn menu(log: &Log) -> NavigationMenu {
        let (changes, visits) = (log.clone(), log.clone());
        NavigationMenu::new("nav")
            .item(NavItem::new("docs", "Docs").content(panel("docs-panel")))
            .item(NavItem::new("blog", "Blog").content(panel("blog-panel")))
            .item(
                NavItem::new("off", "Off")
                    .content(panel("off-panel"))
                    .disabled(true),
            )
            .item(NavItem::new("about", "About"))
            .on_change(move |value, _, _| changes.borrow_mut().push(format!("{value:?}")))
            .on_navigate(move |key, _, _| visits.borrow_mut().push(format!("go {key}")))
    }

    fn with(
        cx: &mut TestAppContext,
        make: impl Fn(&Log) -> NavigationMenu + 'static,
    ) -> (Log, &mut VisualTestContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| div().p(px(20.)).child(make(&held)));
        (log, cx)
    }

    fn showing() -> Option<&'static str> {
        ["docs", "blog", "off"]
            .into_iter()
            .find(|name| probe::find(&format!("{name}-panel")).is_some())
    }

    fn move_to(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn hovering_a_trigger_opens_its_content_after_the_intent_delay(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        assert_eq!(showing(), None);
        advance(cx, 199);
        assert_eq!(showing(), None);
        advance(cx, 1);
        assert_eq!(showing(), Some("docs"));
        advance(cx, 200);
        redraw(cx);
        assert!(
            mark("nav-viewport-surface").bounds.top() >= mark("nav-trigger-docs").bounds.bottom()
        );
    }

    #[gpui::test]
    fn while_open_a_sibling_trigger_switches_the_shared_viewport_instantly(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        advance(cx, 200);
        let surface = mark("nav-viewport-surface").bounds.origin;
        hover(cx, "nav-trigger-blog");
        assert_eq!(showing(), Some("blog"));
        assert_eq!(
            mark("nav-viewport-surface").bounds.origin,
            surface,
            "one viewport"
        );
        hover(cx, "nav-trigger-off");
        assert_eq!(
            showing(),
            Some("blog"),
            "a disabled trigger never takes over"
        );
        assert_eq!(*log.borrow(), ["Some(\"docs\")", "Some(\"blog\")"]);
    }

    #[gpui::test]
    fn the_corridor_keeps_the_viewport_open_on_the_way_down_and_leaving_closes_it(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = with(cx, menu);
        hover(cx, "nav-trigger-blog");
        advance(cx, 400);
        redraw(cx);
        let trigger = mark("nav-trigger-blog").bounds;
        let surface = mark("nav-viewport-surface").bounds;
        let gap = point(trigger.center().x, (trigger.bottom() + surface.top()) / 2.);
        move_to(cx, gap);
        advance(cx, 150);
        assert_eq!(showing(), Some("blog"), "the corridor held");
        move_to(cx, surface.center());
        advance(cx, 1000);
        assert_eq!(showing(), Some("blog"));
        move_to(cx, point(px(900.), px(700.)));
        advance(cx, 500);
        assert_eq!(showing(), None);
    }

    #[gpui::test]
    fn down_opens_from_the_keyboard_and_escape_closes_back_to_the_trigger(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, menu);
        tab(cx);
        keys(cx, "right down");
        assert_eq!(showing(), Some("blog"));
        keys(cx, "escape");
        advance(cx, 200);
        assert_eq!(showing(), None);
        keys(cx, "left");
        tap(cx, "enter");
        assert_eq!(showing(), Some("docs"));
        keys(cx, "escape");
        advance(cx, 200);
        assert_eq!(showing(), None);
        keys(cx, "right");
        tap(cx, "space");
        assert_eq!(showing(), Some("blog"), "focus came back to the trigger");
    }

    #[gpui::test]
    fn a_link_item_navigates_and_never_opens_a_viewport(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, menu);
        press(cx, "nav-trigger-about");
        assert_eq!(showing(), None);
        assert_eq!(*log.borrow(), ["go about"]);
        assert_eq!(mark("nav").label, "Navigation");
        assert_eq!(mark("nav-trigger-about").label, "Link");
        assert_eq!(mark("nav-trigger-docs").label, "Button");
    }

    #[gpui::test]
    fn a_controlled_menu_reports_changes_and_shows_the_owner_value(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, |log| menu(log).value(Some("docs".into())));
        assert_eq!(showing(), Some("docs"));
        tab(cx);
        keys(cx, "right");
        tap(cx, "enter");
        assert_eq!(showing(), Some("docs"));
        assert_eq!(*log.borrow(), ["Some(\"blog\")"]);
    }

    #[gpui::test]
    fn a_press_outside_closes_the_viewport(cx: &mut TestAppContext) {
        let (_, cx) = with(cx, menu);
        press(cx, "nav-trigger-docs");
        assert_eq!(showing(), Some("docs"));
        cx.simulate_click(point(px(700.), px(500.)), Modifiers::none());
        cx.run_until_parked();
        advance(cx, 200);
        assert_eq!(showing(), None);
    }

    #[gpui::test]
    fn closing_an_open_viewport_never_reopens_it_on_the_same_trigger_or_plain_link(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, menu);
        hover(cx, "nav-trigger-docs");
        advance(cx, 200);
        assert_eq!(showing(), Some("docs"));
        press(cx, "nav-trigger-docs");
        advance(cx, 500);
        assert_eq!(showing(), None);
        hover(cx, "nav-trigger-about");
        advance(cx, 500);
        assert_eq!(showing(), None);
        hover(cx, "nav-trigger-blog");
        advance(cx, 200);
        assert_eq!(showing(), Some("blog"));
        keys(cx, "escape");
        advance(cx, 500);
        assert_eq!(showing(), None, "after escape log={:?}", log.borrow());
        let center = mark("nav-trigger-blog").center();
        move_to(cx, center + point(px(1.), px(0.)));
        advance(cx, 500);
        assert_eq!(showing(), None, "after nudge log={:?}", log.borrow());
    }
}
