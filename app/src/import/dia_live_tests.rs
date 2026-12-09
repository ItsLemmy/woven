use super::super::found::{FromProfile, NOT_WEB_PAGE, Node, Space, SpaceFrom};
use super::{Answer, DENIED, OPEN_DIA, UNREADABLE, found};

fn from(name: &str, index: usize) -> FromProfile {
    match (name, index) {
        (_, 0) => FromProfile::Default,
        _ => FromProfile::Custom(format!("Profile {index}")),
    }
}

fn read(json: &str) -> super::Found {
    found(&Answer::Tabs(json.into()), from)
}

fn pinned(space: &Space) -> Vec<&str> {
    (space.pinned.iter())
        .map(|node| match node {
            Node::Tab(tab) => tab.url.as_str(),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn today(space: &Space) -> Vec<&str> {
    space.today.iter().map(|tab| tab.url.as_str()).collect()
}

const TWO_WINDOWS: &str = r#"{"running":true,"windows":[
 {"profiles":[
  {"name":"Personal","index":0,"tabs":[
   {"id":"1","title":"Recipes","url":"https://recipes.example.com/","isPinned":true,"isFocused":false},
   {"id":"2","title":"News","url":"https://news.example.com/","isPinned":false,"isFocused":true}]},
  {"name":"Work","index":1,"tabs":[
   {"id":"3","title":"Tracker","url":"https://tracker.example.com/","isPinned":true,"isFocused":false}]}]},
 {"profiles":[
  {"name":"Personal","index":0,"tabs":[
   {"id":"4","title":"Maps","url":"http://maps.example.com/","isPinned":false,"isFocused":false}]}]}
]}"#;

#[test]
fn windows_and_profiles_become_spaces_with_pinned_and_open_tabs() {
    let found = read(TWO_WINDOWS);
    assert_eq!(found.note, None);
    assert_eq!(found.spaces.len(), 2);
    let (personal, work) = (&found.spaces[0], &found.spaces[1]);
    assert_eq!(personal.name, "Personal");
    assert_eq!(personal.from, SpaceFrom::Sidebar);
    assert_eq!(personal.profile, FromProfile::Default);
    assert_eq!(pinned(personal), ["https://recipes.example.com/"]);
    assert_eq!(
        today(personal),
        ["https://news.example.com/", "http://maps.example.com/"]
    );
    assert_eq!(personal.today[0].name, "News");
    assert_eq!(work.name, "Work");
    assert_eq!(work.profile, FromProfile::Custom("Profile 1".into()));
    assert_eq!(pinned(work), ["https://tracker.example.com/"]);
    assert!(work.today.is_empty());
}

#[test]
fn the_same_page_is_kept_once_and_pinned_wins() {
    let found = read(
        r#"{"windows":[{"profiles":[{"name":"A","index":0,"tabs":[
        {"url":"https://a.example.com/","title":"open","isPinned":false},
        {"url":"https://a.example.com/","title":"again","isPinned":false},
        {"url":"https://a.example.com/","title":"pinned","isPinned":true},
        {"url":"https://a.example.com/","title":"pinned twice","isPinned":true},
        {"url":"https://b.example.com/","title":"","isPinned":false}]}]}]}"#,
    );
    let space = &found.spaces[0];
    assert_eq!(pinned(space), ["https://a.example.com/"]);
    assert_eq!(space.pinned.len(), 1);
    assert_eq!(today(space), ["https://b.example.com/"]);
    assert_eq!(space.today[0].name, "https://b.example.com/");
}

#[test]
fn only_web_pages_come_and_the_rest_are_counted() {
    let found = read(
        r#"{"windows":[{"profiles":[{"name":"A","index":0,"tabs":[
        {"url":"https://ok.example.com/","title":"ok","isPinned":true},
        {"url":"dia://settings","title":"s","isPinned":true},
        {"url":"chrome://flags","title":"f","isPinned":false},
        {"url":"file:///Users/x/a.html","title":"f","isPinned":false},
        {"url":"javascript:alert(1)","title":"j","isPinned":false},
        {"url":"about:blank","title":"","isPinned":false},
        {"url":"","title":"","isPinned":false}]}]}]}"#,
    );
    assert_eq!(pinned(&found.spaces[0]), ["https://ok.example.com/"]);
    assert!(found.spaces[0].today.is_empty());
    assert_eq!(found.left_out.len(), 1);
    assert_eq!(found.left_out[0].item, NOT_WEB_PAGE);
    assert_eq!(found.left_out[0].count, 4);
}

#[test]
fn a_profile_with_nothing_to_bring_makes_no_space() {
    let found = read(
        r#"{"windows":[{"profiles":[
        {"name":"Empty","index":0,"tabs":[]},
        {"name":"Odd","index":1,"tabs":[{"url":"dia://x","isPinned":true}]}]}]}"#,
    );
    assert!(found.spaces.is_empty());
    assert_eq!(found.note, None);
}

#[test]
fn missing_names_and_indexes_still_read() {
    let found = read(
        r#"{"windows":[{"profiles":[{"tabs":[{"url":"https://a.example.com/","isPinned":true}]}]}]}"#,
    );
    assert_eq!(found.spaces[0].name, "Dia");
    assert_eq!(found.spaces[0].profile, FromProfile::Default);
}

#[test]
fn the_notes_say_what_to_do() {
    for (answer, said) in [
        (Answer::NotRunning, OPEN_DIA),
        (Answer::Denied, DENIED),
        (Answer::Failed, UNREADABLE),
        (Answer::Tabs("not json".into()), UNREADABLE),
    ] {
        let found = found(&answer, from);
        assert_eq!(found.note.map(|note| note.said), Some(said), "{answer:?}");
        assert!(found.spaces.is_empty() && found.left_out.is_empty());
    }
    assert!(OPEN_DIA.contains("Open Dia"));
}

#[test]
fn an_answer_without_windows_is_just_empty() {
    for json in ["{}", r#"{"windows":[]}"#, r#"{"windows":[{}]}"#, "[]"] {
        let found = read(json);
        assert!(found.spaces.is_empty() && found.note.is_none(), "{json}");
    }
}
