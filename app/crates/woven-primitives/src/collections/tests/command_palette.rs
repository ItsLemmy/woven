use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Entity, Role, Styled, TestAppContext, VisualTestContext, px};

use super::{Cell, Log, commit, compose, focused, foreground, marks_with, shown, text_of};
use crate::collections::command_palette::{
    CommandGroup, CommandItem, CommandPalette, CommandRow, CommandState, rank,
};
use crate::collections::filter::Filter;
use crate::foundation::a11y::node;
use crate::foundation::collection::Key;
use crate::test_support::{harness, keys, mark, press};
use crate::text::input::TextInput;

fn groups() -> Rc<[CommandGroup]> {
    Rc::from(vec![
        CommandGroup::new("file", "File"),
        CommandGroup::new("view", "View"),
    ])
}

fn commands() -> Rc<[CommandItem]> {
    Rc::from(vec![
        CommandItem::new("new-tab", "New Tab")
            .group("file")
            .shortcut("cmd-t"),
        CommandItem::new("open-file", "Open File").group("file"),
        CommandItem::new("print", "Print")
            .group("file")
            .disabled(true),
        CommandItem::new("toggle-sidebar", "Toggle Sidebar")
            .group("view")
            .keywords(["panel"]),
        CommandItem::new("zoom-in", "Zoom In").group("view"),
    ])
}

struct Mounted<'a> {
    cx: &'a mut VisualTestContext,
    input: Entity<TextInput>,
    state: Entity<CommandState>,
    chosen: Log<Key>,
    opens: Log<bool>,
}

fn mount(cx: &mut TestAppContext, owned: Option<Cell<bool>>) -> Mounted<'_> {
    let (chosen, opens) = (Log::<Key>::default(), Log::<bool>::default());
    let slot: Rc<RefCell<Option<Entity<CommandState>>>> = Rc::default();
    let (c, o, seen) = (chosen.clone(), opens.clone(), slot.clone());
    let cx = harness(cx, move |window, cx| {
        let state = window.use_keyed_state("palette-state", cx, CommandState::new);
        seen.replace(Some(state.clone()));
        let (c, o) = (c.clone(), o.clone());
        let palette = CommandPalette::new("palette")
            .state(&state)
            .groups(groups())
            .commands(commands())
            .on_select(move |key, _, _| c.push(key.clone()))
            .on_open_change(move |open, _, _| o.push(*open))
            .trigger(node("open-palette", Role::Button).size(px(40.)));
        match &owned {
            Some(owned) => palette.open(owned.get()),
            None => palette,
        }
    });
    foreground(cx);
    let state = slot.borrow().clone().expect("the palette rendered");
    let input = cx.read(|cx| state.read(cx).input().clone());
    Mounted {
        cx,
        input,
        state,
        chosen,
        opens,
    }
}

fn active(m: &mut Mounted<'_>) -> Option<Key> {
    let state = m.state.clone();
    m.cx.read(|cx| state.read(cx).active().cloned())
}

#[gpui::test]
fn opening_focuses_the_search_and_enter_runs_the_first_command(cx: &mut TestAppContext) {
    let m = mount(cx, None);
    assert!(!shown("palette-dialog-surface"));
    press(m.cx, "open-palette");
    assert!(shown("palette-dialog-surface"));
    assert_eq!(mark("palette-dialog-surface").label, "Dialog");
    assert!(focused(m.cx, &m.input), "the search field was not focused");
    assert_eq!(m.opens.all(), [true]);
    keys(m.cx, "enter");
    assert_eq!(m.chosen.all(), [Key::from("new-tab")]);
    assert!(!shown("palette-dialog-surface"));
    assert_eq!(m.opens.all(), [true, false]);
}

#[gpui::test]
fn arrows_skip_group_headers_and_disabled_commands(cx: &mut TestAppContext) {
    let mut m = mount(cx, None);
    press(m.cx, "open-palette");
    assert_eq!(active(&mut m), Some(Key::from("new-tab")));
    keys(m.cx, "down down");
    assert_eq!(
        active(&mut m),
        Some(Key::from("toggle-sidebar")),
        "the cursor stopped on print or the View header"
    );
    keys(m.cx, "cmd-down");
    assert_eq!(active(&mut m), Some(Key::from("zoom-in")));
    keys(m.cx, "cmd-up");
    assert_eq!(active(&mut m), Some(Key::from("new-tab")));
    keys(m.cx, "up");
    assert_eq!(active(&mut m), Some(Key::from("new-tab")));
    keys(m.cx, "pagedown enter");
    assert_eq!(m.chosen.all(), [Key::from("zoom-in")]);
}

#[gpui::test]
fn fuzzy_search_ranks_across_groups_and_marks_matched_letters(cx: &mut TestAppContext) {
    let mut m = mount(cx, None);
    press(m.cx, "open-palette");
    crate::test_support::type_text(m.cx, "zi");
    assert_eq!(active(&mut m), Some(Key::from("zoom-in")));
    let rows = marks_with("palette-");
    assert!(rows.contains(&"palette-group-view".to_string()));
    assert!(!rows.contains(&"palette-group-file".to_string()));
    keys(m.cx, "backspace backspace");
    crate::test_support::type_text(m.cx, "panel");
    assert_eq!(
        active(&mut m),
        Some(Key::from("toggle-sidebar")),
        "keywords were not searched"
    );
    let found = rank(&Filter::Fuzzy, "in", &groups(), &commands());
    assert_eq!(
        found.first(),
        Some(&CommandRow::Header(1)),
        "the group holding the best match was not ranked first"
    );
    let ranges = match &found[1] {
        CommandRow::Command { index, matched } => (*index, matched.ranges.clone()),
        other => panic!("expected a command, got {other:?}"),
    };
    assert_eq!(ranges, (4, vec![5..7]));
    assert_eq!(found[2], CommandRow::Header(0));
}

#[gpui::test]
fn an_empty_search_shows_the_empty_state(cx: &mut TestAppContext) {
    let m = mount(cx, None);
    press(m.cx, "open-palette");
    crate::test_support::type_text(m.cx, "qqq");
    assert!(shown("palette-empty"));
    keys(m.cx, "enter");
    assert!(m.chosen.all().is_empty());
    assert!(shown("palette-dialog-surface"));
}

#[gpui::test]
fn composing_blocks_enter_and_escape(cx: &mut TestAppContext) {
    let mut m = mount(cx, None);
    press(m.cx, "open-palette");
    compose(m.cx, &m.input, "zo");
    keys(m.cx, "enter");
    assert!(
        m.chosen.all().is_empty(),
        "enter ran a command while composing"
    );
    keys(m.cx, "escape");
    assert!(
        shown("palette-dialog-surface"),
        "escape closed while composing"
    );
    commit(m.cx, &m.input, "zo");
    assert_eq!(active(&mut m), Some(Key::from("zoom-in")));
    keys(m.cx, "escape");
    assert!(shown("palette-dialog-surface"));
    keys(m.cx, "escape");
    assert!(!shown("palette-dialog-surface"));
    assert_eq!(text_of(m.cx, &m.input), "", "the query survived closing");
}

#[gpui::test]
fn a_controlled_palette_asks_its_owner_to_close(cx: &mut TestAppContext) {
    let owned = Cell::new(true);
    let m = mount(cx, Some(owned.clone()));
    assert!(shown("palette-dialog-surface"));
    keys(m.cx, "escape");
    assert_eq!(m.opens.all(), [false]);
    assert!(
        shown("palette-dialog-surface"),
        "a controlled palette closed itself"
    );
    owned.set(false);
    m.cx.update(|window, _| window.refresh());
    m.cx.run_until_parked();
    assert!(!shown("palette-dialog-surface"));
}

#[gpui::test]
fn clicking_a_command_runs_it_but_a_disabled_one_does_nothing(cx: &mut TestAppContext) {
    let m = mount(cx, None);
    press(m.cx, "open-palette");
    press(m.cx, "palette-print");
    assert!(m.chosen.all().is_empty());
    assert!(
        focused(m.cx, &m.input),
        "a click moved focus off the search"
    );
    assert_eq!(mark("palette-open-file").label, "ListBoxOption");
    press(m.cx, "palette-open-file");
    assert_eq!(m.chosen.all(), [Key::from("open-file")]);
}

#[gpui::test]
fn home_and_end_stay_in_the_field_for_the_caret(cx: &mut TestAppContext) {
    let mut m = mount(cx, None);
    press(m.cx, "open-palette");
    crate::test_support::type_text(m.cx, "o");
    let first = active(&mut m);
    keys(m.cx, "down");
    let moved = active(&mut m);
    assert_ne!(moved, first);
    keys(m.cx, "home end");
    assert_eq!(active(&mut m), moved, "home or end moved the highlight");
}

#[gpui::test]
fn escape_clears_the_text_before_it_closes(cx: &mut TestAppContext) {
    let mut m = mount(cx, None);
    press(m.cx, "open-palette");
    crate::test_support::type_text(m.cx, "zoom");
    keys(m.cx, "escape");
    assert!(
        shown("palette-dialog-surface"),
        "escape closed instead of clearing"
    );
    assert_eq!(text_of(m.cx, &m.input), "");
    assert_eq!(active(&mut m), Some(Key::from("new-tab")));
    assert!(
        !m.opens.all().contains(&false),
        "clearing asked the owner to close"
    );
    keys(m.cx, "escape");
    assert!(!shown("palette-dialog-surface"));
}
