use super::*;
use crate::sync_spaces::shown::shown_list;

const NODE: &str = "4e5f6a7b-8c9d-4e0f-9a2b-3c4d5e6f7a8b";

fn written() -> Vec<u8> {
    Entity {
        id: Some("8a6f0c1e-2b3d-4e5f-8a9b-0c1d2e3f4a5b".into()),
        kind: Some(Kind::Pin),
        space: Some("1b2c3d4e-5f6a-4b7c-8d9e-0f1a2b3c4d5e".into()),
        url: Some("https://example.org/".into()),
        title: Some("Example".into()),
        ..Entity::default()
    }
    .encode()
}

fn with(mut bytes: Vec<u8>, more: &[u8]) -> Vec<u8> {
    bytes.extend_from_slice(more);
    bytes
}

fn read(bytes: &[u8]) -> Entity {
    Entity::decode(bytes).expect("parses")
}

#[test]
fn what_this_version_writes_is_its_own() {
    assert!(!written_by_newer(&read(&written())));
    assert!(!written_by_newer(&read(&[])));
}

#[test]
fn a_field_it_lacks_is_newer() {
    let entity = read(&with(written(), b"\xc0\x3e\x01"));
    assert!(written_by_newer(&entity));
    assert_eq!(entity.unknown, b"\xc0\x3e\x01");
}

#[test]
fn a_kind_it_lacks_is_newer() {
    let written = Entity {
        id: Some("8a6f0c1e-2b3d-4e5f-8a9b-0c1d2e3f4a5b".into()),
        url: Some("https://example.org/".into()),
        ..Entity::default()
    };
    let entity = read(&with(written.encode(), b"\x10\x09"));
    assert_eq!(entity.kind(), Kind::Space);
    assert_eq!(entity.kind, None);
    assert!(written_by_newer(&entity));
}

#[test]
fn a_kind_out_of_range_keeps_the_kind_before_it() {
    let entity = read(b"\x10\x02\x10\x09");
    assert_eq!(entity.kind, Some(Kind::Folder));
    assert_eq!(entity.unknown, b"\x10\x09");
    assert_eq!(entity.encode(), b"\x10\x02\x10\x09");
}

#[test]
fn the_bytes_are_those_the_core_wrote() {
    let entity = Entity {
        id: Some("ab".into()),
        kind: Some(Kind::Today),
        space: Some("s".into()),
        parent: Some("p".into()),
        position: Some(vec![0x22, 0x01, 0xff]),
        name: Some("n".into()),
        url: Some("u".into()),
        title: Some("t".into()),
        color: Some(0xff00_00ff),
        icon: Some("i".into()),
        theme: Some("h".into()),
        seen: Some(1_764_000_000),
        today_folder: Some("f".into()),
        shown: vec!["x".into(), "y".into()],
        unknown: vec![0xc0, 0x3e, 0x01],
    };
    let mut bytes = vec![0x0a, 2, b'a', b'b', 0x10, 3, 0x1a, 1, b's', 0x22, 1, b'p'];
    bytes.extend([
        0x2a, 3, 0x22, 0x01, 0xff, 0x32, 1, b'n', 0x3a, 1, b'u', 0x42, 1, b't',
    ]);
    bytes.extend([0x48, 0xff, 0x81, 0x80, 0xf8, 0x0f]);
    bytes.extend([0x52, 1, b'i', 0x5a, 1, b'h']);
    bytes.extend([0x60, 0x80, 0x82, 0x92, 0xc9, 0x06]);
    bytes.extend([
        0x6a, 1, b'f', 0x72, 1, b'x', 0x72, 1, b'y', 0xc0, 0x3e, 0x01,
    ]);
    assert_eq!(entity.encode(), bytes);
    assert_eq!(read(&bytes), entity);
}

#[test]
fn only_fields_present_are_written_and_empty_ones_are_present() {
    assert!(Entity::default().encode().is_empty());
    let empty = Entity {
        name: Some(String::new()),
        color: Some(0),
        kind: Some(Kind::Space),
        ..Entity::default()
    };
    assert_eq!(empty.encode(), b"\x10\x00\x32\x00\x48\x00");
    assert_eq!(read(&empty.encode()), empty);
}

#[test]
fn a_seen_before_1970_is_ten_bytes() {
    let entity = Entity {
        seen: Some(-1),
        ..Entity::default()
    };
    let bytes = entity.encode();
    assert_eq!(bytes.len(), 11);
    assert_eq!(bytes[0], 0x60);
    assert_eq!(&bytes[1..], b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\x01");
    assert_eq!(read(&bytes).seen, Some(-1));
}

#[test]
fn the_last_value_of_a_field_wins_and_shown_keeps_each() {
    let entity = read(b"\x32\x01a\x32\x01b\x72\x01x\x72\x01y\x48\x01\x48\x02");
    assert_eq!(entity.name(), "b");
    assert_eq!(entity.color, Some(2));
    assert_eq!(entity.shown, ["x", "y"]);
    assert!(entity.unknown.is_empty());
}

#[test]
fn a_known_field_of_another_wire_type_is_kept_unknown() {
    let bytes = b"\x0a\x01a\x30\x05\x4d\x01\x02\x03\x04\x61\x01\x02\x03\x04\x05\x06\x07\x08";
    let entity = read(bytes);
    assert_eq!(entity.id(), "a");
    assert_eq!(entity.name, None);
    assert_eq!(entity.color, None);
    assert_eq!(entity.seen, None);
    assert_eq!(entity.unknown, &bytes[3..]);
    assert_eq!(entity.encode(), bytes);
}

#[test]
fn an_unknown_group_is_kept_whole() {
    let bytes = b"\x0a\x01a\xa3\x06\x08\x01\xa4\x06";
    let entity = read(bytes);
    assert_eq!(entity.unknown, &bytes[3..]);
    assert_eq!(entity.encode(), bytes);
    assert_eq!(Entity::decode(b"\xa3\x06\x08\x01\xac\x06"), None);
    assert_eq!(Entity::decode(b"\xa4\x06"), None);
}

#[test]
fn broken_bytes_are_no_entity() {
    let bytes = written();
    for end in 1..bytes.len() {
        if Entity::decode(&bytes[..end]).is_some() {
            let cut = read(&bytes[..end]);
            assert!(cut.encode() == bytes[..end], "cut at {end}");
        }
    }
    assert_eq!(Entity::decode(b"\x0a\x05ab"), None);
    assert_eq!(Entity::decode(b"\x10"), None);
    assert_eq!(Entity::decode(b"\x10\x80"), None);
    assert_eq!(Entity::decode(b"\x00\x01"), None);
    assert_eq!(Entity::decode(b"\x0e"), None);
    assert_eq!(Entity::decode(b"\x0f"), None);
    assert_eq!(Entity::decode(b"\x4d\x01\x02"), None);
    assert_eq!(
        Entity::decode(b"\x10\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\x01"),
        None
    );
}

#[test]
fn a_name_that_is_no_utf8_is_no_entity() {
    assert_eq!(Entity::decode(b"\x32\x01\xff"), None);
    assert_eq!(read(b"\x2a\x01\xff").position(), b"\xff");
}

#[test]
fn same_entity_counts_presence_and_unknown_fields() {
    let a = read(&written());
    let mut b = a.clone();
    assert!(same_entity(&a, &b, false));
    b.title = Some("Other".into());
    assert!(!same_entity(&a, &b, false));
    assert!(same_entity(&a, &b, true));
    b.title = None;
    assert!(same_entity(&a, &b, true));
    let mut c = a.clone();
    c.name = Some(String::new());
    assert!(!same_entity(&a, &c, true));
    let mut d = a.clone();
    d.unknown = b"\xc0\x3e\x01".to_vec();
    assert!(!same_entity(&a, &d, true));
    let mut e = a.clone();
    e.color = Some(0);
    assert!(!same_entity(&a, &e, false));
}

#[test]
fn a_node_is_a_lowercase_uuid() {
    assert!(lowercase_uuid(NODE));
    assert!(!lowercase_uuid(&NODE.to_uppercase()));
    assert!(!lowercase_uuid(&NODE[1..]));
    assert!(!lowercase_uuid(&NODE.replace('-', "x")));
    assert!(!lowercase_uuid("4e5f6a7b-8c9d-4e0f-9a2b-3c4d5e6f7a8g"));
    assert!(lowercase_uuid("00000000-0000-0000-0000-000000000000"));
    assert_eq!(node_key(&format!("today:{NODE}")), NODE);
    assert_eq!(node_key(NODE), NODE);
}

#[test]
fn a_today_kind_and_only_one_has_a_today_id() {
    let of = |id: String, kind| {
        Entity {
            id: Some(id),
            kind,
            ..Entity::default()
        }
        .encode()
    };
    let today = format!("{TODAY_PREFIX}{NODE}");
    assert!(parse(&of(today.clone(), Some(Kind::Today))).is_some());
    assert!(parse(&of(today.clone(), Some(Kind::TodayFolder))).is_some());
    assert!(parse(&of(today.clone(), Some(Kind::Pin))).is_none());
    assert!(parse(&of(today.clone(), None)).is_none());
    assert!(parse(&of(NODE.into(), None)).is_some());
    assert!(parse(&of(NODE.into(), Some(Kind::Folder))).is_some());
    assert!(parse(&of(NODE.into(), Some(Kind::Today))).is_none());
    assert!(parse(&of("not-a-node".into(), Some(Kind::Pin))).is_none());
}

#[test]
fn a_computers_shown_list_is_valid_here_and_no_entity_to_a_shipped_desktop() {
    let tab = Entity {
        id: Some(format!("{TODAY_PREFIX}{NODE}")),
        kind: Some(Kind::Today),
        ..Entity::default()
    }
    .encode();
    assert!(parse(&tab).is_some());
    assert!(valid(&tab));

    let shown = shown_list("desk-guid", vec![NODE.into()], 1_800_000_000).encode();
    assert!(parse(&shown).is_none());
    assert!(parse_shown(&shown).is_some());
    assert!(valid(&shown));

    let newer = with(shown, b"\xc0\x3e\x01");
    assert!(valid(&newer));
    assert!(parse(&newer).is_none());

    let odd = Entity {
        id: Some("desk-guid".into()),
        ..Entity::default()
    };
    assert!(!valid(&odd.encode()));
    assert!(!valid(&[]));
    assert!(!valid(b"\x0a"));
}
