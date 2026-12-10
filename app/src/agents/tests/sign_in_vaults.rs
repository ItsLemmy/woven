use std::sync::Mutex;

use super::*;
use crate::agents::saved_logins::{LOGGED_NOT, LOGGED_ONCE, NOT_SIGNED_IN, OFF, ONCE, SIGNED_IN};
use crate::agents::vaults::{Login, Vault};

const USERNAME: &str = "ada@example.com";
const PASSWORD: &str = "made-up-password-0001";

fn sign_in_tree(password: bool) -> String {
    json!({ "nodes": [
        { "nodeId": "1", "role": { "value": "RootWebArea" }, "name": { "value": "Sign in" },
          "childIds": ["2"] },
        { "nodeId": "2", "role": { "value": "textbox" }, "name": { "value": "Password" },
          "backendDOMNodeId": 61, "password": password },
    ]})
    .to_string()
}

type Asked = Arc<Mutex<Vec<(Vec<Vault>, String, String)>>>;

fn at_sign_in(
    vaults: &[Vault],
    gives: bool,
    cx: &mut TestAppContext,
) -> (Entity<Agents>, Rc<Made>, Asked) {
    let (agents, browser, _) = connected(cx);
    let answer = call(&agents, "claude-code", "snapshot", json!({ "tab": 20 }), cx);
    assert!(!page_done(&agents, &browser, answer, sign_in_tree(true), cx).error);
    let asked: Asked = Arc::default();
    let heard = asked.clone();
    agents.update(cx, |agents, cx| {
        agents.set_saved_logins("Default", true, cx);
        for vault in vaults {
            agents.set_sign_in_vault("Default", *vault, true, cx);
        }
        agents.set_vault_lookup(Arc::new(move |vaults, profile, page| {
            let asked = (vaults.to_vec(), profile.to_string(), page.to_string());
            heard.lock().unwrap().push(asked);
            gives.then(|| Login {
                username: USERNAME.to_string().into(),
                password: PASSWORD.to_string().into(),
            })
        }));
    });
    (agents, browser, asked)
}

fn sign_in(agents: &Entity<Agents>, cx: &mut TestAppContext) -> mpsc::Receiver<ToolResult> {
    call(agents, "claude-code", "sign_in", json!({ "tab": 20 }), cx)
}

fn last_page(browser: &Made) -> (u64, u64, PageAction, i64, String) {
    browser.pages.borrow().last().unwrap().clone()
}

fn no_saved_login(agents: &Entity<Agents>, browser: &Made, cx: &mut TestAppContext) {
    let (_, request, action, _, text) = last_page(browser);
    assert_eq!((action, text.as_str()), (PageAction::SignIn, ""));
    let said = "The profile has no saved login for this page.";
    agents.update(cx, |agents, cx| {
        agents.page_done(request, said.into(), Some(Failure::NoSavedLogin), cx)
    });
    cx.run_until_parked();
}

fn says_no_secret(text: &str) {
    assert!(
        !text.contains(PASSWORD),
        "the password reached the agent: {text}"
    );
    assert!(
        !text.contains(USERNAME),
        "the account reached the agent: {text}"
    );
}

#[gpui::test]
fn with_no_saved_login_the_browser_signs_in_from_the_password_manager(cx: &mut TestAppContext) {
    let (agents, browser, asked) = at_sign_in(&[Vault::Bitwarden], true, cx);
    let answer = sign_in(&agents, cx);
    no_saved_login(&agents, &browser, cx);
    let asked = asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, [Vault::Bitwarden]);
    assert_eq!(asked[0].1, "Default");
    let (tab, request, action, element, text) = last_page(&browser);
    assert_eq!((tab, action, element), (20, PageAction::SignIn, 61));
    assert_eq!(
        text,
        format!("{USERNAME}\n{PASSWORD}"),
        "the core fills what it gave"
    );
    agents.update(cx, |agents, cx| {
        agents.page_done(request, String::new(), None, cx)
    });
    assert!(answer.try_recv().is_err(), "it answered before the page");
    let page = page_done(&agents, &browser, answer, sign_in_tree(false), cx);
    assert!(!page.error, "{page:?}");
    assert!(page.text.starts_with(SIGNED_IN), "{}", page.text);
    says_no_secret(&page.text);
    let log = log(&agents, "claude-code", cx);
    assert_eq!(
        log[0],
        (tools::SIGN_IN.into(), "example.com".into(), String::new())
    );
    for (what, site, why) in &log {
        says_no_secret(&format!("{what} {site} {why}"));
    }
}

#[gpui::test]
fn password_managers_are_off_until_the_user_turns_one_on(cx: &mut TestAppContext) {
    let (agents, browser, asked) = at_sign_in(&[], true, cx);
    let answer = sign_in(&agents, cx);
    no_saved_login(&agents, &browser, cx);
    assert_eq!(answer.recv().unwrap(), ToolResult::error(NOT_SIGNED_IN));
    assert!(
        asked.lock().unwrap().is_empty(),
        "it asked a password manager"
    );
    assert_eq!(
        browser
            .pages
            .borrow()
            .iter()
            .filter(|page| page.2 == PageAction::SignIn)
            .count(),
        1
    );
}

#[gpui::test]
fn a_password_manager_needs_sign_in_itself_turned_on(cx: &mut TestAppContext) {
    let (agents, browser, asked) = at_sign_in(&[Vault::OnePassword], true, cx);
    agents.update(cx, |agents, cx| {
        agents.set_saved_logins("Default", false, cx)
    });
    let pages = browser.pages.borrow().len();
    assert_eq!(sign_in(&agents, cx).recv().unwrap(), ToolResult::error(OFF));
    assert_eq!(browser.pages.borrow().len(), pages, "it filled while off");
    assert!(asked.lock().unwrap().is_empty());
}

#[gpui::test]
fn a_locked_vault_or_several_logins_is_the_users_step(cx: &mut TestAppContext) {
    let (agents, browser, asked) = at_sign_in(&[Vault::OnePassword, Vault::Bitwarden], false, cx);
    let answer = sign_in(&agents, cx);
    no_saved_login(&agents, &browser, cx);
    assert_eq!(answer.recv().unwrap(), ToolResult::error(NOT_SIGNED_IN));
    let asked = asked.lock().unwrap().clone();
    assert_eq!(
        asked[0].0,
        [Vault::OnePassword, Vault::Bitwarden],
        "in order"
    );
    let fills = browser
        .pages
        .borrow()
        .iter()
        .filter(|page| page.2 == PageAction::SignIn)
        .count();
    assert_eq!(fills, 1, "it filled without a login");
    assert_eq!(
        sign_in(&agents, cx).recv().unwrap(),
        ToolResult::error(ONCE)
    );
    let log = log(&agents, "claude-code", cx);
    assert_eq!(log[1].2, LOGGED_NOT);
    assert_eq!(log[0].2, LOGGED_ONCE);
}

#[gpui::test]
fn a_password_managers_login_that_didnt_get_in_is_emptied_and_handed_off(cx: &mut TestAppContext) {
    let (agents, browser, asked) = at_sign_in(&[Vault::Bitwarden], true, cx);
    let answer = sign_in(&agents, cx);
    no_saved_login(&agents, &browser, cx);
    let (_, request, ..) = last_page(&browser);
    let said = "The browser didn't sign in on this page.";
    agents.update(cx, |agents, cx| {
        agents.page_done(request, said.into(), Some(Failure::Other), cx)
    });
    cx.run_until_parked();
    let answered = answer.recv().unwrap();
    assert_eq!(answered, ToolResult::error(NOT_SIGNED_IN));
    says_no_secret(&answered.text);
    assert_eq!(asked.lock().unwrap().len(), 1, "it asked again");
    let fills = browser
        .pages
        .borrow()
        .iter()
        .filter(|page| page.2 == PageAction::SignIn)
        .count();
    assert_eq!(fills, 2);
}

#[gpui::test]
fn a_saved_login_that_didnt_get_in_asks_no_password_manager(cx: &mut TestAppContext) {
    let (agents, browser, asked) = at_sign_in(&[Vault::Bitwarden], true, cx);
    let answer = sign_in(&agents, cx);
    let (_, request, ..) = last_page(&browser);
    agents.update(cx, |agents, cx| {
        agents.page_done(request, String::new(), Some(Failure::Other), cx)
    });
    cx.run_until_parked();
    assert_eq!(answer.recv().unwrap(), ToolResult::error(NOT_SIGNED_IN));
    assert!(asked.lock().unwrap().is_empty());
}
