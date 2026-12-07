use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Div, ElementId, Entity, Global, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    px,
};
use woven_primitives::collections::combobox::{Combobox, ComboboxState};
use woven_primitives::collections::command_palette::{
    CommandGroup, CommandItem, CommandPalette, CommandState,
};
use woven_primitives::collections::filter::Filter;
use woven_primitives::collections::list_box::ListBox;
use woven_primitives::collections::select::Select;
use woven_primitives::collections::sortable_list::{SortableItem, SortableList};
use woven_primitives::collections::tag_group::{TagGroup, TagItem};
use woven_primitives::collections::tree::{Tree, TreeState};
use woven_primitives::collections::virtual_list::VirtualList;
use woven_primitives::foundation::modality::focus_ring;
use woven_primitives::prelude::*;

use crate::story::{Category, Story};

struct Demo {
    fruit: Rc<[Key]>,
    big: usize,
    flavour: Option<Key>,
    city: Option<Key>,
    tag: Option<Key>,
    ran: Option<Key>,
    tags: Vec<TagItem>,
    removed: Vec<TagItem>,
    tag_selected: Rc<[Key]>,
    tree: Option<Entity<TreeState>>,
    combo: Option<Entity<ComboboxState>>,
    palette: Option<Entity<CommandState>>,
    activated: Option<Key>,
}

struct DemoSlot(Entity<Demo>);

impl Global for DemoSlot {}

fn demo(cx: &mut App) -> Entity<Demo> {
    if let Some(slot) = cx.try_global::<DemoSlot>() {
        return slot.0.clone();
    }
    let entity = cx.new(|_| Demo {
        fruit: Rc::from(vec![Key::from("apple")]),
        big: 0,
        flavour: None,
        city: None,
        tag: None,
        ran: None,
        tags: TAGS
            .iter()
            .map(|name| TagItem::new(slug(name), *name).removable(true))
            .collect(),
        removed: Vec::new(),
        tag_selected: Rc::from(Vec::new()),
        tree: None,
        combo: None,
        palette: None,
        activated: None,
    });
    cx.set_global(DemoSlot(entity.clone()));
    entity
}

fn keep(cx: &mut App, f: impl FnOnce(&mut Demo)) {
    demo(cx).update(cx, |demo, _| f(demo));
}

fn update(cx: &mut App, f: impl FnOnce(&mut Demo)) {
    demo(cx).update(cx, |demo, cx| {
        f(demo);
        cx.notify();
    });
}

const TAGS: [&str; 5] = ["Open", "Bug", "Needs review", "Design", "Blocked"];

fn slug(text: &str) -> Key {
    Key::from(text.to_lowercase().replace(' ', "-"))
}

fn items(entries: &[&str]) -> Rc<[ItemMeta]> {
    entries
        .iter()
        .map(|entry| match *entry {
            "-" => ItemMeta::new("sep", "").kind(ItemKind::Separator),
            _ if entry.starts_with('#') => {
                ItemMeta::new(slug(&entry[1..]), entry[1..].to_string()).kind(ItemKind::Group)
            }
            _ if entry.starts_with('!') => {
                ItemMeta::new(slug(&entry[1..]), entry[1..].to_string()).disabled(true)
            }
            _ => ItemMeta::new(slug(entry), entry.to_string()),
        })
        .collect()
}

fn fruit() -> Rc<[ItemMeta]> {
    items(&[
        "#Orchard",
        "Apple",
        "Pear",
        "Plum",
        "#Tropical",
        "Banana",
        "Mango",
        "!Durian",
        "Papaya",
        "#Berries",
        "Blueberry",
        "Raspberry",
        "Strawberry",
    ])
}

fn flavours() -> Rc<[ItemMeta]> {
    items(&[
        "#Classic",
        "Vanilla",
        "Chocolate",
        "Strawberry",
        "-",
        "#Seasonal",
        "Pumpkin spice",
        "Peppermint",
        "!Eggnog",
        "Pistachio",
    ])
}

fn cities() -> Rc<[ItemMeta]> {
    items(&[
        "Amsterdam",
        "Barcelona",
        "Berlin",
        "Copenhagen",
        "Dublin",
        "Lisbon",
        "London",
        "Madrid",
        "Oslo",
        "Paris",
        "Prague",
        "Rome",
        "Stockholm",
        "Vienna",
        "Warsaw",
    ])
}

fn labels() -> Rc<[ItemMeta]> {
    items(&[
        "Frontend", "Backend", "Design", "Docs", "Infra", "Security", "Testing",
    ])
}

thread_local! {
    static BIG: Rc<[ItemMeta]> = (0..2000)
        .map(|ix| {
            ItemMeta::new(
                SharedString::from(format!("row-{ix}")),
                SharedString::from(format!("Row {:04} · build artefact", ix + 1)),
            )
            .disabled(ix % 97 == 96)
        })
        .collect();
    static FILES: Rc<[ItemMeta]> = [
        ("app", "app", 0),
        ("crates", "crates", 1),
        ("primitives", "woven-primitives", 2),
        ("primitives-src", "src", 3),
        ("collections", "collections", 4),
        ("list-box", "list_box.rs", 5),
        ("tree", "tree.rs", 5),
        ("foundation", "foundation", 4),
        ("collection", "collection.rs", 5),
        ("lib", "lib.rs", 4),
        ("cargo", "Cargo.toml", 3),
        ("ui", "woven-ui", 2),
        ("ui-src", "src", 3),
        ("main", "main.rs", 1),
        ("docs", "docs", 0),
        ("roadmap", "roadmap.md", 1),
        ("ux-principles", "ux-principles.md", 1),
        ("readme", "README.md", 0),
    ]
    .into_iter()
    .map(|(key, name, level)| ItemMeta::new(key, name).level(level))
    .collect();
}

fn big() -> Rc<[ItemMeta]> {
    BIG.with(Rc::clone)
}

fn files() -> Rc<[ItemMeta]> {
    FILES.with(Rc::clone)
}

fn groups() -> Rc<[CommandGroup]> {
    Rc::from(vec![
        CommandGroup::new("tabs", "Tabs"),
        CommandGroup::new("view", "View"),
        CommandGroup::new("agents", "Agents"),
    ])
}

fn commands() -> Rc<[CommandItem]> {
    Rc::from(vec![
        CommandItem::new("new-tab", "New Tab")
            .group("tabs")
            .shortcut("cmd-t"),
        CommandItem::new("reopen-tab", "Reopen Closed Tab")
            .group("tabs")
            .shortcut("cmd-shift-t"),
        CommandItem::new("pin-tab", "Pin Tab")
            .group("tabs")
            .subtitle("Keep it in the sidebar")
            .keywords(["favorite", "keep"]),
        CommandItem::new("duplicate-tab", "Duplicate Tab").group("tabs"),
        CommandItem::new("toggle-sidebar", "Toggle Sidebar")
            .group("view")
            .shortcut("cmd-s")
            .keywords(["panel", "hide"]),
        CommandItem::new("zoom-in", "Zoom In")
            .group("view")
            .shortcut("cmd-="),
        CommandItem::new("zoom-out", "Zoom Out")
            .group("view")
            .shortcut("cmd--"),
        CommandItem::new("reader", "Reader Mode")
            .group("view")
            .disabled(true)
            .subtitle("Not available on this page"),
        CommandItem::new("start-agent", "Start Agent Session")
            .group("agents")
            .subtitle("Co-Browse Split"),
        CommandItem::new("handoff", "Hand Off to Me")
            .group("agents")
            .keywords(["pause", "sign in", "captcha"]),
    ])
}

fn shown(key: &Option<Key>) -> SharedString {
    key.clone().unwrap_or_else(|| "none".into())
}

fn caption(text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    div()
        .text_size(theme.text.sm)
        .text_color(theme.color.text_muted)
        .child(text.into())
}

fn column(theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(theme.space.lg)
        .p(theme.space.xl)
}

fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    focus_ring(
        node(id, Role::Button)
            .flex()
            .items_center()
            .justify_center()
            .h(theme.size.control)
            .px(theme.space.lg)
            .rounded(theme.radius.md)
            .border_1()
            .border_color(theme.color.border)
            .bg(theme.color.surface_raised)
            .cursor_pointer()
            .hover(|el| el.bg(theme.color.hover))
            .active(|el| el.bg(theme.color.pressed))
            .text_size(theme.text.ui)
            .child(label.into()),
        theme,
    )
}

fn list_box_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let selected = demo(cx).read(cx).fruit.clone();
    column(&theme)
        .child(caption(
            "Multiple selection. Shift-click or Shift-arrows extend, Cmd/Ctrl-click toggles, Cmd/Ctrl-A selects all, type a letter to jump.",
            &theme,
        ))
        .child(
            ListBox::new("fruit-list")
                .items(fruit())
                .selection(SelectionMode::Multiple)
                .selected(selected)
                .aria_label("Fruit")
                .on_selection_change(|keys, _, cx| update(cx, |demo| demo.fruit = keys.into()))
                .on_activate(|key, _, cx| {
                    let key = key.clone();
                    update(cx, move |demo| demo.activated = Some(key))
                })
                .w(px(260.))
                .h(px(320.)),
        )
        .into_any_element()
}

fn virtual_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    column(&theme)
        .child(caption(
            "2,000 rows through uniform_list: only visible rows are built. Every 97th row is disabled.",
            &theme,
        ))
        .child(
            ListBox::new("artefacts")
                .items(big())
                .selection(SelectionMode::Multiple)
                .virtualized(px(28.))
                .aria_label("Build artefacts")
                .on_selection_change(|keys, _, cx| {
                    let count = keys.len();
                    update(cx, move |demo| demo.big = count)
                })
                .w(px(320.))
                .h(px(360.)),
        )
        .into_any_element()
}

fn select_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let value = demo(cx).read(cx).flavour.clone();
    column(&theme)
        .child(caption(
            "Focus the trigger and type a letter: the value changes without opening. Arrows, Space or Enter open on the current value.",
            &theme,
        ))
        .child(
            Select::new("flavour")
                .items(flavours())
                .value(value)
                .placeholder("Pick a flavour")
                .clearable(true)
                .aria_label("Flavour")
                .on_change(|value, _, cx| {
                    let value = value.clone();
                    update(cx, move |demo| demo.flavour = value)
                })
                .w(px(240.)),
        )
        .into_any_element()
}

fn combobox_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = match demo(cx).read(cx).combo.clone() {
        Some(state) => state,
        None => {
            let state = cx.new(|cx| ComboboxState::new(window, cx));
            let kept = state.clone();
            keep(cx, move |demo| demo.combo = Some(kept));
            state
        }
    };
    let value = demo(cx).read(cx).city.clone();
    column(&theme)
        .child(caption(
            "Focus stays in the field. First Escape closes the list, the second clears the field. Enter is ignored while an IME is composing.",
            &theme,
        ))
        .child(
            Combobox::new("city")
                .state(&state)
                .items(cities())
                .filter(Filter::Fuzzy)
                .value(value)
                .open_on_focus(true)
                .placeholder("Search cities")
                .aria_label("City")
                .on_change(|value, _, cx| {
                    let value = value.clone();
                    update(cx, move |demo| demo.city = value)
                })
                .w(px(260.)),
        )
        .into_any_element()
}

fn free_solo_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let value = demo(cx).read(cx).tag.clone();
    column(&theme)
        .child(caption(
            "Free solo: Enter commits any text, even when nothing matches.",
            &theme,
        ))
        .child(
            Combobox::new("label-picker")
                .items(labels())
                .allow_custom(true)
                .value(value)
                .placeholder("Add a label")
                .aria_label("Label")
                .empty(|_, _| "Press Enter to create this label".into_any_element())
                .on_change(|value, _, cx| {
                    let value = value.clone();
                    update(cx, move |demo| demo.tag = value)
                })
                .w(px(260.)),
        )
        .into_any_element()
}

fn palette_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = match demo(cx).read(cx).palette.clone() {
        Some(state) => state,
        None => {
            let state = cx.new(|cx| CommandState::new(window, cx));
            let kept = state.clone();
            keep(cx, move |demo| demo.palette = Some(kept));
            state
        }
    };
    let ran = demo(cx).read(cx).ran.clone();
    column(&theme)
        .child(caption(
            "Fuzzy, ranked across groups. Up/Down/Home/End/Page keys skip headers and disabled commands; Enter runs.",
            &theme,
        ))
        .child(
            CommandPalette::new("palette")
                .state(&state)
                .groups(groups())
                .commands(commands())
                .placeholder("Type a command")
                .on_select(|key, _, cx| {
                    let key = key.clone();
                    update(cx, move |demo| demo.ran = Some(key))
                })
                .trigger(button("palette-open", "Open command palette", &theme)),
        )
        .child(caption(format!("Last command: {}", shown(&ran)), &theme))
        .into_any_element()
}

fn tree_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let state = match demo(cx).read(cx).tree.clone() {
        Some(state) => state,
        None => {
            let state = cx.new(|cx| {
                let mut state = TreeState::new(window, cx);
                state.set_expanded(["app", "crates", "primitives"].map(Key::from), cx);
                state
            });
            let kept = state.clone();
            keep(cx, move |demo| demo.tree = Some(kept));
            state
        }
    };
    column(&theme)
        .child(caption(
            "Right opens or enters, Left closes or climbs, * opens every sibling, type to jump among visible rows. Shift and Cmd/Ctrl select ranges.",
            &theme,
        ))
        .child(
            Tree::new("files")
                .state(&state)
                .items(files())
                .selection(SelectionMode::Multiple)
                .aria_label("Files")
                .on_activate(|key, _, cx| {
                    let key = key.clone();
                    update(cx, move |demo| demo.activated = Some(key))
                })
                .w(px(300.))
                .h(px(380.)),
        )
        .into_any_element()
}

fn tag_story(window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = Theme::of(window, cx);
    let (tags, removed, selected) = {
        let demo = demo(cx).read(cx);
        (
            Rc::<[TagItem]>::from(demo.tags.clone()),
            demo.removed.len(),
            demo.tag_selected.clone(),
        )
    };
    column(&theme)
        .child(caption(
            "Arrows rove, Backspace or Delete removes the focused chip and focus moves to its neighbour. Click to select.",
            &theme,
        ))
        .child(
            TagGroup::new("filters")
                .items(tags)
                .selection(SelectionMode::Multiple)
                .selected(selected)
                .aria_label("Filters")
                .on_selection_change(|keys, _, cx| update(cx, |demo| demo.tag_selected = keys.into()))
                .on_remove(|key, _, cx| {
                    let key = key.clone();
                    update(cx, move |demo| {
                        if let Some(at) = demo.tags.iter().position(|tag| tag.key == key) {
                            let tag = demo.tags.remove(at);
                            demo.removed.push(tag);
                        }
                    })
                }),
        )
        .child(
            button("filters-restore", format!("Add back ({removed})"), &theme)
                .when(removed == 0, |el| el.opacity(0.5))
                .on_click(|_, _, cx| {
                    update(cx, |demo| {
                        if let Some(tag) = demo.removed.pop() {
                            demo.tags.push(tag);
                        }
                    })
                }),
        )
        .into_any_element()
}

fn tree_state(cx: &mut App) -> Vec<(SharedString, SharedString)> {
    let Some(tree) = demo(cx).read(cx).tree.clone() else {
        return Vec::new();
    };
    let tree = tree.read(cx);
    let join = |keys: Vec<&Key>| -> SharedString {
        keys.iter()
            .map(|key| key.as_ref())
            .collect::<Vec<_>>()
            .join(", ")
            .into()
    };
    vec![
        ("active".into(), shown(&tree.active().cloned())),
        ("expanded".into(), join(tree.expanded().collect())),
        ("selected".into(), join(tree.selected().collect())),
    ]
}

fn sortable_story() -> Story {
    let order = Rc::new(RefCell::new(vec![
        SortableItem::new("inbox", "Inbox"),
        SortableItem::new("review", "Review"),
        SortableItem::new("ship", "Ship"),
        SortableItem::new("archive", "Archive").disabled(true),
    ]));
    let last: Rc<RefCell<SharedString>> = Rc::new(RefCell::new("none".into()));
    let (shown_order, shown_last) = (order.clone(), last.clone());
    Story::new(
        "sortable-list",
        "SortableList",
        Category::Collections,
        move |window, cx| {
            let theme = Theme::of(window, cx);
            let (held, moved) = (order.clone(), last.clone());
            column(&theme)
                .child(caption(
                    "Drag a row, or focus one and press Alt+Up/Down (Alt+Home/End for the ends). Escape or a right click cancels a drag. Archive is disabled.",
                    &theme,
                ))
                .child(
                    SortableList::new("stages")
                        .aria_label("Pipeline stages")
                        .items(order.borrow().clone())
                        .on_reorder(move |event, window, _| {
                            event.apply(&mut held.borrow_mut());
                            *moved.borrow_mut() =
                                format!("{} {} → {}", event.key, event.from, event.to).into();
                            window.refresh();
                        })
                        .w(px(320.)),
                )
                .into_any_element()
        },
    )
    .state(move |_, _| {
        let keys: Vec<SharedString> = (shown_order.borrow().iter())
            .map(|item| item.key.clone())
            .collect();
        vec![
            ("order".into(), keys.join(", ").into()),
            ("last".into(), shown_last.borrow().clone()),
        ]
    })
}

fn virtual_list_story() -> Story {
    let selected = Rc::new(Cell::new(None::<usize>));
    let shown_selected = selected.clone();
    Story::new(
        "virtual-list",
        "VirtualList",
        Category::Collections,
        move |window, cx| {
            let theme = Theme::of(window, cx);
            let picked = selected.clone();
            column(&theme)
                .child(caption(
                    "100,000 index-addressed rows: arrows, Page Up/Down, Home/End and a click stay O(1).",
                    &theme,
                ))
                .child(
                    VirtualList::new("ledger")
                        .aria_label("Ledger")
                        .count(100_000)
                        .row_height(px(28.))
                        .selected(selected.get())
                        .on_select(move |ix, window, _| {
                            picked.set(Some(*ix));
                            window.refresh();
                        })
                        .render_item(|ix, _, _, _| {
                            div()
                                .flex_1()
                                .child(format!("Entry {}", ix + 1))
                                .into_any_element()
                        })
                        .w(px(320.))
                        .h(px(360.)),
                )
                .into_any_element()
        },
    )
    .state(move |_, _| {
        let picked = shown_selected
            .get()
            .map_or_else(|| "none".to_string(), |ix| ix.to_string());
        vec![
            ("rows".into(), "100000".into()),
            ("selected".into(), picked.into()),
        ]
    })
}

pub fn stories() -> Vec<Story> {
    vec![
        Story::new("list-box", "ListBox", Category::Collections, list_box_story).state(|_, cx| {
            let demo = demo(cx).read(cx);
            let picked: Vec<&str> = demo.fruit.iter().map(|key| key.as_ref()).collect();
            vec![
                ("selected".into(), picked.join(", ").into()),
                ("activated".into(), shown(&demo.activated)),
            ]
        }),
        Story::new(
            "list-box-virtual",
            "ListBox · virtualized",
            Category::Collections,
            virtual_story,
        )
        .state(|_, cx| {
            let count = demo(cx).read(cx).big;
            vec![
                ("rows".into(), "2000".into()),
                ("selected".into(), count.to_string().into()),
            ]
        }),
        Story::new("select", "Select", Category::Collections, select_story)
            .state(|_, cx| vec![("value".into(), shown(&demo(cx).read(cx).flavour))]),
        Story::new(
            "combobox",
            "Combobox",
            Category::Collections,
            combobox_story,
        )
        .state(|_, cx| {
            let demo = demo(cx).read(cx);
            let mut rows = vec![("value".into(), shown(&demo.city))];
            if let Some(state) = demo.combo.as_ref() {
                let state = state.read(cx);
                rows.push(("open".into(), state.is_open().to_string().into()));
                rows.push(("query".into(), state.query().clone()));
                rows.push(("active".into(), shown(&state.active().cloned())));
            }
            rows
        }),
        Story::new(
            "combobox-free-solo",
            "Combobox · free solo",
            Category::Collections,
            free_solo_story,
        )
        .state(|_, cx| vec![("value".into(), shown(&demo(cx).read(cx).tag))]),
        Story::new(
            "command-palette",
            "CommandPalette",
            Category::Collections,
            palette_story,
        )
        .state(|_, cx| {
            let demo = demo(cx).read(cx);
            let mut rows = vec![("last".into(), shown(&demo.ran))];
            if let Some(state) = demo.palette.as_ref() {
                let state = state.read(cx);
                rows.push(("query".into(), state.query().clone()));
                rows.push(("active".into(), shown(&state.active().cloned())));
            }
            rows
        }),
        Story::new("tree", "Tree", Category::Collections, tree_story).state(|_, cx| tree_state(cx)),
        Story::new("tag-group", "TagGroup", Category::Collections, tag_story).state(|_, cx| {
            let demo = demo(cx).read(cx);
            let picked: Vec<&str> = demo.tag_selected.iter().map(|key| key.as_ref()).collect();
            vec![
                ("tags".into(), demo.tags.len().to_string().into()),
                ("removed".into(), demo.removed.len().to_string().into()),
                ("selected".into(), picked.join(", ").into()),
            ]
        }),
        sortable_story(),
        virtual_list_story(),
    ]
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext};
    use woven_primitives::foundation::probe;

    use super::*;

    struct Page(Story);

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .children(probe::frame())
                .child((self.0.render)(window, cx))
        }
    }

    fn open<'a>(cx: &'a mut TestAppContext, id: &str) -> (Story, &'a mut VisualTestContext) {
        probe::enable();
        cx.update(woven_primitives::init);
        let story = (stories().into_iter())
            .find(|story| story.id == id)
            .expect("a collections story");
        let shown = story.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Page(shown));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        (story, cx)
    }

    fn inspect(story: &Story, cx: &mut VisualTestContext, name: &str) -> String {
        let rows = cx.update(|window, cx| (story.state)(window, cx));
        let row = rows.into_iter().find(|(key, _)| key.as_ref() == name);
        row.map(|(_, value)| value.to_string())
            .unwrap_or_else(|| panic!("the inspector has no {name} row"))
    }

    fn press(cx: &mut VisualTestContext, id: &str) {
        let mark = probe::find(id).unwrap_or_else(|| panic!("{id} was not drawn"));
        cx.simulate_click(mark.center(), Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn every_collections_story_draws_its_primitive(cx: &mut TestAppContext) {
        let expected = [
            ("list-box", "fruit-list-apple"),
            ("list-box-virtual", "artefacts-row-0"),
            ("select", "flavour"),
            ("combobox", "city"),
            ("combobox-free-solo", "label-picker"),
            ("command-palette", "palette-open"),
            ("tree", "files-primitives-src"),
            ("tag-group", "filters-needs-review"),
            ("sortable-list", "stages-item-inbox"),
            ("virtual-list", "ledger-row-0"),
        ];
        for (story, id) in expected {
            let (_, cx) = open(cx, story);
            assert!(probe::find(id).is_some(), "{story} drew {id}");
            cx.update(|window, _| window.remove_window());
        }
    }

    #[gpui::test]
    fn removed_tags_come_back_and_the_inspector_follows(cx: &mut TestAppContext) {
        let (story, cx) = open(cx, "tag-group");
        press(cx, "filters-bug-remove");
        assert_eq!(inspect(&story, cx, "tags"), "4");
        assert_eq!(inspect(&story, cx, "removed"), "1");
        assert!(probe::find("filters-bug").is_none());
        press(cx, "filters-restore");
        assert_eq!(inspect(&story, cx, "tags"), "5");
        assert!(probe::find("filters-bug").is_some());
    }

    #[gpui::test]
    fn the_palette_trigger_opens_the_dialog_and_a_click_runs_a_command(cx: &mut TestAppContext) {
        let (story, cx) = open(cx, "command-palette");
        press(cx, "palette-open");
        assert!(probe::find("palette-dialog-surface").is_some());
        press(cx, "palette-zoom-in");
        assert_eq!(inspect(&story, cx, "last"), "zoom-in");
    }

    #[gpui::test]
    fn the_sortable_story_reorders_from_the_keyboard(cx: &mut TestAppContext) {
        let (story, cx) = open(cx, "sortable-list");
        press(cx, "stages-item-inbox");
        cx.simulate_keystrokes("alt-down");
        cx.run_until_parked();
        assert_eq!(inspect(&story, cx, "order"), "review, inbox, ship, archive");
        assert_eq!(inspect(&story, cx, "last"), "inbox 0 → 1");
    }

    #[gpui::test]
    fn the_virtual_list_story_selects_a_clicked_row(cx: &mut TestAppContext) {
        let (story, cx) = open(cx, "virtual-list");
        press(cx, "ledger-row-2");
        assert_eq!(inspect(&story, cx, "selected"), "2");
    }
}
