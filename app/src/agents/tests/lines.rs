//! ilo's lines of what happened to a ⌘T task (#4086 step 3), each made by the app from the task's
//! own state and read here as its conversation has them: a refusal with its count, a step handed
//! to the user, a tab asked back and a change of access, with their buttons doing what they say.

use super::boxed::sent;
use super::kept::Run;
use super::searches::titles;
use super::*;
use crate::agents::task::ilo::{self, IloButton, IloKind, IloLine};
use crate::agents::task::{Line, TaskAction};
use crate::agents::tier::{Tier, Why};

/// The task's Space, the first the browser makes, and its pages.
const SPACE: u64 = 100;
const PAGES: [(u64, &str, &str); 2] = [
    (41, "Seats", "https://tickets.example/seats"),
    (43, "Sign in", "https://boxoffice.example/sign-in"),
];

fn started(name: &str, pages: usize, cx: &mut TestAppContext) -> (Run, String) {
    let run = Run::new(name, cx);
    let agent = run.start(crate::agents::runner::Cli::Claude, cx);
    let mut tabs = run.browser.tabs.borrow_mut();
    tabs.retain(|(_, space, ..)| *space != SPACE);
    tabs.extend((PAGES.iter().take(pages)).map(|&(tab, title, url)| (tab, SPACE, title, url)));
    drop(tabs);
    (run, agent)
}

/// ilo's lines in the task's conversation, in its order.
fn lines(run: &Run, agent: &str, cx: &mut TestAppContext) -> Vec<IloLine> {
    (run.talk(agent, cx).lines.into_iter())
        .filter_map(|line| match line {
            Line::Ilo(line) => Some(line),
            _ => None,
        })
        .collect()
}

fn act(run: &Run, agent: &str, action: TaskAction, cx: &mut TestAppContext) {
    (run.agents).update(cx, |agents, cx| _ = agents.task_action(agent, action, cx));
    cx.run_until_parked();
}

/// A refusal is ilo's line with its count, the same refusal again counting on it; a change of
/// access is a line of its own, which settles the refusals before it. Its step up is the one that
/// lets the act through, as only the user's press sets a task's access.
#[gpui::test]
fn a_refusal_counts_on_its_line_and_a_change_of_access_settles_it(cx: &mut TestAppContext) {
    let (run, agent) = started("refusal", 1, cx);
    let tab = PAGES[0].0;
    let answer = call(&run.agents, &agent, "snapshot", json!({ "tab": tab }), cx);
    assert!(!page_done(&run.agents, &run.browser, answer, shop_tree(), cx).error);
    (run.agents).update(cx, |agents, cx| agents.set_tier(&agent, Tier::Look, cx));
    let click = || json!({ "ref": "e1", "tab": tab });
    for _ in 0..2 {
        let refused = call(&run.agents, &agent, "click", click(), cx);
        assert!(refused.try_recv().expect("not refused at once").error);
    }
    let [changed, stopped] = &lines(&run, &agent, cx)[..] else {
        panic!("{:?}", lines(&run, &agent, cx));
    };
    assert_eq!(
        changed.kind,
        IloKind::TierChanged {
            from: Tier::Work,
            to: Tier::Look
        }
    );
    assert!(ilo::buttons(changed).is_empty());
    let IloKind::Stopped {
        tab: at,
        why,
        tier,
        count,
        ..
    } = &stopped.kind
    else {
        panic!("{stopped:?}");
    };
    assert_eq!((*at, *why, *tier, *count), (tab, Why::Act, Tier::Look, 2));
    assert_eq!(
        ilo::buttons(stopped),
        [IloButton::ShowPage, IloButton::Raise(Tier::Work)]
    );

    (run.agents).update(cx, |agents, cx| agents.set_tier(&agent, Tier::Work, cx));
    let after = lines(&run, &agent, cx);
    assert_eq!(after.len(), 3, "{after:?}");
    assert!(after[1].settled, "the refusal still offers its step up");
    assert_eq!(
        after[2].kind,
        IloKind::TierChanged {
            from: Tier::Look,
            to: Tier::Work
        }
    );
}

/// The thread's hand_off returns at once, which is #4363's: the tab is the user's until it's told
/// otherwise, and calls on it are refused meanwhile.
#[track_caller]
pub(super) fn returned_at_once(handed: mpsc::Receiver<ToolResult>, tab: u64) {
    let now = handed.try_recv().expect("the hand-off waited");
    assert!(!now.error, "{}", now.text);
    assert!(
        now.text
            .starts_with(&format!("Tab {tab} is the user's now")),
        "{}",
        now.text
    );
}

/// What Hand Back tells an agent of `tab`.
fn handed_back(tab: u64) -> String {
    format!("The user handed tab {tab} back. Take a snapshot to see where it is now.")
}

/// A step handed to the user is its tab's line, with Not Now and no Hand Back, and the page named
/// only among several (O1). The thread's hand_off returns at once and a call on its tab waits on
/// the user meanwhile: it's refused. The user's reply ends the step, as the page moving past it
/// does (#4462): the tab is the thread's again and the line keeps its words without its button.
#[gpui::test]
fn a_step_handed_over_is_its_tabs_line_until_the_user_replies(cx: &mut TestAppContext) {
    let (run, agent) = started("yours", 1, cx);
    let tab = PAGES[0].0;
    let reason = json!({ "tab": tab, "reason": "Sign in, please." });
    let handed = call(&run.agents, &agent, "hand_off", reason, cx);
    returned_at_once(handed, tab);
    let [line] = &lines(&run, &agent, cx)[..] else {
        panic!("{:?}", lines(&run, &agent, cx));
    };
    assert_eq!(line.kind, IloKind::Yours { tab, site: None });
    assert_eq!(ilo::drawn(line, None), [IloButton::NotNow]);
    let refused = call(&run.agents, &agent, "snapshot", json!({ "tab": tab }), cx);
    assert!(
        refused.recv().unwrap().error,
        "it acted while the user's step waited"
    );

    (run.agents).update(cx, |agents, cx| agents.reply(&agent, "Signed in.", cx));
    cx.run_until_parked();
    assert!(
        !run.browser.held.borrow().contains(&tab),
        "the reply left the tab with the user"
    );
    let [line] = &lines(&run, &agent, cx)[..] else {
        panic!("{:?}", lines(&run, &agent, cx));
    };
    assert!(line.settled, "its button stayed once the user replied");
}

/// O1 and O2 on the real path: with two pages the step's line names its site, and offers Show
/// Page until that page is beside the conversation.
#[gpui::test]
fn a_step_on_one_of_two_pages_names_its_site(cx: &mut TestAppContext) {
    let (run, agent) = started("two-pages", 2, cx);
    let tab = PAGES[1].0;
    let reason = json!({ "tab": tab, "reason": "Sign in, please." });
    let _handed = call(&run.agents, &agent, "hand_off", reason, cx);
    let [line] = &lines(&run, &agent, cx)[..] else {
        panic!("{:?}", lines(&run, &agent, cx));
    };
    let site = Some("boxoffice.example".into());
    assert_eq!(line.kind, IloKind::Yours { tab, site });
    assert_eq!(
        ilo::drawn(line, Some(PAGES[0].0)),
        [IloButton::ShowPage, IloButton::NotNow]
    );
    assert_eq!(ilo::drawn(line, Some(tab)), [IloButton::NotNow]);
    // With no page in the area, the step's page opens by itself (i), and nothing hands it back.
    assert_eq!(ilo::drawn(line, None), [IloButton::NotNow]);
}

/// A hand-off whose page moved past the sign-in tells the thread what Hand Back does, and
/// nothing of the page (#4361, #4363).
#[gpui::test]
fn a_page_that_moved_on_tells_the_thread_as_hand_back_does(cx: &mut TestAppContext) {
    let (run, agent) = started("moved-on", 1, cx);
    let tab = PAGES[0].0;
    let reason = json!({ "tab": tab, "reason": "Sign in, please." });
    returned_at_once(call(&run.agents, &agent, "hand_off", reason, cx), tab);
    // As the server says once the answer went out, which ends the hand-off's step.
    let answered = Event::Answered {
        agent: agent.clone(),
        id: 0,
        at: std::time::Instant::now(),
        error: None,
        kind: None,
        image: None,
        notes: None,
    };
    (run.agents).update(cx, |agents, cx| agents.handle(answered, cx));
    let page = crate::agents::HeldPage {
        document: 2,
        ..Default::default()
    };
    (run.agents).update(cx, |agents, cx| agents.held_page(tab, page, cx));
    cx.run_until_parked();
    assert_eq!(sent(&run, 1, 2)[1], handed_back(tab));
    assert!(!run.browser.held.borrow().contains(&tab));
    // Its trace says the step went on, after the hand-off's (HB2), and its log the tab came back
    // (HB1); neither that the user finished.
    let steps = titles(&run, &agent, cx);
    assert_eq!(
        steps[steps.len() - 2..],
        [
            "Handed you tickets.example",
            "Took tickets.example back when the page moved on"
        ]
    );
    let logged = (run.agents).read_with(cx, |agents, _| {
        (agents.activity(&agent)).any(|entry| entry.action == crate::agents::tools::MOVED_ON)
    });
    assert!(logged, "the log doesn't say the tab came back");
    assert_eq!(
        crate::agents::tools::describe(crate::agents::tools::MOVED_ON),
        "Took the tab back when the page moved on"
    );
}

/// A thread's sign-in, handed to the user, ends as they sign in (#4520): the sign-in's page keeps
/// the tab theirs and tells the thread nothing, and the page they go on to, with no password,
/// code or CAPTCHA, gives the tab back, tells the thread what Hand Back does and logs it.
#[gpui::test]
fn a_threads_hand_off_ends_as_the_user_signs_in(cx: &mut TestAppContext) {
    let (run, agent) = started("signs-in", 1, cx);
    let tab = PAGES[0].0;
    let reason = json!({ "tab": tab, "reason": "Sign in, please." });
    returned_at_once(call(&run.agents, &agent, "hand_off", reason, cx), tab);
    let answered = Event::Answered {
        agent: agent.clone(),
        id: 0,
        at: std::time::Instant::now(),
        error: None,
        kind: None,
        image: None,
        notes: None,
    };
    (run.agents).update(cx, |agents, cx| agents.handle(answered, cx));
    let moved_on = |run: &Run, cx: &mut TestAppContext| {
        (run.agents).read_with(cx, |agents, _| {
            (agents.activity(&agent)).any(|entry| entry.action == crate::agents::tools::MOVED_ON)
        })
    };

    let sign_in = crate::agents::HeldPage {
        document: 2,
        password: true,
        ..Default::default()
    };
    super::holds::core_read(&run.agents, tab, sign_in, cx);
    assert!(
        run.browser.held.borrow().contains(&tab),
        "the sign-in ended it"
    );
    assert!(
        !moved_on(&run, cx),
        "the log says the sign-in's page moved on"
    );

    let signed_in = crate::agents::HeldPage {
        document: 3,
        ..Default::default()
    };
    super::holds::core_read(&run.agents, tab, signed_in, cx);
    assert_eq!(sent(&run, 1, 2)[1], handed_back(tab));
    assert!(
        !run.browser.held.borrow().contains(&tab),
        "the core still holds it"
    );
    assert!(moved_on(&run, cx), "the log doesn't say the tab came back");
}

/// A thread's upload ends as the user chooses its file through the page's own Choose File…
/// (#4520): its call, which waits on the user as an outside app's does, hears what Hand Back tells
/// it, the tab is the thread's again and the log says it was handed back.
#[gpui::test]
fn a_threads_upload_ends_as_the_user_chooses_a_file(cx: &mut TestAppContext) {
    let (run, agent) = started("uploads", 1, cx);
    let tab = PAGES[0].0;
    let answer = call(&run.agents, &agent, "snapshot", json!({ "tab": tab }), cx);
    let tree = super::uploads::form_tree();
    assert!(!page_done(&run.agents, &run.browser, answer, tree, cx).error);
    let upload = json!({ "tab": tab, "ref": "e1" });
    let upload = call(&run.agents, &agent, "upload", upload, cx);
    let request = run.browser.pages.borrow().last().unwrap().1;
    let field = json!({ "field": 7.0, "label": "Résumé", "site": "tickets.example" });
    (run.agents).update(cx, |agents, cx| {
        agents.page_done(request, field.to_string(), None, cx)
    });
    assert!(upload.try_recv().is_err(), "it answered before the user");
    assert!(
        run.browser.held.borrow().contains(&tab),
        "the tab isn't the user's"
    );

    super::uploads::files_chosen(&run.agents, tab, cx);
    let back = upload
        .try_recv()
        .expect("the upload still waits on a chosen file");
    assert_eq!(back.text, handed_back(tab));
    assert!(
        !run.browser.held.borrow().contains(&tab),
        "the core still holds it"
    );
    let logged = (run.agents).read_with(cx, |agents, _| {
        (agents.activity(&agent)).any(|entry| entry.action == "handed back")
    });
    assert!(logged, "the log doesn't say the tab came back");
}

/// Not Now leaves the tab the user's and tells the thread they won't do the step now; its line
/// settles.
#[gpui::test]
fn not_now_keeps_the_tab_and_answers_the_wait(cx: &mut TestAppContext) {
    let (run, agent) = started("not-now", 1, cx);
    let tab = PAGES[0].0;
    let reason = json!({ "tab": tab, "reason": "Sign in, please." });
    returned_at_once(call(&run.agents, &agent, "hand_off", reason, cx), tab);
    let key = lines(&run, &agent, cx)[0].key;
    act(&run, &agent, TaskAction::NotNow(key), cx);
    let told = &sent(&run, 1, 2)[1];
    assert!(told.contains("won't do the step"), "{told}");
    assert!(
        run.browser.held.borrow().contains(&tab),
        "the tab went back"
    );
    assert!(lines(&run, &agent, cx)[0].settled);
}

/// An agent asking for a tab the user kept after its hand-off is ilo's line, with Not Now; Not Now
/// keeps the tab as Keep did, and the user's reply gives it back (#4462).
#[gpui::test]
fn a_tab_asked_back_is_its_own_line(cx: &mut TestAppContext) {
    let (run, agent) = started("tab-back", 1, cx);
    let tab = PAGES[0].0;
    let ask = || json!({ "tab": tab, "reason": "To pick the seats." });
    let reason = json!({ "tab": tab, "reason": "Sign in, please." });
    returned_at_once(call(&run.agents, &agent, "hand_off", reason, cx), tab);
    let handed = lines(&run, &agent, cx)[0].key;
    act(&run, &agent, TaskAction::NotNow(handed), cx);
    let asked = call(&run.agents, &agent, "ask_for_tab", ask(), cx);
    let [_, line] = &lines(&run, &agent, cx)[..] else {
        panic!("{:?}", lines(&run, &agent, cx));
    };
    assert_eq!(line.kind, IloKind::TabBack { tab });
    assert_eq!(ilo::buttons(line), [IloButton::NotNow]);
    act(&run, &agent, TaskAction::NotNow(line.key), cx);
    let kept = asked.recv().unwrap();
    assert!(kept.error && kept.text.contains("keeps tab"), "{kept:?}");
    assert!(run.browser.held.borrow().contains(&tab));

    let asked = call(&run.agents, &agent, "ask_for_tab", ask(), cx);
    let shown = lines(&run, &agent, cx);
    assert_eq!(shown.len(), 3, "{shown:?}");
    (run.agents).update(cx, |agents, cx| agents.reply(&agent, "Take it.", cx));
    assert!(!asked.recv().unwrap().error);
    assert!(!run.browser.held.borrow().contains(&tab));
    assert!(lines(&run, &agent, cx).iter().all(|line| line.settled));
}

/// An ended task's lines keep their words and offer nothing: there's nothing left to hand back.
#[gpui::test]
fn an_ended_tasks_lines_have_no_buttons(cx: &mut TestAppContext) {
    let (run, agent) = started("ended", 1, cx);
    let tab = PAGES[0].0;
    let reason = json!({ "tab": tab, "reason": "Sign in, please." });
    let _handed = call(&run.agents, &agent, "hand_off", reason, cx);
    act(&run, &agent, TaskAction::Stop, cx);
    let shown = lines(&run, &agent, cx);
    assert!(
        (shown.iter()).any(|line| matches!(line.kind, IloKind::Yours { .. })),
        "{shown:?}"
    );
    assert!(
        shown.iter().all(|line| ilo::buttons(line).is_empty()),
        "{shown:?}"
    );
}
