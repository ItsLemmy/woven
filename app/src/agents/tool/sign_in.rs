use gpui::Context;

use super::{AgentTool, Called};
use crate::agents::saved_logins::{LOGGED_NOT, NOT_SIGNED_IN, sign_in_act};
use crate::agents::tier::Why;
use crate::agents::{Agents, Refused, site, tools};

pub(super) struct SignIn {
    tab: u64,
    field: i64,
}

impl AgentTool for SignIn {
    fn parse(agents: &mut Agents, called: &Called, cx: &mut Context<Agents>) -> Option<Self> {
        let tab = agents.called_tab(called, cx)?;
        Some(SignIn { tab, field: 0 })
    }

    fn check(
        mut self,
        agents: &mut Agents,
        called: &Called,
        cx: &mut Context<Agents>,
    ) -> Option<Self> {
        let Called {
            id,
            agent,
            connection,
            reply,
            ..
        } = called;
        let tab = self.tab;
        let host = site(&agents.browser.tab(tab, cx).url);
        let act = sign_in_act(agent, *connection, *id, tab, reply.clone());
        if let Err(refused) = agents.may_act(agent, tab, tools::SIGN_IN, cx) {
            let why = agents.log_words(tab, &refused.why, cx);
            agents.refuse(act, &host, Refused { why, ..refused }, cx);
            return None;
        }
        let tier = agents.entry_tier(agent, *connection, tab);
        let why = agents.sign_in_why(&act, &host, cx);
        for why in [Why::SignIn, why] {
            if !tier.allows(why) {
                agents.stopped(act, host, why, tier, cx);
                return None;
            }
        }
        if let Some(refused) = agents.may_sign_in(&act, cx) {
            agents.refuse(act, &host, refused, cx);
            return None;
        }
        let field = agents.refs.get(&tab).and_then(|refs| refs.password_field());
        let Some(field) = field else {
            let refused = Refused {
                told: Some(NOT_SIGNED_IN.into()),
                ..Refused::new(LOGGED_NOT)
            };
            agents.refuse(act, &host, refused, cx);
            return None;
        };
        self.field = field;
        Some(self)
    }

    fn run(self, agents: &mut Agents, called: Called, cx: &mut Context<Agents>) {
        let Called {
            id,
            agent,
            connection,
            reply,
            ..
        } = called;
        let act = sign_in_act(&agent, connection, id, self.tab, reply);
        agents.start_sign_in(act, self.field, cx);
    }
}
