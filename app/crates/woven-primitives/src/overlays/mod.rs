pub mod alert_dialog;
pub mod context_menu;
pub mod dialog;
pub mod dropdown_menu;
pub mod hover_card;
pub mod menu;
pub mod menubar;
pub mod popover;
pub mod sheet;
pub mod support;
pub mod toast;
pub mod tooltip;

#[cfg(test)]
mod tests;

use gpui::{App, Global, KeyBinding, actions};

use crate::foundation::actions::{MoveDown, MoveUp};

actions!(woven_overlays, [OpenContextMenu, FocusToasts, TypeSpace]);

pub const WP_MENU: &str = "WpMenu";
pub const WP_MENU_TRIGGER: &str = "WpMenuTrigger";
pub const WP_CONTEXT_AREA: &str = "WpContextArea";

struct Installed;

impl Global for Installed {}

pub fn bindings() -> Vec<KeyBinding> {
    let trigger = Some(WP_MENU_TRIGGER);
    let area = Some(WP_CONTEXT_AREA);
    vec![
        KeyBinding::new("down", MoveDown, trigger),
        KeyBinding::new("up", MoveUp, trigger),
        KeyBinding::new("shift-f10", OpenContextMenu, area),
        KeyBinding::new("space", TypeSpace, Some(WP_MENU)),
        KeyBinding::new("f8", FocusToasts, None),
    ]
}

pub fn init(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    cx.set_global(Installed);
    cx.bind_keys(bindings());
    cx.on_action(toast::focus_toasts);
}
