//! Keep as My Tab (#4462 point 5), as the user does it from a tile's ⋯ menu: the page moves out of
//! the thread into the user's own tabs in the Space they're in, the thread says so in one quiet
//! line, and a later call of the thread's on it is refused with why (KT3). An assistant that asks
//! to take a tab out is refused (KT4). Dragging it back onto the thread's card gives it back. The
//! same for the product's own threads and for an outside app's.

use super::kept::Run;
use super::*;
use crate::agents::keep::{GIVE_TO_USER, KEPT_THEIRS, ONLY_THE_USER};
use crate::agents::runner::Cli;
use crate::agents::task::ilo::IloKind;
use crate::agents::task::{Card, Line, TaskAction};

/// The thread's Space, the first the browser makes, and its pages.
const SPACE: u64 = 100;
const SEATS: u64 = 41;
const MAP: u64 = 43;

fn started(name: &str, cx: &mut TestAppContext) -> (Run, String) {
    let run = Run::new(name, cx);
    let thread = run.start(Cli::Claude, cx);
    let mut tabs = run.browser.tabs.borrow_mut();
    tabs.retain(|(_, space, ..)| *space != SPACE);
    tabs.extend([
        (SEATS, SPACE, "Seats", "https://tickets.example/seats"),
        (MAP, SPACE, "Seat map", "https://seatmap.example/"),
    ]);
    drop(tabs);
    (run, thread)
}

fn act(agents: &Entity<Agents>, key: &str, action: TaskAction, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| _ = agents.task_action(key, action, cx));
    cx.run_until_parked();
}

/// The Space `tab` is in, 0 for none.
fn space_of(browser: &Made, tab: u64) -> u64 {
    (browser.tabs.borrow().iter())
        .find(|each| each.0 == tab)
        .map_or(0, |each| each.1)
}

/// The answer to `agent`'s call of `tool` on `tab`, refused at once or not.
fn refusal(
    agents: &Entity<Agents>,
    agent: &str,
    tool: &str,
    tab: u64,
    cx: &mut TestAppContext,
) -> Option<String> {
    let answer = call(agents, agent, tool, json!({ "tab": tab }), cx);
    cx.run_until_parked();
    (answer.try_recv().ok())
        .filter(|answer| answer.error)
        .map(|answer| answer.text)
}

fn card(agents: &Entity<Agents>, key: &str, cx: &mut TestAppContext) -> Card {
    let cards = agents.read_with(cx, |agents, cx| agents.shown_cards(cx));
    (cards.into_iter().find(|card| card.agent == key)).expect("its card")
}

/// Keep as My Tab moves the page to the top of the user's Space in view, its sound on, and the
/// thread's conversation says so in one quiet line with no button, by the page's title. The log
/// has the user's keep, by its site.
#[gpui::test]
fn keep_as_my_tab_moves_the_page_to_the_users_tabs_and_says_so(cx: &mut TestAppContext) {
    let (run, thread) = started("keep-moves", cx);
    run.browser.user.set(Some(7));
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    assert_eq!(space_of(&run.browser, SEATS), 7);
    assert_eq!(run.browser.tabs.borrow()[0].0, SEATS, "at the top of Today");
    assert!(run.browser.muted.borrow().contains(&(SEATS, false)));
    // The other page stays the thread's.
    assert_eq!(space_of(&run.browser, MAP), SPACE);
    let kept: Vec<_> = (run.talk(&thread, cx).lines.into_iter())
        .filter_map(|line| match line {
            Line::Ilo(line) if matches!(line.kind, IloKind::KeptTab { .. }) => Some(line),
            _ => None,
        })
        .collect();
    let [line] = &kept[..] else {
        panic!("one line of the keep: {kept:?}");
    };
    assert_eq!(
        line.kind,
        IloKind::KeptTab {
            title: "Seats".into()
        }
    );
    assert!(crate::agents::task::ilo::buttons(line).is_empty());
    assert!(
        log(&run.agents, &thread, cx).contains(&(
            "kept".into(),
            "tickets.example".into(),
            "".into()
        )),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
    assert_eq!(card(&run.agents, &thread, cx).kept, [SEATS]);
}

/// Once kept, every call of the thread's on that tab is refused with KT3, never acted on, while
/// its other page is still its own.
#[gpui::test]
fn a_call_on_a_kept_tab_is_refused_as_the_users(cx: &mut TestAppContext) {
    let (run, thread) = started("keep-refuses", cx);
    assert_eq!(refusal(&run.agents, &thread, "read_page", SEATS, cx), None);
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    for tool in ["read_page", "snapshot", "close_tab"] {
        assert_eq!(
            refusal(&run.agents, &thread, tool, SEATS, cx).as_deref(),
            Some(KEPT_THEIRS),
            "{tool}"
        );
    }
    assert_eq!(
        space_of(&run.browser, SEATS),
        1,
        "closed or moved by a refused call"
    );
    assert_eq!(refusal(&run.agents, &thread, "read_page", MAP, cx), None);
}

/// An assistant can't take a tab out of its thread: its give_tab_to_user, which a thread and an
/// outside app both have, is refused with KT4 and moves nothing, and the log has the refusal.
#[gpui::test]
fn only_the_user_takes_a_tab_out_of_a_thread(cx: &mut TestAppContext) {
    let (run, thread) = started("keep-only-user", cx);
    assert_eq!(
        refusal(&run.agents, &thread, GIVE_TO_USER, SEATS, cx).as_deref(),
        Some(ONLY_THE_USER)
    );
    assert_eq!(space_of(&run.browser, SEATS), SPACE);
    assert!(
        log(&run.agents, &thread, cx).contains(&(
            GIVE_TO_USER.into(),
            "".into(),
            ONLY_THE_USER.into()
        )),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
    // Its step says the refusal, once.
    let did = crate::agents::tools::Did {
        tool: GIVE_TO_USER.into(),
        ..Default::default()
    };
    assert_eq!(
        crate::agents::tools::entry_title(&did, true, None),
        ONLY_THE_USER
    );
    assert_eq!(
        crate::agents::tools::refusal_shown(GIVE_TO_USER, ONLY_THE_USER),
        ""
    );
    for agent in [thread.as_str(), "claude-code"] {
        assert!(
            crate::agents::tools::names(agent).contains(&GIVE_TO_USER.to_string()),
            "{agent} has no {GIVE_TO_USER}"
        );
    }
}

/// The way back: the kept tab dragged onto the thread's card is the thread's again, in its Space,
/// and its calls on it go on. Another tab of the user's isn't taken.
#[gpui::test]
fn a_kept_tab_given_back_is_the_threads_again(cx: &mut TestAppContext) {
    let (run, thread) = started("keep-back", cx);
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    act(&run.agents, &thread, TaskAction::GiveBack(10), cx);
    assert_eq!(space_of(&run.browser, 10), 1, "a tab it never had");
    act(&run.agents, &thread, TaskAction::GiveBack(SEATS), cx);
    assert_eq!(space_of(&run.browser, SEATS), SPACE);
    assert_eq!(refusal(&run.agents, &thread, "read_page", SEATS, cx), None);
    assert!(card(&run.agents, &thread, cx).kept.is_empty());
    assert!(
        (log(&run.agents, &thread, cx).iter()).any(|entry| entry.0 == "given"),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
}

/// An outside app's session, as its tile's menu does it: the tab goes to the user's Space, the
/// app's next call on it is refused with KT3, and dragged back it's the session's again.
#[gpui::test]
fn an_outside_apps_tab_is_kept_and_given_back_the_same(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let hello = Event::Hello {
        agent: "claude-code".into(),
        connection: 1,
        client: "claude-code".into(),
    };
    agents.update(cx, |agents, cx| agents.handle(hello, cx));
    assert_eq!(refusal(&agents, "claude-code", "read_page", 20, cx), None);
    let key = agents.read_with(cx, |agents, cx| agents.shown_cards(cx)[0].agent.to_string());
    let space = browser.agent_space("claude-code");
    act(&agents, &key, TaskAction::KeepAsMyTab(20), cx);
    assert_eq!(space_of(&browser, 20), 1);
    assert_eq!(
        refusal(&agents, "claude-code", "read_page", 20, cx).as_deref(),
        Some(KEPT_THEIRS)
    );
    let lines = agents.read_with(cx, |agents, cx| agents.conversation(&key, cx));
    assert!(
        (lines.expect("its conversation").lines.iter()).any(|line| matches!(
            line,
            Line::Ilo(line) if matches!(line.kind, IloKind::KeptTab { .. })
        )),
        "no line of the keep"
    );
    assert_eq!(card(&agents, &key, cx).kept, [20]);
    act(&agents, &key, TaskAction::GiveBack(20), cx);
    assert_eq!(space_of(&browser, 20), space);
    assert_eq!(refusal(&agents, "claude-code", "read_page", 20, cx), None);
    assert_eq!(
        refusal(&agents, "claude-code", GIVE_TO_USER, 20, cx).as_deref(),
        Some(ONLY_THE_USER)
    );
}

/// A private window's Space, which a private thread is asked from (#4465).
#[cfg(header_space_private)]
const PRIVATE: u64 = 9;

/// A thread asked from the private window `PRIVATE`, with its two pages in its Space there.
#[cfg(header_space_private)]
fn started_private(name: &str, cx: &mut TestAppContext) -> (Run, String) {
    let run = Run::new(name, cx);
    run.browser.private.borrow_mut().push(PRIVATE);
    let thread = (run.agents)
        .update(cx, |agents, cx| {
            let tier = crate::agents::tier::Tier::default();
            agents.start_task(Cli::Claude, "Find seats", None, PRIVATE, tier, cx)
        })
        .expect("started");
    let mut tabs = run.browser.tabs.borrow_mut();
    tabs.extend([
        (SEATS, SPACE, "Seats", "https://tickets.example/seats"),
        (MAP, SPACE, "Seat map", "https://seatmap.example/"),
    ]);
    drop(tabs);
    (run, thread)
}

/// The thread's quiet lines of a keep.
#[cfg(header_space_private)]
fn keeps(run: &Run, thread: &str, cx: &mut TestAppContext) -> usize {
    (run.talk(thread, cx).lines.iter())
        .filter(
            |line| matches!(line, Line::Ilo(line) if matches!(line.kind, IloKind::KeptTab { .. })),
        )
        .count()
}

/// A private window's thread's tab, kept, goes into that window's own Space, the one move the core
/// allows out of a private session, and never into a Space of the profile, whose history and
/// cookies it would keep. The thread says so as any does (KT2), its later calls on the tab are
/// refused (KT3), and the assistant still can't take one out itself (KT4). Its card has the tab,
/// for the way back.
#[cfg(header_space_private)]
#[gpui::test]
fn a_private_threads_tab_is_kept_in_its_own_private_window(cx: &mut TestAppContext) {
    let (run, thread) = started_private("keep-private", cx);
    run.browser.user.set(Some(7));
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    assert_eq!(*run.browser.moves.borrow(), [(SEATS, PRIVATE)]);
    assert_eq!(space_of(&run.browser, SEATS), PRIVATE);
    assert_eq!(space_of(&run.browser, MAP), SPACE);
    assert_eq!(keeps(&run, &thread, cx), 1);
    assert!(
        log(&run.agents, &thread, cx).contains(&(
            "kept".into(),
            "tickets.example".into(),
            "".into()
        )),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
    assert_eq!(
        refusal(&run.agents, &thread, "read_page", SEATS, cx).as_deref(),
        Some(KEPT_THEIRS)
    );
    assert_eq!(
        refusal(&run.agents, &thread, GIVE_TO_USER, MAP, cx).as_deref(),
        Some(ONLY_THE_USER)
    );
    assert_eq!(space_of(&run.browser, MAP), SPACE);
    assert_eq!(card(&run.agents, &thread, cx).kept, [SEATS]);
}

/// The way back for a private thread: the kept tab dragged onto its card goes back into the
/// thread's Space in the private session, by the one move the core allows into it, never a give,
/// and its calls on it go on. The log has the give-back as a normal thread's has it. A tab it never
/// had isn't taken.
#[cfg(header_space_private)]
#[gpui::test]
fn a_private_threads_kept_tab_given_back_is_in_its_private_space_again(cx: &mut TestAppContext) {
    let (run, thread) = started_private("keep-private-back", cx);
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    run.browser
        .tabs
        .borrow_mut()
        .push((12, PRIVATE, "Mine", "https://mine.example/"));
    act(&run.agents, &thread, TaskAction::GiveBack(12), cx);
    assert_eq!(space_of(&run.browser, 12), PRIVATE, "a tab it never had");
    act(&run.agents, &thread, TaskAction::GiveBack(SEATS), cx);
    assert_eq!(
        *run.browser.moves.borrow(),
        [(SEATS, PRIVATE), (SEATS, SPACE)]
    );
    assert_eq!(space_of(&run.browser, SEATS), SPACE);
    assert_eq!(refusal(&run.agents, &thread, "read_page", SEATS, cx), None);
    assert!(card(&run.agents, &thread, cx).kept.is_empty());
    assert!(
        log(&run.agents, &thread, cx).contains(&(
            "given".into(),
            "tickets.example".into(),
            "".into()
        )),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
}

/// Where the core refuses the give-back, as once the private session has ended, the tab stays in
/// the user's private window, still kept, the thread's calls on it still refused, and the activity
/// log has the refusal, whose reason is the log's alone.
#[cfg(header_space_private)]
#[gpui::test]
fn a_refused_give_back_leaves_the_tab_in_the_users_private_window(cx: &mut TestAppContext) {
    let (run, thread) = started_private("keep-private-back-refused", cx);
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    run.browser.session_ended.set(true);
    act(&run.agents, &thread, TaskAction::GiveBack(SEATS), cx);
    assert_eq!(space_of(&run.browser, SEATS), PRIVATE);
    assert_eq!(card(&run.agents, &thread, cx).kept, [SEATS]);
    assert_eq!(
        refusal(&run.agents, &thread, "read_page", SEATS, cx).as_deref(),
        Some(KEPT_THEIRS)
    );
    let logged = log(&run.agents, &thread, cx);
    let refused = (logged.iter()).find(|entry| entry.0 == "given" && !entry.2.is_empty());
    let Some((_, site, why)) = refused else {
        panic!("no refused give-back: {logged:?}");
    };
    assert_eq!(site, "tickets.example");
    assert_eq!(crate::agents::tools::refusal_shown("given", why), "");
}

/// Where the core refuses the keep, as once the private session has ended or on an engine without
/// the move, nothing moves: the tab stays the thread's, to act on, the thread says no keep, and
/// the activity log has the refusal.
#[cfg(header_space_private)]
#[gpui::test]
fn a_refused_keep_leaves_the_tab_with_the_private_thread(cx: &mut TestAppContext) {
    let (run, thread) = started_private("keep-private-refused", cx);
    run.browser.session_ended.set(true);
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    assert_eq!(space_of(&run.browser, SEATS), SPACE);
    assert!(!run.browser.muted.borrow().contains(&(SEATS, false)));
    assert_eq!(keeps(&run, &thread, cx), 0);
    assert_eq!(refusal(&run.agents, &thread, "read_page", SEATS, cx), None);
    let logged = log(&run.agents, &thread, cx);
    assert!(
        (logged.iter()).any(|entry| entry.0 == "kept" && !entry.2.is_empty()),
        "{logged:?}"
    );
    assert!(card(&run.agents, &thread, cx).kept.is_empty());
}
