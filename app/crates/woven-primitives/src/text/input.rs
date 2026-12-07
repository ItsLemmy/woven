use std::borrow::Cow;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, Bounds, ClipboardItem, Context, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyContext, ParentElement, Pixels, Point, Render, Role,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Task, UTF16Selection, Window,
    div, point, px, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::foundation::actions::WP_TEXT_INPUT;
use crate::foundation::window_ui::WindowUi;
use crate::text::buffer::TextBuffer;
use crate::text::element::{Layout, TextElement};
use crate::text::keys::{self, *};

pub const BLINK: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextEvent {
    Changed,
    Submitted,
    Cancelled,
    Focused,
    Blurred,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextMode {
    SingleLine,
    MultiLine { rows: Option<usize> },
}

pub type TextFilter = Rc<dyn Fn(&str) -> bool>;

pub type TextTransform = Rc<dyn Fn(&str, bool) -> String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Drag {
    Chars,
    Words(Range<usize>),
    Lines(Range<usize>),
}

pub struct TextInput {
    buffer: TextBuffer,
    focus: FocusHandle,
    placeholder: SharedString,
    label: Option<SharedString>,
    mask: Option<char>,
    mode: TextMode,
    disabled: bool,
    read_only: bool,
    filter: Option<TextFilter>,
    transform: Option<TextTransform>,
    display: SharedString,
    pub(crate) scroll: Point<Pixels>,
    pub(crate) reveal: bool,
    pub(crate) layout: Option<Layout>,
    pub(crate) bounds: Option<Bounds<Pixels>>,
    pub(crate) drag: Option<Drag>,
    blink: Option<Task<()>>,
    caret_on: bool,
    _focus_events: [Subscription; 2],
}

fn utf16_to_offset(text: &str, utf16: usize) -> usize {
    let mut count = 0;
    for (at, char) in text.char_indices() {
        count += char.len_utf16();
        if count > utf16 {
            return at;
        }
    }
    text.len()
}

impl TextInput {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let id = cx.entity_id();
        cx.on_release(move |_, cx| WindowUi::clear_composing(id, cx))
            .detach();
        let focus = cx.focus_handle().tab_stop(true);
        let focus_events = [
            cx.on_focus(&focus, window, Self::focused),
            cx.on_blur(&focus, window, Self::blurred),
        ];
        Self {
            buffer: TextBuffer::default(),
            focus,
            placeholder: SharedString::default(),
            label: None,
            mask: None,
            mode: TextMode::SingleLine,
            disabled: false,
            read_only: false,
            filter: None,
            transform: None,
            display: SharedString::default(),
            scroll: Point::default(),
            reveal: true,
            layout: None,
            bounds: None,
            drag: None,
            blink: None,
            caret_on: true,
            _focus_events: focus_events,
        }
    }

    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    pub fn selection(&self) -> Range<usize> {
        self.buffer.selection()
    }

    pub fn composing(&self) -> bool {
        self.buffer.is_composing()
    }

    pub fn placeholder(&self) -> &SharedString {
        &self.placeholder
    }

    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let placeholder = placeholder.into();
        if self.placeholder != placeholder {
            self.placeholder = placeholder;
            cx.notify();
        }
    }

    pub fn label(&self) -> Option<&SharedString> {
        self.label.as_ref()
    }

    pub fn set_label(&mut self, label: Option<SharedString>, cx: &mut Context<Self>) {
        if self.label != label {
            self.label = label;
            cx.notify();
        }
    }

    pub fn mask(&self) -> Option<char> {
        self.mask
    }

    pub fn set_mask(&mut self, mask: Option<char>, cx: &mut Context<Self>) {
        if self.mask != mask {
            self.mask = mask;
            self.refresh_display();
            cx.notify();
        }
    }

    pub fn mode(&self) -> TextMode {
        self.mode
    }

    pub fn multiline(&self) -> bool {
        matches!(self.mode, TextMode::MultiLine { .. })
    }

    pub fn set_mode(&mut self, mode: TextMode, cx: &mut Context<Self>) {
        if self.mode != mode {
            self.mode = mode;
            self.layout = None;
            self.reveal = true;
            cx.notify();
        }
    }

    pub fn disabled(&self) -> bool {
        self.disabled
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.focus = self.focus.clone().tab_stop(!disabled);
            self.blink = None;
            self.drag = None;
            cx.notify();
        }
    }

    pub fn read_only(&self) -> bool {
        self.read_only
    }

    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        if self.read_only != read_only {
            self.read_only = read_only;
            self.blink = None;
            cx.notify();
        }
    }

    pub fn max_len(&self) -> Option<usize> {
        self.buffer.max_len()
    }

    pub fn set_max_len(&mut self, max_len: Option<usize>) {
        self.buffer.set_max_len(max_len);
    }

    pub fn set_filter(&mut self, filter: Option<TextFilter>) {
        self.filter = filter;
    }

    pub fn set_transform(&mut self, transform: Option<TextTransform>) {
        self.transform = transform;
    }

    pub fn editable(&self) -> bool {
        !self.disabled && !self.read_only
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if !self.disabled {
            self.focus.focus(window, cx);
        }
    }

    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.composing() {
            return false;
        }
        let text = self.clean(text, true);
        let changed = self.buffer.text() != text;
        self.buffer.set_text(&text);
        self.scroll = Point::default();
        self.after_edit(changed, window, cx);
        if !changed {
            self.after_move(window, cx);
        }
        true
    }

    pub fn select(
        &mut self,
        range: Range<usize>,
        reversed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.composing() {
            self.buffer.select(range, reversed);
            self.after_move(window, cx);
        }
    }

    pub fn select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.composing() {
            self.buffer.select_all();
            self.after_move(window, cx);
        }
    }

    pub(crate) fn display(&self) -> &SharedString {
        &self.display
    }

    pub fn blinking(&self) -> bool {
        self.blink.is_some()
    }

    fn refresh_display(&mut self) {
        let text = self.buffer.text();
        self.display = match self.mask {
            None => SharedString::from(text.to_string()),
            Some(mask) => mask.to_string().repeat(text.graphemes(true).count()).into(),
        };
    }

    pub(crate) fn shown_offset(&self, offset: usize) -> usize {
        let offset = self.buffer.clamp(offset);
        match self.mask {
            None => offset,
            Some(mask) => self.buffer.text()[..offset].graphemes(true).count() * mask.len_utf8(),
        }
    }

    pub(crate) fn text_offset(&self, shown: usize) -> usize {
        match self.mask {
            None => self.buffer.clamp(shown),
            Some(mask) => {
                let nth = shown / mask.len_utf8();
                let text = self.buffer.text();
                text.grapheme_indices(true)
                    .nth(nth)
                    .map_or(text.len(), |(at, _)| at)
            }
        }
    }

    fn clean<'a>(&self, text: &'a str, paste: bool) -> Cow<'a, str> {
        if !text.contains(['\n', '\r']) {
            return Cow::Borrowed(text);
        }
        if self.multiline() {
            return Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"));
        }
        let joiner = if paste { " " } else { "" };
        Cow::Owned(text.replace("\r\n", joiner).replace(['\n', '\r'], joiner))
    }

    fn transformed<'a>(&self, text: Cow<'a, str>, paste: bool) -> Option<Cow<'a, str>> {
        let Some(transform) = &self.transform else {
            return Some(text);
        };
        let shaped = transform(&text, paste);
        (shaped.is_empty() == text.is_empty()).then_some(Cow::Owned(shaped))
    }

    fn admits(&self, text: &str) -> bool {
        text.is_empty() || self.filter.as_ref().is_none_or(|filter| filter(text))
    }

    fn sync_composing(&self, window: &mut Window, cx: &mut Context<Self>) {
        let id = cx.entity_id();
        let composing = self.composing();
        let ui = match composing {
            true => Some(WindowUi::of(window, cx)),
            false => WindowUi::try_of(window, cx),
        };
        if let Some(ui) = ui {
            ui.update(cx, |ui, _| ui.set_composing(id, composing));
        }
    }

    fn after_edit(&mut self, changed: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !changed {
            return;
        }
        self.refresh_display();
        self.sync_composing(window, cx);
        self.caret_on = true;
        self.blink = None;
        self.reveal = true;
        window.notify_text_input_changed(&self.focus);
        cx.emit(TextEvent::Changed);
        cx.notify();
    }

    pub(crate) fn after_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.caret_on = true;
        self.blink = None;
        self.reveal = true;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn insert(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        paste: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let text = self.transformed(self.clean(text, paste), paste);
        let changed = if let Some(text) = text.filter(|text| self.admits(text)) {
            self.buffer.replace(range, &text)
        } else if self.composing() {
            self.buffer.replace(None, "")
        } else {
            false
        };
        self.after_edit(changed, window, cx);
    }

    fn mark(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let text = self.clean(text, false);
        let text = if self.admits(&text) { text } else { "".into() };
        let selected = selected_utf16
            .map(|range| utf16_to_offset(&text, range.start)..utf16_to_offset(&text, range.end));
        let changed = self.buffer.replace_and_mark(range, &text, selected);
        self.after_edit(changed, window, cx);
    }

    fn focused(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(TextEvent::Focused);
        cx.notify();
    }

    fn blurred(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let committed = self.buffer.unmark();
        if committed {
            self.sync_composing(window, cx);
            cx.emit(TextEvent::Changed);
        }
        self.blink = None;
        self.caret_on = true;
        self.drag = None;
        cx.emit(TextEvent::Blurred);
        cx.notify();
    }

    pub(crate) fn caret_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let shows = self.focus.is_focused(window)
            && window.is_window_active()
            && self.editable()
            && self.buffer.selection().is_empty();
        if !shows || cx.reduce_motion() {
            self.blink = None;
            self.caret_on = true;
        } else if self.blink.is_none() {
            self.blink = Some(cx.spawn(async move |input, cx| {
                cx.background_executor().timer(BLINK).await;
                input
                    .update(cx, |input, cx| {
                        if let Some(turn) = input.blink.take() {
                            turn.detach();
                        }
                        input.caret_on = !input.caret_on;
                        cx.notify();
                    })
                    .ok();
            }));
        }
        shows && self.caret_on
    }

    fn word_range(&self, offset: usize) -> Range<usize> {
        match self.mask {
            Some(_) => 0..self.buffer.len(),
            None => self.buffer.word_at(offset),
        }
    }

    fn line_range(&self, offset: usize) -> Range<usize> {
        match self.multiline() {
            true => self.buffer.line_at(offset),
            false => 0..self.buffer.len(),
        }
    }

    fn word_before(&self, offset: usize) -> usize {
        match self.mask {
            Some(_) => self.buffer.line_start(offset),
            None => self.buffer.previous_word_start(offset),
        }
    }

    fn word_after(&self, offset: usize) -> usize {
        match self.mask {
            Some(_) => self.buffer.line_end(offset),
            None => self.buffer.next_word_end(offset),
        }
    }

    pub(crate) fn index_for_point(&self, position: Point<Pixels>) -> usize {
        let Some(bounds) = self.bounds else {
            return self.buffer.cursor();
        };
        if self.buffer.is_empty() {
            return 0;
        }
        match &self.layout {
            Some(Layout::Line(line)) if line.text == self.display => {
                if position.y < bounds.top() {
                    return 0;
                }
                if position.y > bounds.bottom() {
                    return self.buffer.len();
                }
                let x = position.x - bounds.left() + self.scroll.x;
                self.text_offset(line.closest_index_for_x(x))
            }
            Some(Layout::Lines(lines)) if lines.text == self.display => {
                let within = position - bounds.origin;
                let at = lines.index(point(within.x, within.y + self.scroll.y));
                self.text_offset(at)
            }
            _ => self.buffer.cursor(),
        }
    }

    pub(crate) fn press(
        &mut self,
        position: Point<Pixels>,
        shift: bool,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        self.focus.focus(window, cx);
        if self.composing() {
            return;
        }
        let at = self.index_for_point(position);
        self.drag = Some(Drag::Chars);
        match (shift, clicks) {
            (true, _) => self.buffer.select_to(at),
            (false, 0 | 1) => self.buffer.move_to(at),
            (false, 2) => {
                let word = self.word_range(at);
                self.buffer.select(word.clone(), false);
                self.drag = Some(Drag::Words(word));
            }
            (false, 3) if self.multiline() => {
                let line = self.line_range(at);
                self.buffer.select(line.clone(), false);
                self.drag = Some(Drag::Lines(line));
            }
            (false, _) => {
                self.buffer.select_all();
                self.drag = None;
            }
        }
        self.after_move(window, cx);
    }

    pub(crate) fn drag_to(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let at = self.index_for_point(position);
        let before = (self.buffer.selection(), self.buffer.reversed());
        match drag {
            Drag::Chars => self.buffer.select_to(at),
            Drag::Words(ref origin) | Drag::Lines(ref origin) => {
                let under = match drag {
                    Drag::Words(_) => self.word_range(at),
                    _ => self.line_range(at),
                };
                let range = under.start.min(origin.start)..under.end.max(origin.end);
                self.buffer.select(range, under.start < origin.start);
            }
        }
        if before != (self.buffer.selection(), self.buffer.reversed()) {
            self.after_move(window, cx);
        }
    }

    pub(crate) fn release(&mut self) {
        self.drag = None;
    }

    pub(crate) fn scroll_by(&mut self, delta: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let before = self.scroll;
        match self.multiline() {
            true => self.scroll.y = (self.scroll.y - delta.y).max(px(0.)),
            false => self.scroll.x = (self.scroll.x - delta.x - delta.y).max(px(0.)),
        }
        let moved = before != self.scroll;
        if moved {
            self.reveal = false;
            cx.notify();
        }
        moved
    }

    fn moved(&mut self, to: usize, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing() {
            return;
        }
        match select {
            true => self.buffer.select_to(to),
            false => self.buffer.move_to(to),
        }
        self.after_move(window, cx);
    }

    fn delete_toward(&mut self, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing() || !self.editable() {
            return;
        }
        let changed = self.buffer.delete_to(to);
        self.after_edit(changed, window, cx);
    }

    fn vertical(&mut self, down: bool, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.multiline() {
            cx.propagate();
            return;
        }
        let cursor = self.buffer.cursor();
        let to = match &self.layout {
            Some(Layout::Lines(lines)) if lines.text == self.display => {
                let at = lines.position(self.shown_offset(cursor));
                let tall = lines.line_height;
                let y = if down { at.y + tall } else { at.y - tall };
                if y < px(0.) {
                    0
                } else if y >= lines.height() {
                    self.buffer.len()
                } else {
                    self.text_offset(lines.index(point(at.x, y + tall / 2.)))
                }
            }
            _ if down => self.buffer.len(),
            _ => 0,
        };
        self.moved(to, select, window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.previous_grapheme(self.buffer.cursor());
        self.delete_toward(to, window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.next_grapheme(self.buffer.cursor());
        self.delete_toward(to, window, cx);
    }

    fn delete_word_back(
        &mut self,
        _: &DeleteWordBack,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = self.word_before(self.buffer.cursor());
        self.delete_toward(to, window, cx);
    }

    fn delete_word_forward(
        &mut self,
        _: &DeleteWordForward,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = self.word_after(self.buffer.cursor());
        self.delete_toward(to, window, cx);
    }

    fn delete_to_start(&mut self, _: &DeleteToStart, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.line_start(self.buffer.cursor());
        self.delete_toward(to, window, cx);
    }

    fn delete_to_end(&mut self, _: &DeleteToEnd, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.line_end(self.buffer.cursor());
        self.delete_toward(to, window, cx);
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.buffer.selection();
        let to = match selection.is_empty() {
            true => self.buffer.previous_grapheme(selection.start),
            false => selection.start,
        };
        self.moved(to, false, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.buffer.selection();
        let to = match selection.is_empty() {
            true => self.buffer.next_grapheme(selection.end),
            false => selection.end,
        };
        self.moved(to, false, window, cx);
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        self.vertical(false, false, window, cx);
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        self.vertical(true, false, window, cx);
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.word_before(self.buffer.selection().start);
        self.moved(to, false, window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.word_after(self.buffer.selection().end);
        self.moved(to, false, window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.line_start(self.buffer.cursor());
        self.moved(to, false, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.line_end(self.buffer.cursor());
        self.moved(to, false, window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.previous_grapheme(self.buffer.cursor());
        self.moved(to, true, window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.next_grapheme(self.buffer.cursor());
        self.moved(to, true, window, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        self.vertical(false, true, window, cx);
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        self.vertical(true, true, window, cx);
    }

    fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = self.word_before(self.buffer.cursor());
        self.moved(to, true, window, cx);
    }

    fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = self.word_after(self.buffer.cursor());
        self.moved(to, true, window, cx);
    }

    fn select_to_start(&mut self, _: &SelectToStart, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.line_start(self.buffer.cursor());
        self.moved(to, true, window, cx);
    }

    fn select_to_end(&mut self, _: &SelectToEnd, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.buffer.line_end(self.buffer.cursor());
        self.moved(to, true, window, cx);
    }

    fn select_everything(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all(window, cx);
    }

    fn copyable(&self) -> Option<String> {
        let selected = self.buffer.selected_text();
        (self.mask.is_none() && !selected.is_empty()).then(|| selected.to_string())
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.copyable() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing() || !self.editable() {
            return;
        }
        let Some(text) = self.copyable() else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let changed = self.buffer.replace(None, "");
        self.after_edit(changed, window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing() {
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        self.insert(None, &text, true, window, cx);
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing() || !self.editable() {
            return;
        }
        let changed = self.buffer.undo();
        self.after_edit(changed, window, cx);
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing() || !self.editable() {
            return;
        }
        let changed = self.buffer.redo();
        self.after_edit(changed, window, cx);
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        if !self.composing() && !self.disabled {
            cx.emit(TextEvent::Submitted);
        }
    }

    fn cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        if self.composing() {
            return;
        }
        cx.emit(TextEvent::Cancelled);
        cx.propagate();
    }

    fn newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        if !self.multiline() {
            cx.propagate();
            return;
        }
        if !self.composing() {
            self.insert(None, "\n", false, window, cx);
        }
    }

    fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    fn line_bounds(&self, range: Range<usize>, bounds: Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
        let (start, end) = (self.shown_offset(range.start), self.shown_offset(range.end));
        match &self.layout {
            _ if self.buffer.is_empty() => {
                let tall = match &self.layout {
                    Some(Layout::Lines(lines)) => lines.line_height,
                    _ => bounds.size.height,
                };
                vec![Bounds::new(bounds.origin, size(px(0.), tall))]
            }
            Some(Layout::Line(line)) if line.text == self.display => {
                let left = bounds.left() - self.scroll.x;
                vec![Bounds::from_corners(
                    point(left + line.x_for_index(start), bounds.top()),
                    point(left + line.x_for_index(end), bounds.bottom()),
                )]
            }
            Some(Layout::Lines(lines)) if lines.text == self.display => {
                let origin = point(bounds.left(), bounds.top() - self.scroll.y);
                lines
                    .rects(start..end, bounds.size.width)
                    .into_iter()
                    .map(|rect| Bounds::new(rect.origin + origin, rect.size))
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

impl EventEmitter<TextEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.buffer.range_from_utf16(&range);
        adjusted_range.replace(self.buffer.range_to_utf16(&range));
        Some(self.buffer.text()[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        ignore_disabled_input: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if self.disabled && !ignore_disabled_input {
            return None;
        }
        Some(UTF16Selection {
            range: self.buffer.range_to_utf16(&self.buffer.selection()),
            reversed: self.buffer.reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.buffer.marked()?;
        Some(self.buffer.range_to_utf16(&marked))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.buffer.unmark();
        self.after_edit(changed, window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|range| self.buffer.range_from_utf16(&range));
        self.insert(range, text, false, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|range| self.buffer.range_from_utf16(&range));
        self.mark(range, new_text, new_selected_range, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.buffer.range_from_utf16(&range_utf16);
        let rects = self.line_bounds(range, element_bounds);
        let first = *rects.first()?;
        let last = *rects.last()?;
        Some(match rects.len() {
            1 => first,
            _ => Bounds::from_corners(
                first.origin,
                point(first.right(), first.bottom().max(last.bottom())),
            ),
        })
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let range = self.buffer.range_from_utf16(&range_utf16);
        self.line_bounds(range, element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.bounds?;
        bounds.localize(&point)?;
        let offset = self.index_for_point(point);
        Some(self.buffer.offset_to_utf16(offset))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.buffer.range_from_utf16(&range_utf16);
        self.select(range, false, window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.offset_to_utf16(self.buffer.len()))
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.editable()
    }
}

impl Render for TextInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut context = KeyContext::default();
        context.add(WP_TEXT_INPUT);
        if self.multiline() {
            context.add(keys::MULTILINE);
        }
        let role = match (self.mask, self.multiline()) {
            (Some(_), _) => Role::PasswordInput,
            (None, true) => Role::MultilineTextInput,
            (None, false) => Role::TextInput,
        };
        let mut root = div()
            .id("wp-text-input")
            .role(role)
            .aria_value(self.display.clone())
            .aria_placeholder(self.placeholder.clone())
            .key_context(context)
            .w_full()
            .flex();
        if let Some(label) = self.label.clone() {
            root = root.aria_label(label);
        }
        if !self.disabled {
            root = root.track_focus(&self.focus);
        }
        root.on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::delete_word_back))
            .on_action(cx.listener(Self::delete_word_forward))
            .on_action(cx.listener(Self::delete_to_start))
            .on_action(cx.listener(Self::delete_to_end))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::select_to_start))
            .on_action(cx.listener(Self::select_to_end))
            .on_action(cx.listener(Self::select_everything))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(Self::newline))
            .on_action(cx.listener(Self::show_character_palette))
            .child(TextElement::new(cx.entity()))
    }
}
