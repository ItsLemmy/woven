use super::*;
use crate::agents::saved_logins::{
    LOGGED_NOT, LOGGED_OFF, LOGGED_ONCE, NOT_SIGNED_IN, OFF, ONCE, SIGNED_IN,
};

fn sign_in_tree(password: bool) -> String {
    json!({ "nodes": [
        { "nodeId": "1", "role": { "value": "RootWebArea" }, "name": { "value": "Sign in" },
          "childIds": ["2"] },
        { "nodeId": "2", "role": { "value": "textbox" }, "name": { "value": "Password" },
          "backendDOMNodeId": 61, "password": password },
    ]})
    .to_string()
}

fn at_sign_in(password: bool, on: bool, cx: &mut TestAppContext) -> (Entity<Agents>, Rc<Made>) {
    let (agents, browser, _) = connected(cx);
    let answer = call(&agents, "claude-code", "snapshot", json!({ "tab": 20 }), cx);
    assert!(!page_done(&agents, &browser, answer, sign_in_tree(password), cx).error);
    agents.update(cx, |agents, cx| agents.set_saved_logins("Default", on, cx));
    (agents, browser)
}

fn sign_in(agents: &Entity<Agents>, cx: &mut TestAppContext) -> mpsc::Receiver<ToolResult> {
    call(agents, "claude-code", "sign_in", json!({ "tab": 20 }), cx)
}

fn signs_in(browser: &Made) -> bool {
    (browser.pages.borrow().last()).is_some_and(|page| page.2 == PageAction::SignIn)
}

#[gpui::test]
fn saved_logins_are_off_until_the_user_turns_them_on(cx: &mut TestAppContext) {
    let (agents, browser) = at_sign_in(true, false, cx);
    assert!(!agents.read_with(cx, |agents, _| agents.saved_logins("Default")));
    let answer = sign_in(&agents, cx);
    assert_eq!(answer.recv().unwrap(), ToolResult::error(OFF));
    assert!(!signs_in(&browser), "the browser filled while off");
    let log = log(&agents, "claude-code", cx);
    assert_eq!(
        log[0],
        (
            tools::SIGN_IN.into(),
            "example.com".into(),
            LOGGED_OFF.into()
        )
    );
}

#[gpui::test]
fn a_sign_in_fills_the_main_frames_password_field_and_answers_with_the_page(
    cx: &mut TestAppContext,
) {
    let (agents, browser) = at_sign_in(true, true, cx);
    let answer = sign_in(&agents, cx);
    let (tab, request, action, element, text) = browser.pages.borrow().last().unwrap().clone();
    assert_eq!(
        (tab, action, element, text.as_str()),
        (20, PageAction::SignIn, 61, "")
    );
    agents.update(cx, |agents, cx| {
        agents.page_done(request, String::new(), None, cx)
    });
    assert!(answer.try_recv().is_err(), "it answered before the page");
    let (_, _, action, ..) = browser.pages.borrow().last().unwrap().clone();
    assert_eq!(action, PageAction::Snapshot);
    let page = page_done(&agents, &browser, answer, sign_in_tree(false), cx);
    assert!(!page.error, "{page:?}");
    assert!(page.text.starts_with(SIGNED_IN), "{}", page.text);
    let log = log(&agents, "claude-code", cx);
    assert_eq!(
        log[0],
        (tools::SIGN_IN.into(), "example.com".into(), String::new())
    );
    assert_eq!(
        tools::describe(tools::SIGN_IN),
        "Signed in with a saved login"
    );
}

#[gpui::test]
fn a_sign_in_that_didnt_get_in_leaves_the_next_to_the_user(cx: &mut TestAppContext) {
    let (agents, browser) = at_sign_in(true, true, cx);
    let answer = sign_in(&agents, cx);
    let request = browser.pages.borrow().last().unwrap().1;
    let said = "The browser didn't sign in on this page.";
    agents.update(cx, |agents, cx| {
        agents.page_done(request, said.into(), Some(Failure::Other), cx)
    });
    assert_eq!(answer.recv().unwrap(), ToolResult::error(NOT_SIGNED_IN));
    let pages = browser.pages.borrow().len();
    assert_eq!(
        sign_in(&agents, cx).recv().unwrap(),
        ToolResult::error(ONCE)
    );
    assert_eq!(browser.pages.borrow().len(), pages, "it filled again");
    let log = log(&agents, "claude-code", cx);
    assert_eq!(log[1].2, LOGGED_NOT);
    assert_eq!(log[0].2, LOGGED_ONCE);
}

#[gpui::test]
fn no_password_field_is_no_fill(cx: &mut TestAppContext) {
    let (agents, browser) = at_sign_in(false, true, cx);
    let answer = sign_in(&agents, cx);
    assert_eq!(answer.recv().unwrap(), ToolResult::error(NOT_SIGNED_IN));
    assert!(!signs_in(&browser));
}
