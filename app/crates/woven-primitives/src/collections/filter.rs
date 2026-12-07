use std::fmt;
use std::ops::Range;
use std::rc::Rc;

use crate::foundation::collection::{ItemKind, ItemMeta};

pub type CustomFilter = Rc<dyn Fn(&str, &str) -> Option<i32>>;

#[derive(Clone, Default)]
pub enum Filter {
    #[default]
    Contains,
    Prefix,
    Fuzzy,
    Custom(CustomFilter),
}

impl fmt::Debug for Filter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Filter::Contains => "Contains",
            Filter::Prefix => "Prefix",
            Filter::Fuzzy => "Fuzzy",
            Filter::Custom(_) => "Custom",
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Match {
    pub score: i32,
    pub ranges: Vec<Range<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub index: usize,
    pub matched: Match,
}

const MATCH: i32 = 16;
const START: i32 = 12;
const WORD: i32 = 10;
const CAMEL: i32 = 8;
const CONSECUTIVE: i32 = 12;
const GAP: i32 = 1;
const LEAD: i32 = 1;
const NONE: i32 = i32::MIN / 4;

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

impl Filter {
    pub fn custom(f: impl Fn(&str, &str) -> Option<i32> + 'static) -> Self {
        Filter::Custom(Rc::new(f))
    }

    pub fn same(&self, other: &Filter) -> bool {
        match (self, other) {
            (Filter::Contains, Filter::Contains)
            | (Filter::Prefix, Filter::Prefix)
            | (Filter::Fuzzy, Filter::Fuzzy) => true,
            (Filter::Custom(a), Filter::Custom(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    pub fn matches(&self, query: &str, text: &str) -> Option<Match> {
        if query.trim().is_empty() {
            return Some(Match::default());
        }
        match self {
            Filter::Contains => contains(query, text),
            Filter::Prefix => prefix(query, text),
            Filter::Fuzzy => fuzzy(query, text),
            Filter::Custom(f) => f(query, text).map(|score| Match {
                score,
                ranges: Vec::new(),
            }),
        }
    }

    pub fn rank(&self, query: &str, items: &[ItemMeta]) -> Vec<Hit> {
        if query.trim().is_empty() {
            return (0..items.len())
                .map(|index| Hit {
                    index,
                    matched: Match::default(),
                })
                .collect();
        }
        let mut hits: Vec<Hit> = (items.iter().enumerate())
            .filter(|(_, item)| item.kind == ItemKind::Item)
            .filter_map(|(index, item)| {
                (self.matches(query, &item.text)).map(|matched| Hit { index, matched })
            })
            .collect();
        sort(&mut hits);
        hits
    }
}

pub fn sort(hits: &mut [Hit]) {
    hits.sort_by(|a, b| (b.matched.score.cmp(&a.matched.score)).then(a.index.cmp(&b.index)));
}

pub fn fold(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    (ACCENTED.iter())
        .find(|(set, _)| set.contains(lower))
        .map_or(lower, |&(_, base)| base)
}

#[derive(Clone, Copy)]
struct Glyph {
    at: usize,
    end: usize,
    folded: char,
    original: char,
}

fn glyphs(text: &str) -> Vec<Glyph> {
    (text.char_indices())
        .map(|(at, original)| Glyph {
            at,
            end: at + original.len_utf8(),
            folded: fold(original),
            original,
        })
        .collect()
}

fn needle(query: &str, spaces: bool) -> Vec<char> {
    (query.trim().chars())
        .filter(|c| spaces || !c.is_whitespace())
        .map(fold)
        .collect()
}

fn boundary(text: &[Glyph], j: usize) -> i32 {
    if j == 0 {
        return START;
    }
    let (before, here) = (text[j - 1].original, text[j].original);
    match () {
        _ if !before.is_alphanumeric() && here.is_alphanumeric() => WORD,
        _ if before.is_lowercase() && here.is_uppercase() => CAMEL,
        _ => 0,
    }
}

fn slack(len: usize, matched: usize) -> i32 {
    (len.saturating_sub(matched).min(32) / 4) as i32
}

fn merge(text: &[Glyph], at: impl IntoIterator<Item = usize>) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for j in at {
        let glyph = text[j];
        match ranges.last_mut() {
            Some(last) if last.end == glyph.at => last.end = glyph.end,
            _ => ranges.push(glyph.at..glyph.end),
        }
    }
    ranges
}

fn found_at(hay: &[Glyph], needle: &[char], start: usize) -> bool {
    (needle.iter().enumerate()).all(|(k, c)| hay[start + k].folded == *c)
}

pub fn contains(query: &str, text: &str) -> Option<Match> {
    let (needle, hay) = (needle(query, true), glyphs(text));
    if needle.is_empty() {
        return Some(Match::default());
    }
    let span = needle.len();
    let last = hay.len().checked_sub(span)?;
    let (score, start) = (0..=last)
        .filter(|&start| found_at(&hay, &needle, start))
        .map(|start| {
            let score = MATCH * span as i32 + boundary(&hay, start) * 2 - start.min(20) as i32;
            (score, start)
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))?;
    Some(Match {
        score: score - slack(hay.len(), span),
        ranges: merge(&hay, start..start + span),
    })
}

pub fn prefix(query: &str, text: &str) -> Option<Match> {
    let (needle, hay) = (needle(query, true), glyphs(text));
    if needle.is_empty() {
        return Some(Match::default());
    }
    let span = needle.len();
    if span > hay.len() || !found_at(&hay, &needle, 0) {
        return None;
    }
    Some(Match {
        score: MATCH * span as i32 + START * 2 - slack(hay.len(), span),
        ranges: merge(&hay, 0..span),
    })
}

pub fn fuzzy(query: &str, text: &str) -> Option<Match> {
    let (needle, hay) = (needle(query, false), glyphs(text));
    let (m, n) = (needle.len(), hay.len());
    if m == 0 {
        return Some(Match::default());
    }
    if m > n {
        return None;
    }
    let mut score = vec![NONE; m * n];
    let mut from = vec![usize::MAX; m * n];
    for i in 0..m {
        let (mut best, mut best_at) = (NONE, usize::MAX);
        for j in 0..n {
            if i > 0 && j >= 2 {
                let k = j - 2;
                let before = score[(i - 1) * n + k];
                if before > NONE && before + GAP * k as i32 > best {
                    best = before + GAP * k as i32;
                    best_at = k;
                }
            }
            if hay[j].folded != needle[i] {
                continue;
            }
            let gain = MATCH + boundary(&hay, j);
            if i == 0 {
                score[j] = gain - LEAD * j.min(10) as i32;
                continue;
            }
            if j == 0 {
                continue;
            }
            let mut pick = (NONE, usize::MAX);
            let joined = score[(i - 1) * n + j - 1];
            if joined > NONE {
                pick = (joined + CONSECUTIVE, j - 1);
            }
            if best > NONE && best - GAP * (j as i32 - 1) > pick.0 {
                pick = (best - GAP * (j as i32 - 1), best_at);
            }
            if pick.0 > NONE {
                score[i * n + j] = pick.0 + gain;
                from[i * n + j] = pick.1;
            }
        }
    }
    let last = (m - 1) * n;
    let (end, total) = (0..n)
        .filter(|&j| score[last + j] > NONE)
        .map(|j| (j, score[last + j]))
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let mut at = vec![0; m];
    let mut j = end;
    for i in (0..m).rev() {
        at[i] = j;
        if i > 0 {
            j = from[i * n + j];
        }
    }
    Some(Match {
        score: total - slack(n, m),
        ranges: merge(&hay, at),
    })
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    fn picked<'a>(text: &'a str, found: &Match) -> Vec<&'a str> {
        found
            .ranges
            .iter()
            .map(|range| &text[range.clone()])
            .collect()
    }

    fn items(titles: &[&str]) -> Vec<ItemMeta> {
        (titles.iter().enumerate())
            .map(|(ix, title)| ItemMeta::new(ix.to_string(), *title))
            .collect()
    }

    fn order(filter: &Filter, query: &str, titles: &[&str]) -> Vec<String> {
        let list = items(titles);
        (filter.rank(query, &list).into_iter())
            .map(|hit| list[hit.index].text.to_string())
            .collect()
    }

    #[test]
    fn contains_finds_a_substring_ignoring_case_and_returns_its_bytes() {
        let found = contains("PEN", "Open file").unwrap();
        assert_eq!(picked("Open file", &found), ["pen"]);
        assert_eq!(found.ranges, [1..4]);
        assert!(contains("xyz", "Open file").is_none());
    }

    #[test]
    fn contains_prefers_a_word_start_over_an_earlier_inner_hit() {
        let found = contains("in", "Pin window in place").unwrap();
        assert_eq!(found.ranges, [11..13]);
    }

    #[test]
    fn prefix_matches_only_the_start() {
        assert_eq!(prefix("op", "Open").unwrap().ranges, [0..2]);
        assert!(prefix("pe", "Open").is_none());
        assert!(prefix("Opening", "Open").is_none());
    }

    #[test]
    fn fuzzy_matches_letters_in_order_and_marks_each_run() {
        let found = fuzzy("nwtab", "New Tab").unwrap();
        assert_eq!(picked("New Tab", &found), ["N", "w", "Tab"]);
        assert!(fuzzy("bat", "New Tab").is_none());
    }

    #[test]
    fn fuzzy_prefers_word_starts_and_runs_over_scattered_letters() {
        let found = fuzzy("st", "Show settings tab").unwrap();
        assert_eq!(picked("Show settings tab", &found), ["S", "t"]);
        assert_eq!(found.ranges, [0..1, 14..15]);
        let runs = fuzzy("set", "Show settings tab").unwrap();
        assert_eq!(picked("Show settings tab", &runs), ["set"]);
    }

    #[test]
    fn fuzzy_ignores_spaces_in_the_query() {
        let found = fuzzy("new t", "New Tab").unwrap();
        assert_eq!(picked("New Tab", &found), ["New", "T"]);
    }

    #[test]
    fn matching_is_unicode_aware_and_ranges_land_on_char_boundaries() {
        let text = "Élan Vital";
        let found = fuzzy("elv", text).unwrap();
        assert_eq!(picked(text, &found), ["Él", "V"]);
        let found = contains("ÉLAN", "über élan").unwrap();
        assert_eq!(picked("über élan", &found), ["élan"]);
        let found = contains("straße", "STRAẞE Straße").unwrap();
        assert_eq!(picked("STRAẞE Straße", &found), ["STRAẞE"]);
    }

    #[test]
    fn an_empty_query_matches_everything_without_highlights() {
        let list = items(&["A", "B"]);
        for filter in [Filter::Contains, Filter::Prefix, Filter::Fuzzy] {
            let hits = filter.rank("  ", &list);
            assert_eq!(hits.len(), 2);
            assert!(hits.iter().all(|hit| hit.matched == Match::default()));
        }
    }

    #[test]
    fn ranking_puts_better_matches_first_and_breaks_ties_by_position() {
        assert_eq!(
            order(&Filter::Fuzzy, "copy", &["Copy Path", "Copy", "Scope copy"]),
            ["Copy", "Copy Path", "Scope copy"]
        );
        assert_eq!(
            order(&Filter::Contains, "ab", &["xab", "yab", "ab"]),
            ["ab", "xab", "yab"]
        );
        assert_eq!(order(&Filter::Prefix, "a", &["Ab", "Ac"]), ["Ab", "Ac"]);
    }

    #[test]
    fn ranking_skips_groups_and_separators_when_searching() {
        let mut list = items(&["Fruit", "Apple", "", "Apricot"]);
        list[0].kind = ItemKind::Group;
        list[2].kind = ItemKind::Separator;
        let hits = Filter::Contains.rank("ap", &list);
        assert_eq!(hits.iter().map(|hit| hit.index).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(Filter::Contains.rank("", &list).len(), 4);
    }

    #[test]
    fn a_custom_filter_scores_without_highlights() {
        let filter =
            Filter::custom(|query, text| text.ends_with(query).then_some(text.len() as i32));
        assert_eq!(
            order(&filter, "e", &["one", "three", "two"]),
            ["three", "one"]
        );
        assert!(filter.matches("e", "one").unwrap().ranges.is_empty());
        assert!(filter.same(&filter.clone()));
        assert!(!filter.same(&Filter::custom(|_, _| None)));
    }

    #[test]
    fn the_same_query_always_ranks_the_same_way() {
        let titles = ["Reload", "Reopen", "Rename", "Reveal", "Restore"];
        let first = order(&Filter::Fuzzy, "re", &titles);
        for _ in 0..5 {
            assert_eq!(order(&Filter::Fuzzy, "re", &titles), first);
        }
        assert_eq!(first, titles);
    }

    proptest::proptest! {
        #[test]
        fn every_fuzzy_range_lies_on_char_boundaries_of_the_text(
            query in "\\PC{1,4}",
            text in "\\PC{0,12}",
        ) {
            if let Some(found) = fuzzy(&query, &text) {
                for range in &found.ranges {
                    proptest::prop_assert!(text.is_char_boundary(range.start));
                    proptest::prop_assert!(text.is_char_boundary(range.end));
                    proptest::prop_assert!(range.start < range.end && range.end <= text.len());
                }
            }
        }
    }
}
