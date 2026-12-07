use std::rc::Rc;

use gpui::{AnyElement, IntoElement, TestAppContext, VisualTestContext};

use super::{Cell, Log, click_key, foreground, key, keys_of, secondary, shown};
use crate::collections::tag_group::{TagGroup, TagItem, TagSnapshot};
use crate::foundation::collection::Key;
use crate::foundation::selection::SelectionMode;
use crate::test_support::{harness, keys, mark, press, press_with};

fn tags() -> Vec<TagItem> {
    ["Rust", "Swift", "Go", "Zig"]
        .into_iter()
        .map(|name| TagItem::new(key(name), name).removable(true))
        .collect()
}

struct Mounted<'a> {
    cx: &'a mut VisualTestContext,
    items: Cell<Vec<TagItem>>,
    removed: Log<Key>,
    selected: Log<Vec<Key>>,
    stops: Log<Key>,
}

fn mount(cx: &mut TestAppContext, mode: SelectionMode, items: Vec<TagItem>) -> Mounted<'_> {
    let items = Cell::new(items);
    let (removed, selected, stops) = (Log::default(), Log::default(), Log::default());
    let (i, r, s, t) = (
        items.clone(),
        removed.clone(),
        selected.clone(),
        stops.clone(),
    );
    let cx = harness(cx, move |_, _| {
        let (i2, r, s, t) = (i.clone(), r.clone(), s.clone(), t.clone());
        TagGroup::new("langs")
            .items(Rc::<[TagItem]>::from(i.get()))
            .selection(mode)
            .on_remove(move |key, window, _| {
                r.push(key.clone());
                i2.set(i2.get().into_iter().filter(|tag| &tag.key != key).collect());
                window.refresh();
            })
            .on_selection_change(move |keys, _, _| s.push(keys.to_vec()))
            .render_tag(
                move |tag: &TagItem, snap: &TagSnapshot, _, _| -> AnyElement {
                    if snap.stop {
                        t.push(tag.key.clone());
                    }
                    tag.label.clone().into_any_element()
                },
            )
    });
    foreground(cx);
    Mounted {
        cx,
        items,
        removed,
        selected,
        stops,
    }
}

fn names(m: &Mounted<'_>) -> Vec<String> {
    m.items
        .get()
        .iter()
        .map(|tag| tag.key.to_string())
        .collect()
}

#[gpui::test]
fn backspace_removes_the_focused_tag_and_focus_moves_to_the_one_before_it(cx: &mut TestAppContext) {
    let m = mount(cx, SelectionMode::None, tags());
    press(m.cx, "langs-swift");
    keys(m.cx, "backspace");
    assert_eq!(m.removed.all(), keys_of(&["swift"]));
    assert_eq!(names(&m), ["rust", "go", "zig"]);
    assert_eq!(
        m.stops.last(),
        Some(key("rust")),
        "focus did not move to the tag before the removed one"
    );
    keys(m.cx, "home delete");
    assert_eq!(m.removed.last(), Some(key("rust")));
    assert_eq!(
        m.stops.last(),
        Some(key("go")),
        "removing the first tag did not fall forward to the next one"
    );
    keys(m.cx, "end delete");
    assert_eq!(m.removed.last(), Some(key("zig")));
    assert_eq!(
        m.stops.last(),
        Some(key("go")),
        "removing the last tag did not fall back to the previous one"
    );
    keys(m.cx, "backspace");
    assert_eq!(names(&m), Vec::<String>::new());
}

#[gpui::test]
fn arrows_rove_between_tags_and_skip_disabled_ones(cx: &mut TestAppContext) {
    let mut items = tags();
    items[1].disabled = true;
    let m = mount(cx, SelectionMode::None, items);
    press(m.cx, "langs-rust");
    keys(m.cx, "right");
    assert_eq!(m.stops.last(), Some(key("go")));
    keys(m.cx, "end");
    assert_eq!(m.stops.last(), Some(key("zig")));
    keys(m.cx, "home left");
    assert_eq!(m.stops.last(), Some(key("rust")));
    keys(m.cx, "right backspace");
    assert_eq!(m.removed.all(), keys_of(&["go"]));
    assert_eq!(
        m.stops.last(),
        Some(key("rust")),
        "focus landed on the disabled tag or skipped back past it wrongly"
    );
    keys(m.cx, "left");
    assert_eq!(
        m.stops.last(),
        Some(key("rust")),
        "roving stopped on the disabled tag"
    );
}

#[gpui::test]
fn the_remove_button_and_clicks_toggle_selection(cx: &mut TestAppContext) {
    let m = mount(cx, SelectionMode::Multiple, tags());
    press(m.cx, "langs-go");
    assert_eq!(m.selected.last(), Some(keys_of(&["go"])));
    let toggle = secondary(m.cx);
    press_with(m.cx, "langs-rust", toggle);
    assert_eq!(m.selected.last(), Some(keys_of(&["go", "rust"])));
    click_key(m.cx, "space");
    assert_eq!(m.selected.last(), Some(keys_of(&["go"])));
    press(m.cx, "langs-go-remove");
    assert_eq!(m.removed.all(), keys_of(&["go"]));
    assert_eq!(
        m.selected.last(),
        Some(Vec::new()),
        "a removed tag stayed selected"
    );
    assert_eq!(mark("langs").label, "ListBox");
    assert_eq!(mark("langs-rust").label, "ListBoxOption");
    assert_eq!(mark("langs-rust-remove").label, "Button");
}

#[gpui::test]
fn a_controlled_selection_waits_for_the_owner(cx: &mut TestAppContext) {
    let asked = Log::<Vec<Key>>::default();
    let a = asked.clone();
    let cx = harness(cx, move |_, _| {
        let a = a.clone();
        TagGroup::new("langs")
            .items(Rc::<[TagItem]>::from(tags()))
            .selection(SelectionMode::Single)
            .selected(keys_of(&["zig"]))
            .on_selection_change(move |keys, _, _| a.push(keys.to_vec()))
    });
    foreground(cx);
    press(cx, "langs-rust");
    assert_eq!(asked.last(), Some(keys_of(&["rust"])));
    press(cx, "langs-zig");
    assert_eq!(
        asked.last(),
        Some(Vec::new()),
        "pressing the selected tag did not clear it"
    );
}

#[gpui::test]
fn a_disabled_group_removes_nothing(cx: &mut TestAppContext) {
    let removed = Log::<Key>::default();
    let r = removed.clone();
    let cx = harness(cx, move |_, _| {
        let r = r.clone();
        TagGroup::new("langs")
            .items(Rc::<[TagItem]>::from(tags()))
            .disabled(true)
            .on_remove(move |key, _, _| r.push(key.clone()))
    });
    foreground(cx);
    assert!(!shown("langs-rust-remove"));
    press(cx, "langs-rust");
    keys(cx, "backspace delete");
    assert!(removed.all().is_empty());
    assert_eq!(mark("langs-rust").label, "ListBoxOption");
}
