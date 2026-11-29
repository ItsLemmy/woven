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
