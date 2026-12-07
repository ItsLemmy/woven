pub mod buffer;
pub mod element;
pub mod hooks;
pub mod input;
pub mod keys;
pub mod words;

#[cfg(test)]
mod ime_tests;
#[cfg(test)]
mod input_tests;

pub use buffer::TextBuffer;
pub use element::TextElement;
pub use hooks::{TextHooks, focus_input, keyed_input, wire_text};
pub use input::{TextEvent, TextFilter, TextInput, TextMode, TextTransform};

struct Installed;

impl gpui::Global for Installed {}

pub fn init(cx: &mut gpui::App) {
    if cx.has_global::<Installed>() {
        return;
    }
    cx.set_global(Installed);
    keys::bind_keys(cx);
}
