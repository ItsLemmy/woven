use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use crate::foundation::a11y::node;
use crate::foundation::bind::{Controlled, keyed};
use crate::foundation::motion::Transition;
use crate::foundation::motion::drive;
use crate::foundation::motion::reveal;
use crate::foundation::styling::{Styling, part_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::navigation::support::{Render, render_fn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollapsiblePart {
    Trigger,
    Chevron,
    Content,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollapsibleSnapshot {
    pub open: bool,
    pub disabled: bool,
}

#[derive(IntoElement)]
pub struct Collapsible {
    id: ElementId,
    open: Controlled<bool>,
    disabled: bool,
    label: SharedString,
    trigger: Option<AnyElement>,
    content: Option<Render>,
    styling: Styling<CollapsibleSnapshot, CollapsiblePart>,
}

impl_primitive!(Collapsible {
    snapshot: CollapsibleSnapshot,
    part: CollapsiblePart
});

impl Collapsible {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            open: Controlled::new(false),
            disabled: false,
            label: SharedString::default(),
            trigger: None,
            content: None,
            styling: Styling::new(),
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = self.open.value(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.default_value(open);
        self
    }

    pub fn on_open_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    pub fn content<E: IntoElement>(
        mut self,
        f: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(render_fn(f));
        self
    }
}

fn themed_trigger(el: Stateful<Div>, snap: &CollapsibleSnapshot, theme: &Theme) -> Stateful<Div> {
    let (hover, focus) = (theme.color.hover, theme.focus_ring());
    el.flex()
        .items_center()
        .gap(theme.space.sm)
        .h(theme.size.control)
        .px(theme.space.sm)
        .rounded(theme.radius.md)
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

fn themed_chevron(el: Stateful<Div>, snap: &CollapsibleSnapshot, theme: &Theme) -> Stateful<Div> {
    el.w(theme.size.icon_sm)
        .text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
        .child(match snap.open {
            true => "▾",
            false => "▸",
        })
}

fn themed_content(el: Stateful<Div>, _: &CollapsibleSnapshot, theme: &Theme) -> Stateful<Div> {
    el.text_size(theme.text.ui)
        .text_color(theme.color.text_muted)
}

impl RenderOnce for Collapsible {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let theme = Theme::of(window, cx);
        let bound = self.open.bind(&id, window, cx);
        let open = *bound.get();
        let snap = CollapsibleSnapshot {
            open,
            disabled: self.disabled,
        };
        let focus = keyed(&id, "focus", window, cx, |_, cx| {
            cx.focus_handle().tab_stop(true)
        });
        let focus = focus.read(cx).clone();
        let chevron = self.styling.part(
            CollapsiblePart::Chevron,
            div().id(part_id(&id, "chevron")),
            &snap,
            themed_chevron,
            window,
            cx,
        );
        let label = self.label.clone();
        let trigger = node(part_id(&id, "trigger"), Role::Button)
            .aria_expanded(open)
            .when(!label.is_empty(), |el| el.aria_label(label.clone()))
            .track_focus(&focus)
            .when(!self.disabled, |el| {
                el.on_click(move |_, window, cx| bound.set(!open, window, cx))
            })
            .child(chevron)
            .child(label)
            .children(self.trigger);
        let trigger = self.styling.part(
            CollapsiblePart::Trigger,
            trigger,
            &snap,
            themed_trigger,
            window,
            cx,
        );
        let motion = theme.motion.small;
        let transition = keyed(&id, "reveal", window, cx, move |_, _| {
            Transition::new(motion)
        });
        let content = drive(&transition, open, window, cx).map(|shown| {
            let body = (self.content.as_ref())
                .map(|render| render(window, cx))
                .unwrap_or_else(|| div().into_any_element());
            let region = node(part_id(&id, "content"), Role::Region)
                .when(!self.label.is_empty(), |el| {
                    el.aria_label(self.label.clone())
                });
            let region = self.styling.part(
                CollapsiblePart::Content,
                region,
                &snap,
                themed_content,
                window,
                cx,
            );
            reveal(
                region,
                &shown,
                div().pt(theme.space.xs).child(body).into_any_element(),
            )
        });
        let root = node(id, Role::Group).child(trigger).children(content);
        self.styling
            .root(root, &snap, |el, _, _| el.flex().flex_col(), window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::foundation::probe;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{advance, harness, mark, mount, press, redraw, tap};

    type Log = Rc<RefCell<Vec<bool>>>;

    fn details(log: &Log) -> Collapsible {
        let log = log.clone();
        Collapsible::new("more")
            .label("Advanced")
            .content(|_, _| node("more-body", Role::GenericContainer).size(px(60.)))
            .on_open_change(move |open, _, _| log.borrow_mut().push(*open))
    }

    fn with(
        cx: &mut TestAppContext,
        make: impl Fn(&Log) -> Collapsible + 'static,
    ) -> (Log, &mut VisualTestContext) {
        let log: Log = Rc::default();
        let held = log.clone();
        let cx = harness(cx, move |_, _| make(&held));
        (log, cx)
    }

    fn shown() -> bool {
        probe::find("more-body").is_some()
    }

    #[gpui::test]
    fn pressing_the_trigger_reveals_the_content_by_growing_its_height(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, details);
        assert!(!shown());
        press(cx, "more-trigger");
        advance(cx, 55);
        redraw(cx);
        let opening = mark("more-content").bounds.size.height;
        advance(cx, 200);
        redraw(cx);
        let open = mark("more-content").bounds.size.height;
        assert!(
            px(0.) < opening && opening < open,
            "{opening:?} then {open:?}"
        );
        assert!(shown() && open >= px(60.));
        press(cx, "more-trigger");
        assert!(shown(), "the content stays while it collapses");
        advance(cx, 200);
        assert!(!shown());
        assert_eq!(*log.borrow(), [true, false]);
    }

    #[gpui::test]
    fn enter_and_space_toggle_the_focused_trigger(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, details);
        tab(cx);
        tap(cx, "enter");
        tap(cx, "space");
        assert_eq!(*log.borrow(), [true, false]);
    }

    #[gpui::test]
    fn a_controlled_collapsible_reports_but_follows_its_owner(cx: &mut TestAppContext) {
        let (log, cx) = with(cx, |log| details(log).open(true));
        assert!(shown());
        press(cx, "more-trigger");
        advance(cx, 200);
        assert!(shown());
        assert_eq!(*log.borrow(), [false]);
    }

    #[gpui::test]
    fn a_disabled_collapsible_keeps_its_tab_stop_but_ignores_presses_and_keys(
        cx: &mut TestAppContext,
    ) {
        let (log, cx) = with(cx, |log| details(log).disabled(true).default_open(true));
        assert!(shown());
        press(cx, "more-trigger");
        tab(cx);
        assert!(
            cx.update(|window, cx| window.focused(cx).is_some()),
            "the disabled trigger stayed focusable"
        );
        tap(cx, "enter");
        tap(cx, "space");
        assert!(log.borrow().is_empty());
        assert_eq!(mark("more-trigger").label, "Button");
        assert_eq!(mark("more-content").label, "Region");
    }

    #[gpui::test]
    fn a_settled_collapsible_keeps_no_timer_and_never_rerenders(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, |_, _| details(&Rc::default()));
        press(cx, "more-trigger");
        advance(cx, 200);
        let before = cx.read(|cx| view.read(cx).renders().count());
        advance(cx, 60 * 60 * 1000);
        assert_eq!(cx.read(|cx| view.read(cx).renders().count()), before);
    }
}
