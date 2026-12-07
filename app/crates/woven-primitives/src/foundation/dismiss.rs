use std::cell::Cell;
use std::rc::{Rc, Weak};

use gpui::{App, Bounds, ClickEvent, Pixels, Point, Window};

use crate::foundation::popper::AnchorHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    Escape,
    Toggled,
    CloseCommand,
    PressOutside,
    FocusLeft,
    WindowLeft,
    PointerLeft,
    Chosen,
    Expired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum By {
    Pointer,
    Keyboard,
    Code,
    Assistive,
}

impl By {
    pub fn of(click: &ClickEvent) -> Self {
        if click.is_keyboard() {
            By::Keyboard
        } else {
            By::Pointer
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Close {
    pub why: Why,
    pub by: By,
}

impl Close {
    pub const fn new(why: Why, by: By) -> Self {
        Self { why, by }
    }

    pub fn escape(composing: bool) -> Option<Self> {
        (!composing).then_some(Self::new(Why::Escape, By::Keyboard))
    }

    pub fn gives_back(&self) -> bool {
        matches!(
            self.why,
            Why::Escape | Why::Toggled | Why::CloseCommand | Why::PressOutside | Why::Chosen
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Escape {
    No,
    Consume,
    Observe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DismissOn {
    pub escape: Escape,
    pub press_outside: bool,
    pub focus_outside: bool,
    pub window_blur: bool,
}

impl DismissOn {
    pub const POPOVER: Self = Self {
        escape: Escape::Consume,
        press_outside: true,
        focus_outside: true,
        window_blur: false,
    };
    pub const MENU: Self = Self {
        escape: Escape::Consume,
        press_outside: true,
        focus_outside: true,
        window_blur: true,
    };
    pub const MODAL: Self = Self {
        escape: Escape::Consume,
        press_outside: true,
        focus_outside: false,
        window_blur: false,
    };
    pub const ALERT: Self = Self {
        escape: Escape::Consume,
        press_outside: false,
        focus_outside: false,
        window_blur: false,
    };
    pub const TOOLTIP: Self = Self {
        escape: Escape::Observe,
        press_outside: true,
        focus_outside: false,
        window_blur: true,
    };
}

pub type LayerBounds = Rc<Cell<Option<Bounds<Pixels>>>>;

pub type OnClose = Rc<dyn Fn(Close, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LayerId(pub u64);

#[derive(Clone)]
pub struct LayerOptions {
    pub modal: bool,
    pub dismiss_on: DismissOn,
    pub bounds: LayerBounds,
    pub also_inside: Vec<AnchorHandle>,
    pub close: OnClose,
}

pub struct LayerToken {
    id: LayerId,
    _alive: Rc<()>,
}

impl LayerToken {
    pub fn id(&self) -> LayerId {
        self.id
    }
}

struct Layer {
    id: LayerId,
    alive: Weak<()>,
    options: LayerOptions,
}

#[derive(Default)]
pub struct DismissStack {
    next: u64,
    layers: Vec<Layer>,
}

impl DismissStack {
    fn prune(&mut self) {
        self.layers.retain(|layer| layer.alive.strong_count() > 0);
    }

    pub fn push(&mut self, options: LayerOptions) -> LayerToken {
        self.prune();
        self.next += 1;
        let id = LayerId(self.next);
        let alive = Rc::new(());
        self.layers.push(Layer {
            id,
            alive: Rc::downgrade(&alive),
            options,
        });
        LayerToken { id, _alive: alive }
    }

    pub fn is_empty(&mut self) -> bool {
        self.prune();
        self.layers.is_empty()
    }

    pub fn len(&mut self) -> usize {
        self.prune();
        self.layers.len()
    }

    pub fn options(&mut self, layer: LayerId) -> Option<&LayerOptions> {
        self.prune();
        (self.layers.iter())
            .find(|each| each.id == layer)
            .map(|each| &each.options)
    }

    pub fn closer(&mut self, layer: LayerId) -> Option<OnClose> {
        self.options(layer).map(|options| options.close.clone())
    }

    pub fn escape_target(&mut self) -> Option<(LayerId, Escape)> {
        self.prune();
        for layer in self.layers.iter().rev() {
            match layer.options.dismiss_on.escape {
                Escape::No if layer.options.modal => return None,
                Escape::No => {}
                policy => return Some((layer.id, policy)),
            }
        }
        None
    }

    pub fn press_closes(&mut self, layer: LayerId, at: Point<Pixels>) -> bool {
        self.prune();
        let Some(ix) = self.index(layer) else {
            return false;
        };
        self.layers[ix].options.dismiss_on.press_outside
            && !self.blocked_at(ix)
            && !self.shielded_at(ix)
            && !self.inside_from(ix, at)
    }

    pub fn inside_or_above(&mut self, layer: LayerId, at: Point<Pixels>) -> bool {
        self.prune();
        self.index(layer).is_some_and(|ix| self.inside_from(ix, at))
    }

    pub fn depth(&mut self, layer: LayerId) -> usize {
        self.prune();
        self.index(layer).unwrap_or(self.layers.len())
    }

    pub fn top(&mut self) -> Option<LayerId> {
        self.prune();
        self.layers.last().map(|layer| layer.id)
    }

    pub fn contains(&mut self, layer: LayerId) -> bool {
        self.prune();
        self.index(layer).is_some()
    }

    pub fn modal_above(&mut self, layer: LayerId) -> bool {
        self.prune();
        self.index(layer).is_some_and(|ix| self.blocked_at(ix))
    }

    pub fn ids(&mut self) -> Vec<LayerId> {
        self.prune();
        self.layers.iter().map(|layer| layer.id).collect()
    }

    fn index(&self, layer: LayerId) -> Option<usize> {
        self.layers.iter().position(|each| each.id == layer)
    }

    fn blocked_at(&self, ix: usize) -> bool {
        self.layers[ix + 1..]
            .iter()
            .any(|above| above.options.modal)
    }

    fn shielded_at(&self, ix: usize) -> bool {
        self.layers[ix].options.modal
            && self.layers[ix + 1..].iter().any(|above| {
                let on = above.options.dismiss_on;
                on.press_outside && on.escape != Escape::Observe
            })
    }

    fn inside_from(&self, ix: usize, at: Point<Pixels>) -> bool {
        self.layers[ix..].iter().any(|layer| layer.holds(at))
    }
}

impl Layer {
    fn holds(&self, at: Point<Pixels>) -> bool {
        let inside = |bounds: Option<Bounds<Pixels>>| bounds.is_some_and(|b| b.contains(&at));
        inside(self.options.bounds.get())
            || (self.options.also_inside.iter()).any(|anchor| inside(anchor.bounds()))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Size, point, px};

    use super::*;

    const WHYS: [Why; 9] = [
        Why::Escape,
        Why::Toggled,
        Why::CloseCommand,
        Why::PressOutside,
        Why::FocusLeft,
        Why::WindowLeft,
        Why::PointerLeft,
        Why::Chosen,
        Why::Expired,
    ];

    fn options() -> LayerOptions {
        LayerOptions {
            modal: false,
            dismiss_on: DismissOn::POPOVER,
            bounds: LayerBounds::default(),
            also_inside: Vec::new(),
            close: Rc::new(|_, _, _| {}),
        }
    }

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), Size::new(px(w), px(h)))
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn layer(bounds: Bounds<Pixels>, dismiss_on: DismissOn, modal: bool) -> LayerOptions {
        LayerOptions {
            modal,
            dismiss_on,
            bounds: Rc::new(Cell::new(Some(bounds))),
            ..options()
        }
    }

    #[test]
    fn dropping_a_token_removes_its_layer() {
        let mut stack = DismissStack::default();
        let first = stack.push(options());
        let second = stack.push(options());
        assert_ne!(first.id(), second.id());
        assert_eq!(stack.len(), 2);
        drop(first);
        assert_eq!(stack.len(), 1);
        assert!(stack.closer(second.id()).is_some());
        drop(second);
        assert!(stack.is_empty());
    }

    #[test]
    fn escape_while_composing_closes_nothing() {
        assert_eq!(Close::escape(true), None);
        assert_eq!(
            Close::escape(false),
            Some(Close::new(Why::Escape, By::Keyboard))
        );
    }

    #[test]
    fn only_closes_the_user_asked_for_give_the_keyboard_back() {
        let giving: Vec<Why> = (WHYS.into_iter())
            .filter(|&why| Close::new(why, By::Pointer).gives_back())
            .collect();
        assert_eq!(
            giving,
            [
                Why::Escape,
                Why::Toggled,
                Why::CloseCommand,
                Why::PressOutside,
                Why::Chosen
            ]
        );
        for by in [By::Pointer, By::Keyboard, By::Code, By::Assistive] {
            assert!(Close::new(Why::Chosen, by).gives_back());
            assert!(Close::new(Why::PressOutside, by).gives_back());
            assert!(!Close::new(Why::FocusLeft, by).gives_back());
        }
    }

    #[test]
    fn escape_targets_topmost_non_ignoring_layer() {
        let mut stack = DismissStack::default();
        let bottom = stack.push(options());
        let middle = stack.push(options());
        let top = stack.push(LayerOptions {
            dismiss_on: DismissOn {
                escape: Escape::No,
                ..DismissOn::POPOVER
            },
            ..options()
        });
        assert_eq!(stack.escape_target(), Some((middle.id(), Escape::Consume)));
        drop(top);
        drop(middle);
        assert_eq!(stack.escape_target(), Some((bottom.id(), Escape::Consume)));
    }

    #[test]
    fn escape_on_an_empty_stack_targets_nothing() {
        let mut stack = DismissStack::default();
        assert_eq!(stack.escape_target(), None);
        let token = stack.push(options());
        drop(token);
        assert_eq!(stack.escape_target(), None);
    }

    #[test]
    fn a_tooltip_observes_escape_and_a_popover_consumes_it() {
        let mut stack = DismissStack::default();
        let popover = stack.push(options());
        assert_eq!(stack.escape_target(), Some((popover.id(), Escape::Consume)));
        let tooltip = stack.push(LayerOptions {
            dismiss_on: DismissOn::TOOLTIP,
            ..options()
        });
        assert_eq!(stack.escape_target(), Some((tooltip.id(), Escape::Observe)));
    }

    #[test]
    fn a_modal_that_ignores_escape_shields_the_layers_below_it() {
        let mut stack = DismissStack::default();
        let _popover = stack.push(options());
        let _modal = stack.push(LayerOptions {
            modal: true,
            dismiss_on: DismissOn {
                escape: Escape::No,
                ..DismissOn::MODAL
            },
            ..options()
        });
        assert_eq!(stack.escape_target(), None);
    }

    #[test]
    fn a_dead_token_is_pruned_before_escape_picks_a_target() {
        let mut stack = DismissStack::default();
        let bottom = stack.push(options());
        let top = stack.push(options());
        drop(top);
        assert_eq!(stack.escape_target(), Some((bottom.id(), Escape::Consume)));
        assert_eq!(stack.ids(), vec![bottom.id()]);
    }

    #[test]
    fn a_press_outside_every_layer_closes_the_lowest_one() {
        let mut stack = DismissStack::default();
        let lower = stack.push(layer(rect(0., 0., 100., 100.), DismissOn::POPOVER, false));
        let upper = stack.push(layer(rect(200., 0., 100., 100.), DismissOn::MENU, false));
        let outside = at(500., 500.);
        assert!(stack.press_closes(lower.id(), outside));
        assert!(stack.press_closes(upper.id(), outside));
    }

    #[test]
    fn a_press_inside_an_upper_layer_keeps_the_lower_one() {
        let mut stack = DismissStack::default();
        let lower = stack.push(layer(rect(0., 0., 100., 100.), DismissOn::POPOVER, false));
        let upper = stack.push(layer(rect(200., 0., 100., 100.), DismissOn::MENU, false));
        let in_upper = at(250., 50.);
        assert!(!stack.press_closes(lower.id(), in_upper));
        assert!(stack.inside_or_above(lower.id(), in_upper));
        assert!(!stack.press_closes(upper.id(), in_upper));
    }

    #[test]
    fn a_press_inside_a_lower_layer_closes_the_upper_one() {
        let mut stack = DismissStack::default();
        let lower = stack.push(layer(rect(0., 0., 100., 100.), DismissOn::POPOVER, false));
        let upper = stack.push(layer(rect(200., 0., 100., 100.), DismissOn::MENU, false));
        let in_lower = at(50., 50.);
        assert!(!stack.press_closes(lower.id(), in_lower));
        assert!(stack.press_closes(upper.id(), in_lower));
        assert!(!stack.inside_or_above(upper.id(), in_lower));
    }

    #[test]
    fn a_press_on_the_trigger_counts_as_inside() {
        let mut stack = DismissStack::default();
        let trigger = AnchorHandle::new();
        trigger.set(Some(rect(0., 300., 80., 24.)));
        let popover = stack.push(LayerOptions {
            also_inside: vec![trigger.clone()],
            ..layer(rect(0., 0., 100., 100.), DismissOn::POPOVER, false)
        });
        assert!(!stack.press_closes(popover.id(), at(10., 310.)));
        trigger.set(None);
        assert!(stack.press_closes(popover.id(), at(10., 310.)));
    }

    #[test]
    fn a_modal_above_blocks_presses_from_closing_lower_layers() {
        let mut stack = DismissStack::default();
        let lower = stack.push(layer(rect(0., 0., 100., 100.), DismissOn::POPOVER, false));
        let modal = stack.push(layer(rect(200., 200., 100., 100.), DismissOn::MODAL, true));
        let outside = at(500., 500.);
        assert!(stack.modal_above(lower.id()));
        assert!(!stack.press_closes(lower.id(), outside));
        assert!(stack.press_closes(modal.id(), outside));
        drop(modal);
        assert!(!stack.modal_above(lower.id()));
        assert!(stack.press_closes(lower.id(), outside));
    }

    #[test]
    fn a_layer_above_a_modal_still_closes_on_an_outside_press() {
        let mut stack = DismissStack::default();
        let modal = stack.push(layer(rect(0., 0., 400., 400.), DismissOn::MODAL, true));
        let menu = stack.push(layer(rect(10., 10., 50., 50.), DismissOn::MENU, false));
        let in_modal = at(200., 200.);
        assert!(stack.press_closes(menu.id(), in_modal));
        assert!(!stack.press_closes(modal.id(), in_modal));
    }

    #[test]
    fn a_press_outside_a_modal_with_a_menu_above_closes_only_the_menu() {
        let mut stack = DismissStack::default();
        let modal = stack.push(layer(rect(100., 100., 200., 200.), DismissOn::MODAL, true));
        let menu = stack.push(layer(rect(120., 120., 50., 50.), DismissOn::MENU, false));
        let backdrop = at(5., 5.);
        assert!(stack.press_closes(menu.id(), backdrop));
        assert!(!stack.press_closes(modal.id(), backdrop));
        drop(menu);
        assert!(stack.press_closes(modal.id(), backdrop));
    }

    #[test]
    fn a_tooltip_above_a_modal_never_shields_it_from_an_outside_press() {
        let mut stack = DismissStack::default();
        let modal = stack.push(layer(rect(100., 100., 200., 200.), DismissOn::MODAL, true));
        let _tooltip = stack.push(layer(rect(120., 120., 50., 20.), DismissOn::TOOLTIP, false));
        assert!(stack.press_closes(modal.id(), at(5., 5.)));
    }

    #[test]
    fn a_layer_that_stays_on_outside_presses_never_shields_the_modal_below() {
        let mut stack = DismissStack::default();
        let modal = stack.push(layer(rect(100., 100., 200., 200.), DismissOn::MODAL, true));
        let _pinned = stack.push(layer(rect(120., 120., 50., 50.), DismissOn::ALERT, false));
        assert!(stack.press_closes(modal.id(), at(5., 5.)));
    }

    #[test]
    fn a_layer_that_ignores_outside_presses_never_closes_on_one() {
        let mut stack = DismissStack::default();
        let alert = stack.push(layer(rect(0., 0., 100., 100.), DismissOn::ALERT, true));
        assert!(!stack.press_closes(alert.id(), at(500., 500.)));
    }

    #[test]
    fn a_layer_with_unknown_bounds_holds_no_point() {
        let mut stack = DismissStack::default();
        let unmeasured = stack.push(options());
        assert!(!stack.inside_or_above(unmeasured.id(), at(0., 0.)));
        assert!(stack.press_closes(unmeasured.id(), at(0., 0.)));
    }

    #[test]
    fn a_layer_no_longer_on_the_stack_is_never_closed_by_a_press() {
        let mut stack = DismissStack::default();
        let gone = stack.push(options());
        let id = gone.id();
        drop(gone);
        assert!(!stack.press_closes(id, at(0., 0.)));
        assert!(!stack.inside_or_above(id, at(0., 0.)));
        assert!(!stack.contains(id));
    }

    #[test]
    fn depth_counts_the_live_layers_below() {
        let mut stack = DismissStack::default();
        let first = stack.push(options());
        let second = stack.push(options());
        let third = stack.push(options());
        assert_eq!(
            (
                stack.depth(first.id()),
                stack.depth(second.id()),
                stack.depth(third.id())
            ),
            (0, 1, 2)
        );
        assert_eq!(stack.top(), Some(third.id()));
        drop(first);
        assert_eq!((stack.depth(second.id()), stack.depth(third.id())), (0, 1));
        let id = second.id();
        drop(second);
        assert_eq!(stack.depth(id), 1, "a gone layer sits past the top");
    }

    #[test]
    fn layer_ids_are_never_reused_after_pruning() {
        let mut stack = DismissStack::default();
        let first = stack.push(options());
        let id = first.id();
        drop(first);
        let second = stack.push(options());
        assert_ne!(second.id(), id);
    }

    mod focus_model {
        use std::collections::{HashSet, VecDeque};

        use super::super::{By, Close, Why};
        use super::WHYS;

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        enum Surface {
            Root,
            Rename,
            Find,
            Page,
            Dialog(usize),
        }

        const DIALOGS: usize = 2;

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        struct Window {
            focus: Surface,
            rename: bool,
            find: bool,
            open: [bool; DIALOGS],
            opener: [Surface; DIALOGS],
            composing: [bool; DIALOGS],
        }

        impl Window {
            fn alive(&self, surface: Surface) -> bool {
                match surface {
                    Surface::Root | Surface::Page => true,
                    Surface::Rename => self.rename,
                    Surface::Find => self.find,
                    Surface::Dialog(i) => self.open[i],
                }
            }

            fn close(&mut self, i: usize, why: Why) -> Option<Surface> {
                let close = match why {
                    Why::Escape => Close::escape(self.composing[i])?,
                    why => Close::new(why, By::Pointer),
                };
                let own_focused = self.focus == Surface::Dialog(i);
                let opener = self.opener[i];
                let alive = self.alive(opener);
                self.open[i] = false;
                self.composing[i] = false;
                self.focus = match (own_focused, close.gives_back(), alive) {
                    (false, _, _) => self.focus,
                    (true, true, true) => opener,
                    (true, _, _) => Surface::Root,
                };
                Some(self.focus)
            }

            fn next(&self) -> Vec<(String, Window)> {
                let mut next = Vec::new();
                let mut add = |what: String, change: &dyn Fn(&mut Window)| {
                    let mut window = *self;
                    change(&mut window);
                    next.push((what, window));
                };
                for i in 0..DIALOGS {
                    if !self.open[i] {
                        add(format!("open {i}"), &|w| {
                            w.open[i] = true;
                            w.opener[i] = w.focus;
                            w.focus = Surface::Dialog(i);
                        });
                        continue;
                    }
                    add(format!("focus {i}"), &|w| w.focus = Surface::Dialog(i));
                    if self.focus == Surface::Dialog(i) {
                        add(format!("compose in {i}"), &|w| w.composing[i] = true);
                    }
                    add(format!("commit in {i}"), &|w| w.composing[i] = false);
                    for why in WHYS {
                        add(format!("close {i} {why:?}"), &|w| {
                            let before = *w;
                            let landed = w.close(i, why);
                            check(&before, w, i, why, landed);
                        });
                    }
                }
                add("start renaming".into(), &|w| {
                    w.rename = true;
                    w.focus = Surface::Rename;
                });
                add("open find".into(), &|w| {
                    w.find = true;
                    w.focus = Surface::Find;
                });
                add("click a tab".into(), &|w| w.focus = Surface::Page);
                add("click the sidebar".into(), &|w| w.focus = Surface::Root);
                add("renaming ends".into(), &|w| {
                    w.rename = false;
                    if w.focus == Surface::Rename {
                        w.focus = Surface::Root;
                    }
                });
                add("find closes".into(), &|w| {
                    w.find = false;
                    if w.focus == Surface::Find {
                        w.focus = Surface::Root;
                    }
                });
                next
            }
        }

        fn check(before: &Window, after: &Window, i: usize, why: Why, landed: Option<Surface>) {
            let Some(landed) = landed else {
                assert!(before.composing[i] && why == Why::Escape);
                assert_eq!(before, after, "Escape while composing closed {i}");
                return;
            };
            if before.focus != Surface::Dialog(i) {
                assert_eq!(
                    landed, before.focus,
                    "closing {i} by {why:?} took the keyboard from {:?}",
                    before.focus
                );
                return;
            }
            let expected = match before.opener[i] {
                _ if !Close::new(why, By::Pointer).gives_back() => Surface::Root,
                opener if before.alive(opener) => opener,
                _ => Surface::Root,
            };
            assert_eq!(landed, expected, "closing {i} by {why:?}");
        }

        #[test]
        fn closing_a_surface_never_takes_the_keyboard_from_another() {
            let start = Window {
                focus: Surface::Root,
                rename: false,
                find: false,
                open: [false; DIALOGS],
                opener: [Surface::Root; DIALOGS],
                composing: [false; DIALOGS],
            };
            let mut seen = HashSet::from([start]);
            let mut queue = VecDeque::from([(start, Vec::<String>::new())]);
            while let Some((window, path)) = queue.pop_front() {
                for (what, next) in window.next() {
                    assert!(
                        next.alive(next.focus),
                        "the keyboard is on {:?}, which is gone, after: {}, {what}",
                        next.focus,
                        path.join(", ")
                    );
                    if seen.insert(next) {
                        let mut path = path.clone();
                        path.push(what);
                        queue.push_back((next, path));
                    }
                }
            }
            let back_to = |surface| seen.iter().any(|w| w.focus == surface);
            assert!(back_to(Surface::Rename) && back_to(Surface::Find) && back_to(Surface::Page));
            assert!(seen.len() > 1000, "{} states", seen.len());
        }
    }
}
