use super::*;
use crate::sync_spaces::entity::{Kind, TODAY_PREFIX, lowercase_uuid, node_key};

const HERE: &str = "laptop-guid";
const BEFORE: &str = "laptop-guid-before-sign-out";
const DESK: &str = "desk-guid";
const TAB: &str = "4e5f6a7b-8c9d-4e0f-9a2b-3c4d5e6f7a8b";
const OTHER: &str = "5f6a7b8c-9d0e-4f1a-8b3c-4d5e6f7a8b9c";

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 60 * 60;
const DAY: i64 = 24 * HOUR;
const NOW_MS: i64 = NOW * 1000;

fn laptop(device: &str) -> bool {
    device == HERE || device == BEFORE
}

fn here(device: &str) -> bool {
    device == HERE
}

fn kept(_: &str) -> bool {
    false
}

fn forgotten(device: &str) -> bool {
    device == DESK
}

fn tabs(tabs: &[&str]) -> Vec<String> {
    tabs.iter().map(|tab| tab.to_string()).collect()
}

fn devices(devices: &[&str]) -> Vec<String> {
    tabs(devices)
}

#[test]
fn a_computers_list_is_no_node_of_the_spaces() {
    let key = shown_key(DESK);
    assert!(is_shown_key(&key));
    assert_eq!(device_of(&key), DESK);
    assert!(!lowercase_uuid(node_key(&key)));
    assert!(!is_shown_key(TAB));
    assert!(!is_shown_key(&format!("{TODAY_PREFIX}{TAB}")));
    assert!(!is_shown_key(SHOWN_PREFIX));
}

#[test]
fn a_list_says_which_today_tabs_and_when() {
    let list = shown_list(HERE, tabs(&[OTHER, TAB, OTHER]), NOW);
    assert_eq!(list.id(), shown_key(HERE));
    assert_eq!(list.seen(), NOW);
    assert_eq!(list.shown, [TAB, OTHER]);
    assert_eq!(list.kind, None::<Kind>);
}

#[test]
fn a_list_from_a_computer_ahead_of_time_says_now() {
    assert_eq!(
        received(shown_list(DESK, tabs(&[TAB]), NOW + 400 * DAY), NOW).seen(),
        NOW
    );
    assert_eq!(
        received(shown_list(DESK, tabs(&[TAB]), NOW - HOUR), NOW).seen(),
        NOW - HOUR
    );
}

#[test]
fn a_computer_writes_its_list_when_it_changes() {
    let mut lists = ShownLists::new();
    let first = write_shown(&lists, HERE, here, kept, tabs(&[TAB]), false, NOW);
    let put = first.put.clone().expect("a list");
    assert!(first.deleted.is_empty());
    lists.insert(put.id().to_owned(), put);

    assert!(
        write_shown(
            &lists,
            HERE,
            here,
            kept,
            tabs(&[TAB]),
            true,
            NOW + 23 * HOUR
        )
        .is_empty()
    );
    let more = write_shown(&lists, HERE, here, kept, tabs(&[TAB, OTHER]), false, NOW);
    assert_eq!(more.put.expect("a list").shown.len(), 2);

    let none = write_shown(&lists, HERE, here, kept, vec![], false, NOW);
    assert_eq!(none.put, None);
    assert_eq!(none.deleted, [shown_key(HERE)]);
    assert!(write_shown(&ShownLists::new(), HERE, here, kept, vec![], false, NOW).is_empty());
    assert!(write_shown(&ShownLists::new(), "", here, kept, tabs(&[TAB]), true, NOW).is_empty());
}

#[test]
fn an_untouched_computer_lets_its_list_age() {
    let mut lists = ShownLists::new();
    lists.insert(
        shown_key(HERE),
        shown_list(HERE, tabs(&[TAB]), NOW - 20 * DAY),
    );
    assert!(write_shown(&lists, HERE, here, kept, tabs(&[TAB]), false, NOW).is_empty());
    let used = write_shown(&lists, HERE, here, kept, tabs(&[TAB]), true, NOW);
    assert_eq!(used.put.expect("a list").seen(), NOW);
}

#[test]
fn a_list_that_changes_while_nobody_uses_the_computer_keeps_its_time() {
    let mut lists = ShownLists::new();
    lists.insert(
        shown_key(HERE),
        shown_list(HERE, tabs(&[TAB, OTHER]), NOW - 20 * DAY),
    );
    let closed = write_shown(&lists, HERE, here, kept, tabs(&[TAB]), false, NOW);
    let closed = closed.put.expect("a list");
    assert_eq!(closed.shown.len(), 1);
    assert_eq!(closed.seen(), NOW - 20 * DAY);
    let switched = write_shown(&lists, HERE, here, kept, tabs(&[TAB]), true, NOW);
    assert_eq!(switched.put.expect("a list").seen(), NOW);
}

#[test]
fn a_computer_takes_back_its_lists_from_before_a_sign_out_and_no_other_computers() {
    let mut lists = ShownLists::new();
    lists.insert(
        shown_key(BEFORE),
        shown_list(BEFORE, tabs(&[TAB]), NOW - 2 * DAY),
    );
    lists.insert(
        shown_key(DESK),
        shown_list(DESK, tabs(&[TAB]), NOW - 2 * DAY),
    );
    let write = write_shown(&lists, HERE, laptop, kept, tabs(&[OTHER]), false, NOW);
    assert_eq!(write.deleted, [shown_key(BEFORE)]);
    let put = write.put.expect("a list");
    assert_eq!(put.id(), shown_key(HERE));

    lists.insert(shown_key(HERE), put);
    assert_eq!(
        shown_by_us(&lists, laptop),
        [shown_key(HERE), shown_key(BEFORE)]
    );
}

#[test]
fn a_gone_computers_list_is_forgotten_after_sixty_days() {
    let mut lists = ShownLists::new();
    lists.insert(shown_key(HERE), shown_list(HERE, tabs(&[TAB]), NOW));
    lists.insert(
        shown_key(DESK),
        shown_list(DESK, tabs(&[TAB]), NOW - 59 * DAY),
    );
    assert!(write_shown(&lists, HERE, here, forgotten, tabs(&[TAB]), false, NOW).is_empty());
    assert!(write_shown(&lists, HERE, here, kept, tabs(&[TAB]), false, NOW + 2 * DAY).is_empty());
    assert_eq!(
        write_shown(
            &lists,
            HERE,
            here,
            forgotten,
            tabs(&[TAB]),
            false,
            NOW + DAY
        )
        .deleted,
        [shown_key(DESK)]
    );
}

#[test]
fn a_computer_is_gone_only_once_the_devices_heard_after_its_list_came_leave_it_out() {
    let arrived = NOW_MS;
    assert!(!gone(arrived, None, false));
    assert!(!gone(arrived, Some(arrived - 1000), false));
    assert!(!gone(arrived, Some(arrived), false));
    assert!(gone(arrived, Some(arrived + 1000), false));
    assert!(!gone(arrived, Some(arrived + 1000), true));
}

#[test]
fn a_tab_shown_by_two_computers_is_held_by_the_latest_list() {
    let mut lists = ShownLists::new();
    lists.insert(
        shown_key(DESK),
        shown_list(DESK, tabs(&[TAB]), NOW - 3 * DAY),
    );
    lists.insert(
        shown_key("studio-guid"),
        shown_list("studio-guid", tabs(&[TAB, OTHER]), NOW - 2 * HOUR),
    );
    lists.insert(shown_key(HERE), shown_list(HERE, tabs(&[OTHER]), NOW));
    let shown = shown_elsewhere(&lists, |device| !laptop(device));
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[TAB], NOW - 2 * HOUR);
    assert_eq!(shown[OTHER], NOW - 2 * HOUR);
}

#[test]
fn only_another_computers_list_holds_a_tab() {
    let mut lists = ShownLists::new();
    lists.insert(shown_key(BEFORE), shown_list(BEFORE, tabs(&[TAB]), NOW));
    lists.insert(shown_key(DESK), shown_list(DESK, tabs(&[OTHER]), NOW));
    let shown = shown_elsewhere(&lists, |device| !laptop(device));
    assert!(shown.contains_key(OTHER));
    assert!(!shown.contains_key(TAB));
    assert!(shown_elsewhere(&lists, kept).is_empty());
}

#[test]
fn a_shown_list_and_its_tombstone_never_reach_the_spaces() {
    let mut records = ShownRecords::default();
    let list = shown_list(DESK, tabs(&[TAB]), NOW);
    assert!(records.take(list.id(), Some(&list.encode()), NOW_MS));
    assert!(records.lists().contains_key(&shown_key(DESK)));
    assert_eq!(records.elsewhere(here, &devices(&[HERE, DESK])).len(), 1);

    assert!(records.take(list.id(), None, NOW_MS));
    assert!(records.lists().is_empty());

    let tab = Entity {
        id: Some(format!("{TODAY_PREFIX}{TAB}")),
        kind: Some(Kind::Today),
        ..Entity::default()
    };
    assert!(!records.take(tab.id(), Some(&tab.encode()), NOW_MS));
    assert!(!records.take(tab.id(), None, NOW_MS));
    assert!(records.lists().is_empty());
}

#[test]
fn a_list_taken_is_seen_no_later_than_it_came() {
    let mut records = ShownRecords::default();
    let list = shown_list(DESK, tabs(&[TAB]), NOW + DAY);
    assert!(records.take(list.id(), Some(&list.encode()), NOW_MS + 999));
    assert_eq!(records.lists()[&shown_key(DESK)].seen(), NOW);
}

#[test]
fn writing_puts_and_deletes_through_the_core() {
    let mut records = ShownRecords::default();
    records.load(
        &shown_key(BEFORE),
        shown_list(BEFORE, tabs(&[TAB]), NOW),
        NOW_MS,
    );
    let write = records.plan(HERE, laptop, &devices(&[HERE]), tabs(&[TAB]), true, NOW);
    let put = write.put.clone().expect("a list");
    assert_eq!(write.deleted, [shown_key(BEFORE)]);
    assert_eq!(
        records.write(write),
        [
            (shown_key(BEFORE), None),
            (shown_key(HERE), Some(put.encode()))
        ]
    );
    assert!(records.lists().contains_key(&shown_key(HERE)));
    assert!(!records.lists().contains_key(&shown_key(BEFORE)));
}

#[test]
fn signing_out_deletes_every_list_of_ours_and_ends_once_the_deletes_are_sent() {
    let mut records = ShownRecords::default();
    for device in [HERE, BEFORE, DESK] {
        records.load(
            &shown_key(device),
            shown_list(device, tabs(&[TAB]), NOW),
            NOW_MS,
        );
    }
    let give = records.leave(laptop).expect("lists to delete");
    assert_eq!(give, [(shown_key(HERE), None), (shown_key(BEFORE), None)]);
    assert!(records.leaving());
    assert_eq!(records.lists().len(), 1);

    assert!(!records.applied(|_| true));
    assert!(records.leaving());
    assert!(records.applied(|_| false));
    assert!(!records.leaving());
    assert!(!records.left(), "the timer after finds nothing to end");
}

#[test]
fn signing_out_offline_ends_when_the_timer_does() {
    let mut records = ShownRecords::default();
    records.load(
        &shown_key(HERE),
        shown_list(HERE, tabs(&[TAB]), NOW),
        NOW_MS,
    );
    assert!(records.leave(here).is_some());
    assert!(!records.applied(|_| true));
    assert!(records.leaving());
    assert!(records.left());
    assert!(!records.leaving());
}

#[test]
fn signing_out_with_no_list_of_ours_ends_at_once_and_sync_off_ends_a_leave() {
    let mut records = ShownRecords::default();
    records.load(
        &shown_key(DESK),
        shown_list(DESK, tabs(&[TAB]), NOW),
        NOW_MS,
    );
    assert_eq!(records.leave(laptop), None);
    assert!(!records.leaving());

    records.load(
        &shown_key(HERE),
        shown_list(HERE, tabs(&[TAB]), NOW),
        NOW_MS,
    );
    assert!(records.leave(laptop).is_some());
    assert!(records.leaving());
    assert!(records.clear());
    assert!(!records.leaving());
    assert!(records.lists().is_empty());
    assert!(!records.clear());
}

#[test]
fn a_device_list_heard_after_a_list_came_tells_when_its_computer_left() {
    let mut records = ShownRecords::default();
    let arrived = NOW_MS;
    records.load(
        &shown_key(DESK),
        shown_list(DESK, tabs(&[TAB]), NOW),
        arrived,
    );
    assert!(!records.devices_heard(arrived - 1000, &devices(&[HERE])));
    assert_eq!(records.elsewhere(here, &devices(&[HERE])).len(), 1);
    assert!(records.devices_heard(arrived + 1000, &devices(&[HERE])));
    assert!(records.elsewhere(here, &devices(&[HERE])).is_empty());
    assert!(!records.devices_heard(arrived + 2000, &devices(&[HERE])));
    assert_eq!(records.elsewhere(here, &devices(&[HERE, DESK])).len(), 1);
}
