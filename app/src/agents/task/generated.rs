use std::sync::Arc;

use gpui::{AppContext as _, Context};

use super::{Who, last_steps};
use crate::agents::Agents;
use crate::agents::namer::{self, Thread};
use crate::agents::ready::Ready;
use crate::agents::runner::Cli;
use crate::agents::wall::Runs;
use crate::broom::{Program, Run};

impl Agents {
    fn namer(&self, agent: &str) -> Option<(Cli, Program)> {
        let task = self.task(agent).filter(|_| self.threads())?;
        let own = task.cli();
        let cli = (own.into_iter())
            .chain(self.default_task_agent())
            .chain(Cli::ALL)
            .find(|&cli| {
                let found = self.tasks.found.get(&cli);
                let ready = found
                    .is_some_and(|found| found.ready == Ready::SignedIn && found.program.is_some());
                ready && self.runs(cli) != Runs::Not
            })?;
        let found = self.tasks.found.get(&cli)?;
        let program = Program {
            program: found.program.clone()?,
            path: found.path.clone(),
            model: (cli == Cli::Claude).then(|| namer::CLAUDE_MODEL.to_string()),
            boxed: cli == Cli::Claude && self.runs(cli) == Runs::Boxed,
            sets: match cli {
                Cli::Claude => Vec::new(),
                Cli::Codex => vec![(
                    super::super::codex::HOME_VAR,
                    super::super::codex::home().into(),
                )],
            },
        };
        Some((cli, program))
    }

    pub fn names_thread(&self, agent: &str) -> bool {
        self.namer(agent).is_some() && self.handed_thread(agent).is_some()
    }

    pub fn naming(&self, agent: &str) -> bool {
        self.tasks.naming.contains_key(agent)
    }

    fn handed_thread(&self, agent: &str) -> Option<String> {
        let task = self.task(agent)?;
        let steps = last_steps(task);
        let turns = (task.messages.iter())
            .map(|message| {
                let who = match message.who {
                    Who::User => "user",
                    Who::Agent | Who::Asked | Who::Result => "agent",
                };
                (who, message.text.as_ref())
            })
            .collect();
        namer::handed(&Thread {
            asked: &task.asked,
            title: &task.title,
            turns,
            steps: steps.iter().map(|step| step.as_ref()).collect(),
        })
    }

    pub(super) fn generate_name(&mut self, agent: &str, cx: &mut Context<Self>) {
        if self.naming(agent) {
            return;
        }
        let (Some((cli, program)), Some(thread)) = (self.namer(agent), self.handed_thread(agent))
        else {
            return;
        };
        let Ok(run) = Run::new(namer::CAP).map(Arc::new) else {
            return;
        };
        log!("browser: task {agent} naming with {}", cli.id());
        self.tasks.naming.insert(agent.to_string(), run.clone());
        cx.notify();
        let running = run.clone();
        let named =
            cx.background_spawn(async move { namer::name(&running, cli, &program, &thread) });
        let agent = agent.to_string();
        cx.spawn(async move |agents, cx| {
            let named = named.await;
            _ = agents.update(cx, |agents, cx| {
                let ours =
                    (agents.tasks.naming.get(&agent)).is_some_and(|each| Arc::ptr_eq(each, &run));
                if !ours {
                    return;
                }
                agents.tasks.naming.remove(&agent);
                match named {
                    Ok(name) => agents.rename_task(&agent, &name, true, cx),
                    Err(failed) => log!("browser: task {agent} wasn't named: {failed:?}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn stop_naming(&mut self, agent: &str) {
        if let Some(run) = self.tasks.naming.remove(agent) {
            run.end();
        }
    }
}
