use std::ops::Range;
use std::rc::Rc;

use gpui::{
    Div, ElementId, FontWeight, HighlightStyle, Hsla, InteractiveElement, KeyDownEvent,
    MouseButton, ParentElement, SharedString, Stateful, Styled, StyledText, div,
};

use crate::collections::filter::{Filter, Hit};
use crate::foundation::collection::{Collection, ItemMeta, Key};
use crate::foundation::probe;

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
        self.0.index_of(key)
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

pub fn selectable(items: &dyn Collection, key: &Key) -> bool {
    (items.index_of(key)).is_some_and(|ix| items.meta(ix).navigable())
}

pub fn ordered(items: &dyn Collection, keys: &[Key]) -> Vec<Key> {
    let mut placed: Vec<(usize, Key)> = (keys.iter().enumerate())
        .map(|(at, key)| (items.index_of(key).unwrap_or(items.len() + at), key.clone()))
        .collect();
    placed.sort_by_key(|(at, _)| *at);
    placed.dedup_by(|a, b| a.1 == b.1);
    placed.into_iter().map(|(_, key)| key).collect()
}

pub fn same_keys(a: &[Key], b: &[Key]) -> bool {
    a.len() == b.len() && a.iter().all(|key| b.contains(key))
}

#[derive(Clone, Debug, Default)]
pub struct KeySelection {
    anchor: Option<(Key, Vec<Key>)>,
}

impl KeySelection {
    pub fn toggle(&mut self, selected: &[Key], key: &Key, items: &dyn Collection) -> Vec<Key> {
        if !selectable(items, key) {
            return selected.to_vec();
        }
        let next: Vec<Key> = match selected.contains(key) {
            true => (selected.iter())
                .filter(|each| *each != key)
                .cloned()
                .collect(),
            false => ordered(items, &[selected, std::slice::from_ref(key)].concat()),
        };
        self.anchor = Some((key.clone(), next.clone()));
        next
    }

    pub fn replace(&mut self, selected: &[Key], key: &Key, items: &dyn Collection) -> Vec<Key> {
        if !selectable(items, key) {
            return selected.to_vec();
        }
        self.anchor = Some((key.clone(), vec![key.clone()]));
        vec![key.clone()]
    }

    pub fn extend(
        &mut self,
        selected: &[Key],
        to: &Key,
        from: Option<&Key>,
        additive: bool,
        items: &dyn Collection,
    ) -> Vec<Key> {
        let stale = (self.anchor.as_ref()).is_none_or(|(key, _)| items.index_of(key).is_none());
        if stale {
            self.anchor = Some((from.unwrap_or(to).clone(), selected.to_vec()));
        }
        let Some((anchor, base)) = self.anchor.as_ref() else {
            return selected.to_vec();
        };
        let (Some(start), Some(end)) = (items.index_of(anchor), items.index_of(to)) else {
            return selected.to_vec();
        };
        let range = (start.min(end)..=start.max(end))
            .map(|ix| items.meta(ix))
            .filter(|item| item.navigable())
            .map(|item| item.key.clone());
        let base = if additive { base.clone() } else { Vec::new() };
        ordered(items, &base.into_iter().chain(range).collect::<Vec<_>>())
    }

    pub fn toggle_all(&mut self, selected: &[Key], items: &dyn Collection) -> Vec<Key> {
        let all: Vec<Key> = (0..items.len())
            .map(|ix| items.meta(ix))
            .filter(|item| item.navigable())
            .map(|item| item.key.clone())
            .collect();
        self.anchor = None;
        match !all.is_empty() && all.iter().all(|key| selected.contains(key)) {
            true => (selected.iter())
                .filter(|key| !all.contains(key))
                .cloned()
                .collect(),
            false => ordered(items, &[selected, &all].concat()),
        }
    }

    pub fn anchor(&self) -> Option<&Key> {
        self.anchor.as_ref().map(|(key, _)| key)
    }

    pub fn reset(&mut self) {
        self.anchor = None;
    }
}
