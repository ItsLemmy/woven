pub mod accordion;
pub mod aspect_ratio;
pub mod avatar;
pub mod breadcrumbs;
pub mod collapsible;
pub mod drop_zone;
pub mod meter;
pub mod navigation_menu;
pub mod progress;
pub mod resizable;
pub mod scroll_area;
pub mod separator;
pub mod sortable;
pub mod support;
pub mod tabs;
pub mod toolbar;

use gpui::{App, Global, KeyBinding, actions};

pub use accordion::{Accordion, AccordionItem, AccordionPart, AccordionSnapshot};
pub use aspect_ratio::AspectRatio;
pub use avatar::{Avatar, AvatarPart, AvatarShape, AvatarSize, AvatarSnapshot};
pub use breadcrumbs::{Breadcrumbs, BreadcrumbsPart, BreadcrumbsSnapshot};
pub use collapsible::{Collapsible, CollapsiblePart, CollapsibleSnapshot};
pub use drop_zone::{DropState, DropZone, DropZonePart, DropZoneSnapshot};
pub use meter::{Meter, MeterPart, MeterSnapshot, MeterStatus};
pub use navigation_menu::{NavItem, NavigationMenu, NavigationMenuPart, NavigationMenuSnapshot};
pub use progress::{Progress, ProgressPart, ProgressSnapshot, ProgressStatus};
pub use resizable::{Panel, Resizable, ResizablePart, ResizableSnapshot};
pub use scroll_area::{ScrollArea, ScrollAreaPart, ScrollAreaSnapshot, ScrollbarVisibility};
pub use separator::{Separator, SeparatorSnapshot};
pub use sortable::{Sortable, SortablePart, SortableSnapshot};
pub use tabs::{Activation, Tab, Tabs, TabsPart, TabsSnapshot};
pub use toolbar::{Toolbar, ToolbarItem, ToolbarPart, ToolbarSnapshot};

actions!(
    woven_navigation,
    [
        Shrink,
        Grow,
        ShrinkLarge,
        GrowLarge,
        ToggleCollapse,
        CancelGrab,
    ]
);

pub const WP_SPLITTER: &str = "WpSplitter";
pub const WP_SORTABLE: &str = "WpSortable";

struct Installed;

impl Global for Installed {}

pub fn bindings() -> Vec<KeyBinding> {
    let across = Some("WpSplitter && axis == horizontal");
    let down = Some("WpSplitter && axis == vertical");
    let splitter = Some(WP_SPLITTER);
    let sortable = Some(WP_SORTABLE);
    vec![
        KeyBinding::new("left", Shrink, across),
        KeyBinding::new("right", Grow, across),
        KeyBinding::new("shift-left", ShrinkLarge, across),
        KeyBinding::new("shift-right", GrowLarge, across),
        KeyBinding::new("up", Shrink, down),
        KeyBinding::new("down", Grow, down),
        KeyBinding::new("shift-up", ShrinkLarge, down),
        KeyBinding::new("shift-down", GrowLarge, down),
        KeyBinding::new("home", crate::foundation::actions::MoveFirst, splitter),
        KeyBinding::new("end", crate::foundation::actions::MoveLast, splitter),
        KeyBinding::new("enter", ToggleCollapse, splitter),
        KeyBinding::new("escape", CancelGrab, splitter),
        KeyBinding::new("escape", CancelGrab, sortable),
    ]
}

pub fn init(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    cx.set_global(Installed);
    cx.bind_keys(bindings());
}
