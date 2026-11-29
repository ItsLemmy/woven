//! A thread's trace shows work from the moment the user sends (#4527): the stretch's head stands
//! at once, its time counts from the send, and Thinking stands under its last step while the
//! model works between steps, gone once a step comes, the model writes or the turn ends. Each
//! road's run is written in its own event shapes and read by its own reader: Claude's stream,
//! Codex's notifications, and the deltas of ilo's own loop.

use std::time::Instant;

use super::*;
use crate::agents::codex;
use crate::agents::model::{Caps, Delta, Part, Stop};
use crate::agents::task::{Line, Trace, TraceItem};
use crate::agents::turns::{Step, Turns};

/// One road's run, what its model says between two steps and as it ends, as its reader hands it
/// on.
#[derive(Clone, Copy, Debug)]
enum Road {
    Claude,
    Codex,
    Loop,
}

const ROADS: [Road; 3] = [Road::Claude, Road::Codex, Road::Loop];

fn launch(cli: Cli) -> runner::Launch {
    runner::Launch {
        cli,
        program: PathBuf::from("/usr/local/bin/claude"),
        path: None,
        dir: PathBuf::from("/tmp/Tasks/task-1"),
        config: PathBuf::from("/tmp/Tasks/task-1.json"),
        server: crate::agents::runner::Server {
            command: "/app/mcp-bridge".into(),
            args: vec!["/profile/agents.sock".into()],
            token: "secret".into(),
        },
        model: None,
        effort: None,
        instructions: "Work in the browser.".into(),
        tools: vec!["list_tabs".into(), "finish".into()],
        wall: None,
        reads: Vec::new(),
        pictures: Vec::new(),
    }
}

fn claude(lines: &[Value]) -> Vec<Out> {
    let mut turn = runner::Turn::of(&launch(Cli::Claude));
    (lines.iter())
        .flat_map(|line| runner::claude_read(line, &mut turn))
        .collect()
}

fn codex(lines: &[Value]) -> Vec<Out> {
    let (state, stdin) = (codex::State::default(), std::sync::Mutex::new(None));
    let launch = launch(Cli::Codex);
    (lines.iter())
        .flat_map(|line| codex::read(line, &state, &stdin, &launch))
        .collect()
}

/// The loop's outs of one model call that streams `deltas`.
fn looped(deltas: Vec<Delta>) -> Vec<Out> {
    let mut turns = Turns::new(Caps::plain(100_000), "Work.".into(), Vec::new(), None, 100);
    let steps = turns.say(vec![Part::Text("Which tabs are open?".into())], false);
    let turn = (steps.iter())
        .find_map(|step| match step {
            Step::Model { turn, .. } => Some(*turn),
            _ => None,
        })
        .expect("a model call");
    let now = Instant::now();
    (deltas.into_iter())
        .flat_map(|delta| turns.delta(turn, delta, now))
        .filter_map(|step| match step {
            Step::Out(out) => Some(out),
            // As its run says it (turns/run.rs); a failure here is none of these runs'.
            Step::Ended(_) => Some(Out::Ended(None)),
            _ => None,
        })
        .collect()
}

impl Road {
    /// As the model starts a call: what it writes before its words come.
    fn starts(self) -> Vec<Out> {
        match self {
            Road::Claude => claude(&[json!({ "type": "stream_event",
                "event": { "type": "message_start", "message": {} } })]),
            // Codex says nothing as its turn starts.
            Road::Codex => codex(&[json!({ "method": "turn/started",
                "params": { "turn": { "id": "u1" } } })]),
            Road::Loop => looped(Vec::new()),
        }
    }

    /// Its words between two steps, and its next call.
    fn between(self) -> Vec<Out> {
        let words = "Looking at the tabs.";
        match self {
            Road::Claude => claude(&[json!({ "type": "assistant", "message": { "content": [
                { "type": "text", "text": words },
                { "type": "tool_use", "name": format!("mcp__{}__list_tabs", runner::SERVER),
                  "input": {} },
            ] } })]),
            Road::Codex => codex(&[json!({ "method": "item/completed",
                "params": { "item": { "type": "agentMessage", "text": words } } })]),
            Road::Loop => looped(vec![
                Delta::Text(words.into()),
                Delta::Call {
                    id: "u1".into(),
                    name: "list_tabs".into(),
                    args: json!({}),
                },
                Delta::Ended(Stop::Calls),
            ]),
        }
    }

    /// Its answer, which ends the turn.
    fn ends(self) -> Vec<Out> {
        let words = "There are two tabs.";
        match self {
            Road::Claude => claude(&[
                json!({ "type": "assistant", "message": { "content": [
                    { "type": "text", "text": words }] } }),
                json!({ "type": "result", "subtype": "success", "is_error": false,
                    "result": words }),
            ]),
            Road::Codex => codex(&[
                json!({ "method": "item/completed",
                    "params": { "item": { "type": "agentMessage", "text": words } } }),
                json!({ "method": "turn/completed",
                    "params": { "turn": { "id": "u1", "status": "completed" } } }),
            ]),
            Road::Loop => looped(vec![Delta::Text(words.into()), Delta::Ended(Stop::Done)]),
        }
    }
}

fn says(agents: &Entity<Agents>, agent: &str, outs: Vec<Out>, cx: &mut TestAppContext) {
    for out in outs {
        said(agents, agent, out, cx);
    }
}

/// The thread calls a tool: its step, under way until `answer` ends it.
fn begin(agents: &Entity<Agents>, agent: &str, id: u64, cx: &mut TestAppContext) {
    let (reply, _) = mpsc::channel();
    let call = Call {
        id,
        agent: agent.into(),
        connection: 1,
        tool: "list_tabs".into(),
        arguments: json!({}),
        reply,
        at: Instant::now(),
    };
    agents.update(cx, |agents, cx| agents.handle(Event::Call(call), cx));
    cx.run_until_parked();
}

/// The call `id`'s answer has gone back to the thread: its step is done.
fn answer(agents: &Entity<Agents>, agent: &str, id: u64, cx: &mut TestAppContext) {
    let answered = Event::Answered {
        agent: agent.into(),
        id,
        at: Instant::now(),
        error: None,
        kind: None,
        image: None,
        notes: None,
    };
    agents.update(cx, |agents, cx| agents.handle(answered, cx));
}

/// A step that starts and is done.
fn step(agents: &Entity<Agents>, agent: &str, id: u64, cx: &mut TestAppContext) {
    begin(agents, agent, id, cx);
    answer(agents, agent, id, cx);
}

fn lines(agents: &Entity<Agents>, agent: &str, cx: &mut TestAppContext) -> Vec<Line> {
    agents.read_with(cx, |agents, cx| {
        agents.conversation(agent, cx).unwrap().lines
    })
}

/// The turn's stretch, the last trace of the conversation.
fn stretch(agents: &Entity<Agents>, agent: &str, cx: &mut TestAppContext) -> Trace {
    let lines = lines(agents, agent, cx);
    (lines.iter().rev())
        .find_map(|line| match line {
            Line::Trace(trace) => Some(trace.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no stretch: {lines:?}"))
}

fn thinks(trace: &Trace) -> bool {
    trace
        .items
        .iter()
        .any(|item| matches!(item, TraceItem::Thinking))
}

/// On each road: the head stands from the send and counts from it, Thinking sits under the
/// last step in each gap between steps and goes as the next lands or the model writes, and
/// once the turn is over nothing thinks.
#[gpui::test]
fn the_stretch_heads_from_the_send_and_thinks_between_steps(cx: &mut TestAppContext) {
    for road in ROADS {
        let (agents, _) = ready(Some(fake_cli("from-send")), cx);
        let before = Instant::now();
        let agent = start(&agents, "Which tabs are open?", cx);
        let sent = Instant::now();
        // At the send: the head, counting from it, and Thinking under it.
        let head = stretch(&agents, &agent, cx);
        assert!(head.running && head.took.is_none(), "{road:?}: {head:?}");
        let started = head.started.expect("its time");
        assert!(
            before <= started && started <= sent,
            "{road:?}: the head counts from {started:?}, not the send"
        );
        assert_eq!(head.items, [TraceItem::Thinking], "{road:?}");
        says(&agents, &agent, road.starts(), cx);
        assert!(
            thinks(&stretch(&agents, &agent, cx)),
            "{road:?}: a call's start"
        );

        // The first step takes Thinking's place while it's under way, and the head keeps the
        // send's time.
        begin(&agents, &agent, 1, cx);
        let first = stretch(&agents, &agent, cx);
        assert!(!thinks(&first), "{road:?}: under way: {first:?}");
        answer(&agents, &agent, 1, cx);
        let first = stretch(&agents, &agent, cx);
        assert_eq!(
            first.started,
            Some(started),
            "{road:?}: the first step moved it"
        );
        assert_eq!(first.steps(), 1, "{road:?}: {first:?}");
        // Done, with nothing under way: Thinking, under it.
        assert_eq!(
            first.items.last(),
            Some(&TraceItem::Thinking),
            "{road:?}: nothing shows the model works"
        );

        // Its words and its next call, then the second step: Thinking under the last alone.
        says(&agents, &agent, road.between(), cx);
        step(&agents, &agent, 2, cx);
        let second = stretch(&agents, &agent, cx);
        let thinking: Vec<usize> = (second.items.iter().enumerate())
            .filter(|(_, item)| matches!(item, TraceItem::Thinking))
            .map(|(at, _)| at)
            .collect();
        assert_eq!(
            thinking,
            [second.items.len() - 1],
            "{road:?}: {:?}",
            second.items
        );
        assert_eq!(second.started, Some(started), "{road:?}");

        // The answer ends it: no Thinking, and the head is over.
        says(&agents, &agent, road.ends(), cx);
        let done = stretch(&agents, &agent, cx);
        assert!(!done.running && done.took.is_some(), "{road:?}: {done:?}");
        assert!(!thinks(&done), "{road:?}: thinks once done");
    }
}

/// While the model writes, its words are the work: Thinking goes as they come.
#[gpui::test]
fn thinking_goes_while_the_model_writes(cx: &mut TestAppContext) {
    let (agents, _) = ready(Some(fake_cli("from-send-writes")), cx);
    let agent = start(&agents, "Which tabs are open?", cx);
    step(&agents, &agent, 1, cx);
    assert!(thinks(&stretch(&agents, &agent, cx)));
    // Claude's stream, its first words.
    let piece = |event: Value| json!({ "type": "stream_event", "event": event });
    says(
        &agents,
        &agent,
        claude(&[
            piece(json!({ "type": "message_start", "message": {} })),
            piece(json!({ "type": "content_block_start",
                "content_block": { "type": "text", "text": "" } })),
            piece(json!({ "type": "content_block_delta",
                "delta": { "type": "text_delta", "text": "Two" } })),
        ]),
        cx,
    );
    assert!(!thinks(&stretch(&agents, &agent, cx)), "it writes");
}

/// A reply's stretch counts from the reply, not from the step that follows it.
#[gpui::test]
fn a_replys_stretch_counts_from_the_reply(cx: &mut TestAppContext) {
    let (agents, _) = ready(Some(fake_cli("from-send-reply")), cx);
    let agent = start(&agents, "Which tabs are open?", cx);
    step(&agents, &agent, 1, cx);
    says(&agents, &agent, Road::Claude.ends(), cx);
    let before = Instant::now();
    agents.update(cx, |agents, cx| agents.reply(&agent, "And the third?", cx));
    let sent = Instant::now();
    let head = stretch(&agents, &agent, cx);
    assert!(head.running, "{head:?}");
    assert_eq!(head.items, [TraceItem::Thinking]);
    step(&agents, &agent, 2, cx);
    let started = stretch(&agents, &agent, cx).started.unwrap();
    assert!(before <= started && started <= sent, "{started:?}");
}

/// Before the agent names it, the header holds the request's first line, so the name takes its
/// place on the same one line.
#[gpui::test]
fn the_title_before_the_name_is_the_requests_first_line(cx: &mut TestAppContext) {
    let (agents, _) = ready(Some(fake_cli("from-send-title")), cx);
    let agent = start(
        &agents,
        "\n  Find two tickets  \nin the stalls, for Saturday",
        cx,
    );
    let title = agents.read_with(cx, |agents, _| agents.task(&agent).unwrap().title.clone());
    assert_eq!(title.as_ref(), "Find two tickets");
}
