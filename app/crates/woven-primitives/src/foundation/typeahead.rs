use std::time::{Duration, Instant};

use crate::foundation::collection::Collection;

pub const TYPE_AHEAD_RESET: Duration = Duration::from_millis(1000);

#[derive(Clone, Debug)]
pub struct TypeAhead {
    typed: String,
    last: Option<Instant>,
    timeout: Duration,
}

impl TypeAhead {
    pub fn new(timeout: Duration) -> Self {
        Self {
            typed: String::new(),
            last: None,
            timeout,
        }
    }

    pub fn find(
        &mut self,
        typed: &str,
        now: Instant,
        at: Option<usize>,
        items: &dyn Collection,
    ) -> Option<usize> {
        if typed.is_empty() || typed.chars().any(char::is_control) {
            return None;
        }
        if !self.typing(now) {
            self.typed.clear();
        }
        self.typed.push_str(typed);
        self.last = Some(now);
        let typed = folded(&self.typed);
        let mut letters = typed.chars();
        let first = letters.next()?;
        let single = letters.all(|each| each == first);
        let len = items.len();
        let at = at.filter(|&at| at < len);
        let (needle, start) = match single {
            true => (first.to_string(), at.map_or(0, |at| at + 1)),
            false => (typed, at.unwrap_or(0)),
        };
        (start..len).chain(0..start.min(len)).find(|&ix| {
            let item = items.meta(ix);
            item.navigable() && folded(&item.text).starts_with(&needle)
        })
    }

    pub fn typing(&self, now: Instant) -> bool {
        !self.typed.is_empty()
            && (self.last).is_some_and(|last| now.saturating_duration_since(last) <= self.timeout)
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    pub fn reset(&mut self) {
        self.typed.clear();
        self.last = None;
    }
}

impl Default for TypeAhead {
    fn default() -> Self {
        Self::new(TYPE_AHEAD_RESET)
    }
}

pub fn folded(text: &str) -> String {
    const ACCENTED: [(&str, char); 8] = [
        ("àáâãäåā", 'a'),
        ("çćč", 'c'),
        ("èéêëēė", 'e'),
        ("ìíîïī", 'i'),
        ("ñń", 'n'),
        ("òóôõöøō", 'o'),
        ("ùúûüū", 'u'),
        ("ýÿ", 'y'),
    ];
    (text.chars().flat_map(char::to_lowercase))
        .map(|c| {
            (ACCENTED.iter())
                .find(|(set, _)| set.contains(c))
                .map_or(c, |&(_, base)| base)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::collection::{ItemKind, ItemMeta};

    const MS: Duration = Duration::from_millis(1);

    fn items(titles: &[&str]) -> Vec<ItemMeta> {
        (titles.iter().enumerate())
            .map(|(ix, title)| ItemMeta::new(ix.to_string(), *title))
            .collect()
    }

    #[test]
    fn type_ahead_finds_by_prefix_ignoring_case_and_accents() {
        let titles = items(&["Copy", "Élan", "Edit", "Export", "Exit"]);
        let now = Instant::now();
        let mut typing = TypeAhead::default();
        assert_eq!(typing.find("e", now, None, &titles), Some(1));
        assert_eq!(typing.find("x", now, Some(1), &titles), Some(3));
        assert_eq!(typing.find("i", now, Some(3), &titles), Some(4));
        let later = now + TYPE_AHEAD_RESET + MS;
        assert_eq!(typing.find("c", later, Some(4), &titles), Some(0));
    }

    #[test]
    fn the_same_letter_again_steps_through_its_items() {
        let titles = items(&["Edit", "Copy", "Export", "Exit"]);
        let now = Instant::now();
        let mut typing = TypeAhead::default();
        let mut at = typing.find("e", now, None, &titles);
        assert_eq!(at, Some(0));
        for expected in [2, 3, 0] {
            at = typing.find("e", now, at, &titles);
            assert_eq!(at, Some(expected));
        }
    }

    #[test]
    fn a_first_letter_moves_past_the_current_item() {
        let titles = items(&["Edit", "Copy", "Export"]);
        let mut typing = TypeAhead::default();
        assert_eq!(typing.find("e", Instant::now(), Some(0), &titles), Some(2));
    }

    #[test]
    fn a_longer_prefix_keeps_the_current_item_while_it_still_matches() {
        let titles = items(&["Export", "Exit", "Expand"]);
        let now = Instant::now();
        let mut typing = TypeAhead::default();
        assert_eq!(typing.find("e", now, None, &titles), Some(0));
        assert_eq!(typing.find("x", now, Some(0), &titles), Some(0));
        assert_eq!(typing.find("i", now, Some(0), &titles), Some(1));
        assert_eq!(typing.typed(), "exi");
    }

    #[test]
    fn the_buffer_resets_after_a_second_of_quiet_and_not_before() {
        let titles = items(&["Alpha", "Beta", "Ab"]);
        let now = Instant::now();
        let mut typing = TypeAhead::default();
        typing.find("a", now, None, &titles);
        assert!(typing.typing(now + TYPE_AHEAD_RESET));
        assert_eq!(
            typing.find("b", now + TYPE_AHEAD_RESET, Some(0), &titles),
            Some(2)
        );
        let quiet = now + TYPE_AHEAD_RESET * 2 + MS;
        assert!(!typing.typing(quiet));
        assert_eq!(typing.find("b", quiet, Some(2), &titles), Some(1));
        assert_eq!(typing.typed(), "b");
    }

    #[test]
    fn disabled_items_and_separators_are_never_found() {
        let mut titles = items(&["Edit", "Eject", "Exit", "Erase"]);
        titles[0].disabled = true;
        titles[1].kind = ItemKind::Separator;
        let mut typing = TypeAhead::default();
        let now = Instant::now();
        assert_eq!(typing.find("e", now, None, &titles), Some(2));
        assert_eq!(typing.find("e", now, Some(2), &titles), Some(3));
        assert_eq!(typing.find("e", now, Some(3), &titles), Some(2));
    }

    #[test]
    fn nothing_matching_finds_nothing_but_keeps_typing() {
        let titles = items(&["Alpha", "Beta"]);
        let mut typing = TypeAhead::default();
        let now = Instant::now();
        assert_eq!(typing.find("z", now, Some(0), &titles), None);
        assert!(typing.typing(now));
        assert_eq!(typing.find("a", now, None, &Vec::<ItemMeta>::new()), None);
    }

    #[test]
    fn empty_and_control_input_is_ignored() {
        let titles = items(&["Alpha"]);
        let mut typing = TypeAhead::default();
        let now = Instant::now();
        assert_eq!(typing.find("", now, None, &titles), None);
        assert_eq!(typing.find("\u{1b}", now, None, &titles), None);
        assert_eq!(typing.typed(), "");
    }

    #[test]
    fn reset_clears_the_buffer() {
        let titles = items(&["Alpha", "Beta"]);
        let mut typing = TypeAhead::default();
        let now = Instant::now();
        typing.find("a", now, None, &titles);
        typing.reset();
        assert!(!typing.typing(now));
        assert_eq!(typing.find("b", now, None, &titles), Some(1));
    }

    #[test]
    fn folding_lowers_case_and_strips_common_accents() {
        assert_eq!(folded("ÉLAN Çà"), "elan ca");
        assert_eq!(folded("Ñandú"), "nandu");
    }

    proptest::proptest! {
        #[test]
        fn type_ahead_finds_only_an_enabled_title_it_names(
            typed in "\\PC{1,3}",
            titles in proptest::collection::vec(("\\PC{0,6}", proptest::bool::ANY), 0..8),
            at in proptest::option::of(0usize..10),
        ) {
            let list: Vec<ItemMeta> = (titles.iter().enumerate())
                .map(|(ix, (title, off))| ItemMeta::new(ix.to_string(), title.clone()).disabled(*off))
                .collect();
            let mut ahead = TypeAhead::default();
            let now = Instant::now();
            for c in typed.chars() {
                if let Some(found) = ahead.find(&c.to_string(), now, at, &list) {
                    proptest::prop_assert!(found < list.len());
                    proptest::prop_assert!(list[found].navigable());
                }
            }
        }
    }
}
