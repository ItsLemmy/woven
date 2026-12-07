use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::foundation::a11y::{in_set, node, orientation};
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::Key;
use crate::foundation::roving::RovingFocus;
use crate::foundation::roving::focus_key;
use crate::foundation::roving::rove;
use crate::foundation::slide::{Slide, slide};
use crate::foundation::styling::part_item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::navigation::support::{Render, render_fn};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Activation {
    #[default]
    Automatic,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabsPart {
    List,
    Tab,
    Indicator,
    Panel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabsSnapshot {
    pub value: Option<Key>,
    pub vertical: bool,
    pub key: Option<Key>,
    pub selected: bool,
    pub disabled: bool,
}

#[derive(Clone)]
pub struct Tab {
    key: Key,
    label: SharedString,
    disabled: bool,
}

impl Tab {
    pub fn new(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    value: Controlled<Option<Key>>,
    vertical: bool,
    activation: Activation,
    disabled: bool,
    looping: bool,
    gliding: Option<bool>,
    tabs: Vec<Tab>,
    slots: Vec<(usize, AnyElement)>,
    panels: Vec<(Key, Render)>,
    label: Option<SharedString>,
    styling: Styling<TabsSnapshot, TabsPart>,
}

impl_primitive!(Tabs {
    snapshot: TabsSnapshot,
    part: TabsPart
});

impl Tabs {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: Controlled::new(None),
            vertical: false,
            activation: Activation::Automatic,
            disabled: false,
            looping: true,
            gliding: None,
            tabs: Vec::new(),
            slots: Vec::new(),
            panels: Vec::new(),
            label: None,
            styling: Styling::new(),
        }
    }

    pub fn value(mut self, value: impl Into<Key>) -> Self {
        self.value = self.value.value(Some(value.into()));
        self
    }

    pub fn maybe_value(mut self, value: Option<Key>) -> Self {
        self.value = self.value.maybe_value(value.map(Some));
        self
    }

    pub fn default_value(mut self, value: impl Into<Key>) -> Self {
        self.value = self.value.default_value(Some(value.into()));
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

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    pub fn activation(mut self, activation: Activation) -> Self {
        self.activation = activation;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    pub fn gliding(mut self, gliding: bool) -> Self {
        self.gliding = Some(gliding);
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn tab(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.tabs.push(Tab::new(key, label));
        self
    }

    pub fn item(mut self, tab: Tab) -> Self {
        self.tabs.push(tab);
        self
    }

    pub fn slot(mut self, element: impl IntoElement) -> Self {
        self.slots
            .push((self.tabs.len(), element.into_any_element()));
        self
    }

    pub fn panel<E: IntoElement>(
        mut self,
        key: impl Into<Key>,
        f: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.panels.push((key.into(), render_fn(f)));
        self
    }
}

fn themed_root(el: Stateful<Div>, snap: &TabsSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .when(snap.vertical, |el| el.flex_row().gap(theme.space.lg))
        .when(!snap.vertical, |el| el.flex_col().gap(theme.space.md))
}

fn themed_list(el: Stateful<Div>, snap: &TabsSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .gap(theme.space.xxs)
        .border_color(theme.color.border)
        .when(snap.vertical, |el| {
            el.flex_col().border_r_1().pr(theme.space.xs)
        })
        .when(!snap.vertical, |el| el.flex_row().border_b_1())
}

fn themed_tab(el: Stateful<Div>, snap: &TabsSnapshot, theme: &Theme) -> Stateful<Div> {
    let (hover, focus) = (theme.color.hover, theme.focus_ring_inset());
    el.flex()
        .items_center()
        .h(theme.size.control)
        .px(theme.space.lg)
        .rounded_t(theme.radius.sm)
        .text_size(theme.text.ui)
        .text_color(match (snap.disabled, snap.selected) {
            (true, _) => theme.color.text_disabled,
            (false, true) => theme.color.text,
            (false, false) => theme.color.text_muted,
        })
        .when(snap.selected, |el| el.font_weight(theme.text.medium))
        .when(!snap.disabled, |el| {
            el.cursor_pointer().hover(move |s| s.bg(hover))
        })
        .focus_visible(focus)
}

fn themed_indicator(el: Stateful<Div>, snap: &TabsSnapshot, theme: &Theme) -> Stateful<Div> {
    let el = el
        .absolute()
        .bg(theme.color.accent)
        .rounded(theme.radius.full);
    match snap.vertical {
        true => el.top(px(4.)).bottom(px(4.)).right(px(-5.)).w(px(2.)),
        false => el.left(px(6.)).right(px(6.)).bottom(px(-1.)).h(px(2.)),
    }
}

fn themed_panel(el: Stateful<Div>, _: &TabsSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex_1()
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
}

struct Wiring {
    roving: gpui::Entity<RovingFocus>,
    bound: Bound<Option<Key>>,
    activation: Activation,
    off: Rc<[Key]>,
    looping: bool,
}

impl Wiring {
    fn moved(
        &self,
        pick: impl FnOnce(&RovingFocus) -> Option<Key>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(next) = rove(&self.roving, pick, window, cx) else {
            return;
        };
        if self.activation == Activation::Automatic && !self.off.contains(&next) {
            self.bound.set(Some(next), window, cx);
        }
    }

    fn forward(&self, window: &mut Window, cx: &mut App) {
        let looping = self.looping;
        self.moved(|r| r.step(1, looping), window, cx);
    }

    fn back(&self, window: &mut Window, cx: &mut App) {
        let looping = self.looping;
        self.moved(|r| r.step(-1, looping), window, cx);
    }
}

fn first(r: &RovingFocus) -> Option<Key> {
    r.first()
}

fn last(r: &RovingFocus) -> Option<Key> {
    r.last()
}

impl RenderOnce for Tabs {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let bound = self.value.bind(&id, window, cx);
        let mut slots = std::mem::take(&mut self.slots).into_iter().peekable();
        let roving = keyed(&id, "roving", window, cx, |_, _| RovingFocus::new());
        let off = |tab: &Tab| tab.disabled || self.disabled;
        let first_enabled = self
            .tabs
            .iter()
            .find(|tab| !off(tab))
            .map(|tab| tab.key.clone());
        let present = |key: &Key| self.tabs.iter().any(|tab| &tab.key == key);
        let held = bound.get().clone().filter(|key| present(key));
        let selected = held.clone().or_else(|| first_enabled.clone());
        let keys: Vec<Key> = self.tabs.iter().map(|tab| tab.key.clone()).collect();
        let seen = keyed(&id, "seen", window, cx, |_, _| Vec::<Key>::new());
        let removed = (bound.get().clone())
            .filter(|key| !bound.is_controlled() && !present(key) && seen.read(cx).contains(key));
        let sliding = self.gliding.unwrap_or(self.styling.themed()).then(|| {
            let state = keyed(&id, "slide", window, cx, |_, _| Slide::new());
            slide(&state, &keys, selected.as_ref(), self.vertical, window, cx)
                .named(part_id(&id, "glide"))
        });
        let resting = sliding.as_ref().is_none_or(|s| s.ghost().is_none());
        seen.update(cx, |seen, _| *seen = keys);
        if removed.is_some()
            && let Some(next) = first_enabled.clone()
        {
            let bound = bound.clone();
            window.defer(cx, move |window, cx| bound.set(Some(next), window, cx));
        }
        let stop = (held.as_ref())
            .filter(|key| self.tabs.iter().any(|tab| &tab.key == *key && !off(tab)))
            .cloned()
            .or_else(|| first_enabled.clone());
        roving.update(cx, |r, _| {
            r.set_items(self.tabs.iter().map(|tab| (tab.key.clone(), self.disabled)));
            r.sync_focus(window);
            if !r.contains_focused(window)
                && let Some(key) = &stop
            {
                r.set_current(key);
            }
        });
        let snap = |key: Option<&Tab>| TabsSnapshot {
            value: selected.clone(),
            vertical: self.vertical,
            key: key.map(|tab| tab.key.clone()),
            selected: key.is_some_and(|tab| Some(&tab.key) == selected.as_ref()),
            disabled: key.map_or(self.disabled, off),
        };
        let wiring = Rc::new(Wiring {
            roving: roving.clone(),
            bound: bound.clone(),
            activation: self.activation,
            off: (self.tabs.iter())
                .filter(|tab| off(tab))
                .map(|tab| tab.key.clone())
                .collect(),
            looping: self.looping,
        });
        let count = self.tabs.len();
        let mut tabs: Vec<AnyElement> = Vec::with_capacity(count);
        for (ix, tab) in self.tabs.iter().enumerate() {
            while let Some((_, slot)) = slots.next_if(|(at, _)| *at == ix) {
                tabs.push(slot);
            }
            let s = snap(Some(tab));
            let tab_id = part_item_id(&id, "tab", &tab.key);
            let indicator = (s.selected && resting).then(|| {
                self.styling.part(
                    TabsPart::Indicator,
                    div().id(part_id(&id, "indicator")),
                    &s,
                    themed_indicator,
                    window,
                    cx,
                )
            });
            let el = in_set(node(tab_id, Role::Tab), ix, count)
                .aria_selected(s.selected)
                .aria_label(tab.label.clone())
                .child(tab.label.clone())
                .children(indicator)
                .children(sliding.as_ref().map(|s| s.item(&tab.key)))
                .when(!s.disabled, |el| {
                    let (wiring, key) = (wiring.clone(), tab.key.clone());
                    el.on_click(move |_, window, cx| {
                        focus_key(&wiring.roving, &key, window, cx);
                        wiring.bound.set(Some(key.clone()), window, cx);
                    })
                });
            let el = self
                .styling
                .part(TabsPart::Tab, el, &s, themed_tab, window, cx);
            tabs.push(
                roving
                    .update(cx, |r, cx| r.item(&tab.key, el, cx))
                    .into_any_element(),
            );
        }
        tabs.extend(slots.map(|(_, slot)| slot));
        let root_snap = snap(None);
        if let Some(sliding) = &sliding {
            tabs.push(sliding.frame().into_any_element());
            let chosen = self
                .tabs
                .iter()
                .find(|tab| Some(&tab.key) == selected.as_ref());
            if let (Some(ghost), Some(tab)) = (sliding.ghost_box(), chosen) {
                let s = snap(Some(tab));
                let indicator = self.styling.part(
                    TabsPart::Indicator,
                    div().id(part_id(&id, "indicator")),
                    &s,
                    themed_indicator,
                    window,
                    cx,
                );
                tabs.push(ghost.child(indicator).into_any_element());
            }
        }
        let list = orientation(node(part_id(&id, "list"), Role::TabList), self.vertical)
            .key_context(WP_ROVING)
            .when_some(self.label.clone(), |el, label| el.aria_label(label))
            .when(self.vertical, |el| {
                let (down, up) = (wiring.clone(), wiring.clone());
                el.on_action(move |_: &MoveDown, window, cx| down.forward(window, cx))
                    .on_action(move |_: &MoveUp, window, cx| up.back(window, cx))
            })
            .when(!self.vertical, |el| {
                let (right, left) = (wiring.clone(), wiring.clone());
                el.on_action(move |_: &MoveRight, window, cx| right.forward(window, cx))
                    .on_action(move |_: &MoveLeft, window, cx| left.back(window, cx))
            })
            .on_action({
                let wiring = wiring.clone();
                move |_: &MoveFirst, window, cx| wiring.moved(first, window, cx)
            })
            .on_action({
                let wiring = wiring.clone();
                move |_: &MoveLast, window, cx| wiring.moved(last, window, cx)
            })
            .children(tabs);
        let list = self
            .styling
            .part(TabsPart::List, list, &root_snap, themed_list, window, cx);
        let body = (selected.as_ref())
            .and_then(|key| self.panels.iter().find(|(panel, _)| panel == key))
            .map(|(key, render)| {
                let el =
                    node(part_item_id(&id, "panel", key), Role::TabPanel).child(render(window, cx));
                self.styling
                    .part(TabsPart::Panel, el, &root_snap, themed_panel, window, cx)
            });
        let root = node(id, Role::GenericContainer).child(list).children(body);
        self.styling.root(root, &root_snap, themed_root, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Pixels, TestAppContext, VisualTestContext};

    use super::*;
    use crate::foundation::probe;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{keys, mark, press, tap};

    type Log = Rc<RefCell<Vec<Key>>>;

    fn body(name: &'static str) -> impl Fn(&mut Window, &mut App) -> Stateful<Div> + 'static {
        move |_, _| node(name, Role::GenericContainer).size(px(10.))
    }

    fn tabs(log: &Log) -> Tabs {
        let log = log.clone();
        Tabs::new("tabs")
            .tab("one", "One")
            .item(Tab::new("two", "Two").disabled(true))
            .tab("three", "Three")
            .tab("four", "Four")
            .panel("one", body("body-one"))
            .panel("two", body("body-two"))
            .panel("three", body("body-three"))
            .panel("four", body("body-four"))
            .on_change(move |key, _, _| log.borrow_mut().push(key.clone()))
    }

    fn shown() -> Vec<&'static str> {
        ["one", "two", "three", "four"]
            .into_iter()
            .filter(|name| probe::find(&format!("body-{name}")).is_some())
            .collect()
    }

    fn mount(
        cx: &mut TestAppContext,
        make: impl Fn(&Log) -> Tabs + 'static,
    ) -> (Log, &mut VisualTestContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = crate::test_support::harness(cx, move |_, _| make(&held));
        (log, cx)
    }

    #[gpui::test]
    fn automatic_tabs_select_on_arrow_and_focus_disabled_tabs_without_selecting_them(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = mount(cx, tabs);
        assert_eq!(shown(), ["one"]);
        tab(cx);
        keys(cx, "right");
        assert_eq!(
            shown(),
            ["one"],
            "the disabled tab took focus but not the selection"
        );
        assert!(log.borrow().is_empty());
        keys(cx, "right");
        assert_eq!(shown(), ["three"]);
        keys(cx, "right right");
        assert_eq!(shown(), ["one"], "arrows wrap");
        keys(cx, "end");
        assert_eq!(shown(), ["four"]);
        keys(cx, "home");
        assert_eq!(*log.borrow(), ["three", "four", "one", "four", "one"]);
    }

    #[gpui::test]
    fn without_looping_arrows_stop_at_both_ends(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| tabs(log).looping(false));
        tab(cx);
        keys(cx, "left");
        assert_eq!(shown(), ["one"]);
        keys(cx, "end right");
        assert_eq!(shown(), ["four"]);
        assert_eq!(*log.borrow(), ["four"]);
    }

    #[gpui::test]
    fn manual_enter_on_a_focused_disabled_tab_does_nothing(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| tabs(log).activation(Activation::Manual));
        tab(cx);
        keys(cx, "right");
        tap(cx, "enter");
        tap(cx, "space");
        assert_eq!(shown(), ["one"]);
        assert!(log.borrow().is_empty());
        keys(cx, "right");
        tap(cx, "enter");
        assert_eq!(shown(), ["three"]);
    }

    #[gpui::test]
    fn removing_the_selected_tab_selects_the_first_enabled_one_and_reports_it(
        cx: &mut TestAppContext,
    ) {
        let log: Log = Rc::default();
        let gone = Rc::new(std::cell::Cell::new(false));
        let (held, hide) = (log.clone(), gone.clone());
        let cx = crate::test_support::harness(cx, move |_, _| {
            let log = held.clone();
            let tabs = Tabs::new("tabs")
                .item(Tab::new("one", "One").disabled(true))
                .tab("two", "Two")
                .panel("two", body("body-two"))
                .panel("three", body("body-three"))
                .on_change(move |key, _, _| log.borrow_mut().push(key.clone()));
            match hide.get() {
                true => tabs,
                false => tabs.tab("three", "Three"),
            }
        });
        press(cx, "tabs-tab-three");
        assert_eq!(shown(), ["three"]);
        gone.set(true);
        crate::test_support::redraw(cx);
        assert_eq!(shown(), ["two"]);
        assert_eq!(*log.borrow(), ["three", "two"]);
    }

    #[gpui::test]
    fn without_a_default_the_first_enabled_tab_is_selected_silently(cx: &mut TestAppContext) {
        let (log, _cx) = mount(cx, |log| {
            Tabs::new("tabs")
                .item(Tab::new("one", "One").disabled(true))
                .tab("two", "Two")
                .panel("one", body("body-one"))
                .panel("two", body("body-two"))
                .on_change({
                    let log = log.clone();
                    move |key, _, _| log.borrow_mut().push(key.clone())
                })
        });
        assert_eq!(shown(), ["two"]);
        assert!(log.borrow().is_empty());
    }

    #[gpui::test]
    fn manual_tabs_move_focus_on_arrow_and_select_on_enter_or_space(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| tabs(log).activation(Activation::Manual));
        tab(cx);
        keys(cx, "right right");
        assert_eq!(shown(), ["one"], "focus moved without selecting");
        assert!(log.borrow().is_empty());
        tap(cx, "enter");
        assert_eq!(shown(), ["three"]);
        keys(cx, "right");
        tap(cx, "space");
        assert_eq!(shown(), ["four"]);
        assert_eq!(*log.borrow(), ["three", "four"]);
    }

    #[gpui::test]
    fn clicking_a_tab_selects_it_and_a_disabled_tab_ignores_the_click(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, tabs);
        press(cx, "tabs-tab-four");
        assert_eq!(shown(), ["four"]);
        press(cx, "tabs-tab-two");
        assert_eq!(shown(), ["four"]);
        assert_eq!(*log.borrow(), ["four"]);
    }

    #[gpui::test]
    fn controlled_tabs_report_the_change_but_keep_the_owner_value(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| tabs(log).value("three"));
        assert_eq!(shown(), ["three"]);
        press(cx, "tabs-tab-one");
        assert_eq!(shown(), ["three"]);
        assert_eq!(*log.borrow(), ["one"]);
    }

    #[gpui::test]
    fn vertical_tabs_use_up_and_down_and_ignore_left_and_right(cx: &mut TestAppContext) {
        let (_, cx) = mount(cx, |log| tabs(log).vertical(true).default_value("three"));
        assert_eq!(shown(), ["three"]);
        tab(cx);
        keys(cx, "right");
        assert_eq!(shown(), ["three"]);
        keys(cx, "down");
        assert_eq!(shown(), ["four"]);
        keys(cx, "up up");
        assert_eq!(shown(), ["three"], "the disabled tab only took focus");
        keys(cx, "up");
        assert_eq!(shown(), ["one"]);
    }

    #[gpui::test]
    fn tabs_expose_list_tab_and_panel_roles(cx: &mut TestAppContext) {
        let (_, _cx) = mount(cx, tabs);
        assert_eq!(mark("tabs-list").label, "TabList");
        assert_eq!(mark("tabs-tab-one").label, "Tab");
        assert_eq!(mark("tabs-panel-one").label, "TabPanel");
        assert_eq!(mark("tabs").label, "GenericContainer");
    }

    fn slotted(log: &Log) -> Tabs {
        let log = log.clone();
        Tabs::new("tabs")
            .vertical(true)
            .slot(node("slot-head", Role::GenericContainer).size(px(10.)))
            .tab("one", "One")
            .slot(node("slot-mid", Role::GenericContainer).size(px(10.)))
            .slot(node("slot-gap", Role::GenericContainer).size(px(10.)))
            .tab("two", "Two")
            .tab("three", "Three")
            .slot(node("slot-tail", Role::GenericContainer).size(px(10.)))
            .panel("one", body("body-one"))
            .panel("two", body("body-two"))
            .panel("three", body("body-three"))
            .on_change(move |key, _, _| log.borrow_mut().push(key.clone()))
    }

    #[gpui::test]
    fn slots_draw_in_place_between_tabs_and_keep_their_set_positions(cx: &mut TestAppContext) {
        let (_, _cx) = mount(cx, slotted);
        let order = [
            "slot-head",
            "tabs-tab-one",
            "slot-mid",
            "slot-gap",
            "tabs-tab-two",
            "tabs-tab-three",
            "slot-tail",
        ];
        let tops: Vec<_> = order.iter().map(|id| mark(id).bounds.origin.y).collect();
        assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
        assert_eq!(mark("slot-mid").label, "GenericContainer");
    }

    #[gpui::test]
    fn arrows_step_over_slots_from_tab_to_tab(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, slotted);
        assert_eq!(shown(), ["one"]);
        tab(cx);
        keys(cx, "down");
        assert_eq!(shown(), ["two"]);
        keys(cx, "down");
        assert_eq!(shown(), ["three"]);
        keys(cx, "down");
        assert_eq!(
            shown(),
            ["one"],
            "the wrap skips the trailing and leading slots"
        );
        keys(cx, "end");
        assert_eq!(shown(), ["three"]);
        keys(cx, "home");
        assert_eq!(*log.borrow(), ["two", "three", "one", "three", "one"]);
    }

    #[gpui::test]
    fn clicking_a_slot_selects_nothing(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, slotted);
        press(cx, "slot-mid");
        press(cx, "slot-tail");
        assert_eq!(shown(), ["one"]);
        assert!(log.borrow().is_empty());
        press(cx, "tabs-tab-three");
        assert_eq!(*log.borrow(), ["three"]);
    }

    #[gpui::test]
    fn a_disabled_tab_list_ignores_keys_and_clicks(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| tabs(log).disabled(true));
        press(cx, "tabs-tab-three");
        tab(cx);
        keys(cx, "right");
        assert!(log.borrow().is_empty());
    }

    fn x(id: &str) -> Pixels {
        mark(id).bounds.origin.x
    }

    #[gpui::test]
    fn the_indicator_glides_from_the_old_tab_to_the_new_one_and_then_rests_in_it(
        cx: &mut TestAppContext,
    ) {
        use crate::test_support::{advance, mount, redraw, shown as drawn};

        let (view, cx) = mount(cx, |_, _| tabs(&Log::default()));
        assert!(!drawn("tabs-glide"), "nothing glides on mount");
        let (one, three) = (x("tabs-tab-one"), x("tabs-tab-three"));
        press(cx, "tabs-tab-three");
        assert_eq!(x("tabs-glide"), one, "the glide starts on the old tab");
        advance(cx, 50);
        redraw(cx);
        let mid = x("tabs-glide");
        assert!(mid > one && mid < three, "{one:?} < {mid:?} < {three:?}");
        assert_eq!(
            mark("tabs-glide").bounds.origin.y,
            mark("tabs-tab-one").bounds.origin.y
        );
        advance(cx, 400);
        assert!(
            !drawn("tabs-glide"),
            "a settled indicator rests inside its tab"
        );
        let renders = cx.read(|cx| view.read(cx).renders().clone());
        let before = renders.count();
        advance(cx, 60 * 60 * 1000);
        assert_eq!(renders.count(), before);
    }

    #[gpui::test]
    fn a_glide_retargets_mid_flight_without_restarting(cx: &mut TestAppContext) {
        use crate::test_support::{advance, redraw, shown as drawn};

        let (_, cx) = mount(cx, tabs);
        press(cx, "tabs-tab-four");
        advance(cx, 40);
        redraw(cx);
        let mid = x("tabs-glide");
        press(cx, "tabs-tab-three");
        assert!(drawn("tabs-glide"));
        assert!(x("tabs-glide") >= mid, "it carried on from where it was");
        advance(cx, 500);
        assert!(!drawn("tabs-glide"));
    }

    #[gpui::test]
    fn unstyled_tabs_do_not_glide_by_default(cx: &mut TestAppContext) {
        use crate::prelude::Primitive;
        use crate::test_support::shown as drawn;

        let (_, cx) = mount(cx, |log| tabs(log).unstyled());
        press(cx, "tabs-tab-three");
        assert!(!drawn("tabs-glide"));
    }

    #[gpui::test]
    fn unstyled_tabs_glide_when_the_skin_opts_in(cx: &mut TestAppContext) {
        use crate::prelude::Primitive;
        use crate::test_support::shown as drawn;

        let (_, cx) = mount(cx, |log| {
            tabs(log)
                .unstyled()
                .gliding(true)
                .style_root(|el, _, _, _| el.relative())
                .style_part(TabsPart::List, |el, _, _, _| el.relative().flex())
                .style_part(TabsPart::Tab, |el, _, _, _| {
                    el.relative().w(px(60.)).h(px(20.))
                })
                .style_part(TabsPart::Indicator, |el, _, _, _| el.absolute().inset_0())
        });
        press(cx, "tabs-tab-four");
        assert!(drawn("tabs-glide"));
    }

    #[gpui::test]
    fn reduce_motion_and_gliding_off_move_the_indicator_in_one_frame(cx: &mut TestAppContext) {
        use crate::test_support::shown as drawn;

        let off = Rc::new(std::cell::Cell::new(false));
        let held = off.clone();
        let cx = crate::test_support::harness(cx, move |_, _| {
            tabs(&Log::default()).gliding(!held.get())
        });
        cx.update(|_, cx| cx.set_reduce_motion(true));
        press(cx, "tabs-tab-three");
        assert!(!drawn("tabs-glide"));
        cx.update(|_, cx| cx.set_reduce_motion(false));
        off.set(true);
        crate::test_support::redraw(cx);
        press(cx, "tabs-tab-four");
        assert!(!drawn("tabs-glide"));
        assert_eq!(shown(), ["four"]);
    }
}
