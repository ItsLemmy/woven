// `closest` is adapted from GPUI's `TextLayout::index_for_position`, in Zed's
// crates/gpui/src/elements/text.rs (https://github.com/zed-industries/zed, commit
// b36b283021c48f1712714b8a0e2ad6ffb578920b). Copyright Zed Industries, Inc. Licensed under the
// Apache License, Version 2.0. Changes: the character boundary nearest the point rather than the
// glyph under it, and a point past the text its nearest end.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Bounds, ClipboardItem, CursorStyle, DispatchPhase, Div, Element, ElementId, FocusHandle,
    GlobalElementId, HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId,
    InteractiveElement, IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, RenderOnce, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, StyledText, TextLayout, Window, actions, div,
};

use crate::controls::support::Callback;
use crate::foundation::a11y::node;
use crate::foundation::bind::keyed;
use crate::foundation::styling::Styling;
use crate::foundation::theme::Theme;
use crate::impl_primitive;
use crate::text::words::word_at;

actions!(woven_selectable, [Copy, SelectAll]);

pub const CONTEXT: &str = "WpSelectableText";

pub fn bindings() -> Vec<KeyBinding> {
    let context = Some(CONTEXT);
    match cfg!(target_os = "macos") {
        true => vec![
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-a", SelectAll, context),
        ],
        false => vec![
            KeyBinding::new("ctrl-c", Copy, context),
            KeyBinding::new("ctrl-a", SelectAll, context),
        ],
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Spot {
    pub piece: usize,
    pub at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Char,
    Word,
    Piece,
}

struct Drawn {
    piece: usize,
    text: SharedString,
    layout: TextLayout,
}

struct Selected {
    anchor: Spot,
    head: Spot,
    texts: Vec<(usize, SharedString)>,
}

impl Selected {
    fn ends(&self) -> (Spot, Spot) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    fn within(&self, piece: usize, text: &str) -> Option<Range<usize>> {
        let (start, end) = self.ends();
        if piece < start.piece || piece > end.piece {
            return None;
        }
        let from = if piece == start.piece { start.at } else { 0 };
        let to = match piece == end.piece {
            true => end.at,
            false => text.len(),
        };
        let (from, to) = (boundary(text, from), boundary(text, to));
        (from < to).then_some(from..to)
    }
}

struct Press {
    at: usize,
    clicks: usize,
    shift: bool,
}

struct Drag {
    unit: Unit,
    origin: (Spot, Spot),
    down: Spot,
}

#[derive(Default)]
struct State {
    color: Hsla,
    joins: SharedString,
    drawn: Vec<Drawn>,
    selected: Option<Selected>,
    drag: Option<Drag>,
}

impl State {
    fn ordered(&self) -> Vec<&Drawn> {
        let mut drawn: Vec<&Drawn> = self.drawn.iter().collect();
        drawn.sort_by_key(|d| d.piece);
        drawn
    }

    fn hit(&self, position: Point<Pixels>) -> Option<Spot> {
        let drawn = self.ordered();
        for (index, each) in drawn.iter().enumerate() {
            let bounds = each.layout.bounds();
            if position.y < bounds.bottom() {
                let beside = (drawn[index + 1..].iter())
                    .take_while(|next| {
                        let next = next.layout.bounds();
                        next.top() < bounds.bottom() && next.left() > bounds.left()
                    })
                    .filter(|next| next.layout.bounds().left() <= position.x)
                    .last();
                let each = beside.unwrap_or(each);
                let bounds = each.layout.bounds();
                let at = match position.y < bounds.top() {
                    true => 0,
                    false => closest(&each.layout, &each.text, position),
                };
                return Some(Spot {
                    piece: each.piece,
                    at,
                });
            }
        }
        drawn.last().map(|last| Spot {
            piece: last.piece,
            at: last.text.len(),
        })
    }

    fn text(&self, piece: usize) -> Option<&SharedString> {
        (self.drawn.iter())
            .find(|d| d.piece == piece)
            .map(|d| &d.text)
    }

    fn check(&mut self, piece: usize, text: &str) {
        let changed = self.selected.as_ref().is_some_and(|selected| {
            (selected.texts.iter()).any(|(each, was)| *each == piece && was.as_ref() != text)
        });
        if changed {
            self.selected = None;
            self.drag = None;
        }
    }

    fn texts(&self) -> Vec<(usize, SharedString)> {
        (self.ordered().into_iter())
            .map(|d| (d.piece, d.text.clone()))
            .collect()
    }

    fn press(&mut self, piece: usize, text: &str, press: Press) {
        let Press { at, clicks, shift } = press;
        let down = Spot { piece, at };
        if shift && let Some(selected) = self.selected.as_mut() {
            selected.head = down;
            let anchor = selected.anchor;
            self.drag = Some(Drag {
                unit: Unit::Char,
                origin: (anchor, anchor),
                down,
            });
            return;
        }
        let (unit, range) = match clicks {
            0 | 1 => (Unit::Char, at..at),
            2 => (Unit::Word, word_at(text, at)),
            _ => (Unit::Piece, 0..text.len()),
        };
        let start = Spot {
            piece,
            at: range.start,
        };
        let end = Spot {
            piece,
            at: range.end,
        };
        self.selected = Some(Selected {
            anchor: start,
            head: end,
            texts: self.texts(),
        });
        self.drag = Some(Drag {
            unit,
            origin: (start, end),
            down,
        });
    }

    fn drag_to(&mut self, position: Point<Pixels>) -> bool {
        let Some(drag) = &self.drag else {
            return false;
        };
        let Some(spot) = self.hit(position) else {
            return false;
        };
        let (unit, origin) = (drag.unit, drag.origin);
        let text = self.text(spot.piece).cloned().unwrap_or_default();
        let reach = match unit {
            Unit::Char => (spot, spot),
            Unit::Word => {
                let word = word_at(&text, spot.at);
                (
                    Spot {
                        piece: spot.piece,
                        at: word.start,
                    },
                    Spot {
                        piece: spot.piece,
                        at: word.end,
                    },
                )
            }
            Unit::Piece => (
                Spot {
                    piece: spot.piece,
                    at: 0,
                },
                Spot {
                    piece: spot.piece,
                    at: text.len(),
                },
            ),
        };
        let (anchor, head) = match reach.0 < origin.0 {
            true => (origin.1, reach.0),
            false => (origin.0, reach.1.max(origin.1)),
        };
        let Some(selected) = self.selected.as_mut() else {
            return false;
        };
        let changed = (selected.anchor, selected.head) != (anchor, head);
        (selected.anchor, selected.head) = (anchor, head);
        changed
    }

    fn release(&mut self) {
        if self.drag.take().is_none() {
            return;
        }
        if (self.selected.as_ref()).is_none_or(|s| s.anchor == s.head) {
            self.selected = None;
        }
    }
}

#[derive(Clone)]
pub struct Selection {
    state: Rc<RefCell<State>>,
    focus: FocusHandle,
}

impl Selection {
    pub fn new(cx: &mut App) -> Self {
        Self {
            state: Rc::default(),
            focus: cx.focus_handle(),
        }
    }

    fn begin_frame(&self, color: Hsla, joins: SharedString) {
        let mut state = self.state.borrow_mut();
        state.color = color;
        state.joins = joins;
        state.drawn.clear();
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn copied(&self) -> Option<String> {
        let state = self.state.borrow();
        let selected = state.selected.as_ref()?;
        let (mut copied, mut joins) = (String::new(), "");
        for (piece, text) in &selected.texts {
            let Some(within) = selected.within(*piece, text) else {
                continue;
            };
            copied.push_str(joins);
            copied.push_str(&text[within]);
            joins = state.joins.as_ref();
        }
        (!copied.is_empty()).then_some(copied)
    }

    pub fn select_all(&self) -> bool {
        let mut state = self.state.borrow_mut();
        let drawn = state.ordered();
        let (Some(first), Some(last)) = (drawn.first(), drawn.last()) else {
            return false;
        };
        let selected = Selected {
            anchor: Spot {
                piece: first.piece,
                at: 0,
            },
            head: Spot {
                piece: last.piece,
                at: last.text.len(),
            },
            texts: drawn.iter().map(|d| (d.piece, d.text.clone())).collect(),
        };
        state.selected = Some(selected);
        true
    }

    pub fn selected(&self) -> Option<(Spot, Spot)> {
        let state = self.state.borrow();
        Some(state.selected.as_ref()?.ends())
    }

    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        state.selected = None;
        state.drag = None;
    }

    fn keys(&self, el: Stateful<Div>, on_copy: Option<Callback<SharedString>>) -> Stateful<Div> {
        let (copy, all) = (self.clone(), self.clone());
        el.track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(move |_: &Copy, window, cx| match copy.copied() {
                Some(text) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    if let Some(on_copy) = &on_copy {
                        on_copy(&SharedString::from(text), window, cx);
                    }
                }
                None => cx.propagate(),
            })
            .on_action(move |_: &SelectAll, window, cx| match all.select_all() {
                true => window.refresh(),
                false => cx.propagate(),
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectableTextPart {
    Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SelectableTextSnapshot {
    pub selected: bool,
    pub focused: bool,
}

#[derive(IntoElement)]
pub struct SelectableText {
    id: ElementId,
    spans: Vec<SharedString>,
    joins: SharedString,
    on_copy: Option<Callback<SharedString>>,
    styling: Styling<SelectableTextSnapshot, SelectableTextPart>,
}

impl_primitive!(SelectableText {
    snapshot: SelectableTextSnapshot,
    part: SelectableTextPart
});

impl SelectableText {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            spans: Vec::new(),
            joins: "\n".into(),
            on_copy: None,
            styling: Styling::new(),
        }
    }

    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.spans = vec![text.into()];
        self
    }

    pub fn span(mut self, text: impl Into<SharedString>) -> Self {
        self.spans.push(text.into());
        self
    }

    pub fn spans(mut self, spans: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.spans.extend(spans.into_iter().map(Into::into));
        self
    }

    pub fn joins(mut self, joins: impl Into<SharedString>) -> Self {
        self.joins = joins.into();
        self
    }

    pub fn on_copy(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }
}

pub fn selection_of(id: &ElementId, window: &mut Window, cx: &mut App) -> Selection {
    keyed(id, "selection", window, cx, |_, cx| Selection::new(cx))
        .read(cx)
        .clone()
}

impl RenderOnce for SelectableText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let selection = selection_of(&self.id, window, cx);
        let theme = Theme::of(window, cx);
        selection.begin_frame(theme.color.selection, self.joins.clone());
        let snap = SelectableTextSnapshot {
            selected: selection.selected().is_some(),
            focused: selection.focus.is_focused(window),
        };
        let single = (self.spans.len() == 1).then(|| self.spans[0].clone());
        let root =
            node(self.id.clone(), Role::Label).when_some(single, |el, text| el.aria_label(text));
        let root = selection.keys(root, self.on_copy);
        let root = self.styling.root(root, &snap, themed_root, window, cx);
        let spans: Vec<Stateful<Div>> = (self.spans.into_iter().enumerate())
            .map(|(piece, text)| {
                let el = div().id(("span", piece));
                self.styling
                    .part(
                        SelectableTextPart::Span,
                        el,
                        &snap,
                        |el, _, _| el,
                        window,
                        cx,
                    )
                    .child(Piece {
                        selection: selection.clone(),
                        piece,
                        text,
                        styled: None,
                    })
            })
            .collect();
        root.children(spans)
    }
}

fn themed_root(el: Stateful<Div>, _: &SelectableTextSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .flex_col()
        .gap(theme.space.xs)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
}

struct Piece {
    selection: Selection,
    piece: usize,
    text: SharedString,
    styled: Option<StyledText>,
}

impl IntoElement for Piece {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Piece {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let (selected, color) = {
            let mut state = self.selection.state.borrow_mut();
            state.check(self.piece, &self.text);
            let selected = (state.selected.as_ref())
                .and_then(|selected| selected.within(self.piece, &self.text));
            (selected, state.color)
        };
        let highlights = selected.map(|range| {
            (
                range,
                HighlightStyle {
                    background_color: Some(color),
                    ..HighlightStyle::default()
                },
            )
        });
        let mut styled = StyledText::new(self.text.clone()).with_highlights(highlights);
        let (layout, ()) = styled.request_layout(None, inspector_id, window, cx);
        self.styled = Some(styled);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        let styled = self.styled.as_mut().expect("laid out");
        styled.prepaint(None, inspector_id, bounds, &mut (), window, cx);
        let drawn = Drawn {
            piece: self.piece,
            text: self.text.clone(),
            layout: styled.layout().clone(),
        };
        let mut state = self.selection.state.borrow_mut();
        state.drawn.retain(|d| d.piece != drawn.piece);
        state.drawn.push(drawn);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let styled = self.styled.as_mut().expect("laid out");
        let layout = styled.layout().clone();
        let piece = self.piece;
        window.set_cursor_style(CursorStyle::IBeam, hitbox);
        let (dragging, selected) = {
            let state = self.selection.state.borrow();
            let dragging = (state.drag.as_ref()).is_some_and(|drag| drag.down.piece == piece);
            (dragging, state.selected.is_some())
        };

        window.on_mouse_event({
            let (selection, hitbox) = (self.selection.clone(), hitbox.clone());
            let text = self.text.clone();
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble
                    || event.button != MouseButton::Left
                    || !hitbox.is_hovered(window)
                {
                    return;
                }
                let press = Press {
                    at: closest(&layout, &text, event.position),
                    clicks: event.click_count,
                    shift: event.modifiers.shift,
                };
                selection.state.borrow_mut().press(piece, &text, press);
                window.focus(&selection.focus, cx);
                window.refresh();
            }
        });

        if selected && piece == 0 {
            let selection = self.selection.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let mut state = selection.state.borrow_mut();
                let inside =
                    (state.drawn.iter()).any(|d| d.layout.bounds().contains(&event.position));
                if !inside {
                    state.selected = None;
                    state.drag = None;
                    window.refresh();
                }
            });
        }

        if dragging {
            let selection = self.selection.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.pressed_button != Some(MouseButton::Left)
                {
                    return;
                }
                cx.stop_propagation();
                if selection.state.borrow_mut().drag_to(event.position) {
                    window.refresh();
                }
            });
            let selection = self.selection.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                    return;
                }
                selection.state.borrow_mut().release();
                window.refresh();
            });
        }

        styled.paint(None, inspector_id, bounds, &mut (), &mut (), window, cx);
    }
}

fn closest(layout: &TextLayout, text: &str, position: Point<Pixels>) -> usize {
    let bounds = layout.bounds();
    if position.y < bounds.top() {
        return 0;
    }
    let line_height = layout.line_height();
    let mut origin = bounds.origin;
    let mut start = 0;
    for line in layout.line_layouts() {
        let bottom = origin.y + line.size(line_height).height;
        if position.y <= bottom {
            let within = (line.closest_index_for_position(position - origin, line_height))
                .unwrap_or_else(|at| at);
            let at = boundary(text, start + within);
            let before = text[..at].char_indices().next_back().map(|(i, _)| i);
            let nearer_before =
                before
                    .zip(layout.position_for_index(at))
                    .is_some_and(|(i, end)| {
                        (layout.position_for_index(i)).is_some_and(|start| {
                            start.y == end.y
                                && (position.x - start.x).abs() < (end.x - position.x).abs()
                        })
                    });
            return match nearer_before {
                true => before.unwrap(),
                false => at,
            };
        }
        origin.y = bottom;
        start += line.len() + 1;
    }
    text.len()
}

fn boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}
