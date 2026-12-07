use std::cell::RefCell;
use std::rc::Rc;

use gpui::{ClipboardItem, Hsla, ParentElement, Styled, TestAppContext, div, hsla, px};

use super::{activate, foreground, log, nothing_focused, record, seen, tab};
use crate::controls::{
    Channel, ColorPicker, ColorPickerSnapshot, Swatch, normalize_hex, parse_hex, to_hex,
};
use crate::foundation::styling::Primitive;
use crate::test_support::{harness, keys, mark, press, type_text};
use crate::text::keys::Paste;

fn hex(color: Hsla) -> String {
    to_hex(color, false)
}

fn palette() -> Rc<[Swatch]> {
    Rc::from(vec![
        Swatch::new("red", parse_hex("#FF0000").unwrap(), "Red"),
        Swatch::new("green", parse_hex("#00FF00").unwrap(), "Green"),
        Swatch::new("blue", parse_hex("#0000FF").unwrap(), "Blue"),
        Swatch::new("cyan", parse_hex("#00FFFF").unwrap(), "Cyan"),
        Swatch::new("magenta", parse_hex("#FF00FF").unwrap(), "Magenta"),
        Swatch::new("yellow", parse_hex("#FFFF00").unwrap(), "Yellow"),
    ])
}

type Seen = Rc<RefCell<Option<ColorPickerSnapshot>>>;

fn watch(picker: ColorPicker, saw: &Seen) -> ColorPicker {
    let saw = saw.clone();
    picker.style_root(move |el, snap, _, _| {
        saw.replace(Some(snap.clone()));
        el
    })
}

fn snapshot(saw: &Seen) -> ColorPickerSnapshot {
    saw.borrow().clone().expect("the picker rendered")
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn normalize_hex_strips_prefixes_and_junk_and_expands_short_pastes() {
    assert_eq!(normalize_hex("#abc", true), "AABBCC");
    assert_eq!(normalize_hex("#abc", false), "ABC");
    assert_eq!(normalize_hex(" 0x112233 ", true), "112233");
    assert_eq!(normalize_hex("0XaBcDeF", true), "ABCDEF");
    assert_eq!(normalize_hex("#f0a8", true), "FF00AA88");
    assert_eq!(normalize_hex("12-34 zz56", true), "123456");
    assert_eq!(normalize_hex("g", false), "");
}

#[test]
fn parse_and_to_hex_round_trip_six_and_eight_digits() {
    for text in ["#000000", "#FFFFFF", "#FF8800", "#123456", "#7F7F7F"] {
        assert_eq!(to_hex(parse_hex(text).unwrap(), false), text);
    }
    for text in ["#12345678", "#FF880000", "#00FF0080"] {
        assert_eq!(to_hex(parse_hex(text).unwrap(), true), text);
    }
    assert_eq!(to_hex(parse_hex("abc").unwrap(), false), "#AABBCC");
    assert_eq!(to_hex(parse_hex("0xabcd").unwrap(), true), "#AABBCCDD");
    assert_eq!(to_hex(parse_hex("#ff8800").unwrap(), true), "#FF8800FF");
    for bad in ["", "#12", "#12345", "#1234567", "#123456789", "nothex"] {
        assert_eq!(parse_hex(bad), None, "{bad:?} parsed");
    }
}

#[gpui::test]
fn arrows_move_focus_over_the_grid_without_choosing(cx: &mut TestAppContext) {
    let (changes, commits) = (log::<Hsla>(), log::<Hsla>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let cx = harness(cx, move |_, _| {
        ColorPicker::new("picker")
            .label("Theme")
            .swatches(palette())
            .columns(3)
            .default_value(parse_hex("#FF0000").unwrap())
            .on_change(on_change.clone())
            .on_commit(on_commit.clone())
    });
    foreground(cx);
    assert_eq!(mark("picker-swatches").label, "RadioGroup");
    assert_eq!(mark("picker-swatches-red").label, "RadioButton");
    tab(cx);
    keys(cx, "right");
    keys(cx, "down");
    keys(cx, "down");
    keys(cx, "left");
    assert!(seen(&changes).is_empty(), "arrows only move focus");
    activate(cx, "space");
    assert_eq!(
        seen(&changes).iter().map(|c| hex(*c)).collect::<Vec<_>>(),
        ["#00FFFF"]
    );
    assert_eq!(seen(&commits).len(), 1);
    keys(cx, "up");
    activate(cx, "enter");
    assert_eq!(hex(seen(&changes)[1]), "#FF0000");
    keys(cx, "end");
    assert_eq!(seen(&changes).len(), 2);
    press(cx, "picker-swatches-green");
    assert_eq!(hex(seen(&changes)[2]), "#00FF00");
    assert_eq!(seen(&commits).len(), 3);
}

#[gpui::test]
fn the_grid_is_one_tab_stop_landing_on_the_chosen_swatch(cx: &mut TestAppContext) {
    let changes = log::<Hsla>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        div()
            .child(
                ColorPicker::new("picker")
                    .swatches(palette())
                    .columns(3)
                    .default_value(parse_hex("#0000FF").unwrap())
                    .on_change(on_change.clone()),
            )
            .child(crate::controls::Button::new("after").label("After"))
    });
    foreground(cx);
    tab(cx);
    keys(cx, "left");
    activate(cx, "space");
    assert_eq!(hex(seen(&changes)[0]), "#00FF00", "focus started on blue");
    tab(cx);
    activate(cx, "space");
    assert_eq!(seen(&changes).len(), 1, "tab left the grid in one step");
}

#[gpui::test]
fn the_hex_field_expands_pastes_and_fires_only_when_complete(cx: &mut TestAppContext) {
    let (changes, commits) = (log::<Hsla>(), log::<Hsla>());
    let (on_change, on_commit) = (record(&changes), record(&commits));
    let saw: Seen = Rc::default();
    let seen_by = saw.clone();
    let cx = harness(cx, move |_, _| {
        watch(
            ColorPicker::new("picker")
                .hex(true)
                .default_value(parse_hex("#102030").unwrap())
                .on_change(on_change.clone())
                .on_commit(on_commit.clone()),
            &seen_by,
        )
    });
    foreground(cx);
    assert_eq!(snapshot(&saw).hex, "#102030");
    tab(cx);
    cx.dispatch_action(crate::text::keys::SelectAll);
    cx.write_to_clipboard(ClipboardItem::new_string("#abc".into()));
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    assert_eq!(hex(seen(&changes)[0]), "#AABBCC");
    assert!(seen(&commits).is_empty(), "typing commits on enter or blur");
    keys(cx, "enter");
    assert_eq!(seen(&commits).len(), 1);
    cx.dispatch_action(crate::text::keys::SelectAll);
    type_text(cx, "#11");
    type_text(cx, "zz22");
    assert_eq!(seen(&changes).len(), 1, "partial and junk input never fire");
    type_text(cx, "33");
    assert_eq!(hex(seen(&changes)[1]), "#112233");
    assert_eq!(snapshot(&saw).hex, "#112233");
    cx.dispatch_action(crate::text::keys::SelectAll);
    cx.write_to_clipboard(ClipboardItem::new_string(" 0x445566 ".into()));
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    assert_eq!(hex(seen(&changes)[2]), "#445566");
}

#[gpui::test]
fn blurring_a_partial_hex_reverts_it_to_the_current_color(cx: &mut TestAppContext) {
    let changes = log::<Hsla>();
    let on_change = record(&changes);
    let saw: Seen = Rc::default();
    let seen_by = saw.clone();
    let cx = harness(cx, move |_, _| {
        div().flex().flex_col().gap(px(10.)).child(watch(
            ColorPicker::new("picker")
                .hex(true)
                .channels(&[Channel::Hue])
                .default_value(parse_hex("#FF8800").unwrap())
                .on_change(on_change.clone()),
            &seen_by,
        ))
    });
    foreground(cx);
    tab(cx);
    cx.dispatch_action(crate::text::keys::SelectAll);
    type_text(cx, "12");
    assert!(seen(&changes).is_empty());
    tab(cx);
    cx.update(|window, cx| window.focus_prev(cx));
    cx.run_until_parked();
    cx.dispatch_action(crate::text::keys::SelectAll);
    cx.dispatch_action(crate::text::keys::Copy);
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("FF8800".into()),
        "the partial text was put back"
    );
    assert_eq!(snapshot(&saw).hex, "#FF8800");
    assert!(seen(&changes).is_empty());
}

#[gpui::test]
fn lightness_to_black_or_white_keeps_hue_and_saturation(cx: &mut TestAppContext) {
    let saw: Seen = Rc::default();
    let seen_by = saw.clone();
    let cx = harness(cx, move |_, _| {
        div().w(px(240.)).child(watch(
            ColorPicker::new("picker")
                .channels(&[Channel::Hue, Channel::Saturation, Channel::Lightness])
                .default_value(hsla(0.5, 0.8, 0.5, 1.)),
            &seen_by,
        ))
    });
    foreground(cx);
    assert_eq!(mark("picker-lightness").label, "Slider");
    tab(cx);
    tab(cx);
    tab(cx);
    keys(cx, "end");
    let white = snapshot(&saw);
    assert_eq!(hex(white.value), "#FFFFFF");
    assert!(close(white.hue, 0.5) && close(white.saturation, 0.8));
    keys(cx, "home");
    let black = snapshot(&saw);
    assert_eq!(hex(black.value), "#000000");
    assert!(close(black.hue, 0.5) && close(black.saturation, 0.8));
    for _ in 0..5 {
        keys(cx, "pageup");
    }
    let back = snapshot(&saw).value;
    assert!(close(back.h, 0.5) && close(back.s, 0.8) && close(back.l, 0.5));
}

#[gpui::test]
fn saturation_to_grey_keeps_the_hue(cx: &mut TestAppContext) {
    let saw: Seen = Rc::default();
    let seen_by = saw.clone();
    let cx = harness(cx, move |_, _| {
        div().w(px(240.)).child(watch(
            ColorPicker::new("picker")
                .channels(&[Channel::Hue, Channel::Saturation])
                .default_value(hsla(0.25, 0.6, 0.5, 1.)),
            &seen_by,
        ))
    });
    foreground(cx);
    tab(cx);
    tab(cx);
    keys(cx, "home");
    let grey = snapshot(&saw);
    assert!(close(grey.value.s, 0.));
    assert!(close(grey.hue, 0.25));
    cx.update(|window, cx| window.focus_prev(cx));
    cx.run_until_parked();
    keys(cx, "right");
    let turned = snapshot(&saw);
    assert!(close(turned.hue, 0.25 + 1. / 360.), "hue {}", turned.hue);
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    keys(cx, "end");
    let vivid = snapshot(&saw).value;
    assert!(close(vivid.h, 0.25 + 1. / 360.) && close(vivid.s, 1.));
}

#[gpui::test]
fn a_controlled_picker_reports_but_shows_its_owners_color(cx: &mut TestAppContext) {
    let changes = log::<Hsla>();
    let on_change = record(&changes);
    let saw: Seen = Rc::default();
    let seen_by = saw.clone();
    let cx = harness(cx, move |_, _| {
        watch(
            ColorPicker::new("picker")
                .swatches(palette())
                .value(parse_hex("#FF0000").unwrap())
                .on_change(on_change.clone()),
            &seen_by,
        )
    });
    press(cx, "picker-swatches-blue");
    assert_eq!(hex(seen(&changes)[0]), "#0000FF");
    assert_eq!(hex(snapshot(&saw).value), "#FF0000");
}

#[gpui::test]
fn a_disabled_picker_takes_no_focus_or_presses(cx: &mut TestAppContext) {
    let changes = log::<Hsla>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        ColorPicker::new("picker")
            .swatches(palette())
            .hex(true)
            .channels(&[Channel::Hue])
            .disabled(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    tab(cx);
    press(cx, "picker-swatches-green");
    type_text(cx, "123456");
    assert!(nothing_focused(cx));
    assert!(seen(&changes).is_empty());
}

#[gpui::test]
fn a_read_only_picker_moves_focus_but_never_changes(cx: &mut TestAppContext) {
    let changes = log::<Hsla>();
    let on_change = record(&changes);
    let cx = harness(cx, move |_, _| {
        ColorPicker::new("picker")
            .swatches(palette())
            .hex(true)
            .channels(&[Channel::Lightness])
            .read_only(true)
            .on_change(on_change.clone())
    });
    foreground(cx);
    press(cx, "picker-swatches-green");
    assert!(!nothing_focused(cx));
    activate(cx, "space");
    keys(cx, "right");
    activate(cx, "enter");
    tab(cx);
    type_text(cx, "123456");
    tab(cx);
    keys(cx, "end");
    assert!(seen(&changes).is_empty());
}
