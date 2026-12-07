mod capture;
mod inspector;
mod pages;
mod shell;
mod story;

use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use woven_primitives::foundation::probe;
use woven_primitives::prelude::*;

use shell::{Capture, Shell};

fn main() {
    let args = capture::Args::parse(std::env::args().skip(1));
    let stories = pages::all();
    if let Some(out) = &args.list_stories {
        capture::list_stories(&stories, out).ok();
        return;
    }
    gpui_platform::application().run(move |cx| {
        woven_primitives::init(cx);
        let mode = args.theme.unwrap_or(ThemeMode::Light);
        Theme::set(Theme::for_mode(mode), cx);
        let capture = args.capture.clone().map(|dir| {
            probe::enable();
            cx.set_reduce_motion(true);
            Capture { dir, mode }
        });
        let story = args.story.clone();
        let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| Shell::new(stories, story.as_deref(), capture, window, cx))
            },
        )
        .ok();
        cx.activate(true);
    });
}
