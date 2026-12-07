use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
};

use crate::foundation::a11y::{node, orientation};
use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveUp, WP_ROVING,
};
use crate::foundation::bind::keyed;
use crate::foundation::collection::Key;
use crate::foundation::press::OnPress;
use crate::foundation::roving::RovingFocus;
use crate::foundation::roving::focus_key;
use crate::foundation::roving::rove;
use crate::foundation::styling::Styling;
use crate::foundation::styling::part_item_id;
use crate::foundation::theme::Theme;
use crate::impl_primitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarPart {
    Item,
    Separator,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarSnapshot {
    pub vertical: bool,
    pub key: Option<Key>,
    pub disabled: bool,
    pub pressed: Option<bool>,
    pub custom: bool,
}

enum Body {
    Custom(Box<Stateful<Div>>),
    Button {
        label: SharedString,
        on_press: Option<OnPress>,
        pressed: Option<bool>,
    },
}

pub struct ToolbarItem {
    key: Key,
    body: Body,
    disabled: bool,
}

impl ToolbarItem {
    pub fn new(key: impl Into<Key>, el: Stateful<Div>) -> Self {
        Self {
            key: key.into(),
            body: Body::Custom(Box::new(el)),
            disabled: false,
        }
    }

    pub fn button(key: impl Into<Key>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            body: Body::Button {
                label: label.into(),
                on_press: None,
                pressed: None,
            },
            disabled: false,
        }
    }

    pub fn on_press(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        if let Body::Button { on_press, .. } = &mut self.body {
            *on_press = Some(Rc::new(f));
        }
        self
    }

    pub fn pressed(mut self, value: bool) -> Self {
        if let Body::Button { pressed, .. } = &mut self.body {
            *pressed = Some(value);
        }
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

enum Entry {
    Item(Box<ToolbarItem>),
    Separator,
}

#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    vertical: bool,
    disabled: bool,
    looping: bool,
    label: Option<SharedString>,
    entries: Vec<Entry>,
    styling: Styling<ToolbarSnapshot, ToolbarPart>,
}

impl_primitive!(Toolbar {
    snapshot: ToolbarSnapshot,
    part: ToolbarPart
});

impl Toolbar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            vertical: false,
            disabled: false,
            looping: true,
            label: None,
            entries: Vec::new(),
            styling: Styling::new(),
        }
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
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

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn item(mut self, item: ToolbarItem) -> Self {
        self.entries.push(Entry::Item(Box::new(item)));
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }
}

fn themed_root(el: Stateful<Div>, snap: &ToolbarSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .when(snap.vertical, |el| el.flex_col())
        .items_center()
        .gap(theme.space.xxs)
        .p(theme.space.xxs)
        .rounded(theme.radius.md)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.surface)
}

fn themed_item(el: Stateful<Div>, snap: &ToolbarSnapshot, theme: &Theme) -> Stateful<Div> {
    let ring = theme.focus_ring_inset();
    if snap.custom {
        return el.focus_visible(ring);
    }
    let (hover, pressed) = (theme.color.hover, theme.color.pressed);
    el.flex()
        .items_center()
        .justify_center()
        .h(theme.size.control_sm)
        .min_w(theme.size.control_sm)
        .px(theme.space.sm)
        .rounded(theme.radius.sm)
        .text_size(theme.text.ui)
        .text_color(match snap.disabled {
            true => theme.color.text_disabled,
            false => theme.color.text,
        })
        .when(snap.pressed == Some(true), |el| {
            el.bg(theme.color.accent_soft)
        })
        .when(!snap.disabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
        })
        .focus_visible(ring)
}

fn themed_separator(el: Stateful<Div>, snap: &ToolbarSnapshot, theme: &Theme) -> Stateful<Div> {
    let el = el.flex_none().bg(theme.color.border);
    match snap.vertical {
        true => el
            .h(theme.size.hairline)
            .w(theme.size.control_sm)
            .my(theme.space.xxs),
        false => el
            .w(theme.size.hairline)
            .h(theme.size.control_sm)
            .mx(theme.space.xxs),
    }
}

fn moved(
    roving: &Entity<RovingFocus>,
    pick: impl FnOnce(&RovingFocus) -> Option<Key>,
    window: &mut Window,
    cx: &mut App,
) {
    rove(roving, pick, window, cx);
}

impl RenderOnce for Toolbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Toolbar {
            id,
            vertical,
            disabled,
            looping,
            label,
            entries,
            styling,
        } = self;
        let roving = keyed(&id, "roving", window, cx, |_, _| RovingFocus::new());
        roving.update(cx, |r, _| {
            r.set_items(entries.iter().filter_map(|entry| match entry {
                Entry::Item(item) => Some((item.key.clone(), false)),
                Entry::Separator => None,
            }));
        });
        let mut children = Vec::with_capacity(entries.len());
        let mut separators = 0usize;
        for entry in entries {
            let item = match entry {
                Entry::Item(item) => *item,
                Entry::Separator => {
                    separators += 1;
                    let snap = ToolbarSnapshot {
                        vertical,
                        key: None,
                        disabled,
                        pressed: None,
                        custom: false,
                    };
                    let key = Key::from(separators.to_string());
                    let el = orientation(
                        node(part_item_id(&id, "separator", &key), Role::Splitter),
                        !vertical,
                    );
                    children.push(styling.part(
                        ToolbarPart::Separator,
                        el,
                        &snap,
                        themed_separator,
                        window,
                        cx,
                    ));
                    continue;
                }
            };
            let off = item.disabled || disabled;
            let (el, pressed, custom) = match item.body {
                Body::Custom(el) => (*el, None, true),
                Body::Button {
                    label,
                    on_press,
                    pressed,
                } => {
                    let el = node(part_item_id(&id, "item", &item.key), Role::Button)
                        .aria_label(label.clone())
                        .when_some(pressed, |el, on| {
                            el.aria_toggled(crate::foundation::a11y::toggled(Some(on)))
                        })
                        .child(label)
                        .when_some(on_press.filter(|_| !off), |el, on_press| {
                            el.on_click(move |click, window, cx| on_press(click, window, cx))
                        });
                    (el, pressed, false)
                }
            };
            let snap = ToolbarSnapshot {
                vertical,
                key: Some(item.key.clone()),
                disabled: off,
                pressed,
                custom,
            };
            let el = el.when(!off, |el| {
                let (roving, key) = (roving.clone(), item.key.clone());
                el.on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                    focus_key(&roving, &key, window, cx)
                })
            });
            let el = styling.part(ToolbarPart::Item, el, &snap, themed_item, window, cx);
            children.push(roving.update(cx, |r, cx| r.item(&item.key, el, cx)));
        }
        let snap = ToolbarSnapshot {
            vertical,
            key: None,
            disabled,
            pressed: None,
            custom: false,
        };
        let (next, prev) = (roving.clone(), roving.clone());
        let (home, end) = (roving.clone(), roving);
        let root = orientation(node(id, Role::Toolbar), vertical)
            .key_context(WP_ROVING)
            .when_some(label, |el, label| el.aria_label(label))
            .when(vertical, |el| {
                let (next, prev) = (next.clone(), prev.clone());
                el.on_action(move |_: &MoveDown, window, cx| {
                    moved(&next, |r| r.step(1, looping), window, cx)
                })
                .on_action(move |_: &MoveUp, window, cx| {
                    moved(&prev, |r| r.step(-1, looping), window, cx)
                })
            })
            .when(!vertical, |el| {
                el.on_action(move |_: &MoveRight, window, cx| {
                    moved(&next, |r| r.step(1, looping), window, cx)
                })
                .on_action(move |_: &MoveLeft, window, cx| {
                    moved(&prev, |r| r.step(-1, looping), window, cx)
                })
            })
            .on_action(move |_: &MoveFirst, window, cx| {
                moved(&home, RovingFocus::first, window, cx)
            })
            .on_action(move |_: &MoveLast, window, cx| moved(&end, RovingFocus::last, window, cx))
            .children(children);
        styling.root(root, &snap, themed_root, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{harness, keys, mark, press, tap};

    type Log = Rc<RefCell<Vec<&'static str>>>;

    fn bar(log: &Log, vertical: bool) -> Toolbar {
        let button = |key: &'static str| {
            let log = log.clone();
            ToolbarItem::button(key, key).on_press(move |_, _, _| log.borrow_mut().push(key))
        };
        let custom = {
            let log = log.clone();
            node("zoom", Role::Slider)
                .size(px(30.))
                .on_click(move |_, _, _| log.borrow_mut().push("zoom"))
        };
        Toolbar::new("bar")
            .vertical(vertical)
            .aria_label("Formatting")
            .item(button("bold").pressed(true))
            .item(button("italic").disabled(true))
            .item(button("code"))
            .separator()
            .item(ToolbarItem::new("zoom", custom))
    }

    fn with(cx: &mut TestAppContext, vertical: bool) -> (Log, &mut VisualTestContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| bar(&held, vertical));
        (log, cx)
    }

    #[gpui::test]
    fn arrows_rove_across_mixed_items_landing_on_disabled_ones_and_skipping_separators(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, false);
        tab(cx);
        tap(cx, "enter");
        keys(cx, "right");
        tap(cx, "enter");
        tap(cx, "space");
        assert_eq!(
            *log.borrow(),
            ["bold"],
            "the disabled item took focus and did nothing"
        );
        keys(cx, "right");
        tap(cx, "enter");
        keys(cx, "right");
        tap(cx, "space");
        keys(cx, "right");
        tap(cx, "enter");
        assert_eq!(*log.borrow(), ["bold", "code", "zoom", "bold"]);
    }

    #[gpui::test]
    fn home_and_end_jump_and_the_toolbar_is_one_tab_stop(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, false);
        tab(cx);
        keys(cx, "end");
        tap(cx, "enter");
        keys(cx, "home");
        tap(cx, "enter");
        tab(cx);
        tap(cx, "enter");
        assert_eq!(
            *log.borrow(),
            ["zoom", "bold", "bold"],
            "tab wrapped back into the one stop"
        );
    }

    #[gpui::test]
    fn a_vertical_toolbar_roves_with_up_and_down(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, true);
        tab(cx);
        keys(cx, "right");
        tap(cx, "enter");
        keys(cx, "down down");
        tap(cx, "enter");
        keys(cx, "up up up");
        tap(cx, "enter");
        assert_eq!(*log.borrow(), ["bold", "code", "zoom"]);
    }

    #[gpui::test]
    fn pointer_presses_reach_enabled_items_only_and_roles_are_exposed(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, false);
        press(cx, "bar-item-italic");
        press(cx, "bar-item-code");
        press(cx, "zoom");
        assert_eq!(*log.borrow(), ["code", "zoom"]);
        assert_eq!(mark("bar").label, "Toolbar");
        assert_eq!(mark("bar-separator-1").label, "Splitter");
        assert_eq!(mark("bar-item-bold").label, "Button");
    }

    #[gpui::test]
    fn a_disabled_toolbar_ignores_presses_and_keys(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| bar(&held, false).disabled(true));
        press(cx, "bar-item-bold");
        tab(cx);
        tap(cx, "enter");
        assert!(log.borrow().is_empty());
    }

    #[gpui::test]
    fn a_disabled_toolbar_keeps_one_tab_stop_and_arrows_still_move(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| bar(&held, false).disabled(true));
        tab(cx);
        tap(cx, "space");
        keys(cx, "right right right");
        tap(cx, "enter");
        assert_eq!(*log.borrow(), ["zoom"], "focus reached the last item");
    }

    #[gpui::test]
    fn without_looping_arrows_stop_at_the_ends(cx: &mut TestAppContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| bar(&held, false).looping(false));
        tab(cx);
        keys(cx, "left");
        tap(cx, "enter");
        keys(cx, "end right");
        tap(cx, "enter");
        assert_eq!(*log.borrow(), ["bold", "zoom"]);
    }
}
