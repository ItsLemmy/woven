//! The model menu's content: which assistants and models the composer's model choice offers, what
//! each row picks, and what its trigger says. The row it sits in is the command bar's (#4094); this
//! is only what the menu says (#4394).

use gpui::SharedString;

use crate::shell::{MakerMark, MenuEntry};

/// An agent ⌘T's ask lists (Agent task).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskAgent {
    pub id: SharedString,
    pub name: SharedString,
    /// Its glyph, Settings › Agents' own.
    pub glyph: &'static str,
    /// The model it runs tasks on, by name, or None for its own default.
    pub model: Option<SharedString>,
    /// That model by id, empty for its own default: Settings' Model row.
    pub model_id: String,
    /// Which of `models` its default is, by id, where it said: the menu's check while nothing
    /// else is picked (Z54b).
    pub default_id: Option<String>,
    /// The models it offers, as id and name: the one list Settings' Model row is built from.
    pub models: Vec<(String, String)>,
    /// When its plan's limit resets, if it's at it.
    pub resets: Option<SharedString>,
}

/// What ⌘T's ask offers, as the browser last learned it: the agents signed in, the default first,
/// and whether it has learned which are yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskAgents {
    pub agents: Vec<TaskAgent>,
    pub known: bool,
    /// The assistants installed but not signed in, by id and name, which the composer's model
    /// menu offers to sign in.
    pub signed_out: Vec<(SharedString, SharedString)>,
    /// The assistant first in the list's own order, signed in or not, by id: Settings › Agents'
    /// mark, else the first installed. None until the browser has learned one.
    pub first: Option<SharedString>,
}

/// The mark before the model trigger's words: the maker's of `agent`'s models, as the menu's rows
/// have it (#4394), none for an agent that isn't one of the assistants.
pub fn mark(agent: &TaskAgent) -> Option<MakerMark> {
    crate::agents::provider::caps(&agent.id).map(|caps| caps.mark)
}

/// The model the next task on `agent` starts on, by id, empty for its own default: the pick for
/// it, or Settings'. A pick it no longer offers is its default, as in Settings.
pub fn next_model(picked: Option<&(SharedString, String)>, agent: &TaskAgent) -> String {
    let picked = picked.filter(|(on, _)| *on == agent.id).map(|(_, id)| id);
    let id = picked.unwrap_or(&agent.model_id);
    match agent.models.iter().any(|(each, _)| each == id) {
        true => id.clone(),
        false => String::new(),
    }
}

/// What the assistant's chip says: its name and the model the next task starts on, its default by
/// the model it is where it said, else the assistant's own name alone, as its menu's one row has
/// it (Z54).
pub fn model_words(agent: &TaskAgent, id: &str) -> String {
    let id = match id.is_empty() {
        true => agent.default_id.as_deref().unwrap_or_default(),
        false => id,
    };
    match agent.models.iter().find(|(each, _)| each == id) {
        Some((_, name)) => format!("{} · {name}", agent.name),
        None => crate::agents::provider::caps(&agent.id)
            .map_or_else(|| agent.name.to_string(), |caps| caps.assistant.to_string()),
    }
}

/// The assistant the composer names, by id, signed in or not: the one `picked` names (Settings'
/// `A new thread starts with`, which is what the user last started a thread with, or a pick on
/// the menu) while it's installed or not learned yet, else the first in the list's own order.
/// Never the first to answer a look, so one that answers later never takes the chip.
pub fn named(agents: &TaskAgents, picked: Option<&(SharedString, String)>) -> Option<SharedString> {
    let listed = |id: &SharedString| {
        !agents.known
            || agents.agents.iter().any(|agent| agent.id == *id)
            || agents.signed_out.iter().any(|(each, _)| each == id)
    };
    (picked.map(|(id, _)| id).filter(|id| listed(id)))
        .or(agents.first.as_ref())
        .cloned()
}

/// The assistant a thread starts on: the one the composer names (`named`), else, while that one
/// is at its limit, the first that isn't. None while it isn't signed in: no thread starts on it.
pub fn starts_on<'a>(
    agents: &'a TaskAgents,
    picked: Option<&(SharedString, String)>,
) -> Option<&'a TaskAgent> {
    let named = named(agents, picked)?;
    let agent = agents.agents.iter().find(|agent| agent.id == named)?;
    match agent.resets {
        None => Some(agent),
        Some(_) => agents.agents.iter().find(|agent| agent.resets.is_none()),
    }
}

/// What the model chip says while no thread can start on the one the composer names: Sign In to
/// it where it's installed but signed out, with its maker's mark, else Sign In alone.
pub fn sign_in_words(
    agents: &TaskAgents,
    picked: Option<&(SharedString, String)>,
) -> (Option<MakerMark>, String) {
    let signed_out = named(agents, picked)
        .filter(|id| agents.signed_out.iter().any(|(each, _)| each == id))
        .and_then(|id| crate::agents::runner::Cli::from_id(&id));
    match signed_out {
        Some(cli) => (
            crate::agents::provider::caps(cli.id()).map(|caps| caps.mark),
            crate::agents::sign_in::Offer::SignIn
                .label(cli)
                .unwrap_or_else(|| SIGN_IN.to_string()),
        ),
        None => (None, SIGN_IN.to_string()),
    }
}

/// What the composer and Settings' `A new thread starts with` offer, from what `agents` last
/// learned: the assistants signed in, Settings › Agents' mark first, those installed but not
/// signed in, and the one first in the list's own order.
pub fn offered(agents: &crate::agents::Agents) -> TaskAgents {
    let listed = (agents.ask_agents().into_iter()).map(|agent| TaskAgent {
        id: agent.cli.id().into(),
        name: agent.cli.name().into(),
        glyph: agent.cli.glyph(),
        model: agents.task_model_name(agent.cli),
        model_id: agents.task_model(agent.cli).to_string(),
        default_id: agents.task_default_id(agent.cli).map(str::to_string),
        models: agents.task_models(agent.cli),
        resets: agent.resets,
    });
    let signed_out = (agents.signed_out_agents().into_iter())
        .map(|cli| (cli.id().into(), cli.name().into()))
        .collect();
    TaskAgents {
        agents: listed.collect(),
        known: agents.task_agents_known(),
        signed_out,
        first: (agents.threads())
            .then(|| agents.default_task_agent())
            .flatten()
            .map(|cli| cli.id().into()),
    }
}

/// The model menu, as its items and what each picks: each assistant by its own name, then the
/// models it offers (`task::model_rows`), the one a thread starts on (`picked`, else Settings',
/// else the assistant's default) checked, with no Default row; one at its limit says when it resets, and one not signed in has Sign In, which starts
/// its own sign-in as Settings' does; then Settings › Agents while `to_settings`. Each assistant's
/// heading is its name as Settings' page has it. Over them all a field narrows them as the user
/// types: an assistant with no model matching goes, heading and all, as Sign In does, and Settings
/// stays whatever is typed; a pick is still one of these rows. The composer and Settings'
/// `A new thread starts with` both open it.
pub fn model_choices(
    agents: &TaskAgents,
    picked: Option<&(SharedString, String)>,
    to_settings: bool,
) -> (Vec<MenuEntry>, Vec<ModelPick>) {
    let (on, chosen) = match starts_on(agents, picked) {
        Some(agent) => (Some(agent.id.clone()), Some(next_model(picked, agent))),
        None => (None, None),
    };
    let mut items = vec![MenuEntry::search(SEARCH_MODELS)];
    let mut picks: Vec<ModelPick> = vec![ModelPick::Nothing];
    // The one the composer names while it's signed out comes first, as one row with its mark
    // (Z54a), the others after it.
    let (mark, words) = sign_in_words(agents, picked);
    let first = (on.is_none())
        .then(|| named(agents, picked))
        .flatten()
        .filter(|id| agents.signed_out.iter().any(|(each, _)| each == id));
    if let Some(id) = &first {
        items.push(MenuEntry {
            maker_mark: mark,
            ..MenuEntry::named(words, true).offer().out()
        });
        picks.push(ModelPick::SignIn(id.clone()));
    }
    // Settings' name for the assistant, so the two never say it differently.
    let label = |id: &SharedString, name: &SharedString| -> SharedString {
        match crate::agents::runner::Cli::from_id(id) {
            Some(cli) => crate::settings_rows::assistant_name(cli).into(),
            None => name.clone(),
        }
    };
    for agent in &agents.agents {
        items.push(heading(label(&agent.id, &agent.name)));
        picks.push(ModelPick::Nothing);
        let at_limit = agent
            .resets
            .clone()
            .map(|resets| format!("Limit resets {resets}"));
        let checked = chosen.as_deref().filter(|_| on.as_ref() == Some(&agent.id));
        let Some(caps) = crate::agents::provider::caps(&agent.id) else {
            continue;
        };
        let listing = crate::agents::ready::Models {
            listed: agent.models.clone(),
            default_id: agent.default_id.clone(),
            ..Default::default()
        };
        // Only the assistant a thread starts on has a check.
        let (ids, entries) =
            crate::agents::task::model_rows(checked.unwrap_or("\0"), caps, &listing, 0);
        for (id, entry) in ids.into_iter().zip(entries) {
            let Some(id) = id else { continue };
            let entry = MenuEntry {
                enabled: at_limit.is_none(),
                detail: at_limit.clone().map(Into::into).or(entry.detail.clone()),
                over: false,
                ..entry
            };
            items.push(entry);
            picks.push(ModelPick::Model(agent.id.clone(), id));
        }
    }
    for (id, name) in (agents.signed_out.iter()).filter(|(id, _)| first.as_ref() != Some(id)) {
        items.push(heading(label(id, name)));
        picks.push(ModelPick::Nothing);
        items.push(MenuEntry::named(SIGN_IN, true).offer().out());
        picks.push(ModelPick::SignIn(id.clone()));
    }
    if to_settings {
        items.push(MenuEntry::line());
        picks.push(ModelPick::Nothing);
        items.push(MenuEntry::named(SETTINGS, true).kept().out());
        picks.push(ModelPick::Settings);
    }
    (items, picks)
}

/// A heading in a menu named as written, such as an assistant's name over its models.
fn heading(title: SharedString) -> MenuEntry {
    MenuEntry {
        header: true,
        ..MenuEntry::named(title, false)
    }
}

/// A pick on the composer's model menu.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelPick {
    /// A header or a line, which is never chosen.
    Nothing,
    /// A model of an assistant, by the assistant's id and the model's, empty for its default.
    Model(SharedString, String),
    /// Sign In under an assistant not signed in, by its id.
    SignIn(SharedString),
    Settings,
}

/// Words on the composer's choices, from the words table (Z9, A5).
pub(crate) const SIGN_IN: &str = "Sign In";
const SETTINGS: &str = "Settings";
/// The model menu's search field (Z9).
const SEARCH_MODELS: &str = "Search models";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::provider::{PROVIDERS, caps};

    /// The model trigger leads with the same mark as the menu's rows, its provider's, and none
    /// for an agent that isn't one of the providers.
    #[test]
    fn the_triggers_mark_is_its_makers_as_the_menus_rows_have_it() {
        let agent = |id: &str| TaskAgent {
            id: id.to_string().into(),
            ..TaskAgent::default()
        };
        for each in PROVIDERS {
            assert_eq!(mark(&agent(each.id)), Some(each.mark), "{}", each.id);
        }
        assert_eq!(mark(&agent("someone-else")), None);
        assert!(caps("someone-else").is_none());
    }
}
