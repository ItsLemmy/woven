use std::path::Path;

use super::*;
use crate::agents::task::NameEnded;

const ASKED: &str = "Find me a flight to Lisbon in May";

fn namer_cli(answer: &str) -> PathBuf {
    namer_cli_after(answer, 0)
}

fn namer_cli_after(answer: &str, seconds: u64) -> PathBuf {
    let program = fake_cli("namer");
    let said = json!({
        "type": "result",
        "is_error": false,
        "structured_output": { "name": answer },
    });
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n\
         --version) echo '2.1.400 (Claude Code)'; exit 0;;\n\
         --print) echo \"$*\" > \"$0.args\"; cat > \"$0.handed\"; sleep {seconds}; echo '{said}'; exit 0;;\n\
         esac\nexec cat > \"$0.in\"\n"
    );
    std::fs::write(&program, script).unwrap();
    run_once_free(&program);
    program
}

fn naming(agents: &Entity<Agents>, agent: &str, cx: &mut TestAppContext) -> bool {
    agents.read_with(cx, |agents, _| agents.naming(agent))
}

fn named(agents: &Entity<Agents>, agent: &str, cx: &mut TestAppContext) {
    for _ in 0..500 {
        cx.run_until_parked();
        if !naming(agents, agent, cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the thread was still being named after five seconds");
}

fn names_ended(agents: &Entity<Agents>, cx: &mut TestAppContext) -> Vec<NameEnded> {
    agents.update(cx, |agents, _| agents.take_names_ended())
}

const ASK: u64 = 1;

fn ended_as(asked: u64, agent: &str, undo: Option<(&str, bool)>) -> NameEnded {
    NameEnded {
        asked,
        agent: agent.to_string().into(),
        undo: undo.map(|(title, user_named)| (title.into(), user_named)),
    }
}

fn ended(agent: &str, undo: Option<(&str, bool)>) -> Vec<NameEnded> {
    vec![ended_as(ASK, agent, undo)]
}

fn generate_as(agents: &Entity<Agents>, agent: &str, asked: u64, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| {
        agents.task_action(agent, TaskAction::GenerateName(asked), cx)
    });
}

fn generate(agents: &Entity<Agents>, agent: &str, cx: &mut TestAppContext) {
    generate_as(agents, agent, ASK, cx);
}

#[gpui::test]
fn generate_name_names_a_thread_from_what_it_was_asked(cx: &mut TestAppContext) {
    let program = namer_cli("Flights to Lisbon");
    let (agents, _browser) = ready(Some(program.clone()), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();
    assert!(agents.read_with(cx, |agents, _| agents.names_thread(&agent)));

    generate(&agents, &agent, cx);
    assert!(card_of(&agents, cx).naming, "its line shows no progress");
    named(&agents, &agent, cx);

    let card = card_of(&agents, cx);
    assert_eq!(
        (card.title.as_ref(), card.naming),
        ("Flights to Lisbon", false)
    );
    assert_eq!(
        names_ended(&agents, cx),
        ended(&agent, Some((ASKED, false)))
    );
    let user_named = agents.read_with(cx, |agents, _| agents.task(&agent).unwrap().user_named);
    assert!(user_named, "a generated name isn't kept as the user's");
    let handed = std::fs::read_to_string(program.with_extension("handed")).unwrap();
    assert!(handed.contains(ASKED), "{handed}");
    let args = std::fs::read_to_string(program.with_extension("args")).unwrap();
    assert!(args.contains("--model haiku"), "{args}");
    assert!(args.contains("--strict-mcp-config"), "{args}");
    assert!(!args.contains("--mcp-config"), "{args}");
}

#[gpui::test]
fn a_users_rename_while_naming_wins(cx: &mut TestAppContext) {
    let program = namer_cli("Flights to Lisbon");
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();

    generate(&agents, &agent, cx);
    agents.update(cx, |agents, cx| {
        agents.task_action(&agent, TaskAction::Rename("Lisbon in May".into()), cx)
    });
    assert!(!naming(&agents, &agent, cx));
    assert_eq!(names_ended(&agents, cx), ended(&agent, None));
    for _ in 0..20 {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(card_of(&agents, cx).title.as_ref(), "Lisbon in May");
}

#[gpui::test]
fn an_answer_that_isnt_a_name_leaves_the_title(cx: &mut TestAppContext) {
    let program = namer_cli(&"x".repeat(crate::agents::task::TITLE_KEPT + 1));
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();
    let before = card_of(&agents, cx).title;

    generate(&agents, &agent, cx);
    named(&agents, &agent, cx);
    assert_eq!(card_of(&agents, cx).title, before);
    assert_eq!(names_ended(&agents, cx), ended(&agent, None));
}

#[gpui::test]
fn a_name_the_thread_already_has_leaves_nothing_to_undo(cx: &mut TestAppContext) {
    let program = namer_cli("Flights to Lisbon");
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();
    agents.update(cx, |agents, cx| {
        agents.task_action(&agent, TaskAction::Rename("Flights to Lisbon".into()), cx)
    });

    generate(&agents, &agent, cx);
    named(&agents, &agent, cx);
    assert_eq!(card_of(&agents, cx).title.as_ref(), "Flights to Lisbon");
    assert_eq!(names_ended(&agents, cx), ended(&agent, None));
}

#[gpui::test]
fn a_second_ask_while_naming_ends_at_once_and_the_first_keeps_its_undo(cx: &mut TestAppContext) {
    let program = namer_cli_after("Flights to Lisbon", 1);
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();

    generate_as(&agents, &agent, 1, cx);
    generate_as(&agents, &agent, 2, cx);
    assert_eq!(names_ended(&agents, cx), [ended_as(2, &agent, None)]);
    named(&agents, &agent, cx);
    assert_eq!(
        names_ended(&agents, cx),
        [ended_as(1, &agent, Some((ASKED, false)))]
    );
}

#[gpui::test]
fn an_ask_that_cant_start_ends_at_once_with_nothing_to_undo(cx: &mut TestAppContext) {
    let program = namer_cli("Flights to Lisbon");
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();

    generate(&agents, "gone", cx);
    assert_eq!(names_ended(&agents, cx), ended("gone", None));
    set_found(&agents, Ready::SignedOut, cx);
    generate(&agents, &agent, cx);
    assert_eq!(names_ended(&agents, cx), ended(&agent, None));
    set_found(&agents, Ready::SignedIn, cx);
    agents.update(cx, |agents, cx| agents.set_threads(false, cx));
    generate(&agents, &agent, cx);
    assert_eq!(names_ended(&agents, cx), ended(&agent, None));
}

#[gpui::test]
fn an_archived_thread_is_never_handed_to_be_named(cx: &mut TestAppContext) {
    let program = namer_cli("Flights to Lisbon");
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();

    agents.update(cx, |agents, cx| agents.dismiss_task(&agent, cx));
    assert!(!agents.read_with(cx, |agents, _| agents.names_thread(&agent)));
    generate(&agents, &agent, cx);
    assert!(!naming(&agents, &agent, cx));
    assert_eq!(names_ended(&agents, cx), ended(&agent, None));
}

#[gpui::test]
fn no_signed_in_cli_names_no_thread(cx: &mut TestAppContext) {
    let program = namer_cli("Flights to Lisbon");
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();

    set_found(&agents, Ready::SignedOut, cx);
    assert!(!agents.read_with(cx, |agents, _| agents.names_thread(&agent)));
    generate(&agents, &agent, cx);
    assert!(!naming(&agents, &agent, cx));

    set_found(&agents, Ready::SignedIn, cx);
    agents.update(cx, |agents, cx| agents.set_threads(false, cx));
    assert!(!agents.read_with(cx, |agents, _| agents.names_thread(&agent)));
}

fn run_folder(agents: &Entity<Agents>, agent: &str, cx: &mut TestAppContext) -> PathBuf {
    agents.read_with(cx, |agents, _| {
        agents.tasks.naming[agent].1.folder().to_path_buf()
    })
}

fn settled(folder: &Path, agents: &Entity<Agents>, cx: &mut TestAppContext) {
    for _ in 0..500 {
        cx.run_until_parked();
        if !folder.exists() {
            assert!(agents.read_with(cx, |agents, _| agents.tasks.naming.is_empty()));
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the naming still ran after five seconds");
}

#[gpui::test]
fn archiving_a_thread_stops_its_naming_and_drops_the_name(cx: &mut TestAppContext) {
    let program = namer_cli_after("Flights to Lisbon", 1);
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();
    let before = agents.read_with(cx, |agents, _| agents.task(&agent).unwrap().title.clone());

    generate(&agents, &agent, cx);
    let folder = run_folder(&agents, &agent, cx);
    agents.update(cx, |agents, cx| agents.dismiss_task(&agent, cx));
    assert!(!naming(&agents, &agent, cx));
    assert_eq!(names_ended(&agents, cx), ended(&agent, None));
    settled(&folder, &agents, cx);
    assert_eq!(names_ended(&agents, cx), Vec::new());
    let title = agents.read_with(cx, |agents, _| agents.task(&agent).unwrap().title.clone());
    assert_eq!(title, before);
}

#[gpui::test]
fn quitting_stops_every_naming(cx: &mut TestAppContext) {
    let program = namer_cli_after("Flights to Lisbon", 1);
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();

    generate(&agents, &agent, cx);
    agents.update(cx, |agents, cx| agents.end_tasks(false, cx));
    assert!(agents.read_with(cx, |agents, _| agents.tasks.naming.is_empty()));
}

#[gpui::test]
fn turning_threads_off_stops_their_naming(cx: &mut TestAppContext) {
    let program = namer_cli_after("Flights to Lisbon", 1);
    let (agents, _browser) = ready(Some(program), cx);
    let agent = start(&agents, ASKED, cx);
    cx.run_until_parked();

    generate(&agents, &agent, cx);
    agents.update(cx, |agents, cx| agents.set_threads(false, cx));
    assert!(!naming(&agents, &agent, cx));
    assert_eq!(names_ended(&agents, cx), ended(&agent, None));
}

#[gpui::test]
fn a_private_windows_thread_is_never_handed_to_be_named(cx: &mut TestAppContext) {
    const PRIVATE: u64 = 9;
    let program = namer_cli("Flights to Lisbon");
    let (agents, browser) = ready(Some(program), cx);
    browser.private.borrow_mut().push(PRIVATE);
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(Cli::Claude, ASKED, page(), PRIVATE, Tier::default(), cx)
        })
        .expect("started");
    cx.run_until_parked();
    assert!(!agents.read_with(cx, |agents, _| agents.names_thread(&agent)));
    generate(&agents, &agent, cx);
    assert!(!naming(&agents, &agent, cx));
}
