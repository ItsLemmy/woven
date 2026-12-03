use std::sync::Arc;

use gpui::{AppContext as _, Context, SharedString};

use super::{Who, last_steps};
use crate::agents::Agents;
use crate::agents::namer::{self, Thread};
use crate::agents::ready::Ready;
use crate::agents::runner::Cli;
use crate::agents::wall::Runs;
use crate::broom::{Program, Run};

#[derive(Clone, Debug, PartialEq)]
pub struct NameEnded {
    pub agent: SharedString,
    pub undo: Option<(SharedString, bool)>,
}

impl Agents {
    fn namer(&self, agent: &str) -> Option<Program> {
        self.task(agent)
            .filter(|task| !task.private && self.threads())?;
        let runs = self.runs(Cli::Claude);
        let found = (self.tasks.found.get(&Cli::Claude))
            .filter(|found| found.ready == Ready::SignedIn && runs != Runs::Not)?;
        Some(Program {
            program: found.program.clone()?,
            path: found.path.clone(),
            model: None,
            boxed: runs == Runs::Boxed,
        })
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
        let (Some(program), Some(thread)) = (self.namer(agent), self.handed_thread(agent)) else {
            return;
        };
        let Ok(run) = Run::new(namer::CAP).map(Arc::new) else {
            return;
        };
        log!("browser: task {agent} naming");
        self.tasks.naming.insert(agent.to_string(), run.clone());
        cx.notify();
        let running = run.clone();
        let named = cx.background_spawn(async move { namer::name(&running, &program, &thread) });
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
                let before =
                    (agents.task(&agent)).map(|task| (task.shown_title(), task.user_named));
                let undo = match named {
                    Ok(name) => {
                        agents.rename_task(&agent, &name, true, cx);
                        before
                    }
                    Err(failed) => {
                        log!("browser: task {agent} wasn't named: {failed:?}");
                        None
                    }
                };
                agents.name_ended(&agent, undo);
                cx.notify();
            });
        })
        .detach();
    }

    fn name_ended(&mut self, agent: &str, undo: Option<(SharedString, bool)>) {
        let agent = agent.to_string().into();
        self.tasks.names_ended.push(NameEnded { agent, undo });
    }

    pub fn take_names_ended(&mut self) -> Vec<NameEnded> {
        std::mem::take(&mut self.tasks.names_ended)
    }

    pub(super) fn stop_naming(&mut self, agent: &str) {
        if let Some(run) = self.tasks.naming.remove(agent) {
            run.end();
            self.name_ended(agent, None);
        }
    }

    pub(in crate::agents) fn stop_all_naming(&mut self) {
        let stopped: Vec<_> = self.tasks.naming.drain().collect();
        for (agent, run) in stopped {
            run.end();
            self.name_ended(&agent, None);
        }
    }
}
