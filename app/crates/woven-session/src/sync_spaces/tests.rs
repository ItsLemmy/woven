use super::live::{Handed, LiveRow, LiveSpace};
use super::*;

const NOW: i64 = 1_800_000_000;
const NOW_MS: i64 = NOW * 1000;

const HOME: &str = "00000000-0000-4000-8000-0000000000aa";
const WORK: &str = "00000000-0000-4000-8000-000000000001";
const FOLDER: &str = "00000000-0000-4000-8000-000000000002";
const PIN: &str = "00000000-0000-4000-8000-000000000003";
const TAB: &str = "00000000-0000-4000-8000-000000000004";
const TRIP: &str = "00000000-0000-4000-8000-000000000005";
const OTHER: &str = "00000000-0000-4000-8000-000000000006";

fn pos(at: u8) -> Vec<u8> {
    vec![0x22, 1, at]
}

fn node(id: &str, at: u8) -> Option<Node> {
    Some(Node {
        id: id.into(),
        position: pos(at),
    })
}

#[derive(Default)]
struct Fake {
    spaces: Vec<LiveSpace>,
    handed: Vec<Handed>,
    next: Row,
    here: String,
    ours: Vec<String>,
    account: Vec<String>,
    in_use: bool,
    checked: bool,
    logs: Vec<String>,
    calls: Vec<String>,
}

impl Fake {
    fn new() -> Self {
        Fake {
            next: 100,
            here: "laptop".into(),
            ours: vec!["laptop".into()],
            account: vec!["laptop".into(), "desk".into()],
            in_use: true,
            ..Fake::default()
        }
    }

    fn fresh() -> Self {
        let mut fake = Fake::new();
        fake.spaces.push(LiveSpace {
            space: 1,
            node: node(HOME, 1),
            name: "Home".into(),
            today: vec![LiveRow {
                row: 2,
                node: node("00000000-0000-4000-8000-0000000000ab", 1),
                tab: true,
                url: "https://news.example/".into(),
                seen: NOW,
                ..LiveRow::default()
            }],
            ..LiveSpace::default()
        });
        fake
    }

    fn space(&mut self, space: Row) -> &mut LiveSpace {
        self.spaces
            .iter_mut()
            .find(|each| each.space == space)
            .expect("a space")
    }

    fn take(&mut self, row: Row) -> Option<(Row, LiveRow)> {
        for space in &mut self.spaces {
            for list in [
                &mut space.pinned,
                &mut space.today,
                &mut space.today_folders,
            ] {
                if let Some(at) = list.iter().position(|each| each.row == row) {
                    return Some((space.space, list.remove(at)));
                }
            }
        }
        None
    }

    fn find(&mut self, row: Row) -> Option<&mut LiveRow> {
        (self.spaces.iter_mut())
            .flat_map(|space| {
                (space.pinned.iter_mut())
                    .chain(space.today.iter_mut())
                    .chain(space.today_folders.iter_mut())
            })
            .find(|each| each.row == row)
    }

    fn named(&self, id: &str) -> Option<&LiveRow> {
        (self.spaces.iter())
            .flat_map(|space| {
                space
                    .pinned
                    .iter()
                    .chain(&space.today)
                    .chain(&space.today_folders)
            })
            .find(|each| each.node.as_ref().is_some_and(|node| node.id == id))
    }

    fn space_named(&self, id: &str) -> Option<&LiveSpace> {
        (self.spaces.iter()).find(|space| space.node.as_ref().is_some_and(|node| node.id == id))
    }

    fn row(&mut self) -> Row {
        self.next += 1;
        self.next
    }
}

fn place(list: &mut Vec<LiveRow>, row: LiveRow, at: usize, sibling: impl Fn(&LiveRow) -> bool) {
    let siblings: Vec<usize> = (0..list.len())
        .filter(|each| sibling(&list[*each]))
        .collect();
    let index = match siblings.get(at) {
        Some(index) => *index,
        None => siblings.last().map_or(list.len(), |last| last + 1),
    };
    list.insert(index, row);
}

impl Live for Fake {
    fn read(&mut self) -> Snapshot {
        Snapshot {
            spaces: self.spaces.clone(),
            handed: self.handed.clone(),
        }
    }

    fn put_space(&mut self, space: Row, fields: &SpaceFields) -> Row {
        self.calls
            .push(format!("put_space {space} {}", fields.name));
        let space = if space == 0 {
            let made = self.row();
            self.spaces.push(LiveSpace {
                space: made,
                ..LiveSpace::default()
            });
            made
        } else {
            space
        };
        let each = self.space(space);
        each.name = fields.name.into();
        each.color = fields.color;
        each.icon = fields.icon.into();
        each.theme = fields.theme.into();
        space
    }

    fn set_node(&mut self, space: Row, row: Row, node: &Node) {
        if row == 0 {
            self.space(space).node = Some(node.clone());
        } else if let Some(each) = self.find(row) {
            each.node = Some(node.clone());
        }
    }

    fn delete_space(&mut self, space: Row) {
        self.calls.push(format!("delete_space {space}"));
        self.spaces.retain(|each| each.space != space);
    }

    fn delete_folder(&mut self, space: Row, folder: Row) {
        self.calls.push(format!("delete_folder {folder}"));
        let each = self.space(space);
        for list in [&mut each.pinned, &mut each.today, &mut each.today_folders] {
            list.retain(|row| row.row != folder && row.folder != folder);
        }
    }

    fn close_tab(&mut self, tab: Row) {
        self.calls.push(format!("close_tab {tab}"));
        self.take(tab);
    }

    fn move_to_space(&mut self, tab: Row, space: Row) {
        self.calls.push(format!("move_to_space {tab} {space}"));
        if let Some((_, mut row)) = self.take(tab) {
            row.folder = 0;
            self.space(space).today.insert(0, row);
        }
    }

    fn add_folder(&mut self, space: Row, name: &str, icon: &str, folder: Row, at: usize) -> Row {
        let made = self.row();
        let row = LiveRow {
            row: made,
            folder,
            is_folder: true,
            name: name.into(),
            icon: icon.into(),
            ..LiveRow::default()
        };
        place(&mut self.space(space).pinned, row, at, |each| {
            each.folder == folder
        });
        made
    }

    fn add_today_folder(&mut self, space: Row, name: &str, icon: &str, tabs: &[Row]) -> Row {
        self.calls.push(format!("add_today_folder {name} {tabs:?}"));
        if tabs.is_empty() {
            return 0;
        }
        let made = self.row();
        let each = self.space(space);
        for row in each.today.iter_mut().filter(|row| tabs.contains(&row.row)) {
            row.folder = made;
        }
        each.today_folders.push(LiveRow {
            row: made,
            is_folder: true,
            is_today_folder: true,
            name: name.into(),
            icon: icon.into(),
            ..LiveRow::default()
        });
        made
    }

    fn put_folder(&mut self, _space: Row, folder: Row, name: &str, icon: &str) {
        if let Some(each) = self.find(folder) {
            each.name = name.into();
            each.icon = icon.into();
        }
    }

    fn add_tab(&mut self, space: Row, pinned: bool, folder: Row, at: usize, tab: &NewTab) -> Row {
        self.calls.push(format!(
            "add_tab {} {} at {at}",
            if pinned { "pinned" } else { "today" },
            tab.url
        ));
        let made = self.row();
        let row = LiveRow {
            row: made,
            folder,
            tab: true,
            name: tab.name.into(),
            icon: tab.icon.into(),
            url: tab.url.into(),
            title: tab.title.into(),
            seen: tab.seen.unwrap_or(NOW),
            ..LiveRow::default()
        };
        let each = self.space(space);
        let list = if pinned {
            &mut each.pinned
        } else {
            &mut each.today
        };
        place(list, row, at, |each| {
            folder == 0 && !pinned || each.folder == folder
        });
        made
    }

    fn move_row(&mut self, space: Row, row: Row, pinned: bool, folder: Row, at: usize, url: &str) {
        self.calls.push(format!(
            "move_row {row} {} {folder} at {at}",
            if pinned { "pinned" } else { "today" }
        ));
        let Some((_, mut moved)) = self.take(row) else {
            return;
        };
        moved.folder = folder;
        let each = self.space(space);
        if moved.is_folder {
            moved.is_today_folder = !pinned;
            let (from, to) = if pinned {
                (&mut each.today, &mut each.pinned)
            } else {
                (&mut each.pinned, &mut each.today)
            };
            let inside: Vec<LiveRow> = from
                .iter()
                .filter(|each| each.folder == row)
                .cloned()
                .collect();
            from.retain(|each| each.folder != row);
            to.extend(inside);
            if pinned {
                place(&mut each.pinned, moved, at, |each| each.folder == folder);
            } else {
                each.today_folders.push(moved);
            }
            return;
        }
        if pinned {
            if !url.is_empty() {
                moved.url = url.into();
            }
            place(&mut each.pinned, moved, at, |each| each.folder == folder);
        } else {
            place(&mut each.today, moved, at, |each| {
                folder == 0 || each.folder == folder
            });
        }
    }

    fn set_pinned_url(&mut self, _space: Row, tab: Row, url: &str) {
        self.calls.push(format!("set_pinned_url {tab} {url}"));
        if let Some(each) = self.find(tab) {
            each.url = url.into();
        }
    }

    fn repoint(&mut self, tab: Row, url: &str, title: &str) {
        self.calls.push(format!("repoint {tab} {url}"));
        if let Some(each) = self.find(tab)
            && !each.showing
            && each.url != url
        {
            each.url = url.into();
            each.title = title.into();
            each.loaded = false;
        }
    }

    fn see(&mut self, tab: Row, seen: i64) {
        if let Some(each) = self.find(tab) {
            each.seen = each.seen.max(seen);
        }
    }

    fn here(&mut self) -> String {
        self.here.clone()
    }

    fn ours(&mut self, device: &str) -> bool {
        self.ours.iter().any(|each| each == device)
    }

    fn account_devices(&mut self) -> Vec<String> {
        self.account.clone()
    }

    fn in_use(&mut self) -> bool {
        self.in_use
    }

    fn checked(&self) -> bool {
        self.checked
    }

    fn log(&mut self, line: &str) {
        self.logs.push(line.into());
    }
}

fn space(id: &str, name: &str, at: u8) -> Entity {
    Entity {
        id: Some(id.into()),
        kind: Some(Kind::Space),
        position: Some(pos(at)),
        name: Some(name.into()),
        icon: Some(String::new()),
        theme: Some(String::new()),
        ..Entity::default()
    }
}

fn row(id: &str, kind: Kind, space: &str, at: u8) -> Entity {
    let today = matches!(kind, Kind::Today | Kind::TodayFolder);
    Entity {
        id: Some(if today {
            format!("today:{id}")
        } else {
            id.into()
        }),
        kind: Some(kind),
        space: Some(space.into()),
        position: Some(pos(at)),
        ..Entity::default()
    }
}

fn pin(id: &str, space: &str, parent: Option<&str>, at: u8, url: &str) -> Entity {
    Entity {
        parent: parent.map(str::to_owned),
        url: Some(url.into()),
        title: Some("Pinned".into()),
        name: Some(String::new()),
        icon: Some(String::new()),
        ..row(id, Kind::Pin, space, at)
    }
}

fn today(id: &str, space: &str, at: u8, url: &str) -> Entity {
    Entity {
        url: Some(url.into()),
        title: Some("Today".into()),
        name: Some(String::new()),
        icon: Some(String::new()),
        seen: Some(NOW - 10),
        ..row(id, Kind::Today, space, at)
    }
}

fn put(entity: &Entity) -> Record {
    (entity.id().to_owned(), Some(entity.encode()))
}

fn delete(key: &str) -> Record {
    (key.to_owned(), None)
}

fn tracking(fake: &mut Fake, records: Vec<Record>) -> Spaces {
    let mut spaces = Spaces::new();
    let effects = spaces.ready(vec![], true, NOW_MS);
    assert!(effects.look);
    spaces.merging(fake);
    spaces.came(fake, &records, NOW_MS);
    spaces.merged(fake);
    spaces
}

#[test]
fn a_first_sync_makes_the_accounts_spaces_and_drops_the_untouched_default() {
    let mut fake = Fake::fresh();
    let mut spaces = Spaces::new();
    spaces.ready(vec![], true, NOW_MS);
    spaces.merging(&mut fake);
    let folder = Entity {
        name: Some("Docs".into()),
        ..row(FOLDER, Kind::Folder, WORK, 2)
    };
    let changes = vec![
        put(&pin(
            PIN,
            WORK,
            Some(FOLDER),
            1,
            "https://example.org/pinned",
        )),
        put(&today(TAB, WORK, 1, "https://example.org/today")),
        put(&folder),
        put(&space(WORK, "Work", 1)),
    ];
    let effects = spaces.came(&mut fake, &changes, NOW_MS);
    assert!(effects.applied);
    assert!(!effects.look, "the settle timer runs since ready");
    spaces.merged(&mut fake);

    assert!(
        fake.space_named(HOME).is_none(),
        "the untouched default gave way"
    );
    let work = fake.space_named(WORK).expect("the account's Space").clone();
    assert_eq!(work.name, "Work");
    assert_eq!(work.today.len(), 2, "its Today tab and the default's");
    assert_eq!(work.today[0].url, "https://news.example/");
    assert_eq!(work.pinned.len(), 2);
    let docs = fake.named(FOLDER).expect("the folder").clone();
    assert!(docs.is_folder);
    assert_eq!(fake.named(PIN).expect("the pin").folder, docs.row);
    assert_eq!(fake.named(TAB).expect("the tab").seen, NOW - 10);
    assert!(fake.calls.contains(&"delete_space 1".to_owned()));
}

#[test]
fn a_first_sync_without_spaces_keeps_the_default() {
    let mut fake = Fake::fresh();
    let spaces = tracking(
        &mut fake,
        vec![put(&today(TAB, HOME, 2, "https://example.org/"))],
    );
    assert!(fake.space_named(HOME).is_some());
    assert!(fake.named(TAB).is_some());
    assert!(!spaces.paused());
}

#[test]
fn a_look_sends_what_changed_once_and_says_so() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    let effects = spaces.look(&mut fake, NOW_MS);
    let keys: Vec<&str> = effects.give.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, [HOME, "today:00000000-0000-4000-8000-0000000000ab"]);
    assert!(
        effects
            .give
            .iter()
            .all(|(_, data)| parse(data.as_deref().unwrap()).is_some())
    );
    let bytes: usize = effects
        .give
        .iter()
        .map(|(_, data)| data.as_ref().unwrap().len())
        .sum();
    assert_eq!(
        fake.logs.last().unwrap(),
        &format!("browser: sync spaces sent 2 deleted 0 bytes {bytes}")
    );
    let logged = fake.logs.len();
    assert!(spaces.look(&mut fake, NOW_MS).give.is_empty());
    assert_eq!(fake.logs.len(), logged, "nothing sent, nothing said");

    fake.space(1).today.clear();
    let effects = spaces.look(&mut fake, NOW_MS);
    assert_eq!(
        effects.give,
        [delete("today:00000000-0000-4000-8000-0000000000ab")]
    );
    assert_eq!(
        fake.logs.last().unwrap(),
        "browser: sync spaces sent 0 deleted 1 bytes 0"
    );
}

#[test]
fn a_look_waits_for_sync_and_spaces() {
    let mut fake = Fake::fresh();
    let mut spaces = Spaces::new();
    assert!(spaces.look(&mut fake, NOW_MS).give.is_empty(), "not ready");
    assert!(!spaces.changed());
    spaces.ready(vec![], false, NOW_MS);
    assert!(
        spaces.look(&mut fake, NOW_MS).give.is_empty(),
        "not tracking"
    );
    let mut spaces = tracking(&mut Fake::new(), vec![]);
    assert!(
        spaces.look(&mut Fake::new(), NOW_MS).give.is_empty(),
        "no Spaces"
    );
    assert!(!spaces.look(&mut fake, NOW_MS).give.is_empty());
}

#[test]
fn a_settle_timer_starts_once_until_it_fires() {
    let mut fake = Fake::fresh();
    let mut spaces = Spaces::new();
    assert!(spaces.ready(vec![], true, NOW_MS).look);
    assert!(!spaces.changed());
    spaces.look(&mut fake, NOW_MS);
    assert!(spaces.changed());
    assert!(!spaces.changed());
}

#[test]
fn a_newer_woven_pauses_spaces_sync_until_sync_turns_off() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    let mut newer = today(TAB, HOME, 2, "https://example.org/");
    newer.unknown = b"\xc0\x3e\x01".to_vec();
    let effects = spaces.came(&mut fake, &[put(&newer)], NOW_MS);
    assert_eq!(effects, Effects::default());
    assert!(spaces.paused());
    assert!(fake.named(TAB).is_none());
    let ok = today(OTHER, HOME, 2, "https://example.org/");
    spaces.came(&mut fake, &[put(&ok)], NOW_MS);
    assert!(fake.named(OTHER).is_none(), "nothing applies while paused");
    let paused: Vec<_> = fake
        .logs
        .iter()
        .filter(|line| line.contains("paused"))
        .collect();
    assert_eq!(
        paused,
        ["browser: sync spaces paused, as a newer ilo wrote them"]
    );
    assert!(spaces.look(&mut fake, NOW_MS).give.is_empty());
    assert!(!spaces.changed());

    assert!(spaces.off().archive);
    assert!(!spaces.paused());
    assert!(!spaces.tracking());
}

#[test]
fn a_newer_shown_list_pauses_nothing() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    let mut list = shown::shown_list("desk", vec![TAB.into()], NOW);
    list.unknown = b"\xc0\x3e\x01".to_vec();
    let effects = spaces.came(&mut fake, &[put(&list)], NOW_MS);
    assert!(effects.archive);
    assert!(!spaces.paused());
}

#[test]
fn a_tab_deleted_elsewhere_closes_and_says_so() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(
        &mut fake,
        vec![put(&today(TAB, HOME, 2, "https://example.org/"))],
    );
    let tab = fake.named(TAB).unwrap().row;
    spaces.came(&mut fake, &[delete(TAB)], NOW_MS);
    assert!(
        fake.named(TAB).is_some(),
        "a pin's delete leaves a Today tab"
    );
    spaces.came(&mut fake, &[delete(&format!("today:{TAB}"))], NOW_MS);
    assert!(fake.named(TAB).is_none());
    assert!(fake.logs.contains(&format!("browser: synced close {tab}")));
}

#[test]
fn a_tab_put_and_deleted_at_once_stays() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(
        &mut fake,
        vec![put(&today(TAB, HOME, 2, "https://example.org/"))],
    );
    let pinned = pin(TAB, HOME, None, 1, "https://example.org/");
    spaces.came(
        &mut fake,
        &[delete(&format!("today:{TAB}")), put(&pinned)],
        NOW_MS,
    );
    let row = fake.named(TAB).expect("kept").row;
    assert!(fake.space(1).pinned.iter().any(|each| each.row == row));
}

#[test]
fn a_row_waits_for_its_space_and_is_kept_meanwhile() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    spaces.look(&mut fake, NOW_MS);
    let waiting = pin(PIN, WORK, None, 1, "https://example.org/pinned");
    spaces.came(&mut fake, &[put(&waiting)], NOW_MS);
    assert!(fake.named(PIN).is_none());
    assert!(
        spaces.look(&mut fake, NOW_MS).give.is_empty(),
        "no delete of a waiting row"
    );

    spaces.came(&mut fake, &[put(&space(WORK, "Work", 2))], NOW_MS);
    let work = fake.space_named(WORK).unwrap().space;
    assert!(
        fake.space(work)
            .pinned
            .iter()
            .any(|each| each.url == "https://example.org/pinned")
    );
}

#[test]
fn a_pin_in_an_unknown_folder_goes_on_top() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    spaces.came(
        &mut fake,
        &[put(&pin(PIN, HOME, Some(FOLDER), 1, "https://a.example/"))],
        NOW_MS,
    );
    assert_eq!(fake.named(PIN).expect("placed").folder, 0);
}

#[test]
fn pins_go_in_order_of_their_positions() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    let changes = [
        put(&pin(PIN, HOME, None, 3, "https://c.example/")),
        put(&pin(OTHER, HOME, None, 1, "https://a.example/")),
        put(&pin(TRIP, HOME, None, 2, "https://b.example/")),
    ];
    spaces.came(&mut fake, &changes, NOW_MS);
    let urls: Vec<&str> = fake
        .space(1)
        .pinned
        .iter()
        .map(|each| each.url.as_str())
        .collect();
    assert_eq!(
        urls,
        [
            "https://a.example/",
            "https://b.example/",
            "https://c.example/"
        ]
    );

    let moved = pin(PIN, HOME, None, 0, "https://c.example/moved");
    spaces.came(&mut fake, &[put(&moved)], NOW_MS);
    let urls: Vec<&str> = fake
        .space(1)
        .pinned
        .iter()
        .map(|each| each.url.as_str())
        .collect();
    assert_eq!(
        urls,
        [
            "https://c.example/moved",
            "https://a.example/",
            "https://b.example/"
        ]
    );
}

#[test]
fn a_today_folder_is_made_of_the_tabs_that_name_it() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    let folder = Entity {
        name: Some("Trip".into()),
        icon: Some("plane".into()),
        ..row(TRIP, Kind::TodayFolder, HOME, 1)
    };
    let tab = |id: &str, at| Entity {
        today_folder: Some(TRIP.into()),
        ..today(id, HOME, at, "https://example.org/")
    };
    spaces.came(
        &mut fake,
        &[put(&folder), put(&tab(TAB, 1)), put(&tab(OTHER, 2))],
        NOW_MS,
    );
    let trip = fake.named(TRIP).expect("made").clone();
    assert!(trip.is_today_folder);
    assert_eq!(trip.name, "Trip");
    assert_eq!(trip.node.as_ref().unwrap().position, pos(1));
    assert_eq!(fake.named(TAB).unwrap().folder, trip.row);
    assert_eq!(fake.named(OTHER).unwrap().folder, trip.row);
    let made: Vec<_> = fake
        .calls
        .iter()
        .filter(|call| call.starts_with("add_today_folder"))
        .collect();
    assert_eq!(made.len(), 1);
}

#[test]
fn a_today_tab_another_computer_moved_follows_unless_a_window_shows_it() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(
        &mut fake,
        vec![put(&today(TAB, HOME, 2, "https://a.example/"))],
    );
    spaces.look(&mut fake, NOW_MS);
    let tab = fake.named(TAB).unwrap().row;

    spaces.came(
        &mut fake,
        &[put(&today(TAB, HOME, 2, "https://b.example/"))],
        NOW_MS,
    );
    assert_eq!(fake.named(TAB).unwrap().url, "https://b.example/");
    assert!(spaces.look(&mut fake, NOW_MS).give.is_empty());

    fake.find(tab).unwrap().showing = true;
    spaces.came(
        &mut fake,
        &[put(&today(TAB, HOME, 2, "https://c.example/"))],
        NOW_MS,
    );
    assert_eq!(fake.named(TAB).unwrap().url, "https://b.example/");
    assert!(
        spaces
            .look(&mut fake, NOW_MS)
            .give
            .iter()
            .all(|(key, _)| !key.contains(TAB)),
        "the page a window shows doesn't undo the other computer's"
    );

    fake.find(tab).unwrap().url = "https://d.example/".into();
    let effects = spaces.look(&mut fake, NOW_MS);
    let sent = effects
        .give
        .iter()
        .find(|(key, _)| key.contains(TAB))
        .expect("sent");
    assert_eq!(
        parse(sent.1.as_deref().unwrap()).unwrap().url(),
        "https://d.example/"
    );
}

#[test]
fn a_today_tab_from_elsewhere_is_logged_on_checks() {
    let mut fake = Fake::fresh();
    fake.checked = true;
    let _spaces = tracking(
        &mut fake,
        vec![put(&today(TAB, HOME, 2, "https://example.org/"))],
    );
    let tab = fake.named(TAB).unwrap().row;
    assert!(
        fake.logs.contains(&format!(
            "browser: synced today {tab} in space 1 at 1 unloaded https://example.org/"
        )),
        "{:?}",
        fake.logs
    );
}

#[test]
fn a_today_tab_at_a_page_sync_leaves_is_not_made() {
    let mut fake = Fake::fresh();
    let _spaces = tracking(&mut fake, vec![put(&today(TAB, HOME, 2, "about:blank"))]);
    assert!(fake.named(TAB).is_none());
}

#[test]
fn a_tab_an_agent_holds_is_left_alone() {
    let mut fake = Fake::fresh();
    fake.handed.push(Handed {
        tab: 50,
        home: 1,
        pin: false,
        node: TAB.into(),
    });
    let _spaces = tracking(
        &mut fake,
        vec![put(&today(TAB, HOME, 2, "https://example.org/"))],
    );
    assert!(fake.named(TAB).is_none());
}

#[test]
fn a_start_puts_back_what_the_store_has_and_the_spaces_lack() {
    let mut fake = Fake::fresh();
    let stored = today(TAB, HOME, 2, "https://example.org/");
    let mut spaces = Spaces::new();
    spaces.ready(
        vec![(stored.id().to_owned(), stored.encode())],
        true,
        NOW_MS,
    );
    let effects = spaces.look(&mut fake, NOW_MS);
    assert!(effects.applied);
    assert!(fake.named(TAB).is_some());
    assert!(
        effects.give.iter().all(|(key, _)| key != stored.id()),
        "as the store has it"
    );
    assert!(!spaces.look(&mut fake, NOW_MS).applied, "only once");
}

#[test]
fn this_computers_shown_list_is_written_after_the_timer() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    assert!(
        !spaces.shown_changed(&mut fake, NOW_MS),
        "a window shows nothing"
    );
    fake.space(1).today[0].showing = true;
    assert!(spaces.shown_changed(&mut fake, NOW_MS));
    assert!(!spaces.shown_changed(&mut fake, NOW_MS), "the timer runs");
    let effects = spaces.show(&mut fake, NOW_MS);
    let list = shown::shown_list(
        "laptop",
        vec!["00000000-0000-4000-8000-0000000000ab".into()],
        NOW,
    );
    assert_eq!(
        effects.give,
        [("shown:laptop".to_owned(), Some(list.encode()))]
    );
    assert!(
        spaces.show(&mut fake, NOW_MS).give.is_empty(),
        "a stale timer does nothing"
    );
    assert!(!spaces.shown_changed(&mut fake, NOW_MS), "written as is");
}

#[test]
fn another_computers_list_holds_its_tabs_until_it_is_gone() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    let list = shown::shown_list("desk", vec![TAB.into()], NOW - 60);
    assert!(spaces.came(&mut fake, &[put(&list)], NOW_MS).archive);
    assert_eq!(
        spaces.shown_elsewhere(&mut fake),
        BTreeMap::from([(TAB.to_owned(), NOW - 60)])
    );
    assert!(!spaces.devices_heard(NOW_MS - 1000, &["laptop".into()]));
    assert!(spaces.devices_heard(NOW_MS + 1000, &["laptop".into()]));
    fake.account = vec!["laptop".into()];
    assert!(spaces.shown_elsewhere(&mut fake).is_empty());
}

#[test]
fn signing_out_deletes_this_computers_lists_and_waits_for_them_to_be_sent() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    fake.space(1).today[0].showing = true;
    assert!(spaces.shown_changed(&mut fake, NOW_MS));
    spaces.show(&mut fake, NOW_MS);
    fake.ours.push("laptop-before".into());
    let before = shown::shown_list("laptop-before", vec![TAB.into()], NOW);
    spaces.came(&mut fake, &[put(&before)], NOW_MS);

    let effects = spaces.leave(&mut fake);
    assert!(!effects.left);
    assert_eq!(
        effects.give,
        [delete("shown:laptop"), delete("shown:laptop-before")]
    );
    assert!(spaces.leaving());
    assert!(
        spaces.leave(&mut fake).left,
        "a second sign-out ends at once"
    );
    assert!(!spaces.applied(|key| key == "shown:laptop"));
    assert!(spaces.applied(|_| false));
    assert!(!spaces.leaving());
    assert!(!spaces.left());
    assert!(spaces.leave(&mut fake).left, "nothing left to delete");
}

#[test]
fn sync_off_ends_a_sign_out_and_forgets_everything() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    fake.space(1).today[0].showing = true;
    spaces.shown_changed(&mut fake, NOW_MS);
    spaces.show(&mut fake, NOW_MS);
    assert!(!spaces.leave(&mut fake).left);
    let effects = spaces.off();
    assert!(effects.left && effects.archive);
    assert!(spaces.look(&mut fake, NOW_MS).give.is_empty());
    assert!(spaces.shown_elsewhere(&mut fake).is_empty());
}

#[test]
fn a_space_from_elsewhere_takes_its_fields() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    let home = Entity {
        name: Some("Renamed".into()),
        color: Some(0x123456),
        theme: Some("dusk".into()),
        ..space(HOME, "", 1)
    };
    spaces.came(&mut fake, &[put(&home)], NOW_MS);
    let live = fake.space(1).clone();
    assert_eq!(
        (live.name.as_str(), live.color, live.theme.as_str()),
        ("Renamed", Some(0x123456), "dusk")
    );
    spaces.came(&mut fake, &[delete(HOME)], NOW_MS);
    assert!(fake.space_named(HOME).is_none());
}

#[test]
fn a_node_of_another_kind_is_left_alone() {
    let mut fake = Fake::fresh();
    let mut spaces = tracking(&mut fake, vec![]);
    let folder = row(
        "00000000-0000-4000-8000-0000000000ab",
        Kind::Folder,
        HOME,
        1,
    );
    spaces.came(&mut fake, &[put(&folder)], NOW_MS);
    assert!(fake.space(1).pinned.is_empty());
    assert_eq!(fake.space(1).today.len(), 1);
}
