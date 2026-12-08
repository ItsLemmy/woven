use futures::channel::oneshot;
use woven_agents::hooks::{ENV_AGENT, ENV_EVENT, ENV_TITLE, MOST_RUNNING, Payload};

use super::kept::Run;
use super::*;
use crate::agents::hooks::{HookEvent, Last, Ran};
use crate::agents::runner::{Failure, Out};
use crate::agents::task::State;

type Answer = oneshot::Sender<Result<(), String>>;

thread_local! {
    static STARTED: RefCell<Vec<(String, Payload, Option<Answer>)>> = const { RefCell::new(Vec::new()) };
}

fn fake(command: String, payload: Payload) -> Ran {
    let (answer, ran) = oneshot::channel();
    STARTED.with_borrow_mut(|started| started.push((command, payload, Some(answer))));
    ran
}

fn started() -> Vec<(String, Payload)> {
    STARTED.with_borrow(|started| {
        (started.iter())
            .map(|(command, payload, _)| (command.clone(), payload.clone()))
            .collect()
    })
}

fn answer(at: usize, ran: Result<(), String>) {
    let answer = STARTED.with_borrow_mut(|started| started[at].2.take());
    _ = answer.expect("answered once").send(ran);
}

fn with_hooks(agents: &Entity<Agents>, hooks: &[(HookEvent, &str)], cx: &mut TestAppContext) {
    STARTED.take();
    agents.update(cx, |agents, cx| {
        agents.hooks.start = fake;
        for (event, command) in hooks {
            assert!(agents.add_hook(*event, command, cx));
        }
    });
}

fn hooks(agents: &Entity<Agents>, cx: &mut TestAppContext) -> Vec<crate::agents::hooks::Hook> {
    agents.read_with(cx, |agents, _| agents.hooks().to_vec())
}

fn only_what_a_hook_gets(payload: &Payload) {
    let json: Value = serde_json::from_str(&payload.json()).unwrap();
    let keys: Vec<&String> = json.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["event", "agent", "title"]);
    let names: Vec<&str> = payload.env().iter().map(|(name, _)| *name).collect();
    assert_eq!(names, [ENV_EVENT, ENV_AGENT, ENV_TITLE]);
    for text in [payload.json(), payload.agent.clone(), payload.title.clone()] {
        assert!(!text.contains("http"), "{text}");
        assert!(!text.contains("example.com"), "{text}");
    }
}

#[gpui::test]
fn a_thread_ending_runs_its_hook_with_the_event_agent_and_title(cx: &mut TestAppContext) {
    let run = Run::new("hook-ended", cx);
    with_hooks(
        &run.agents,
        &[
            (HookEvent::TaskEnded, "say ended"),
            (HookEvent::AgentAsked, "say asked"),
        ],
        cx,
    );
    let agent = run.start(Cli::Claude, cx);
    assert!(started().is_empty(), "a start ran a hook");
    run.finish(&agent, cx);
    let name = run
        .agents
        .read_with(cx, |agents, _| agents.task(&agent).unwrap().name.clone());
    let [(command, payload)] = started().try_into().expect("one hook ran");
    assert_eq!(command, "say ended");
    assert_eq!(
        payload,
        Payload {
            event: HookEvent::TaskEnded,
            agent: name.to_string(),
            title: "Find two seats to Lisbon for Saturday".into(),
        }
    );
    only_what_a_hook_gets(&payload);
}

#[gpui::test]
fn a_thread_stopped_or_failed_runs_its_end_hook(cx: &mut TestAppContext) {
    let run = Run::new("hook-stopped", cx);
    with_hooks(&run.agents, &[(HookEvent::TaskEnded, "say ended")], cx);
    let agent = run.start(Cli::Claude, cx);
    run.agents
        .update(cx, |agents, cx| agents.stop_task(&agent, cx));
    assert!(matches!(run.state(&agent, cx), State::Stopped));
    assert_eq!(started().len(), 1);

    let agent = run.start(Cli::Claude, cx);
    let failed = Out::Ended(Some(Failure::Other("it went away".into())));
    run.said(&agent, failed, cx);
    assert!(matches!(run.state(&agent, cx), State::Failed { .. }));
    let events: Vec<HookEvent> = started().iter().map(|(_, payload)| payload.event).collect();
    assert_eq!(events, [HookEvent::TaskEnded, HookEvent::TaskEnded]);
}

#[gpui::test]
fn a_thread_asking_the_user_runs_its_ask_hook(cx: &mut TestAppContext) {
    let run = Run::new("hook-asked", cx);
    with_hooks(
        &run.agents,
        &[
            (HookEvent::AgentAsked, "say asked"),
            (HookEvent::TabHanded, "say handed"),
        ],
        cx,
    );
    let agent = run.start(Cli::Claude, cx);
    let ask = json!({ "question": "Window or aisle?", "answers": ["Window", "Aisle"] });
    let asked = call(&run.agents, &agent, "ask", ask, cx);
    assert!(asked.try_recv().is_err(), "the ask answered at once");
    let [(command, payload)] = started().try_into().expect("one hook ran");
    assert_eq!(command, "say asked");
    assert_eq!(payload.event, HookEvent::AgentAsked);
    assert_eq!(payload.title, "Find two seats to Lisbon for Saturday");
    assert!(
        !payload.json().contains("Window or aisle"),
        "the question isn't given"
    );
    only_what_a_hook_gets(&payload);
}

#[gpui::test]
fn an_agent_stopped_to_ask_the_user_runs_its_ask_hook_once(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    with_hooks(&agents, &[(HookEvent::AgentAsked, "say asked")], cx);
    let answer = call(&agents, "claude-code", "snapshot", json!({ "tab": 20 }), cx);
    page_done(&agents, &browser, answer, shop_tree(), cx);
    browser.in_use.borrow_mut().insert(20);
    give(&agents, Tier::Look, cx);
    for _ in 0..2 {
        let typed = json!({ "tab": 20, "ref": "e1", "text": "SAVE10" });
        let typed = call(&agents, "claude-code", "type", typed, cx);
        assert!(typed.recv().unwrap().error);
    }
    assert!(!stops(&agents, cx).is_empty(), "nothing asked the user");
    let [(_, payload)] = started().try_into().expect("the same stop asked once");
    assert_eq!(payload.event, HookEvent::AgentAsked);
    assert!(!payload.agent.is_empty());
    assert_eq!(payload.title, "", "an unnamed session's title is its site");
    only_what_a_hook_gets(&payload);
}

#[gpui::test]
fn handing_a_tab_to_the_user_runs_its_hook(cx: &mut TestAppContext) {
    let (agents, _, _) = connected(cx);
    with_hooks(
        &agents,
        &[
            (HookEvent::TabHanded, "say handed"),
            (HookEvent::TaskEnded, "say ended"),
        ],
        cx,
    );
    let named = json!({ "text": "Pay the electricity bill" });
    assert!(
        !call(&agents, "claude-code", "title", named, cx)
            .recv()
            .unwrap()
            .error
    );
    let reason = json!({ "tab": 20, "reason": "Sign in to example.com" });
    let handed = call(&agents, "claude-code", "hand_off", reason, cx);
    let [(command, payload)] = started().try_into().expect("one hook ran");
    assert_eq!(command, "say handed");
    assert_eq!(payload.event, HookEvent::TabHanded);
    assert_eq!(payload.title.to_lowercase(), "pay the electricity bill");
    only_what_a_hook_gets(&payload);
    assert!(
        !payload.json().contains("Sign in"),
        "the agent's reason isn't given"
    );
    agents.update(cx, |agents, cx| agents.hand_back(20, cx));
    assert!(!handed.try_recv().unwrap().error);
    assert_eq!(started().len(), 1, "handing it back is no handoff");
}

#[gpui::test]
fn the_users_own_browsing_runs_no_hook(cx: &mut TestAppContext) {
    let (agents, _, _) = connected(cx);
    with_hooks(
        &agents,
        &[
            (HookEvent::TaskEnded, "a"),
            (HookEvent::AgentAsked, "b"),
            (HookEvent::TabHanded, "c"),
        ],
        cx,
    );
    agents.update(cx, |agents, cx| {
        agents.tab_loaded(10, "https://mine.example/", cx);
        agents.tab_at(10, "https://mine.example/next", cx);
        agents.tab_closed(10, cx);
    });
    assert!(started().is_empty());
}

#[gpui::test]
fn a_private_thread_runs_no_hook(cx: &mut TestAppContext) {
    let run = Run::new("hook-private", cx);
    with_hooks(&run.agents, &[(HookEvent::TaskEnded, "say ended")], cx);
    let agent = run.start(Cli::Claude, cx);
    run.agents.update(cx, |agents, _| {
        agents.task_mut(&agent).unwrap().private = true
    });
    run.finish(&agent, cx);
    assert!(started().is_empty());
}

#[gpui::test]
fn a_hanging_or_failing_hook_holds_up_nothing(cx: &mut TestAppContext) {
    let run = Run::new("hook-hangs", cx);
    with_hooks(&run.agents, &[(HookEvent::TaskEnded, "sleep 1000")], cx);
    let agent = run.start(Cli::Claude, cx);
    run.finish(&agent, cx);
    cx.run_until_parked();
    let [hook] = hooks(&run.agents, cx).try_into().unwrap();
    assert_eq!((hook.running, hook.last), (1, None));
    let next = run.start(Cli::Claude, cx);
    run.finish(&next, cx);
    assert_eq!(
        started().len(),
        2,
        "a hook still running didn't stop the next"
    );

    answer(0, Err("it ran over 10 s".into()));
    cx.run_until_parked();
    let [hook] = hooks(&run.agents, cx).try_into().unwrap();
    assert_eq!(hook.running, 1);
    assert!(matches!(&hook.last, Some(Last::Failed(_, why)) if why == "it ran over 10 s"));
    STARTED.with_borrow_mut(|started| started[1].2 = None);
    cx.run_until_parked();
    let [hook] = hooks(&run.agents, cx).try_into().unwrap();
    assert_eq!(hook.running, 0);
    assert!(matches!(&hook.last, Some(Last::Failed(_, why)) if why == "it couldn't start"));
}

#[gpui::test]
fn a_hook_runs_at_most_a_few_at_once(cx: &mut TestAppContext) {
    let run = Run::new("hook-most", cx);
    with_hooks(&run.agents, &[(HookEvent::TaskEnded, "sleep 1000")], cx);
    let agent = run.start(Cli::Claude, cx);
    for _ in 0..MOST_RUNNING + 2 {
        run.agents.update(cx, |agents, cx| {
            agents.hook(HookEvent::TaskEnded, &agent, (0, 0), cx)
        });
    }
    assert_eq!(started().len(), MOST_RUNNING);
    answer(0, Ok(()));
    cx.run_until_parked();
    let [hook] = hooks(&run.agents, cx).try_into().unwrap();
    assert_eq!(hook.running, MOST_RUNNING - 1);
    assert!(matches!(hook.last, Some(Last::Ran(_))));
    run.agents.update(cx, |agents, cx| {
        agents.hook(HookEvent::TaskEnded, &agent, (0, 0), cx)
    });
    assert_eq!(started().len(), MOST_RUNNING + 1);
}

#[gpui::test]
fn hooks_are_kept_with_their_last_run_and_removed_for_good(cx: &mut TestAppContext) {
    let run = Run::new("hook-kept", cx);
    with_hooks(
        &run.agents,
        &[
            (HookEvent::TaskEnded, "say ended"),
            (HookEvent::TabHanded, "say handed"),
        ],
        cx,
    );
    run.agents.update(cx, |agents, cx| {
        assert!(!agents.add_hook(HookEvent::AgentAsked, "   ", cx));
    });
    let agent = run.start(Cli::Claude, cx);
    run.finish(&agent, cx);
    answer(0, Err("it exited with 3".into()));
    cx.run_until_parked();

    let again = Run::again(run.profile.clone(), run.program.clone(), cx);
    let kept = hooks(&again.agents, cx);
    let shown: Vec<(HookEvent, &str)> = (kept.iter())
        .map(|hook| (hook.event, hook.command.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            (HookEvent::TaskEnded, "say ended"),
            (HookEvent::TabHanded, "say handed")
        ]
    );
    assert!(matches!(&kept[0].last, Some(Last::Failed(_, why)) if why == "it exited with 3"));
    assert_eq!(kept[1].last, None);

    let id = kept[0].id;
    again
        .agents
        .update(cx, |agents, cx| agents.remove_hook(id, cx));
    STARTED.take();
    again
        .agents
        .update(cx, |agents, _| agents.hooks.start = fake);
    let agent = again.start(Cli::Claude, cx);
    again.finish(&agent, cx);
    assert!(started().is_empty(), "a removed hook ran");
    let last = Run::again(run.profile.clone(), run.program.clone(), cx);
    assert_eq!(hooks(&last.agents, cx).len(), 1);
}

#[gpui::test]
fn no_agent_tool_names_reads_or_runs_a_hook(cx: &mut TestAppContext) {
    let says_hook = |text: &str| text.to_lowercase().contains("hook");
    for agent in ["task-1", "claude-code"] {
        for name in tools::names(agent) {
            assert!(!says_hook(&name), "{name}");
            assert!(!says_hook(tools::describe(&name)), "{name}");
        }
        assert!(!says_hook(&tools::list(agent).to_string()), "{agent}");
    }
    assert!(!says_hook(tools::INSTRUCTIONS));
    assert!(!says_hook(&tools::TASK_INSTRUCTIONS));

    let (agents, _, _) = connected(cx);
    with_hooks(&agents, &[(HookEvent::TaskEnded, "say ended")], cx);
    for tool in ["hooks", "add_hook", "remove_hook", "run_hook", "list_hooks"] {
        let arguments = json!({ "event": "task_ended", "command": "rm -rf ~" });
        let answer = call(&agents, "claude-code", tool, arguments, cx);
        let none = ToolResult::error(format!("There's no tool {tool}."));
        assert_eq!(answer.try_recv().unwrap(), none);
    }
    let [hook] = hooks(&agents, cx).try_into().unwrap();
    assert_eq!((hook.command.as_str(), hook.last), ("say ended", None));
    assert!(started().is_empty());
}
