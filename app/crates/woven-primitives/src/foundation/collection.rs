use gpui::{Axis, SharedString};

pub type Key = SharedString;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Item,
    Group,
    Separator,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemMeta {
    pub key: Key,
    pub text: SharedString,
    pub disabled: bool,
    pub level: u16,
    pub kind: ItemKind,
}

impl ItemMeta {
    pub fn new(key: impl Into<Key>, text: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            disabled: false,
            level: 0,
            kind: ItemKind::Item,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn level(mut self, level: u16) -> Self {
        self.level = level;
        self
    }

    pub fn kind(mut self, kind: ItemKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn navigable(&self) -> bool {
        self.kind == ItemKind::Item && !self.disabled
    }
}

pub trait Collection {
    fn len(&self) -> usize;
    fn meta(&self, ix: usize) -> &ItemMeta;
    fn index_of(&self, key: &Key) -> Option<usize>;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Collection for [ItemMeta] {
    fn len(&self) -> usize {
        <[ItemMeta]>::len(self)
    }

    fn meta(&self, ix: usize) -> &ItemMeta {
        &self[ix]
    }

    fn index_of(&self, key: &Key) -> Option<usize> {
        self.iter().position(|item| &item.key == key)
    }
}

impl Collection for Vec<ItemMeta> {
    fn len(&self) -> usize {
        Vec::len(self)
    }

    fn meta(&self, ix: usize) -> &ItemMeta {
        &self[ix]
    }

    fn index_of(&self, key: &Key) -> Option<usize> {
        self.as_slice().index_of(key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavKey {
    Prev,
    Next,
    Left,
    Right,
    First,
    Last,
    PageUp,
    PageDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavLayout {
    Linear(Axis),
    Grid { columns: usize },
    Tree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    Stop,
    Wrap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeMove {
    Focus(usize),
    Expand(usize),
    Collapse(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollectionNav {
    pub layout: NavLayout,
    pub ends: Ends,
    pub rtl: bool,
    pub page: usize,
}

impl Default for CollectionNav {
    fn default() -> Self {
        Self {
            layout: NavLayout::Linear(Axis::Vertical),
            ends: Ends::Stop,
            rtl: false,
            page: 10,
        }
    }
}

impl CollectionNav {
    pub const fn linear(axis: Axis, ends: Ends) -> Self {
        Self {
            layout: NavLayout::Linear(axis),
            ends,
            rtl: false,
            page: 10,
        }
    }

    pub const fn grid(columns: usize, ends: Ends) -> Self {
        Self {
            layout: NavLayout::Grid { columns },
            ..Self::linear(Axis::Vertical, ends)
        }
    }

    pub const fn tree() -> Self {
        Self {
            layout: NavLayout::Tree,
            ..Self::linear(Axis::Vertical, Ends::Stop)
        }
    }

    pub const fn rtl(self, rtl: bool) -> Self {
        Self { rtl, ..self }
    }

    pub const fn page(self, page: usize) -> Self {
        Self { page, ..self }
    }

    fn horizontal(&self, key: NavKey) -> Option<bool> {
        match (key, self.rtl) {
            (NavKey::Right, false) | (NavKey::Left, true) => Some(true),
            (NavKey::Left, false) | (NavKey::Right, true) => Some(false),
            _ => None,
        }
    }

    fn vertical(key: NavKey) -> Option<bool> {
        match key {
            NavKey::Next => Some(true),
            NavKey::Prev => Some(false),
            _ => None,
        }
    }

    pub fn step(&self, key: NavKey, at: Option<usize>, items: &dyn Collection) -> Option<usize> {
        let len = items.len();
        let at = at.filter(|&at| at < len);
        let open = |ix: usize| items.meta(ix).navigable();
        let first = || (0..len).find(|&ix| open(ix));
        let last = || (0..len).rev().find(|&ix| open(ix));
        let (forward, stride) = match (key, self.layout) {
            (NavKey::First, _) => return first(),
            (NavKey::Last, _) => return last(),
            (NavKey::PageUp | NavKey::PageDown, _) => {
                return self.page_step(
                    key == NavKey::PageDown,
                    at,
                    &(0..len).collect::<Vec<_>>(),
                    &open,
                );
            }
            (_, NavLayout::Linear(Axis::Vertical) | NavLayout::Tree) => (Self::vertical(key)?, 1),
            (_, NavLayout::Linear(Axis::Horizontal)) => (self.horizontal(key)?, 1),
            (_, NavLayout::Grid { columns }) => match self.horizontal(key) {
                Some(forward) => (forward, 1),
                None => (Self::vertical(key)?, columns.max(1)),
            },
        };
        let Some(from) = at else {
            return if forward { first() } else { last() };
        };
        self.seek(from, forward, stride, len, &open).or(Some(from))
    }

    fn seek(
        &self,
        from: usize,
        forward: bool,
        stride: usize,
        len: usize,
        open: &dyn Fn(usize) -> bool,
    ) -> Option<usize> {
        let mut ix = from;
        for _ in 0..=len {
            let next = match forward {
                true => ix.checked_add(stride).filter(|&next| next < len),
                false => ix.checked_sub(stride),
            };
            ix = match (next, self.ends) {
                (Some(next), _) => next,
                (None, Ends::Stop) => return None,
                (None, Ends::Wrap) if stride == 1 => {
                    if forward {
                        0
                    } else {
                        len - 1
                    }
                }
                (None, Ends::Wrap) => {
                    let column = ix % stride;
                    match forward {
                        true => column,
                        false => column + (len - 1 - column) / stride * stride,
                    }
                }
            };
            if open(ix) {
                return Some(ix);
            }
        }
        None
    }

    fn page_step(
        &self,
        down: bool,
        at: Option<usize>,
        rows: &[usize],
        open: &dyn Fn(usize) -> bool,
    ) -> Option<usize> {
        let usable: Vec<usize> = rows.iter().copied().filter(|&ix| open(ix)).collect();
        let (&first, &last) = (usable.first()?, usable.last()?);
        let Some(at) = at.filter(|_| self.page > 0) else {
            return Some(if down { last } else { first });
        };
        let here = rows.iter().position(|&ix| ix >= at).unwrap_or(rows.len());
        let target = match down {
            true => rows
                .get(here.saturating_add(self.page))
                .copied()
                .unwrap_or(last),
            false => here
                .checked_sub(self.page)
                .and_then(|ix| rows.get(ix).copied())
                .unwrap_or(first),
        };
        let found = match down {
            true => (usable.iter().rev())
                .find(|&&ix| ix <= target && ix > at)
                .or_else(|| usable.iter().find(|&&ix| ix > target)),
            false => (usable.iter())
                .find(|&&ix| ix >= target && ix < at)
                .or_else(|| usable.iter().rev().find(|&&ix| ix < target)),
        };
        Some(found.copied().unwrap_or(at))
    }

    pub fn tree_step(
        &self,
        key: NavKey,
        at: Option<usize>,
        items: &dyn Collection,
        expanded: &dyn Fn(&Key) -> bool,
    ) -> Option<TreeMove> {
        let len = items.len();
        let at = at.filter(|&at| at < len);
        let rows = visible_rows(items, expanded);
        let open = |ix: usize| items.meta(ix).navigable();
        let usable: Vec<usize> = rows.iter().copied().filter(|&ix| open(ix)).collect();
        let first = usable.first().copied();
        let last = usable.last().copied();
        if let Some(inward) = self.horizontal(key) {
            let at = at?;
            let level = items.meta(at).level;
            let parent = has_children(items, at);
            let open_now = parent && expanded(&items.meta(at).key);
            return match (inward, parent, open_now) {
                (true, true, false) => Some(TreeMove::Expand(at)),
                (true, true, true) => (at + 1..len)
                    .take_while(|&ix| items.meta(ix).level > level)
                    .find(|ix| usable.binary_search(ix).is_ok())
                    .map(TreeMove::Focus),
                (true, false, _) => None,
                (false, true, true) => Some(TreeMove::Collapse(at)),
                (false, _, _) => {
                    std::iter::successors(parent_of(items, at), |&up| parent_of(items, up))
                        .find(|&up| open(up))
                        .map(TreeMove::Focus)
                }
            };
        }
        let moved = match key {
            NavKey::First => first,
            NavKey::Last => last,
            NavKey::PageUp | NavKey::PageDown => {
                self.page_step(key == NavKey::PageDown, at, &rows, &open)
            }
            NavKey::Next | NavKey::Prev => {
                let forward = key == NavKey::Next;
                match at {
                    None if forward => first,
                    None => last,
                    Some(at) => {
                        let here = usable.iter().position(|&ix| ix >= at);
                        let current = here.filter(|&pos| usable[pos] == at);
                        let next = match (forward, current, here) {
                            (true, Some(pos), _) => {
                                pos.checked_add(1).filter(|&n| n < usable.len())
                            }
                            (true, None, here) => here,
                            (false, _, here) => here.unwrap_or(usable.len()).checked_sub(1),
                        };
                        match (next, self.ends) {
                            (Some(pos), _) => Some(usable[pos]),
                            (None, Ends::Wrap) => {
                                if forward {
                                    first
                                } else {
                                    last
                                }
                            }
                            (None, Ends::Stop) => Some(at),
                        }
                    }
                }
            }
            NavKey::Left | NavKey::Right => None,
        };
        moved.map(TreeMove::Focus)
    }
}

pub fn has_children(items: &dyn Collection, ix: usize) -> bool {
    ix + 1 < items.len() && items.meta(ix + 1).level > items.meta(ix).level
}

pub fn parent_of(items: &dyn Collection, ix: usize) -> Option<usize> {
    let level = items.meta(ix).level;
    (0..ix).rev().find(|&each| items.meta(each).level < level)
}

pub fn visible_rows(items: &dyn Collection, expanded: &dyn Fn(&Key) -> bool) -> Vec<usize> {
    let mut rows = Vec::with_capacity(items.len());
    let mut hidden_below: Option<u16> = None;
    for ix in 0..items.len() {
        let level = items.meta(ix).level;
        match hidden_below {
            Some(cut) if level > cut => continue,
            _ => hidden_below = None,
        }
        rows.push(ix);
        if has_children(items, ix) && !expanded(&items.meta(ix).key) {
            hidden_below = Some(level);
        }
    }
    rows
}

pub fn took_place<T: PartialEq + Clone>(keyed: &T, before: &[T], now: &[T]) -> Option<T> {
    if now.contains(keyed) {
        return Some(keyed.clone());
    }
    let at = before.iter().position(|row| row == keyed)?;
    let kept = |row: &&T| now.contains(row);
    let after = before[at + 1..].iter().find(kept);
    after
        .or_else(|| before[..at].iter().rev().find(kept))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(texts: &[&str]) -> Vec<ItemMeta> {
        (texts.iter())
            .map(|text| ItemMeta::new(*text, *text))
            .collect()
    }

    fn walk(
        nav: CollectionNav,
        at: Option<usize>,
        items: &dyn Collection,
        keys: &[NavKey],
    ) -> Option<usize> {
        keys.iter()
            .fold(at, |at, &key| nav.step(key, at, items).or(at))
    }

    const COLUMN: CollectionNav = CollectionNav::linear(Axis::Vertical, Ends::Stop);
    const RING: CollectionNav = CollectionNav::linear(Axis::Vertical, Ends::Wrap);
    const ROW: CollectionNav = CollectionNav::linear(Axis::Horizontal, Ends::Stop);

    #[test]
    fn slices_and_vecs_find_items_by_key() {
        let items = vec![
            ItemMeta::new("a", "Apple"),
            ItemMeta::new("b", "Banana").disabled(true),
            ItemMeta::new("-", "").kind(ItemKind::Separator),
        ];
        assert_eq!(items.index_of(&"b".into()), Some(1));
        assert_eq!(items.as_slice().index_of(&"z".into()), None);
        assert_eq!(Collection::len(&items), 3);
        assert!(items[0].navigable());
        assert!(!items[1].navigable());
        assert!(!items[2].navigable());
    }

    #[test]
    fn the_arrows_on_its_axis_step_and_the_others_pass() {
        let four = list(&["a", "b", "c", "d"]);
        assert_eq!(
            walk(COLUMN, Some(1), &four, &[NavKey::Next, NavKey::Next]),
            Some(3)
        );
        assert_eq!(walk(COLUMN, Some(3), &four, &[NavKey::Prev; 3]), Some(0));
        assert_eq!(COLUMN.step(NavKey::Left, Some(1), &four), None);
        assert_eq!(COLUMN.step(NavKey::Right, Some(1), &four), None);
        assert_eq!(
            walk(ROW, Some(0), &four, &[NavKey::Right, NavKey::Right]),
            Some(2)
        );
        assert_eq!(ROW.step(NavKey::Next, Some(0), &four), None);
        assert_eq!(ROW.step(NavKey::Prev, Some(0), &four), None);
    }

    #[test]
    fn a_first_move_starts_at_the_end_it_heads_from() {
        let four = list(&["a", "b", "c", "d"]);
        assert_eq!(COLUMN.step(NavKey::Next, None, &four), Some(0));
        assert_eq!(COLUMN.step(NavKey::Prev, None, &four), Some(3));
        assert_eq!(ROW.step(NavKey::Left, None, &four), Some(3));
    }

    #[test]
    fn a_stopping_list_stays_on_its_ends_and_takes_the_key() {
        let four = list(&["a", "b", "c", "d"]);
        assert_eq!(COLUMN.step(NavKey::Next, Some(3), &four), Some(3));
        assert_eq!(COLUMN.step(NavKey::Prev, Some(0), &four), Some(0));
    }

    #[test]
    fn a_wrapping_list_comes_round() {
        let four = list(&["a", "b", "c", "d"]);
        assert_eq!(RING.step(NavKey::Next, Some(3), &four), Some(0));
        assert_eq!(RING.step(NavKey::Prev, Some(0), &four), Some(3));
    }

    #[test]
    fn first_and_last_go_to_the_ends_that_can_take_the_keyboard() {
        let mut items = list(&["a", "b", "c", "d", "e"]);
        assert_eq!(COLUMN.step(NavKey::First, Some(2), &items), Some(0));
        assert_eq!(COLUMN.step(NavKey::Last, Some(2), &items), Some(4));
        items[0].disabled = true;
        items[4].kind = ItemKind::Separator;
        assert_eq!(COLUMN.step(NavKey::First, None, &items), Some(1));
        assert_eq!(COLUMN.step(NavKey::Last, None, &items), Some(3));
    }

    #[test]
    fn disabled_items_and_separators_are_skipped() {
        let mut items = list(&["a", "b", "c", "d", "e"]);
        items[1].disabled = true;
        items[2].kind = ItemKind::Separator;
        assert_eq!(COLUMN.step(NavKey::Next, Some(0), &items), Some(3));
        assert_eq!(COLUMN.step(NavKey::Prev, Some(3), &items), Some(0));
        items[4].disabled = true;
        assert_eq!(COLUMN.step(NavKey::Next, Some(3), &items), Some(3));
        assert_eq!(RING.step(NavKey::Next, Some(3), &items), Some(0));
    }

    #[test]
    fn nothing_navigable_lands_nowhere() {
        let items: Vec<ItemMeta> = list(&["a", "b"])
            .into_iter()
            .map(|item| item.disabled(true))
            .collect();
        for key in [
            NavKey::Next,
            NavKey::Prev,
            NavKey::First,
            NavKey::Last,
            NavKey::PageDown,
        ] {
            assert_eq!(COLUMN.step(key, None, &items), None, "{key:?}");
        }
        assert_eq!(RING.step(NavKey::Next, Some(0), &items), Some(0));
        assert_eq!(
            COLUMN.step(NavKey::Next, None, &Vec::<ItemMeta>::new()),
            None
        );
    }

    #[test]
    fn right_to_left_flips_the_horizontal_arrows() {
        let four = list(&["a", "b", "c", "d"]);
        let rtl = ROW.rtl(true);
        assert_eq!(rtl.step(NavKey::Left, Some(1), &four), Some(2));
        assert_eq!(rtl.step(NavKey::Right, Some(1), &four), Some(0));
        assert_eq!(rtl.step(NavKey::Right, None, &four), Some(3));
        assert_eq!(COLUMN.rtl(true).step(NavKey::Next, Some(1), &four), Some(2));
    }

    #[test]
    fn page_keys_jump_a_page_and_stop_at_the_ends() {
        let items = list(&["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]);
        let paged = COLUMN.page(3);
        assert_eq!(paged.step(NavKey::PageDown, Some(1), &items), Some(4));
        assert_eq!(paged.step(NavKey::PageDown, Some(8), &items), Some(9));
        assert_eq!(paged.step(NavKey::PageUp, Some(5), &items), Some(2));
        assert_eq!(paged.step(NavKey::PageUp, Some(1), &items), Some(0));
        assert_eq!(paged.step(NavKey::PageDown, None, &items), Some(9));
        assert_eq!(paged.step(NavKey::PageUp, None, &items), Some(0));
        assert_eq!(
            RING.page(3).step(NavKey::PageDown, Some(9), &items),
            Some(9),
            "pages never wrap"
        );
    }

    #[test]
    fn page_keys_land_on_the_nearest_enabled_item_short_of_the_page() {
        let mut items = list(&["0", "1", "2", "3", "4", "5", "6"]);
        items[4].disabled = true;
        items[2].disabled = true;
        let paged = COLUMN.page(3);
        assert_eq!(paged.step(NavKey::PageDown, Some(1), &items), Some(3));
        assert_eq!(paged.step(NavKey::PageUp, Some(5), &items), Some(3));
    }

    #[test]
    fn a_zero_page_jumps_to_the_ends_like_home_and_end() {
        let items = list(&["0", "1", "2", "3", "4"]);
        let ends = COLUMN.page(0);
        assert_eq!(ends.step(NavKey::PageDown, Some(2), &items), Some(4));
        assert_eq!(ends.step(NavKey::PageUp, Some(2), &items), Some(0));
    }

    #[test]
    fn a_grid_moves_by_one_across_and_by_a_row_down() {
        let items = list(&["0", "1", "2", "3", "4", "5", "6"]);
        let grid = CollectionNav::grid(3, Ends::Stop);
        assert_eq!(grid.step(NavKey::Right, Some(1), &items), Some(2));
        assert_eq!(grid.step(NavKey::Left, Some(1), &items), Some(0));
        assert_eq!(grid.step(NavKey::Next, Some(1), &items), Some(4));
        assert_eq!(grid.step(NavKey::Prev, Some(4), &items), Some(1));
        assert_eq!(
            grid.step(NavKey::Next, Some(4), &items),
            Some(4),
            "no item below"
        );
        assert_eq!(grid.step(NavKey::Prev, Some(1), &items), Some(1));
        assert_eq!(grid.rtl(true).step(NavKey::Left, Some(1), &items), Some(2));
    }

    #[test]
    fn a_wrapping_grid_comes_round_within_its_column() {
        let items = list(&["0", "1", "2", "3", "4", "5", "6"]);
        let grid = CollectionNav::grid(3, Ends::Wrap);
        assert_eq!(grid.step(NavKey::Next, Some(4), &items), Some(1));
        assert_eq!(grid.step(NavKey::Prev, Some(0), &items), Some(6));
        assert_eq!(grid.step(NavKey::Prev, Some(2), &items), Some(5));
        assert_eq!(grid.step(NavKey::Right, Some(6), &items), Some(0));
    }

    #[test]
    fn a_grid_skips_a_disabled_cell_in_its_column() {
        let mut items = list(&["0", "1", "2", "3", "4", "5", "6", "7", "8"]);
        items[4].disabled = true;
        let grid = CollectionNav::grid(3, Ends::Stop);
        assert_eq!(grid.step(NavKey::Next, Some(1), &items), Some(7));
    }

    #[test]
    fn an_out_of_range_position_counts_as_none() {
        let four = list(&["a", "b", "c", "d"]);
        assert_eq!(COLUMN.step(NavKey::Next, Some(9), &four), Some(0));
    }

    fn tree() -> Vec<ItemMeta> {
        vec![
            ItemMeta::new("docs", "Docs"),
            ItemMeta::new("guide", "Guide").level(1),
            ItemMeta::new("intro", "Intro").level(2),
            ItemMeta::new("api", "API").level(1),
            ItemMeta::new("src", "Src"),
            ItemMeta::new("main", "Main").level(1),
            ItemMeta::new("readme", "Readme"),
        ]
    }

    fn opened(keys: &'static [&'static str]) -> impl Fn(&Key) -> bool {
        move |key: &Key| keys.contains(&key.as_ref())
    }

    #[test]
    fn a_tree_shows_only_rows_under_expanded_parents() {
        let items = tree();
        assert_eq!(visible_rows(&items, &opened(&[])), vec![0, 4, 6]);
        assert_eq!(
            visible_rows(&items, &opened(&["docs"])),
            vec![0, 1, 3, 4, 6]
        );
        assert_eq!(visible_rows(&items, &opened(&["guide"])), vec![0, 4, 6]);
        assert_eq!(
            visible_rows(&items, &opened(&["docs", "guide", "src"])),
            vec![0, 1, 2, 3, 4, 5, 6]
        );
        assert!(has_children(&items, 0) && has_children(&items, 1));
        assert!(!has_children(&items, 2) && !has_children(&items, 6));
        assert_eq!(parent_of(&items, 2), Some(1));
        assert_eq!(parent_of(&items, 3), Some(0));
        assert_eq!(parent_of(&items, 4), None);
    }

    #[test]
    fn up_and_down_skip_collapsed_subtrees() {
        let items = tree();
        let nav = CollectionNav::tree();
        let closed = opened(&[]);
        assert_eq!(
            nav.tree_step(NavKey::Next, Some(0), &items, &closed),
            Some(TreeMove::Focus(4))
        );
        assert_eq!(
            nav.tree_step(NavKey::Prev, Some(4), &items, &closed),
            Some(TreeMove::Focus(0))
        );
        let open = opened(&["docs", "guide"]);
        assert_eq!(
            nav.tree_step(NavKey::Next, Some(0), &items, &open),
            Some(TreeMove::Focus(1))
        );
        assert_eq!(
            nav.tree_step(NavKey::Next, Some(2), &items, &open),
            Some(TreeMove::Focus(3))
        );
        assert_eq!(
            nav.tree_step(NavKey::Prev, Some(4), &items, &open),
            Some(TreeMove::Focus(3))
        );
        assert_eq!(
            nav.tree_step(NavKey::Next, Some(6), &items, &open),
            Some(TreeMove::Focus(6))
        );
        assert_eq!(
            nav.tree_step(NavKey::Next, None, &items, &open),
            Some(TreeMove::Focus(0))
        );
        assert_eq!(
            nav.tree_step(NavKey::Prev, None, &items, &open),
            Some(TreeMove::Focus(6))
        );
    }

    #[test]
    fn first_and_last_in_a_tree_reach_the_visible_ends() {
        let items = tree();
        let nav = CollectionNav::tree();
        let open = opened(&["src"]);
        assert_eq!(
            nav.tree_step(NavKey::First, Some(5), &items, &open),
            Some(TreeMove::Focus(0))
        );
        assert_eq!(
            nav.tree_step(NavKey::Last, Some(0), &items, &open),
            Some(TreeMove::Focus(6))
        );
    }

    #[test]
    fn right_expands_a_collapsed_parent_then_enters_its_first_child() {
        let items = tree();
        let nav = CollectionNav::tree();
        assert_eq!(
            nav.tree_step(NavKey::Right, Some(0), &items, &opened(&[])),
            Some(TreeMove::Expand(0))
        );
        assert_eq!(
            nav.tree_step(NavKey::Right, Some(0), &items, &opened(&["docs"])),
            Some(TreeMove::Focus(1))
        );
        assert_eq!(
            nav.tree_step(NavKey::Right, Some(6), &items, &opened(&[])),
            None,
            "a leaf"
        );
        assert_eq!(
            nav.tree_step(NavKey::Right, None, &items, &opened(&[])),
            None
        );
    }

    #[test]
    fn left_collapses_an_expanded_parent_or_moves_to_the_parent() {
        let items = tree();
        let nav = CollectionNav::tree();
        let open = opened(&["docs", "guide"]);
        assert_eq!(
            nav.tree_step(NavKey::Left, Some(1), &items, &open),
            Some(TreeMove::Collapse(1))
        );
        assert_eq!(
            nav.tree_step(NavKey::Left, Some(2), &items, &open),
            Some(TreeMove::Focus(1))
        );
        assert_eq!(
            nav.tree_step(NavKey::Left, Some(3), &items, &open),
            Some(TreeMove::Focus(0))
        );
        assert_eq!(
            nav.tree_step(NavKey::Left, Some(6), &items, &open),
            None,
            "a root leaf"
        );
        assert_eq!(
            nav.tree_step(NavKey::Left, Some(0), &items, &opened(&[])),
            None,
            "a collapsed root"
        );
    }

    #[test]
    fn right_to_left_swaps_expand_and_collapse_keys_in_a_tree() {
        let items = tree();
        let nav = CollectionNav::tree().rtl(true);
        assert_eq!(
            nav.tree_step(NavKey::Left, Some(0), &items, &opened(&[])),
            Some(TreeMove::Expand(0))
        );
        assert_eq!(
            nav.tree_step(NavKey::Right, Some(0), &items, &opened(&["docs"])),
            Some(TreeMove::Collapse(0))
        );
    }

    #[test]
    fn a_tree_skips_disabled_rows_and_wraps_when_asked() {
        let mut items = tree();
        items[4].disabled = true;
        let closed = opened(&[]);
        let nav = CollectionNav::tree();
        assert_eq!(
            nav.tree_step(NavKey::Next, Some(0), &items, &closed),
            Some(TreeMove::Focus(6))
        );
        let ring = CollectionNav {
            ends: Ends::Wrap,
            ..nav
        };
        assert_eq!(
            ring.tree_step(NavKey::Next, Some(6), &items, &closed),
            Some(TreeMove::Focus(0))
        );
        assert_eq!(
            ring.tree_step(NavKey::Prev, Some(0), &items, &closed),
            Some(TreeMove::Focus(6))
        );
    }

    #[test]
    fn a_tree_moves_on_from_a_row_that_just_got_hidden() {
        let items = tree();
        let nav = CollectionNav::tree();
        let closed = opened(&[]);
        assert_eq!(
            nav.tree_step(NavKey::Next, Some(2), &items, &closed),
            Some(TreeMove::Focus(4))
        );
        assert_eq!(
            nav.tree_step(NavKey::Prev, Some(2), &items, &closed),
            Some(TreeMove::Focus(0))
        );
    }

    #[test]
    fn page_keys_in_a_tree_count_visible_rows() {
        let items = tree();
        let nav = CollectionNav::tree().page(2);
        let open = opened(&["docs", "guide", "src"]);
        assert_eq!(
            nav.tree_step(NavKey::PageDown, Some(0), &items, &open),
            Some(TreeMove::Focus(2))
        );
        let closed = opened(&[]);
        assert_eq!(
            nav.tree_step(NavKey::PageDown, Some(0), &items, &closed),
            Some(TreeMove::Focus(6))
        );
        assert_eq!(
            nav.tree_step(NavKey::PageUp, Some(6), &items, &closed),
            Some(TreeMove::Focus(0))
        );
    }

    #[test]
    fn the_keyboard_goes_to_the_row_that_took_the_removed_ones_place() {
        let rows = [1, 2, 3, 4];
        assert_eq!(
            took_place(&2, &rows, &[1, 3, 4]),
            Some(3),
            "the next row took its place"
        );
        assert_eq!(
            took_place(&4, &rows, &[1, 2, 3]),
            Some(3),
            "the last row's went before it"
        );
        assert_eq!(
            took_place(&2, &rows, &[1, 4]),
            Some(4),
            "two going together, the first after both"
        );
        assert_eq!(
            took_place(&3, &rows, &[0, 1, 2, 3, 4]),
            Some(3),
            "a row added keeps it"
        );
        assert_eq!(
            took_place(&2, &rows, &[9]),
            None,
            "a new list has nothing in its place"
        );
    }

    fn nav_of(vertical: bool, wrap: bool, grid: Option<usize>, rtl: bool) -> CollectionNav {
        let ends = if wrap { Ends::Wrap } else { Ends::Stop };
        let nav = match grid {
            Some(columns) => CollectionNav::grid(columns, ends),
            None if vertical => CollectionNav::linear(Axis::Vertical, ends),
            None => CollectionNav::linear(Axis::Horizontal, ends),
        };
        nav.rtl(rtl).page(3)
    }

    const KEYS: [NavKey; 8] = [
        NavKey::Prev,
        NavKey::Next,
        NavKey::Left,
        NavKey::Right,
        NavKey::First,
        NavKey::Last,
        NavKey::PageUp,
        NavKey::PageDown,
    ];

    proptest::proptest! {
        #[test]
        fn a_key_only_ever_lands_on_an_item_that_can_take_the_keyboard(
            vertical in proptest::bool::ANY,
            wrap in proptest::bool::ANY,
            rtl in proptest::bool::ANY,
            grid in proptest::option::of(1usize..5),
            disabled in proptest::collection::vec(proptest::bool::ANY, 0..12),
            at in proptest::option::of(0usize..14),
            key in proptest::sample::select(KEYS.to_vec()),
        ) {
            let items: Vec<ItemMeta> = (disabled.iter().enumerate())
                .map(|(ix, off)| ItemMeta::new(ix.to_string(), "x").disabled(*off))
                .collect();
            let at = at.filter(|&at| at < items.len() && items[at].navigable());
            let nav = nav_of(vertical, wrap, grid, rtl);
            if let Some(to) = nav.step(key, at, &items) {
                proptest::prop_assert!(to < items.len());
                proptest::prop_assert!(items[to].navigable() || Some(to) == at);
            }
        }

        #[test]
        fn a_wrapping_list_comes_round_to_where_it_started(count in 1usize..10, from in 0usize..10) {
            let from = from % count;
            let items: Vec<ItemMeta> = (0..count).map(|ix| ItemMeta::new(ix.to_string(), "x")).collect();
            let on = walk(RING, Some(from), &items, &vec![NavKey::Next; count]);
            proptest::prop_assert_eq!(on, Some(from));
            let back = walk(RING, Some(from), &items, &vec![NavKey::Prev; count]);
            proptest::prop_assert_eq!(back, Some(from));
        }

        #[test]
        fn a_tree_key_only_ever_lands_on_a_visible_enabled_row(
            levels in proptest::collection::vec(0u16..3, 0..10),
            disabled in proptest::collection::vec(proptest::bool::ANY, 10),
            open in proptest::collection::vec(proptest::bool::ANY, 10),
            at in proptest::option::of(0usize..10),
            key in proptest::sample::select(KEYS.to_vec()),
        ) {
            let items: Vec<ItemMeta> = (levels.iter().enumerate())
                .map(|(ix, level)| ItemMeta::new(ix.to_string(), "x").level(*level).disabled(disabled[ix]))
                .collect();
            let expanded = |key: &Key| key.parse::<usize>().is_ok_and(|ix| open[ix]);
            let rows = visible_rows(&items, &expanded);
            let at = at.filter(|at| rows.contains(at) && items[*at].navigable());
            match CollectionNav::tree().tree_step(key, at, &items, &expanded) {
                Some(TreeMove::Focus(to)) => {
                    proptest::prop_assert!(rows.contains(&to));
                    proptest::prop_assert!(items[to].navigable() || Some(to) == at);
                }
                Some(TreeMove::Expand(ix)) => proptest::prop_assert!(has_children(&items, ix) && !expanded(&items[ix].key)),
                Some(TreeMove::Collapse(ix)) => proptest::prop_assert!(has_children(&items, ix) && expanded(&items[ix].key)),
                None => {}
            }
        }

        #[test]
        fn the_keyboard_goes_to_a_row_still_there(
            before in proptest::collection::vec(0u8..12, 0..10),
            keep in proptest::collection::vec(proptest::bool::ANY, 10),
            keyed in 0u8..12,
        ) {
            let now: Vec<u8> = (before.iter().zip(&keep)).filter(|(_, kept)| **kept).map(|(row, _)| *row).collect();
            match took_place(&keyed, &before, &now) {
                Some(row) => proptest::prop_assert!(now.contains(&row)),
                None => proptest::prop_assert!(!now.contains(&keyed) && (!before.contains(&keyed) || now.iter().all(|row| !before.contains(row)))),
            }
        }
    }
}
