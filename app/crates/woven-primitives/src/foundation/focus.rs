use std::rc::Rc;

use gpui::{
    App, Div, ElementId, FocusHandle, InteractiveElement, MouseButton, ParentElement, Stateful,
    Styled, WeakFocusHandle, Window, div,
};

use crate::foundation::actions::{FocusNext, FocusPrev, WP_FOCUS_SCOPE};
use crate::foundation::bind::keyed;
use crate::foundation::dismiss::Close;

pub fn focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    keyed(id, "focus", window, cx, |_, cx| {
        cx.focus_handle().tab_stop(true)
    })
    .read(cx)
    .clone()
}

pub fn keep_focus<E: InteractiveElement>(el: E) -> E {
    el.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

pub fn keyed_focus(
    id: &ElementId,
    slot: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    keyed(id, slot, window, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

#[derive(Clone)]
pub struct FocusScope {
    handle: FocusHandle,
    start: FocusHandle,
    end: FocusHandle,
}

impl FocusScope {
    pub fn new(cx: &mut App) -> Self {
        Self {
            handle: cx.focus_handle(),
            start: cx.focus_handle().tab_stop(true).tab_index(isize::MIN),
            end: cx.focus_handle().tab_stop(true).tab_index(isize::MAX),
        }
    }

    pub fn handle(&self) -> &FocusHandle {
        &self.handle
    }

    pub fn wrap(&self, trap: bool, surface: Stateful<Div>) -> Stateful<Div> {
        let surface = surface.track_focus(&self.handle);
        if !trap {
            return surface;
        }
        let (next, prev) = (self.clone(), self.clone());
        surface
            .tab_group()
            .key_context(WP_FOCUS_SCOPE)
            .on_action(move |_: &FocusNext, window, cx| next.step(true, window, cx))
            .on_action(move |_: &FocusPrev, window, cx| prev.step(false, window, cx))
            .child(sentinel(&self.start))
            .child(sentinel(&self.end))
    }

    pub fn focus_first(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.handle, cx);
        window.focus_next(cx);
        if self.at_edge(window) || !self.contains_focused(window, cx) {
            window.focus(&self.handle, cx);
        }
    }

    pub fn contains_focused(&self, window: &Window, cx: &App) -> bool {
        self.handle.contains_focused(window, cx)
    }

    pub fn step(&self, forward: bool, window: &mut Window, cx: &mut App) {
        let (go, edge, from): (fn(&mut Window, &mut App), _, _) = match forward {
            true => (Window::focus_next, &self.end, &self.start),
            false => (Window::focus_prev, &self.start, &self.end),
        };
        go(window, cx);
        if edge.is_focused(window) || !self.contains_focused(window, cx) {
            window.focus(from, cx);
            go(window, cx);
        }
        if self.at_edge(window) {
            window.focus(&self.handle, cx);
        }
    }

    fn at_edge(&self, window: &Window) -> bool {
        self.start.is_focused(window) || self.end.is_focused(window)
    }
}

fn sentinel(handle: &FocusHandle) -> Div {
    div().track_focus(handle).absolute().size_0()
}

pub fn tab_keys<E: InteractiveElement>(el: E) -> E {
    el.key_context(WP_FOCUS_SCOPE)
        .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
        .on_action(|_: &FocusPrev, window, cx| window.focus_prev(cx))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Returned {
    Left,
    Opener,
    External,
    Fallback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remembered {
    Alive,
    Gone,
    External,
}

pub type GiveFocus = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Default)]
pub struct FocusReturn {
    opener: Option<WeakFocusHandle>,
    external: Option<GiveFocus>,
}

impl FocusReturn {
    pub fn remember(window: &Window, cx: &App) -> Self {
        Self {
            opener: window.focused(cx).map(|handle| handle.downgrade()),
            external: None,
        }
    }

    pub fn external(give: GiveFocus) -> Self {
        Self {
            opener: None,
            external: Some(give),
        }
    }

    pub fn untouched(&self, window: &Window, cx: &App) -> bool {
        if self.external.is_some() {
            return true;
        }
        let opener = (self.opener.as_ref()).and_then(WeakFocusHandle::upgrade);
        window.focused(cx) == opener
    }

    pub fn remembered(&self) -> Remembered {
        if self.external.is_some() {
            return Remembered::External;
        }
        match self.opener.as_ref().and_then(WeakFocusHandle::upgrade) {
            Some(_) => Remembered::Alive,
            None => Remembered::Gone,
        }
    }

    pub fn give_back(
        self,
        close: Close,
        own: &[&FocusHandle],
        fallback: Option<&FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Returned {
        let own_focused = own.iter().any(|handle| handle.contains_focused(window, cx));
        self.restore(own_focused, close, fallback, window, cx)
    }

    pub fn restore(
        self,
        own_focused: bool,
        close: Close,
        fallback: Option<&FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Returned {
        let returned = returns_to(own_focused, close, self.remembered());
        match returned {
            Returned::Left => {}
            Returned::Opener => {
                if let Some(opener) = self.opener.as_ref().and_then(WeakFocusHandle::upgrade) {
                    window.focus(&opener, cx);
                }
            }
            Returned::External => {
                if let Some(give) = self.external {
                    give(window, cx);
                }
            }
            Returned::Fallback => match fallback {
                Some(fallback) => window.focus(fallback, cx),
                None => window.blur(cx),
            },
        }
        returned
    }
}

pub fn returns_to(own_focused: bool, close: Close, opener: Remembered) -> Returned {
    if !own_focused {
        return Returned::Left;
    }
    match opener {
        _ if !close.gives_back() => Returned::Fallback,
        Remembered::Alive => Returned::Opener,
        Remembered::External => Returned::External,
        Remembered::Gone => Returned::Fallback,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{Context, IntoElement, Render, TestAppContext, VisualTestContext};

    use super::*;
    use crate::foundation::dismiss::{By, Why};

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

    #[test]
    fn focus_goes_back_only_from_inside_and_only_on_deliberate_closes() {
        for why in WHYS {
            let close = Close::new(why, By::Keyboard);
            for opener in [Remembered::Alive, Remembered::Gone, Remembered::External] {
                assert_eq!(returns_to(false, close, opener), Returned::Left);
                let expected = match (close.gives_back(), opener) {
                    (false, _) | (true, Remembered::Gone) => Returned::Fallback,
                    (true, Remembered::Alive) => Returned::Opener,
                    (true, Remembered::External) => Returned::External,
                };
                assert_eq!(
                    returns_to(true, close, opener),
                    expected,
                    "{why:?} {opener:?}"
                );
            }
        }
    }

    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
        cx.add_window_view(|_, _| Blank).1
    }

    #[gpui::test]
    fn a_dead_opener_sends_focus_to_the_fallback(cx: &mut TestAppContext) {
        let cx = window(cx);
        let fallback = cx.update(|_, cx| cx.focus_handle());
        let back = cx.update(|window, cx| {
            let opener = cx.focus_handle();
            window.focus(&opener, cx);
            let back = FocusReturn::remember(window, cx);
            assert_eq!(back.remembered(), Remembered::Alive);
            back
        });
        assert_eq!(back.remembered(), Remembered::Gone);
        let escape = Close::new(Why::Escape, By::Keyboard);
        let returned =
            cx.update(|window, cx| back.restore(true, escape, Some(&fallback), window, cx));
        assert_eq!(returned, Returned::Fallback);
        assert!(cx.update(|window, _| fallback.is_focused(window)));
    }

    #[gpui::test]
    fn a_live_opener_gets_focus_back(cx: &mut TestAppContext) {
        let cx = window(cx);
        let (opener, elsewhere) = cx.update(|_, cx| (cx.focus_handle(), cx.focus_handle()));
        let back = cx.update(|window, cx| {
            window.focus(&opener, cx);
            let back = FocusReturn::remember(window, cx);
            window.focus(&elsewhere, cx);
            back
        });
        let chosen = Close::new(Why::Chosen, By::Pointer);
        let returned = cx.update(|window, cx| back.restore(true, chosen, None, window, cx));
        assert_eq!(returned, Returned::Opener);
        assert!(cx.update(|window, _| opener.is_focused(window)));
    }

    #[gpui::test]
    fn an_external_opener_is_called_back(cx: &mut TestAppContext) {
        let cx = window(cx);
        let called = Rc::new(Cell::new(0));
        let count = called.clone();
        let back = FocusReturn::external(Rc::new(move |_, _| count.set(count.get() + 1)));
        assert_eq!(back.remembered(), Remembered::External);
        let toggled = Close::new(Why::Toggled, By::Code);
        let returned =
            cx.update(|window, cx| back.clone().restore(true, toggled, None, window, cx));
        assert_eq!(returned, Returned::External);
        assert_eq!(called.get(), 1);
        let left = cx.update(|window, cx| back.restore(false, toggled, None, window, cx));
        assert_eq!(left, Returned::Left);
        assert_eq!(called.get(), 1);
    }

    #[gpui::test]
    fn keyed_focus_handles_persist_per_id_and_slot_across_frames(cx: &mut TestAppContext) {
        let seen: Rc<std::cell::RefCell<Vec<FocusHandle>>> = Rc::default();
        let log = seen.clone();
        let (view, cx) = cx.add_window_view(move |_, _| Keyed(log.clone()));
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let seen = seen.borrow();
        assert_eq!(seen.len(), 6);
        assert_eq!(seen[0], seen[3]);
        assert_eq!(seen[1], seen[4]);
        assert_eq!(seen[2], seen[5]);
        assert_ne!(seen[0], seen[1]);
        assert_ne!(seen[0], seen[2]);
        assert!(seen[0].tab_stop);
        assert!(!seen[2].tab_stop);
    }

    struct Keyed(Rc<std::cell::RefCell<Vec<FocusHandle>>>);

    impl Render for Keyed {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (a, b): (ElementId, ElementId) = ("a".into(), "b".into());
            let handles = [
                focus_handle(&a, window, cx),
                focus_handle(&b, window, cx),
                keyed_focus(&a, "surface", window, cx),
            ];
            self.0.borrow_mut().extend(handles);
            div()
        }
    }
}
