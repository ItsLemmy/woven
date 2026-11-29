//! The ways back for a tab the user kept from an outside app (#4520), as the user takes them: the
//! app's ask_for_tab on it again puts up its line, whose Allow gives the tab back, and a drag onto
//! the app's card gives back a tab kept from it, never another of the user's. Each way back is in
//! the activity log as given. And the browser's own sign-in step says what the user does and that
//! the assistant continues after, by the step's kind (HO1–HO3).

use super::*;
use crate::agents::task::ilo::{self, IloButton, IloKind, IloLine};
use crate::agents::task::{Line, TaskAction};

/// Claude Code's session, which its first call starts: the key of its card.
fn session(agents: &Entity<Agents>, cx: &mut TestAppContext) -> String {
    let hello = Event::Hello {
        agent: "claude-code".into(),
        connection: 1,
        client: "claude-code".into(),
    };
    agents.update(cx, |agents, cx| agents.handle(hello, cx));
    let _read = call(agents, "claude-code", "read_page", json!({ "tab": 20 }), cx);
    cx.run_until_parked();
    agents.read_with(cx, |agents, cx| agents.shown_cards(cx)[0].agent.to_string())
}

fn act(agents: &Entity<Agents>, key: &str, action: TaskAction, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| _ = agents.task_action(key, action, cx));
    cx.run_until_parked();
}

/// The line asking for `tab` back, standing in the session's conversation.
fn asked_line(agents: &Entity<Agents>, key: &str, tab: u64, cx: &mut TestAppContext) -> IloLine {
    let talk = agents.read_with(cx, |agents, cx| agents.conversation(key, cx));
    (talk.expect("its conversation").lines.into_iter())
        .find_map(|line| match line {
            Line::Ilo(line) if line.kind == IloKind::TabBack { tab } && !line.settled => Some(line),
            _ => None,
        })
        .expect("no line asks for the tab back")
}

fn ask_back(
    agents: &Entity<Agents>,
    tab: u64,
    cx: &mut TestAppContext,
) -> mpsc::Receiver<ToolResult> {
    let reason = json!({ "tab": tab, "reason": "To finish the order" });
    let asked = call(agents, "claude-code", "ask_for_tab", reason, cx);
    cx.run_until_parked();
    asked
}

/// Whether `tool` on `tab` is refused at once.
fn refused(agents: &Entity<Agents>, tool: &str, tab: u64, cx: &mut TestAppContext) -> bool {
    let answer = call(agents, "claude-code", tool, json!({ "tab": tab }), cx);
    cx.run_until_parked();
    answer.try_recv().is_ok_and(|answer| answer.error)
}

fn space_of(browser: &Made, tab: u64) -> u64 {
    (browser.tabs.borrow().iter())
        .find(|each| each.0 == tab)
        .map_or(0, |each| each.1)
}

fn given(agents: &Entity<Agents>, cx: &mut TestAppContext) -> usize {
    (log(agents, "claude-code", cx).iter())
        .filter(|entry| entry.0 == "given")
        .count()
}

/// The app's hand_off of `tab`, whose call waits on the user.
fn hand_off(
    agents: &Entity<Agents>,
    tab: u64,
    cx: &mut TestAppContext,
) -> mpsc::Receiver<ToolResult> {
    let reason = json!({ "tab": tab, "reason": "Sign in, please." });
    let handed = call(agents, "claude-code", "hand_off", reason, cx);
    cx.run_until_parked();
    handed
}

/// The line of the step on `tab` the app handed the user, standing in its conversation.
fn step_line(agents: &Entity<Agents>, key: &str, tab: u64, cx: &mut TestAppContext) -> IloLine {
    let talk = agents.read_with(cx, |agents, cx| agents.conversation(key, cx));
    (talk.expect("its conversation").lines.into_iter())
        .find_map(|line| match line {
            Line::Ilo(line)
                if matches!(line.kind, IloKind::Yours { tab: at, .. } if at == tab)
                    && !line.settled =>
            {
                Some(line)
            }
            _ => None,
        })
        .expect("no line hands the user the step")
}

/// How many quiet lines say the user kept a tab as theirs (KT2).
fn kept_lines(agents: &Entity<Agents>, key: &str, cx: &mut TestAppContext) -> usize {
    let talk = agents.read_with(cx, |agents, cx| agents.conversation(key, cx));
    (talk.expect("its conversation").lines.iter())
        .filter(
            |line| matches!(line, Line::Ilo(line) if matches!(line.kind, IloKind::KeptTab { .. })),
        )
        .count()
}

fn kept_on_card(agents: &Entity<Agents>, cx: &mut TestAppContext) -> Vec<u64> {
    agents.read_with(cx, |agents, cx| agents.shown_cards(cx)[0].kept.clone())
}

/// Not Now on the app's hand-off keeps the tab as the user's, as Keep as My Tab does: it moves
/// into the user's Space in view, the conversation says so in KT2's quiet line, the log has the
/// keep, and the app's calls on it are refused. A drag onto the app's card gives it back, out of
/// the core's hold too.
#[gpui::test]
fn not_now_on_a_hand_off_moves_the_tab_into_the_users_space(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let key = session(&agents, cx);
    let space = browser.agent_space("claude-code");
    let handed = hand_off(&agents, 20, cx);
    let line = step_line(&agents, &key, 20, cx);
    act(&agents, &key, TaskAction::NotNow(line.key), cx);
    let answer = handed
        .try_recv()
        .expect("Not Now didn't answer the hand-off");
    assert!(answer.error, "{answer:?}");
    assert_eq!(space_of(&browser, 20), 1, "it stayed in the app's Space");
    assert_eq!(kept_lines(&agents, &key, cx), 1);
    assert_eq!(kept_on_card(&agents, cx), [20]);
    let kept = (log(&agents, "claude-code", cx).iter())
        .filter(|entry| entry.0 == "kept")
        .count();
    assert_eq!(kept, 1, "{:?}", log(&agents, "claude-code", cx));
    assert!(refused(&agents, "read_page", 20, cx));

    act(&agents, &key, TaskAction::GiveBack(20), cx);
    assert_eq!(space_of(&browser, 20), space);
    assert!(browser.held.borrow().is_empty(), "the core still holds it");
    assert!(kept_on_card(&agents, cx).is_empty());
    assert_eq!(given(&agents, cx), 1);
    assert!(!refused(&agents, "read_page", 20, cx));

    // Not Now on a hand-off again, and the app's ask with the user's Allow gives it back too.
    let _handed = hand_off(&agents, 20, cx);
    let line = step_line(&agents, &key, 20, cx);
    act(&agents, &key, TaskAction::NotNow(line.key), cx);
    assert_eq!(space_of(&browser, 20), 1);
    let asked = ask_back(&agents, 20, cx);
    let line = asked_line(&agents, &key, 20, cx);
    act(&agents, &key, TaskAction::Allow(line.key), cx);
    assert!(!asked.try_recv().expect("Allow didn't answer").error);
    assert_eq!(space_of(&browser, 20), space);
    assert!(browser.held.borrow().is_empty(), "the core still holds it");
    assert_eq!(given(&agents, cx), 2);
    assert!(!refused(&agents, "read_page", 20, cx));
}

/// Not Now on the app's ask for a tab it handed the user keeps it as theirs too, moved into the
/// user's Space with KT2's line, and once: the ask's own entry is the keep. The app's ask_for_tab
/// on it again puts up its line with Allow first, and Allow gives the tab back into the app's
/// Space, answers the ask and logs it as given. The app's calls on the tab go on.
#[gpui::test]
fn allow_on_the_ask_again_gives_a_kept_tab_back(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let key = session(&agents, cx);
    let space = browser.agent_space("claude-code");
    put_off(&agents, "claude-code", 20, cx);
    let asked = ask_back(&agents, 20, cx);
    let line = asked_line(&agents, &key, 20, cx);
    act(&agents, &key, TaskAction::NotNow(line.key), cx);
    let kept = asked.try_recv().expect("Not Now didn't answer the ask");
    assert!(kept.error, "{kept:?}");
    assert_eq!(space_of(&browser, 20), 1, "it stayed in the app's Space");
    assert_eq!(kept_lines(&agents, &key, cx), 1);
    let keeps = (log(&agents, "claude-code", cx).iter())
        .filter(|entry| entry.0 == "kept")
        .count();
    assert_eq!(keeps, 1, "{:?}", log(&agents, "claude-code", cx));
    assert!(refused(&agents, "read_page", 20, cx));

    let asked = ask_back(&agents, 20, cx);
    let line = asked_line(&agents, &key, 20, cx);
    assert_eq!(ilo::buttons(&line), [IloButton::Allow, IloButton::NotNow]);
    act(&agents, &key, TaskAction::Allow(line.key), cx);
    let back = asked.try_recv().expect("Allow didn't answer the ask");
    assert!(
        !back.error && back.text.starts_with("The user handed tab 20 back."),
        "{back:?}"
    );
    assert_eq!(space_of(&browser, 20), space);
    assert!(browser.held.borrow().is_empty(), "the core still holds it");
    assert_eq!(
        given(&agents, cx),
        1,
        "{:?}",
        log(&agents, "claude-code", cx)
    );
    assert!(!refused(&agents, "read_page", 20, cx));
}

/// Where the core refuses the move, as it does out of a private thread's Space, Not Now leaves
/// the tab the app's, in its Space and held from it as before, with no KT2 line and nothing on
/// the card, and the refusal is in the log.
#[gpui::test]
fn a_refused_move_leaves_the_tab_with_the_app(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let key = session(&agents, cx);
    let space = browser.agent_space("claude-code");
    browser.off_the_record.borrow_mut().push(space);
    let _handed = hand_off(&agents, 20, cx);
    let line = step_line(&agents, &key, 20, cx);
    crate::heard::listen();
    act(&agents, &key, TaskAction::NotNow(line.key), cx);
    let lines = crate::heard::take();
    assert_eq!(space_of(&browser, 20), space);
    let life = agents.read_with(cx, |agents, _| agents.held.get(&20).map(Held::life));
    assert_eq!(life, Some(held::Life::Held), "the user no longer holds it");
    assert_eq!(kept_lines(&agents, &key, cx), 0);
    assert!(kept_on_card(&agents, cx).is_empty());
    assert!(
        (lines.iter()).any(|line| line.contains("keeps 20") && line.contains("refused")),
        "{lines:?}"
    );
    assert!(
        !log(&agents, "claude-code", cx)
            .iter()
            .any(|entry| entry.0 == "kept")
    );
}

/// A page asking for the user's passkey says whose and that the assistant, by its display name,
/// continues once they're in (HO4).
#[gpui::test]
fn a_passkey_step_says_ho4(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    passkey(&agents, &browser, "claude-code", 20, cx);
    let status = agents.read_with(cx, |agents, _| agents.status());
    let why = &status[0].held[0].1;
    assert_eq!(
        why.as_ref(),
        "example.com asks for your passkey. Claude Code continues once you're in."
    );
}

/// A tab the user kept with Keep as My Tab: the app's ask_for_tab on it is its line too, where
/// Not Now keeps it the user's and the ask can come again; Allow then gives it back into the
/// app's Space, logged as given.
#[gpui::test]
fn allow_gives_back_a_tab_kept_as_the_users(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let key = session(&agents, cx);
    let space = browser.agent_space("claude-code");
    act(&agents, &key, TaskAction::KeepAsMyTab(20), cx);
    assert_eq!(space_of(&browser, 20), 1);

    let asked = ask_back(&agents, 20, cx);
    let line = asked_line(&agents, &key, 20, cx);
    assert_eq!(ilo::buttons(&line), [IloButton::Allow, IloButton::NotNow]);
    act(&agents, &key, TaskAction::NotNow(line.key), cx);
    let kept = asked.try_recv().expect("Not Now didn't answer the ask");
    assert!(
        kept.error && kept.text.starts_with("The user keeps tab 20."),
        "{kept:?}"
    );
    assert_eq!(space_of(&browser, 20), 1, "Not Now gave it back");
    assert!(refused(&agents, "read_page", 20, cx));

    let asked = ask_back(&agents, 20, cx);
    let line = asked_line(&agents, &key, 20, cx);
    act(&agents, &key, TaskAction::Allow(line.key), cx);
    let back = asked.try_recv().expect("Allow didn't answer the ask");
    assert!(
        !back.error && back.text.starts_with("The user handed tab 20 back."),
        "{back:?}"
    );
    assert_eq!(space_of(&browser, 20), space);
    assert!(!refused(&agents, "read_page", 20, cx));
    assert!(agents.read_with(cx, |agents, cx| agents.shown_cards(cx)[0].kept.is_empty()));
    assert_eq!(
        given(&agents, cx),
        1,
        "{:?}",
        log(&agents, "claude-code", cx)
    );
}

/// The drag onto the app's card gives back the tab the user kept from it, logged as given, and
/// answers an ask for it that waits. A drag of a tab not kept from that app gives nothing: the
/// user's own, and one they kept from another app.
#[gpui::test]
fn a_drag_onto_the_apps_card_gives_back_only_a_tab_kept_from_it(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let key = session(&agents, cx);
    let space = browser.agent_space("claude-code");
    act(&agents, &key, TaskAction::GiveBack(10), cx);
    assert_eq!(
        space_of(&browser, 10),
        1,
        "the user's own tab went to the app"
    );
    assert_eq!(given(&agents, cx), 0);

    act(&agents, &key, TaskAction::KeepAsMyTab(20), cx);
    let asked = ask_back(&agents, 20, cx);
    act(&agents, &key, TaskAction::GiveBack(20), cx);
    assert_eq!(space_of(&browser, 20), space);
    let back = asked.try_recv().expect("the drag didn't answer the ask");
    assert!(!back.error, "{back:?}");
    assert!(!refused(&agents, "read_page", 20, cx));
    assert_eq!(
        given(&agents, cx),
        1,
        "{:?}",
        log(&agents, "claude-code", cx)
    );
    // With no ask waiting, the same.
    act(&agents, &key, TaskAction::KeepAsMyTab(20), cx);
    act(&agents, &key, TaskAction::GiveBack(20), cx);
    assert_eq!(space_of(&browser, 20), space);
    assert_eq!(given(&agents, cx), 2);

    // A tab kept from Codex, dragged onto Claude Code's card.
    (browser.agent_spaces.borrow_mut()).insert("codex".into(), 3);
    (browser.tabs.borrow_mut()).push((40, 3, "Pulls", "https://github.com/pulls"));
    agents.update(cx, |agents, cx| agents.connect(Client::Codex, cx));
    cx.run_until_parked();
    let hello = Event::Hello {
        agent: "codex".into(),
        connection: 1,
        client: "codex".into(),
    };
    agents.update(cx, |agents, cx| agents.handle(hello, cx));
    let _read = call(&agents, "codex", "read_page", json!({ "tab": 40 }), cx);
    cx.run_until_parked();
    let codex = agents.read_with(cx, |agents, cx| {
        (agents.shown_cards(cx).into_iter())
            .find(|card| card.agent != key.as_str())
            .map(|card| card.agent.to_string())
    });
    let codex = codex.expect("Codex's card");
    act(&agents, &codex, TaskAction::KeepAsMyTab(40), cx);
    assert_eq!(space_of(&browser, 40), 1);
    act(&agents, &key, TaskAction::GiveBack(40), cx);
    assert_eq!(space_of(&browser, 40), 1, "Claude Code took Codex's tab");
    assert_eq!(given(&agents, cx), 2);
}

/// The browser's own sign-in step says what the user does and that the assistant, by its display
/// name, continues after (HO1). Once the page shows what's next of it, the step says that: a code
/// (HO2), a CAPTCHA (HO3), or a sign-in again (HO1).
#[gpui::test]
fn a_sign_ins_reason_follows_its_steps_kind(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let _opened = call(
        &agents,
        "claude-code",
        "open_tab",
        json!({ "url": "docs.example" }),
        cx,
    );
    cx.run_until_parked();
    asks_for_sign_in(&agents, &browser, 30, "http://auth.example:8080", cx);
    let why = |cx: &mut TestAppContext| {
        (shown(&agents, cx).expect("the sign-in didn't ask").why).to_string()
    };
    assert_eq!(
        why(cx),
        "auth.example asks you to sign in. Claude Code continues once you're in."
    );
    // Past the dialog, the page that asks next is the sign-in's own site's.
    for each in browser
        .tabs
        .borrow_mut()
        .iter_mut()
        .filter(|each| each.0 == 30)
    {
        each.3 = "https://auth.example/next";
    }
    let page = |page: HeldPage, cx: &mut TestAppContext| {
        agents.update(cx, |agents, cx| agents.held_page(30, page, cx))
    };
    page(
        HeldPage {
            document: 2,
            one_time_code: true,
            ..HeldPage::default()
        },
        cx,
    );
    assert_eq!(
        why(cx),
        "auth.example asks for a code. Claude Code continues once it's accepted."
    );
    page(
        HeldPage {
            document: 3,
            captcha: true,
            ..HeldPage::default()
        },
        cx,
    );
    assert_eq!(
        why(cx),
        "auth.example wants to check you're a person. Claude Code continues once you're through."
    );
    page(
        HeldPage {
            document: 4,
            password: true,
            ..HeldPage::default()
        },
        cx,
    );
    assert_eq!(
        why(cx),
        "auth.example asks you to sign in. Claude Code continues once you're in."
    );
}
