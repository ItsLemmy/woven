use std::ops::Range;

use gpui::{
    App, AvailableSpace, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId,
    ElementInputHandler, Entity, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId,
    IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad,
    Pixels, Point, ScrollEvent, ShapedLine, SharedString, Size, Style, TextAlign, TextRun,
    UnderlineStyle, Window, WrappedLine, fill, point, px, relative, size,
};

use crate::foundation::theme::Theme;
use crate::text::input::{TextInput, TextMode};

pub const CARET_WIDTH: Pixels = px(2.);

pub(crate) enum Layout {
    Line(Box<ShapedLine>),
    Lines(Lines),
}

pub(crate) struct Lines {
    pub text: SharedString,
    pub lines: Vec<(usize, WrappedLine)>,
    pub line_height: Pixels,
}

impl Lines {
    fn new(text: SharedString, wrapped: Vec<WrappedLine>, line_height: Pixels) -> Self {
        let mut start = 0;
        let lines = wrapped
            .into_iter()
            .map(|line| {
                let at = start;
                start += line.len() + 1;
                (at, line)
            })
            .collect();
        Self {
            text,
            lines,
            line_height,
        }
    }

    pub fn rows(&self) -> usize {
        self.lines
            .iter()
            .map(|(_, line)| line.wrap_boundaries().len() + 1)
            .sum::<usize>()
            .max(1)
    }

    pub fn height(&self) -> Pixels {
        self.line_height * self.rows() as f32
    }

    pub fn position(&self, index: usize) -> Point<Pixels> {
        let mut y = px(0.);
        for (start, line) in &self.lines {
            if index <= start + line.len() {
                let at = line.position_for_index(index - start, self.line_height);
                let at = at.unwrap_or_default();
                return point(at.x, y + at.y);
            }
            y += line.size(self.line_height).height;
        }
        point(px(0.), (y - self.line_height).max(px(0.)))
    }

    pub fn index(&self, position: Point<Pixels>) -> usize {
        let mut y = px(0.);
        let last = self.lines.len().saturating_sub(1);
        for (row, (start, line)) in self.lines.iter().enumerate() {
            let height = line.size(self.line_height).height;
            if position.y < y + height || row == last {
                let within = (position.y - y).clamp(px(0.), height - px(1.));
                let at =
                    line.closest_index_for_position(point(position.x, within), self.line_height);
                return start + at.unwrap_or_else(|end| end);
            }
            y += height;
        }
        0
    }

    pub fn rects(&self, range: Range<usize>, width: Pixels) -> Vec<Bounds<Pixels>> {
        let (from, to) = (self.position(range.start), self.position(range.end));
        let tall = self.line_height;
        if from.y == to.y {
            return vec![Bounds::from_corners(from, point(to.x, to.y + tall))];
        }
        let mut rects = vec![Bounds::from_corners(from, point(width, from.y + tall))];
        if to.y > from.y + tall {
            rects.push(Bounds::from_corners(
                point(px(0.), from.y + tall),
                point(width, to.y),
            ));
        }
        rects.push(Bounds::from_corners(
            point(px(0.), to.y),
            point(to.x, to.y + tall),
        ));
        rects
    }
}

pub struct TextElement {
    input: Entity<TextInput>,
}

pub struct TextPrepaint {
    layout: Option<Layout>,
    selections: Vec<PaintQuad>,
    caret: Option<PaintQuad>,
    scroll: Point<Pixels>,
    hitbox: Hitbox,
}

impl TextElement {
    pub fn new(input: Entity<TextInput>) -> Self {
        Self { input }
    }

    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    fn display(&self, window: &Window, cx: &App) -> (SharedString, Vec<TextRun>) {
        let input = self.input.read(cx);
        let theme = Theme::of(window, cx);
        let style = window.text_style();
        let empty = input.buffer().is_empty();
        let (text, color) = match (empty, input.disabled()) {
            (true, _) => (input.placeholder().clone(), theme.color.text_muted),
            (false, true) => (input.display().clone(), theme.color.text_disabled),
            (false, false) => (input.display().clone(), style.color),
        };
        let marked = (input.buffer().marked())
            .filter(|_| !empty)
            .map(|marked| input.shown_offset(marked.start)..input.shown_offset(marked.end));
        let runs = runs(&text, marked, color, &style);
        (text, runs)
    }

    fn prepaint_line(
        &self,
        bounds: Bounds<Pixels>,
        text: SharedString,
        runs: &[TextRun],
        window: &mut Window,
        cx: &mut App,
    ) -> (Layout, Vec<PaintQuad>, Option<PaintQuad>, Point<Pixels>) {
        let theme = Theme::of(window, cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(text, font_size, runs, None);
        let input = self.input.read(cx);
        let empty = input.buffer().is_empty();
        let selection = input.selection();
        let (start, end) = (
            input.shown_offset(selection.start),
            input.shown_offset(selection.end),
        );
        let cursor = input.shown_offset(input.buffer().cursor());
        let caret_x = if empty {
            px(0.)
        } else {
            line.x_for_index(cursor)
        };
        let width = bounds.size.width;
        let limit = match empty {
            true => px(0.),
            false => (line.width() + CARET_WIDTH - width).max(px(0.)),
        };
        let mut scroll = input.scroll.x.min(limit);
        if input.reveal {
            if caret_x + CARET_WIDTH > scroll + width {
                scroll = caret_x + CARET_WIDTH - width;
            }
            if caret_x < scroll {
                scroll = caret_x;
            }
        }
        let scroll = point(scroll.clamp(px(0.), limit), px(0.));
        let left = bounds.left() - scroll.x;
        let selections = match selection.is_empty() || empty {
            true => Vec::new(),
            false => vec![fill(
                Bounds::from_corners(
                    point(left + line.x_for_index(start), bounds.top()),
                    point(left + line.x_for_index(end), bounds.bottom()),
                ),
                theme.color.selection,
            )],
        };
        let caret = fill(
            Bounds::new(
                point(left + caret_x, bounds.top()),
                size(CARET_WIDTH, bounds.size.height),
            ),
            style.color,
        );
        (
            Layout::Line(Box::new(line)),
            selections,
            Some(caret),
            scroll,
        )
    }

    fn prepaint_lines(
        &self,
        bounds: Bounds<Pixels>,
        text: SharedString,
        runs: &[TextRun],
        window: &mut Window,
        cx: &mut App,
    ) -> (Layout, Vec<PaintQuad>, Option<PaintQuad>, Point<Pixels>) {
        let theme = Theme::of(window, cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let tall = window.line_height();
        let wrapped = window
            .text_system()
            .shape_text(text.clone(), font_size, runs, Some(bounds.size.width), None)
            .map(|lines| lines.into_vec())
            .unwrap_or_default();
        let lines = Lines::new(text, wrapped, tall);
        let input = self.input.read(cx);
        let empty = input.buffer().is_empty();
        let selection = input.selection();
        let shown = input.shown_offset(selection.start)..input.shown_offset(selection.end);
        let caret = match empty {
            true => Point::default(),
            false => lines.position(input.shown_offset(input.buffer().cursor())),
        };
        let height = bounds.size.height;
        let limit = (lines.height() - height).max(px(0.));
        let mut scroll = input.scroll.y.min(limit);
        if input.reveal {
            if caret.y + tall > scroll + height {
                scroll = caret.y + tall - height;
            }
            if caret.y < scroll {
                scroll = caret.y;
            }
        }
        let scroll = point(px(0.), scroll.clamp(px(0.), limit));
        let origin = point(bounds.left(), bounds.top() - scroll.y);
        let at = |rect: Bounds<Pixels>| Bounds::new(rect.origin + origin, rect.size);
        let selections = match selection.is_empty() || empty {
            true => Vec::new(),
            false => lines
                .rects(shown, bounds.size.width)
                .into_iter()
                .map(|rect| fill(at(rect), theme.color.selection))
                .collect(),
        };
        let caret = fill(at(Bounds::new(caret, size(CARET_WIDTH, tall))), style.color);
        (Layout::Lines(lines), selections, Some(caret), scroll)
    }

    fn listen(&self, hitbox: &Hitbox, window: &mut Window) {
        let input = self.input.clone();
        let over = hitbox.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && over.is_hovered(window)
            {
                input.update(cx, |input, cx| {
                    let shift = event.modifiers.shift;
                    input.press(event.position, shift, event.click_count, window, cx)
                });
            }
        });
        let input = self.input.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && input.read(cx).drag.is_some() {
                input.update(cx, |input, cx| match event.pressed_button {
                    Some(MouseButton::Left) => input.drag_to(event.position, window, cx),
                    _ => input.release(),
                });
            }
        });
        let input = self.input.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && input.read(cx).drag.is_some()
            {
                input.update(cx, |input, _| input.release());
            }
        });
        let input = self.input.clone();
        let over = hitbox.clone();
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && over.is_hovered(window) {
                let delta = event.delta.pixel_delta(window.line_height());
                if input.update(cx, |input, cx| input.scroll_by(delta, cx)) {
                    cx.stop_propagation();
                }
            }
        });
    }
}

fn runs(
    text: &SharedString,
    marked: Option<Range<usize>>,
    color: Hsla,
    style: &gpui::TextStyle,
) -> Vec<TextRun> {
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let Some(marked) = marked.filter(|marked| marked.end <= text.len()) else {
        return vec![run];
    };
    [
        TextRun {
            len: marked.start,
            ..run.clone()
        },
        TextRun {
            len: marked.end - marked.start,
            underline: Some(UnderlineStyle {
                color: Some(color),
                thickness: px(1.),
                wavy: false,
            }),
            ..run.clone()
        },
        TextRun {
            len: text.len() - marked.end,
            ..run
        },
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect()
}

impl IntoElement for TextElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = TextPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let tall = window.line_height();
        let TextMode::MultiLine { rows } = self.input.read(cx).mode() else {
            style.size.height = tall.into();
            return (window.request_layout(style, [], cx), ());
        };
        let most = rows.unwrap_or(usize::MAX).max(1);
        let (text, runs) = self.display(window, cx);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let measure = move |known: Size<Option<Pixels>>,
                            space: Size<AvailableSpace>,
                            window: &mut Window,
                            _: &mut App| {
            let width = known.width.or(match space.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let shaped = width.and_then(|width| {
                window
                    .text_system()
                    .shape_text(text.clone(), font_size, &runs, Some(width), None)
                    .ok()
            });
            let rows = shaped.map_or(1, |lines| {
                lines
                    .iter()
                    .map(|line| line.wrap_boundaries().len() + 1)
                    .sum::<usize>()
            });
            size(width.unwrap_or_default(), tall * rows.clamp(1, most) as f32)
        };
        (window.request_measured_layout(style, measure), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let (text, runs) = self.display(window, cx);
        let (layout, selections, caret, scroll) = match self.input.read(cx).multiline() {
            true => self.prepaint_lines(bounds, text, &runs, window, cx),
            false => self.prepaint_line(bounds, text, &runs, window, cx),
        };
        self.input.update(cx, |input, _| {
            input.scroll = scroll;
            input.reveal = false;
        });
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        TextPrepaint {
            layout: Some(layout),
            selections,
            caret,
            scroll,
            hitbox,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.input.read(cx);
        let focus = gpui::Focusable::focus_handle(input, cx);
        let disabled = input.disabled();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        if !disabled {
            window.set_cursor_style(CursorStyle::IBeam, &prepaint.hitbox);
            self.listen(&prepaint.hitbox, window);
        }
        let caret = self
            .input
            .update(cx, |input, cx| input.caret_visible(window, cx));
        let Some(layout) = prepaint.layout.take() else {
            return;
        };
        let tall = window.line_height();
        let mask = match &layout {
            Layout::Line(_) => Bounds::from_corners(
                point(bounds.left(), bounds.top() - tall),
                point(bounds.right(), bounds.bottom() + tall),
            ),
            Layout::Lines(_) => bounds,
        };
        let scroll = prepaint.scroll;
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            for selection in prepaint.selections.drain(..) {
                window.paint_quad(selection);
            }
            match &layout {
                Layout::Line(line) => {
                    let origin = point(bounds.left() - scroll.x, bounds.top());
                    line.paint(origin, tall, TextAlign::Left, None, window, cx)
                        .ok();
                }
                Layout::Lines(lines) => {
                    let mut top = bounds.top() - scroll.y;
                    for (_, line) in &lines.lines {
                        let origin = point(bounds.left(), top);
                        line.paint(origin, tall, TextAlign::Left, None, window, cx)
                            .ok();
                        top += line.size(tall).height;
                    }
                }
            }
            if caret && let Some(quad) = prepaint.caret.take() {
                window.paint_quad(quad);
            }
        });
        self.input.update(cx, |input, _| {
            input.layout = Some(layout);
            input.bounds = Some(bounds);
        });
    }
}
