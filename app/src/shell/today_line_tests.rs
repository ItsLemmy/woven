use super::task_cards::{Form, Placed};
use super::{Slot, TODAY_GAP, slots};

fn thread() -> Placed {
    Placed {
        agent: "agent".into(),
        n: 1,
        above: None,
        lead: None,
        form: Form::Rest,
        room: 50.,
    }
}

fn divider(pinned: &[u64], today: &[u64], cards: &[(usize, u64, f32)]) -> bool {
    slots(0., pinned, &[], today, cards).contains_key(&Slot::Divider)
}

#[test]
fn the_line_stands_between_pinned_rows_and_today_tabs() {
    assert!(divider(&[1, 2], &[3], &[]));
    assert!(divider(&[], &[3], &[]));
}

#[test]
fn the_line_stands_over_threads_when_no_tab_is_open_today() {
    let cards = super::task_cards::blocks(&[thread()], &[]);
    assert!(divider(&[1, 2], &[], &cards));
    assert!(divider(&[], &[], &cards));
}

#[test]
fn a_space_with_nothing_today_has_no_line() {
    assert!(!divider(&[1, 2], &[], &[]));
    assert!(!divider(&[], &[], &[]));
}

#[test]
fn the_line_takes_its_gap_above_the_new_tab_row() {
    let with = slots(0., &[1], &[], &[3], &[]);
    let without = slots(0., &[1], &[], &[], &[]);
    assert_eq!(with[&Slot::NewTab] - without[&Slot::NewTab], TODAY_GAP);
}
