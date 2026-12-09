use super::*;
use crate::sync_spaces::live::Handed;

type Entities = BTreeMap<String, Entity>;

const PIN: &str = "8a6f0c1e-2b3d-4e5f-8a9b-0c1d2e3f4a5b";
const TODAY: &str = "today:3c4d5e6f-7a8b-4c9d-8e0f-1a2b3c4d5e6f";
const SPACE: &str = "1b2c3d4e-5f6a-4b7c-8d9e-0f1a2b3c4d5e";
const FOLDER: &str = "5e6f7a8b-9c0d-4e1f-8a2b-3c4d5e6f7a8b";

fn pin() -> Entity {
    Entity {
        id: Some(PIN.into()),
        kind: Some(Kind::Pin),
        space: Some(SPACE.into()),
        parent: Some(FOLDER.into()),
        position: Some(b"place".to_vec()),
        url: Some("https://example.org/pinned".into()),
        name: Some("Mine".into()),
        title: Some("Example".into()),
        ..Entity::default()
    }
}

fn today() -> Entity {
    Entity {
        id: Some(TODAY.into()),
        kind: Some(Kind::Today),
        space: Some(SPACE.into()),
        position: Some(b"place".to_vec()),
        url: Some("https://example.org/today".into()),
        title: Some("Example".into()),
        ..Entity::default()
    }
}

#[test]
fn a_handed_pin_is_sent_as_the_pin_the_account_has() {
    let known = Entities::from([(PIN.into(), pin())]);
    let mut sent = Entities::new();
    send_as_known(PIN, &known, &mut sent);
    assert_eq!(sent[PIN].encode(), pin().encode());
}

#[test]
fn a_handed_today_tab_is_sent_as_the_account_has_it() {
    let known = Entities::from([(TODAY.into(), today()), (PIN.into(), pin())]);
    let mut sent = Entities::new();
    send_as_known(TODAY, &known, &mut sent);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[TODAY].encode(), today().encode());
}

#[test]
fn nothing_the_agent_made_of_it_is_sent() {
    let known = Entities::from([(PIN.into(), pin())]);
    let taken = Entity {
        url: Some("https://elsewhere.example/".into()),
        title: Some("Elsewhere".into()),
        parent: None,
        position: Some(b"another".to_vec()),
        ..pin()
    };
    let mut sent = Entities::from([(PIN.into(), taken)]);
    send_as_known(PIN, &known, &mut sent);
    assert_eq!(sent[PIN].encode(), pin().encode());
}

#[test]
fn nothing_is_sent_of_one_the_account_never_had() {
    let mut sent = Entities::new();
    send_as_known(PIN, &Entities::new(), &mut sent);
    assert!(sent.is_empty());
    let mut sent = Entities::from([(PIN.into(), pin())]);
    send_as_known(PIN, &Entities::new(), &mut sent);
    assert!(sent.is_empty());
}

fn node(id: &str, at: u8) -> Option<Node> {
    Some(Node {
        id: id.into(),
        position: vec![0x22, 1, at],
    })
}

const S: &str = "00000000-0000-4000-8000-000000000001";
const F: &str = "00000000-0000-4000-8000-000000000002";
const P: &str = "00000000-0000-4000-8000-000000000003";
const T: &str = "00000000-0000-4000-8000-000000000004";
const TF: &str = "00000000-0000-4000-8000-000000000005";
const U: &str = "00000000-0000-4000-8000-000000000006";

fn snapshot() -> Snapshot {
    Snapshot {
        spaces: vec![
            LiveSpace {
                space: 1,
                node: node(S, 1),
                name: "Work".into(),
                color: Some(7),
                pinned: vec![
                    LiveRow {
                        row: 10,
                        node: node(F, 1),
                        is_folder: true,
                        name: "Docs".into(),
                        icon: "folder".into(),
                        ..LiveRow::default()
                    },
                    LiveRow {
                        row: 11,
                        node: node(P, 2),
                        folder: 10,
                        tab: true,
                        name: "Mine".into(),
                        url: "https://example.org/pinned".into(),
                        title: "Pinned".into(),
                        ..LiveRow::default()
                    },
                    LiveRow {
                        row: 12,
                        url: "https://example.org/no-node".into(),
                        ..LiveRow::default()
                    },
                ],
                today: vec![
                    LiveRow {
                        row: 20,
                        node: node(T, 1),
                        folder: 30,
                        tab: true,
                        url: "https://example.org/today".into(),
                        title: "Today".into(),
                        seen: 1_800_000_000,
                        showing: true,
                        ..LiveRow::default()
                    },
                    LiveRow {
                        row: 21,
                        node: node(U, 2),
                        tab: true,
                        url: "about:blank".into(),
                        ..LiveRow::default()
                    },
                ],
                today_folders: vec![LiveRow {
                    row: 30,
                    node: node(TF, 1),
                    is_folder: true,
                    is_today_folder: true,
                    name: "Trip".into(),
                    ..LiveRow::default()
                }],
                ..LiveSpace::default()
            },
            LiveSpace {
                space: 2,
                agent: true,
                node: node("00000000-0000-4000-8000-000000000009", 2),
                ..LiveSpace::default()
            },
        ],
        handed: vec![],
    }
}

#[test]
fn the_index_has_every_synced_node_and_no_agents() {
    let index = index(&snapshot());
    assert_eq!(index.len(), 6);
    assert_eq!(index[S], Local { space: 1, row: 0 });
    assert_eq!(index[F], Local { space: 1, row: 10 });
    assert_eq!(index[TF], Local { space: 1, row: 30 });
    assert_eq!(index[U], Local { space: 1, row: 21 });
}

#[test]
fn rows_answer_as_the_core_does() {
    let snapshot = snapshot();
    let work = space(&snapshot, 1).unwrap();
    assert!(is_folder(work, 10) && !is_today_folder(work, 10) && !is_today(work, 10));
    assert!(is_folder(work, 30) && is_today_folder(work, 30) && is_today(work, 30));
    assert!(is_today(work, 20) && !is_folder(work, 20));
    assert!(!is_today(work, 0) && !is_folder(work, 0) && node_of(work, 0).is_none());
    assert_eq!(folder_of(work, 11), 10);
    assert_eq!(node_of(work, 12), None);
    assert_eq!(shown_here(&snapshot), [T]);
    assert_eq!(untouched_default(&snapshot), None, "it has pinned rows");
}

#[test]
fn the_live_spaces_make_these_entities() {
    let all = current(&snapshot(), &Entities::new());
    assert_eq!(
        all.keys().collect::<Vec<_>>(),
        [
            S,
            F,
            P,
            format!("today:{T}").as_str(),
            format!("today:{TF}").as_str()
        ]
    );
    assert_eq!(
        all[S],
        Entity {
            id: Some(S.into()),
            kind: Some(Kind::Space),
            position: Some(vec![0x22, 1, 1]),
            name: Some("Work".into()),
            color: Some(7),
            icon: Some(String::new()),
            theme: Some(String::new()),
            ..Entity::default()
        }
    );
    assert_eq!(all[F].kind(), Kind::Folder);
    assert_eq!(all[F].parent, None);
    assert_eq!(all[F].name(), "Docs");
    assert_eq!(all[F].url, None);
    assert_eq!(all[P].parent(), F);
    assert_eq!(all[P].url(), "https://example.org/pinned");
    assert_eq!(all[P].title(), "Pinned");
    let today = &all[&format!("today:{T}")];
    assert_eq!(today.today_folder(), TF);
    assert_eq!(today.parent, None);
    assert_eq!(today.seen, Some(1_800_000_000));
    let folder = &all[&format!("today:{TF}")];
    assert_eq!(folder.kind(), Kind::TodayFolder);
    assert_eq!(folder.space(), S);
}

#[test]
fn a_pin_with_no_tab_sends_only_its_url() {
    let mut snapshot = snapshot();
    snapshot.spaces[0].pinned[1].tab = false;
    let all = current(&snapshot, &Entities::new());
    assert_eq!(all[P].url(), "https://example.org/pinned");
    assert_eq!(
        (&all[P].name, &all[P].title, &all[P].icon),
        (&None, &None, &None)
    );
}

#[test]
fn a_today_tab_at_a_page_sync_leaves_stays_as_sent() {
    let key = format!("today:{U}");
    let sent = Entity {
        id: Some(key.clone()),
        url: Some("https://example.org/before".into()),
        ..today()
    };
    let all = current(&snapshot(), &Entities::from([(key.clone(), sent.clone())]));
    assert_eq!(all[&key], sent);
    assert!(!current(&snapshot(), &Entities::new()).contains_key(&key));
}

#[test]
fn a_today_tabs_seen_moves_only_by_the_hour() {
    let key = format!("today:{T}");
    let was = |seen| {
        Entities::from([(
            key.clone(),
            Entity {
                seen: Some(seen),
                ..today()
            },
        )])
    };
    let now = 1_800_000_000;
    assert_eq!(
        current(&snapshot(), &was(now - SEEN_STEP_SECS + 1))[&key].seen,
        Some(now - SEEN_STEP_SECS + 1)
    );
    assert_eq!(
        current(&snapshot(), &was(now - SEEN_STEP_SECS))[&key].seen,
        Some(now)
    );
    assert_eq!(
        current(&snapshot(), &was(now + 10))[&key].seen,
        Some(now + 10)
    );
    let unseen = Entities::from([(
        key.clone(),
        Entity {
            seen: None,
            ..today()
        },
    )]);
    assert_eq!(current(&snapshot(), &unseen)[&key].seen, Some(now));
}

#[test]
fn a_handed_tab_is_sent_as_known() {
    let mut snapshot = snapshot();
    snapshot.handed = vec![
        Handed {
            tab: 11,
            home: 1,
            pin: true,
            node: P.into(),
        },
        Handed {
            tab: 99,
            home: 1,
            pin: false,
            node: "00000000-0000-4000-8000-000000000007".into(),
        },
    ];
    let known_pin = Entity {
        id: Some(P.into()),
        url: Some("https://example.org/as-known".into()),
        ..pin()
    };
    let known_today = Entity {
        id: Some("today:00000000-0000-4000-8000-000000000007".into()),
        ..today()
    };
    let known = Entities::from([
        (P.into(), known_pin.clone()),
        (known_today.id().to_owned(), known_today.clone()),
    ]);
    let all = current(&snapshot, &known);
    assert_eq!(all[P], known_pin);
    assert_eq!(all[known_today.id()], known_today);
    snapshot.handed.truncate(1);
    assert!(!current(&snapshot, &Entities::new()).contains_key(P));
}

#[test]
fn only_an_untouched_lone_space_gives_way() {
    let lone = |space: LiveSpace| Snapshot {
        spaces: vec![space],
        handed: vec![],
    };
    let plain = LiveSpace {
        space: 4,
        node: node(S, 1),
        today: snapshot().spaces[0].today.clone(),
        color: Some(3),
        ..LiveSpace::default()
    };
    assert_eq!(untouched_default(&lone(plain.clone())), Some(4));
    for changed in [
        LiveSpace {
            touched: true,
            ..plain.clone()
        },
        LiveSpace {
            favorites: 1,
            ..plain.clone()
        },
        LiveSpace {
            pinned: vec![LiveRow::default()],
            ..plain.clone()
        },
    ] {
        assert_eq!(untouched_default(&lone(changed)), None);
    }
    let mut two = lone(plain.clone());
    two.spaces.push(LiveSpace {
        space: 5,
        node: node(F, 2),
        ..LiveSpace::default()
    });
    assert_eq!(untouched_default(&two), None);
    two.spaces[1].agent = true;
    assert_eq!(untouched_default(&two), Some(4));
}

#[test]
fn sync_takes_web_pages_along() {
    for url in [
        "https://example.org/",
        "http://a/",
        "chrome://settings/",
        "mailto:a@b",
        "file:///x",
    ] {
        assert!(syncs(url), "{url}");
    }
    for url in [
        "",
        "about:blank",
        "data:text/plain,a",
        "blob:https://a/1",
        "javascript:void(0)",
        "JavaScript:void(0)",
        "filesystem:https://a/t/x",
        "https://",
        "https:///x",
        "example.org",
        "1http://a/",
    ] {
        assert!(!syncs(url), "{url}");
    }
}
