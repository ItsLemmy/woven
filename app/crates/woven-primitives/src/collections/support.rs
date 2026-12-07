use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Div, ElementId, FontWeight, HighlightStyle, Hsla, InteractiveElement, KeyDownEvent,
    MouseButton, ParentElement, SharedString, Stateful, Styled, StyledText, Window, div,
};

use crate::collections::filter::{Filter, Hit};
use crate::foundation::collection::{Collection, ItemMeta, Key};
use crate::foundation::probe;

pub type OnKey = Rc<dyn Fn(&Key, &mut Window, &mut App)>;
pub type OnKeys = Rc<dyn Fn(&[Key], &mut Window, &mut App)>;

pub fn item_id(root: &ElementId, key: &Key) -> ElementId {
    ElementId::NamedChild(Arc::new(root.clone()), key.clone())
}

pub fn part(id: ElementId, label: &'static str) -> Stateful<Div> {
    div()
        .relative()
        .children(probe::track_id(&id, label))
        .id(id)
}

pub fn typed(event: &KeyDownEvent) -> Option<&str> {
    let held = &event.keystroke.modifiers;
    if held.control || held.alt || held.platform || held.function {
        return None;
    }
    (event.keystroke.key_char.as_deref())
        .filter(|text| !text.trim().is_empty() && !text.chars().any(char::is_control))
}

pub fn keep_focus<E: InteractiveElement>(el: E) -> E {
    el.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

pub fn highlighted(text: SharedString, ranges: &[Range<usize>], color: Hsla) -> StyledText {
    let style = HighlightStyle {
        color: Some(color),
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    StyledText::new(text).with_highlights(ranges.iter().map(|range| (range.clone(), style)))
}

pub struct Slice<'a>(pub &'a [ItemMeta]);

impl Collection for Slice<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn meta(&self, ix: usize) -> &ItemMeta {
        &self.0[ix]
    }

    fn index_of(&self, key: &Key) -> Option<usize> {
        self.0.iter().position(|item| &item.key == key)
    }
}

pub struct Subset<'a> {
    pub items: &'a [ItemMeta],
    pub rows: &'a [usize],
}

impl Collection for Subset<'_> {
    fn len(&self) -> usize {
        self.rows.len()
    }

    fn meta(&self, ix: usize) -> &ItemMeta {
        &self.items[self.rows[ix]]
    }

    fn index_of(&self, key: &Key) -> Option<usize> {
        (self.rows.iter()).position(|&row| &self.items[row].key == key)
    }
}

pub fn first_open(items: &dyn Collection) -> Option<usize> {
    (0..items.len()).find(|&ix| items.meta(ix).navigable())
}

pub fn last_open(items: &dyn Collection) -> Option<usize> {
    (0..items.len())
        .rev()
        .find(|&ix| items.meta(ix).navigable())
}

#[derive(Clone, Default)]
pub struct SetIndex {
    items: Option<Rc<[ItemMeta]>>,
    positions: Rc<[usize]>,
    size: usize,
}

impl SetIndex {
    pub fn sync(&mut self, items: &Rc<[ItemMeta]>) {
        if (self.items.as_ref()).is_some_and(|seen| Rc::ptr_eq(seen, items)) {
            return;
        }
        let mut size = 0;
        self.positions = (items.iter())
            .map(|item| {
                let at = size;
                if item.kind == crate::foundation::collection::ItemKind::Item {
                    size += 1;
                }
                at
            })
            .collect();
        self.size = size;
        self.items = Some(items.clone());
    }

    pub fn position(&self, ix: usize) -> usize {
        self.positions.get(ix).copied().unwrap_or(ix)
    }

    pub fn size(&self) -> usize {
        self.size
    }
}

#[derive(Clone, Default)]
pub struct RankCache {
    query: SharedString,
    items: Option<Rc<[ItemMeta]>>,
    filter: Option<Filter>,
    hits: Rc<[Hit]>,
    rows: Rc<[usize]>,
}

impl RankCache {
    pub fn sync(&mut self, query: &SharedString, items: &Rc<[ItemMeta]>, filter: &Filter) {
        let fresh = &self.query == query
            && (self.items.as_ref()).is_some_and(|seen| Rc::ptr_eq(seen, items))
            && (self.filter.as_ref()).is_some_and(|seen| seen.same(filter));
        if fresh {
            return;
        }
        let hits: Rc<[Hit]> = filter.rank(query, items).into();
        self.rows = hits.iter().map(|hit| hit.index).collect();
        self.hits = hits;
        self.query = query.clone();
        self.items = Some(items.clone());
        self.filter = Some(filter.clone());
    }

    pub fn hits(&self) -> &Rc<[Hit]> {
        &self.hits
    }

    pub fn rows(&self) -> &Rc<[usize]> {
        &self.rows
    }
}
