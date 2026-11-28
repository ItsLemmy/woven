//! A thread on a model of one of the user's accounts, in ilo's own loop (#4465): started as a
//! program's run is, its lines heard as a program's are, and its tool calls answered as an
//! outside agent's, through the one gate.

use futures::StreamExt;
use gpui::Context;

use super::super::model::Listed;
use super::super::turns::run::{self, Account, Looped, Start};
use super::super::{Agents, Event, tools};
use super::{Failure, runner};

impl Agents {
    /// The accounts a thread may start on in the loop, in Models' order, none while threads are
    /// off, as no program is offered then either.
    pub fn loop_accounts(&self) -> &[Account] {
        match self.threads() {
            true => &self.tasks.accounts,
            false => &[],
        }
    }

    /// What a thread in the loop on `account` starts on: `model`, else the first it lists.
    pub fn loop_road(&self, account: &str, model: Option<&str>) -> Option<super::Road> {
        let account = self
            .loop_accounts()
            .iter()
            .find(|each| each.id == account)?;
        let model = match model.filter(|id| !id.is_empty()) {
            Some(id) => account.model(id)?,
            None => account.models.first()?,
        };
        Some(super::Road::Loop {
            account: account.id.clone(),
            model: model.id.clone(),
        })
    }

    /// The account kept by `id`.
    pub(super) fn loop_account(&self, id: &str) -> Option<&Account> {
        self.tasks.accounts.iter().find(|each| each.id == id)
    }

    /// The model `model` of the account `account`, as it lists it.
    pub(super) fn loop_model(&self, account: &str, model: &str) -> Option<&Listed> {
        self.loop_account(account)?.model(model)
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
        let Some(task) = self.task(agent) else {
            return false;
        };
        let your_tabs = self.your_tabs();
        let instructions = format!(
            "{}\n\n{}",
            tools::INSTRUCTIONS,
            tools::task_instructions(task.tier, your_tabs)
        );
        let effort = task.effort.clone();
        match self.start_looped(agent, (account, model), instructions, effort, first, cx) {
            Ok(looped) => {
                if let Some(task) = self.task_mut(agent) {
                    task.process = Some(runner::Running::Loop(looped));
                }
                true
            }
            Err(why) => {
                self.fail(agent, Failure::Other(why), cx);
                false
            }
        }
    }

    /// Starts `agent`, a thread or one of its strands, on `model` of `account` with what it's told
    /// and its first message, with the tools the server would list it. Why not, in the words its
    /// card or call says, if it couldn't.
    pub(super) fn start_looped(
        &mut self,
        agent: &str,
        (account, model): (&str, &str),
        instructions: String,
        effort: Option<String>,
        first: &str,
        cx: &mut Context<Self>,
    ) -> Result<Looped, String> {
        let couldnt = format!("{model} couldn't start.");
        let Some(account) = self.loop_account(account) else {
            return Err(couldnt);
        };
        let Some(listed) = account.model(model).cloned() else {
            return Err(couldnt);
        };
        let start = Start {
            agent: agent.into(),
            maker: account.maker.clone(),
            wire: account.wire,
            endpoint: account.endpoint.clone(),
            // Only a level the model takes is sent it.
            effort: effort.filter(|level| listed.caps.efforts.contains(level)),
            model: listed,
            instructions,
            tools: run::tools(&tools::listed(agent, self.your_tabs())),
        };
        let (events, calls) = (self.task_events(cx), self.loop_calls(cx));
        Looped::start(start, first, events, calls).map_err(|error| {
            log!("browser: {agent} couldn't start in the loop: {error}");
            couldnt
        })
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
