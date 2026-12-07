use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

fn is_punctuation(char: char) -> bool {
    matches!(
        char as u32,
        0x00A1..=0x00BF
            | 0x2000..=0x206F
            | 0x2E00..=0x2E7F
            | 0x3000..=0x303F
            | 0xFE30..=0xFE4F
            | 0xFF01..=0xFF0F
            | 0xFF1A..=0xFF20
            | 0xFF3B..=0xFF40
            | 0xFF5B..=0xFF65
    )
}

fn is_word_char(char: char) -> bool {
    if char.is_alphanumeric() {
        return true;
    }
    if char.is_ascii() {
        return matches!(char, '$' | '+' | '<' | '=' | '>' | '^' | '`' | '|' | '~');
    }
    !char.is_whitespace() && !char.is_control() && !is_punctuation(char)
}

fn is_word(segment: &str) -> bool {
    segment.chars().any(is_word_char)
}

fn segments(text: &str) -> impl DoubleEndedIterator<Item = (Range<usize>, bool)> + '_ {
    let segments = text.split_word_bound_indices();
    segments.map(|(at, segment)| (at..at + segment.len(), is_word(segment)))
}

fn words(text: &str) -> impl DoubleEndedIterator<Item = Range<usize>> + '_ {
    segments(text).filter_map(|(range, word)| word.then_some(range))
}

pub fn word_start(text: &str, offset: usize) -> usize {
    word_at(text, offset).start
}

pub fn word_end(text: &str, offset: usize) -> usize {
    word_at(text, offset).end
}

pub fn previous_word_start(text: &str, offset: usize) -> usize {
    words(text)
        .rev()
        .map(|word| word.start)
        .find(|&start| start < offset)
        .unwrap_or(0)
}

pub fn next_word_end(text: &str, offset: usize) -> usize {
    words(text)
        .map(|word| word.end)
        .find(|&end| end > offset)
        .unwrap_or(text.len())
}

pub fn word_at(text: &str, offset: usize) -> Range<usize> {
    for (range, _) in segments(text) {
        if range.end <= offset && range.end < text.len() {
            continue;
        }
        return range;
    }
    0..0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(text: &str, step: fn(&str, usize) -> usize, from: usize) -> Vec<usize> {
        let mut at = from;
        let mut stops = Vec::new();
        loop {
            let next = step(text, at);
            if next == at {
                return stops;
            }
            stops.push(next);
            at = next;
        }
    }

    fn back(text: &str) -> Vec<usize> {
        walk(text, previous_word_start, text.len())
    }

    fn forward(text: &str) -> Vec<usize> {
        walk(text, next_word_end, 0)
    }

    #[test]
    fn word_motion_stops_where_a_mac_field_does() {
        assert_eq!(forward("example.com/some/path"), [11, 16, 21]);
        assert_eq!(back("example.com/some/path"), [17, 12, 0]);
        assert_eq!(forward("hello world  foo"), [5, 11, 16]);
        assert_eq!(back("hello world  foo"), [13, 6, 0]);
        assert_eq!(forward("can't stop"), [5, 10]);
        assert_eq!(back("can't stop"), [6, 0]);
        assert_eq!(forward("3.14 pi"), [4, 7]);
        assert_eq!(forward("foo_bar-baz"), [7, 11]);
        assert_eq!(back("foo_bar-baz"), [8, 0]);
        assert_eq!(forward("a+b $5 x"), [1, 2, 3, 5, 6, 8]);
        assert_eq!(forward(" x "), [2, 3]);
        assert_eq!(back(" x "), [1, 0]);
    }

    #[test]
    fn a_word_is_whole_characters_in_any_script() {
        assert_eq!(forward("über café"), [5, 11]);
        assert_eq!(back("über café"), [6, 0]);
        assert_eq!(forward("👍🏽 ok"), [8, 11]);
        assert_eq!(forward("テキスト「本」"), [12, 18, 21]);
        assert_eq!(forward("안녕 하세요"), [6, 16]);
    }

    #[test]
    fn word_at_selects_the_word_the_spaces_or_the_mark_under_the_offset() {
        let picks: Vec<_> = (0..16)
            .map(|offset| word_at("hello world  foo", offset))
            .collect();
        assert_eq!(picks[0], 0..5);
        assert_eq!(picks[4], 0..5);
        assert_eq!(picks[5], 5..6);
        assert_eq!(picks[6], 6..11);
        assert_eq!(picks[11], 11..13);
        assert_eq!(picks[13], 13..16);
        assert_eq!(word_at("hello world  foo", 16), 13..16);
        assert_eq!(word_at("e.g. this", 3), 3..4);
        assert_eq!(word_at("", 0), 0..0);
        assert_eq!(word_start("hello world", 8), 6);
        assert_eq!(word_end("hello world", 8), 11);
    }

    proptest::proptest! {
        #[test]
        fn word_boundaries_are_valid_utf8_and_strictly_monotonic(
            text in "[a-zA-Z0-9 _./\\-é👍🏽本「」\u{301}\r\n]{0,48}",
        ) {
            let mut pos = 0;
            while pos < text.len() {
                let next = next_word_end(&text, pos);
                proptest::prop_assert!(next > pos && next <= text.len() && text.is_char_boundary(next));
                pos = next;
            }
            let mut pos = text.len();
            while pos > 0 {
                let prev = previous_word_start(&text, pos);
                proptest::prop_assert!(prev < pos && text.is_char_boundary(prev));
                pos = prev;
            }
            for offset in 0..=text.len() {
                if !text.is_char_boundary(offset) {
                    continue;
                }
                let range = word_at(&text, offset);
                proptest::prop_assert!(range.start <= range.end && range.end <= text.len());
                proptest::prop_assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
            }
        }
    }
}
