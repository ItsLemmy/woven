pub mod collections;
pub mod controls;
pub mod foundation;
pub mod navigation;
pub mod overlays;
pub mod prelude;
pub mod text;

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

#[doc(hidden)]
pub use gpui as __gpui;

pub fn init(cx: &mut gpui::App) {
    foundation::init(cx);
    text::init(cx);
    controls::init(cx);
    overlays::init(cx);
    collections::init(cx);
    navigation::init(cx);
}
