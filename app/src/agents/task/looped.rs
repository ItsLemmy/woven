//! A thread on a model of one of the user's accounts, in ilo's own loop (#4465): started as a
//! program's run is, its lines heard as a program's are, and its tool calls answered as an
//! outside agent's, through the one gate.

use futures::StreamExt;
use gpui::Context;

use super::super::model::Listed;
use super::super::turns::run::{self, Looped, Start};
use super::super::{Agents, Event, tools};
use super::{Failure, runner};

impl Agents {
    /// The model `model` of the account `account`, as it lists it.
    pub(super) fn loop_model(&self, account: &str, model: &str) -> Option<&Listed> {
        let account = self.tasks.accounts.iter().find(|each| each.id == account)?;
        account.model(model)
    }

    /// Starts `agent`'s thread in the loop on `model` of `account`, with its first message.
    /// Whether it started: one that couldn't fails the task.
    pub(super) fn launch_loop(
        &mut self,
        agent: &str,
        account: &str,
        model: &str,
        first: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let couldnt = format!("{model} couldn't start.");
        let found = (self.tasks.accounts.iter().find(|each| each.id == account))
            .and_then(|each| Some((each, each.model(model)?.clone())));
        let (Some((account, listed)), Some(task)) = (found, self.task(agent)) else {
            self.fail(agent, Failure::Other(couldnt), cx);
            return false;
        };
        let your_tabs = self.your_tabs();
        let start = Start {
            agent: agent.into(),
            maker: account.maker.clone(),
            wire: account.wire,
            endpoint: account.endpoint.clone(),
            model: listed,
            instructions: format!(
                "{}\n\n{}",
                tools::INSTRUCTIONS,
                tools::task_instructions(task.tier, your_tabs)
            ),
            tools: run::tools(&tools::listed(agent, your_tabs)),
            effort: task.effort.clone(),
        };
        let (events, calls) = (self.task_events(cx), self.loop_calls(cx));
        match Looped::start(start, first, events, calls) {
            Ok(looped) => {
                if let Some(task) = self.task_mut(agent) {
                    task.process = Some(runner::Running::Loop(looped));
                }
                true
            }
            Err(error) => {
                log!("browser: task {agent} couldn't start in the loop: {error}");
                self.fail(agent, Failure::Other(couldnt), cx);
                false
            }
        }
    }

    /// Where the loop's threads hand their calls: to `handle`, as the server's thread hands an
    /// outside agent's.
    fn loop_calls(
        &mut self,
        cx: &mut Context<Self>,
    ) -> futures::channel::mpsc::UnboundedSender<Event> {
        if let Some((calls, _)) = &self.tasks.calls {
            return calls.clone();
        }
        let (calls, mut handed) = futures::channel::mpsc::unbounded();
        let reading = cx.spawn(async move |agents, cx| {
            while let Some(event) = handed.next().await {
                if (agents.update(cx, |agents, cx| agents.handle(event, cx))).is_err() {
                    return;
                }
            }
        });
        self.tasks.calls = Some((calls.clone(), reading));
        calls
    }
}
