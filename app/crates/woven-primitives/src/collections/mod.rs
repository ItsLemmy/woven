pub mod combobox;
pub mod command_palette;
pub mod filter;
pub mod list_box;
pub mod select;
pub mod sortable_list;
pub mod support;
pub mod tag_group;
pub mod tree;
pub mod virtual_list;

#[cfg(test)]
mod tests;

pub use combobox::{Combobox, ComboboxState};
pub use command_palette::{CommandGroup, CommandItem, CommandPalette, CommandState};
pub use filter::{Filter, Hit, Match};
pub use list_box::{ItemSnapshot, ListBox};
pub use select::Select;
pub use sortable_list::{
    ReorderEvent, SortableItem, SortableItemSnapshot, SortableList, SortableListPart,
    SortableListSnapshot,
};
pub use tag_group::{TagGroup, TagItem};
pub use tree::{Tree, TreeState};
pub use virtual_list::{VirtualItemSnapshot, VirtualList, VirtualListPart, VirtualListSnapshot};

use gpui::{App, Global, KeyBinding, actions};

use crate::foundation::actions::{
    MoveDown, MoveFirst, MoveLast, MoveUp, PageDown, PageUp, WP_LIST, WP_TREE,
};

actions!(
    woven_collections,
    [
        Remove,
        Space,
        ExtendHere,
        ExpandDeep,
        CollapseDeep,
        ChooseClose,
        ShiftBack,
        ShiftForward,
        ShiftFirst,
        ShiftLast,
        CancelDrag
    ]
);

pub const WP_SEARCH_LIST: &str = "WpSearchList";
pub const WP_TAG_GROUP: &str = "WpTagGroup";
pub const WP_SORTABLE_LIST: &str = "WpSortableList";

struct Installed;

impl Global for Installed {}

pub fn bindings() -> Vec<KeyBinding> {
    let search = Some(WP_SEARCH_LIST);
    let tags = Some(WP_TAG_GROUP);
    let list = Some(WP_LIST);
    let tree = Some(WP_TREE);
    let sortable = Some(WP_SORTABLE_LIST);
    let down = Some("WpSortableList && axis == vertical");
    let across = Some("WpSortableList && axis == horizontal");
    vec![
        KeyBinding::new("space", Space, list),
        KeyBinding::new("shift-space", ExtendHere, list),
        KeyBinding::new("alt-up", ChooseClose, list),
        KeyBinding::new("alt-right", ExpandDeep, tree),
        KeyBinding::new("alt-left", CollapseDeep, tree),
        KeyBinding::new("cmd-up", MoveFirst, search),
        KeyBinding::new("cmd-down", MoveLast, search),
        KeyBinding::new("up", MoveUp, search),
        KeyBinding::new("down", MoveDown, search),
        KeyBinding::new("pageup", PageUp, search),
        KeyBinding::new("pagedown", PageDown, search),
        KeyBinding::new("backspace", Remove, tags),
        KeyBinding::new("delete", Remove, tags),
        KeyBinding::new("alt-up", ShiftBack, down),
        KeyBinding::new("alt-down", ShiftForward, down),
        KeyBinding::new("alt-left", ShiftBack, across),
        KeyBinding::new("alt-right", ShiftForward, across),
        KeyBinding::new("alt-home", ShiftFirst, sortable),
        KeyBinding::new("alt-end", ShiftLast, sortable),
        KeyBinding::new("escape", CancelDrag, sortable),
    ]
}

pub fn init(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    cx.set_global(Installed);
    cx.bind_keys(bindings());
}
