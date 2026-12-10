use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

use super::openai::{Events, OpenAi};
use super::{Caps, Listed, Reader, Request, Thinking, Wire};
use crate::oauth::Oauth;

const CONTEXT: u32 = 272_000;
const ACCOUNT_CLAIM: &str = "https://api.openai.com/auth";

pub const SIGN_IN: Oauth = Oauth {
    words: "Continue with ChatGPT",
    issuer: "https://auth.openai.com",
    client: match option_env!("WOVEN_CHATGPT_CLIENT") {
        Some(client) => client,
        None => "",
    },
    scope: "openid profile email offline_access",
    port: 1455,
    path: "/auth/callback",
    extra: &[("id_token_add_organizations", "true")],
};

pub struct ChatGpt;

impl Wire for ChatGpt {
    fn maker(&self) -> &'static str {
        "openai"
    }

    fn id(&self) -> &'static str {
        "chatgpt"
    }

    fn name(&self) -> &'static str {
        "ChatGPT"
    }

    fn home(&self) -> Option<&'static str> {
        Some("https://chatgpt.com/backend-api/codex")
    }

    fn sign_in(&self) -> Option<&'static Oauth> {
        Some(&SIGN_IN)
    }

    fn listing(&self) -> &'static str {
        "/models?client_version=1.0.0"
    }

    fn auth(&self, key: &str) -> Vec<(&'static str, String)> {
        let mut headers = vec![("authorization", format!("Bearer {key}"))];
        if let Some(account) = account_of(key) {
            headers.push(("chatgpt-account-id", account));
        }
        headers
    }

    fn models(&self, listing: &Value) -> Vec<Listed> {
        let models = listing.get("models").and_then(Value::as_array);
        let mut models: Vec<&Value> = (models.into_iter().flatten())
            .filter(|model| model.get("visibility").and_then(Value::as_str) != Some("hide"))
            .collect();
        models.sort_by_key(|model| model.get("priority").and_then(Value::as_i64).unwrap_or(0));
        models.into_iter().filter_map(listed).collect()
    }

    fn call(&self, model: &str, request: &Request) -> (String, Value) {
        let (_, mut body) = OpenAi.call(model, request);
        if let Some(body) = body.as_object_mut() {
            body.remove("max_output_tokens");
        }
        ("/responses".into(), body)
    }

    fn reader(&self) -> Box<dyn Reader> {
        Box::new(Events::default())
    }
}

fn listed(model: &Value) -> Option<Listed> {
    let id = model.get("slug").and_then(Value::as_str)?;
    let name = (model.get("display_name").and_then(Value::as_str))
        .filter(|name| !name.is_empty())
        .unwrap_or(id);
    let levels = model
        .get("supported_reasoning_levels")
        .and_then(Value::as_array);
    let efforts: Vec<String> = (levels.into_iter().flatten())
        .filter_map(|level| level.get("effort").or(Some(level))?.as_str())
        .map(str::to_string)
        .collect();
    let effort = (model.get("default_reasoning_level").and_then(Value::as_str))
        .filter(|level| efforts.iter().any(|each| each == level))
        .map(str::to_string);
    let context = (model.get("context_window").and_then(Value::as_u64))
        .map_or(CONTEXT, |window| window.min(u32::MAX as u64) as u32);
    let images_in = match model.get("input_modalities").and_then(Value::as_array) {
        Some(kinds) => kinds.iter().any(|kind| kind.as_str() == Some("image")),
        None => true,
    };
    Some(Listed {
        id: id.to_string(),
        name: name.to_string(),
        caps: Caps {
            images_in,
            thinking: match efforts.is_empty() {
                true => Thinking::None,
                false => Thinking::Summaries,
            },
            efforts,
            effort,
            ..Caps::plain(context)
        },
    })
}

fn account_of(token: &str) -> Option<String> {
    let claims = token.split('.').nth(1)?;
    let claims = URL_SAFE_NO_PAD.decode(claims.trim_end_matches('=')).ok()?;
    let claims: Value = serde_json::from_slice(&claims).ok()?;
    let account = claims.get(ACCOUNT_CLAIM)?.get("chatgpt_account_id")?;
    account.as_str().map(str::to_string)
}

#[cfg(test)]
mod tests;
