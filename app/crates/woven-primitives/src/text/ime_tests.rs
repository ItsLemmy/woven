use gpui::{Context, Entity, EntityInputHandler, TestAppContext, VisualTestContext, Window};

use crate::test_support::{keys, type_text};
use crate::text::input::{TextEvent, TextInput};
use crate::text::input_tests::{blur, edit, focus, mount, text, took, window_composing};

#[derive(Clone, Copy, Debug)]
enum Ime {
    Mark(&'static str),
    Commit(&'static str),
}

use Ime::{Commit, Mark};

const HANGEUL: &[Ime] = &[
    Mark("ㅎ"),
    Mark("하"),
    Mark("한"),
    Commit("한"),
    Mark("ㄱ"),
    Mark("그"),
    Mark("글"),
];

const ANNYEONG: &[Ime] = &[
    Mark("ㅇ"),
    Mark("아"),
    Mark("안"),
    Commit("안"),
    Mark("ㄴ"),
    Mark("녀"),
    Mark("녕"),
    Commit("녕"),
    Mark("ㅎ"),
    Mark("하"),
    Mark("핫"),
    Commit("하"),
    Mark("세"),
    Mark("셍"),
    Commit("세"),
    Mark("요"),
];

impl Ime {
    fn apply(self, input: &mut TextInput, window: &mut Window, cx: &mut Context<TextInput>) {
        match self {
            Mark(text) => input.replace_and_mark_text_in_range(None, text, None, window, cx),
            Commit(text) => input.replace_text_in_range(None, text, window, cx),
        }
    }
}

fn play(input: &Entity<TextInput>, steps: &[Ime], cx: &mut VisualTestContext) {
    for step in steps {
        edit(input, cx, |input, window, cx| step.apply(input, window, cx));
    }
}

fn marked(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> Option<std::ops::Range<usize>> {
    cx.update(|window, cx| input.update(cx, |input, cx| input.marked_text_range(window, cx)))
}

#[gpui::test]
fn marking_flags_the_window_as_composing_until_the_commit(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    play(&input, &[Mark("ㅎ")], cx);
    assert!(cx.read(|cx| input.read(cx).composing()));
    assert!(window_composing(cx));
    play(&input, &[Commit("ㅎ")], cx);
    assert!(!cx.read(|cx| input.read(cx).composing()));
    assert!(!window_composing(cx));
}

#[gpui::test]
fn hangeul_composition_types_each_syllable_once(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    play(&input, HANGEUL, cx);
    assert_eq!(text(&input, cx), "한글");
    assert_eq!(marked(&input, cx), Some(1..2));
    edit(&input, cx, |input, window, cx| {
        input.unmark_text(window, cx)
    });
    assert_eq!(text(&input, cx), "한글");
    assert_eq!(marked(&input, cx), None);
    assert!(!window_composing(cx));
}

#[gpui::test]
fn annyeong_composition_keeps_only_committed_syllables(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    play(&input, ANNYEONG, cx);
    assert_eq!(text(&input, cx), "안녕하세요");
    assert_eq!(marked(&input, cx), Some(4..5));
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 15..15);
    assert!(took(&events, TextEvent::Changed) >= ANNYEONG.len());
}

#[gpui::test]
fn an_empty_mark_cancels_the_composition(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "ab");
    play(&input, &[Mark("に"), Mark("にほ"), Mark("")], cx);
    assert_eq!(text(&input, cx), "ab");
    assert_eq!(marked(&input, cx), None);
    assert!(!window_composing(cx));
}

#[gpui::test]
fn marked_selection_is_relative_to_the_marked_text_in_utf16(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "x");
    edit(&input, cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "😀に", Some(2..3), window, cx)
    });
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 5..8);
    let selected = cx.update(|window, cx| {
        input.update(cx, |input, cx| input.selected_text_range(false, window, cx))
    });
    assert_eq!(selected.map(|selected| selected.range), Some(3..4));
    assert_eq!(marked(&input, cx), Some(1..4));
}

#[gpui::test]
fn utf16_ranges_replace_the_right_characters(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "a");
    edit(&input, cx, |input, window, cx| {
        input.replace_text_in_range(None, "😀b", window, cx);
        input.replace_text_in_range(Some(1..3), "x", window, cx);
    });
    assert_eq!(text(&input, cx), "axb");
}

#[gpui::test]
fn text_for_range_snaps_onto_character_boundaries(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    edit(&input, cx, |input, window, cx| {
        input.set_text("a😀b", window, cx);
    });
    let (inside, adjusted) = cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            let mut adjusted = None;
            let text = input.text_for_range(2..3, &mut adjusted, window, cx);
            (text, adjusted)
        })
    });
    assert_eq!(inside.as_deref(), Some("😀"));
    assert_eq!(adjusted, Some(1..3));
    let all = cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.text_for_range(0..99, &mut None, window, cx)
        })
    });
    assert_eq!(all.as_deref(), Some("a😀b"));
}

#[gpui::test]
fn enter_while_composing_does_not_submit(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    play(&input, &[Mark("か")], cx);
    keys(cx, "enter");
    assert_eq!(took(&events, TextEvent::Submitted), 0);
    play(&input, &[Commit("か")], cx);
    keys(cx, "enter");
    assert_eq!(took(&events, TextEvent::Submitted), 1);
}

#[gpui::test]
fn escape_while_composing_is_left_to_the_input_method(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    play(&input, &[Mark("か")], cx);
    keys(cx, "escape");
    assert_eq!(took(&events, TextEvent::Cancelled), 0);
    assert!(cx.read(|cx| input.read(cx).composing()));
    play(&input, &[Mark("")], cx);
    keys(cx, "escape");
    assert_eq!(took(&events, TextEvent::Cancelled), 1);
}

#[gpui::test]
fn set_text_is_refused_while_composing(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    play(&input, &[Mark("ㅎ")], cx);
    edit(&input, cx, |input, window, cx| {
        assert!(!input.set_text("replaced", window, cx));
    });
    assert_eq!(text(&input, cx), "ㅎ");
    play(&input, &[Commit("ㅎ")], cx);
    edit(&input, cx, |input, window, cx| {
        assert!(input.set_text("replaced", window, cx));
    });
    assert_eq!(text(&input, cx), "replaced");
}

#[gpui::test]
fn blurring_commits_the_composition_and_clears_the_window_flag(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    play(&input, &[Mark("ㅎ"), Mark("하")], cx);
    assert!(window_composing(cx));
    blur(cx);
    assert_eq!(text(&input, cx), "하");
    assert!(!cx.read(|cx| input.read(cx).composing()));
    assert!(!window_composing(cx));
    assert_eq!(took(&events, TextEvent::Blurred), 1);
}

#[gpui::test]
fn editing_keys_wait_while_composing(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "ab");
    play(&input, &[Mark("ㅎ")], cx);
    keys(cx, "left backspace");
    assert_eq!(text(&input, cx), "abㅎ");
    assert_eq!(marked(&input, cx), Some(2..3));
}

#[gpui::test]
fn a_composition_undoes_as_one_step(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    play(&input, HANGEUL, cx);
    edit(&input, cx, |input, window, cx| {
        input.unmark_text(window, cx)
    });
    cx.dispatch_action(crate::text::keys::Undo);
    assert_eq!(text(&input, cx), "한");
    cx.dispatch_action(crate::text::keys::Undo);
    assert_eq!(text(&input, cx), "");
}

#[gpui::test]
fn read_only_and_disabled_fields_refuse_input_methods(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, cx| input.set_read_only(true, cx));
    focus(&input, cx);
    let accepts =
        cx.update(|window, cx| input.update(cx, |input, cx| input.accepts_text_input(window, cx)));
    assert!(!accepts);
    play(&input, &[Mark("ㅎ"), Commit("한")], cx);
    assert_eq!(text(&input, cx), "");
    assert!(!window_composing(cx));
}

#[gpui::test]
fn a_masked_field_composes_without_revealing_marked_text(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, cx| input.set_mask(Some('•'), cx));
    focus(&input, cx);
    play(&input, &[Mark("한")], cx);
    assert_eq!(cx.read(|cx| input.read(cx).display().to_string()), "•");
    play(&input, &[Commit("한")], cx);
    assert_eq!(text(&input, cx), "한");
}
