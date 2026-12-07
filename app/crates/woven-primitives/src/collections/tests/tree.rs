use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Entity, Modifiers, Styled, TestAppContext, VisualTestContext, px};

use super::{Log, foreground, key, keys_of, shown};
use crate::collections::tree::{Tree, TreeState};
use crate::foundation::collection::{ItemMeta, Key};
use crate::foundation::selection::SelectionMode;
use crate::test_support::{advance, harness, keys, mark, press, press_with};

fn files() -> Rc<[ItemMeta]> {
    [
        ("src", 0),
        ("app", 1),
        ("main.rs", 2),
        ("lib.rs", 2),
        ("ui", 1),
        ("button.rs", 2),
        ("docs", 0),
        ("guide.md", 1),
        ("README.md", 0),
    ]
    .into_iter()
    .map(|(name, level)| ItemMeta::new(key(name), name).level(level))
    .collect()
}

struct Mounted<'a> {
    cx: &'a mut VisualTestContext,
    state: Entity<TreeState>,
    expanded: Log<Vec<Key>>,
    selected: Log<Vec<Key>>,
    activated: Log<Key>,
}

fn mount(cx: &mut TestAppContext, mode: SelectionMode) -> Mounted<'_> {
    let (expanded, selected, activated) = (Log::default(), Log::default(), Log::default());
    let slot: Rc<RefCell<Option<Entity<TreeState>>>> = Rc::default();
    let (e, s, a, seen) = (
        expanded.clone(),
        selected.clone(),
        activated.clone(),
        slot.clone(),
    );
    let cx = harness(cx, move |window, cx| {
        let state = window.use_keyed_state("files-state", cx, TreeState::new);
        seen.replace(Some(state.clone()));
        let (e, s, a) = (e.clone(), s.clone(), a.clone());
        Tree::new("files")
            .state(&state)
            .items(files())
            .selection(mode)
            .w(px(240.))
            .on_expanded_change(move |keys: &[Key], _, _| e.push(keys.to_vec()))
            .on_selection_change(move |keys: &[Key], _, _| s.push(keys.to_vec()))
            .on_activate(move |key, _, _| a.push(key.clone()))
    });
    foreground(cx);
    let state = slot.borrow().clone().expect("the tree rendered");
    Mounted {
        cx,
        state,
        expanded,
        selected,
        activated,
    }
}

fn active(m: &mut Mounted<'_>) -> Option<Key> {
    let state = m.state.clone();
    m.cx.read(|cx| state.read(cx).active().cloned())
}

fn open(m: &mut Mounted<'_>) -> Vec<Key> {
    let state = m.state.clone();
    m.cx.read(|cx| state.read(cx).expanded().cloned().collect())
}

#[gpui::test]
fn right_and_left_expand_enter_climb_and_collapse(cx: &mut TestAppContext) {
    let mut m = mount(cx, SelectionMode::Single);
    press(m.cx, "files-src");
    assert_eq!(m.selected.last(), Some(keys_of(&["src"])));
    assert!(!shown("files-app"));
    keys(m.cx, "right");
    assert_eq!(m.expanded.last(), Some(keys_of(&["src"])));
    assert!(shown("files-app"));
    keys(m.cx, "right");
    assert_eq!(active(&mut m), Some(key("app")));
    keys(m.cx, "right down");
    assert_eq!(active(&mut m), Some(key("main.rs")));
    keys(m.cx, "right");
    assert_eq!(
        active(&mut m),
        Some(key("main.rs")),
        "a leaf moved on right"
    );
    keys(m.cx, "left");
    assert_eq!(active(&mut m), Some(key("app")));
    keys(m.cx, "left");
    assert_eq!(open(&mut m), keys_of(&["src"]));
    keys(m.cx, "left");
    assert_eq!(active(&mut m), Some(key("src")));
    keys(m.cx, "end");
    assert_eq!(active(&mut m), Some(key("README.md")));
    keys(m.cx, "enter");
    assert_eq!(m.activated.last(), Some(key("README.md")));
    assert_eq!(m.selected.last(), Some(keys_of(&["README.md"])));
}

#[gpui::test]
fn star_expands_every_sibling_at_the_current_level(cx: &mut TestAppContext) {
    let mut m = mount(cx, SelectionMode::Single);
    press(m.cx, "files-docs");
    keys(m.cx, "*");
    assert_eq!(open(&mut m), keys_of(&["docs", "src"]));
    assert!(shown("files-app") && shown("files-guide.md"));
    keys(m.cx, "up");
    assert_eq!(active(&mut m), Some(key("ui")));
    keys(m.cx, "*");
    assert_eq!(open(&mut m), keys_of(&["app", "docs", "src", "ui"]));
}

#[gpui::test]
fn type_ahead_only_reaches_visible_rows(cx: &mut TestAppContext) {
    let mut m = mount(cx, SelectionMode::Single);
    press(m.cx, "files-src");
    keys(m.cx, "l");
    assert_eq!(
        active(&mut m),
        Some(key("src")),
        "type-ahead reached a hidden row"
    );
    advance(m.cx, 2000);
    keys(m.cx, "r");
    assert_eq!(active(&mut m), Some(key("README.md")));
    m.cx.update(|_, cx| {
        m.state.update(cx, |state, cx| {
            state.set_expanded(keys_of(&["src", "app"]), cx)
        })
    });
    m.cx.run_until_parked();
    assert!(shown("files-lib.rs"));
    advance(m.cx, 2000);
    keys(m.cx, "l");
    assert_eq!(active(&mut m), Some(key("lib.rs")));
}

#[gpui::test]
fn the_chevron_toggles_and_shift_click_selects_visible_ranges(cx: &mut TestAppContext) {
    let mut m = mount(cx, SelectionMode::Multiple);
    press(m.cx, "files-src-chevron");
    assert_eq!(open(&mut m), keys_of(&["src"]));
    assert!(m.selected.all().is_empty(), "the chevron selected its row");
    press(m.cx, "files-app");
    press_with(m.cx, "files-docs", Modifiers::shift());
    assert_eq!(m.selected.last(), Some(keys_of(&["app", "docs", "ui"])));
    press(m.cx, "files-src-chevron");
    assert!(!shown("files-app"));
    assert_eq!(active(&mut m), Some(key("docs")));
    keys(m.cx, "up");
    assert_eq!(active(&mut m), Some(key("src")));
}

#[gpui::test]
fn an_uncontrolled_tree_opens_its_default_branches(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| {
        Tree::new("files").items(files()).default_expanded(["docs"])
    });
    foreground(cx);
    assert!(shown("files-guide.md"));
    assert!(!shown("files-app"));
    press(cx, "files-docs");
    keys(cx, "left");
    assert!(!shown("files-guide.md"));
}

#[gpui::test]
fn a_disabled_tree_keeps_its_roles_and_ignores_keys(cx: &mut TestAppContext) {
    let expanded = Log::<Vec<Key>>::default();
    let e = expanded.clone();
    let cx = harness(cx, move |_, _| {
        let e = e.clone();
        Tree::new("files")
            .items(files())
            .disabled(true)
            .on_expanded_change(move |keys: &[Key], _, _| e.push(keys.to_vec()))
    });
    foreground(cx);
    assert_eq!(mark("files").label, "Tree");
    assert_eq!(mark("files-src").label, "TreeItem");
    press(cx, "files-src");
    keys(cx, "right *");
    press(cx, "files-src-chevron");
    assert!(expanded.all().is_empty());
    assert!(!shown("files-app"));
}
