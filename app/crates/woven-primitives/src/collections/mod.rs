pub mod combobox;
pub mod command_palette;
pub mod filter;
pub mod list_box;
pub mod select;
pub mod support;
pub mod tag_group;
pub mod tree;

#[cfg(test)]
mod tests;

pub use combobox::{Combobox, ComboboxState};
pub use command_palette::{CommandGroup, CommandItem, CommandPalette, CommandState};
pub use filter::{Filter, Hit, Match};
pub use list_box::{ItemSnapshot, ListBox};
pub use select::Select;
pub use tag_group::{TagGroup, TagItem};
pub use tree::{Tree, TreeState};

use gpui::{App, Global, KeyBinding, actions};

use crate::foundation::actions::{MoveDown, MoveUp, PageDown, PageUp};

actions!(woven_collections, [Remove]);

pub const WP_SEARCH_LIST: &str = "WpSearchList";
pub const WP_TAG_GROUP: &str = "WpTagGroup";

struct Installed;

impl Global for Installed {}

pub fn bindings() -> Vec<KeyBinding> {
    let search = Some(WP_SEARCH_LIST);
    let tags = Some(WP_TAG_GROUP);
    vec![
        KeyBinding::new("up", MoveUp, search),
        KeyBinding::new("down", MoveDown, search),
        KeyBinding::new("pageup", PageUp, search),
        KeyBinding::new("pagedown", PageDown, search),
        KeyBinding::new("backspace", Remove, tags),
        KeyBinding::new("delete", Remove, tags),
    ]
}

pub fn init(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    cx.set_global(Installed);
    cx.bind_keys(bindings());
}
