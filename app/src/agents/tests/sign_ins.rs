//! Signing in to a task CLI and out of it from its row (#4100), on stand-ins the tests drive: what
//! the row says, where the CLI's page opens and when it closes, and that no agent can reach it.
//! Every value is made up.

use super::*;
use crate::agents::ready::{Found, Ready};
use crate::agents::runner::Cli;
use crate::agents::sign_in::{self, Ended, Heard, Row, quiet};

/// Codex's page, with the state a real one carries.
const PAGE: &str = "https://auth.example.test/oauth/authorize?state=made-up-state-0002";

/// What a CLI that's installed and signed out answers when looked for, and with `signed_in`, in.
fn found(ready: Ready) -> Found {
    Found {
        ready,
        program: Some("/made/up/bin/codex".into()),
        ..Default::default()
    }
}

/// The Agents with Codex installed and signed out, as Settings › Agents found it, saving their
/// settings to `saved` if given.
fn signed_out(
    saved: Option<PathBuf>,
    cx: &mut TestAppContext,
) -> (Entity<Agents>, Rc<Made>, Arc<Configs>) {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let looked = (Cli::Codex, found(Ready::SignedOut));
    configs.looked.lock().unwrap().push(looked);
    let agents = agents(&browser, &configs, saved, cx);
    agents.update(cx, |agents, cx| agents.look_for_task_agents(cx));
    cx.run_until_parked();
    (agents, browser, configs)
}

/// Says `heard` from the `index`th sign-in started.
fn hear(configs: &Configs, index: usize, heard: Heard, cx: &mut TestAppContext) {
    let sign_ins = configs.sign_ins.lock().unwrap();
    sign_ins[index].1.unbounded_send(heard).unwrap();
    drop(sign_ins);
    cx.run_until_parked();
}

/// The tab the sign-in's page opened in.
fn page(browser: &Made) -> u64 {
    browser.sign_in_pages.borrow()[0].1
}

fn row(agents: &Entity<Agents>, cx: &mut TestAppContext) -> Row {
    agents.read_with(cx, |agents, _| agents.sign_in_row(Cli::Codex))
}

fn sign_in(agents: &Entity<Agents>, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| agents.sign_in(Cli::Codex, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn codex_signs_in_in_a_sign_in_window_that_closes_as_it_ends(cx: &mut TestAppContext) {
    let (agents, browser, configs) = signed_out(None, cx);
    sign_in(&agents, cx);
    assert_eq!(row(&agents, cx), Row::SigningIn);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    // The page is in a sign-in window of its own, titled for the plan it signs in to (SI3), whose
    // address no log line names.
    let tab = page(&browser);
    assert_eq!(*browser.sign_in_pages.borrow(), [(PAGE.to_string(), tab)]);
    assert_eq!(*browser.sign_in_titles.borrow(), ["Sign in to ChatGPT"]);
    assert!(quiet(tab));
    // Codex says it's done, and is signed in when looked at again.
    configs.looked.lock().unwrap()[0].1 = found(Ready::SignedIn);
    hear(&configs, 0, Heard::Ended(Ended::Done), cx);
    assert_eq!(*browser.sign_in_closed.borrow(), [(tab, tab - 600)]);
    assert!(!quiet(tab));
    assert_eq!(row(&agents, cx), Row::Idle);
    let ready = agents.read_with(cx, |agents, _| agents.found(Cli::Codex));
    assert_eq!(ready, Ready::SignedIn);
}

/// The page is quiet from its open on: what the core reports of its tab while it opens, before
/// the tab is known, names none of its address (#4536).
#[gpui::test]
fn the_sign_ins_page_is_quiet_as_it_opens(cx: &mut TestAppContext) {
    let (agents, browser, configs) = signed_out(None, cx);
    sign_in(&agents, cx);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    assert_eq!(
        *browser.sign_in_quiet.borrow(),
        [true],
        "its open was logged"
    );
    assert_eq!(sign_in::logged(page(&browser), PAGE), "(a sign-in's page)");
    // Once open, only its tab is quiet.
    assert!(!quiet(20));
}

/// No line logged while the sign-in's page shows names its address or any part of it: not the
/// page's reports as it loads, not the URL field's words, its host neither.
#[gpui::test]
fn no_line_names_the_sign_ins_page_or_any_part_of_it(cx: &mut TestAppContext) {
    use crate::shell::recorder::Recorder;
    use crate::shell::{Command, Folders, Page, Shell};
    crate::heard::listen();
    let (agents, browser, configs) = signed_out(None, cx);
    sign_in(&agents, cx);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    let tab = page(&browser);
    // The window it shows in, its tab chosen, the core reporting the page as it loads.
    let host = Rc::new(Recorder::default());
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(1, Vec::new(), vec![tab], Vec::new(), Folders::default(), cx);
        for loading in [true, false] {
            let page = Page {
                url: PAGE.into(),
                loading,
                can_go_back: !loading,
                ..Page::default()
            };
            shell.set_page(tab, page, cx);
        }
        shell.set_selected(tab, cx);
        // ⇧⌘C and ⌥⇧⌘C copy it, here on a host with no share sheet, as Linux and Windows are.
        shell.run_for_page(Command::CopyUrl, cx);
        shell.run_for_page(Command::CopyMarkdownLink, cx);
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The core's title for it, which is its address while it loads, in the tab's and the window's
    // title lines.
    crate::title_log::page(tab, PAGE);
    crate::title_log::title(tab, PAGE);
    crate::title_log::window(tab, PAGE);
    let lines = crate::heard::take();
    let said = |start: &str| lines.iter().any(|line| line.starts_with(start));
    assert!(said(&format!("browser: page {tab} back ")), "{lines:#?}");
    assert!(said("browser: url field "), "{lines:#?}");
    assert!(said(&format!("browser: title {tab} ")), "{lines:#?}");
    assert!(said("browser: window title "), "{lines:#?}");
    let copied = lines
        .iter()
        .filter(|line| line.starts_with("browser: copied "));
    assert_eq!(copied.count(), 2, "{lines:#?}");
    // A link on it, under the pointer or peeked, is on its host: the link target's and the link
    // preview's lines say it as these do.
    let link = "https://auth.example.test/help";
    assert_eq!(sign_in::logged(tab, link), "(a sign-in's page)");
    // Another tab's says its address: one under the stand-in's first, which no sign-in has, since
    // tests running alongside open theirs after this one's.
    assert_eq!(sign_in::logged(1, link), link);
    let parts = [
        PAGE,
        "auth.example.test",
        "example.test",
        "/oauth/authorize",
        "state=",
        "made-up-state-0002",
    ];
    for line in &lines {
        let named = parts.iter().find(|part| line.contains(**part));
        assert_eq!(named, None, "{line}");
    }
}

#[gpui::test]
fn a_sign_in_under_way_is_the_only_one(cx: &mut TestAppContext) {
    let (agents, _, configs) = signed_out(None, cx);
    sign_in(&agents, cx);
    sign_in(&agents, cx);
    assert_eq!(configs.sign_ins.lock().unwrap().len(), 1);
    // Nor does Sign Out run while it does.
    agents.update(cx, |agents, cx| agents.sign_out(Cli::Codex, cx));
    cx.run_until_parked();
    assert!(configs.signed_out.lock().unwrap().is_empty());
}

#[gpui::test]
fn a_failed_sign_in_says_why_on_its_row_until_the_next(cx: &mut TestAppContext) {
    let (agents, browser, configs) = signed_out(None, cx);
    sign_in(&agents, cx);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    let said = Some("Your workspace doesn't allow Codex".to_string());
    hear(&configs, 0, Heard::Ended(Ended::Failed(said.clone())), cx);
    assert_eq!(row(&agents, cx), Row::Failed(said));
    let tab = page(&browser);
    assert_eq!(*browser.sign_in_closed.borrow(), [(tab, tab - 600)]);
    // Try Again.
    sign_in(&agents, cx);
    assert_eq!(row(&agents, cx), Row::SigningIn);
}

#[gpui::test]
fn cancel_ends_the_sign_in_and_closes_its_page(cx: &mut TestAppContext) {
    let (agents, browser, configs) = signed_out(None, cx);
    sign_in(&agents, cx);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    agents.update(cx, |agents, _| agents.cancel_sign_in(Cli::Codex));
    cx.run_until_parked();
    assert_eq!(*configs.sign_ins_cancelled.lock().unwrap(), [Cli::Codex]);
    let tab = page(&browser);
    assert_eq!(*browser.sign_in_closed.borrow(), [(tab, tab - 600)]);
    assert_eq!(row(&agents, cx), Row::Idle);
}

/// The user closing the sign-in window, by its close button or ⌘W, cancels the sign-in, and the
/// row says it didn't finish, with Try Again, where a Cancel on the row leaves it as it was.
#[gpui::test]
fn closing_the_sign_in_window_cancels_it_and_the_row_says_so(cx: &mut TestAppContext) {
    let (agents, browser, configs) = signed_out(None, cx);
    sign_in(&agents, cx);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    let tab = page(&browser);
    agents.update(cx, |agents, cx| agents.tab_closed(tab, cx));
    cx.run_until_parked();
    assert_eq!(*configs.sign_ins_cancelled.lock().unwrap(), [Cli::Codex]);
    assert!(!quiet(tab));
    // The CLI ends as the cancel ends it, and its page is closed already.
    assert!(browser.sign_in_closed.borrow().is_empty());
    assert_eq!(row(&agents, cx), Row::Closed);
    let shown = agents.read_with(cx, |agents, _| agents.assistant_row(Cli::Codex));
    assert_eq!(shown.line, "The sign-in didn't finish");
    assert_eq!(shown.offer, sign_in::Offer::TryAgain);
    // Try Again signs in again.
    sign_in(&agents, cx);
    assert_eq!(row(&agents, cx), Row::SigningIn);
}

/// Claude Code's row says the same, not that its command wants a terminal, which is what its
/// sign-in ending on its own with no words says.
#[test]
fn claudes_row_says_a_closed_sign_in_didnt_finish() {
    let shown = sign_in::shown(Cli::Claude, Ready::SignedOut, None, &Row::Closed);
    assert_eq!(shown.line, "The sign-in didn't finish");
    assert_eq!(shown.offer, sign_in::Offer::TryAgain);
}

/// No agent sees the sign-in's tab in its list of tabs, or can act on it.
#[gpui::test]
fn no_agents_list_has_the_sign_ins_tab(cx: &mut TestAppContext) {
    let (agents, browser, configs) = signed_out(None, cx);
    agents.update(cx, |agents, cx| {
        agents.connect(crate::agents::Client::ClaudeCode, cx)
    });
    cx.run_until_parked();
    sign_in(&agents, cx);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    let tab = page(&browser);
    let listed = call(&agents, "claude-code", "list_tabs", json!({}), cx)
        .recv()
        .unwrap();
    assert!(!listed.text.contains(&tab.to_string()), "{}", listed.text);
    assert!(
        !listed.text.contains("auth.example.test"),
        "{}",
        listed.text
    );
    let read = call(
        &agents,
        "claude-code",
        "read_page",
        json!({ "tab": tab }),
        cx,
    );
    cx.run_until_parked();
    let read = read.recv().unwrap();
    assert!(read.error, "{}", read.text);
    assert!(!read.text.contains("auth.example.test"), "{}", read.text);
}

#[gpui::test]
fn a_sign_in_with_nowhere_to_open_its_page_ends(cx: &mut TestAppContext) {
    let (agents, browser, configs) = signed_out(None, cx);
    browser.no_sign_in_page.set(true);
    sign_in(&agents, cx);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    assert_eq!(*configs.sign_ins_cancelled.lock().unwrap(), [Cli::Codex]);
    assert_eq!(row(&agents, cx), Row::Idle);
}

#[gpui::test]
fn a_sign_in_that_cant_start_says_so(cx: &mut TestAppContext) {
    let (agents, _, configs) = signed_out(None, cx);
    *configs.sign_in_fails.lock().unwrap() = true;
    sign_in(&agents, cx);
    assert_eq!(row(&agents, cx), Row::Failed(None));
}

#[gpui::test]
fn sign_out_runs_the_clis_own_and_looks_again(cx: &mut TestAppContext) {
    let (agents, _, configs) = signed_out(None, cx);
    configs.looked.lock().unwrap()[0].1 = found(Ready::SignedIn);
    agents.update(cx, |agents, cx| agents.look_for_task_agents(cx));
    cx.run_until_parked();
    configs.looked.lock().unwrap()[0].1 = found(Ready::SignedOut);
    agents.update(cx, |agents, cx| {
        agents.sign_out(Cli::Codex, cx);
        assert_eq!(agents.sign_in_row(Cli::Codex), Row::SigningOut);
    });
    cx.run_until_parked();
    assert_eq!(*configs.signed_out.lock().unwrap(), [Cli::Codex]);
    assert_eq!(row(&agents, cx), Row::Idle);
    let ready = agents.read_with(cx, |agents, _| agents.found(Cli::Codex));
    assert_eq!(ready, Ready::SignedOut);

    let words = Some("Couldn't remove the saved sign-in".to_string());
    *configs.sign_out_answers.lock().unwrap() = Some(Err(words.clone()));
    agents.update(cx, |agents, cx| agents.sign_out(Cli::Codex, cx));
    cx.run_until_parked();
    assert_eq!(row(&agents, cx), Row::Failed(words));
}

#[gpui::test]
fn nothing_a_sign_in_carries_is_saved(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join(format!("ilo-sign-ins-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let saved = folder.join("Agents");
    let (agents, _, configs) = signed_out(Some(saved.clone()), cx);
    sign_in(&agents, cx);
    hear(&configs, 0, Heard::Page(PAGE.into()), cx);
    let said = Some("Workspace made-up-workspace-name refused".to_string());
    hear(&configs, 0, Heard::Ended(Ended::Failed(said)), cx);
    // Something else saves the settings after.
    agents.update(cx, |agents, cx| {
        agents.set_default_task_agent(Cli::Codex, cx)
    });
    cx.run_until_parked();
    let kept = std::fs::read_to_string(&saved).unwrap();
    for carried in ["auth.example.test", "made-up-state", "made-up-workspace"] {
        assert!(
            !kept.contains(carried),
            "the saved settings keep {carried}: {kept}"
        );
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// No agent can start, read or end a sign-in or an install: the MCP server has no tool for it, and nothing an
/// agent's call runs reaches the Agents' sign-in.
#[test]
fn no_agent_reaches_a_sign_in() {
    for agent in ["claude-code", "codex", "task-1"] {
        for name in crate::agents::tools::names(agent) {
            for word in ["login", "logout", "sign_in", "sign_out", "signin", "auth"] {
                assert!(!name.contains(word), "{agent} has the tool {name}");
            }
        }
    }
    let reached = [
        ("agents.rs", include_str!("../../agents.rs")),
        ("tools.rs", include_str!("../tools.rs")),
        ("server.rs", include_str!("../server.rs")),
        ("request.rs", include_str!("../request.rs")),
        ("command.rs", include_str!("../command.rs")),
        ("cli.rs", include_str!("../cli.rs")),
        ("task.rs", include_str!("../task.rs")),
    ];
    for (file, source) in reached {
        // A card's Sign in to … comes only from the user's press, through the shell.
        if file != "task.rs" {
            for action in ["TaskAction::SignIn", "TaskAction::CancelSignIn"] {
                assert!(!source.contains(action), "{file} sends {action}");
            }
        }
        let calls = [
            "sign_in(Cli::",
            "sign_in(cli,",
            "sign_out(Cli::",
            "sign_out(cli,",
        ];
        for call in calls
            .into_iter()
            .chain(["cancel_sign_in(", "sign_in::start(", "start_sign_in("])
            .chain(["install::start(", "start_install("])
        {
            assert!(!source.contains(call), "{file} calls {call}");
        }
    }
}

/// Claude's page from its box (#4497), with the challenge and state a real one carries, and its
/// way back to the program's own server, with the code.
const CLAUDE_PAGE: &str =
    "https://claude.com/cai/oauth/authorize?state=made-up-state-0003&code_challenge=made-up";
const WAY_BACK: &str =
    "http://localhost:49999/callback?code=made-up-code-0004&state=made-up-state-0003";

/// Claude Code's sign-in from its box opens in a private window here, as Codex's does, and says
/// so; its way back, as the page commits it with the code, is kept nowhere: no log line, no title
/// line, nothing an agent records of a tab, nothing saved.
#[gpui::test]
fn claudes_sign_in_from_its_box_comes_back_through_a_private_tab_that_keeps_nothing(
    cx: &mut TestAppContext,
) {
    use crate::shell::recorder::Recorder;
    use crate::shell::{Folders, Page, Shell};
    crate::heard::listen();
    let folder = std::env::temp_dir().join(format!("ilo-sign-ins-box-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let saved = folder.join("Agents");
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let claude = Found {
        ready: Ready::SignedOut,
        program: Some("/made/up/bin/claude".into()),
        ..Default::default()
    };
    configs.looked.lock().unwrap().push((Cli::Claude, claude));
    *configs.sign_ins_boxed.lock().unwrap() = true;
    let agents = agents(&browser, &configs, Some(saved.clone()), cx);
    agents.update(cx, |agents, cx| agents.look_for_task_agents(cx));
    cx.run_until_parked();
    agents.update(cx, |agents, cx| agents.sign_in(Cli::Claude, cx));
    cx.run_until_parked();
    let line = |cx: &mut TestAppContext| {
        agents.read_with(cx, |agents, _| agents.assistant_row(Cli::Claude).line)
    };
    assert_eq!(line(cx), sign_in::CHATGPT_WAITING);
    hear(&configs, 0, Heard::Page(CLAUDE_PAGE.into()), cx);
    let tab = page(&browser);
    assert_eq!(
        *browser.sign_in_pages.borrow(),
        [(CLAUDE_PAGE.to_string(), tab)]
    );
    assert!(quiet(tab));
    // Its tab is titled for its provider, whatever the page calls itself (SI3).
    assert_eq!(*browser.sign_in_titles.borrow(), ["Sign in to Claude"]);
    assert_eq!(
        sign_in::quiet_title(tab).as_deref(),
        Some("Sign in to Claude")
    );
    assert_eq!(line(cx), sign_in::CHATGPT_WAITING);
    // The page sends the browser back to the program with the code: the tab commits it.
    let host = Rc::new(Recorder::default());
    let (shell, window) = cx.add_window_view(|_, cx| Shell::new(host, cx));
    shell.update(window, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(1, Vec::new(), vec![tab], Vec::new(), Folders::default(), cx);
        for url in [CLAUDE_PAGE, WAY_BACK] {
            for loading in [true, false] {
                let page = Page {
                    url: url.into(),
                    loading,
                    ..Page::default()
                };
                shell.set_page(tab, page, cx);
            }
        }
        shell.set_selected(tab, cx);
    });
    window.update(|window, cx| window.draw(cx).clear(cx));
    crate::title_log::page(tab, WAY_BACK);
    crate::title_log::title(tab, WAY_BACK);
    crate::title_log::window(tab, WAY_BACK);
    window.update(|_, cx| {
        agents.update(cx, |agents, cx| {
            for loading in [true, false] {
                agents.tab_state(tab, WAY_BACK, loading, true, cx);
            }
            agents.tab_at(tab, WAY_BACK);
            agents.sensitive_at(tab, WAY_BACK, cx);
            agents.tab_loaded(tab);
        })
    });
    // Its program says it's done, and something else saves the settings after.
    configs.looked.lock().unwrap()[0].1.ready = Ready::SignedIn;
    hear(&configs, 0, Heard::Ended(Ended::Done), cx);
    agents.update(cx, |agents, cx| {
        agents.set_default_task_agent(Cli::Claude, cx)
    });
    cx.run_until_parked();
    // Signed in from its box, for woven alone (SI1); the ask before Sign Out says so (SI5, SI2).
    assert_eq!(
        sign_in::sign_woven_out(Cli::Claude),
        format!("Sign {} out of Claude?", crate::product::PRODUCT)
    );
    assert_eq!(line(cx), sign_in::for_woven_only());
    assert_eq!(
        sign_in::signs_woven_out(Cli::Claude),
        format!(
            "This signs {} out of Claude. Your Claude account and other apps stay signed in.",
            crate::product::PRODUCT
        )
    );
    let lines = crate::heard::take();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with(&format!("browser: page {tab} back "))),
        "{lines:#?}"
    );
    let kept = std::fs::read_to_string(&saved).unwrap();
    let parts = [
        "code=",
        "made-up-code-0004",
        "made-up-state-0003",
        "localhost:49999",
        "/callback",
        "claude.com",
    ];
    for part in parts {
        assert!(
            !kept.contains(part),
            "the saved settings keep {part}: {kept}"
        );
        let named = lines.iter().find(|line| line.contains(part));
        assert_eq!(named, None, "a line names {part}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}
