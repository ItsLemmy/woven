//! A step ilo refused leaves the thread at work, and becomes a wait only once the thread hands that
//! page to the user: a hand-off of #4462's kind, whose card waits in amber with the refusal's own
//! line (N1f–N1i) and whose knot waits with it, until the page moves past the step (#4361) or the
//! user replies. Nothing takes the page over or hands it back (#4410, #4462).

use super::*;
use crate::agents::HeldPage;
use crate::agents::tier::Pause;

/// What Claude Code's session shows: its card's dot, kind of wait and word, and whether its
/// conversation's knot waits, which says what the card's dot says (#4410).
fn shows(
    agents: &Entity<Agents>,
    cx: &mut TestAppContext,
) -> (task::Dot, task::Wait, task::Word, bool) {
    let key = session_key(agents, "claude-code", cx);
    let shown = agents.read_with(cx, |agents, cx| {
        let card = agents.card(agents.task(&key).unwrap(), cx);
        let live = agents.conversation(&key, cx).unwrap().live;
        (card.dot, card.wait, card.word, live.waits())
    });
    assert_eq!(
        shown.0 == task::Dot::Waiting,
        shown.3,
        "the card and its knot disagree: {shown:?}"
    );
    shown
}

/// At work with a refusal of `why` standing that `level` would lift: no amber, no wait (#4096).
fn refused_at_work(why: Why, level: Tier) -> (task::Dot, task::Wait, task::Word, bool) {
    (
        task::Dot::Working,
        task::Wait::Refused(why, Some(level)),
        task::Word::Working,
        false,
    )
}

/// At work with nothing refused standing.
const AT_WORK: (task::Dot, task::Wait, task::Word, bool) = (
    task::Dot::Working,
    task::Wait::Other,
    task::Word::Working,
    false,
);

/// The thread waits on the refused step `pause`, in amber, its knot with it.
fn waits_on(pause: Pause) -> (task::Dot, task::Wait, task::Word, bool) {
    (
        task::Dot::Waiting,
        task::Wait::Paused(pause),
        task::Word::NeedsYou,
        true,
    )
}

/// Claude Code hands `tab` to the user, as a thread does once it has nothing left that doesn't
/// need the refused step.
fn hands_off(agents: &Entity<Agents>, tab: u64, cx: &mut TestAppContext) {
    let reason = json!({ "tab": tab, "reason": "Place the order, please." });
    let _handed = call(agents, "claude-code", "hand_off", reason, cx);
}

/// The core reads `tab`'s page after the hand-off: with a password field, or with none of the
/// user's steps left on it.
fn page_read(agents: &Entity<Agents>, tab: u64, password: bool, cx: &mut TestAppContext) {
    let page = HeldPage {
        document: 2,
        password,
        ..Default::default()
    };
    agents.update(cx, |agents, cx| agents.held_page(tab, page, cx));
    cx.run_until_parked();
}

/// Claude Code clicks "Place order" on the shop, which Work on pages refuses.
fn order_refused(agents: &Entity<Agents>, browser: &Made, cx: &mut TestAppContext) {
    let answer = call(agents, "claude-code", "snapshot", json!({ "tab": 20 }), cx);
    page_done(agents, browser, answer, shop_tree(), cx);
    let click = json!({ "tab": 20, "ref": "e3" });
    let clicked = call(agents, "claude-code", "click", click, cx);
    assert!(clicked.try_recv().expect("refused at once").error);
}

/// A refused order with more work after it leaves the card and its knot at work; once the thread
/// hands that page to the user, it waits in amber with the order's line, and its knot waits too.
#[gpui::test]
fn a_refusal_the_thread_then_waits_on_is_amber_with_its_kind(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    order_refused(&agents, &browser, cx);
    assert_eq!(shows(&agents, cx), refused_at_work(Why::Order, Tier::Full));

    // More work on the page goes on, and the card with it.
    let answer = call(&agents, "claude-code", "snapshot", json!({ "tab": 20 }), cx);
    page_done(&agents, &browser, answer, shop_tree(), cx);
    assert_eq!(
        shows(&agents, cx),
        refused_at_work(Why::Order, Tier::Full),
        "more work after a refusal changed the card"
    );

    // The shop's password field is marked secret too, but it's no card: an order, not paying.
    hands_off(&agents, 20, cx);
    assert_eq!(shows(&agents, cx), waits_on(Pause::Order));
}

/// The wait on a refused step ends once its page moves past it, as the browser reads it and never
/// the agent, and the refusal with it, so the thread is at work with nothing standing. A page that
/// still has a step of the user's on it keeps it waiting.
#[gpui::test]
fn a_wait_on_a_refused_step_clears_once_its_page_moves_on(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    order_refused(&agents, &browser, cx);
    hands_off(&agents, 20, cx);
    assert_eq!(shows(&agents, cx), waits_on(Pause::Order));

    page_read(&agents, 20, true, cx);
    assert_eq!(shows(&agents, cx), waits_on(Pause::Order));
    page_read(&agents, 20, false, cx);
    assert_eq!(shows(&agents, cx), AT_WORK, "it stayed amber");
    assert!(stops(&agents, cx).is_empty(), "the refusal still stands");
    assert!(
        (log(&agents, "claude-code", cx).iter()).any(|entry| entry.0 == tools::MOVED_ON),
        "the log doesn't say the page moved on"
    );
}

/// A hand-off of a page with no refusal standing on it is the plain step, whatever was refused on
/// another page: the refusal's line belongs to its own page.
#[gpui::test]
fn a_hand_off_of_another_page_is_the_plain_step(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    (browser.tabs.borrow_mut()).push((21, 2, "Shop", "https://shop.example/"));
    order_refused(&agents, &browser, cx);
    hands_off(&agents, 21, cx);
    assert_eq!(
        shows(&agents, cx),
        (
            task::Dot::Waiting,
            task::Wait::Step(Step::HandOff),
            task::Word::NeedsYou,
            true
        )
    );
}

/// A checkout whose form holds `button` and a card's number marked as one by its autofill kind
/// (`cc-number`, which the core reads as a secret) or, unmarked, a field named so.
fn card_form_tree(button: &str, marked: bool) -> String {
    let mut number = json!({ "nodeId": "3", "role": { "value": "textbox" },
        "name": { "value": "Card number" }, "backendDOMNodeId": 61, "autofilled": false });
    number["secret"] = json!(marked);
    json!({ "nodes": [
        { "nodeId": "1", "role": { "value": "RootWebArea" }, "name": { "value": "Checkout" },
          "childIds": ["2"] },
        { "nodeId": "2", "role": { "value": "form" }, "name": { "value": "" },
          "backendDOMNodeId": 60, "childIds": ["3", "4"] },
        number,
        { "nodeId": "4", "role": { "value": "button" }, "name": { "value": button },
          "backendDOMNodeId": 62 },
    ]})
    .to_string()
}

/// A wait on a refused order is paying only where its form asks for a card, by its fields'
/// autofill kinds, never by the page's words: a "Place order" over card fields is paying and a
/// "Pay now" over a form with none marked is an order (N1f, #4369).
#[gpui::test]
fn a_wait_on_a_refused_order_is_paying_only_where_its_form_asks_for_a_card(
    cx: &mut TestAppContext,
) {
    let (agents, browser, _) = connected(cx);
    let cases = [
        ("Place order", true, Pause::Paying),
        ("Pay now", false, Pause::Order),
    ];
    for (button, marked, pause) in cases {
        let tree = card_form_tree(button, marked);
        let clicked = click_on(&agents, &browser, tree, button, cx);
        let refusal = clicked.try_recv().expect("refused at once");
        assert!(refusal.error, "{button}: {}", refusal.text);
        assert_eq!(shows(&agents, cx).0, task::Dot::Working, "{button}");
        hands_off(&agents, 20, cx);
        assert_eq!(shows(&agents, cx), waits_on(pause), "{button}");
        page_read(&agents, 20, false, cx);
        assert_eq!(shows(&agents, cx), AT_WORK, "{button}");
    }
}

/// A refused message, download and discard, each waited on, is amber with its own kind's line,
/// until its page moves on. A refusal of another kind waited on is the plain step.
#[gpui::test]
fn each_refused_step_waited_on_says_its_kind(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);

    let sent = click_on(&agents, &browser, post_tree(), "Send", cx);
    assert!(sent.try_recv().expect("refused at once").error);
    hands_off(&agents, 20, cx);
    assert_eq!(shows(&agents, cx), waits_on(Pause::Message));
    page_read(&agents, 20, false, cx);
    assert_eq!(shows(&agents, cx), AT_WORK);

    // A download's refusal is of the page that started it, which the hand-off gives the user.
    let looking = call(
        &agents,
        "claude-code",
        "screenshot",
        json!({ "tab": 20 }),
        cx,
    );
    give(&agents, Tier::Look, cx);
    let request = browser.pages.borrow().last().unwrap().1;
    download_started(&agents, 20, request, 900, cx);
    assert!(looking.try_recv().expect("refused at once").error);
    assert_eq!(stops(&agents, cx).last().map(|stop| stop.tab), Some(20));
    hands_off(&agents, 20, cx);
    assert_eq!(shows(&agents, cx), waits_on(Pause::Download));
    page_read(&agents, 20, false, cx);
    assert_eq!(shows(&agents, cx), AT_WORK);

    // At Look a click is refused as changing a page: no step of a kind the user does on it.
    let answer = call(&agents, "claude-code", "snapshot", json!({ "tab": 20 }), cx);
    page_done(&agents, &browser, answer, shop_tree(), cx);
    let click = json!({ "tab": 20, "ref": "e1" });
    let coupon = call(&agents, "claude-code", "click", click, cx);
    assert!(coupon.try_recv().expect("refused at once").error);
    hands_off(&agents, 20, cx);
    assert_eq!(shows(&agents, cx).1, task::Wait::Step(Step::HandOff));
    page_read(&agents, 20, false, cx);

    // A tab the agent didn't open, in its Space, whose page asks to stay.
    for each in (browser.tabs.borrow_mut().iter_mut()).filter(|each| each.0 == 10) {
        each.1 = 2;
    }
    browser.asks.borrow_mut().insert(10);
    give(&agents, Tier::Work, cx);
    let discard = json!({ "tab": 10, "discard": true });
    let closing = call(&agents, "claude-code", "close_tab", discard, cx);
    page_answers(&agents, &browser, 10, Closed::Asks, cx);
    assert!(closing.try_recv().expect("refused").error);
    hands_off(&agents, 10, cx);
    assert_eq!(shows(&agents, cx), waits_on(Pause::Discard));
    page_read(&agents, 10, false, cx);
    assert_eq!(shows(&agents, cx), AT_WORK);
}
