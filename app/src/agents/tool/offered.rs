use futures::future::{Either, select};
use gpui::Context;
use serde_json::Value;

use super::{AgentTool, Called};
use crate::agents::{Act, Agents, ToolResult, act_of, offered, site};

const READS_AS: &str = "read_page";
const ACTS_AS: &str = "click";

pub(super) struct OfferedTools {
    tab: u64,
}

impl AgentTool for OfferedTools {
    fn parse(agents: &mut Agents, called: &Called, cx: &mut Context<Agents>) -> Option<Self> {
        let Called {
            agent,
            connection,
            arguments,
            reply,
            ..
        } = called;
        let tab = agents.call_tab(agent, *connection, arguments, reply, cx)?;
        Some(OfferedTools { tab })
    }

    fn check(self, agents: &mut Agents, called: &Called, cx: &mut Context<Agents>) -> Option<Self> {
        let Called {
            id,
            agent,
            connection,
            reply,
            ..
        } = called;
        let tab = self.tab;
        if let Err(refused) = agents.may_act(agent, tab, READS_AS, cx) {
            let host = site(&agents.browser.tab(tab, cx).url);
            let logged = agents.log_words(tab, &refused.why, cx);
            agents.note_page(agent, (*connection, tab), offered::LIST, &host, &logged);
            cx.notify();
            _ = reply.send(refused.into());
            return None;
        }
        let mut reading = act_of(agent, *connection, *id, tab, reply.clone());
        reading.action = offered::LIST;
        agents.read_or_stop(reading, cx)?;
        Some(self)
    }

    fn run(self, agents: &mut Agents, called: Called, cx: &mut Context<Agents>) {
        let Called {
            agent,
            connection,
            reply,
            ..
        } = called;
        let tab = self.tab;
        let host = site(&agents.browser.tab(tab, cx).url);
        let Some(listed) = agents.browser.page_tools(&agent, tab) else {
            agents.note_page(
                &agent,
                (connection, tab),
                offered::LIST,
                &host,
                offered::CANT,
            );
            cx.notify();
            _ = reply.send(ToolResult::error(offered::CANT));
            return;
        };
        agents.note_page(&agent, (connection, tab), offered::LIST, &host, "");
        cx.notify();
        agents.current.insert((agent, connection), tab);
        _ = reply.send(ToolResult::text(offered::listing(&host, &listed)));
    }
}

pub(super) struct UseOffered {
    tab: u64,
    name: String,
    input: String,
}

impl AgentTool for UseOffered {
    fn parse(agents: &mut Agents, called: &Called, cx: &mut Context<Agents>) -> Option<Self> {
        let Called {
            arguments, reply, ..
        } = called;
        let name = arguments.get("name").and_then(Value::as_str).map(str::trim);
        let Some(name) = name.filter(|name| !name.is_empty()) else {
            _ = reply.send(ToolResult::error(format!(
                "{} needs the name of a tool from {}.",
                offered::USE,
                offered::LIST
            )));
            return None;
        };
        let input = match offered::input(arguments) {
            Ok(input) => input,
            Err(why) => {
                _ = reply.send(ToolResult::error(why));
                return None;
            }
        };
        let tab = agents.called_tab(called, cx)?;
        Some(UseOffered {
            tab,
            name: name.to_string(),
            input,
        })
    }

    fn check(self, agents: &mut Agents, called: &Called, cx: &mut Context<Agents>) -> Option<Self> {
        let Called {
            agent,
            connection,
            reply,
            ..
        } = called;
        let tab = self.tab;
        let Err(refused) = agents.may_act(agent, tab, ACTS_AS, cx) else {
            return Some(self);
        };
        let host = site(&agents.browser.tab(tab, cx).url);
        let logged = agents.log_words(tab, &refused.why, cx);
        agents.note_page(agent, (*connection, tab), offered::USE, &host, &logged);
        cx.notify();
        _ = reply.send(refused.into());
        None
    }

    fn run(self, agents: &mut Agents, called: Called, cx: &mut Context<Agents>) {
        let Called {
            id,
            agent,
            connection,
            reply,
            ..
        } = called;
        let UseOffered { tab, name, input } = self;
        let host = site(&agents.browser.tab(tab, cx).url);
        let Some(listed) = agents.browser.page_tools(&agent, tab) else {
            agents.note_page(
                &agent,
                (connection, tab),
                offered::USE,
                &host,
                offered::CANT,
            );
            cx.notify();
            _ = reply.send(ToolResult::error(offered::CANT));
            return;
        };
        let Some(tool) = (offered::offered(&listed).into_iter()).find(|tool| tool.name == name)
        else {
            _ = reply.send(ToolResult::error(offered::not_offered(&name)));
            return;
        };
        let sensitive = agents.tab_sensitive(tab, cx) == Some(true);
        let why = offered::why(&host, &tool, sensitive);
        let act = Act {
            action: offered::USE,
            strand: agents.ctx.strand.clone().unwrap_or_default(),
            what: format!("use a tool {host} offers"),
            field: name,
            text: input,
            ..act_of(&agent, connection, id, tab, reply)
        };
        agents.check(act, host, Some(why), cx);
    }
}

impl Agents {
    pub(in crate::agents) fn use_offered(&mut self, act: Act, cx: &mut Context<Self>) {
        let Act {
            agent,
            connection,
            call,
            strand,
            tab,
            field: name,
            text: input,
            reply,
            ..
        } = act;
        let host = site(&self.browser.tab(tab, cx).url);
        let Some(answer) = self.browser.use_page_tool(&agent, tab, &name, &input) else {
            self.note_page(
                &agent,
                (connection, tab),
                offered::USE,
                &host,
                offered::FAILED,
            );
            cx.notify();
            _ = reply.send(ToolResult::error(offered::FAILED));
            return;
        };
        self.current.insert((agent.clone(), connection), tab);
        cx.spawn(async move |agents, cx| {
            let waited = Box::pin(cx.background_executor().timer(offered::WAIT));
            let answer: Result<String, &'static str> = match select(answer, waited).await {
                Either::Left((Ok(Some(answer)), _)) => Ok(answer),
                Either::Left(_) => Err(offered::FAILED),
                Either::Right(_) => Err(offered::NO_ANSWER),
            };
            _ = agents.update(cx, |agents, cx| {
                agents.as_strand(&strand, |agents| {
                    agents.as_call(call, |agents| {
                        let logged = answer.as_ref().err().copied().unwrap_or_default();
                        agents.note_page(&agent, (connection, tab), offered::USE, &host, logged);
                    })
                });
                cx.notify();
                _ = reply.send(match answer {
                    Ok(answer) => ToolResult::text(offered::answered(&host, &answer)),
                    Err(why) => ToolResult::error(why),
                });
            });
        })
        .detach();
    }
}
