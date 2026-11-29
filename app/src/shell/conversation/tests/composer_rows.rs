//! The thread's composer, as the user drives it: what each key and paste does in its field.

use super::*;

/// The thread's reply field, with the keyboard, on a conversation of `lines` after what was
/// asked.
fn reply_on(
    lines: Vec<Line>,
    cx: &mut TestAppContext,
) -> (Entity<TextInput>, Rc<Recorder>, &mut VisualTestContext) {
    let (shell, host, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.lines.extend(lines);
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    cx.run_until_parked();
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    host.take();
    (reply, host, cx)
}

fn typed(reply: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    reply.read_with(cx, |reply, _| reply.text().to_string())
}

/// ↑ in an empty field brings back the thread's own messages, newest first, from what was asked
/// on; ↓ goes back towards the newest and past it to the empty field. Words of the user's own
/// keep ↑ and ↓ for the caret, and an input method composing keeps them for its candidates.
#[gpui::test]
fn up_and_down_bring_back_the_threads_own_messages(cx: &mut TestAppContext) {
    let lines = vec![
        Line::You("Only direct".into()),
        Line::Said("Two direct flights.".into()),
        Line::You("The earlier one\nwith a bag".into()),
    ];
    let (reply, _, cx) = reply_on(lines, cx);
    let keys = |key: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        typed(&reply, cx)
    };
    assert_eq!(keys("up", cx), "The earlier one\nwith a bag");
    // A message of two lines: ↑ goes up its rows first, the caret at its end.
    assert_eq!(keys("up", cx), "The earlier one\nwith a bag");
    assert_eq!(keys("up", cx), "Only direct");
    assert_eq!(keys("up", cx), "a flight to Lisbon next Friday");
    assert_eq!(
        keys("up", cx),
        "a flight to Lisbon next Friday",
        "past the first"
    );
    assert_eq!(keys("down", cx), "Only direct");
    assert_eq!(keys("down", cx), "The earlier one\nwith a bag");
    assert_eq!(keys("down", cx), "", "past the newest");
    // One brought back and changed is the user's own words.
    keys("up", cx);
    cx.simulate_input("!");
    assert_eq!(keys("up", cx), "The earlier one\nwith a bag!");
    assert_eq!(
        keys("up", cx),
        "The earlier one\nwith a bag!",
        "an edit was replaced"
    );
    let reply_again = reply.clone();
    cx.update(|window, cx| reply_again.update(cx, |input, cx| input.reset("".into(), window, cx)));
    assert_eq!(keys("up", cx), "The earlier one\nwith a bag");
    cx.update(|window, cx| {
        reply_again.update(cx, |input, cx| {
            input.reset("".into(), window, cx);
            input.replace_and_mark_text_in_range(None, "にほん", None, window, cx)
        })
    });
    assert_eq!(keys("up", cx), "にほん", "↑ while composing was taken");
    assert!(reply.read_with(cx, |input, _| input.composing()));
}

/// The plus under a thread that takes files offers the bar's File or Folder, and what the user
/// picks in the system's panel goes to the thread as theirs: each file, and a folder only where
/// ilo would give it. Under one that takes none the plus is disabled and opens nothing.
#[gpui::test]
fn the_plus_adds_a_folder_or_files_to_a_thread_that_takes_them(cx: &mut TestAppContext) {
    type Shown = Rc<RefCell<Option<Vec<MenuEntry>>>>;
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let shown_menu: Shown = Rc::default();
    let into = shown_menu.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::menu::EntriesMenu(Rc::new(
            move |items, _, _, _, _, _| *into.borrow_mut() = Some(items),
        )))
    });
    for adds_files in [false, true] {
        let talk = Conversation {
            adds_files,
            ..conversation(1)
        };
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let plus = view.read_with(cx, |view, _| view.plus.drawn());
        cx.simulate_click(plus.expect("the plus drawn").center(), Modifiers::none());
        cx.run_until_parked();
        let rows: Option<Vec<String>> = (shown_menu.borrow_mut().take())
            .map(|items| items.iter().map(|item| item.title.to_string()).collect());
        match adds_files {
            false => assert_eq!(rows, None, "a disabled plus opened a menu"),
            true => assert_eq!(
                rows,
                Some(vec![
                    MenuEntry::label(crate::plus::FILE_OR_FOLDER).to_string()
                ])
            ),
        }
    }
    // The panel's answer: a file, and a folder ilo never gives, the disk's root.
    let file = std::env::temp_dir().join(format!("ilo-reply-plus-{}", std::process::id()));
    std::fs::write(&file, "Seat 41A").unwrap();
    host.take();
    let paths = vec![file.clone(), std::path::PathBuf::from("/")];
    view.update(cx, |view, cx| view.added(paths, cx));
    assert_eq!(
        host.take(),
        ["task task-1 AddFiles(Picked { files: 1, folder: false })"]
    );
    // Cancel picks nothing, and nothing goes.
    view.update(cx, |view, cx| view.added(Vec::new(), cx));
    assert!(host.take().is_empty());
    _ = std::fs::remove_file(file);
}

/// The files a thread holds are under its reply field, counted, and its menu lists each by its
/// name, checked: a pick takes that one out of the thread. A thread with none has no such chip.
#[gpui::test]
fn the_files_chip_lists_the_threads_files_and_takes_one_out(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let drawn = |talk: Conversation, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        view.read_with(cx, |view, _| view.files_drawn.get())
    };
    assert!(
        drawn(conversation(1), cx).is_none(),
        "a files chip with none"
    );
    let talk = Conversation {
        files: vec!["notes.txt".into(), "plan.md".into()],
        ..conversation(1)
    };
    let chip = drawn(talk, cx).expect("the files' chip under the reply field");
    host.take();
    cx.simulate_click(chip.center(), Modifiers::none());
    let menu = host
        .menus
        .borrow()
        .last()
        .cloned()
        .expect("the chip's menu");
    let names: Vec<(gpui::SharedString, bool)> =
        vec![("notes.txt".into(), true), ("plan.md".into(), true)];
    assert_eq!(menu, names);
    cx.update(|_, cx| host.choose("plan.md", cx));
    assert_eq!(host.take(), ["task task-1 RemoveFile(1)"]);
}
