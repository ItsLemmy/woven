use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use super::*;
use crate::model::http::{self, Endpoint, Fresh, Key};
use crate::model::tests::{Answer, RECORDED, events, stand};
use crate::model::{Delta, Item, Part, Stop};

const TOKEN: &str = "e30.eyJodHRwczovL2FwaS5vcGVuYWkuY29tL2F1dGgiOiB7ImNoYXRncHRfYWNjb3VudF9pZCI6ICJhY2N0LTcifX0.sig";

fn recorded() -> Vec<Listed> {
    ChatGpt.models(&serde_json::from_str(RECORDED).unwrap())
}

fn ask(effort: Option<&str>) -> Request {
    Request {
        instructions: "Work in the browser.".into(),
        items: vec![Item::User(vec![Part::Text("Hi".into())])],
        tools: Vec::new(),
        effort: effort.map(str::to_string),
        schema: None,
        thinking: true,
        max_out: 1000,
        calls: true,
    }
}

#[test]
fn each_models_levels_and_default_come_from_the_recorded_list() {
    let listed = recorded();
    let of = |listed: &Listed| {
        (
            listed.id.clone(),
            listed.caps.efforts.clone(),
            listed.caps.effort.clone(),
        )
    };
    assert_eq!(
        listed.iter().map(of).collect::<Vec<_>>(),
        [
            (
                "gpt-5.1-codex-max".to_string(),
                vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                Some("medium".into())
            ),
            (
                "gpt-5.1".to_string(),
                vec!["low".into(), "medium".into(), "high".into()],
                Some("high".into())
            ),
            (
                "gpt-5.1-codex-mini".to_string(),
                vec!["medium".into(), "high".into()],
                Some("medium".into())
            ),
        ]
    );
    assert!(listed.iter().all(|each| each.caps.context == 272_000));
    assert!(listed.iter().all(|each| each.caps.images_in));
    assert!(
        listed
            .iter()
            .all(|each| each.caps.thinking == Thinking::Summaries)
    );
}

#[test]
fn a_default_the_model_doesnt_offer_is_no_default() {
    let listing = json!({ "models": [{
        "slug": "m", "default_reasoning_level": "max",
        "supported_reasoning_levels": ["low", "high"],
    }] });
    let listed = ChatGpt.models(&listing);
    assert_eq!(listed[0].caps.efforts, ["low", "high"]);
    assert_eq!(listed[0].caps.effort, None);
    assert_eq!(listed[0].name, "m");
}

#[test]
fn a_turn_goes_to_responses_with_its_level_and_no_output_cap() {
    let (path, body) = ChatGpt.call("gpt-5.1", &ask(Some("high")));
    assert_eq!(path, "/responses");
    assert_eq!(body["reasoning"]["effort"], "high");
    assert_eq!(body["store"], false);
    assert_eq!(body["stream"], true);
    assert!(body.get("max_output_tokens").is_none());
    assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
}

#[test]
fn the_account_rides_along_from_the_tokens_own_claims() {
    assert_eq!(
        ChatGpt.auth(TOKEN),
        [
            ("authorization", format!("Bearer {TOKEN}")),
            ("chatgpt-account-id", "acct-7".to_string()),
        ]
    );
    assert_eq!(ChatGpt.auth("opaque").len(), 1);
}

struct Renewing {
    asked: Mutex<Vec<bool>>,
}

impl Fresh for Renewing {
    fn token(&self, stale: bool) -> Option<String> {
        self.asked.lock().unwrap().push(stale);
        Some(match stale {
            true => "renewed".into(),
            false => "expired".into(),
        })
    }
}

#[test]
fn a_refused_turn_renews_the_token_once_and_goes_on() {
    let refused =
        Answer::Send("HTTP/1.1 401 No\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}".into());
    let stand = stand(vec![
        refused,
        events(&[json!({ "type": "response.completed", "response": {} })]),
    ]);
    let renewing = Arc::new(Renewing {
        asked: Mutex::new(Vec::new()),
    });
    let endpoint = Endpoint {
        base: stand.base.clone(),
        key: Some(Key::Fresh(renewing.clone())),
        patience: Duration::from_millis(500),
    };
    let cancel = http::Cancel::new(endpoint.patience);
    let mut deltas = Vec::new();
    http::stream(
        &ChatGpt,
        &endpoint,
        "gpt-5.1",
        &ask(None),
        &cancel,
        &mut |delta| deltas.push(delta),
    );
    assert_eq!(deltas.last(), Some(&Delta::Ended(Stop::Done)));
    assert_eq!(*renewing.asked.lock().unwrap(), [false, true]);
    let seen = stand.seen.lock().unwrap();
    assert!(seen[0].head.contains("authorization: bearer expired"));
    assert!(seen[1].head.contains("authorization: bearer renewed"));
    assert!(seen[1].head.starts_with("post /responses"));
}

#[test]
fn chatgpt_signs_in_at_openai_with_a_loopback_redirect() {
    let oauth = ChatGpt.sign_in().unwrap();
    assert_eq!(oauth.words, "Continue with ChatGPT");
    assert_eq!(oauth.issuer, "https://auth.openai.com");
    assert_eq!((oauth.port, oauth.path), (1455, "/auth/callback"));
    assert!(oauth.scope.contains("offline_access"));
}
