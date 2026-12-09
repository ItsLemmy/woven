use super::*;

fn at(bytes: &[u8]) -> Vec<u8> {
    let mut position = vec![0x22, bytes.len() as u8];
    position.extend_from_slice(bytes);
    position
}

#[test]
fn a_position_is_its_custom_compressed_bytes() {
    assert_eq!(key(&at(b"abc")), Some(&b"abc"[..]));
    assert!(valid(&at(b"abc")));
    assert_eq!(key(&at(b"")), None);
    assert_eq!(key(b""), None);
    assert_eq!(key(b"\x22\x05ab"), None);
    assert_eq!(
        key(b"\x0a\x03abc"),
        None,
        "legacy value alone counts as none"
    );
    assert_eq!(
        key(b"\x12\x01a\x18\x01"),
        None,
        "legacy compressed_value alone"
    );
    let mut legacy_and_new = b"\x0a\x03abc".to_vec();
    legacy_and_new.extend(at(b"xy"));
    assert_eq!(key(&legacy_and_new), Some(&b"xy"[..]));
}

#[test]
fn positions_go_by_their_bytes_and_none_last() {
    assert!(placed_before(&at(b"a"), &at(b"b")));
    assert!(placed_before(&at(b"a"), &at(b"ab")));
    assert!(placed_before(&at(b"\x7f"), &at(b"\x80")));
    assert!(!placed_before(&at(b"b"), &at(b"a")));
    assert!(!placed_before(&at(b"a"), &at(b"a")));
    assert!(placed_before(&at(b"z"), b""));
    assert!(!placed_before(b"", &at(b"a")));
    assert!(!placed_before(b"", b""));
    assert_eq!(order(b"", b"\x0a\x01a"), std::cmp::Ordering::Equal);
}

#[test]
fn a_node_takes_the_position_as_chromium_writes_it_back() {
    assert_eq!(normalized(&at(b"abc")), at(b"abc"));
    let mut legacy_and_new = b"\x0a\x03abc".to_vec();
    legacy_and_new.extend(at(b"xy"));
    assert_eq!(normalized(&legacy_and_new), at(b"xy"));
    assert!(normalized(b"\x0a\x03abc").is_empty());
    assert!(normalized(b"garbage").is_empty());
    assert!(same(&legacy_and_new, &at(b"xy")));
    assert!(same(b"", b"\x0a\x01a"));
    assert!(!same(&at(b"a"), &at(b"b")));
}
