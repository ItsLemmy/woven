mod common;

use std::rc::Rc;

use common::*;
use gpui::{Entity, ParentElement, SharedString, Styled, TestAppContext, div, px};
use woven_primitives::collections::combobox::{Combobox, ComboboxState};
use woven_primitives::collections::command_palette::{CommandItem, CommandPalette, CommandState};
use woven_primitives::collections::filter::Filter;
use woven_primitives::controls::search_field::SearchField;
use woven_primitives::controls::text_field::TextField;
use woven_primitives::foundation::collection::Key;
use woven_primitives::overlays::dialog::Dialog;
use woven_primitives::text::TextInput;
use woven_primitives::text::keys::Undo;

#[gpui::test]
fn composing_in_a_combobox_inside_a_dialog_blocks_escape_for_both_and_enter(
    cx: &mut TestAppContext,
) {
    let (changes, state) = (
        Log::<Option<Key>>::default(),
        Slot::<Entity<ComboboxState>>::default(),
    );
    let (c, s) = (changes.clone(), state.clone());
    let cx = harness(cx, move |_, _| {
        let (c, s) = (c.clone(), s.clone());
        Dialog::new("dlg")
            .trigger(opener("open"))
            .title("Travel")
            .content(move |_, window, cx| {
                let combo = window.use_keyed_state("city-state", cx, ComboboxState::new);
                s.put(combo.clone());
                let c = c.clone();
                Combobox::new("city")
                    .state(&combo)
                    .items(items(&["Amsterdam", "Berlin", "Madrid"]))
                    .filter(Filter::Contains)
                    .w(px(220.))
                    .on_change(move |value: &Option<Key>, _, _| c.push(value.clone()))
            })
    });
    press(cx, "open");
    press(cx, "city");
    let input = cx.read(|cx| state.get().read(cx).input().clone());
    type_text(cx, "a");
    assert!(shown("city-popup-surface"));
    let depth = layers(cx);
    compose(cx, &input, "m");
    assert!(composing(cx));
    keys(cx, "enter");
    assert!(changes.is_empty(), "enter chose while composing");
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(
        shown("city-popup-surface"),
        "escape closed the popup while composing"
    );
    assert!(
        shown("dlg-surface"),
        "escape closed the dialog while composing"
    );
    assert_eq!(layers(cx), depth);
    commit(cx, &input, "m");
    assert!(!composing(cx));
    assert_eq!(text_of(cx, &input), "am");
    keys(cx, "enter");
    assert_eq!(changes.all(), [Some(key("amsterdam"))]);
    assert!(
        shown("dlg-surface"),
        "choosing in the combobox closed the dialog"
    );
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(!shown("dlg-surface"));
}

#[gpui::test]
fn composing_in_a_command_palette_holds_enter_and_escape_until_committed(cx: &mut TestAppContext) {
    let (chosen, state) = (
        Log::<Key>::default(),
        Slot::<Entity<CommandState>>::default(),
    );
    let (c, s) = (chosen.clone(), state.clone());
    let cx = harness(cx, move |window, cx| {
        let palette = window.use_keyed_state("palette-state", cx, CommandState::new);
        s.put(palette.clone());
        let c = c.clone();
        CommandPalette::new("palette")
            .state(&palette)
            .commands(Rc::from(vec![
                CommandItem::new("new-tab", "New Tab"),
                CommandItem::new("zoom-in", "Zoom In"),
            ]))
            .on_select(move |key, _, _| c.push(key.clone()))
            .trigger(opener("open-palette"))
    });
    press(cx, "open-palette");
    let input = cx.read(|cx| state.get().read(cx).input().clone());
    compose(cx, &input, "zo");
    keys(cx, "enter");
    keys(cx, "escape");
    advance(cx, 1_000);
    assert!(chosen.is_empty(), "enter ran a command while composing");
    assert!(
        shown("palette-dialog-surface"),
        "escape closed while composing"
    );
    commit(cx, &input, "zo");
    keys(cx, "enter");
    assert_eq!(chosen.all(), [Key::from("zoom-in")]);
    advance(cx, 1_000);
    assert!(!shown("palette-dialog-surface"));
}

#[gpui::test]
fn composing_in_a_search_field_keeps_escape_from_clearing_it(cx: &mut TestAppContext) {
    let (cleared, field) = (
        Log::<SharedString>::default(),
        Slot::<Entity<TextInput>>::default(),
    );
    let (c, f) = (cleared.clone(), field.clone());
    let cx = harness(cx, move |window, cx| {
        let input = window.use_keyed_state("find-input", cx, TextInput::new);
        f.put(input.clone());
        let c = c.clone();
        SearchField::new("find")
            .state(&input)
            .w(px(200.))
            .on_clear(move |text, _, _| c.push(text.clone()))
    });
    press(cx, "find");
    let input = field.get();
    type_text(cx, "ca");
    compose(cx, &input, "ㅌ");
    keys(cx, "escape");
    assert_eq!(text_of(cx, &input), "caㅌ");
    assert!(cleared.is_empty(), "escape cleared while composing");
    commit(cx, &input, "t");
    keys(cx, "escape");
    assert_eq!(text_of(cx, &input), "");
    assert_eq!(cleared.all(), [SharedString::from("cat")]);
}

#[gpui::test]
fn blurring_a_composing_text_field_commits_and_clears_the_window_flag(cx: &mut TestAppContext) {
    let (blurs, field) = (
        Log::<SharedString>::default(),
        Slot::<Entity<TextInput>>::default(),
    );
    let (b, f) = (blurs.clone(), field.clone());
    let cx = harness(cx, move |window, cx| {
        let input = window.use_keyed_state("name-input", cx, TextInput::new);
        f.put(input.clone());
        let b = b.clone();
        div()
            .flex()
            .gap(px(20.))
            .child(
                TextField::new("name")
                    .state(&input)
                    .w(px(200.))
                    .on_blur(move |text, _, _| b.push(text.clone())),
            )
            .child(target("other"))
    });
    press(cx, "name");
    let input = field.get();
    compose(cx, &input, "ㅎ");
    compose(cx, &input, "하");
    assert!(composing(cx));
    press(cx, "other");
    assert_eq!(text_of(cx, &input), "하");
    assert!(!cx.read(|cx| input.read(cx).composing()));
    assert!(!composing(cx), "the window still thinks it is composing");
    assert_eq!(blurs.all(), [SharedString::from("하")]);
}

#[gpui::test]
fn hangul_in_a_text_field_commits_exact_syllables_and_undoes_each_as_one_step(
    cx: &mut TestAppContext,
) {
    let (changes, field) = (
        Log::<SharedString>::default(),
        Slot::<Entity<TextInput>>::default(),
    );
    let (c, f) = (changes.clone(), field.clone());
    let cx = harness(cx, move |window, cx| {
        let input = window.use_keyed_state("note-input", cx, TextInput::new);
        f.put(input.clone());
        let c = c.clone();
        TextField::new("note")
            .state(&input)
            .w(px(200.))
            .on_change(move |text, _, _| c.push(text.clone()))
    });
    press(cx, "note");
    let input = field.get();
    for syllable in [["ㅎ", "하", "한"], ["ㄱ", "그", "글"]] {
        for step in syllable {
            compose(cx, &input, step);
        }
        commit(cx, &input, syllable[2]);
    }
    assert_eq!(text_of(cx, &input), "한글");
    assert!(!composing(cx));
    assert_eq!(changes.last(), Some(SharedString::from("한글")));
    cx.dispatch_action(Undo);
    cx.run_until_parked();
    assert_eq!(text_of(cx, &input), "한");
    cx.dispatch_action(Undo);
    cx.run_until_parked();
    assert_eq!(text_of(cx, &input), "");
}
