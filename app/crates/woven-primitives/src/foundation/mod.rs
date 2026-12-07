pub mod a11y;
pub mod actions;
pub mod bind;
pub mod collection;
pub mod corridor;
pub mod dismiss;
pub mod drag;
pub mod focus;
pub mod highlight;
pub mod hover;
pub mod hover_intent;
pub mod modal;
pub mod modality;
pub mod motion;
pub mod overlay;
pub mod placement;
pub mod popper;
pub mod popup;
pub mod presence;
pub mod press;
pub mod probe;
pub mod range;
pub mod roving;
pub mod selection;
pub mod settling;
pub mod slide;
pub mod styling;
pub mod theme;
pub mod typeahead;
pub mod window_ui;

use gpui::{App, Global, KeystrokeEvent, Window};

use window_ui::WindowUi;

struct Installed;

impl Global for Installed {}

pub fn init(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    cx.set_global(Installed);
    actions::bind_keys(cx);
    window_ui::install(cx);
    cx.intercept_keystrokes(intercept_escape).detach();
}

pub fn is_plain_escape(event: &KeystrokeEvent) -> bool {
    event.keystroke.key == "escape" && !event.keystroke.modifiers.modified()
}

fn intercept_escape(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    if !is_plain_escape(event) {
        return;
    }
    let Some(ui) = WindowUi::try_of(window, cx) else {
        return;
    };
    if WindowUi::escape(&ui, window, cx) {
        cx.stop_propagation();
    }
}
