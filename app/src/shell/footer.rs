use gpui::{Pixels, Point};

use super::Shell;

impl Shell {
    pub(super) fn on_space_button(&self, position: Point<Pixels>) -> bool {
        (self.button_frames.borrow().get(SPACE_BUTTON))
            .is_some_and(|frame| frame.contains(&position))
    }
}

pub(super) const SPACE_BUTTON: &str = "space-button";
