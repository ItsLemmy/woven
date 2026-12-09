use std::collections::BTreeMap;

use super::*;

const SPACE: &str = "1b2c3d4e-5f6a-4b7c-8d9e-0f1a2b3c4d5e";
const OTHER_SPACE: &str = "2c3d4e5f-6a7b-4c8d-9e0f-1a2b3c4d5e6f";
const FOLDER: &str = "3d4e5f6a-7b8c-4d9e-8f1a-2b3c4d5e6f7a";
const TAB: &str = "4e5f6a7b-8c9d-4e0f-9a2b-3c4d5e6f7a8b";

fn folder(kind: Kind, space: &str) -> Entity {
    Entity {
        id: Some(if kind == Kind::TodayFolder {
            format!("{TODAY_PREFIX}{FOLDER}")
        } else {
            FOLDER.into()
        }),
        kind: Some(kind),
        space: Some(space.into()),
        name: Some("Trip".into()),
        ..Entity::default()
    }
}

fn tab(folder: &str) -> Entity {
    let mut tab = Entity {
        id: Some(format!("{TODAY_PREFIX}{TAB}")),
        kind: Some(Kind::Today),
        space: Some(SPACE.into()),
        ..Entity::default()
    };
    set_today_folder(&mut tab, folder);
    tab.url = Some("https://example.org/".into());
    tab.title = Some("Example".into());
    tab.seen = Some(1_764_000_000);
    tab
}

fn known(folder: Entity) -> BTreeMap<String, Entity> {
    BTreeMap::from([(folder.id().to_owned(), folder)])
}

#[test]
fn a_tab_goes_in_the_todays_folder_it_names() {
    let folder = folder(Kind::TodayFolder, SPACE);
    assert_eq!(
        today_folder_of(&tab(FOLDER), &known(folder.clone())),
        folder.id()
    );
}

#[test]
fn a_tab_in_no_folder_stays_loose() {
    assert_eq!(
        today_folder_of(&tab(""), &known(folder(Kind::TodayFolder, SPACE))),
        ""
    );
}

#[test]
fn an_unknown_folder_leaves_a_tab_loose() {
    assert_eq!(today_folder_of(&tab(FOLDER), &BTreeMap::new()), "");
    assert_eq!(
        today_folder_of(
            &tab("5f6a7b8c-9d0e-4f1a-8b3c-4d5e6f7a8b9c"),
            &known(folder(Kind::TodayFolder, SPACE))
        ),
        ""
    );
}

#[test]
fn a_pinned_folder_takes_no_today_tab() {
    assert_eq!(
        today_folder_of(&tab(FOLDER), &known(folder(Kind::Folder, SPACE))),
        ""
    );
}

#[test]
fn another_spaces_folder_takes_no_today_tab() {
    assert_eq!(
        today_folder_of(&tab(FOLDER), &known(folder(Kind::TodayFolder, OTHER_SPACE))),
        ""
    );
}

#[test]
fn a_today_tabs_parent_is_nothing_to_it() {
    let mut loose = tab("");
    loose.parent = Some(FOLDER.into());
    assert_eq!(
        today_folder_of(&loose, &known(folder(Kind::TodayFolder, SPACE))),
        ""
    );

    const PINNED_FOLDER: &str = "6a7b8c9d-0e1f-4a2b-9c3d-5e6f7a8b9c0d";
    let mut both = tab(FOLDER);
    both.parent = Some(PINNED_FOLDER.into());
    let mut all = known(folder(Kind::TodayFolder, SPACE));
    let mut pinned = folder(Kind::Folder, SPACE);
    pinned.id = Some(PINNED_FOLDER.into());
    all.insert(PINNED_FOLDER.into(), pinned);
    assert_eq!(
        today_folder_of(&both, &all),
        format!("{TODAY_PREFIX}{FOLDER}")
    );
}

#[test]
fn only_a_tab_in_a_todays_folder_carries_it() {
    let loose = tab("");
    assert_eq!(loose.today_folder, None);
    assert_eq!(loose.parent, None);

    let before = loose.encode();
    let after = tab(FOLDER).encode();
    assert!(after.len() > before.len());
    assert_eq!(after[..before.len()], before[..]);
    let mut tail = b"\x6a\x24".to_vec();
    tail.extend(FOLDER.as_bytes());
    assert_eq!(after[before.len()..], tail[..]);
}

#[test]
fn only_a_today_tab_goes_in_one() {
    let mut pinned = tab(FOLDER);
    pinned.kind = Some(Kind::Pin);
    pinned.id = Some(TAB.into());
    assert_eq!(
        today_folder_of(&pinned, &known(folder(Kind::TodayFolder, SPACE))),
        ""
    );
}
