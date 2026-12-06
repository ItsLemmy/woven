use gpui::{App, Global};

pub struct ScrollBarsShown(pub bool);

impl Global for ScrollBarsShown {}

pub fn follow_scroll_bars(cx: &mut App) {
    let shown = !cx.should_auto_hide_scrollbars();
    if cx.try_global::<ScrollBarsShown>().map(|bars| bars.0) != Some(shown) {
        crate::log!(
            "browser: scroll bars {}",
            if shown { "always" } else { "while scrolling" }
        );
        cx.set_global(ScrollBarsShown(shown));
        cx.refresh_windows();
    }
}
