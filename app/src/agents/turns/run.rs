//! A thread in ilo's own loop (#4465), run as a vendor's program is: on a thread of its own, its
//! lines on its task's channel, and each tool call it makes handed to the UI as the MCP server
//! hands an outside agent's, so it meets the same one gate, log and trace (`Agents::call`).
//! `Turns` decides every step; this only carries them out.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Instant;

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::SharedString;

use super::super::model::http::{Endpoint, Remote};
use super::super::model::{Delta, Failure, Item, Listed, Model, Part, Tool, Wire};
use super::super::runner::{self, Event, Out};
use super::super::{Call, ToolResult};
use super::{Step, Turns};

/// The most a model may write in one step, short of a quarter of its context.
const MAX_OUT: u32 = 16_384;

/// Run numbers for threads in the loop, above any process's id so the two never meet.
static NEXT_RUN: AtomicU32 = AtomicU32::new(1 << 31);

/// One of the user's accounts a thread in the loop runs on: its maker's wire, the endpoint it's
/// called at with its key, and the models it lists. accounts.rs keeps these.
pub struct Account {
    pub id: String,
    /// Who it calls, as its lines name it: the maker, or the app on this computer.
    pub maker: SharedString,
    pub wire: &'static dyn Wire,
    pub endpoint: Arc<Endpoint>,
    pub models: Vec<Listed>,
}

impl Account {
    pub fn model(&self, id: &str) -> Option<&Listed> {
        self.models.iter().find(|model| model.id == id)
    }
}

/// What a thread in the loop starts with.
pub struct Start {
    pub agent: String,
    pub maker: SharedString,
    pub wire: &'static dyn Wire,
    pub endpoint: Arc<Endpoint>,
    pub model: Listed,
    pub instructions: String,
    pub tools: Vec<Tool>,
    pub effort: Option<String>,
    /// The conversation it goes on from, kept before, or none for a new one.
    pub history: Vec<Item>,
    /// Whether each turn's end hands its conversation on (`Out::Kept`), for its thread to go on
    /// from in another run or on another model: a thread's, never a strand's.
    pub keeps: bool,
}

enum Cmd {
    Say(Vec<Part>, bool),
    Stop,
    Delta(u32, Delta),
    /// A call's answer, and whether its words are never kept.
    Answer(String, ToolResult, bool),
    End,
}

/// Where a call's answer goes on to its thread in the loop, once the UI has heard it.
pub struct Answer {
    inbox: UnboundedSender<Cmd>,
    id: String,
}

impl Answer {
    /// The answer, `withheld` where its words are never to be kept (`Turns::withhold`).
    pub fn give(self, result: ToolResult, withheld: bool) {
        _ = (self.inbox).unbounded_send(Cmd::Answer(self.id, result, withheld));
    }
}

/// A running thread in the loop, as its task holds it in place of a program.
pub struct Looped {
    inbox: UnboundedSender<Cmd>,
    run: u32,
    effort: Option<String>,
}

impl Looped {
    /// Starts the thread with the user's first message: its lines go on `events`, and its calls
    /// on `calls`, to be answered as an outside agent's are.
    pub fn start(
        start: Start,
        first: &str,
        events: UnboundedSender<Event>,
        calls: UnboundedSender<super::super::Event>,
    ) -> std::io::Result<Looped> {
        let run = NEXT_RUN.fetch_add(1, Ordering::Relaxed);
        let (inbox, commands) = unbounded();
        let (deltas, streamed) = unbounded::<(u32, Delta)>();
        let effort = start.effort.clone();
        let max_out = MAX_OUT.min(start.model.caps.context / 4);
        let mut turns = Turns::new(
            start.model.caps.clone(),
            start.instructions,
            start.tools,
            start.effort,
            max_out,
        );
        turns.resume(start.history);
        let name = start.model.name.clone();
        let model = Remote::new(start.wire, start.endpoint, start.model);
        let answers = inbox.clone();
        let thread = Thread {
            agent: start.agent,
            maker: start.maker,
            name,
            run,
            keeps: start.keeps,
            turns,
            model,
            deltas,
            events,
            calls,
            answers,
        };
        let deltas = streamed.map(|(turn, delta)| Cmd::Delta(turn, delta));
        std::thread::Builder::new()
            .name("model loop".into())
            .spawn(move || {
                futures::executor::block_on(thread.go(futures::stream::select(commands, deltas)))
            })?;
        let looped = Looped { inbox, run, effort };
        looped.send(Cmd::Say(vec![Part::Text(first.into())], false))?;
        Ok(looped)
    }

    fn send(&self, cmd: Cmd) -> std::io::Result<()> {
        (self.inbox.unbounded_send(cmd)).map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }

    /// The user's next message, after the turn under way if there is one.
    pub fn say(&mut self, text: &str) -> std::io::Result<()> {
        self.send(Cmd::Say(vec![Part::Text(text.into())], false))
    }

    /// The user's message into the turn under way, with its next results where the model takes
    /// that, else after it (`Turns::say`). No turn ends for it.
    pub fn steer(&mut self, text: &str) -> std::io::Result<bool> {
        self.send(Cmd::Say(vec![Part::Text(text.into())], true))
            .map(|()| false)
    }

    pub fn interrupt(&mut self) {
        _ = self.send(Cmd::Stop);
    }

    pub fn run(&self) -> u32 {
        self.run
    }

    pub fn effort(&self) -> Option<&str> {
        self.effort.as_deref()
    }
}

impl Drop for Looped {
    fn drop(&mut self) {
        _ = self.send(Cmd::Stop);
        _ = self.send(Cmd::End);
    }
}

/// The loop's own thread, which owns the conversation and its model.
struct Thread {
    agent: String,
    maker: SharedString,
    /// Its model's name, as its maker lists it.
    name: String,
    run: u32,
    keeps: bool,
    turns: Turns,
    model: Remote,
    deltas: UnboundedSender<(u32, Delta)>,
    events: UnboundedSender<Event>,
    calls: UnboundedSender<super::super::Event>,
    answers: UnboundedSender<Cmd>,
}

impl Thread {
    async fn go(mut self, mut commands: impl futures::Stream<Item = Cmd> + Unpin) {
        while let Some(cmd) = commands.next().await {
            let steps = match cmd {
                Cmd::Say(parts, now) => self.turns.say(parts, now),
                Cmd::Stop => self.turns.stop(),
                Cmd::Delta(turn, delta) => self.turns.delta(turn, delta, Instant::now()),
                Cmd::Answer(id, result, withheld) => {
                    if withheld {
                        self.turns.withhold(&id);
                    }
                    let parts = parts(&result);
                    self.turns.result(&id, parts, result.error)
                }
                Cmd::End => return,
            };
            for step in steps {
                self.take(step);
            }
        }
    }

    fn take(&mut self, step: Step) {
        match step {
            Step::Model { turn, request } => self.model.turn(turn, request, self.deltas.clone()),
            Step::Cancel(turn) => self.model.cancel(turn),
            Step::Run { id, name, args } => self.call(id, name, args),
            Step::Out(out) => self.say(out),
            Step::Ended(failure) => {
                // Before its end, so the card that keeps it has it by the Done.
                if self.keeps {
                    self.say(Out::Kept(self.turns.kept()));
                }
                let failure = (failure).map(|failure| failure_of(&self.maker, &self.name, failure));
                self.say(Out::Ended(failure))
            }
        }
    }

    fn say(&self, out: Out) {
        _ = self.events.unbounded_send(Event {
            agent: self.agent.clone(),
            run: self.run,
            out,
        });
    }

    /// Hands the call to the UI, as the server does an outside agent's, and its answer back to
    /// the loop once it comes. A call the UI drops unanswered, as when the user turns agents off,
    /// was stopped.
    fn call(&self, id: String, tool: String, arguments: serde_json::Value) {
        let (reply, answer) = mpsc::channel();
        let number = super::super::server::next_call();
        let call = Call {
            id: number,
            agent: self.agent.clone(),
            connection: 0,
            tool,
            arguments,
            reply,
            at: Instant::now(),
        };
        let (calls, answers, agent) =
            (self.calls.clone(), self.answers.clone(), self.agent.clone());
        if calls
            .unbounded_send(super::super::Event::Call(call))
            .is_err()
        {
            _ = answers.unbounded_send(Cmd::Answer(id, stopped(), false));
            return;
        }
        let unwaited = id.clone();
        let waited = std::thread::Builder::new()
            .name("model call".into())
            .spawn(move || {
                let result = answer.recv().unwrap_or_else(|_| stopped());
                let answer = Answer {
                    inbox: answers.clone(),
                    id: id.clone(),
                };
                let event = super::super::Event::LoopAnswered {
                    agent,
                    id: number,
                    at: Instant::now(),
                    result,
                    answer,
                };
                // With the UI gone, nothing keeps it, and the loop goes on to its end.
                if let Err(unsent) = calls.unbounded_send(event)
                    && let super::super::Event::LoopAnswered { result, .. } = unsent.into_inner()
                {
                    _ = answers.unbounded_send(Cmd::Answer(id, result, true));
                }
            });
        if waited.is_err() {
            _ = (self.answers).unbounded_send(Cmd::Answer(unwaited, stopped(), false));
        }
    }
}

fn stopped() -> ToolResult {
    ToolResult::failed(super::super::tools::Kind::Stopped, super::super::STOPPED)
}

/// A tool's answer as the model is shown it: the site's note, its words, its picture, as
/// `ToolResult::to_json` gives an outside agent.
pub fn parts(result: &ToolResult) -> Vec<Part> {
    let mut parts: Vec<Part> = (result.notes.iter())
        .map(|note| Part::Text(note.framed()))
        .collect();
    if !result.text.is_empty() || parts.is_empty() && result.image.is_none() {
        parts.push(Part::Text(result.text.clone()));
    }
    if let Some(jpeg) = &result.image {
        parts.push(Part::Image {
            media: "image/jpeg".into(),
            base64: jpeg.clone(),
        });
    }
    parts
}

/// The tools a thread in the loop is given, as the browser's server lists them for its agent.
pub fn tools(listed: &serde_json::Value) -> Vec<Tool> {
    (listed.as_array().into_iter().flatten())
        .filter_map(|tool| {
            Some(Tool {
                name: tool.get("name")?.as_str()?.to_string(),
                description: (tool.get("description").and_then(|each| each.as_str()))
                    .unwrap_or_default()
                    .to_string(),
                schema: tool.get("inputSchema").cloned().unwrap_or_default(),
            })
        })
        .collect()
}

/// How a model's failure ends its thread's turn, in the words of batch 30 (AP10, AP12–AP15).
fn failure_of(maker: &str, model: &str, failure: Failure) -> runner::Failure {
    match failure {
        Failure::Limit(resets) => runner::Failure::Limit(resets),
        // AP12
        Failure::Refused => runner::Failure::Other(format!("Your {maker} key stopped working.")),
        // AP13
        Failure::Credit => runner::Failure::Other(format!("Your {maker} key is out of credit.")),
        // AP14
        Failure::Unreachable => runner::Failure::Other(format!("Couldn't reach {maker}.")),
        // AP15
        Failure::Busy => runner::Failure::Other(format!("{maker} is busy. Try again in a moment.")),
        // AP10
        Failure::Withdrawn => runner::Failure::Other(format!(
            "{model} is no longer available. Pick another to go on."
        )),
        Failure::Other(text) => runner::Failure::Other(text),
    }
}
