use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::super::found::{FromProfile, Node, Note, SpaceFrom, Tab};
use super::super::read::{self, Kind};
use super::super::sidebar;
use super::super::sources::{self, Os, Roots, Source};
use super::super::tests::home;
use super::{ENCRYPTED, TABS};

const MAC: &str = "Library/Application Support/Dia/User Data";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/import/fixture-dia")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let to = to.join(entry.file_name());
        match entry.file_type().unwrap().is_dir() {
            true => copy_tree(&entry.path(), &to),
            false => _ = fs::copy(entry.path(), to).unwrap(),
        }
    }
}

fn placed(name: &str, at: &[&str]) -> PathBuf {
    let home = home(name);
    for dir in at {
        copy_tree(&fixture().join(MAC), &home.join(dir));
    }
    home
}

fn dias(home: &Path, os: Os) -> Vec<Source> {
    (sources::find(&Roots::under(home, os)).into_iter())
        .filter(|source| source.browser.name == "Dia")
        .collect()
}

fn dia(home: &Path) -> Source {
    dias(home, Os::Mac)
        .into_iter()
        .next()
        .expect("Dia wasn't found")
}

fn encrypted() -> Option<Note> {
    Some(Note {
        said: ENCRYPTED,
        action: None,
    })
}

fn bookmarked(spaces: &[super::super::found::Space]) -> Vec<(&str, FromProfile, Vec<&str>)> {
    (spaces.iter())
        .map(|space| {
            assert_eq!(space.from, SpaceFrom::Bookmarks, "{}", space.name);
            let urls = (space.pinned.iter())
                .filter_map(|node| match node {
                    Node::Tab(Tab { url, .. }) => Some(url.as_str()),
                    _ => None,
                })
                .collect();
            (space.name.as_str(), space.profile.clone(), urls)
        })
        .collect()
}

#[test]
fn dias_encrypted_store_says_why_its_spaces_dont_come_and_its_bookmarks_still_do() {
    let dia = dia(&fixture());
    assert_eq!(dia.profiles.len(), 2);
    assert!(!sidebar::has(&dia));
    assert!(!read::kinds(&dia).contains(&Kind::Spaces));
    assert_eq!(super::note(&dia), encrypted());
    let found = read::read(&dia, read::kinds(&dia), SystemTime::now()).unwrap();
    assert_eq!(found.note, encrypted());
    assert_eq!(
        bookmarked(&found.spaces),
        [
            (
                "Dia – Personal",
                FromProfile::Default,
                vec!["https://recipes.example.com/"]
            ),
            (
                "Dia – Work",
                FromProfile::Custom("Profile 1".into()),
                vec!["https://tracker.example.com/"]
            ),
        ]
    );
    assert!(found.favorites.is_empty() && found.profiles.is_empty());
    assert_eq!(read::tally(&found, &dia).spaces, 0);
}

#[test]
fn the_note_comes_whatever_kinds_are_picked() {
    let dia = dia(&fixture());
    for picked in [&[][..], &[Kind::History], &[Kind::Spaces, Kind::Favorites]] {
        let found = read::read(&dia, picked, SystemTime::now()).unwrap();
        assert_eq!(found.note, encrypted(), "{picked:?}");
    }
}

#[test]
fn one_profile_with_the_store_is_enough_to_say_so() {
    let home = placed("dia-one-store", &[MAC]);
    fs::remove_file(home.join(MAC).join("Default").join(TABS)).unwrap();
    assert_eq!(super::note(&dia(&home)), encrypted());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn a_dia_from_before_its_encrypted_store_says_nothing() {
    let home = placed("dia-before-store", &[MAC]);
    for profile in ["Default", "Profile 1"] {
        fs::remove_file(home.join(MAC).join(profile).join(TABS)).unwrap();
    }
    let dia = dia(&home);
    assert_eq!(super::note(&dia), None);
    let found = read::read(&dia, &[Kind::Bookmarks], SystemTime::now()).unwrap();
    assert_eq!(found.note, None);
    assert_eq!(found.spaces.len(), 2);
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn an_empty_or_damaged_store_still_reads_as_encrypted_and_is_never_opened() {
    let home = placed("dia-damaged-store", &[MAC]);
    let store = home.join(MAC).join("Default").join(TABS);
    fs::write(&store, b"").unwrap();
    fs::write(home.join(MAC).join("Profile 1").join(TABS), [0xff; 7]).unwrap();
    let dia = dia(&home);
    assert_eq!(super::note(&dia), encrypted());
    read::read(&dia, read::kinds(&dia), SystemTime::now()).unwrap();
    assert_eq!(fs::read(&store).unwrap(), b"");
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn a_profile_without_any_files_reads_as_nothing() {
    let home = home("dia-bare");
    fs::create_dir_all(home.join(MAC).join("Default")).unwrap();
    fs::write(home.join(MAC).join("Default/Preferences"), "{}").unwrap();
    let dia = dia(&home);
    assert_eq!(super::note(&dia), None);
    let found = read::read(&dia, read::kinds(&dia), SystemTime::now()).unwrap();
    assert!(found.spaces.is_empty() && found.note.is_none());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn the_store_and_profile_are_left_as_they_were() {
    let home = placed("dia-untouched", &[MAC]);
    let snapshot = |dir: &Path| -> Vec<(PathBuf, Vec<u8>)> {
        let mut files: Vec<_> = (fs::read_dir(dir).unwrap().flatten())
            .filter(|entry| entry.path().is_file())
            .map(|entry| (entry.path(), fs::read(entry.path()).unwrap()))
            .collect();
        files.sort();
        files
    };
    let profile = home.join(MAC).join("Default");
    let before = snapshot(&profile);
    let dia = dia(&home);
    read::read(&dia, read::kinds(&dia), SystemTime::now()).unwrap();
    assert_eq!(before, snapshot(&profile));
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn off_macos_the_store_is_never_asked_for_and_says_it_is_encrypted() {
    let dia = dia(&fixture());
    assert!(super::files_for(&dia, false).is_empty());
    assert_eq!(super::note_for(&dia, false), encrypted());
}

#[test]
fn on_macos_the_store_marks_dia_as_having_spaces_and_the_live_answer_speaks_instead() {
    let dia = dia(&fixture());
    let files = super::files_for(&dia, true);
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|file| file.ends_with(TABS)));
    assert_eq!(super::note_for(&dia, true), None);
    let found = super::asked(&dia, &super::Answer::NotRunning);
    assert_eq!(
        found.note.map(|note| note.said),
        Some(super::dia_live::OPEN_DIA)
    );
}

#[test]
fn live_spaces_land_in_the_woven_profile_of_the_same_name() {
    let dia = dia(&fixture());
    let work = &dia.profiles[1];
    let json = format!(
        r#"{{"windows":[{{"profiles":[{{"name":"{}","index":7,"tabs":[
        {{"url":"https://tracker.example.com/","title":"t","isPinned":true}}]}}]}}]}}"#,
        work.name
    );
    let found = super::asked(&dia, &super::Answer::Tabs(json));
    assert_eq!(found.spaces.len(), 1);
    assert_eq!(found.spaces[0].profile, read::from(work));
}

#[test]
fn windows_finds_dia_from_the_store_and_its_installer_and_says_so_for_both() {
    let home = placed(
        "dia-windows",
        &[
            "AppData/Local/Packages/TheBrowserCompany.Dia_ttt1ap7aakyb4/LocalCache/Local/Dia/User Data",
            "AppData/Local/Dia/User Data",
        ],
    );
    let found = dias(&home, Os::Windows);
    let names: Vec<String> = found.iter().map(Source::name).collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"Dia (Microsoft Store)".to_string()));
    assert!(names.contains(&"Dia".to_string()));
    for dia in &found {
        assert_eq!(dia.profiles.len(), 2, "{}", dia.name());
        assert_eq!(sidebar::note(dia), encrypted(), "{}", dia.name());
    }
    assert!(dias(&home, Os::Linux).is_empty());
    fs::remove_dir_all(home).unwrap();
}
