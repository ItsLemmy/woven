use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    ClipboardItem, Context, Entity, Focusable, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use crate::foundation::window_ui::WindowUi;
use crate::test_support::{advance, harness, keys, type_text};
use crate::text::element::Layout;
use crate::text::input::{TextEvent, TextInput, TextMode};
use crate::text::keys::{Copy, Cut, Paste, Redo, SelectAll, Undo};

pub(crate) type Events = Rc<RefCell<Vec<TextEvent>>>;

pub(crate) fn mount(
    cx: &mut TestAppContext,
    width: f32,
    setup: impl Fn(&mut TextInput, &mut Context<TextInput>) + 'static,
) -> (Entity<TextInput>, Events, &mut VisualTestContext) {
    let slot: Rc<RefCell<Option<Entity<TextInput>>>> = Rc::default();
    let seen = slot.clone();
    let setup = Rc::new(setup);
    let cx = harness(cx, move |window, cx| {
        let setup = setup.clone();
        let input = window.use_keyed_state("field", cx, move |window, cx| {
            let mut input = TextInput::new(window, cx);
            setup(&mut input, cx);
            input
        });
        seen.replace(Some(input.clone()));
        div().p(px(10.)).w(px(width)).child(input)
    });
    let input = slot.borrow().clone().expect("the field was rendered");
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let events = Events::default();
    let log = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(&input, move |_, event: &TextEvent, _| {
            log.borrow_mut().push(event.clone())
        })
        .detach()
    });
    (input, events, cx)
}

pub(crate) fn focus(input: &Entity<TextInput>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let handle = input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    cx.run_until_parked();
}

pub(crate) fn blur(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
}

pub(crate) fn edit(
    input: &Entity<TextInput>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut TextInput, &mut Window, &mut Context<TextInput>),
) {
    cx.update(|window, cx| input.update(cx, |input, cx| f(input, window, cx)));
    cx.run_until_parked();
}

pub(crate) fn text(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    cx.read(|cx| input.read(cx).text().to_string())
}

pub(crate) fn window_composing(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| WindowUi::try_of(window, cx).is_some_and(|ui| ui.read(cx).composing()))
}

pub(crate) fn took(events: &Events, event: TextEvent) -> usize {
    events
        .borrow()
        .iter()
        .filter(|seen| **seen == event)
        .count()
}

fn notifies(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> Rc<Cell<usize>> {
    let count = Rc::new(Cell::new(0));
    let counted = count.clone();
    cx.update(|_, cx| {
        cx.observe(input, move |_, _| counted.set(counted.get() + 1))
            .detach()
    });
    count
}

fn point_at(input: &Entity<TextInput>, offset: usize, cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.read(|cx| {
        let input = input.read(cx);
        let bounds = input.bounds.expect("the field was painted");
        let x = match &input.layout {
            Some(Layout::Line(line)) => line.x_for_index(offset),
            _ => panic!("a single line field"),
        };
        point(
            bounds.left() + x - input.scroll.x + px(1.),
            bounds.center().y,
        )
    })
}

fn click(at: Point<Pixels>, clicks: usize, shift: bool, cx: &mut VisualTestContext) {
    let modifiers = Modifiers {
        shift,
        ..Modifiers::none()
    };
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: clicks,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: clicks,
    });
    cx.run_until_parked();
}

const SUBMIT_IN_LINES: &str = if cfg!(target_os = "macos") {
    "cmd-enter"
} else {
    "ctrl-enter"
};

const DELETE_WORD: &str = if cfg!(target_os = "macos") {
    "alt-backspace"
} else {
    "ctrl-backspace"
};

#[gpui::test]
fn typing_inserts_text_and_emits_changed(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "hi there");
    assert_eq!(text(&input, cx), "hi there");
    assert_eq!(took(&events, TextEvent::Changed), 8);
    assert_eq!(took(&events, TextEvent::Focused), 1);
}

#[gpui::test]
fn enter_submits_a_single_line_field(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "go");
    keys(cx, "enter");
    assert_eq!(took(&events, TextEvent::Submitted), 1);
    assert_eq!(text(&input, cx), "go");
}

#[gpui::test]
fn enter_breaks_lines_in_a_multiline_field_and_the_modified_enter_submits(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |input, cx| {
        input.set_mode(TextMode::MultiLine { rows: Some(4) }, cx)
    });
    focus(&input, cx);
    type_text(cx, "a");
    keys(cx, "enter");
    type_text(cx, "b");
    keys(cx, "shift-enter");
    assert_eq!(text(&input, cx), "a\nb\n");
    assert_eq!(took(&events, TextEvent::Submitted), 0);
    keys(cx, SUBMIT_IN_LINES);
    assert_eq!(took(&events, TextEvent::Submitted), 1);
}

#[gpui::test]
fn up_and_down_move_between_lines_of_a_multiline_field(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, cx| {
        input.set_mode(TextMode::MultiLine { rows: None }, cx)
    });
    focus(&input, cx);
    type_text(cx, "abc");
    keys(cx, "enter");
    type_text(cx, "defg");
    keys(cx, "left left up");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 2..2);
    keys(cx, "down");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 6..6);
    keys(cx, "shift-up");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 2..6);
    keys(cx, "up up");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 0..0);
}

#[gpui::test]
fn home_and_end_stay_on_the_current_line(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, cx| {
        input.set_mode(TextMode::MultiLine { rows: None }, cx)
    });
    focus(&input, cx);
    type_text(cx, "one");
    keys(cx, "enter");
    type_text(cx, "two");
    keys(cx, "home");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 4..4);
    keys(cx, "shift-end");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 4..7);
}

#[gpui::test]
fn escape_emits_cancelled(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    keys(cx, "escape");
    assert_eq!(took(&events, TextEvent::Cancelled), 1);
}

#[gpui::test]
fn arrows_and_backspace_move_and_delete_whole_graphemes(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    edit(&input, cx, |input, window, cx| {
        input.set_text("ae\u{301}👍🏽z", window, cx);
    });
    keys(cx, "left left");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 4..4);
    keys(cx, "backspace");
    assert_eq!(text(&input, cx), "a👍🏽z");
    keys(cx, "shift-right");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 1..9);
    keys(cx, "delete");
    assert_eq!(text(&input, cx), "az");
}

#[gpui::test]
fn word_deletion_removes_the_word_before_the_caret(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "hello big world");
    keys(cx, DELETE_WORD);
    assert_eq!(text(&input, cx), "hello big ");
    keys(cx, DELETE_WORD);
    assert_eq!(text(&input, cx), "hello ");
}

#[gpui::test]
fn undo_and_redo_restore_coalesced_typing(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "abc");
    keys(cx, "left");
    type_text(cx, "X");
    cx.dispatch_action(Undo);
    assert_eq!(text(&input, cx), "abc");
    cx.dispatch_action(Undo);
    assert_eq!(text(&input, cx), "");
    cx.dispatch_action(Redo);
    cx.dispatch_action(Redo);
    assert_eq!(text(&input, cx), "abXc");
}

#[gpui::test]
fn copy_cut_and_paste_move_text_through_the_clipboard(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "cut me");
    keys(cx, "shift-left shift-left");
    cx.dispatch_action(Copy);
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("me".to_string())
    );
    cx.dispatch_action(Cut);
    assert_eq!(text(&input, cx), "cut ");
    cx.dispatch_action(Paste);
    cx.dispatch_action(Paste);
    assert_eq!(text(&input, cx), "cut meme");
}

#[gpui::test]
fn pasting_into_a_single_line_field_turns_line_breaks_into_spaces(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    cx.write_to_clipboard(ClipboardItem::new_string("one\ntwo\r\nthree".into()));
    cx.dispatch_action(Paste);
    assert_eq!(text(&input, cx), "one two three");
}

#[gpui::test]
fn masked_fields_refuse_to_copy_or_cut_the_secret(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, cx| input.set_mask(Some('•'), cx));
    focus(&input, cx);
    type_text(cx, "hunter2");
    cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    cx.dispatch_action(SelectAll);
    cx.dispatch_action(Copy);
    cx.dispatch_action(Cut);
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("before".to_string())
    );
    assert_eq!(text(&input, cx), "hunter2");
    assert_eq!(
        cx.read(|cx| input.read(cx).display().to_string()),
        "•••••••"
    );
}

#[gpui::test]
fn masked_word_motion_jumps_over_the_whole_secret(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, cx| input.set_mask(Some('*'), cx));
    focus(&input, cx);
    type_text(cx, "two words");
    keys(cx, DELETE_WORD);
    assert_eq!(text(&input, cx), "");
}

#[gpui::test]
fn a_filter_drops_rejected_input(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, _| {
        input.set_filter(Some(Rc::new(|text: &str| {
            text.chars().all(|char| char.is_ascii_digit())
        })))
    });
    focus(&input, cx);
    type_text(cx, "a1b2c3");
    assert_eq!(text(&input, cx), "123");
    cx.write_to_clipboard(ClipboardItem::new_string("45x".into()));
    cx.dispatch_action(Paste);
    assert_eq!(text(&input, cx), "123");
}

#[gpui::test]
fn max_len_stops_typing_and_trims_pastes(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, _| input.set_max_len(Some(4)));
    focus(&input, cx);
    type_text(cx, "abcdef");
    assert_eq!(text(&input, cx), "abcd");
    cx.dispatch_action(SelectAll);
    cx.write_to_clipboard(ClipboardItem::new_string("👍🏽👍🏽👍🏽👍🏽👍🏽".into()));
    cx.dispatch_action(Paste);
    assert_eq!(text(&input, cx), "👍🏽👍🏽👍🏽👍🏽");
}

#[gpui::test]
fn read_only_fields_select_and_copy_but_never_edit(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |input, cx| input.set_read_only(true, cx));
    edit(&input, cx, |input, window, cx| {
        input.set_text("fixed", window, cx);
    });
    focus(&input, cx);
    type_text(cx, "x");
    keys(cx, "backspace");
    cx.dispatch_action(SelectAll);
    cx.dispatch_action(Cut);
    cx.dispatch_action(Paste);
    assert_eq!(text(&input, cx), "fixed");
    cx.dispatch_action(Copy);
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("fixed".to_string())
    );
    assert_eq!(took(&events, TextEvent::Changed), 1);
}

#[gpui::test]
fn disabled_fields_ignore_clicks_and_typing(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |input, cx| input.set_disabled(true, cx));
    let at = cx.read(|cx| input.read(cx).bounds.expect("painted").center());
    click(at, 1, false, cx);
    let focused = cx.update(|window, cx| input.read(cx).is_focused(window));
    assert!(!focused);
    focus(&input, cx);
    type_text(cx, "x");
    assert_eq!(text(&input, cx), "");
    assert!(
        events
            .borrow()
            .iter()
            .all(|event| *event != TextEvent::Changed)
    );
}

#[gpui::test]
fn set_text_replaces_everything_and_puts_the_caret_at_the_end(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    edit(&input, cx, |input, window, cx| {
        assert!(input.set_text("line\none", window, cx));
    });
    assert_eq!(text(&input, cx), "line one");
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 8..8);
    edit(&input, cx, |input, window, cx| {
        assert!(input.set_text("line one", window, cx));
    });
    assert_eq!(took(&events, TextEvent::Changed), 1);
}

#[gpui::test]
fn clicking_places_the_caret_and_shift_click_extends(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    edit(&input, cx, |input, window, cx| {
        input.set_text("hello world", window, cx);
    });
    let at = point_at(&input, 2, cx);
    click(at, 1, false, cx);
    let focused = cx.update(|window, cx| input.read(cx).is_focused(window));
    assert!(focused);
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 2..2);
    let at = point_at(&input, 8, cx);
    click(at, 1, true, cx);
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 2..8);
}

#[gpui::test]
fn double_click_selects_a_word_and_triple_click_selects_the_line(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    edit(&input, cx, |input, window, cx| {
        input.set_text("hello world", window, cx);
    });
    let at = point_at(&input, 7, cx);
    click(at, 1, false, cx);
    click(at, 2, false, cx);
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 6..11);
    click(at, 3, false, cx);
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 0..11);
}

#[gpui::test]
fn dragging_selects_from_the_press_point(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    edit(&input, cx, |input, window, cx| {
        input.set_text("hello world", window, cx);
    });
    let from = point_at(&input, 1, cx);
    let to = point_at(&input, 4, cx);
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: from,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::none(),
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: to,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| input.read(cx).selection()), 1..4);
    assert!(cx.read(|cx| input.read(cx).drag.is_none()));
}

#[gpui::test]
fn a_narrow_field_scrolls_to_keep_the_caret_visible(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 60., |_, _| {});
    focus(&input, cx);
    type_text(cx, "a long line of text that cannot fit");
    let scrolled = cx.read(|cx| input.read(cx).scroll.x);
    assert!(scrolled > px(0.));
    keys(cx, "home");
    assert_eq!(cx.read(|cx| input.read(cx).scroll.x), px(0.));
}

#[gpui::test]
fn focus_and_blur_emit_events(cx: &mut TestAppContext) {
    let (input, events, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    blur(cx);
    assert_eq!(
        *events.borrow(),
        vec![TextEvent::Focused, TextEvent::Blurred]
    );
}

#[gpui::test]
fn a_focused_caret_blinks_and_typing_restarts_it(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    assert!(cx.read(|cx| input.read(cx).blinking()));
    let count = notifies(&input, cx);
    advance(cx, 2_100);
    assert!(count.get() >= 4, "{} blinks", count.get());
    type_text(cx, "x");
    assert!(cx.read(|cx| input.read(cx).blinking()));
}

#[gpui::test]
fn a_blurred_field_holds_no_timer_and_never_redraws(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "typed");
    advance(cx, 700);
    blur(cx);
    assert!(!cx.read(|cx| input.read(cx).blinking()));
    let count = notifies(&input, cx);
    advance(cx, 60 * 60 * 1000);
    assert_eq!(count.get(), 0);
    assert!(!cx.read(|cx| input.read(cx).blinking()));
}

#[gpui::test]
fn an_inactive_window_stops_the_blink(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    assert!(cx.read(|cx| input.read(cx).blinking()));
    cx.deactivate_window();
    advance(cx, 1_100);
    assert!(!cx.read(|cx| input.read(cx).blinking()));
    let count = notifies(&input, cx);
    advance(cx, 60 * 60 * 1000);
    assert_eq!(count.get(), 0);
}

#[gpui::test]
fn a_selection_shows_no_caret_and_holds_no_timer(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "word");
    cx.dispatch_action(SelectAll);
    assert!(!cx.read(|cx| input.read(cx).blinking()));
}

#[gpui::test]
fn plain_typing_never_flags_the_window_as_composing(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |_, _| {});
    focus(&input, cx);
    type_text(cx, "plain");
    assert!(!window_composing(cx));
}

#[gpui::test]
fn a_transform_reshapes_typed_and_pasted_text_and_drops_emptied_input(cx: &mut TestAppContext) {
    let (input, _, cx) = mount(cx, 300., |input, _| {
        input.set_transform(Some(Rc::new(|text: &str, paste: bool| {
            let upper: String = text.chars().filter(char::is_ascii_alphabetic).collect();
            match paste {
                true => format!("[{}]", upper.to_uppercase()),
                false => upper.to_uppercase(),
            }
        })));
    });
    focus(&input, cx);
    type_text(cx, "ab1");
    assert_eq!(text(&input, cx), "AB");
    cx.dispatch_action(SelectAll);
    type_text(cx, "9");
    assert_eq!(
        text(&input, cx),
        "AB",
        "an input the transform empties edits nothing"
    );
    cx.write_to_clipboard(ClipboardItem::new_string("cd".into()));
    cx.dispatch_action(Paste);
    assert_eq!(text(&input, cx), "[CD]");
}
