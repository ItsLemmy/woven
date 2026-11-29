//! A tab the user picks in a thread's reply (#4403): its address goes with that message, as a
//! start's pages do (`with_added`), whether the message waits for the turn or is steered into it;
//! the thread opens a copy of its own, never the user's tab; the message's chip is the record, and
//! the log counts it. A message with no pick gives no page.

use super::kept::{Run, beside};
use super::*;
use crate::agents::runner::{Cli, Out};
use crate::agents::task::{Line, PickedPage, TaskAction, with_added};
use crate::agents::tools::{self, REPLIED};

/// The user's tab picked, beside the user's Wikipedia tab (10) in Space 1.
const PARKS: &str = "https://www.atlas.example/parks";

fn parks() -> PickedPage {
    PickedPage {
        url: PARKS.into(),
        title: "Parks".into(),
        site: "atlas.example".into(),
    }
}

/// What the assistant is given for `text` with the parks picked: a start's pages' words.
fn with_parks(text: &str) -> String {
    with_added(text.into(), &[PARKS.into()])
}

/// The user picks the parks in the reply's add menu, then sends `text`.
fn reply_with_parks(run: &Run, agent: &str, text: &str, cx: &mut TestAppContext) {
    (run.agents).update(cx, |agents, cx| {
        agents.task_action(agent, TaskAction::Pages(vec![parks()]), cx);
        agents.reply(agent, text, cx)
    });
}

fn reply(run: &Run, agent: &str, text: &str, cx: &mut TestAppContext) {
    (run.agents).update(cx, |agents, cx| agents.reply(agent, text, cx));
}

/// The lines the stand-in's first run read, once it has `count`, as written.
fn read(run: &Run, count: usize) -> Vec<Value> {
    let path = beside(&run.program, "in.1");
    for _ in 0..500 {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if text.lines().count() >= count && text.ends_with('\n') {
            return (text.lines())
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the run wasn't sent {count} lines");
}

/// The words of each user's message the run read, in order.
fn messages(run: &Run, count: usize) -> Vec<String> {
    (read(run, count).into_iter())
        .filter_map(|line| Some(line["message"]["content"].as_str()?.to_string()))
        .collect()
}

/// The tabs in the thread's own Space.
fn its_tabs(run: &Run, thread: &str) -> Vec<u64> {
    let space = run.browser.agent_space(thread);
    (run.browser.tabs.borrow().iter())
        .filter(|tab| tab.1 == space)
        .map(|tab| tab.0)
        .collect()
}

/// A tab picked in a reply that waits for the turn goes with it as its address, after its words,
/// and the next message, with no pick, has none; the message's chip and the log say so.
#[gpui::test]
fn a_tab_picked_in_a_queued_reply_goes_with_it_and_no_other(cx: &mut TestAppContext) {
    let run = Run::new("reply-tabs-queued", cx);
    let agent = run.start(Cli::Claude, cx);
    run.ran(1);
    reply_with_parks(&run, &agent, "Also these parks", cx);
    let queued =
        (run.agents).read_with(cx, |agents, _| agents.task(&agent).unwrap().queued.clone());
    assert_eq!(queued.len(), 1, "it waits for the turn");
    assert_eq!(queued[0].pages, [parks()]);
    run.said(&agent, Out::Ended(None), cx);
    assert_eq!(messages(&run, 2)[1], with_parks("Also these parks"));

    reply(&run, &agent, "And the trains", cx);
    run.said(&agent, Out::Ended(None), cx);
    assert_eq!(
        messages(&run, 3)[2],
        "And the trains",
        "a tab nobody picked went"
    );

    // The message shows the tab's chip, the record that it was given.
    let chips: Vec<(String, Vec<String>)> = (run.talk(&agent, cx).lines.into_iter())
        .filter_map(|line| match line {
            Line::You(text, chips) => Some((
                text.to_string(),
                chips.iter().map(|chip| chip.title.to_string()).collect(),
            )),
            _ => None,
        })
        .collect();
    assert!(
        chips.contains(&("Also these parks".into(), vec!["Parks".into()])),
        "{chips:?}"
    );
    assert!(
        chips.contains(&("And the trains".into(), Vec::new())),
        "{chips:?}"
    );
    // The log counts it, as a start's entry counts its pages, with no address.
    let logged: Vec<String> = (run.agents).read_with(cx, |agents, _| {
        (agents.activity(&agent))
            .filter(|entry| entry.action.as_ref() == REPLIED)
            .map(|entry| {
                assert!(entry.site.is_empty() && entry.url.is_empty());
                let did = tools::Did {
                    tool: entry.action.to_string(),
                    target: entry.target.to_string(),
                    ..Default::default()
                };
                tools::entry_title(&did, false, None)
            })
            .collect()
    });
    // Newest first: the reply with none picked has the entry a reply to a thread at rest has.
    assert_eq!(logged, ["You replied", "You replied · 1 page"]);
}

/// A tab picked in a reply steered into the turn goes with it; the thread opens a copy of its own
/// from the address, never the user's tab, which stays where it was.
#[gpui::test]
fn a_tab_picked_in_a_steer_goes_with_it_and_the_thread_opens_its_own(cx: &mut TestAppContext) {
    let run = Run::new("reply-tabs-steer", cx);
    let agent = run.start(Cli::Claude, cx);
    run.ran(1);
    run.browser.tabs.borrow_mut().push((11, 1, "Parks", PARKS));
    let own = its_tabs(&run, &agent);
    (run.agents).update(cx, |agents, cx| agents.set_goes_in_now(true, cx));
    reply_with_parks(&run, &agent, "Look at these parks too", cx);
    let lines = read(&run, 3);
    assert_eq!(lines[1]["request"]["subtype"], json!("interrupt"));
    assert_eq!(
        lines[2]["message"]["content"],
        json!(with_parks("Look at these parks too"))
    );
    assert_eq!(its_tabs(&run, &agent), own, "a reply opened or moved a tab");

    reply(&run, &agent, "And the trains", cx);
    assert_eq!(messages(&run, 5).last().unwrap(), "And the trains");

    // The answer waits for the page to load; the tab is there before.
    let _opening = call(&run.agents, &agent, "open_tab", json!({ "url": PARKS }), cx);
    cx.run_until_parked();
    let now = its_tabs(&run, &agent);
    assert_eq!(now.len(), own.len() + 1, "no copy of its own");
    assert!(!now.contains(&11), "the thread took the user's tab");
    let users = run
        .browser
        .tabs
        .borrow()
        .iter()
        .find(|tab| tab.0 == 11)
        .map(|tab| tab.1);
    assert_eq!(users, Some(1), "the user's tab left their Space");
}
