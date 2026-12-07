use std::collections::BTreeSet;

use crate::foundation::collection::{Collection, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    None,
    Single,
    Multiple,
}

#[derive(Clone, Debug)]
pub struct SelectionModel {
    mode: SelectionMode,
    selected: BTreeSet<Key>,
    anchor: Option<Key>,
    base: Option<BTreeSet<Key>>,
}

fn position(key: &Key, items: &dyn Collection) -> Option<usize> {
    items.index_of(key).filter(|&ix| items.meta(ix).navigable())
}

impl SelectionModel {
    pub fn new(mode: SelectionMode) -> Self {
        Self {
            mode,
            selected: BTreeSet::new(),
            anchor: None,
            base: None,
        }
    }

    pub fn mode(&self) -> SelectionMode {
        self.mode
    }

    pub fn press(&mut self, key: &Key, toggle: bool, range: bool, items: &dyn Collection) -> bool {
        let Some(to) = position(key, items) else {
            return false;
        };
        let before = self.selected.clone();
        let base = self.base.take();
        match self.mode {
            SelectionMode::None => return false,
            SelectionMode::Single if toggle && self.selected.contains(key) => {
                self.selected.clear();
                self.anchor = Some(key.clone());
            }
            SelectionMode::Single => self.only(key),
            SelectionMode::Multiple => match (range, self.anchor_at(items)) {
                (true, Some(from)) => {
                    let base = match toggle {
                        true => base.unwrap_or_else(|| self.selected.clone()),
                        false => BTreeSet::new(),
                    };
                    self.selected = base.clone();
                    self.selected.extend(span(from, to, items));
                    self.base = Some(base);
                }
                _ if toggle => {
                    if !self.selected.remove(key) {
                        self.selected.insert(key.clone());
                    }
                    self.anchor = Some(key.clone());
                }
                _ => self.only(key),
            },
        }
        self.selected != before
    }

    pub fn extend_to(&mut self, key: &Key, items: &dyn Collection) -> bool {
        match self.mode {
            SelectionMode::Multiple if self.anchor_at(items).is_none() => {
                self.press(key, false, false, items)
            }
            SelectionMode::Multiple => self.press(key, true, true, items),
            SelectionMode::Single => self.press(key, false, false, items),
            SelectionMode::None => false,
        }
    }

    pub fn select_all(&mut self, items: &dyn Collection) -> bool {
        if self.mode != SelectionMode::Multiple || items.is_empty() {
            return false;
        }
        let all: BTreeSet<Key> = (0..items.len())
            .map(|ix| items.meta(ix))
            .filter(|item| item.navigable())
            .map(|item| item.key.clone())
            .collect();
        let changed = all != self.selected;
        self.selected = all;
        self.base = None;
        changed
    }

    pub fn toggle_select_all(&mut self, items: &dyn Collection) -> bool {
        if self.mode != SelectionMode::Multiple || items.is_empty() {
            return false;
        }
        let all = (0..items.len())
            .map(|ix| items.meta(ix))
            .filter(|item| item.navigable())
            .all(|item| self.selected.contains(&item.key));
        match all {
            true => self.clear(),
            false => self.select_all(items),
        }
    }

    pub fn clear(&mut self) -> bool {
        let changed = !self.selected.is_empty();
        self.selected.clear();
        self.anchor = None;
        self.base = None;
        changed
    }

    pub fn is_selected(&self, key: &Key) -> bool {
        self.selected.contains(key)
    }

    pub fn selected(&self) -> impl Iterator<Item = &Key> {
        self.selected.iter()
    }

    pub fn anchor(&self) -> Option<&Key> {
        self.anchor.as_ref()
    }

    pub fn set(&mut self, keys: impl IntoIterator<Item = Key>) {
        self.selected = keys.into_iter().collect();
        self.base = None;
    }

    fn only(&mut self, key: &Key) {
        self.selected = BTreeSet::from([key.clone()]);
        self.anchor = Some(key.clone());
    }

    fn anchor_at(&self, items: &dyn Collection) -> Option<usize> {
        self.anchor
            .as_ref()
            .and_then(|anchor| items.index_of(anchor))
    }
}

fn span(from: usize, to: usize, items: &dyn Collection) -> impl Iterator<Item = Key> + '_ {
    (from.min(to)..=from.max(to))
        .map(|ix| items.meta(ix))
        .filter(|item| item.navigable())
        .map(|item| item.key.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::collection::{ItemKind, ItemMeta};

    fn items() -> Vec<ItemMeta> {
        vec![
            ItemMeta::new("a", "A"),
            ItemMeta::new("b", "B"),
            ItemMeta::new("c", "C").disabled(true),
            ItemMeta::new("d", "D"),
            ItemMeta::new("-", "").kind(ItemKind::Separator),
            ItemMeta::new("e", "E"),
        ]
    }

    fn key(text: &'static str) -> Key {
        Key::from(text)
    }

    fn chosen(model: &SelectionModel) -> Vec<&str> {
        model.selected().map(|key| key.as_ref()).collect()
    }

    #[test]
    fn a_none_selection_never_selects() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::None);
        assert!(!model.press(&key("a"), false, false, &items));
        assert!(!model.press(&key("a"), true, true, &items));
        assert!(!model.extend_to(&key("b"), &items));
        assert!(!model.select_all(&items));
        assert!(chosen(&model).is_empty());
    }

    #[test]
    fn a_single_selection_holds_one_key_at_a_time() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Single);
        assert!(model.press(&key("a"), false, false, &items));
        assert!(model.press(&key("b"), false, false, &items));
        assert_eq!(chosen(&model), ["b"]);
        assert!(
            !model.press(&key("b"), false, false, &items),
            "pressing it again changed it"
        );
        assert!(
            model.press(&key("d"), false, true, &items),
            "a range press still picks one"
        );
        assert_eq!(chosen(&model), ["d"]);
        assert!(!model.select_all(&items));
    }

    #[test]
    fn a_toggle_press_clears_a_single_selection() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Single);
        model.press(&key("a"), false, false, &items);
        assert!(model.press(&key("a"), true, false, &items));
        assert!(chosen(&model).is_empty());
        assert!(model.press(&key("b"), true, false, &items));
        assert_eq!(chosen(&model), ["b"]);
    }

    #[test]
    fn a_plain_press_in_a_multiple_selection_replaces_it_and_moves_the_anchor() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("a"), true, false, &items);
        model.press(&key("b"), true, false, &items);
        assert!(model.press(&key("d"), false, false, &items));
        assert_eq!(chosen(&model), ["d"]);
        assert_eq!(model.anchor(), Some(&key("d")));
    }

    #[test]
    fn a_toggle_press_adds_or_removes_one_key() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("a"), false, false, &items);
        assert!(model.press(&key("d"), true, false, &items));
        assert_eq!(chosen(&model), ["a", "d"]);
        assert!(model.press(&key("a"), true, false, &items));
        assert_eq!(chosen(&model), ["d"]);
        assert_eq!(model.anchor(), Some(&key("a")), "a toggle moves the anchor");
    }

    #[test]
    fn a_range_press_selects_from_the_anchor_skipping_disabled_items() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("a"), false, false, &items);
        assert!(model.press(&key("e"), false, true, &items));
        assert_eq!(chosen(&model), ["a", "b", "d", "e"]);
        assert_eq!(model.anchor(), Some(&key("a")), "a range keeps its anchor");
        assert!(model.press(&key("b"), false, true, &items));
        assert_eq!(
            chosen(&model),
            ["a", "b"],
            "a shorter range shrinks the selection"
        );
    }

    #[test]
    fn a_range_runs_backwards_from_the_anchor_too() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("e"), false, false, &items);
        model.press(&key("b"), false, true, &items);
        assert_eq!(chosen(&model), ["b", "d", "e"]);
    }

    #[test]
    fn a_toggle_range_press_adds_the_range_to_what_is_selected() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("e"), false, false, &items);
        model.press(&key("a"), true, false, &items);
        assert!(model.press(&key("b"), true, true, &items));
        assert_eq!(chosen(&model), ["a", "b", "e"]);
    }

    #[test]
    fn a_range_press_without_an_anchor_acts_like_a_plain_press() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        assert!(model.press(&key("d"), false, true, &items));
        assert_eq!(chosen(&model), ["d"]);
        assert_eq!(model.anchor(), Some(&key("d")));
    }

    #[test]
    fn disabled_missing_and_separator_keys_are_never_selected() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        assert!(!model.press(&key("c"), false, false, &items));
        assert!(!model.press(&key("-"), false, false, &items));
        assert!(!model.press(&key("z"), false, false, &items));
        assert!(!model.extend_to(&key("c"), &items));
        assert!(chosen(&model).is_empty());
        assert_eq!(model.anchor(), None);
    }

    #[test]
    fn extending_grows_the_range_from_the_anchor() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        assert!(model.extend_to(&key("b"), &items));
        assert_eq!(chosen(&model), ["b"]);
        assert!(model.extend_to(&key("d"), &items));
        assert_eq!(chosen(&model), ["b", "d"]);
        assert!(model.extend_to(&key("a"), &items));
        assert_eq!(chosen(&model), ["a", "b"]);
        assert!(!model.extend_to(&key("a"), &items));
    }

    #[test]
    fn extending_a_single_selection_moves_it() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Single);
        model.press(&key("a"), false, false, &items);
        assert!(model.extend_to(&key("d"), &items));
        assert_eq!(chosen(&model), ["d"]);
    }

    #[test]
    fn select_all_takes_every_enabled_item_once() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        assert!(model.select_all(&items));
        assert_eq!(chosen(&model), ["a", "b", "d", "e"]);
        assert!(!model.select_all(&items), "selecting all twice changed it");
        assert!(!model.select_all(&Vec::<ItemMeta>::new()));
    }

    #[test]
    fn clearing_drops_the_selection_and_the_anchor() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("a"), false, false, &items);
        assert!(model.is_selected(&key("a")));
        assert!(model.clear());
        assert!(!model.is_selected(&key("a")));
        assert_eq!(model.anchor(), None);
        assert!(!model.clear());
    }

    #[test]
    fn a_stale_anchor_falls_back_to_a_plain_press() {
        let mut items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("a"), false, false, &items);
        items.remove(0);
        assert!(model.press(&key("d"), false, true, &items));
        assert_eq!(chosen(&model), ["d"]);
    }

    #[test]
    fn a_second_range_press_replaces_the_first_range_and_keeps_what_was_selected_before_it() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("e"), true, false, &items);
        model.press(&key("a"), true, false, &items);
        assert!(model.press(&key("d"), true, true, &items));
        assert_eq!(chosen(&model), ["a", "b", "d", "e"]);
        assert!(model.press(&key("b"), true, true, &items));
        assert_eq!(chosen(&model), ["a", "b", "e"]);
    }

    #[test]
    fn extending_back_over_a_range_keeps_what_was_selected_before_it() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("e"), true, false, &items);
        model.press(&key("a"), true, false, &items);
        assert!(model.extend_to(&key("d"), &items));
        assert_eq!(chosen(&model), ["a", "b", "d", "e"]);
        assert!(model.extend_to(&key("b"), &items));
        assert_eq!(chosen(&model), ["a", "b", "e"]);
    }

    #[test]
    fn a_plain_press_after_a_range_starts_a_fresh_base() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("a"), true, false, &items);
        model.press(&key("d"), true, true, &items);
        model.press(&key("e"), false, false, &items);
        assert!(model.press(&key("d"), true, true, &items));
        assert_eq!(chosen(&model), ["d", "e"]);
    }

    #[test]
    fn toggling_select_all_selects_every_enabled_item_then_clears_them() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.press(&key("a"), false, false, &items);
        assert!(model.toggle_select_all(&items));
        assert_eq!(chosen(&model), ["a", "b", "d", "e"]);
        assert!(model.toggle_select_all(&items));
        assert!(chosen(&model).is_empty());
        assert!(!model.toggle_select_all(&Vec::<ItemMeta>::new()));
    }

    #[test]
    fn toggling_select_all_does_nothing_outside_a_multiple_selection() {
        let items = items();
        let mut model = SelectionModel::new(SelectionMode::Single);
        model.press(&key("a"), false, false, &items);
        assert!(!model.toggle_select_all(&items));
        assert_eq!(chosen(&model), ["a"]);
    }

    #[test]
    fn setting_keys_replaces_the_selection() {
        let mut model = SelectionModel::new(SelectionMode::Multiple);
        model.set([key("b"), key("a"), key("b")]);
        assert_eq!(chosen(&model), ["a", "b"]);
        assert_eq!(model.mode(), SelectionMode::Multiple);
    }
}
