use std::sync::Arc;

use super::switched::{browser_with, done, pick, says_switched};
use super::*;
use crate::agents::model::Wire;
use crate::agents::model::chatgpt::ChatGpt;
use crate::agents::model::http;
use crate::agents::model::tests::{Answer, RECORDED, Stand, endpoint, events, stand};
use crate::agents::task::{Road, TaskAction};
use crate::agents::tier::Tier;
use crate::agents::turns::run::Account;

fn recorded() -> Answer {
    Answer::Send(format!(
        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{RECORDED}",
        RECORDED.len()
    ))
}

fn said(text: &str) -> Answer {
    events(&[
        json!({ "type": "response.output_text.delta", "delta": text }),
        json!({ "type": "response.completed", "response": {} }),
    ])
}

fn chatgpt(stand: &Stand) -> Account {
    let endpoint = Arc::new(endpoint(stand));
    let models = http::list(&ChatGpt, &endpoint).expect("its listing");
    Account {
        id: ChatGpt.id().into(),
        maker: ChatGpt.name().into(),
        wire: &ChatGpt,
        endpoint,
        models,
    }
}

fn effort_sent(stand: &Stand, at: usize) -> Value {
    let seen = stand.seen.lock().unwrap();
    assert!(
        seen[at].head.starts_with("post /responses"),
        "{}",
        seen[at].head
    );
    serde_json::from_str::<Value>(&seen[at].body).unwrap()["reasoning"]["effort"].clone()
}

#[test]
fn chatgpt_is_one_more_account_whose_levels_and_default_come_from_its_list() {
    let stand = stand(vec![recorded()]);
    let agents = crate::model_menu::account_agents(&[chatgpt(&stand)]);
    let [agent] = &agents[..] else {
        panic!("one account: {agents:?}");
    };
    assert_eq!(agent.name, "ChatGPT");
    assert!(crate::model_menu::mark(agent).is_some());
    assert_eq!(agent.efforts("gpt-5.1"), ["low", "medium", "high"]);
    assert_eq!(agent.efforts(""), ["low", "medium", "high", "xhigh"]);
    assert_eq!(
        crate::model_menu::effort_default_on(agent, ""),
        Some("medium")
    );
    assert_eq!(
        crate::model_menu::effort_default_on(agent, "gpt-5.1"),
        Some("high")
    );
    assert_eq!(
        crate::model_menu::effort_default_on(agent, "gpt-5.1-codex-mini"),
        Some("medium")
    );
}

#[gpui::test]
fn a_chatgpt_thread_sends_its_models_default_level_and_then_the_picked_one(
    cx: &mut TestAppContext,
) {
    let stand = stand(vec![recorded(), said("Found it."), said("Looked harder.")]);
    let (_, agents) = browser_with(None, vec![chatgpt(&stand)], cx);
    let road = agents.read_with(cx, |agents, _| agents.loop_road("chatgpt", Some("gpt-5.1")));
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(road?, "Find the receipt", None, 1, Tier::default(), cx)
        })
        .expect("started");
    done(&agents, &agent, cx);
    assert_eq!(effort_sent(&stand, 1), "high");
    let chip = agents.read_with(cx, |agents, cx| {
        agents.conversation(&agent, cx).unwrap().effort
    });
    let (levels, default, picked) = chip.expect("an effort chip");
    assert_eq!(
        (levels, default, picked),
        (vec!["low", "medium", "high"], Some("high"), None)
    );

    agents.update(cx, |agents, cx| {
        agents.task_action(&agent, TaskAction::PickEffort(Some("low".into())), cx)
    });
    agents.update(cx, |agents, cx| agents.reply(&agent, "Look again.", cx));
    done(&agents, &agent, cx);
    assert_eq!(effort_sent(&stand, 2), "low");
}

#[cfg(unix)]
#[gpui::test]
fn a_thread_moves_from_claude_to_chatgpt_mid_thread_and_its_next_message_runs_there(
    cx: &mut TestAppContext,
) {
    use crate::agents::ready::{Found, Ready};
    use crate::agents::runner::{self, Cli};
    let stand = stand(vec![recorded(), said("Booked for eight.")]);
    let (_, agents) = browser_with(None, vec![chatgpt(&stand)], cx);
    let program = super::switched::fake_program("chatgpt");
    agents.update(cx, |agents, _| {
        let found = Found {
            ready: Ready::SignedIn,
            program: Some(program.clone()),
            ..Default::default()
        };
        agents.tasks.found.insert(Cli::Claude, found);
        agents.tasks.default = Some(Cli::Claude);
    });
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(Cli::Claude, "Book the table", None, 1, Tier::default(), cx)
        })
        .expect("started");
    agents.update(cx, |agents, cx| {
        let run = agents.run_of(&agent);
        for out in [
            runner::Out::Said("The table at eight is free.".into()),
            runner::Out::Ended(None),
        ] {
            let agent = agent.clone();
            agents.task_said(runner::Event { agent, run, out }, cx);
        }
    });
    pick(&agents, &agent, "chatgpt", "gpt-5.1-codex-max", cx);
    says_switched(&agents, &agent, "gpt-5.1-codex-max", cx);
    let road = agents.read_with(cx, |agents, _| agents.task(&agent).unwrap().road.clone());
    assert_eq!(
        road,
        Some(Road::Loop {
            account: "chatgpt".into(),
            model: "gpt-5.1-codex-max".into()
        })
    );
    agents.update(cx, |agents, cx| agents.reply(&agent, "Book it.", cx));
    done(&agents, &agent, cx);
    assert_eq!(effort_sent(&stand, 1), "medium");
    let seen = stand.seen.lock().unwrap();
    let body: Value = serde_json::from_str(&seen[1].body).unwrap();
    assert_eq!(body["model"], "gpt-5.1-codex-max");
    let input = body["input"].to_string();
    for said in ["Book the table", "The table at eight is free.", "Book it."] {
        assert!(input.contains(said), "{said}: {input}");
    }
}
