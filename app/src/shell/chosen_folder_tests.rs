//! Add to Folder › New Folder with several rows chosen: where the folder goes (#4168, #4169). Agent path:
//! the same through `bc_folder_create` and `bc_tab_move`, which put a folder and a tab where the
//! agent says, so nothing here needs an agent tool of its own.

use std::collections::HashMap;

use gpui::TestAppContext;

use super::drag::detents::shell_with;
use super::{Folders, Shell};

/// The shell showing `pinned` and `today`, `chosen` chosen and New Folder made from them, and what
/// the browser was asked.
fn new_folder_from(
    cx: &mut TestAppContext,
    pinned: &[u64],
    today: &[u64],
    folders: Folders,
    chosen: &[u64],
) -> Vec<String> {
    let (shell, host) = shell_with(cx, pinned, today, folders);
    shell.update(cx, |shell: &mut Shell, cx| {
        for &row in chosen {
            shell.choose_row(row, cx);
        }
    });
    host.take_edits();
    shell.update(cx, |shell, cx| shell.folder_chosen(cx));
    host.take_edits()
}

/// Chosen tabs in one folder, among its others, make a folder inside that one, where the first of
/// them was, with them in it in their order, and don't leave it for the top of the pinned tabs
/// (#4169, as #690 does for one).
#[gpui::test]
fn a_folder_of_chosen_tabs_in_a_folder_stays_in_it_at_the_first_ones_place(
    cx: &mut TestAppContext,
) {
    let folders = Folders {
        folders: HashMap::from([(5, ("Reading".into(), true))]),
        parents: HashMap::from([(11, 5), (12, 5), (13, 5)]),
        ..Default::default()
    };
    let edits = new_folder_from(cx, &[10, 5, 11, 12, 13], &[], folders, &[12, 13]);
    assert_eq!(
        edits[..3],
        [
            "folder 1001 1 New Folder 5 1",
            "move 12 true 1001 0",
            "move 13 true 1001 1"
        ]
    );
}

/// Tabs from two folders, or a folder's and a top-level one, have no folder in common to make it
/// in, so it goes at the bottom of the pinned tabs, as it has.
#[gpui::test]
fn a_folder_of_tabs_from_two_folders_goes_to_the_bottom(cx: &mut TestAppContext) {
    let folders = Folders {
        folders: HashMap::from([(5, ("Reading".into(), true))]),
        parents: HashMap::from([(11, 5), (12, 5)]),
        ..Default::default()
    };
    let edits = new_folder_from(cx, &[10, 5, 11, 12], &[], folders, &[10, 12]);
    assert_eq!(
        edits[0],
        format!("folder 1001 1 New Folder 0 {}", usize::MAX)
    );
}

/// Several pinned tabs among the others, chosen, make their folder where the first of them was,
/// with them in it in their order; not at the bottom of the pinned tabs.
#[gpui::test]
fn a_folder_of_chosen_pinned_tabs_takes_the_first_ones_place(cx: &mut TestAppContext) {
    let edits = new_folder_from(
        cx,
        &[10, 11, 12, 13, 14],
        &[],
        Folders::default(),
        &[12, 14],
    );
    assert_eq!(
        edits[..3],
        [
            "folder 1001 1 New Folder 0 2",
            "move 12 true 1001 0",
            "move 14 true 1001 1"
        ]
    );
}

/// A Today tab among them, or pinned tabs in different folders, leave the folder at the bottom of
/// the pinned tabs, as a folder of several rows has been.
#[gpui::test]
fn a_folder_of_a_today_tab_and_pinned_ones_goes_to_the_bottom(cx: &mut TestAppContext) {
    let max = usize::MAX;
    let edits = new_folder_from(cx, &[10, 11, 12], &[20], Folders::default(), &[11, 20]);
    assert_eq!(edits[0], format!("folder 1001 1 New Folder 0 {max}"));
}
