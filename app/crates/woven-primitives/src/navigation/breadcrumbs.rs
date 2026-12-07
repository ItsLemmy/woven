use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::foundation::a11y::{in_set, node};
use crate::foundation::actions::{MoveFirst, MoveLast, MoveLeft, MoveRight, WP_ROVING};
use crate::foundation::bind::keyed;
use crate::foundation::collection::Key;
use crate::foundation::roving::RovingFocus;
use crate::foundation::roving::focus_key;
use crate::foundation::roving::rove;
use crate::foundation::styling::part_item_id;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreadcrumbsPart {
    List,
    Item,
    Link,
    Separator,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BreadcrumbsSnapshot {
    pub key: Option<Key>,
    pub current: bool,
}

pub type OnNavigate = Rc<dyn Fn(&Key, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Breadcrumbs {
    id: ElementId,
    items: Vec<(Key, SharedString)>,
    separator: SharedString,
    label: SharedString,
    on_navigate: Option<OnNavigate>,
    styling: Styling<BreadcrumbsSnapshot, BreadcrumbsPart>,
}

impl_primitive!(Breadcrumbs {
    snapshot: BreadcrumbsSnapshot,
    part: BreadcrumbsPart
});

impl Breadcrumbs {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            separator: "/".into(),
            label: "Breadcrumb".into(),
            on_navigate: None,
            styling: Styling::new(),
        }
    }

    pub fn item(mut self, key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        self.items.push((key.into(), label.into()));
        self
    }

    pub fn separator(mut self, separator: impl Into<SharedString>) -> Self {
        self.separator = separator.into();
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn on_navigate(mut self, f: impl Fn(&Key, &mut Window, &mut App) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }
}

fn themed_list(el: Stateful<Div>, _: &BreadcrumbsSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex().flex_wrap().items_center().gap(theme.space.xs)
}

fn themed_item(el: Stateful<Div>, _: &BreadcrumbsSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex().items_center().gap(theme.space.xs)
}

fn themed_link(el: Stateful<Div>, snap: &BreadcrumbsSnapshot, theme: &Theme) -> Stateful<Div> {
    let (text, ring) = (theme.color.text, theme.focus_ring());
    el.px(theme.space.xxs)
        .rounded(theme.radius.sm)
        .text_size(theme.text.ui)
        .focus_visible(ring)
        .when(snap.current, |el| {
            el.text_color(theme.color.text)
                .font_weight(theme.text.medium)
        })
        .when(!snap.current, |el| {
            el.text_color(theme.color.text_muted)
                .cursor_pointer()
                .hover(move |s| s.text_color(text).underline())
        })
}

fn themed_separator(el: Stateful<Div>, _: &BreadcrumbsSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.ui)
        .text_color(theme.color.text_disabled)
}

impl RenderOnce for Breadcrumbs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let roving = keyed(&id, "roving", window, cx, |_, _| RovingFocus::new());
        let last = self.items.len().saturating_sub(1);
        roving.update(cx, |r, _| {
            r.set_items(self.items.iter().map(|(key, _)| (key.clone(), false)));
        });
        let count = self.items.len();
        let mut crumbs = Vec::with_capacity(count);
        for (ix, (key, label)) in self.items.iter().enumerate() {
            let snap = BreadcrumbsSnapshot {
                key: Some(key.clone()),
                current: ix == last,
            };
            let link = in_set(node(part_item_id(&id, "link", key), Role::Link), ix, count)
                .aria_label(label.clone())
                .when(snap.current, |el| el.aria_description("Current page"))
                .child(label.clone())
                .when(!snap.current, |el| {
                    let (roving, key, go) = (roving.clone(), key.clone(), self.on_navigate.clone());
                    el.on_click(move |_, window, cx| {
                        focus_key(&roving, &key, window, cx);
                        if let Some(go) = &go {
                            go(&key, window, cx);
                        }
                    })
                });
            let link =
                self.styling
                    .part(BreadcrumbsPart::Link, link, &snap, themed_link, window, cx);
            let link = roving.update(cx, |r, cx| r.item(key, link, cx));
            let separator = (!snap.current).then(|| {
                let el = div()
                    .id(part_item_id(&id, "separator", key))
                    .child(self.separator.clone());
                self.styling.part(
                    BreadcrumbsPart::Separator,
                    el,
                    &snap,
                    themed_separator,
                    window,
                    cx,
                )
            });
            let item = node(part_item_id(&id, "item", key), Role::ListItem)
                .child(link)
                .children(separator);
            crumbs.push(self.styling.part(
                BreadcrumbsPart::Item,
                item,
                &snap,
                themed_item,
                window,
                cx,
            ));
        }
        let snap = BreadcrumbsSnapshot {
            key: None,
            current: false,
        };
        let list = node(part_id(&id, "list"), Role::List).children(crumbs);
        let list = self
            .styling
            .part(BreadcrumbsPart::List, list, &snap, themed_list, window, cx);
        let (right, left, home, end) = (roving.clone(), roving.clone(), roving.clone(), roving);
        let root = node(id, Role::Navigation)
            .aria_label(self.label.clone())
            .key_context(WP_ROVING)
            .on_action(move |_: &MoveRight, window, cx| {
                rove(&right, |r| r.step(1, false), window, cx);
            })
            .on_action(move |_: &MoveLeft, window, cx| {
                rove(&left, |r| r.step(-1, false), window, cx);
            })
            .on_action(move |_: &MoveFirst, window, cx| {
                rove(&home, RovingFocus::first, window, cx);
            })
            .on_action(move |_: &MoveLast, window, cx| {
                rove(&end, RovingFocus::last, window, cx);
            })
            .child(list);
        self.styling.root(root, &snap, |el, _, _| el, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::TestAppContext;

    use super::*;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{harness, keys, mark, press, tap};

    type Log = Rc<RefCell<Vec<Key>>>;

    fn trail(cx: &mut TestAppContext) -> (Log, &mut gpui::VisualTestContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| {
            let log = held.clone();
            Breadcrumbs::new("trail")
                .item("home", "Home")
                .item("docs", "Docs")
                .item("api", "API")
                .separator("›")
                .on_navigate(move |key, _, _| log.borrow_mut().push(key.clone()))
        });
        (log, cx)
    }

    #[gpui::test]
    fn pressing_an_ancestor_navigates_and_the_current_page_does_not(cx: &mut TestAppContext) {
        let (log, cx) = trail(cx);
        press(cx, "trail-link-docs");
        press(cx, "trail-link-api");
        assert_eq!(*log.borrow(), [Key::from("docs")]);
    }

    #[gpui::test]
    fn the_trail_is_one_tab_stop_that_roves_with_arrows(cx: &mut TestAppContext) {
        let (log, cx) = trail(cx);
        tab(cx);
        tap(cx, "enter");
        keys(cx, "right");
        tap(cx, "enter");
        keys(cx, "end left left left");
        tap(cx, "space");
        assert_eq!(
            *log.borrow(),
            [Key::from("home"), Key::from("docs"), Key::from("home")]
        );
    }

    #[gpui::test]
    fn the_trail_is_a_labelled_navigation_list_of_links(cx: &mut TestAppContext) {
        let (_, _cx) = trail(cx);
        assert_eq!(mark("trail").label, "Navigation");
        assert_eq!(mark("trail-list").label, "List");
        assert_eq!(mark("trail-item-docs").label, "ListItem");
        assert_eq!(mark("trail-link-api").label, "Link");
        assert!(mark("trail-link-home").bounds.origin.x < mark("trail-link-api").bounds.origin.x);
    }

    #[gpui::test]
    fn without_a_handler_links_still_rove_and_press_safely(cx: &mut TestAppContext) {
        let cx = harness(cx, |_, _| {
            Breadcrumbs::new("plain").item("a", "A").item("b", "B")
        });
        press(cx, "plain-link-a");
        tab(cx);
        keys(cx, "right");
        tap(cx, "enter");
        assert_eq!(mark("plain-link-b").label, "Link");
    }
}
