use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, mpsc};

use gpui::{App, AppContext, Context};
use serde_json::{Value, json};

use super::tier::Why;
use super::vaults::{self, Lookup, Vault, Vaults};
use super::{
    Act, Acting, Agents, Failure, PageAction, Refused, Show, ToolResult, act_of, site, tools,
};

pub const SIGNED_IN: &str = "The browser filled a saved login into the sign-in form and submitted it, and the form is gone now. Read the page to see whether you're signed in.";
pub const NOT_SIGNED_IN: &str = "Not signed in: the browser couldn't sign in on this page. Signing in here is the user's to do, so hand them the tab with hand_off.";
pub const OFF: &str = "Not signed in: the user hasn't let the browser sign in for you. Signing in is the user's to do, so hand them the tab with hand_off.";
pub const ONCE: &str = "Not signed in: the browser already tried to sign in on this site and didn't get in, so now it's the user's to do. Hand them the tab with hand_off.";
pub const LOGGED_OFF: &str = "saved logins are off";
pub const LOGGED_ONCE: &str = "tried once";
pub const LOGGED_NOT: &str = "didn't sign in";

pub struct SavedLogins {
    profiles: BTreeSet<String>,
    tried: HashSet<(String, String)>,
    signing: HashMap<u64, Signing>,
    vaults: Vaults,
    lookup: Arc<Lookup>,
}

impl Default for SavedLogins {
    fn default() -> Self {
        SavedLogins {
            profiles: BTreeSet::new(),
            tried: HashSet::new(),
            signing: HashMap::new(),
            vaults: Vaults::default(),
            lookup: Arc::new(vaults::look_up),
        }
    }
}

pub(super) struct Signing {
    pub agent: String,
    pub connection: u64,
    pub call: u64,
    pub tab: u64,
    pub site: String,
    pub tried: String,
    pub reply: mpsc::Sender<ToolResult>,
    pub profile: String,
    pub url: String,
    pub field: i64,
    pub vaults: Vec<Vault>,
}

impl SavedLogins {
    pub fn read(saved: Option<&Value>, vaults: Option<&Value>) -> Self {
        let profiles = (saved.and_then(Value::as_array).into_iter().flatten())
            .filter_map(|profile| Some(profile.as_str()?.to_string()))
            .collect();
        SavedLogins {
            profiles,
            vaults: Vaults::read(vaults),
            ..Default::default()
        }
    }

    pub fn saved(&self) -> Value {
        json!(self.profiles)
    }

    pub fn vaults_saved(&self) -> Value {
        self.vaults.saved()
    }

    pub fn keeping(mut self, was: &SavedLogins) -> Self {
        self.lookup = was.lookup.clone();
        self
    }

    pub fn on(&self, profile: &str) -> bool {
        self.profiles.contains(profile)
    }
}

impl Agents {
    pub fn saved_logins(&self, profile: &str) -> bool {
        self.saved_logins.on(profile)
    }

    pub fn set_saved_logins(&mut self, profile: &str, on: bool, cx: &mut Context<Self>) {
        let changed = match on {
            true => self.saved_logins.profiles.insert(profile.to_string()),
            false => self.saved_logins.profiles.remove(profile),
        };
        if changed {
            self.save();
            cx.notify();
        }
    }

    pub fn sign_in_vault(&self, profile: &str, vault: Vault) -> bool {
        self.saved_logins.vaults.on(profile, vault)
    }

    pub fn set_sign_in_vault(
        &mut self,
        profile: &str,
        vault: Vault,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        if self.saved_logins.vaults.set(profile, vault, on) {
            self.save();
            cx.notify();
        }
    }

    pub fn set_vault_lookup(&mut self, lookup: Arc<Lookup>) {
        self.saved_logins.lookup = lookup;
    }

    pub fn task_saved_logins(&self, key: &str) -> bool {
        let Some(task) = self.task(key) else {
            return false;
        };
        let profile = self.browser.space_profile(task.space);
        task.saved_logins
            .unwrap_or_else(|| self.saved_logins(&profile))
    }

    pub fn set_task_saved_logins(&mut self, key: &str, on: bool, cx: &mut Context<Self>) {
        if let Some(task) = self.task_mut(key) {
            task.saved_logins = Some(on);
            cx.notify();
        }
    }

    pub(super) fn may_sign_in(&self, act: &Act, cx: &App) -> Option<Refused> {
        let task = self.judged_task(act);
        let profile = self.profile_of_tab(act.tab, cx);
        let on = (task.and_then(|task| task.saved_logins))
            .unwrap_or_else(|| self.saved_logins(&profile));
        if !on {
            return Some(Refused {
                told: Some(OFF.into()),
                ..Refused::new(LOGGED_OFF)
            });
        }
        let tried = (
            tried_by(task.map(|task| task.agent.as_str()), &act.agent),
            site(&self.browser.tab(act.tab, cx).url),
        );
        self.saved_logins.tried.contains(&tried).then(|| Refused {
            told: Some(ONCE.into()),
            ..Refused::new(LOGGED_ONCE)
        })
    }

    pub(super) fn sign_in_why(&self, act: &Act, host: &str, cx: &App) -> Why {
        match self.sensitive_why(act, host, cx) {
            Some(_) => Why::SignInSensitive,
            None => Why::SignIn,
        }
    }

    pub(super) fn start_sign_in(&mut self, act: Act, field: i64, cx: &App) {
        let tried = tried_by(
            self.judged_task(&act).map(|task| task.agent.as_str()),
            &act.agent,
        );
        self.current
            .insert((act.agent.clone(), act.connection), act.tab);
        let profile = self.profile_of_tab(act.tab, cx);
        let url = self.browser.tab(act.tab, cx).url;
        let signing = Signing {
            site: site(&url),
            vaults: self.saved_logins.vaults.of(&profile),
            agent: act.agent,
            connection: act.connection,
            call: act.call,
            tab: act.tab,
            tried,
            reply: act.reply,
            profile,
            url: url.to_string(),
            field,
        };
        self.sign_in_with(signing, "");
    }

    fn sign_in_with(&mut self, signing: Signing, given: &str) {
        let request = self.next_request;
        self.next_request += 1;
        let (agent, tab, field) = (signing.agent.clone(), signing.tab, signing.field);
        self.saved_logins.signing.insert(request, signing);
        self.act_in_page(&agent, tab, request, PageAction::SignIn, field, given);
    }

    fn sign_in_from_vaults(&mut self, mut signing: Signing, cx: &mut Context<Self>) {
        let vaults = std::mem::take(&mut signing.vaults);
        let (lookup, profile, url) = (
            self.saved_logins.lookup.clone(),
            signing.profile.clone(),
            signing.url.clone(),
        );
        cx.spawn(async move |agents, cx| {
            let given = (cx.background_spawn(async move {
                lookup(&vaults, &profile, &url).and_then(|login| login.given())
            }))
            .await;
            agents
                .update(cx, |agents, cx| match given {
                    Some(given) => agents.sign_in_with(signing, given.as_str()),
                    None => agents.signed_in(signing, Some(Failure::Action), cx),
                })
                .ok();
        })
        .detach();
    }

    pub(super) fn signing_in(&mut self, request: u64) -> Option<Signing> {
        self.saved_logins.signing.remove(&request)
    }

    pub(super) fn signed_in(
        &mut self,
        signing: Signing,
        error: Option<Failure>,
        cx: &mut Context<Self>,
    ) {
        if error == Some(Failure::NoSavedLogin) && !signing.vaults.is_empty() {
            return self.sign_in_from_vaults(signing, cx);
        }
        let done = error.is_none();
        let Signing {
            agent,
            connection,
            call,
            tab,
            site,
            tried,
            reply,
            ..
        } = signing;
        let refused = if done { "" } else { LOGGED_NOT };
        self.note_page(&agent, (connection, tab), tools::SIGN_IN, &site, refused);
        cx.notify();
        if !done {
            self.saved_logins.tried.insert((tried, site));
            _ = reply.send(ToolResult::error(NOT_SIGNED_IN));
            return self.advance(cx);
        }
        let request = self.next_request;
        self.next_request += 1;
        let acting = Acting {
            agent: agent.clone(),
            connection,
            call,
            did: None,
            tab,
            element: 0,
            note: SIGNED_IN.into(),
            show: Show::Full,
            opened: false,
            field: String::new(),
            reply,
            opened_tabs: vec![],
            wait: None,
            entry: 0,
            clicked: false,
            searched: false,
            stale: false,
        };
        self.in_flight.acting.insert(request, acting);
        self.act_in_page(&agent, tab, request, PageAction::Snapshot, 0, "");
    }
}

fn tried_by(task: Option<&str>, agent: &str) -> String {
    task.unwrap_or(agent).to_string()
}

pub(super) fn sign_in_act(
    agent: &str,
    connection: u64,
    call: u64,
    tab: u64,
    reply: mpsc::Sender<ToolResult>,
) -> Act {
    let mut act = act_of(agent, connection, call, tab, reply);
    (act.action, act.what) = (tools::SIGN_IN, tools::SIGN_IN.into());
    act
}
