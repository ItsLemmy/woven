use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, IntoElement, RenderOnce, Role, Stateful, Window,
};

use crate::foundation::dismiss::{Close, DismissOn};
use crate::foundation::motion;
use crate::foundation::overlay::{Backdrop, FocusPolicy, OverlayCx, OverlayKind};
use crate::foundation::placement::Side;
use crate::foundation::popup::{LayerConfig, drive};
use crate::foundation::settling::SETTLING;

#[derive(IntoElement)]
pub struct Modal {
    layer: LayerConfig,
    scrim: bool,
}

impl Modal {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let mut layer = LayerConfig::new(id.into(), OverlayKind::Modal);
        layer.enter = motion::ms(motion::LARGE);
        Self { layer, scrim: true }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.layer.open = open;
        self
    }

    pub fn dismiss_on(mut self, d: DismissOn) -> Self {
        self.layer.dismiss_on = d;
        self
    }

    pub fn modal(mut self, modal: bool) -> Self {
        self.layer.modal = modal;
        self
    }

    pub fn focus(mut self, policy: FocusPolicy) -> Self {
        self.layer.focus = policy;
        self
    }

    pub fn initial_focus(mut self, handle: &FocusHandle) -> Self {
        self.layer.initial_focus = Some(handle.clone());
        self
    }

    pub fn fallback_focus(mut self, handle: &FocusHandle) -> Self {
        self.layer.fallback_focus = Some(handle.clone());
        self
    }

    pub fn return_focus(mut self, give: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.layer.return_focus = Some(Rc::new(give));
        self
    }

    pub fn role(mut self, role: Role) -> Self {
        self.layer.role = role;
        self
    }

    pub fn scrim(mut self, scrim: bool) -> Self {
        self.scrim = scrim;
        self
    }

    pub fn side(mut self, side: Option<Side>) -> Self {
        self.layer.edge = side;
        self
    }

    pub fn settling(mut self, settle: bool) -> Self {
        self.layer.settling = settle.then_some(SETTLING);
        self
    }

    pub fn motion(mut self, enter: Duration, exit: Duration) -> Self {
        self.layer.enter = enter;
        self.layer.exit = exit;
        self
    }

    pub fn surface(
        mut self,
        f: impl Fn(Stateful<Div>, &mut Window, &mut App) -> Stateful<Div> + 'static,
    ) -> Self {
        self.layer.surface = Some(Rc::new(f));
        self
    }

    pub fn content(
        mut self,
        f: impl Fn(&OverlayCx, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.layer.content = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(&Close, &mut Window, &mut App) + 'static) -> Self {
        self.layer.on_close = Some(Rc::new(f));
        self
    }

    pub fn on_open_change_complete(
        mut self,
        f: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.layer.on_open_change_complete = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Modal {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.layer.backdrop = Some(match (self.scrim, self.layer.modal) {
            (true, _) => Backdrop::Scrim,
            (false, true) => Backdrop::Occlude,
            (false, false) => Backdrop::None,
        });
        drive(self.layer, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{
        FocusHandle, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled,
        TestAppContext, VisualTestContext, div, px,
    };

    use super::*;
    use crate::foundation::a11y::node;
    use crate::foundation::dismiss::{By, Why};
    use crate::foundation::popup::fixtures::{Switch, item};
    use crate::foundation::settling::Settling;
    use crate::test_support::{advance, focused_in, harness, mark, press};

    fn behind(
        cx: &mut TestAppContext,
        dismiss_on: DismissOn,
    ) -> (Switch, Rc<Cell<u32>>, &mut VisualTestContext) {
        let open = Switch::default();
        let clicks = Rc::new(Cell::new(0));
        let (o, c) = (open.clone(), clicks.clone());
        let cx = harness(cx, move |_, _| {
            let c = c.clone();
            div()
                .size_full()
                .child(
                    node("page-button", Role::Button)
                        .size(px(40.))
                        .on_click(move |_, _, _| c.set(c.get() + 1)),
                )
                .child(
                    Modal::new("dialog")
                        .open(o.get())
                        .dismiss_on(dismiss_on)
                        .on_close(o.closer())
                        .content(item("dialog-item")),
                )
        });
        (open, clicks, cx)
    }

    #[gpui::test]
    fn the_backdrop_swallows_an_outside_press_and_closes_the_modal(cx: &mut TestAppContext) {
        let (open, clicks, cx) = behind(cx, DismissOn::MODAL);
        press(cx, "page-button");
        assert_eq!(clicks.get(), 1);
        open.set(cx, true);
        press(cx, "page-button");
        assert_eq!(clicks.get(), 1);
        assert!(!open.get());
        assert_eq!(open.closes(), [Close::new(Why::PressOutside, By::Pointer)]);
    }

    #[gpui::test]
    fn an_alert_backdrop_swallows_an_outside_press_and_stays_open(cx: &mut TestAppContext) {
        let (open, clicks, cx) = behind(cx, DismissOn::ALERT);
        open.set(cx, true);
        press(cx, "page-button");
        press(cx, "dialog-item");
        assert_eq!(clicks.get(), 0);
        assert!(open.get());
        assert!(open.closes().is_empty());
    }

    #[gpui::test]
    fn the_focus_trap_wraps_tab_and_shift_tab_both_ways(cx: &mut TestAppContext) {
        let open = Switch::default();
        let handles: Vec<FocusHandle> =
            cx.update(|cx| (0..4).map(|_| cx.focus_handle().tab_stop(true)).collect());
        let (o, h) = (open.clone(), handles.clone());
        let cx = harness(cx, move |_, _| {
            let inside = h[1..].to_vec();
            div()
                .size_full()
                .child(node("page", Role::Button).track_focus(&h[0]).size(px(20.)))
                .child(
                    Modal::new("dialog")
                        .open(o.get())
                        .on_close(o.closer())
                        .content(move |_, _, _| {
                            div()
                                .flex()
                                .children(inside.iter().enumerate().map(|(ix, handle)| {
                                    node(("field", ix), Role::Button)
                                        .track_focus(handle)
                                        .size(px(20.))
                                }))
                                .into_any_element()
                        }),
                )
        });
        open.set(cx, true);
        let at = |cx: &mut VisualTestContext| (0..4).find(|ix| focused_in(cx, &handles[*ix]));
        assert_eq!(at(cx), Some(1));
        let mut seen = Vec::new();
        for key in [
            "tab",
            "tab",
            "tab",
            "shift-tab",
            "shift-tab",
            "shift-tab",
            "shift-tab",
        ] {
            cx.simulate_keystrokes(key);
            seen.push(at(cx));
        }
        let expected = [2, 3, 1, 3, 2, 1, 3].map(Some);
        assert_eq!(seen, expected);
    }

    #[gpui::test]
    fn a_sheet_hugs_its_edge_at_full_height(cx: &mut TestAppContext) {
        let open = Switch::default();
        let o = open.clone();
        let cx = harness(cx, move |_, _| {
            Modal::new("drawer")
                .open(o.get())
                .side(Some(Side::Left))
                .on_close(o.closer())
                .content(|_, _, _| {
                    node("drawer-body", Role::Group)
                        .w(px(120.))
                        .into_any_element()
                })
        });
        open.set(cx, true);
        advance(cx, 1_000);
        let viewport = cx.update(|window, _| window.viewport_size());
        let surface = mark("drawer-surface").bounds;
        assert_eq!(surface.origin.x, px(0.));
        assert_eq!(surface.origin.y, px(0.));
        assert_eq!(surface.size.height, viewport.height);
        assert_eq!(surface.size.width, px(120.));
    }

    #[gpui::test]
    fn a_centered_modal_sits_in_the_middle_of_the_viewport(cx: &mut TestAppContext) {
        let open = Switch::default();
        let o = open.clone();
        let cx = harness(cx, move |_, _| {
            Modal::new("dialog")
                .open(o.get())
                .on_close(o.closer())
                .content(|_, _, _| node("body", Role::Group).size(px(100.)).into_any_element())
        });
        open.set(cx, true);
        advance(cx, 1_000);
        let viewport = cx.update(|window, _| window.viewport_size());
        let center = mark("dialog-surface").bounds.center();
        assert_eq!(center.x, viewport.width / 2.);
        assert_eq!(center.y, viewport.height / 2.);
    }

    #[gpui::test]
    fn settling_holds_presses_until_the_modal_has_been_open_long_enough(cx: &mut TestAppContext) {
        let open = Switch::default();
        let seen: Rc<RefCell<Option<Settling>>> = Rc::default();
        let (o, s) = (open.clone(), seen.clone());
        let cx = harness(cx, move |_, _| {
            let s = s.clone();
            Modal::new("dialog")
                .open(o.get())
                .settling(true)
                .on_close(o.closer())
                .content(move |ocx, _, _| {
                    *s.borrow_mut() = ocx.settling.clone();
                    div().id("body").size(px(10.)).into_any_element()
                })
        });
        open.set(cx, true);
        let settled = |cx: &mut VisualTestContext| {
            let settling = seen.borrow().clone().expect("settling reaches content");
            cx.update(|_, cx| settling.settled(cx))
        };
        assert!(!settled(cx));
        advance(cx, 499);
        assert!(!settled(cx));
        advance(cx, 1);
        assert!(settled(cx));
    }
}
