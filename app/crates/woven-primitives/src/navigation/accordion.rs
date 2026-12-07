use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::foundation::a11y::{in_set, node};
use crate::foundation::bind::{Bound, Controlled, keyed};
use crate::foundation::collection::Key;
use crate::foundation::motion::Transition;
use crate::foundation::motion::drive;
use crate::foundation::motion::reveal;
use crate::foundation::styling::Styling;
use crate::foundation::styling::part_item_id;
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::navigation::support::{Render, render_fn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccordionPart {
    Item,
    Header,
    Chevron,
    Panel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccordionSnapshot {
    pub open: Vec<Key>,
    pub key: Option<Key>,
    pub expanded: bool,
    pub disabled: bool,
}

pub struct AccordionItem {
    key: Key,
    header: SharedString,
    content: Option<Render>,
    disabled: bool,
}

impl AccordionItem {
    pub fn new(key: impl Into<Key>, header: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            header: header.into(),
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

#[derive(IntoElement)]
pub struct Accordion {
    id: ElementId,
    open: Controlled<Vec<Key>>,
    multiple: bool,
    collapsible: bool,
    disabled: bool,
    items: Vec<AccordionItem>,
    styling: Styling<AccordionSnapshot, AccordionPart>,
}

impl_primitive!(Accordion {
    snapshot: AccordionSnapshot,
    part: AccordionPart
});

pub fn toggled(open: &[Key], key: &Key, multiple: bool, collapsible: bool) -> Option<Vec<Key>> {
    let is_open = open.contains(key);
    match (is_open, multiple) {
        (true, true) => Some(open.iter().filter(|k| *k != key).cloned().collect()),
        (true, false) if collapsible => Some(Vec::new()),
        (true, false) => None,
        (false, true) => Some(open.iter().cloned().chain([key.clone()]).collect()),
        (false, false) => Some(vec![key.clone()]),
    }
}

impl Accordion {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            open: Controlled::new(Vec::new()),
            multiple: false,
            collapsible: true,
            disabled: false,
            items: Vec::new(),
            styling: Styling::new(),
        }
    }

    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn value(mut self, value: Option<Key>) -> Self {
        self.open = self.open.value(value.into_iter().collect());
        self
    }

    pub fn values(mut self, values: Vec<Key>) -> Self {
        self.open = self.open.value(values);
        self
    }

    pub fn default_value(mut self, value: Option<Key>) -> Self {
        self.open = self.open.default_value(value.into_iter().collect());
        self
    }

    pub fn default_values(mut self, values: Vec<Key>) -> Self {
        self.open = self.open.default_value(values);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&Vec<Key>, &mut Window, &mut App) + 'static) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    pub fn item<E: IntoElement>(
        mut self,
        key: impl Into<Key>,
        header: impl Into<SharedString>,
        content: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.items
            .push(AccordionItem::new(key, header).content(content));
        self
    }

    pub fn entry(mut self, item: AccordionItem) -> Self {
        self.items.push(item);
        self
    }
}

fn themed_item(el: Stateful<Div>, _: &AccordionSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_col()
        .border_b_1()
        .border_color(theme.color.border)
}

fn themed_header(el: Stateful<Div>, snap: &AccordionSnapshot, theme: &Theme) -> Stateful<Div> {
    let (hover, focus) = (theme.color.hover, theme.focus_ring_inset());
    el.flex()
        .items_center()
        .justify_between()
        .gap(theme.space.md)
        .h(theme.size.control_lg)
        .px(theme.space.md)
        .rounded(theme.radius.sm)
        .text_size(theme.text.ui)
        .font_weight(theme.text.medium)
        .text_color(match snap.disabled {
            true => theme.color.text_disabled,
            false => theme.color.text,
        })
        .when(!snap.disabled, |el| {
            el.cursor_pointer().hover(move |s| s.bg(hover))
        })
        .focus_visible(focus)
}

fn themed_chevron(el: Stateful<Div>, snap: &AccordionSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
        .child(match snap.expanded {
            true => "−",
            false => "+",
        })
}

fn themed_panel(el: Stateful<Div>, _: &AccordionSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.ui)
        .text_color(theme.color.text_muted)
}

struct Wiring {
    bound: Bound<Vec<Key>>,
    multiple: bool,
    collapsible: bool,
}

impl Wiring {
    fn toggle(&self, key: &Key, focus: &FocusHandle, window: &mut Window, cx: &mut App) {
        window.focus(focus, cx);
        let open = self.bound.latest(cx);
        if let Some(next) = toggled(&open, key, self.multiple, self.collapsible) {
            self.bound.set(next, window, cx);
        }
    }
}

impl RenderOnce for Accordion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let theme = Theme::of(window, cx);
        let bound = self.open.bind(&id, window, cx);
        let open = bound.get().clone();
        let off = |item: &AccordionItem| item.disabled || self.disabled;
        let wiring = Rc::new(Wiring {
            bound,
            multiple: self.multiple,
            collapsible: self.collapsible,
        });
        let count = self.items.len();
        let mut rows = Vec::with_capacity(count);
        for (ix, item) in self.items.iter().enumerate() {
            let expanded = open.contains(&item.key);
            let snap = AccordionSnapshot {
                open: open.clone(),
                key: Some(item.key.clone()),
                expanded,
                disabled: off(item),
            };
            let header_id = part_item_id(&id, "header", &item.key);
            let focus = keyed(&header_id, "focus", window, cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
            let chevron = self.styling.part(
                AccordionPart::Chevron,
                div().id(part_item_id(&id, "chevron", &item.key)),
                &snap,
                themed_chevron,
                window,
                cx,
            );
            let header = in_set(node(header_id, Role::Button), ix, count)
                .aria_expanded(expanded)
                .aria_label(item.header.clone())
                .child(item.header.clone())
                .child(chevron)
                .track_focus(&focus)
                .when(!snap.disabled, |el| {
                    let (wiring, key) = (wiring.clone(), item.key.clone());
                    el.on_click(move |_, window, cx| wiring.toggle(&key, &focus, window, cx))
                });
            let header = self.styling.part(
                AccordionPart::Header,
                header,
                &snap,
                themed_header,
                window,
                cx,
            );
            let motion = theme.motion.small;
            let transition = keyed(
                &part_item_id(&id, "reveal", &item.key),
                "reveal",
                window,
                cx,
                move |_, _| Transition::new(motion),
            );
            let panel = drive(&transition, expanded, window, cx).map(|shown| {
                let content = (item.content.as_ref())
                    .map(|render| render(window, cx))
                    .unwrap_or_else(|| div().into_any_element());
                let region = node(part_item_id(&id, "panel", &item.key), Role::Region)
                    .aria_label(item.header.clone());
                let region = self.styling.part(
                    AccordionPart::Panel,
                    region,
                    &snap,
                    themed_panel,
                    window,
                    cx,
                );
                let pad = div().px(theme.space.md).pb(theme.space.md).child(content);
                reveal(region, &shown, pad.into_any_element())
            });
            let row = div()
                .id(part_item_id(&id, "item", &item.key))
                .child(header)
                .children(panel);
            rows.push(
                self.styling
                    .part(AccordionPart::Item, row, &snap, themed_item, window, cx),
            );
        }
        let snap = AccordionSnapshot {
            open,
            key: None,
            expanded: false,
            disabled: self.disabled,
        };
        let root = node(id, Role::Group).children(rows);
        self.styling
            .root(root, &snap, |el, _, _| el.flex().flex_col(), window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::foundation::probe;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{advance, harness, keys, mark, press, tap};

    type Log = Rc<RefCell<Vec<Vec<Key>>>>;

    fn faq(log: &Log) -> Accordion {
        let log = log.clone();
        Accordion::new("faq")
            .item("ship", "Shipping", |_, _| {
                node("body-ship", Role::GenericContainer).size(px(40.))
            })
            .entry(
                AccordionItem::new("lost", "Lost parcels")
                    .disabled(true)
                    .content(|_, _| node("body-lost", Role::GenericContainer).size(px(40.))),
            )
            .item("pay", "Payment", |_, _| {
                node("body-pay", Role::GenericContainer).size(px(40.))
            })
            .item("tax", "Taxes", |_, _| {
                node("body-tax", Role::GenericContainer).size(px(40.))
            })
            .on_change(move |keys, _, _| log.borrow_mut().push(keys.clone()))
    }

    fn mount(
        cx: &mut TestAppContext,
        make: impl Fn(&Log) -> Accordion + 'static,
    ) -> (Log, &mut VisualTestContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| make(&held));
        (log, cx)
    }

    fn open() -> Vec<&'static str> {
        ["ship", "lost", "pay", "tax"]
            .into_iter()
            .filter(|name| probe::find(&format!("body-{name}")).is_some())
            .collect()
    }

    fn keys_of(names: &[&'static str]) -> Vec<Key> {
        names.iter().map(|name| Key::from(*name)).collect()
    }

    #[test]
    fn toggling_follows_single_multiple_and_collapsible_rules() {
        let (a, b) = (Key::from("a"), Key::from("b"));
        assert_eq!(toggled(&[], &a, false, true), Some(vec![a.clone()]));
        assert_eq!(
            toggled(std::slice::from_ref(&a), &b, false, true),
            Some(vec![b.clone()])
        );
        assert_eq!(
            toggled(std::slice::from_ref(&a), &a, false, true),
            Some(vec![])
        );
        assert_eq!(toggled(std::slice::from_ref(&a), &a, false, false), None);
        assert_eq!(
            toggled(std::slice::from_ref(&a), &b, true, false),
            Some(vec![a.clone(), b.clone()])
        );
        assert_eq!(
            toggled(&[a.clone(), b.clone()], &a, true, false),
            Some(vec![b])
        );
    }

    #[gpui::test]
    fn single_mode_opens_one_section_at_a_time_and_animates_its_height(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, faq);
        assert!(open().is_empty());
        press(cx, "faq-header-ship");
        advance(cx, 55);
        crate::test_support::redraw(cx);
        let half = mark("faq-panel-ship").bounds.size.height;
        advance(cx, 200);
        crate::test_support::redraw(cx);
        let full = mark("faq-panel-ship").bounds.size.height;
        assert!(px(0.) < half && half < full, "{half:?} then {full:?}");
        assert_eq!(open(), ["ship"]);
        press(cx, "faq-header-pay");
        advance(cx, 200);
        assert_eq!(open(), ["pay"]);
        assert_eq!(*log.borrow(), [keys_of(&["ship"]), keys_of(&["pay"])]);
    }

    #[gpui::test]
    fn collapsible_single_mode_closes_the_open_section(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| faq(log).default_value(Some("ship".into())));
        assert_eq!(
            open(),
            ["ship"],
            "a default section is open without animating"
        );
        press(cx, "faq-header-ship");
        advance(cx, 200);
        assert!(open().is_empty());
        assert_eq!(*log.borrow(), [Vec::<Key>::new()]);
    }

    #[gpui::test]
    fn strict_single_mode_keeps_its_open_section(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| {
            faq(log)
                .collapsible(false)
                .default_value(Some("ship".into()))
        });
        press(cx, "faq-header-ship");
        advance(cx, 200);
        assert_eq!(open(), ["ship"]);
        assert!(log.borrow().is_empty());
    }

    #[gpui::test]
    fn multiple_mode_keeps_several_sections_open(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| faq(log).multiple(true));
        press(cx, "faq-header-ship");
        press(cx, "faq-header-tax");
        advance(cx, 200);
        assert_eq!(open(), ["ship", "tax"]);
        press(cx, "faq-header-ship");
        advance(cx, 200);
        assert_eq!(open(), ["tax"]);
        assert_eq!(log.borrow().last().unwrap(), &keys_of(&["tax"]));
    }

    #[gpui::test]
    fn tab_reaches_every_header_including_disabled_ones_and_enter_toggles(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, faq);
        tab(cx);
        tab(cx);
        tap(cx, "enter");
        assert!(
            log.borrow().is_empty(),
            "the disabled header took focus and did nothing"
        );
        tab(cx);
        tap(cx, "enter");
        advance(cx, 200);
        assert_eq!(open(), ["pay"]);
        tab(cx);
        tap(cx, "space");
        advance(cx, 200);
        assert_eq!(open(), ["tax"]);
        assert_eq!(log.borrow().len(), 2);
    }

    #[gpui::test]
    fn arrow_keys_leave_focus_on_the_header(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, faq);
        tab(cx);
        keys(cx, "down up home end down");
        tap(cx, "enter");
        advance(cx, 200);
        assert_eq!(open(), ["ship"]);
        assert_eq!(*log.borrow(), [keys_of(&["ship"])]);
    }

    #[gpui::test]
    fn keys_pressed_in_quick_succession_are_never_lost(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, faq);
        tab(cx);
        tap(cx, "enter");
        tap(cx, "enter");
        tap(cx, "space");
        advance(cx, 200);
        assert_eq!(open(), ["ship"]);
        assert_eq!(
            *log.borrow(),
            [keys_of(&["ship"]), Vec::new(), keys_of(&["ship"])]
        );
    }

    #[gpui::test]
    fn controlled_sections_report_but_follow_the_owner(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| faq(log).values(keys_of(&["pay"])));
        press(cx, "faq-header-ship");
        advance(cx, 200);
        assert_eq!(open(), ["pay"]);
        assert_eq!(*log.borrow(), [keys_of(&["ship"])]);
    }

    #[gpui::test]
    fn disabled_sections_ignore_presses_and_expose_button_and_region_roles(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = mount(cx, |log| faq(log).default_value(Some("pay".into())));
        press(cx, "faq-header-lost");
        assert!(log.borrow().is_empty());
        assert_eq!(mark("faq").label, "Group");
        assert_eq!(mark("faq-header-ship").label, "Button");
        assert_eq!(mark("faq-panel-pay").label, "Region");
    }

    #[gpui::test]
    fn a_disabled_accordion_ignores_every_header(cx: &mut TestAppContext) {
        let (log, cx) = mount(cx, |log| faq(log).disabled(true));
        press(cx, "faq-header-ship");
        tab(cx);
        tap(cx, "enter");
        assert!(log.borrow().is_empty());
        assert!(open().is_empty());
    }

    #[gpui::test]
    fn reduce_motion_reveals_at_full_height_in_the_opening_frame(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (view, cx) = crate::test_support::mount(cx, |_, _| faq(&Rc::default()));
        press(cx, "faq-header-ship");
        let first = mark("faq-panel-ship").bounds.size.height;
        assert!(first > px(40.));
        let before = cx.read(|cx| view.read(cx).renders().count());
        advance(cx, 60_000);
        assert_eq!(
            cx.read(|cx| view.read(cx).renders().count()),
            before,
            "no timer ran"
        );
    }
}
