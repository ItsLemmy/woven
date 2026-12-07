use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, AnyElement, App, Bounds, ClickEvent, Div, ElementId, Entity,
    InteractiveElement, IntoElement, KeyboardClickEvent, MouseButton, ParentElement, Pixels,
    Stateful, StatefulInteractiveElement, Styled, Task, Window, canvas, div,
};

use crate::foundation::popper::AnchorHandle;
use crate::foundation::settling::Settling;

pub type OnPress = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
pub type OnHover = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
pub type OnStep = Rc<dyn Fn(&mut Window, &mut App)>;

pub const HOLD_DELAY: Duration = Duration::from_millis(400);
pub const HOLD_EVERY: Duration = Duration::from_millis(60);

#[derive(Clone)]
pub struct TriggerWiring {
    pub on_press: OnPress,
    pub on_hover: Option<OnHover>,
    pub expanded: Option<bool>,
    pub anchor: AnchorHandle,
}

impl TriggerWiring {
    pub fn new(on_press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Self {
            on_press: Rc::new(on_press),
            on_hover: None,
            expanded: None,
            anchor: AnchorHandle::default(),
        }
    }

    pub fn on_hover(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn anchor(mut self, anchor: AnchorHandle) -> Self {
        self.anchor = anchor;
        self
    }
}

pub trait TriggerElement: IntoElement {
    fn wire(self, wiring: TriggerWiring) -> AnyElement;
}

pub fn assistive_click() -> ClickEvent {
    ClickEvent::Keyboard(KeyboardClickEvent::default())
}

impl TriggerElement for Stateful<Div> {
    fn wire(self, wiring: TriggerWiring) -> AnyElement {
        let TriggerWiring {
            on_press,
            on_hover,
            expanded,
            anchor,
        } = wiring;
        let assist = on_press.clone();
        self.on_click(move |click, window, cx| on_press(click, window, cx))
            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                assist(&assistive_click(), window, cx)
            })
            .when_some(on_hover, |el, hover| {
                el.on_hover(move |hovered, window, cx| hover(hovered, window, cx))
            })
            .when_some(expanded, |el, expanded| el.aria_expanded(expanded))
            .child(anchor.track())
            .into_any_element()
    }
}

pub fn admits(disabled: bool, settling: Option<&Settling>, cx: &App) -> bool {
    !disabled && settling.is_none_or(|settling| settling.settled(cx))
}

pub fn pressable(
    el: Stateful<Div>,
    disabled: bool,
    settling: Option<&Settling>,
    on_press: OnPress,
    cx: &App,
) -> Stateful<Div> {
    if disabled {
        return el;
    }
    let settling = settling.cloned().map(Rc::new);
    let blocked = settling.as_ref().is_some_and(|guard| !guard.settled(cx));
    let (guard, assist_guard) = (settling.clone(), settling);
    let assist = on_press.clone();
    el.when(!blocked, |el| el.cursor_pointer())
        .on_click(move |click, window, cx| {
            if admits(false, guard.as_deref(), cx) {
                on_press(click, window, cx);
            }
        })
        .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
            if admits(false, assist_guard.as_deref(), cx) {
                assist(&assistive_click(), window, cx);
            }
        })
}

pub fn hit_slop_layer(
    el: Stateful<Div>,
    id: ElementId,
    slop: Pixels,
    settling: Option<&Settling>,
    on_press: OnPress,
) -> Stateful<Div> {
    if slop <= Pixels::ZERO {
        return el;
    }
    let measured: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let cell = measured.clone();
    let tracker = canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {})
        .absolute()
        .size_full();
    let guard = settling.cloned().map(Rc::new);
    let layer = div()
        .id(id)
        .absolute()
        .top(-slop)
        .bottom(-slop)
        .left(-slop)
        .right(-slop)
        .cursor_pointer()
        .child(tracker)
        .on_click(move |click, window, cx| {
            if measured.get().dilate(-slop).contains(&click.position()) {
                return;
            }
            if admits(false, guard.as_deref(), cx) {
                on_press(click, window, cx);
            }
        });
    el.relative().child(layer)
}

pub struct HoldRepeat {
    delay: Duration,
    every: Duration,
    holding: bool,
    task: Option<Task<()>>,
}

impl HoldRepeat {
    pub const fn new() -> Self {
        Self::with_timing(HOLD_DELAY, HOLD_EVERY)
    }

    pub const fn with_timing(delay: Duration, every: Duration) -> Self {
        Self {
            delay,
            every,
            holding: false,
            task: None,
        }
    }

    pub fn is_holding(&self) -> bool {
        self.holding
    }

    pub fn delay(&self) -> Duration {
        self.delay
    }

    pub fn every(&self) -> Duration {
        self.every
    }

    pub fn stop(&mut self) {
        self.holding = false;
        self.task = None;
    }
}

impl Default for HoldRepeat {
    fn default() -> Self {
        Self::new()
    }
}

fn start_hold(state: &Entity<HoldRepeat>, on_step: OnStep, window: &mut Window, cx: &mut App) {
    on_step(window, cx);
    let executor = cx.background_executor().clone();
    let (delay, every) = state.read_with(cx, |hold, _| (hold.delay, hold.every));
    let weak = state.downgrade();
    let task = window.spawn(cx, async move |cx| {
        executor.timer(delay).await;
        loop {
            let stepped = cx.update(|window, cx| {
                let live = window.is_window_active()
                    && weak.read_with(cx, |hold, _| hold.holding).unwrap_or(false);
                if live {
                    on_step(window, cx);
                }
                live
            });
            if !stepped.unwrap_or(false) {
                weak.update(cx, |hold, _| hold.holding = false).ok();
                break;
            }
            executor.timer(every).await;
        }
    });
    state.update(cx, |hold, _| {
        hold.holding = true;
        hold.task = Some(task);
    });
}

fn stop_hold(state: &Entity<HoldRepeat>, cx: &mut App) {
    state.update(cx, |hold, _| hold.stop());
}

pub fn hold_to_repeat(
    el: Stateful<Div>,
    state: &Entity<HoldRepeat>,
    disabled: bool,
    on_step: OnStep,
) -> Stateful<Div> {
    if disabled {
        return el;
    }
    let (down, up, out) = (state.clone(), state.clone(), state.clone());
    let (step, keyed, assist) = (on_step.clone(), on_step.clone(), on_step);
    el.cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            start_hold(&down, step.clone(), window, cx)
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| stop_hold(&up, cx))
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| stop_hold(&out, cx))
        .on_click(move |click, window, cx| {
            if click.is_keyboard() {
                keyed(window, cx);
            }
        })
        .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
            assist(window, cx)
        })
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{
        AppContext, ElementId, KeyUpEvent, Keystroke, Modifiers, Role, TestAppContext,
        VisualTestContext, div, point, px,
    };

    use super::*;
    use crate::foundation::a11y::node;
    use crate::foundation::bind::keyed;
    use crate::foundation::dismiss::By;
    use crate::foundation::settling::SETTLING;
    use crate::test_support::{advance, harness, keys, mark, press, redraw};

    fn activate(cx: &mut VisualTestContext, key: &'static str) {
        keys(cx, key);
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyUpEvent { keystroke });
        cx.run_until_parked();
    }

    fn foreground(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
    }

    fn counter() -> (Rc<Cell<usize>>, OnStep) {
        let count = Rc::new(Cell::new(0));
        let counted = count.clone();
        (count, Rc::new(move |_, _| counted.set(counted.get() + 1)))
    }

    #[gpui::test]
    fn a_keyboard_click_on_a_pressable_reports_by_keyboard(cx: &mut TestAppContext) {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let saw = seen.clone();
        let handle = cx.update(|cx| cx.focus_handle());
        let tracked = handle.clone();
        let cx = harness(cx, move |_, cx| {
            let saw = saw.clone();
            let press: OnPress = Rc::new(move |click, _, _| saw.borrow_mut().push(By::of(click)));
            pressable(
                node("go", Role::Button).track_focus(&tracked).size(px(30.)),
                false,
                None,
                press,
                cx,
            )
        });
        press(cx, "go");
        cx.update(|window, cx| handle.focus(window, cx));
        redraw(cx);
        activate(cx, "enter");
        activate(cx, "space");
        assert_eq!(
            *seen.borrow(),
            vec![By::Pointer, By::Keyboard, By::Keyboard]
        );
    }

    #[gpui::test]
    fn a_disabled_pressable_ignores_presses(cx: &mut TestAppContext) {
        let (count, step) = counter();
        let cx = harness(cx, move |_, cx| {
            let step = step.clone();
            let press: OnPress = Rc::new(move |_, window, cx| step(window, cx));
            pressable(
                node("off", Role::Button).size(px(30.)),
                true,
                None,
                press,
                cx,
            )
        });
        press(cx, "off");
        assert_eq!(count.get(), 0);
    }

    #[gpui::test]
    fn settling_blocks_presses_for_half_a_second_and_then_admits(cx: &mut TestAppContext) {
        let (count, step) = counter();
        let settling = Rc::new(RefCell::new(Settling::default()));
        let guard = settling.clone();
        let cx = harness(cx, move |_, cx| {
            let step = step.clone();
            let press: OnPress = Rc::new(move |_, window, cx| step(window, cx));
            let guard = guard.borrow();
            pressable(
                node("ok", Role::Button).size(px(30.)),
                false,
                Some(&guard),
                press,
                cx,
            )
        });
        cx.update(|window, cx| {
            settling.borrow_mut().start(cx);
            window.refresh();
        });
        cx.run_until_parked();
        press(cx, "ok");
        advance(cx, 499);
        press(cx, "ok");
        assert_eq!(count.get(), 0, "presses land while the guard settles");
        advance(cx, 1);
        press(cx, "ok");
        assert_eq!(count.get(), 1);
        assert_eq!(SETTLING, Duration::from_millis(500));
    }

    #[gpui::test]
    fn a_wired_trigger_presses_reports_hover_and_tracks_its_anchor(cx: &mut TestAppContext) {
        let pressed = Rc::new(Cell::new(0));
        let hovered = Rc::new(RefCell::new(Vec::new()));
        let anchor = AnchorHandle::default();
        let (p, h, a) = (pressed.clone(), hovered.clone(), anchor.clone());
        let cx = harness(cx, move |_, _| {
            let (p, h) = (p.clone(), h.clone());
            div().p(px(50.)).child(
                node("trigger", Role::Button).size(px(40.)).wire(
                    TriggerWiring::new(move |_, _, _| p.set(p.get() + 1))
                        .on_hover(move |on, _, _| h.borrow_mut().push(*on))
                        .expanded(false)
                        .anchor(a.clone()),
                ),
            )
        });
        let at = mark("trigger").center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        press(cx, "trigger");
        cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(pressed.get(), 1);
        assert_eq!(*hovered.borrow(), vec![true, false]);
        let bounds = anchor.bounds().expect("the trigger tracked its bounds");
        assert_eq!(bounds, mark("trigger").bounds);
    }

    #[gpui::test]
    fn holding_a_stepper_repeats_after_a_delay_and_stops_on_release(cx: &mut TestAppContext) {
        let (count, step) = counter();
        let state = cx.new(|_| HoldRepeat::new());
        let held = state.clone();
        let cx = harness(cx, move |_, _| {
            hold_to_repeat(
                node("inc", Role::Button).size(px(30.)),
                &held,
                false,
                step.clone(),
            )
        });
        foreground(cx);
        let at = mark("inc").center();
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        assert_eq!(count.get(), 1, "the press steps at once");
        advance(cx, 399);
        assert_eq!(count.get(), 1);
        advance(cx, 1);
        assert_eq!(count.get(), 2);
        advance(cx, 60);
        assert_eq!(count.get(), 3);
        advance(cx, 120);
        assert_eq!(count.get(), 5);
        assert!(cx.read(|cx| state.read(cx).is_holding()));
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        advance(cx, 2000);
        assert_eq!(count.get(), 5, "the release stopped the chain");
        assert!(!cx.read(|cx| state.read(cx).is_holding()));
        assert!(!cx.executor().tick(), "no task was left behind");
    }

    #[gpui::test]
    fn releasing_a_hold_outside_the_stepper_stops_it_too(cx: &mut TestAppContext) {
        let (count, step) = counter();
        let state = cx.new(|_| HoldRepeat::with_timing(HOLD_DELAY, HOLD_EVERY));
        let held = state.clone();
        let cx = harness(cx, move |_, _| {
            div().p(px(40.)).child(hold_to_repeat(
                node("dec", Role::Button).size(px(30.)),
                &held,
                false,
                step.clone(),
            ))
        });
        foreground(cx);
        let at = mark("dec").center();
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        advance(cx, 460);
        assert_eq!(count.get(), 3);
        cx.simulate_mouse_move(point(px(2.), px(2.)), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(point(px(2.), px(2.)), MouseButton::Left, Modifiers::none());
        advance(cx, 2000);
        assert_eq!(count.get(), 3);
        assert!(!cx.read(|cx| state.read(cx).is_holding()));
    }

    #[gpui::test]
    fn unmounting_a_held_stepper_drops_its_chain(cx: &mut TestAppContext) {
        let (count, step) = counter();
        let shown = Rc::new(Cell::new(true));
        let visible = shown.clone();
        let (view, cx) = crate::test_support::mount(cx, move |window, cx| {
            let id = ElementId::from("step");
            let held = visible
                .get()
                .then(|| keyed(&id, "hold", window, cx, |_, _| HoldRepeat::new()));
            div().when_some(held, |el, held| {
                el.child(hold_to_repeat(
                    node(id.clone(), Role::Button).size(px(30.)),
                    &held,
                    false,
                    step.clone(),
                ))
            })
        });
        foreground(cx);
        cx.simulate_mouse_down(mark("step").center(), MouseButton::Left, Modifiers::none());
        advance(cx, 460);
        assert_eq!(count.get(), 3);
        shown.set(false);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        advance(cx, 2000);
        assert_eq!(count.get(), 3, "the released state took its task with it");
    }

    #[gpui::test]
    fn a_hold_stops_when_the_window_loses_focus(cx: &mut TestAppContext) {
        let (count, step) = counter();
        let state = cx.new(|_| HoldRepeat::new());
        let held = state.clone();
        let cx = harness(cx, move |_, _| {
            hold_to_repeat(
                node("inc", Role::Button).size(px(30.)),
                &held,
                false,
                step.clone(),
            )
        });
        foreground(cx);
        cx.simulate_mouse_down(mark("inc").center(), MouseButton::Left, Modifiers::none());
        advance(cx, 400);
        assert_eq!(count.get(), 2);
        cx.deactivate_window();
        advance(cx, 2000);
        assert_eq!(count.get(), 2, "a hold never repeats behind another window");
        assert!(!cx.read(|cx| state.read(cx).is_holding()));
    }
}
