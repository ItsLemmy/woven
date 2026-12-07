use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, ScrollStrategy, SharedString, Stateful,
    StatefulInteractiveElement, Styled, UniformListScrollHandle, Window, div, uniform_list,
};

use crate::collections::Space;
use crate::foundation::a11y::{in_set, node};
use crate::foundation::actions::{
    Activate, MoveDown, MoveFirst, MoveLast, MoveUp, PageDown, PageUp, WP_LIST,
};
use crate::foundation::bind::{Callback, keyed};
use crate::foundation::modality::focus_ring;
use crate::foundation::styling::{Styling, part_id, part_item_id};
use crate::foundation::theme::Theme;
use crate::impl_primitive;

pub const PAGE_FALLBACK: usize = 10;

pub type RenderRow = Rc<dyn Fn(usize, &VirtualItemSnapshot, &mut Window, &mut App) -> AnyElement>;
pub type RowStyle = Rc<dyn Fn(Stateful<Div>, &VirtualItemSnapshot, &Theme, &App) -> Stateful<Div>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VirtualListPart {
    Viewport,
    Item,
}

#[derive(Clone, Debug)]
pub struct VirtualListSnapshot {
    pub count: usize,
    pub active: Option<usize>,
    pub selected: Option<usize>,
    pub focused: bool,
    pub disabled: bool,
}

#[derive(Clone, Debug)]
pub struct VirtualItemSnapshot {
    pub index: usize,
    pub active: bool,
    pub selected: bool,
    pub focused: bool,
    pub disabled: bool,
}

struct VirtualState {
    focus: FocusHandle,
    active: Option<usize>,
    scroll: UniformListScrollHandle,
}

#[derive(Clone, Copy)]
enum Go {
    Prev,
    Next,
    First,
    Last,
    PageUp,
    PageDown,
}

#[derive(Clone)]
struct Ctl {
    state: Entity<VirtualState>,
    count: usize,
    row_height: Option<Pixels>,
    selected: Option<usize>,
    on_select: Option<Callback<usize>>,
}

impl Ctl {
    fn current(&self, cx: &App) -> Option<usize> {
        (self.state.read(cx).active)
            .or(self.selected)
            .filter(|&ix| ix < self.count)
            .or((self.count > 0).then_some(0))
    }

    fn page(&self, cx: &App) -> usize {
        let size = self.state.read(cx).scroll.0.borrow().last_item_size;
        match (size, self.row_height) {
            (Some(size), Some(row)) if row.as_f32() > 0. => {
                ((size.item.height.as_f32() / row.as_f32()).floor() as usize).max(1)
            }
            _ => PAGE_FALLBACK,
        }
    }

    fn go(&self, to: Go, cx: &mut App) {
        if self.count == 0 {
            return;
        }
        let last = self.count - 1;
        let at = self.current(cx).unwrap_or(0);
        let next = match to {
            Go::Prev => at.saturating_sub(1),
            Go::Next => (at + 1).min(last),
            Go::First => 0,
            Go::Last => last,
            Go::PageUp => at.saturating_sub(self.page(cx)),
            Go::PageDown => (at + self.page(cx)).min(last),
        };
        self.state.update(cx, |s, cx| {
            s.active = Some(next);
            s.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
            cx.notify();
        });
    }

    fn choose(&self, ix: usize, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.active = Some(ix);
            cx.notify();
        });
        if let Some(on_select) = self.on_select.clone() {
            on_select(&ix, window, cx);
        }
    }

    fn activate(&self, window: &mut Window, cx: &mut App) {
        if let Some(ix) = self.current(cx) {
            self.choose(ix, window, cx);
        }
    }
}

#[derive(IntoElement)]
pub struct VirtualList {
    id: ElementId,
    count: usize,
    row_height: Option<Pixels>,
    render_item: Option<RenderRow>,
    selected: Option<usize>,
    on_select: Option<Callback<usize>>,
    item_styles: Vec<RowStyle>,
    disabled: bool,
    label: Option<SharedString>,
    styling: Styling<VirtualListSnapshot, VirtualListPart>,
}

impl_primitive!(VirtualList {
    snapshot: VirtualListSnapshot,
    part: VirtualListPart
});

impl VirtualList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            count: 0,
            row_height: None,
            render_item: None,
            selected: None,
            on_select: None,
            item_styles: Vec::new(),
            disabled: false,
            label: None,
            styling: Styling::new(),
        }
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    pub fn row_height(mut self, height: Pixels) -> Self {
        self.row_height = Some(height);
        self
    }

    pub fn render_item(
        mut self,
        f: impl Fn(usize, &VirtualItemSnapshot, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(f));
        self
    }

    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_select(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    pub fn style_item(
        mut self,
        f: impl Fn(Stateful<Div>, &VirtualItemSnapshot, &Theme, &App) -> Stateful<Div> + 'static,
    ) -> Self {
        self.item_styles.push(Rc::new(f));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

struct Rows {
    id: ElementId,
    ctl: Ctl,
    snap: VirtualListSnapshot,
    styling: Styling<VirtualListSnapshot, VirtualListPart>,
    item_styles: Vec<RowStyle>,
    render_item: Option<RenderRow>,
}

fn row(rows: &Rows, ix: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let snap = VirtualItemSnapshot {
        index: ix,
        active: rows.snap.active == Some(ix),
        selected: rows.snap.selected == Some(ix),
        focused: rows.snap.focused,
        disabled: rows.snap.disabled,
    };
    let base = in_set(
        node(
            part_item_id(&rows.id, "row", SharedString::from(ix.to_string())),
            Role::ListBoxOption,
        )
        .aria_selected(snap.selected)
        .when(snap.active, |el| el.aria_active_descendant()),
        ix,
        rows.snap.count,
    )
    .flex_none()
    .when_some(rows.ctl.row_height, |el, height| el.h(height));
    let mut el = rows.styling.part(
        VirtualListPart::Item,
        base,
        &rows.snap,
        |el, _, theme| themed_item(el, &snap, theme),
        window,
        cx,
    );
    if !rows.item_styles.is_empty() {
        let theme = Theme::of(window, cx);
        for style in &rows.item_styles {
            el = style(el, &snap, &theme, cx);
        }
    }
    if !snap.disabled {
        let (ctl, focus) = (rows.ctl.clone(), rows.ctl.state.read(cx).focus.clone());
        el = el.on_click(move |_, window, cx| {
            window.focus(&focus, cx);
            ctl.choose(ix, window, cx);
        });
    }
    let content = match &rows.render_item {
        Some(render) => render(ix, &snap, window, cx),
        None => div()
            .child(SharedString::from(ix.to_string()))
            .into_any_element(),
    };
    el.child(content).into_any_element()
}

fn wire(el: Stateful<Div>, ctl: &Ctl, focus: &FocusHandle) -> Stateful<Div> {
    let on = |to: Go| {
        let ctl = ctl.clone();
        move |cx: &mut App| ctl.go(to, cx)
    };
    let (up, down, first, last) = (on(Go::Prev), on(Go::Next), on(Go::First), on(Go::Last));
    let (page_up, page_down) = (on(Go::PageUp), on(Go::PageDown));
    let (enter, space) = (ctl.clone(), ctl.clone());
    el.track_focus(focus)
        .key_context(WP_LIST)
        .on_action(move |_: &MoveUp, _, cx| up(cx))
        .on_action(move |_: &MoveDown, _, cx| down(cx))
        .on_action(move |_: &MoveFirst, _, cx| first(cx))
        .on_action(move |_: &MoveLast, _, cx| last(cx))
        .on_action(move |_: &PageUp, _, cx| page_up(cx))
        .on_action(move |_: &PageDown, _, cx| page_down(cx))
        .on_action(move |_: &Activate, window, cx| enter.activate(window, cx))
        .on_action(move |_: &Space, window, cx| space.activate(window, cx))
}

impl RenderOnce for VirtualList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let (count, disabled) = (self.count, self.disabled);
        let selected = self.selected.filter(|&ix| ix < count);
        let state = keyed(&id, "list", window, cx, |_, cx| VirtualState {
            focus: cx.focus_handle().tab_stop(true),
            active: None,
            scroll: UniformListScrollHandle::new(),
        });
        let (focus, active, scroll) = state.update(cx, |s, _| {
            s.active = match count {
                0 => None,
                _ => s.active.map(|ix| ix.min(count - 1)),
            };
            if !disabled && count > 0 && s.active.is_none() && s.focus.is_focused(window) {
                s.active = Some(selected.unwrap_or(0));
            }
            (s.focus.clone(), s.active, s.scroll.clone())
        });
        let snap = VirtualListSnapshot {
            count,
            active,
            selected,
            focused: focus.is_focused(window),
            disabled,
        };
        let ctl = Ctl {
            state,
            count,
            row_height: self.row_height,
            selected,
            on_select: self.on_select,
        };
        let rows = Rc::new(Rows {
            id: id.clone(),
            ctl: ctl.clone(),
            snap: snap.clone(),
            styling: self.styling.clone(),
            item_styles: self.item_styles,
            render_item: self.render_item,
        });
        let viewport = self.styling.part(
            VirtualListPart::Viewport,
            div().id(part_id(&id, "viewport")),
            &snap,
            themed_viewport,
            window,
            cx,
        );
        let viewport = viewport.child(
            uniform_list(part_id(&id, "rows"), count, move |range, window, cx| {
                range
                    .map(|ix| row(&rows, ix, window, cx))
                    .collect::<Vec<_>>()
            })
            .track_scroll(&scroll)
            .size_full(),
        );
        let root = node(id, Role::ListBox)
            .when_some(self.label, |el, label| el.aria_label(label))
            .when(!disabled, |el| wire(el, &ctl, &focus))
            .child(viewport);
        self.styling.root(root, &snap, themed_root, window, cx)
    }
}

fn themed_root(el: Stateful<Div>, snap: &VirtualListSnapshot, theme: &Theme) -> Stateful<Div> {
    focus_ring(el, theme)
        .flex()
        .flex_col()
        .overflow_hidden()
        .p(theme.space.xxs)
        .rounded(theme.radius.md)
        .border_1()
        .border_color(theme.color.border)
        .bg(theme.color.surface)
        .text_size(theme.text.ui)
        .text_color(theme.color.text)
        .when(snap.disabled, |el| el.opacity(0.6))
}

fn themed_viewport(el: Stateful<Div>, _: &VirtualListSnapshot, _: &Theme) -> Stateful<Div> {
    el.flex().flex_col().flex_1().min_h_0().size_full()
}

fn themed_item(el: Stateful<Div>, snap: &VirtualItemSnapshot, theme: &Theme) -> Stateful<Div> {
    el.flex()
        .items_center()
        .px(theme.space.md)
        .rounded(theme.radius.sm)
        .when(!snap.disabled, |el| el.cursor_pointer())
        .when(snap.selected, |el| el.bg(theme.color.accent_soft))
        .when(snap.active && snap.focused, |el| el.bg(theme.color.hover))
        .when(snap.active && snap.focused && snap.selected, |el| {
            el.bg(theme.color.selection)
        })
        .when(snap.disabled, |el| el.text_color(theme.color.text_disabled))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::foundation::probe;
    use crate::foundation::styling::Primitive;
    use crate::navigation::support::testing::tab;
    use crate::test_support::{harness, keys, mark, press, shown};

    struct Rig {
        selected: Rc<Cell<Option<usize>>>,
        log: Rc<RefCell<Vec<usize>>>,
        seen: Rc<Cell<Option<usize>>>,
        shown_selected: Rc<Cell<Option<usize>>>,
    }

    fn rig(
        cx: &mut TestAppContext,
        count: usize,
        start: Option<usize>,
        apply: bool,
        disabled: bool,
    ) -> (Rig, &mut VisualTestContext) {
        let rig = Rig {
            selected: Rc::new(Cell::new(start)),
            log: Rc::default(),
            seen: Rc::default(),
            shown_selected: Rc::default(),
        };
        let (selected, log, seen, shown_selected) = (
            rig.selected.clone(),
            rig.log.clone(),
            rig.seen.clone(),
            rig.shown_selected.clone(),
        );
        let cx = harness(cx, move |_, _| {
            let (picked, log, seen, shown_selected) = (
                selected.clone(),
                log.clone(),
                seen.clone(),
                shown_selected.clone(),
            );
            VirtualList::new("list")
                .aria_label("Rows")
                .count(count)
                .row_height(px(20.))
                .selected(selected.get())
                .disabled(disabled)
                .on_select(move |ix, window, _| {
                    log.borrow_mut().push(*ix);
                    if apply {
                        picked.set(Some(*ix));
                        window.refresh();
                    }
                })
                .render_item(|ix, _, _, _| div().child(format!("Row {ix}")).into_any_element())
                .style_root(move |el, snap, _, _| {
                    seen.set(snap.active);
                    shown_selected.set(snap.selected);
                    el
                })
                .w(px(200.))
                .h(px(120.))
        });
        (rig, cx)
    }

    #[gpui::test]
    fn arrows_pages_and_ends_move_the_active_row_and_enter_or_space_select(
        cx: &mut TestAppContext,
    ) {
        let (rig, cx) = rig(cx, 100, Some(3), true, false);
        tab(cx);
        assert_eq!(rig.seen.get(), Some(3), "focus lands on the selected row");
        keys(cx, "down down");
        assert_eq!(rig.seen.get(), Some(5));
        keys(cx, "enter");
        assert_eq!(rig.selected.get(), Some(5));
        keys(cx, "up space");
        assert_eq!(rig.selected.get(), Some(4));
        keys(cx, "home up");
        assert_eq!(rig.seen.get(), Some(0), "arrows stop at the ends");
        keys(cx, "pagedown");
        let page = rig.seen.get().unwrap();
        assert!((3..=6).contains(&page), "a page moved {page} rows");
        keys(cx, "pagedown pageup");
        assert_eq!(rig.seen.get(), Some(page));
        keys(cx, "end down");
        assert_eq!(rig.seen.get(), Some(99));
        assert!(shown("list-row-99"), "the last row scrolled into view");
        assert!(!shown("list-row-0"));
        keys(cx, "enter");
        assert_eq!(*rig.log.borrow(), [5, 4, 99]);
    }

    #[gpui::test]
    fn a_click_selects_its_row_and_focuses_the_list(cx: &mut TestAppContext) {
        let (rig, cx) = rig(cx, 20, None, true, false);
        press(cx, "list-row-2");
        assert_eq!(rig.selected.get(), Some(2));
        assert_eq!(rig.seen.get(), Some(2));
        keys(cx, "down enter");
        assert_eq!(rig.selected.get(), Some(3));
    }

    #[gpui::test]
    fn the_host_owns_the_selection(cx: &mut TestAppContext) {
        let (rig, cx) = rig(cx, 20, Some(1), false, false);
        press(cx, "list-row-3");
        assert_eq!(*rig.log.borrow(), [3]);
        assert_eq!(rig.shown_selected.get(), Some(1));
        assert_eq!(rig.selected.get(), Some(1));
    }

    #[gpui::test]
    fn a_disabled_list_ignores_input_and_exposes_listbox_roles(cx: &mut TestAppContext) {
        let (rig, cx) = rig(cx, 20, Some(1), true, true);
        tab(cx);
        keys(cx, "down enter");
        press(cx, "list-row-3");
        assert!(rig.log.borrow().is_empty());
        assert_eq!(rig.seen.get(), None);
        assert_eq!(mark("list").label, "ListBox");
        assert_eq!(mark("list-row-0").label, "ListBoxOption");
    }

    #[gpui::test]
    fn an_empty_list_draws_no_rows_and_ignores_keys(cx: &mut TestAppContext) {
        let (rig, cx) = rig(cx, 0, Some(4), true, false);
        tab(cx);
        keys(cx, "down end pagedown enter space");
        assert!(rig.log.borrow().is_empty());
        assert_eq!(rig.seen.get(), None);
        assert!(probe::find("list-row-0").is_none());
        assert_eq!(rig.shown_selected.get(), None);
    }
}
