use gpui::{Pixels, Point};

use crate::foundation::collection::Key;
use crate::foundation::dismiss::By;

#[derive(Clone, Debug)]
pub struct Highlight {
    active: Option<Key>,
    by: By,
    pointer: Option<Point<Pixels>>,
}

impl Highlight {
    pub fn new() -> Self {
        Self {
            active: None,
            by: By::Keyboard,
            pointer: None,
        }
    }

    pub fn pointer_moved(&mut self, key: &Key, at: Point<Pixels>) -> bool {
        if self.pointer.replace(at) == Some(at) {
            return false;
        }
        if self.active.as_ref() == Some(key) && self.by == By::Pointer {
            return false;
        }
        self.active = Some(key.clone());
        self.by = By::Pointer;
        true
    }

    pub fn pointer_left(&mut self) -> bool {
        if self.by != By::Pointer || self.active.is_none() {
            return false;
        }
        self.active = None;
        true
    }

    pub fn keyboard(&mut self, key: &Key) {
        self.active = Some(key.clone());
        self.by = By::Keyboard;
    }

    pub fn clear(&mut self) {
        self.active = None;
    }

    pub fn active(&self) -> Option<&Key> {
        self.active.as_ref()
    }

    pub fn is_active(&self, key: &Key) -> bool {
        self.active.as_ref() == Some(key)
    }

    pub fn by(&self) -> By {
        self.by
    }
}

impl Default for Highlight {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::*;

    fn key(text: &'static str) -> Key {
        Key::from(text)
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    #[test]
    fn a_new_highlight_is_empty_and_keyboard_driven() {
        let highlight = Highlight::default();
        assert_eq!(highlight.active(), None);
        assert_eq!(highlight.by(), By::Keyboard);
    }

    #[test]
    fn a_real_pointer_move_takes_the_highlight() {
        let mut highlight = Highlight::new();
        assert!(highlight.pointer_moved(&key("a"), at(10., 10.)));
        assert_eq!(highlight.active(), Some(&key("a")));
        assert_eq!(highlight.by(), By::Pointer);
        assert!(highlight.pointer_moved(&key("b"), at(10., 30.)));
        assert!(highlight.is_active(&key("b")));
    }

    #[test]
    fn keyboard_scrolling_under_a_still_pointer_never_steals_the_highlight() {
        let mut highlight = Highlight::new();
        highlight.pointer_moved(&key("a"), at(10., 10.));
        highlight.keyboard(&key("e"));
        assert!(
            !highlight.pointer_moved(&key("c"), at(10., 10.)),
            "a row scrolled under the pointer took the highlight"
        );
        assert_eq!(highlight.active(), Some(&key("e")));
        assert_eq!(highlight.by(), By::Keyboard);
    }

    #[test]
    fn a_duplicate_move_over_the_same_item_changes_nothing() {
        let mut highlight = Highlight::new();
        assert!(highlight.pointer_moved(&key("a"), at(10., 10.)));
        assert!(!highlight.pointer_moved(&key("a"), at(12., 10.)));
        assert!(!highlight.pointer_moved(&key("a"), at(12., 10.)));
    }

    #[test]
    fn moving_on_the_item_the_keyboard_chose_hands_it_to_the_pointer() {
        let mut highlight = Highlight::new();
        highlight.keyboard(&key("a"));
        assert!(highlight.pointer_moved(&key("a"), at(1., 1.)));
        assert_eq!(highlight.by(), By::Pointer);
    }

    #[test]
    fn the_keyboard_always_takes_the_highlight() {
        let mut highlight = Highlight::new();
        highlight.pointer_moved(&key("a"), at(1., 1.));
        highlight.keyboard(&key("b"));
        assert_eq!(highlight.active(), Some(&key("b")));
        assert_eq!(highlight.by(), By::Keyboard);
    }

    #[test]
    fn the_pointer_leaving_clears_only_a_pointer_highlight() {
        let mut highlight = Highlight::new();
        highlight.keyboard(&key("a"));
        assert!(!highlight.pointer_left());
        assert_eq!(highlight.active(), Some(&key("a")));
        highlight.pointer_moved(&key("b"), at(1., 1.));
        assert!(highlight.pointer_left());
        assert_eq!(highlight.active(), None);
        assert!(!highlight.pointer_left());
    }

    #[test]
    fn clearing_drops_the_highlight() {
        let mut highlight = Highlight::new();
        highlight.keyboard(&key("a"));
        highlight.clear();
        assert_eq!(highlight.active(), None);
    }
}
