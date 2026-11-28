//! The assistant a new thread starts on: Settings' `A new thread starts with`, else the one the
//! user last started a thread with, else the first in the list's own order. Never the first to
//! answer a look: two assistants signing in in either order give the same default, and one that
//! answers later never takes the chip from the one it named.

use super::*;
use crate::agents::ready::{Found, Ready};
use crate::agents::runner::Cli;
use crate::agents::task::Last;
use crate::model_menu::{TaskAgents, starts_on};

/// What the composer offers, as the app hands it over.
fn offered(agents: &Agents) -> TaskAgents {
    crate::model_menu::offered(agents)
}

/// `cli` as a look finds it.
fn found(cli: Cli, ready: Ready) -> (Cli, Found) {
    let found = Found {
        ready,
        program: Some(format!("/usr/local/bin/{}", cli.id()).into()),
        ..Default::default()
    };
    (cli, found)
}

/// The assistant the composer names after each look, where `first` signs in before `then`:
/// one look with `first` alone signed in and `then` signed out, then one with both, as when
/// `then` finishes its sign-in. `before` sets what the profile keeps first.
fn named_as_they_sign_in(
    (first, then): (Cli, Cli),
    before: impl Fn(&mut Agents),
    cx: &mut TestAppContext,
) -> Vec<Option<SharedString>> {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, None, cx);
    agents.update(cx, |agents, cx| {
        agents.set_threads(true, cx);
        before(agents);
    });
    let mut seen = Vec::new();
    for looked in [
        vec![found(first, Ready::SignedIn), found(then, Ready::SignedOut)],
        vec![found(first, Ready::SignedIn), found(then, Ready::SignedIn)],
    ] {
        *configs.looked.lock().unwrap() = looked;
        agents.update(cx, |agents, cx| agents.look_for_task_agents(cx));
        cx.run_until_parked();
        seen.push(agents.read_with(cx, |agents, _| {
            let picked = (agents.composer_last(1).model)
                .map(|(cli, model)| (SharedString::from(cli.id()), model));
            crate::model_menu::named(&offered(agents), picked.as_ref())
        }));
    }
    seen
}

/// Each order of signing in, for one rule: `expected` named after every look in both.
fn same_in_either_order(
    rule: &str,
    before: impl Fn(&mut Agents) + Copy,
    expected: Cli,
    cx: &mut TestAppContext,
) {
    let expected = Some(SharedString::from(expected.id()));
    for order in [(Cli::Claude, Cli::Codex), (Cli::Codex, Cli::Claude)] {
        let seen = named_as_they_sign_in(order, before, cx);
        assert_eq!(
            seen,
            [expected.clone(), expected.clone()],
            "{rule}: {:?} signed in first",
            order.0
        );
    }
}

/// (1) Settings' `A new thread starts with` names Codex: it's Codex whoever signs in first.
#[gpui::test]
fn settings_pick_is_the_default_whoever_signs_in_first(cx: &mut TestAppContext) {
    let settings = |agents: &mut Agents| {
        agents.remember_composer(1, Tier::default(), Some((Cli::Codex, String::new())))
    };
    same_in_either_order("Settings' pick", settings, Cli::Codex, cx);
}

/// (2) The user last started a thread on Codex: the next starts there whoever signs in first.
#[gpui::test]
fn the_last_started_is_the_default_whoever_signs_in_first(cx: &mut TestAppContext) {
    let started = |agents: &mut Agents| {
        agents.remember_start(1, Cli::Codex, Tier::default(), Some(String::new()), None)
    };
    same_in_either_order("the last started", started, Cli::Codex, cx);
}

/// (3) Nothing picked or started: the first in the list's own order, Claude Code, whoever signs
/// in first.
#[gpui::test]
fn the_lists_first_is_the_default_whoever_signs_in_first(cx: &mut TestAppContext) {
    same_in_either_order("the list's first", |_| {}, Cli::Claude, cx);
}

/// One named but not signed in starts nothing, and the composer says to sign in to it rather
/// than moving to another; one at its limit gives way to the next that isn't.
#[gpui::test]
fn one_signed_out_starts_nothing_and_one_at_its_limit_gives_way(cx: &mut TestAppContext) {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, None, cx);
    agents.update(cx, |agents, cx| agents.set_threads(true, cx));
    *configs.looked.lock().unwrap() = vec![
        found(Cli::Claude, Ready::SignedOut),
        found(Cli::Codex, Ready::SignedIn),
    ];
    agents.update(cx, |agents, cx| agents.look_for_task_agents(cx));
    cx.run_until_parked();
    agents.read_with(cx, |agents, _| {
        let offered = offered(agents);
        assert_eq!(
            crate::model_menu::named(&offered, None).as_deref(),
            Some("claude")
        );
        assert!(
            starts_on(&offered, None).is_none(),
            "a thread on one signed out"
        );
        assert_eq!(agents.composer_last(1), Last::default());
    });
    *configs.looked.lock().unwrap() = vec![
        found(Cli::Claude, Ready::SignedIn),
        found(Cli::Codex, Ready::SignedIn),
    ];
    agents.update(cx, |agents, cx| {
        agents.look_for_task_agents(cx);
    });
    cx.run_until_parked();
    agents.update(cx, |agents, _| {
        agents
            .tasks
            .limits
            .insert(Cli::Claude, Some("at 4 PM".into()));
        let offered = offered(agents);
        let on = starts_on(&offered, None).map(|agent| agent.id.as_ref());
        assert_eq!(on, Some("codex"), "one at its limit didn't give way");
    });
}
