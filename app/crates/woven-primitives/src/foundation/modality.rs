use gpui::{InteractiveElement, Window};

use crate::foundation::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modality {
    Keyboard,
    Pointer,
    Touch,
}

impl Modality {
    pub const fn from_flags(keyboard: bool, touch: bool) -> Self {
        match (keyboard, touch) {
            (true, _) => Modality::Keyboard,
            (false, true) => Modality::Touch,
            (false, false) => Modality::Pointer,
        }
    }

    pub const fn is_keyboard(self) -> bool {
        matches!(self, Modality::Keyboard)
    }

    pub const fn shows_focus_ring(self) -> bool {
        self.is_keyboard()
    }
}

pub struct FocusModality;

impl FocusModality {
    pub fn of(window: &Window) -> Modality {
        Modality::from_flags(
            window.last_input_was_keyboard(),
            window.last_input_was_touch(),
        )
    }
}

pub fn modality(window: &Window) -> Modality {
    FocusModality::of(window)
}

pub fn is_keyboard(window: &Window) -> bool {
    window.last_input_was_keyboard()
}

pub fn is_touch(window: &Window) -> bool {
    window.last_input_was_touch()
}

pub fn focus_ring<E: InteractiveElement>(el: E, theme: &Theme) -> E {
    el.focus_visible(theme.focus_ring())
}

pub fn focus_ring_inset<E: InteractiveElement>(el: E, theme: &Theme) -> E {
    el.focus_visible(theme.focus_ring_inset())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{
        InteractiveElement, Modifiers, ParentElement, Role, StatefulInteractiveElement,
        StyleRefinement, Styled, TestAppContext, px,
    };

    use super::*;
    use crate::foundation::a11y::node;
    use crate::test_support::{harness, keys, mark};

    #[test]
    fn keyboard_wins_over_touch_and_pointer_is_the_fallback() {
        assert_eq!(Modality::from_flags(true, true), Modality::Keyboard);
        assert_eq!(Modality::from_flags(false, true), Modality::Touch);
        assert_eq!(Modality::from_flags(false, false), Modality::Pointer);
        assert!(Modality::Keyboard.shows_focus_ring());
        assert!(!Modality::Pointer.shows_focus_ring());
        assert!(!Modality::Touch.shows_focus_ring());
    }

    #[test]
    fn the_focus_ring_helper_draws_the_themes_single_ring_shadow() {
        let theme = Theme::light();
        let refined = (theme.focus_ring())(StyleRefinement::default());
        assert_eq!(refined.box_shadow.as_ref().map(Vec::len), Some(1));
        let inset = (theme.focus_ring_inset())(StyleRefinement::default());
        assert_eq!(inset.box_shadow.as_ref().map(Vec::len), Some(1));
    }

    #[gpui::test]
    fn the_window_reports_pointer_after_a_click_and_keyboard_after_a_key(cx: &mut TestAppContext) {
        let handle = cx.update(|cx| cx.focus_handle());
        let tracked = handle.clone();
        let seen = Rc::new(Cell::new(None));
        let saw = seen.clone();
        let cx = harness(cx, move |_, _| {
            let saw = saw.clone();
            let theme = Theme::light();
            focus_ring(
                node("field", Role::Button)
                    .track_focus(&tracked)
                    .size(px(40.))
                    .on_click(move |_, window, _| saw.set(Some(modality(window)))),
                &theme,
            )
            .child("x")
        });
        cx.simulate_click(mark("field").center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(seen.get(), Some(Modality::Pointer));
        cx.update(|window, _| assert_eq!(FocusModality::of(window), Modality::Pointer));
        cx.update(|window, cx| handle.focus(window, cx));
        keys(cx, "a");
        cx.update(|window, _| {
            assert_eq!(FocusModality::of(window), Modality::Keyboard);
            assert!(is_keyboard(window));
            assert!(!is_touch(window));
        });
    }
}
