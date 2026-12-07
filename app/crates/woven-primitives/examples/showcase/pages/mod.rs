pub mod collections;
pub mod controls;
pub mod foundations;
pub mod keyboard_a11y;
pub mod navigation;
pub mod overlays;

use crate::story::Story;

pub fn all() -> Vec<Story> {
    [
        foundations::stories(),
        controls::stories(),
        overlays::stories(),
        collections::stories(),
        navigation::stories(),
        keyboard_a11y::stories(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
